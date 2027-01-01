//! Pie chart implementation.

use crate::chart::axis_line::drawable_rect;
use crate::chart::traits::{shortened_title, Chart, ChartBuilder, ChartConfig};
use crate::data::{DataPoint, DataSeries};
use crate::error::{ChartError, ChartResult};
use crate::math::Math;
use crate::math::NumericConversion;
use crate::style::BorderStyle;
use embedded_graphics::{
    draw_target::DrawTarget,
    prelude::*,
    primitives::{Circle, PrimitiveStyle, Rectangle},
};
use heapless::Vec;

/// The default [`PieChartStyle::start_angle`], also used in place of an
/// angle that is not finite.
const DEFAULT_START_ANGLE: f32 = 0.0;

/// Rows of the viewport that the title reaches: its baseline is in row 15 and
/// the descenders of the 6x10 font end two rows below.
const TITLE_BOTTOM: u32 = 18;

/// Pie chart implementation
///
/// The pie is centred in the viewport passed to [`draw`](Chart::draw), or, if
/// the config has a title, in what is left below the title's 30 rows. It is
/// drawn with the configured radius if that fits there, else with the largest
/// radius that does: `(min(width, height) - 1) / 2` of that area. The donut
/// hole then shrinks in the same proportion, rounding down. The radius and
/// style stored in the chart do not change.
///
/// An area 1 or 2 pixels wide or high holds a single pixel of the pie. One
/// without any column or row (also a viewport of 30 rows or fewer with a
/// title) gets no pie, and `draw` still succeeds. A viewport of fewer than 18
/// rows gets no title either; a title wider than the viewport reaches past its
/// sides. Next to the `i32` limits, a title that would reach past them is left
/// out.
///
/// The title is black, or white if the background color of the config passed
/// to [`draw`](Chart::draw) converts to the same color as black. Only that
/// color is looked at: not the chart's stored background, nor what the target
/// already shows. So a title can still be hard to see on a dark background
/// that is not black, and on a black display if no background is passed.
///
/// The exact centre pixel of a solid pie (no donut hole, or a hole radius of
/// 0) has no direction of its own and takes the colour of one slice: without
/// anti-aliasing that of the pixel right of it, anti-aliased that of the slice
/// just clockwise of the 0 degree direction. Should rounding leave no slice
/// there, it takes the colour of the slice left of it.
#[derive(Debug, Clone)]
pub struct PieChart<C: PixelColor> {
    style: PieChartStyle<C>,
    config: ChartConfig<C>,
    center: Point,
    radius: u32,
}

/// Style configuration for pie charts
#[derive(Debug, Clone)]
pub struct PieChartStyle<C: PixelColor> {
    /// Colors for pie slices
    pub colors: Vec<C, 16>,
    /// Border style for slices
    pub border: Option<BorderStyle<C>>,
    /// Label style configuration
    pub labels: LabelStyle,
    /// Starting angle in degrees (0 = right, 90 = top)
    ///
    /// Whole turns make no difference: from one full turn up, in either
    /// direction, the picture is that of the equal angle from 0 to 360.
    /// Beyond 2^24 (about 16.8 million) an `f32` cannot hold every whole
    /// degree, so the pie is complete but may be turned.
    ///
    /// NaN and infinite values are treated as the default, 0.
    pub start_angle: f32,
    /// Inner radius for donut charts (None = full pie)
    ///
    /// The hole is filled with the background color of the config passed to
    /// [`draw`](Chart::draw), else the chart's own, or white if neither is set.
    ///
    /// The hole stays inside the pie: a value equal to or above the outer
    /// radius draws the thinnest ring, the same as `radius - 1`. With an outer
    /// radius of 0 or 1 that leaves no hole.
    ///
    /// Without anti-aliasing the hole has a limit: if its radius is above 8192
    /// pixels, or it reaches a coordinate beyond ±536,870,911 (a quarter of the
    /// `i32` range), it is left out and the pie is drawn solid.
    pub donut_inner_radius: Option<u32>,
    /// Anti-aliased slice rendering (requires the `anti-aliasing` feature).
    ///
    /// When set, slices are drawn with per-pixel coverage blending:
    ///
    /// - the outer arc of every slice is blended against the configured
    ///   [`AntiAlias`](crate::render::aa::AntiAlias) background;
    /// - the donut-hole edge is blended between the slice color and the
    ///   hole color (the background color of the config passed to `draw`,
    ///   else the chart's own, or white if neither is set, as with
    ///   anti-aliasing off);
    /// - the radial edges between neighbouring slices are blended between
    ///   the two slice colors (not against the background, so no seam
    ///   shows between slices).
    ///
    /// Neighbouring slices narrower than a pixel share their pixels: each is
    /// blended over the ones before it, in slice order, also where the run of
    /// such slices continues across the start angle. A run of more slices
    /// than there are pixels for cannot show them all: the last ones stay
    /// visible, and the earliest fade and can be lost.
    ///
    /// Slice outlines ([`border`](Self::border)) and labels are not drawn,
    /// with or without anti-aliasing. `None` (the default) renders exactly
    /// as with the feature off.
    #[cfg(feature = "anti-aliasing")]
    pub anti_alias: Option<crate::render::aa::AntiAlias<C>>,
}

/// Label style for pie chart slices
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LabelStyle {
    /// Whether to show labels
    pub visible: bool,
    /// Whether to show percentage values
    pub show_percentage: bool,
    /// Whether to show actual values
    pub show_values: bool,
    /// Distance from pie edge to label
    pub offset: u32,
}

/// Represents a pie slice with its properties
#[derive(Debug, Clone, Copy)]
pub struct PieSlice {
    /// Start angle in radians
    pub start_angle: f32,
    /// End angle in radians
    pub end_angle: f32,
    /// Value of this slice
    pub value: f32,
    /// Percentage of total
    pub percentage: f32,
}

impl<C: PixelColor> PieChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new pie chart with default styling
    ///
    /// `center` is only stored: [`draw`](Chart::draw) does not use it and
    /// always centres the pie in the viewport (below the title area, if a
    /// title is set).
    pub fn new(center: Point, radius: u32) -> Self {
        Self {
            style: PieChartStyle::default(),
            config: ChartConfig::default(),
            center,
            radius,
        }
    }

    /// Create a builder for configuring the pie chart
    pub fn builder() -> PieChartBuilder<C> {
        PieChartBuilder::new()
    }

    /// Set the pie chart style
    pub fn set_style(&mut self, style: PieChartStyle<C>) {
        self.style = style;
    }

    /// Get the current pie chart style
    pub fn style(&self) -> &PieChartStyle<C> {
        &self.style
    }

    /// Set the chart configuration
    pub fn set_config(&mut self, config: ChartConfig<C>) {
        self.config = config;
    }

    /// Get the chart configuration
    pub fn config(&self) -> &ChartConfig<C> {
        &self.config
    }

    /// Set the stored center point
    ///
    /// This does not move the pie: [`draw`](Chart::draw) always centres it in
    /// the viewport. Move or resize the viewport to place the pie.
    pub fn set_center(&mut self, center: Point) {
        self.center = center;
    }

    /// Get the stored center point
    ///
    /// This is the value given to [`new`](Self::new), the builder or
    /// [`set_center`](Self::set_center), not where the pie is drawn.
    pub fn center(&self) -> Point {
        self.center
    }

    /// Set the radius
    ///
    /// [`draw`](Chart::draw) uses less if the viewport is too small for it.
    pub fn set_radius(&mut self, radius: u32) {
        self.radius = radius;
    }

    /// Get the radius
    pub fn radius(&self) -> u32 {
        self.radius
    }

    /// Calculate pie slices from data
    fn calculate_slices(
        &self,
        data: &crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>,
    ) -> ChartResult<Vec<PieSlice, 16>> {
        let mut slices = Vec::new();

        // Negative, NaN and infinite values are skipped.
        let usable = |value: &f32| value.is_finite() && *value >= 0.0;
        let values = || data.iter().map(|point| point.y()).filter(usable);

        // Finite values can add up to infinity; they are then taken relative
        // to the largest one. Otherwise the divisor 1 leaves them exact.
        let mut divisor = 1.0;
        let mut total: f32 = values().sum();
        if !total.is_finite() {
            divisor = values().fold(0.0, f32::max);
            total = values().map(|value| value / divisor).sum();
        }

        if total <= 0.0 {
            return Err(ChartError::InsufficientData);
        }

        // Convert start angle to radians
        let start_angle = self.style.start_angle;
        let start_angle = if start_angle.is_finite() {
            reduce_turns(start_angle)
        } else {
            DEFAULT_START_ANGLE
        };
        let start_angle_rad = start_angle.to_radians();
        let mut current_angle = start_angle_rad;

        // Create slices
        for value in values() {
            let percentage = value / divisor / total;
            let angle_span = percentage * 2.0 * core::f32::consts::PI;
            let end_angle = current_angle + angle_span;

            let slice = PieSlice {
                start_angle: current_angle,
                end_angle,
                value,
                percentage: percentage * 100.0,
            };

            slices.push(slice).map_err(|_| ChartError::MemoryFull)?;
            current_angle = end_angle;
        }

        Ok(slices)
    }

    /// Draw all slices without anti-aliasing, as horizontal spans.
    ///
    /// Walks the rows of the disc; each row's x extent comes from integer
    /// math (`dx² + dy² <= r² + r`, i.e. distance at most `r + 0.5`).
    /// The slice of a pixel is decided with
    /// integer cross products against each slice's start and end direction
    /// vectors, computed once per slice; no trigonometry or square root runs
    /// per pixel. A run of pixels of one colour is emitted as one
    /// [`DrawTarget::fill_solid`] call of height 1.
    ///
    /// Slice bounds are inclusive at both ends and, where slices touch, the
    /// later slice wins, as when each slice was drawn over the previous one.
    ///
    /// The exact centre pixel has no direction of its own: it takes the
    /// colour of the pixel right of it, so that it does not split the row's
    /// run.
    fn draw_slices_plain<D>(
        &self,
        center: Point,
        radius: u32,
        slices: &[PieSlice],
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if self.style.colors.is_empty() {
            return Err(ChartError::InvalidConfiguration);
        }
        let colors = &self.style.colors;

        let mut wedges: Vec<Wedge<C>, 16> = Vec::new();
        for (index, slice) in slices.iter().enumerate() {
            if let Some(wedge) = Wedge::new(slice, colors[index % colors.len()]) {
                wedges.push(wedge).map_err(|_| ChartError::MemoryFull)?;
            }
        }
        if wedges.is_empty() {
            return Ok(());
        }
        close_wheel(&mut wedges);

        let (cx, cy) = (center.x as i64, center.y as i64);
        let r = radius as i64;
        // The colour of the pixel at (px, py) from the centre, y up.
        let color_at = |px: i64, py: i64| {
            wedges
                .iter()
                .rev()
                .find(|w| w.contains(px, py))
                .map(|w| w.color)
        };
        // Pixels whose centre is within `r + 0.5` of the centre.
        let limit = r.saturating_mul(r).saturating_add(r);

        // Rows and columns inside the target, and within `i32`.
        let bounds = target.bounding_box();
        let (x_lo, y_lo) = (bounds.top_left.x as i64, bounds.top_left.y as i64);
        let x_hi = (x_lo + bounds.size.width as i64 - 1).min(i32::MAX as i64);
        let y_hi = (y_lo + bounds.size.height as i64 - 1).min(i32::MAX as i64);

        let err = |_| ChartError::RenderingError;
        let y_start = (cy - r).max(y_lo);
        let y_end = (cy + r).min(y_hi);
        for y in y_start..=y_end {
            let dy = y - cy;
            let half = isqrt(limit.saturating_sub(dy.saturating_mul(dy)).max(0) as u64) as i64;
            let x_start = (cx - half).max(x_lo);
            let x_end = (cx + half).min(x_hi);
            if x_start > x_end {
                continue;
            }
            // Mathematical orientation: y grows upwards.
            let py = -dy;

            // Current run: its colour (None = nothing drawn) and first x.
            let mut run: Option<C> = None;
            let mut run_x = x_start;
            for x in x_start..=x_end + 1 {
                let color = if x > x_end {
                    None
                } else {
                    let px = x - cx;
                    if px == 0 && py == 0 {
                        color_at(1, 0)
                    } else {
                        color_at(px, py)
                    }
                };
                if color != run {
                    if let Some(c) = run {
                        let area = Rectangle::new(
                            Point::new(run_x as i32, y as i32),
                            Size::new((x - run_x) as u32, 1),
                        );
                        target.fill_solid(&area, c).map_err(err)?;
                    }
                    run = color;
                    run_x = x;
                }
            }
        }

        Ok(())
    }

    /// Draw the title, centred at the top of `viewport`, in a colour that can
    /// be seen on a black `background`.
    ///
    /// Kept out of line, so that it costs charts without a title no stack.
    #[inline(never)]
    fn draw_title<D>(
        title: &str,
        background: Option<C>,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        use embedded_graphics::{
            mono_font::{ascii::FONT_6X10, MonoTextStyle},
            text::{Alignment, Text},
        };

        let black: C = embedded_graphics::pixelcolor::Rgb565::BLACK.into();
        let text_color = if background == Some(black) {
            embedded_graphics::pixelcolor::Rgb565::WHITE.into()
        } else {
            black
        };
        let text_style = MonoTextStyle::new(&FONT_6X10, text_color);

        let title_x = viewport
            .top_left
            .x
            .saturating_add((viewport.size.width / 2) as i32);
        let title_y = viewport.top_left.y.saturating_add(15);

        // embedded-graphics adds to text positions in `i32`: leave out a title
        // whose extent, in 6x10 glyphs, does not fit.
        let half = 3 * title.len() as i32 + 1;
        let height = 10 * (1 + title.matches('\n').count() as i32);
        let fits = |at: i32, before: i32, after: i32| {
            at.checked_sub(before).is_some() && at.checked_add(after).is_some()
        };
        if !fits(title_x, half, half) || !fits(title_y, 10, height) {
            return Ok(());
        }

        Text::with_alignment(
            title,
            Point::new(title_x, title_y),
            text_style,
            Alignment::Center,
        )
        // A viewport lower than the title cuts it off; a title wider
        // than the viewport may still reach past its sides.
        .draw(target)
        .map_err(|_| ChartError::RenderingError)?;
        Ok(())
    }

    /// The radius to draw around `center`: the configured one, limited to
    /// the columns of `viewport` and its rows from `top` down. `None` if the
    /// centre is not among them.
    fn fitted_radius(&self, center: Point, viewport: Rectangle, top: i64) -> Option<u32> {
        let (cx, cy) = (center.x as i64, center.y as i64);
        let left = viewport.top_left.x as i64;
        let right = left + viewport.size.width as i64 - 1;
        let bottom = viewport.top_left.y as i64 + viewport.size.height as i64 - 1;
        let room = (cx - left).min(right - cx).min(cy - top).min(bottom - cy);
        u32::try_from(room).ok().map(|room| room.min(self.radius))
    }

    /// The inner radius to draw at the outer radius `radius`:
    /// [`PieChartStyle::donut_inner_radius`], cut to one less than the
    /// configured radius so the hole stays inside the pie, and shrunk in
    /// proportion if `radius` is smaller than the configured one.
    fn inner_radius(&self, radius: u32) -> Option<u32> {
        let limit = self.radius.saturating_sub(1);
        self.style.donut_inner_radius.map(|inner| {
            let inner = inner.min(limit);
            if radius < self.radius {
                (u64::from(inner) * u64::from(radius) / u64::from(self.radius)) as u32
            } else {
                inner
            }
        })
    }

    /// The hole color: `background` (of the config passed to `draw`), else
    /// the chart's stored background color, else white.
    fn hole_color(&self, background: Option<C>) -> C {
        background
            .or(self.config.background_color)
            .unwrap_or_else(|| embedded_graphics::pixelcolor::Rgb565::WHITE.into())
    }

    /// Draw the center circle for donut charts
    fn draw_donut_center<D>(
        &self,
        center: Point,
        radius: u32,
        background: Option<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if let Some(inner_radius) = self.inner_radius(radius) {
            let center_color = self.hole_color(background);

            // embedded-graphics' Circle squares and doubles its diameter and
            // coordinates in i32, so cap the hole at 8192 px and keep the whole
            // disc within a quarter of the i32 range; an empty or
            // out-of-range hole draws nothing.
            const LIMIT: i64 = (i32::MAX / 4) as i64;
            const MAX_HOLE: i64 = 8192;
            let r = inner_radius as i64;
            let (cx, cy) = (center.x as i64, center.y as i64);
            if r == 0
                || r > MAX_HOLE
                || (cx - r).abs() > LIMIT
                || (cx + r).abs() > LIMIT
                || (cy - r).abs() > LIMIT
                || (cy + r).abs() > LIMIT
            {
                return Ok(());
            }

            let fill_style = PrimitiveStyle::with_fill(center_color);
            Circle::new(Point::new((cx - r) as i32, (cy - r) as i32), (r * 2) as u32)
                .into_styled(fill_style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
        }

        Ok(())
    }

    /// Draw all slices and the donut hole anti-aliased, if
    /// [`PieChartStyle::anti_alias`] is set. Returns `false` (drawing
    /// nothing) when it is not.
    ///
    /// One pass over the rows of the disc, centred on `center`,
    /// decides the final color of each pixel, so every pixel is written
    /// once:
    ///
    /// - inside the donut hole: the hole color;
    /// - next to a seam (the start ray of a slice, within a pixel of its
    ///   line and clear of the arc and hole edges): the slice color blended
    ///   against the preceding slice's color, with coverage from the signed
    ///   distances to the slice's edge lines;
    /// - otherwise the color of the slice the pixel lies in (the integer
    ///   edge-function test of the plain path) with radial coverage: blended
    ///   against the background at the outer arc and against the hole color
    ///   at the hole edge.
    ///
    /// No trigonometry runs per pixel, and a square root only for pixels
    /// in the bands at the arc and hole edges and next to seams. Each span
    /// of drawn pixels in a row is sent as one call of height 1, a
    /// [`DrawTarget::fill_contiguous`] with the per-pixel colors.
    #[cfg(feature = "anti-aliasing")]
    fn draw_slices_anti_aliased<D>(
        &self,
        center: Point,
        fitted_radius: u32,
        slices: &[PieSlice],
        background: Option<C>,
        target: &mut D,
    ) -> ChartResult<bool>
    where
        D: DrawTarget<Color = C>,
    {
        let aa = match self.style.anti_alias {
            Some(aa) => aa,
            None => return Ok(false),
        };
        if self.style.colors.is_empty() {
            return Err(ChartError::InvalidConfiguration);
        }
        let colors = &self.style.colors;
        let color_of = |i: usize| colors[i % colors.len()];

        let radius = fitted_radius as f32;
        let inner = self.inner_radius(fitted_radius).unwrap_or(0) as f32;
        let hole_color = self.hole_color(background);

        // Seams, blended between two slice colors where the radial
        // coverage is full: from `lo` to `hi` from the centre (the exact
        // centre pixel left alone), with at least two visible slices. A
        // seam is computed from its slice only for the few pixels next to
        // it (see `seam_slack` below), so no seam list is kept.
        let visible = |s: &PieSlice| {
            let sweep = s.end_angle - s.start_angle;
            sweep.is_finite() && sweep > 0.0
        };

        // The slice each pixel lies in, as in the plain path. `exact` stays
        // true while every visible slice has a wedge that is not the full
        // disc, so the wedges are the visible slices in order, and the
        // largest difference between a seam's start direction and its
        // wedge's integer start direction is gathered in `seam_error`.
        let mut wedges: Vec<Wedge<C>, 16> = Vec::new();
        let mut exact = true;
        let mut seam_error = 0.0f32;
        let mut visible_count = 0usize;
        for (index, slice) in slices.iter().enumerate() {
            let wedge = Wedge::new(slice, color_of(index));
            if visible(slice) {
                visible_count += 1;
                match wedge {
                    Some(w) if w.kind != WedgeKind::Full => {
                        let near = seam_near(slice.start_angle);
                        let scale = 1.0 / DIRECTION_SCALE;
                        let e0 = near.0 - w.start.0 as f32 * scale;
                        let e1 = near.1 + w.start.1 as f32 * scale;
                        seam_error = seam_error.max(e0.abs()).max(e1.abs());
                        // NaN never compares, so it ends the exact path.
                        if !(e0.abs() <= 1.0 && e1.abs() <= 1.0) {
                            exact = false;
                        }
                    }
                    _ => exact = false,
                }
            }
            if let Some(wedge) = wedge {
                wedges.push(wedge).map_err(|_| ChartError::MemoryFull)?;
            }
        }
        let start_shift = close_wheel(&mut wedges);
        let lo = if inner > 0.0 { inner + 0.5 } else { 1.0 };
        let hi = radius - 0.5;
        let (lo_sq, hi_sq) = (lo * lo, hi * hi);
        let has_seams = hi >= lo && visible_count >= 2;
        // The slice whose seam is taken first, and its wedge: the first one,
        // unless a run of thin slices continues across the start angle. Then
        // it is the slice that begins the run. The seam there blends against
        // the wide slice before it, which would wipe out the seams of the
        // run's other part, just past the start angle. Thin is narrower at
        // the arc than a pixel, which is how far a seam reaches from its ray.
        let wide_slice = |s: &PieSlice| visible(s) && (s.end_angle - s.start_angle) * radius >= 1.0;
        let first_seam = match slices.iter().find(|s| visible(s)) {
            Some(first) if !wide_slice(first) => {
                slices.iter().rposition(wide_slice).map_or(0, |i| i + 1)
            }
            _ => 0,
        };
        let first_wedge = slices[..first_seam].iter().filter(|s| visible(s)).count();
        // Integer pre-test of a seam's start ray, so the seam's direction
        // is computed only next to it. With `L = |px| + |py|` and `S` the
        // wedge's start direction (scaled by 2^20), the seam's `along` and
        // `across` (from its own `cos`/`sin`, in f32) differ from
        // `dot(S, p) / 2^20` and `cross(S, p) / 2^20` by at most
        // `L * (seam_error + 3 * 2^-24)`, plus `L * start_shift / 2^20` where
        // the first wedge's start moved, and `seam_slack * L / 2^20`
        // bounds that. So a pixel that fails `dot > -slack * L` or
        // `|cross| <= 2^20 + slack * L` is not next to the seam. `None`:
        // no such bound (a backend far off, or a slice without a usable
        // wedge); every seam is then tested directly.
        let seam_slack: Option<i64> = if exact && seam_error <= 1.0 / 64.0 {
            Some((seam_error * DIRECTION_SCALE) as i64 + 4 + i64::from(start_shift))
        } else {
            None
        };
        // The nearest preceding visible slice of visible slice `i`, which
        // borders it.
        let prev_visible = |i: usize| {
            let n = slices.len();
            let mut prev = i;
            loop {
                prev = (prev + n - 1) % n;
                if visible(&slices[prev]) {
                    return prev;
                }
            }
        };

        // Squared distances (exact for integer offsets) inside which the
        // coverage is certain, so no square root is needed: full radial
        // coverage between `solid_in_sq` and `solid_out_sq`, the hole
        // below `hole_solid_sq`. The hole is the disc of radius
        // `inner - 1` drawn with coverage, i.e. distance at most
        // `inner - 0.5`.
        let solid_out_sq = if radius >= 1.0 {
            (radius - 1.0) * (radius - 1.0)
        } else {
            -1.0
        };
        let solid_in_sq = if inner > 0.0 {
            (inner + 1.0) * (inner + 1.0)
        } else {
            0.0
        };
        let hole_radius = inner - 1.0;
        let hole_solid_sq = if hole_radius >= 1.0 {
            (hole_radius - 1.0) * (hole_radius - 1.0)
        } else {
            -1.0
        };
        // Inside `mid` the hole edge blends against the hole color, beyond
        // it the arc against the background.
        let mid = (radius + inner) * 0.5;
        let mid_sq = mid * mid;

        // Radial part at squared distance `d2`: `None` inside the hole
        // (solid hole color), else the distance if it was taken and the
        // radial coverage.
        let radial_at = |d2: f32| -> Option<(Option<f32>, f32)> {
            if d2 < hole_solid_sq {
                return None;
            }
            if d2 <= solid_out_sq && d2 >= solid_in_sq {
                return Some((None, 1.0));
            }
            let d = aa_sqrt(d2);
            // Up to and including `inner - 0.5`, where the slices' coverage
            // is zero.
            if inner > 0.0 && d <= inner - 0.5 {
                return None;
            }
            let coverage = radial_coverage(d, radius, inner);
            // `d` is a little long, at some radii from about 350 by more than
            // half a pixel, which would leave pixels at the rim undrawn.
            // Their true coverage is `(rim_sq - d2) / (radius + 0.5 + d)`,
            // and `d` is `radius + 0.5` to well within a percent.
            if coverage <= 0.0 {
                let rim = radius + 0.5;
                let exact = (rim * rim - d2) / (2.0 * rim);
                if exact >= MIN_RIM_COVERAGE {
                    return Some((Some(d), exact.min(1.0)));
                }
            }
            Some((Some(d), coverage))
        };
        // Offset (dx, dy) in mathematical orientation (y up) for the wedge
        // test. The centre pixel goes with the direction just clockwise of
        // angle 0 (the slice that ends at angle 0 or spans it), as
        // `atan2(-0, 0)` placed it before.
        let wedge_point = |dx: i32, dy: i32| -> (i64, i64) {
            if dx == 0 && dy == 0 {
                (1 << 30, -1)
            } else {
                (dx as i64, -(dy as i64))
            }
        };

        // Final color of the pixel at screen offset (dx, dy) from the centre.
        let classify = |dx: i32, dy: i32| -> AaPixel<C> {
            let (fx, fy) = (dx as f32, dy as f32);
            let d2 = fx * fx + fy * fy;
            let Some((mut dist, radial)) = radial_at(d2) else {
                return AaPixel::Solid(hole_color);
            };

            // The last seam that covers the pixel wins, as when the seams
            // were drawn one over the other in slice order from `first_seam`
            // on (but see `base`).
            if has_seams && d2 >= lo_sq && d2 <= hi_sq {
                let mut hit = None;
                // Offset y up, and `L`, for the integer pre-test.
                let (px, py) = (dx as i64, -(dy as i64));
                let l1 = px.abs() + py.abs();
                // Index of the current visible slice's wedge.
                let mut k = first_wedge;
                let (before_first, from_first) = slices.split_at(first_seam);
                let order = (first_seam..).zip(from_first);
                for (i, slice) in order.chain((0..).zip(before_first)) {
                    if !visible(slice) {
                        continue;
                    }
                    if let Some(slack) = seam_slack {
                        if k == wedges.len() {
                            k = 0;
                        }
                        let s = wide(wedges[k].start);
                        k += 1;
                        let margin = slack * l1;
                        let dot = s.0 * px + s.1 * py;
                        let cross = s.0 * py - s.1 * px;
                        if dot <= -margin || cross.abs() > (1 << 20) + margin {
                            continue;
                        }
                    }
                    // Ahead along the start ray, within a pixel of its line.
                    let near = seam_near(slice.start_angle);
                    let along = fx * near.0 + fy * near.1;
                    let across = fx * near.1 - fy * near.0;
                    if along > 0.0 && (-1.0..=1.0).contains(&across) {
                        let d = *dist.get_or_insert_with(|| aa_sqrt(d2));
                        let seam = Seam::new(slice, color_of(i), color_of(prev_visible(i)));
                        let coverage = seam.coverage(fx, fy, d, radius, inner);
                        if coverage > 0.0 {
                            // After a slice less than a quarter of a pixel
                            // wide here, blend over what the earlier seams
                            // left: that slice's own color would hide them
                            // and fill a pixel it hardly covers.
                            let before = &slices[prev_visible(i)];
                            let thin = (before.end_angle - before.start_angle) * d < 0.25;
                            let base = match hit {
                                Some(AaPixel::Solid(color)) if thin => color,
                                Some(AaPixel::Blend { bg, fg, coverage }) if thin => {
                                    aa.mix(bg, fg, coverage)
                                }
                                _ => seam.prev,
                            };
                            hit = Some(AaPixel::over(base, seam.color, coverage));
                        }
                    }
                }
                if let Some(pixel) = hit {
                    return pixel;
                }
            }

            if radial <= 0.0 {
                return AaPixel::Empty;
            }
            let (px, py) = wedge_point(dx, dy);
            // The ray at angle 0 has no slice in the half-open test if an edge
            // just past 0 snaps onto it: the slice that starts there skips the
            // ray, and for the one that ends there it is the end ray. It goes
            // to the slice that ends there, as in the plain path.
            let slice_at = wedges.iter().rev().find(|w| w.contains_half_open(px, py));
            match slice_at.or_else(|| {
                if dx > 0 && dy == 0 {
                    wedges.iter().rev().find(|w| w.contains(px, py))
                } else {
                    None
                }
            }) {
                None => AaPixel::Empty,
                Some(w) => {
                    let background = if inner > 0.0 && d2 < mid_sq {
                        hole_color
                    } else {
                        aa.background
                    };
                    AaPixel::over(background, w.color, radial)
                }
            }
        };

        // Whether `classify` certainly draws the pixel (gives no `Empty`),
        // without the seam test: in the hole, or with radial coverage in a
        // slice, whatever the seams give. Most pixels are; for the others
        // `draw_aa_row` asks `classify`. The wedge that held the last such
        // pixel is tried first, as the next pixel of the row is mostly in
        // it too.
        let last_wedge = core::cell::Cell::new(0usize);
        let surely_drawn = |dx: i32, dy: i32| -> bool {
            let (fx, fy) = (dx as f32, dy as f32);
            let Some((_, radial)) = radial_at(fx * fx + fy * fy) else {
                return true;
            };
            if radial > 0.0 {
                let (px, py) = wedge_point(dx, dy);
                let hint = last_wedge.get();
                if wedges
                    .get(hint)
                    .is_some_and(|w| w.contains_half_open(px, py))
                {
                    return true;
                }
                if let Some(i) = wedges.iter().position(|w| w.contains_half_open(px, py)) {
                    last_wedge.set(i);
                    return true;
                }
            }
            false
        };

        let (cx, cy) = (center.x as i64, center.y as i64);
        // Rows and columns within `radius + 1` of the centre (coverage is
        // zero from `radius + 0.5`), clipped to the target.
        let reach = fitted_radius as i64 + 1;
        let limit = reach.saturating_mul(reach);
        let bounds = target.bounding_box();
        let (x_lo, y_lo) = (bounds.top_left.x as i64, bounds.top_left.y as i64);
        // `draw_aa_row` steps one past the last column in `i32`.
        let x_hi = (x_lo + bounds.size.width as i64 - 1).min(i32::MAX as i64 - 1);
        let y_hi = (y_lo + bounds.size.height as i64 - 1).min(i32::MAX as i64);
        let err = |_| ChartError::RenderingError;
        for y in (cy - reach).max(y_lo)..=(cy + reach).min(y_hi) {
            let dy = y - cy;
            let half = isqrt(limit.saturating_sub(dy.saturating_mul(dy)).max(0) as u64) as i64;
            let x_start = (cx - half).max(x_lo);
            let x_end = (cx + half).min(x_hi);
            if x_start > x_end {
                continue;
            }
            let dx = |x: i32| (x as i64 - cx) as i32;
            draw_aa_row(
                y as i32,
                x_start as i32,
                x_end as i32,
                &aa,
                target,
                |x| surely_drawn(dx(x), dy as i32),
                |x| classify(dx(x), dy as i32),
            )
            .map_err(err)?;
        }

        Ok(true)
    }
}

/// Pixels of an anti-aliased pie covered at least this much by its disc are
/// always drawn. Fainter ones at the rim may be left out where the approximate
/// square root puts them outside.
#[cfg(feature = "anti-aliasing")]
const MIN_RIM_COVERAGE: f32 = 0.125;

/// Fixed-point scale of the slice direction vectors (2^20).
///
/// Large enough to place a slice edge within a millionth of a radian, small
/// enough that an approximate `cos`/`sin` result near zero (for an edge on an
/// axis) rounds to exactly zero, so pixels on that axis count as on the edge.
const DIRECTION_SCALE: f32 = (1u32 << 20) as f32;

/// Edge angles closer than this (radians) to an axis lie on the axis.
const AXIS_SNAP: f32 = 2e-6;

/// One slice for the span fill: its edges as integer direction vectors.
#[derive(Debug, Clone, Copy)]
struct Wedge<C> {
    /// Start direction (x, y), y up, scaled by [`DIRECTION_SCALE`]. Each
    /// component is at most 2^20 in magnitude, so `i32` holds it exactly;
    /// the edge tests widen it to `i64`.
    start: (i32, i32),
    /// End direction, likewise.
    end: (i32, i32),
    kind: WedgeKind,
    /// The ray at angle 0 (`py == 0`, `px > 0`) is outside the wedge even
    /// where an edge lies on it: the slice's angle range neither starts at 0
    /// nor wraps past it (for example a last slice whose end, summed in
    /// floating point, falls just short of 2π). This keeps that ray with
    /// the first slice, as the angle comparison of earlier versions did.
    skips_zero_ray: bool,
    color: C,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WedgeKind {
    /// The whole disc (a single slice of 100%).
    Full,
    /// At most a half turn: inside both edge half-planes.
    Narrow,
    /// More than a half turn: inside either edge half-plane.
    Wide,
}

impl WedgeKind {
    /// The kind of a partial wedge from `start` to `end`, whose angle is at
    /// most a half turn if `short`. If the rounded directions are a hair more
    /// than a half turn apart it counts as wide all the same: the two edge
    /// half-planes would leave out the pixels between the edges' lines.
    fn between(start: (i32, i32), end: (i32, i32), short: bool) -> Self {
        let (s, e) = (wide(start), wide(end));
        let past_half = s.0 * e.0 + s.1 * e.1 < 0 && s.0 * e.1 - s.1 * e.0 < 0;
        if short && !past_half {
            Self::Narrow
        } else {
            Self::Wide
        }
    }
}

/// Make the first wedge start on the very edge where the last one ends.
///
/// Neighbouring slices share one edge angle, but the end of the last slice is
/// a sum of rounded spans, and can fall up to a few millionths of a radian
/// short of the start of the first. A pixel between those two edges would be
/// in no slice. The first wedge takes it: as later wedges win, moving its
/// start back changes no pixel that another one holds.
///
/// Returns the largest change of a component of the first wedge's start.
fn close_wheel<C: Copy>(wedges: &mut [Wedge<C>]) -> i32 {
    // If the first slice starts just past angle 0 and the last one ends just
    // short of it, both skip the ray at angle 0; the last one takes it.
    let ray_held = wedges.iter().any(|w| w.contains(1, 0));
    let [first, .., last] = wedges else {
        return 0;
    };
    if !ray_held {
        last.end = (1 << 20, 0);
        last.kind = WedgeKind::between(last.start, last.end, last.kind == WedgeKind::Narrow);
        last.skips_zero_ray = false;
    }
    let (end, start) = (wide(last.end), wide(first.start));
    let ahead = end.0 * start.0 + end.1 * start.1 > 0;
    if !ahead || end.0 * start.1 - end.1 * start.0 <= 0 {
        return 0;
    }
    let (dx, dy) = (last.end.0 - first.start.0, last.end.1 - first.start.1);
    first.start = last.end;
    first.kind = WedgeKind::between(first.start, first.end, first.kind == WedgeKind::Narrow);
    dx.abs().max(dy.abs())
}

impl<C: Copy> Wedge<C> {
    /// Build the wedge of `slice`; `None` if it covers nothing, or is too thin
    /// for its rounded edge directions to differ.
    fn new(slice: &PieSlice, color: C) -> Option<Self> {
        use core::f32::consts::TAU;
        let sweep = slice.end_angle - slice.start_angle;
        if !sweep.is_finite() || sweep <= 0.0 {
            return None;
        }
        if sweep >= TAU - 1e-4 {
            return Some(Self {
                start: (0, 0),
                end: (0, 0),
                kind: WedgeKind::Full,
                skips_zero_ray: false,
                color,
            });
        }
        let start = wrap_angle(slice.start_angle);
        let end = wrap_angle(slice.end_angle);
        let turn = if start <= end {
            end - start
        } else {
            end - start + TAU
        };
        if turn <= 0.0 {
            return None;
        }
        let short = turn <= core::f32::consts::PI;
        let from = narrow(direction(start));
        let to = narrow(direction(end));
        // Edges rounded onto each other, or past each other: the two
        // half-planes would take in the pixels behind the centre. The
        // neighbours, whose edges these are too, leave no gap here.
        let (s, e) = (wide(from), wide(to));
        if short && s.0 * e.0 + s.1 * e.1 > 0 && s.0 * e.1 - s.1 * e.0 <= 0 {
            return None;
        }
        Some(Self {
            start: from,
            end: to,
            kind: WedgeKind::between(from, to, short),
            skips_zero_ray: start <= end && start > 0.0,
            color,
        })
    }

    /// Whether the pixel at offset (`px`, `py`) from the centre (y up) lies
    /// in this wedge, edges included.
    #[inline]
    fn contains(&self, px: i64, py: i64) -> bool {
        if self.kind == WedgeKind::Full {
            return true;
        }
        if self.skips_zero_ray && py == 0 && px > 0 {
            return false;
        }
        // cross(start, p) >= 0: p is at or counter-clockwise of the start.
        let (start, end) = (wide(self.start), wide(self.end));
        let after_start = start.0 * py - start.1 * px >= 0;
        // cross(p, end) >= 0: p is at or clockwise of the end.
        let before_end = px * end.1 - py * end.0 >= 0;
        if self.kind == WedgeKind::Narrow {
            after_start && before_end
        } else {
            after_start || before_end
        }
    }

    /// Like [`contains`](Self::contains), but with the end ray left out
    /// (unless it is also the start ray): the angle range `[start, end)`.
    /// A pixel on the edge between two slices goes to the later one, and
    /// one on the ray where the last slice ends to the first.
    #[cfg(feature = "anti-aliasing")]
    #[inline]
    fn contains_half_open(&self, px: i64, py: i64) -> bool {
        if !self.contains(px, py) {
            return false;
        }
        if self.kind == WedgeKind::Full {
            return true;
        }
        let on_ray = |d: (i64, i64)| d.0 * py - d.1 * px == 0 && d.0 * px + d.1 * py > 0;
        !on_ray(wide(self.end)) || on_ray(wide(self.start))
    }
}

/// Remove the whole turns from a finite angle in degrees.
///
/// Done in degrees, where a turn is a whole number and the remainder is exact.
/// Angles of less than one turn either way are returned unchanged, others end
/// up in `[0, 360]`.
fn reduce_turns(degrees: f32) -> f32 {
    if degrees.abs() < 360.0 {
        return degrees;
    }
    let rest = degrees % 360.0;
    if rest < 0.0 {
        rest + 360.0
    } else {
        rest
    }
}

/// Wrap an angle in radians into `[0, 2π)` (bounded, for garbage input).
fn wrap_angle(angle: f32) -> f32 {
    use core::f32::consts::TAU;
    if !angle.is_finite() {
        return 0.0;
    }
    let mut a = angle;
    let mut guard = 0;
    while a >= TAU && guard < 64 {
        a -= TAU;
        guard += 1;
    }
    while a < 0.0 && guard < 128 {
        a += TAU;
        guard += 1;
    }
    if (0.0..TAU).contains(&a) {
        a
    } else {
        0.0
    }
}

/// Unit direction of `angle` (radians in `[0, 2π)`, y up), scaled by
/// [`DIRECTION_SCALE`] and rounded to integers.
///
/// The angle is reduced to `[0, π/4]` by quadrant and octant symmetry before
/// the [`Math`] backend's `cos`/`sin` are called, where every backend is
/// accurate; an angle on an axis gives an exact axis vector.
fn direction(angle: f32) -> (i64, i64) {
    use core::f32::consts::{FRAC_PI_2, FRAC_PI_4};
    let quadrant = ((angle / FRAC_PI_2) as i32).clamp(0, 4);
    let rest = (angle - quadrant as f32 * FRAC_PI_2).clamp(0.0, FRAC_PI_2);
    let cos_sin = |t: f32| {
        // On an axis (up to f32 rounding of the slice angles): exact, as
        // some backends give sin(0) a little above 0.
        if t < AXIS_SNAP {
            return (1.0, 0.0);
        }
        let t = t.to_number();
        (
            f32::from_number(Math::cos(t)).clamp(-1.0, 1.0),
            f32::from_number(Math::sin(t)).clamp(-1.0, 1.0),
        )
    };
    // (cos, sin) of `rest`.
    let (c, s) = if rest <= FRAC_PI_4 {
        cos_sin(rest)
    } else {
        let (c, s) = cos_sin(FRAC_PI_2 - rest);
        (s, c)
    };
    let (x, y) = match quadrant % 4 {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    };
    (
        round_i64(x * DIRECTION_SCALE),
        round_i64(y * DIRECTION_SCALE),
    )
}

/// A direction from [`direction`] as stored in a [`Wedge`]: its components
/// are within `±DIRECTION_SCALE` (2^20), so the conversion is exact.
fn narrow(d: (i64, i64)) -> (i32, i32) {
    debug_assert!(d.0.abs() <= 1 << 20 && d.1.abs() <= 1 << 20);
    (d.0 as i32, d.1 as i32)
}

/// A stored direction widened back for the edge cross products.
#[inline]
fn wide(d: (i32, i32)) -> (i64, i64) {
    (i64::from(d.0), i64::from(d.1))
}

/// Round half away from zero (no `f32::round` in `core`).
fn round_i64(v: f32) -> i64 {
    if v >= 0.0 {
        (v + 0.5) as i64
    } else {
        (v - 0.5) as i64
    }
}

/// Integer square root: the largest `n` with `n * n <= v`.
fn isqrt(v: u64) -> u64 {
    if v < 2 {
        return v;
    }
    // Newton's method from an upper bound; converges from above.
    let mut x = 1u64 << ((64 - v.leading_zeros()).div_ceil(2));
    loop {
        let next = (x + v / x) / 2;
        if next >= x {
            return x;
        }
        x = next;
    }
}

/// The final color of one pixel of the anti-aliased pie.
#[cfg(feature = "anti-aliasing")]
#[derive(Debug, Clone, Copy, PartialEq)]
enum AaPixel<C> {
    /// Not drawn.
    Empty,
    /// Fully covered: drawn in this color.
    Solid(C),
    /// `fg` blended over `bg` with `coverage` in `(0, 1)`.
    Blend { bg: C, fg: C, coverage: f32 },
}

#[cfg(feature = "anti-aliasing")]
impl<C: PixelColor> AaPixel<C> {
    /// `fg` over `bg` with `coverage`: empty, solid or blended.
    fn over(bg: C, fg: C, coverage: f32) -> Self {
        if coverage <= 0.0 {
            Self::Empty
        } else if coverage >= 1.0 {
            Self::Solid(fg)
        } else {
            Self::Blend { bg, fg, coverage }
        }
    }
}

/// Start direction (cos, -sin) of a slice starting at `start`, screen y
/// down, for the test of which pixels are next to its seam.
#[cfg(feature = "anti-aliasing")]
fn seam_near(start: f32) -> (f32, f32) {
    (
        f32::from_number(Math::cos(start.to_number())),
        -f32::from_number(Math::sin(start.to_number())),
    )
}

/// The seam at the start of one visible slice of the anti-aliased pie,
/// built for a pixel next to it (see [`seam_near`]).
#[cfg(feature = "anti-aliasing")]
#[derive(Debug, Clone, Copy)]
struct Seam<C> {
    /// The slice's edge lines; `None` for a full turn (no angular edge).
    edges: Option<SectorEdges>,
    /// This slice's color.
    color: C,
    /// The preceding visible slice's color, blended against.
    prev: C,
}

/// Unit edge directions of a slice (screen y down).
#[cfg(feature = "anti-aliasing")]
#[derive(Debug, Clone, Copy)]
struct SectorEdges {
    start: (f32, f32),
    end: (f32, f32),
    /// More than a half turn: the union of the two edge half-planes.
    union: bool,
}

#[cfg(feature = "anti-aliasing")]
impl<C: PixelColor> Seam<C> {
    /// The seam of a visible slice (`end_angle > start_angle`).
    fn new(slice: &PieSlice, color: C, prev: C) -> Self {
        use core::f32::consts::{PI, TAU};
        let start = slice.start_angle;
        let sweep = slice.end_angle - start;
        let edges = if sweep >= TAU {
            None
        } else {
            Some(SectorEdges {
                start: screen_direction(start),
                end: screen_direction(start + sweep),
                union: sweep > PI,
            })
        };
        Self { edges, color, prev }
    }

    /// Coverage by this slice of the pixel at screen offset (`dx`, `dy`)
    /// and distance `dist` from the centre: the radial coverage, limited
    /// by the angular coverage `(s + 0.5).clamp(0, 1)` from the signed
    /// distance `s` to each edge line (positive on the slice side;
    /// intersected for sweeps up to a half turn, united beyond).
    fn coverage(&self, dx: f32, dy: f32, dist: f32, radius: f32, inner: f32) -> f32 {
        let radial = radial_coverage(dist, radius, inner);
        if radial <= 0.0 {
            return 0.0;
        }
        let Some(e) = self.edges else {
            return radial;
        };
        let s_start = dx * e.start.1 - dy * e.start.0;
        let s_end = dy * e.end.0 - dx * e.end.1;
        let c_start = (s_start + 0.5).clamp(0.0, 1.0);
        let c_end = (s_end + 0.5).clamp(0.0, 1.0);
        let angular = if e.union {
            c_start.max(c_end)
        } else {
            c_start.min(c_end)
        };
        radial.min(angular)
    }
}

/// Coverage of a pixel at `dist` from the centre by the ring between
/// `inner` (no hole if not positive) and `radius`: unit-slope ramps across
/// both edges, as in [`crate::render::aa::draw_aa_ring`].
#[cfg(feature = "anti-aliasing")]
fn radial_coverage(dist: f32, radius: f32, inner: f32) -> f32 {
    let outer = (radius + 0.5 - dist).clamp(0.0, 1.0);
    if inner <= 0.0 {
        outer
    } else {
        outer.min((dist - inner + 0.5).clamp(0.0, 1.0))
    }
}

/// Square root as the anti-aliasing renderer takes it: the [`Math`]
/// backend's estimate refined by one Newton-Raphson step.
#[cfg(feature = "anti-aliasing")]
fn aa_sqrt(x: f32) -> f32 {
    let estimate = f32::from_number(Math::sqrt(x.to_number()));
    if estimate <= f32::EPSILON {
        return 0.0;
    }
    0.5 * (estimate + x / estimate)
}

/// Unit direction of `angle` on screen (y down), renormalised as the
/// approximate backends are a little off unit length.
#[cfg(feature = "anti-aliasing")]
fn screen_direction(angle: f32) -> (f32, f32) {
    let x = f32::from_number(Math::cos(angle.to_number()));
    let y = -f32::from_number(Math::sin(angle.to_number()));
    let len = aa_sqrt(x * x + y * y);
    if len <= f32::EPSILON {
        (1.0, 0.0)
    } else {
        (x / len, y / len)
    }
}

/// Draw row `y`, columns `x0..=x1` (already clipped), from the color
/// `pixel(x)` of each pixel. `surely_drawn(x)` is a cheaper test that may
/// only be true where `pixel(x)` is not [`AaPixel::Empty`].
///
/// Each span of drawn pixels in the row is one `fill_contiguous` of height
/// 1 whose color iterator yields each pixel's solid or blended color;
/// empty pixels are skipped and end a span. The span's extent is found
/// first, as the call needs it, by `surely_drawn` or else `pixel`; `pixel`
/// then runs once more per drawn pixel for its color. No row buffer is
/// kept.
#[cfg(feature = "anti-aliasing")]
fn draw_aa_row<C, D, G, F>(
    y: i32,
    x0: i32,
    x1: i32,
    aa: &crate::render::aa::AntiAlias<C>,
    target: &mut D,
    surely_drawn: G,
    pixel: F,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
    G: Fn(i32) -> bool,
    F: Fn(i32) -> AaPixel<C>,
{
    // One span, `start..end`, as one call.
    let mut fill = |start: i32, end: i32| {
        let span = Rectangle::new(Point::new(start, y), Size::new((end - start) as u32, 1));
        target.fill_contiguous(
            &span,
            (start..end).map(|px| match pixel(px) {
                AaPixel::Solid(color) => color,
                AaPixel::Blend { bg, fg, coverage } => aa.mix(bg, fg, coverage),
                // Not reached: the span has no empty pixel.
                AaPixel::Empty => {
                    debug_assert!(false, "empty pixel in a span");
                    aa.background
                }
            }),
        )
    };
    // The start of the span the pixels so far belong to, if any.
    let mut start = None;
    for x in x0..=x1 {
        let drawn = surely_drawn(x) || pixel(x) != AaPixel::Empty;
        match (drawn, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                fill(s, x)?;
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        fill(s, x1 + 1)?;
    }
    Ok(())
}

impl<C: PixelColor> Default for PieChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new(Point::new(50, 50), 40)
    }
}

impl<C: PixelColor> Chart<C> for PieChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Data = crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>;
    type Config = ChartConfig<C>;

    fn draw<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
        Self::Data: DataSeries,
        <Self::Data as DataSeries>::Item: DataPoint,
        <<Self::Data as DataSeries>::Item as DataPoint>::Y: Into<f32> + Copy + PartialOrd,
    {
        if data.is_empty() {
            return Err(ChartError::InsufficientData);
        }

        // Draw background if specified
        if let Some(bg_color) = config.background_color {
            // Only the part that a fill can reach near the `i32` limits.
            if let Some(area) = drawable_rect(viewport, target.bounding_box()) {
                area.into_styled(PrimitiveStyle::with_fill(bg_color))
                    .draw(target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }

        // Calculate the actual center position within the viewport
        let title_height = if config.title.is_some() { 30 } else { 0 };
        let available_height = viewport.size.height.saturating_sub(title_height);

        // Center the pie chart in the available space
        let center_x = viewport
            .top_left
            .x
            .saturating_add((viewport.size.width / 2) as i32);
        let center_y = viewport
            .top_left
            .y
            .saturating_add(title_height as i32)
            .saturating_add((available_height / 2) as i32);
        let actual_center = Point::new(center_x, center_y);

        // Calculate slices
        let slices = self.calculate_slices(data)?;

        // Keep the pie inside the viewport, below the title.
        let area_top = viewport.top_left.y as i64 + title_height as i64;
        if let Some(radius) = self.fitted_radius(actual_center, viewport, area_top) {
            // Anti-aliased path (feature-gated); draws slices and donut hole.
            #[cfg(feature = "anti-aliasing")]
            let drew_anti_aliased = self.draw_slices_anti_aliased(
                actual_center,
                radius,
                &slices,
                config.background_color,
                target,
            )?;
            #[cfg(not(feature = "anti-aliasing"))]
            let drew_anti_aliased = false;

            if !drew_anti_aliased {
                self.draw_slices_plain(actual_center, radius, &slices, target)?;

                // Draw donut center if applicable
                self.draw_donut_center(actual_center, radius, config.background_color, target)?;
            }
        } else if self.style.colors.is_empty() {
            // Report it in a viewport of any size.
            return Err(ChartError::InvalidConfiguration);
        }

        // Draw title if present
        // A viewport too low for its rows gets none; a title wider than the
        // viewport may still reach past its sides.
        let holds_title = viewport.size.width > 0 && viewport.size.height >= TITLE_BOTTOM;
        if let Some(title) = config.title.as_ref().filter(|_| holds_title) {
            // Copies here and in `colors` let builds without a title drop
            // the text code and the font.
            let title = title.clone();
            Self::draw_title(&title, config.background_color, viewport, target)?;
        }

        Ok(())
    }
}

impl<C: PixelColor> Default for PieChartStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        let mut colors = Vec::new();
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::BLUE.into());
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::RED.into());
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::GREEN.into());
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::YELLOW.into());
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::MAGENTA.into());
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::CYAN.into());

        Self {
            colors,
            border: None,
            labels: LabelStyle::default(),
            start_angle: DEFAULT_START_ANGLE,
            donut_inner_radius: None,
            #[cfg(feature = "anti-aliasing")]
            anti_alias: None,
        }
    }
}

impl Default for LabelStyle {
    fn default() -> Self {
        Self {
            visible: false,
            show_percentage: true,
            show_values: false,
            offset: 10,
        }
    }
}

/// Builder for pie charts
#[derive(Debug)]
pub struct PieChartBuilder<C: PixelColor> {
    style: PieChartStyle<C>,
    config: ChartConfig<C>,
    center: Point,
    radius: u32,
    /// Hole size as a percentage of the radius, resolved by `build()`.
    donut_percentage: Option<u32>,
}

impl<C: PixelColor> PieChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new pie chart builder
    pub fn new() -> Self {
        Self {
            style: PieChartStyle::default(),
            config: ChartConfig::default(),
            center: Point::new(50, 50),
            radius: 40,
            donut_percentage: None,
        }
    }

    /// Set the stored center point
    ///
    /// This does not move the pie: it is always centred in the viewport
    /// passed to [`draw`](Chart::draw).
    pub fn center(mut self, center: Point) -> Self {
        self.center = center;
        self
    }

    /// Set the radius
    ///
    /// [`draw`](Chart::draw) uses less if the viewport is too small for it.
    pub fn radius(mut self, radius: u32) -> Self {
        self.radius = radius;
        self
    }

    /// Set slice colors
    pub fn colors(self, colors: &[C]) -> Self {
        let mut style = self.style;
        style.colors.clear();
        for &color in colors {
            if style.colors.push(color).is_err() {
                break; // Reached capacity
            }
        }
        Self { style, ..self }
    }

    /// Set the starting angle in degrees; see [`PieChartStyle::start_angle`]
    pub fn start_angle(mut self, angle: f32) -> Self {
        self.style.start_angle = angle;
        self
    }

    /// Make this a donut chart with the specified inner radius
    ///
    /// An inner radius equal to or above the outer radius draws a thin ring;
    /// see [`PieChartStyle::donut_inner_radius`].
    ///
    /// Replaces an earlier [`donut_percentage`](Self::donut_percentage).
    pub fn donut(mut self, inner_radius: u32) -> Self {
        self.donut_percentage = None;
        self.style.donut_inner_radius = Some(inner_radius);
        self
    }

    /// Make this a donut chart with inner radius as percentage of outer radius
    ///
    /// [`build`](ChartBuilder::build) applies the percentage to the final
    /// radius, so this may come before or after [`radius`](Self::radius).
    /// Replaces an earlier [`donut`](Self::donut). A later
    /// [`PieChart::set_radius`] does not resize the hole.
    ///
    /// # Arguments
    /// * `percentage` - Inner radius as percentage (0-100) of the outer radius;
    ///   100 draws a thin ring (see [`PieChartStyle::donut_inner_radius`])
    ///
    /// # Examples
    /// ```rust
    /// # use embedded_charts::prelude::*;
    /// # use embedded_graphics::pixelcolor::Rgb565;
    /// # fn test() -> Result<(), embedded_charts::error::ChartError> {
    /// // Create a balanced donut chart (40% inner radius)
    /// let chart = PieChart::builder()
    ///     .radius(100)
    ///     .donut_percentage(40) // Inner radius will be 40 pixels
    ///     .colors(&[Rgb565::BLUE, Rgb565::RED])
    ///     .build()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn donut_percentage(mut self, percentage: u32) -> Self {
        self.donut_percentage = Some(percentage.min(100)); // Cap at 100%
        self
    }

    /// Make this a balanced donut chart with 50% inner radius
    ///
    /// This is a convenience method for creating visually balanced donut charts
    /// that work well across different display sizes.
    ///
    /// # Examples
    /// ```rust
    /// # use embedded_charts::prelude::*;
    /// # use embedded_graphics::pixelcolor::Rgb565;
    /// # fn test() -> Result<(), embedded_charts::error::ChartError> {
    /// let chart = PieChart::builder()
    ///     .radius(80)
    ///     .balanced_donut() // Inner radius will be 40 pixels (50%)
    ///     .colors(&[Rgb565::BLUE, Rgb565::RED])
    ///     .build()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn balanced_donut(self) -> Self {
        self.donut_percentage(50)
    }

    /// Make this a thin donut chart with 25% inner radius
    ///
    /// Thin donuts emphasize the data segments while still providing
    /// some center space. Good for detailed data analysis.
    pub fn thin_donut(self) -> Self {
        self.donut_percentage(25)
    }

    /// Make this a thick donut chart with 75% inner radius
    ///
    /// Thick donuts maximize center space for displaying additional
    /// information like totals or status indicators.
    pub fn thick_donut(self) -> Self {
        self.donut_percentage(75)
    }

    /// Set the border style for slices
    ///
    /// The style is stored, but slice borders are not drawn.
    pub fn with_border(mut self, border: BorderStyle<C>) -> Self {
        self.style.border = Some(border);
        self
    }

    /// Configure labels
    ///
    /// The style is stored, but labels are not drawn.
    pub fn labels(mut self, labels: LabelStyle) -> Self {
        self.style.labels = labels;
        self
    }

    /// Set the chart title
    ///
    /// At most 64 bytes are kept: a longer title is cut at the last character
    /// boundary that fits.
    pub fn with_title(mut self, title: &str) -> Self {
        self.config.title = Some(shortened_title(title));
        self
    }

    /// Set the background color
    pub fn background_color(mut self, color: C) -> Self {
        self.config.background_color = Some(color);
        self
    }

    /// Draw slices anti-aliased, blending the outer arc against
    /// `background` (the color the chart is drawn over). Requires the
    /// `anti-aliasing` feature; see [`PieChartStyle::anti_alias`] for what
    /// is blended against what. Slice outlines are not drawn.
    #[cfg(feature = "anti-aliasing")]
    pub fn anti_alias(mut self, background: C) -> Self
    where
        C: Into<embedded_graphics::pixelcolor::Rgb888>,
        embedded_graphics::pixelcolor::Rgb888: Into<C>,
    {
        self.style.anti_alias = Some(crate::render::aa::AntiAlias::over(background));
        self
    }
}

impl<C: PixelColor> ChartBuilder<C> for PieChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Chart = PieChart<C>;
    type Error = ChartError;

    fn build(mut self) -> Result<Self::Chart, Self::Error> {
        if let Some(percentage) = self.donut_percentage {
            let inner_radius = (self.radius as f32 * percentage as f32 / 100.0) as u32;
            self.style.donut_inner_radius = Some(inner_radius);
        }
        Ok(PieChart {
            style: self.style,
            config: self.config,
            center: self.center,
            radius: self.radius,
        })
    }
}

impl<C: PixelColor> Default for PieChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    fn test_pie_chart_creation() {
        let chart: PieChart<Rgb565> = PieChart::new(Point::new(100, 100), 50);
        assert_eq!(chart.center(), Point::new(100, 100));
        assert_eq!(chart.radius(), 50);
        assert!(chart.style().donut_inner_radius.is_none());
    }

    #[test]
    fn test_pie_chart_builder() {
        let chart: PieChart<Rgb565> = PieChart::builder()
            .center(Point::new(150, 150))
            .radius(60)
            .colors(&[Rgb565::RED, Rgb565::BLUE, Rgb565::GREEN])
            .start_angle(90.0)
            .donut(20)
            .with_title("Test Pie Chart")
            .build()
            .unwrap();

        assert_eq!(chart.center(), Point::new(150, 150));
        assert_eq!(chart.radius(), 60);
        assert_eq!(chart.style().colors.len(), 3);
        assert_eq!(chart.style().start_angle, 90.0);
        assert_eq!(chart.style().donut_inner_radius, Some(20));
        assert_eq!(
            chart.config().title.as_ref().map(|s| s.as_str()),
            Some("Test Pie Chart")
        );
    }

    #[test]
    fn test_label_style() {
        let labels = LabelStyle {
            visible: true,
            show_percentage: true,
            show_values: false,
            offset: 15,
        };

        assert!(labels.visible);
        assert!(labels.show_percentage);
        assert!(!labels.show_values);
        assert_eq!(labels.offset, 15);
    }

    #[test]
    fn test_pie_slice() {
        let slice = PieSlice {
            start_angle: 0.0,
            end_angle: core::f32::consts::PI / 2.0,
            value: 25.0,
            percentage: 25.0,
        };

        assert_eq!(slice.value, 25.0);
        assert_eq!(slice.percentage, 25.0);
        assert_eq!(slice.start_angle, 0.0);
    }

    #[test]
    fn test_donut_percentage() {
        // Test 50% donut
        let chart: PieChart<Rgb565> = PieChart::builder()
            .radius(100)
            .donut_percentage(50)
            .build()
            .unwrap();

        assert_eq!(chart.style().donut_inner_radius, Some(50));

        // Test 25% donut
        let chart: PieChart<Rgb565> = PieChart::builder()
            .radius(80)
            .donut_percentage(25)
            .build()
            .unwrap();

        assert_eq!(chart.style().donut_inner_radius, Some(20));

        // Test percentage cap at 100%
        let chart: PieChart<Rgb565> = PieChart::builder()
            .radius(60)
            .donut_percentage(150) // Should be capped at 100%
            .build()
            .unwrap();

        assert_eq!(chart.style().donut_inner_radius, Some(60));
    }

    #[test]
    fn test_donut_convenience_methods() {
        // Test balanced donut (50%)
        let chart: PieChart<Rgb565> = PieChart::builder()
            .radius(100)
            .balanced_donut()
            .build()
            .unwrap();

        assert_eq!(chart.style().donut_inner_radius, Some(50));

        // Test thin donut (25%)
        let chart: PieChart<Rgb565> = PieChart::builder().radius(80).thin_donut().build().unwrap();

        assert_eq!(chart.style().donut_inner_radius, Some(20));

        // Test thick donut (75%)
        let chart: PieChart<Rgb565> = PieChart::builder()
            .radius(60)
            .thick_donut()
            .build()
            .unwrap();

        assert_eq!(chart.style().donut_inner_radius, Some(45));
    }

    #[test]
    fn test_isqrt() {
        for v in 0u64..20_000 {
            let n = isqrt(v);
            assert!(n * n <= v && (n + 1) * (n + 1) > v, "v={v}");
        }
        assert_eq!(isqrt(u64::MAX), u32::MAX as u64);
    }

    #[test]
    fn test_direction_on_axes_is_exact() {
        use core::f32::consts::{FRAC_PI_2, PI};
        let one = DIRECTION_SCALE as i64;
        assert_eq!(direction(0.0), (one, 0));
        assert_eq!(direction(FRAC_PI_2), (0, one));
        assert_eq!(direction(PI), (-one, 0));
        assert_eq!(direction(3.0 * FRAC_PI_2), (0, -one));
    }

    #[cfg(any(
        feature = "anti-aliasing",
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    fn slice(start: f32, end: f32) -> PieSlice {
        PieSlice {
            start_angle: start,
            end_angle: end,
            value: 1.0,
            percentage: 0.0,
        }
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn test_wedge_half_open() {
        use core::f32::consts::{FRAC_PI_2, PI, TAU};
        // Quarter 0..π/2: start ray in, end ray out, centre direction in.
        let q = Wedge::new(&slice(0.0, FRAC_PI_2), ()).unwrap();
        assert!(q.contains_half_open(5, 0) && q.contains_half_open(5, 5));
        assert!(q.contains(0, 5) && !q.contains_half_open(0, 5));
        // Last slice ending at 2π leaves the zero ray to the first slice.
        let last = Wedge::new(&slice(PI, TAU), ()).unwrap();
        assert!(last.contains_half_open(-5, 0) && !last.contains_half_open(5, 0));
        assert!(last.contains_half_open(1 << 30, -1));
        // A full turn has no edges.
        let full = Wedge::new(&slice(0.0, TAU), ()).unwrap();
        assert!(full.contains_half_open(5, 0));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn test_aa_mix_blends_like_renderer() {
        use crate::render::aa::AntiAlias;
        use embedded_graphics::pixelcolor::Rgb888;
        let aa = AntiAlias::over(Rgb888::BLACK);
        // blend() in render::aa: bg + (fg - bg) * t, rounded.
        let mix = |t: f32| (255.0 * t + 0.5) as u8;
        for t in [1e-3, 0.1, 0.25, 0.3, 0.5, 0.5001, 0.75, 0.999] {
            let c = aa.mix(Rgb888::BLACK, Rgb888::WHITE, t);
            let want = mix(t);
            for ch in [c.r(), c.g(), c.b()] {
                assert!(ch.abs_diff(want) <= 1, "t={t}: {c:?}, want {want}");
            }
        }
        // Against another background.
        let c = aa.mix(Rgb888::new(0, 0, 200), Rgb888::new(200, 0, 0), 0.5);
        assert_eq!(c, Rgb888::new(100, 0, 100));
    }

    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    #[test]
    fn test_wedge_containment() {
        use core::f32::consts::{FRAC_PI_2, PI, TAU};
        // Quarter: 0..π/2, edges included.
        let q = Wedge::new(&slice(0.0, FRAC_PI_2), ()).unwrap();
        assert!(q.contains(5, 5) && q.contains(5, 0) && q.contains(0, 5));
        assert!(!q.contains(-5, 5) && !q.contains(5, -1) && !q.contains(-5, -5));
        // More than a half turn: 0..3π/2 (everything but the lower right).
        let w = Wedge::new(&slice(0.0, 3.0 * FRAC_PI_2), ()).unwrap();
        assert_eq!(w.kind, WedgeKind::Wide);
        assert!(w.contains(5, 5) && w.contains(-5, 5) && w.contains(-5, -5));
        assert!(w.contains(0, -5) && !w.contains(5, -5));
        // Wrapping past angle 0: 3π/2..2π+π/4.
        let r = Wedge::new(&slice(3.0 * FRAC_PI_2, TAU + PI / 4.0), ()).unwrap();
        assert!(r.contains(5, 0) && r.contains(5, -5) && r.contains(5, 4));
        assert!(!r.contains(-5, 5) && !r.contains(-5, -5));
        // A full turn is the whole disc; an empty slice is nothing.
        assert!(Wedge::new(&slice(0.0, TAU), ()).unwrap().contains(-3, 7));
        assert!(Wedge::new(&slice(1.0, 1.0), ()).is_none());
    }

    #[test]
    fn test_donut_vs_regular_pie() {
        // Regular pie chart (no donut)
        let pie: PieChart<Rgb565> = PieChart::builder().radius(50).build().unwrap();

        assert_eq!(pie.style().donut_inner_radius, None);

        // Donut chart
        let donut: PieChart<Rgb565> = PieChart::builder().radius(50).donut(20).build().unwrap();

        assert_eq!(donut.style().donut_inner_radius, Some(20));
    }
}
