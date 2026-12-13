//! Pie chart implementation.

use crate::chart::traits::{Chart, ChartBuilder, ChartConfig};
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

/// Pie chart implementation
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
    pub start_angle: f32,
    /// Inner radius for donut charts (None = full pie)
    pub donut_inner_radius: Option<u32>,
    /// Anti-aliased slice rendering (requires the `anti-aliasing` feature).
    ///
    /// When set, slices are drawn with per-pixel coverage blending:
    ///
    /// - the outer arc of every slice is blended against the configured
    ///   [`AntiAlias`](crate::render::aa::AntiAlias) background;
    /// - the donut-hole edge is blended between the slice color and the
    ///   hole color (the chart background color, or white if none is set,
    ///   as with anti-aliasing off);
    /// - the radial edges between neighbouring slices are blended between
    ///   the two slice colors (not against the background, so no seam
    ///   shows between slices).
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

    /// Set the center point
    pub fn set_center(&mut self, center: Point) {
        self.center = center;
    }

    /// Get the center point
    pub fn center(&self) -> Point {
        self.center
    }

    /// Set the radius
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

        // Calculate total value
        let total: f32 = data
            .iter()
            .map(|point| point.y())
            .filter(|&value: &f32| value >= 0.0) // Only positive values
            .sum();

        if total <= 0.0 {
            return Err(ChartError::InsufficientData);
        }

        // Convert start angle to radians
        let start_angle_rad = self.style.start_angle.to_radians();
        let mut current_angle = start_angle_rad;

        // Create slices
        for point in data.iter() {
            let value: f32 = point.y();
            if value < 0.0 {
                continue; // Skip negative values
            }

            let percentage = value / total;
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
    /// math (`dx² + dy² <= r² + r`, i.e. distance at most `r + 0.5`, the
    /// exact centre pixel left out). The slice of a pixel is decided with
    /// integer cross products against each slice's start and end direction
    /// vectors, computed once per slice; no trigonometry or square root runs
    /// per pixel. A run of pixels of one colour is emitted as one
    /// [`DrawTarget::fill_solid`] call of height 1.
    ///
    /// Slice bounds are inclusive at both ends and, where slices touch, the
    /// later slice wins, as when each slice was drawn over the previous one.
    fn draw_slices_plain<D>(&self, slices: &[PieSlice], target: &mut D) -> ChartResult<()>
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

        let (cx, cy) = (self.center.x as i64, self.center.y as i64);
        let r = self.radius as i64;
        // Pixels whose centre is within `r + 0.5` of the centre.
        let limit = r.saturating_mul(r).saturating_add(r);

        // Rows and columns inside the target (and, as before, never at
        // negative coordinates).
        let bounds = target.bounding_box();
        let (x_lo, y_lo) = (
            (bounds.top_left.x as i64).max(0),
            (bounds.top_left.y as i64).max(0),
        );
        let x_hi = bounds.top_left.x as i64 + bounds.size.width as i64 - 1;
        let y_hi = bounds.top_left.y as i64 + bounds.size.height as i64 - 1;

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
                        None
                    } else {
                        wedges
                            .iter()
                            .rev()
                            .find(|w| w.contains(px, py))
                            .map(|w| w.color)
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

    /// Draw the center circle for donut charts
    fn draw_donut_center<D>(&self, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if let Some(inner_radius) = self.style.donut_inner_radius {
            // Use background color if available, otherwise use white as default
            let center_color = self
                .config
                .background_color
                .unwrap_or_else(|| embedded_graphics::pixelcolor::Rgb565::WHITE.into());

            let fill_style = PrimitiveStyle::with_fill(center_color);
            Circle::new(
                Point::new(
                    self.center.x - inner_radius as i32,
                    self.center.y - inner_radius as i32,
                ),
                inner_radius * 2,
            )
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
    /// Three passes, all centred on `self.center` (the drawing centre):
    ///
    /// 1. Each slice is drawn as a ring through a crisp angular filter, so
    ///    every pixel belongs to exactly one slice and only the radial
    ///    coverage (outer arc against the background, hole edge against
    ///    the hole color) is blended.
    /// 2. The donut hole interior is filled with the hole color.
    /// 3. The seam at the start of each slice is redrawn as a sector
    ///    blended against the preceding slice's color, restricted to
    ///    pixels next to that seam and clear of the arc and hole edges.
    #[cfg(feature = "anti-aliasing")]
    fn draw_slices_anti_aliased<D>(&self, slices: &[PieSlice], target: &mut D) -> ChartResult<bool>
    where
        D: DrawTarget<Color = C>,
    {
        use crate::render::aa::{draw_aa_ring, fill_aa_circle, fill_aa_sector};
        use core::f32::consts::TAU;

        let aa = match self.style.anti_alias {
            Some(aa) => aa,
            None => return Ok(false),
        };
        if self.style.colors.is_empty() {
            return Err(ChartError::InvalidConfiguration);
        }
        let colors = &self.style.colors;
        let color_of = |i: usize| colors[i % colors.len()];

        let (cx, cy) = (self.center.x, self.center.y);
        let center = (cx as f32, cy as f32);
        let radius = self.radius as f32;
        let inner = self.style.donut_inner_radius.unwrap_or(0) as f32;
        let hole_color = self
            .config
            .background_color
            .unwrap_or_else(|| embedded_graphics::pixelcolor::Rgb565::WHITE.into());
        let offset = move |p: Point| ((p.x - cx) as f32, (p.y - cy) as f32);
        let dist_sq = move |p: Point| {
            let (dx, dy) = offset(p);
            dx * dx + dy * dy
        };
        let err = |_| ChartError::RenderingError;

        // Normalised start angle and sweep of each slice.
        let mut spans: Vec<(f32, f32), 16> = Vec::new();
        for slice in slices {
            let sweep = slice.end_angle - slice.start_angle;
            let sweep = if sweep.is_finite() {
                sweep.max(0.0)
            } else {
                0.0
            };
            spans
                .push((normalize_angle(slice.start_angle), sweep))
                .map_err(|_| ChartError::MemoryFull)?;
        }

        // Pass 1: radially anti-aliased slices with crisp angular bounds.
        for (i, &(start, sweep)) in spans.iter().enumerate() {
            if sweep <= 0.0 {
                continue;
            }
            let color = color_of(i);
            let in_slice = move |p: Point| {
                if sweep >= TAU - 1e-4 {
                    return true;
                }
                let (dx, dy) = offset(p);
                let angle = f32::from_number(Math::atan2((-dy).to_number(), dx.to_number()));
                normalize_angle(angle - start) < sweep
            };
            if inner > 0.0 {
                // Split at mid-band: the outer arc blends against the
                // background, the hole edge against the hole color.
                let mid = (radius + inner) * 0.5;
                let mid_sq = mid * mid;
                draw_aa_ring(
                    center,
                    radius,
                    inner,
                    color,
                    &aa,
                    &mut PixelFilter::new(target, |p| dist_sq(p) >= mid_sq && in_slice(p)),
                )
                .map_err(err)?;
                draw_aa_ring(
                    center,
                    radius,
                    inner,
                    color,
                    &aa.with_background(hole_color),
                    &mut PixelFilter::new(target, |p| dist_sq(p) < mid_sq && in_slice(p)),
                )
                .map_err(err)?;
            } else {
                draw_aa_ring(
                    center,
                    radius,
                    0.0,
                    color,
                    &aa,
                    &mut PixelFilter::new(target, in_slice),
                )
                .map_err(err)?;
            }
        }

        // Pass 2: the hole interior. A disc of radius `inner - 1` covers
        // exactly the pixels the rings left untouched (distance below
        // `inner - 0.5`); blending hole against hole keeps them solid.
        if inner > 0.0 {
            fill_aa_circle(
                center,
                inner - 1.0,
                hole_color,
                &aa.with_background(hole_color),
                target,
            )
            .map_err(err)?;
        }

        // Pass 3: blend each seam between the two slice colors.
        let visible = spans.iter().filter(|s| s.1 > 0.0).count();
        if visible < 2 {
            return Ok(true);
        }
        // Only where radial coverage is full, so the arc and hole edges
        // from pass 1 are kept; the exact center pixel is left alone.
        let lo = if inner > 0.0 { inner + 0.5 } else { 1.0 };
        let hi = radius - 0.5;
        if hi < lo {
            return Ok(true);
        }
        let (lo_sq, hi_sq) = (lo * lo, hi * hi);
        let n = spans.len();
        for (i, &(_, sweep)) in spans.iter().enumerate() {
            if sweep <= 0.0 {
                continue;
            }
            // The nearest preceding visible slice borders this one.
            let mut prev = i;
            loop {
                prev = (prev + n - 1) % n;
                if spans[prev].1 > 0.0 {
                    break;
                }
            }
            let slice = &slices[i];
            let (sx, sy) = (
                f32::from_number(Math::cos(slice.start_angle.to_number())),
                -f32::from_number(Math::sin(slice.start_angle.to_number())),
            );
            let near_seam = move |p: Point| {
                let d2 = dist_sq(p);
                if d2 < lo_sq || d2 > hi_sq {
                    return false;
                }
                let (dx, dy) = offset(p);
                // Ahead along the start ray, within a pixel of its line.
                let along = dx * sx + dy * sy;
                let across = dx * sy - dy * sx;
                along > 0.0 && (-1.0..=1.0).contains(&across)
            };
            fill_aa_sector(
                center,
                radius,
                inner,
                slice.start_angle,
                slice.end_angle,
                color_of(i),
                &aa.with_background(color_of(prev)),
                &mut PixelFilter::new(target, near_seam),
            )
            .map_err(err)?;
        }

        Ok(true)
    }
}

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
    /// Start direction (x, y), y up, scaled by [`DIRECTION_SCALE`].
    start: (i64, i64),
    /// End direction, likewise.
    end: (i64, i64),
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

impl<C: Copy> Wedge<C> {
    /// Build the wedge of `slice`; `None` if it covers nothing.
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
        let kind = if turn <= core::f32::consts::PI {
            WedgeKind::Narrow
        } else {
            WedgeKind::Wide
        };
        Some(Self {
            start: direction(start),
            end: direction(end),
            kind,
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
        let after_start = self.start.0 * py - self.start.1 * px >= 0;
        // cross(p, end) >= 0: p is at or clockwise of the end.
        let before_end = px * self.end.1 - py * self.end.0 >= 0;
        if self.kind == WedgeKind::Narrow {
            after_start && before_end
        } else {
            after_start || before_end
        }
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

/// Normalise an angle in radians to `[0, 2π)` (bounded, for garbage input).
#[cfg(feature = "anti-aliasing")]
fn normalize_angle(angle: f32) -> f32 {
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

/// A draw target that forwards only the pixels `keep` accepts.
#[cfg(feature = "anti-aliasing")]
struct PixelFilter<'a, D, F> {
    target: &'a mut D,
    keep: F,
}

#[cfg(feature = "anti-aliasing")]
impl<'a, D, F> PixelFilter<'a, D, F> {
    fn new(target: &'a mut D, keep: F) -> Self {
        Self { target, keep }
    }
}

#[cfg(feature = "anti-aliasing")]
impl<D: DrawTarget, F> Dimensions for PixelFilter<'_, D, F> {
    fn bounding_box(&self) -> Rectangle {
        self.target.bounding_box()
    }
}

#[cfg(feature = "anti-aliasing")]
impl<D: DrawTarget, F: Fn(Point) -> bool> DrawTarget for PixelFilter<'_, D, F> {
    type Color = D::Color;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let keep = &self.keep;
        self.target
            .draw_iter(pixels.into_iter().filter(|Pixel(p, _)| keep(*p)))
    }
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
            Rectangle::new(viewport.top_left, viewport.size)
                .into_styled(PrimitiveStyle::with_fill(bg_color))
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
        }

        // Calculate the actual center position within the viewport
        let title_height = if config.title.is_some() { 30 } else { 0 };
        let available_height = viewport.size.height.saturating_sub(title_height);

        // Center the pie chart in the available space
        let center_x = viewport.top_left.x + (viewport.size.width as i32) / 2;
        let center_y = viewport.top_left.y + title_height as i32 + (available_height as i32) / 2;
        let actual_center = Point::new(center_x, center_y);

        // Create a temporary pie chart with the calculated center for drawing
        let mut chart_for_drawing = self.clone();
        chart_for_drawing.center = actual_center;

        // Calculate slices
        let slices = chart_for_drawing.calculate_slices(data)?;

        // Anti-aliased path (feature-gated); draws slices and donut hole.
        #[cfg(feature = "anti-aliasing")]
        let drew_anti_aliased = chart_for_drawing.draw_slices_anti_aliased(&slices, target)?;
        #[cfg(not(feature = "anti-aliasing"))]
        let drew_anti_aliased = false;

        if !drew_anti_aliased {
            chart_for_drawing.draw_slices_plain(&slices, target)?;

            // Draw donut center if applicable
            chart_for_drawing.draw_donut_center(target)?;
        }

        // Draw title if present
        if let Some(title) = &config.title {
            use embedded_graphics::{
                mono_font::{ascii::FONT_6X10, MonoTextStyle},
                text::{Alignment, Text},
            };

            let text_color = embedded_graphics::pixelcolor::Rgb565::BLACK.into();
            let text_style = MonoTextStyle::new(&FONT_6X10, text_color);

            let title_x = viewport.top_left.x + (viewport.size.width as i32) / 2;
            let title_y = viewport.top_left.y + 15;

            Text::with_alignment(
                title,
                Point::new(title_x, title_y),
                text_style,
                Alignment::Center,
            )
            .draw(target)
            .map_err(|_| ChartError::RenderingError)?;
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
            start_angle: 0.0,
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
        }
    }

    /// Set the center point
    pub fn center(mut self, center: Point) -> Self {
        self.center = center;
        self
    }

    /// Set the radius
    pub fn radius(mut self, radius: u32) -> Self {
        self.radius = radius;
        self
    }

    /// Set slice colors
    pub fn colors(mut self, colors: &[C]) -> Self {
        self.style.colors.clear();
        for &color in colors {
            if self.style.colors.push(color).is_err() {
                break; // Reached capacity
            }
        }
        self
    }

    /// Set the starting angle
    pub fn start_angle(mut self, angle: f32) -> Self {
        self.style.start_angle = angle;
        self
    }

    /// Make this a donut chart with the specified inner radius
    pub fn donut(mut self, inner_radius: u32) -> Self {
        self.style.donut_inner_radius = Some(inner_radius);
        self
    }

    /// Make this a donut chart with inner radius as percentage of outer radius
    ///
    /// # Arguments
    /// * `percentage` - Inner radius as percentage (0-100) of the outer radius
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
        let percentage = percentage.min(100); // Cap at 100%
        let inner_radius = (self.radius as f32 * percentage as f32 / 100.0) as u32;
        self.style.donut_inner_radius = Some(inner_radius);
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

    /// Add a border to slices
    pub fn with_border(mut self, border: BorderStyle<C>) -> Self {
        self.style.border = Some(border);
        self
    }

    /// Configure labels
    pub fn labels(mut self, labels: LabelStyle) -> Self {
        self.style.labels = labels;
        self
    }

    /// Set the chart title
    pub fn with_title(mut self, title: &str) -> Self {
        if let Ok(title_string) = heapless::String::try_from(title) {
            self.config.title = Some(title_string);
        }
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

    fn build(self) -> Result<Self::Chart, Self::Error> {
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

    fn slice(start: f32, end: f32) -> PieSlice {
        PieSlice {
            start_angle: start,
            end_angle: end,
            value: 1.0,
            percentage: 0.0,
        }
    }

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
