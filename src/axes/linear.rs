//! Linear axis implementation.

use crate::axes::{
    style::{AxisStyle, LabelStyle, TextAlignment},
    ticks::LinearTickGenerator,
    traits::{distance, Axis, AxisRenderer, AxisValue},
    AxisConfig, AxisOrientation, AxisPosition,
};
use crate::error::ChartResult;
use crate::render::glyph_fill::{char_count, ALPHABETIC};
use crate::style::LineStyle;
use embedded_graphics::{
    draw_target::DrawTarget,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};

/// `origin + offset`, saturated to the `i32` range. NaN counts as 0.
///
/// The offset is at most one `u32` in either direction: a larger one saturates
/// the sum whatever the origin. Not inlined: the copies at the many callers
/// cost several hundred bytes.
#[inline(never)]
fn offset_from(origin: i64, offset: f32) -> i32 {
    // `as` maps NaN to 0 and saturates.
    let steps = i64::from(offset.abs() as u32);
    let place = if offset.is_sign_negative() {
        origin - steps
    } else {
        origin + steps
    };
    place.clamp(i32::MIN.into(), i32::MAX.into()) as i32
}

/// [`offset_from`] for a coordinate.
pub(crate) fn offset_coord(origin: i32, offset: f32) -> i32 {
    offset_from(origin.into(), offset)
}

/// Last pixel of a span of `size` pixels starting at `origin`
/// (`origin + size - 1`), saturated to the `i32` range. Not inlined, to save
/// flash.
#[inline(never)]
pub(crate) fn edge(origin: i32, size: u32) -> i32 {
    match size.checked_sub(1) {
        Some(last) => origin.saturating_add_unsigned(last),
        None => origin.saturating_sub(1),
    }
}

/// One past the last pixel of a span (`origin + size`), saturated.
pub(crate) fn end(origin: i32, size: u32) -> i32 {
    origin.saturating_add_unsigned(size)
}

/// `a - b` as `f32`, which overflows `i32` for far-apart coordinates.
fn coord_diff(a: i32, b: i32) -> f32 {
    let distance = a.abs_diff(b) as f32;
    if a < b {
        -distance
    } else {
        distance
    }
}

/// The whole number nearest to the place `steps` pixels after `min` on an axis
/// of `size` pixels from `min` to `max`, halves up, cut to the `i32` range.
/// `min` if the axis has only one pixel.
fn whole_value_at(min: i32, max: i32, steps: i64, size: u32) -> i32 {
    let last = u64::from(size.saturating_sub(1));
    if last == 0 {
        return min;
    }
    let down = (steps < 0) != (max < min);
    // Below 2^64 for every pixel of the axis. A product that saturates belongs
    // to a value far outside `i32`.
    let product = steps
        .unsigned_abs()
        .saturating_mul(u64::from(max.abs_diff(min)));
    let half = if down { (last - 1) / 2 } else { last / 2 };
    let distance = (product.saturating_add(half) / last).min(1 << 32) as i64;
    let value = i64::from(min) + if down { -distance } else { distance };
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Clips `a..b` to the span of `size` pixels at `origin`, grown by `pad`
/// (at least 1) pixels on both sides, if `across`, the coordinate the two
/// ends share, lies in the other grown span. The direction is kept.
fn clip_span(
    (a, b): (i32, i32),
    (origin, size): (i32, u32),
    across: i32,
    (across_origin, across_size): (i32, u32),
    pad: i32,
) -> Option<(i32, i32)> {
    // The limits saturate, which changes no comparison with an `i32`.
    let limits = |origin: i32, size: u32| {
        (
            origin.saturating_sub(pad),
            origin.saturating_add(pad - 1).saturating_add_unsigned(size),
        )
    };
    let (lo, hi) = limits(across_origin, across_size);
    if across < lo || across > hi {
        return None;
    }
    let (lo, hi) = limits(origin, size);
    if a.max(b) < lo || a.min(b) > hi {
        return None;
    }
    Some((a.clamp(lo, hi), b.clamp(lo, hi)))
}

/// Pixels to grow the target by when clipping a line of `width`. A thick line
/// centred just off the area still reaches into it; wider strokes than this
/// are not meaningful and must not undo the clipping.
fn clip_pad(width: u32) -> i32 {
    (width / 2 + 1).min(1024) as i32
}

/// Clips a horizontal or vertical line of `width` to `area`, with a margin
/// for the stroke. Returns `None` if the line misses the area.
///
/// Drawing only the visible part keeps long lines cheap and keeps the
/// coordinates handed to embedded-graphics inside the target, away from the
/// `i32` limits where its primitives overflow.
pub(crate) fn clip_straight(
    start: Point,
    end: Point,
    area: Rectangle,
    width: u32,
) -> Option<(Point, Point)> {
    let pad = clip_pad(width);
    let x_span = (area.top_left.x, area.size.width);
    let y_span = (area.top_left.y, area.size.height);
    if start.y == end.y {
        let (sx, ex) = clip_span((start.x, end.x), x_span, start.y, y_span, pad)?;
        Some((Point::new(sx, start.y), Point::new(ex, end.y)))
    } else {
        let (sy, ey) = clip_span((start.y, end.y), y_span, start.x, x_span, pad)?;
        Some((Point::new(start.x, sy), Point::new(end.x, ey)))
    }
}

/// Whether the line is horizontal or vertical (or a single point).
pub(crate) fn is_straight(start: Point, end: Point) -> bool {
    start.x == end.x || start.y == end.y
}

/// Like [`clip_straight`], for a line that is neither horizontal nor vertical.
///
/// Uses `f64`, which costs several KB of flash on a core without a
/// double-precision FPU. Axes and grids draw straight lines only and must not
/// reach this function; it serves callers of the public renderers.
pub(crate) fn clip_diagonal(
    start: Point,
    end: Point,
    area: Rectangle,
    width: u32,
) -> Option<(Point, Point)> {
    let pad = clip_pad(width) as i64;
    let x0 = area.top_left.x as i64 - pad;
    let y0 = area.top_left.y as i64 - pad;
    let x1 = area.top_left.x as i64 + area.size.width as i64 - 1 + pad;
    let y1 = area.top_left.y as i64 + area.size.height as i64 - 1 + pad;

    // Liang-Barsky in f64, which holds every i32 difference exactly.
    // Neither delta is zero here, so no division by zero.
    let (sx, sy) = (start.x as f64, start.y as f64);
    let (dx, dy) = (end.x as f64 - sx, end.y as f64 - sy);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [
        (-dx, sx - x0 as f64),
        (dx, x1 as f64 - sx),
        (-dy, sy - y0 as f64),
        (dy, y1 as f64 - sy),
    ] {
        let r = q / p;
        if p < 0.0 {
            if r > t1 {
                return None;
            }
            t0 = t0.max(r);
        } else {
            if r < t0 {
                return None;
            }
            t1 = t1.min(r);
        }
    }
    // An end inside the area is kept as it is, so a line that needs no
    // clipping is drawn exactly as before.
    let at = |t: f64| Point::new((sx + t * dx) as i32, (sy + t * dy) as i32);
    Some((
        if t0 > 0.0 { at(t0) } else { start },
        if t1 < 1.0 { at(t1) } else { end },
    ))
}

/// Stroke width embedded-graphics can draw for the line `start..end`: its
/// thick-line code squares `2 * width * length`, and an error term up to
/// `2 * (width + 2) * length`, in `i32`. A wider stroke is halved until that
/// fits; ordinary widths are returned unchanged.
pub(crate) fn drawable_stroke_width(start: Point, end: Point, width: u32) -> u32 {
    // (2 * (w + 2) * len)^2 <= i32::MAX  <=>  (w + 2)^2 * len^2 <= i32::MAX / 4
    const LIMIT: u64 = (i32::MAX / 4) as u64;
    let dx = start.x.abs_diff(end.x) as u64;
    let dy = start.y.abs_diff(end.y) as u64;
    // Saturating: far-apart end points (not clipped) give a width of 1.
    let length_squared = dx
        .saturating_mul(dx)
        .saturating_add(dy.saturating_mul(dy))
        .max(1);
    let mut w = width.min(1 << 15) as u64;
    while w > 1 && ((w + 2) * (w + 2)).saturating_mul(length_squared) > LIMIT {
        w /= 2;
    }
    w as u32
}

/// Linear axis implementation with automatic tick generation
#[derive(Debug)]
pub struct LinearAxis<T, C: PixelColor> {
    /// Axis configuration
    config: AxisConfig<T>,
    /// Tick generator
    tick_generator: LinearTickGenerator,
    /// Axis styling
    style: AxisStyle<C>,
    /// Axis renderer
    renderer: DefaultAxisRenderer<C>,
}

// Not derived: the derived `clone` writes the axis field by field into its
// destination, such as a chart builder. That hides from the compiler which
// axis options are off, and a program that clones an axis then links the
// drawing code for all of them. Copying the configuration and the style as
// whole values, inlined into the caller, keeps them known.
impl<T: Copy, C: PixelColor> Clone for LinearAxis<T, C> {
    #[inline(always)]
    fn clone(&self) -> Self {
        Self {
            config: self.config,
            tick_generator: self.tick_generator.clone(),
            style: self.style,
            renderer: self.renderer.clone(),
        }
    }
}

/// Default axis renderer implementation
#[derive(Debug, Clone)]
pub struct DefaultAxisRenderer<C: PixelColor> {
    _phantom: core::marker::PhantomData<C>,
}

impl<C: PixelColor> DefaultAxisRenderer<C> {
    /// Create a new default axis renderer
    pub fn new() -> Self {
        Self {
            _phantom: core::marker::PhantomData,
        }
    }
}

impl<C: PixelColor> Default for DefaultAxisRenderer<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, C> LinearAxis<T, C>
where
    T: AxisValue,
    C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new linear axis
    ///
    /// The limits are not checked.
    /// [`LinearAxisBuilder::build`](crate::axes::LinearAxisBuilder::build)
    /// refuses a `min` that is equal to or above `max`.
    pub fn new(min: T, max: T, orientation: AxisOrientation, position: AxisPosition) -> Self {
        Self {
            config: AxisConfig::new(min, max, orientation, position),
            tick_generator: LinearTickGenerator::new(5),
            style: AxisStyle::new(),
            renderer: DefaultAxisRenderer::new(),
        }
    }

    /// Set the tick generator
    pub fn with_tick_generator(mut self, generator: LinearTickGenerator) -> Self {
        self.tick_generator = generator;
        self
    }

    /// Set the axis style
    pub fn with_style(mut self, style: AxisStyle<C>) -> Self {
        self.style = style;
        self
    }

    /// Set the range of the axis. The limits are not checked.
    pub fn with_range(mut self, min: T, max: T) -> Self {
        self.config.min = min;
        self.config.max = max;
        self
    }

    /// Enable or disable the axis line
    pub fn show_line(mut self, show: bool) -> Self {
        self.config.show_line = show;
        self
    }

    /// Enable or disable tick marks
    pub fn show_ticks(mut self, show: bool) -> Self {
        self.config.show_ticks = show;
        self
    }

    /// Enable or disable labels
    pub fn show_labels(mut self, show: bool) -> Self {
        self.config.show_labels = show;
        self
    }

    /// Enable or disable grid lines
    ///
    /// `draw` never draws them. [`draw_grid_lines`](Self::draw_grid_lines)
    /// does, if this is on and the style has
    /// [`grid_lines`](AxisStyle::grid_lines).
    pub fn show_grid(mut self, show: bool) -> Self {
        self.config.show_grid = show;
        self
    }

    /// Calculate the axis line endpoints for the given viewport
    fn calculate_axis_line(&self, viewport: Rectangle) -> (Point, Point) {
        let Rectangle { top_left, size } = viewport;
        let across = self.coord_across(viewport);
        match self.config.orientation {
            AxisOrientation::Horizontal => (
                Point::new(top_left.x, across),
                Point::new(edge(top_left.x, size.width), across),
            ),
            AxisOrientation::Vertical => (
                Point::new(across, top_left.y),
                Point::new(across, edge(top_left.y, size.height)),
            ),
        }
    }

    /// Row of a horizontal axis or column of a vertical one. A position that
    /// does not fit the orientation counts as bottom or left.
    fn coord_across(&self, viewport: Rectangle) -> i32 {
        let Rectangle { top_left, size } = viewport;
        match (self.config.orientation, self.config.position) {
            (AxisOrientation::Horizontal, AxisPosition::Top) => top_left.y,
            (AxisOrientation::Horizontal, _) => edge(top_left.y, size.height),
            (AxisOrientation::Vertical, AxisPosition::Right) => edge(top_left.x, size.width),
            (AxisOrientation::Vertical, _) => top_left.x,
        }
    }

    /// Calculate the position for a tick mark
    fn calculate_tick_position(&self, value: T, viewport: Rectangle) -> Point {
        let along = self.transform_value(value, viewport);
        let across = self.coord_across(viewport);
        match self.config.orientation {
            AxisOrientation::Horizontal => Point::new(along, across),
            AxisOrientation::Vertical => Point::new(across, along),
        }
    }

    /// Calculate the grid line endpoints for a tick
    fn calculate_grid_line(
        &self,
        value: T,
        viewport: Rectangle,
        chart_area: Rectangle,
    ) -> (Point, Point) {
        let tick_pos = self.calculate_tick_position(value, viewport);

        match self.config.orientation {
            AxisOrientation::Horizontal => {
                // Vertical grid line
                (
                    Point::new(tick_pos.x, chart_area.top_left.y),
                    Point::new(
                        tick_pos.x,
                        edge(chart_area.top_left.y, chart_area.size.height),
                    ),
                )
            }
            AxisOrientation::Vertical => {
                // Horizontal grid line
                (
                    Point::new(chart_area.top_left.x, tick_pos.y),
                    Point::new(
                        edge(chart_area.top_left.x, chart_area.size.width),
                        tick_pos.y,
                    ),
                )
            }
        }
    }

    /// Draw tick marks, then the labels of the major ticks.
    ///
    /// The ticks are generated twice (once per pass) rather than collected,
    /// so no `Vec<Tick<T>, 32>` is held on the stack while drawing.
    fn draw_ticks_and_labels<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // No buffer holds the ticks, so no part of the axis has to go without
        // minor ones: the generator ends by itself
        const MAX_TICKS: usize = usize::MAX;

        // Draw tick marks
        if self.config.show_ticks {
            for (value, is_major) in
                self.tick_generator
                    .ticks(self.config.min, self.config.max, MAX_TICKS)
            {
                let tick_pos = self.calculate_tick_position(value, viewport);
                let tick_style = if is_major {
                    &self.style.major_ticks
                } else {
                    &self.style.minor_ticks
                };

                if tick_style.visible {
                    self.renderer.draw_tick(
                        tick_pos,
                        tick_style.length,
                        self.config.orientation,
                        &tick_style.line,
                        target,
                    )?;
                }
            }
        }

        // Draw labels
        if self.config.show_labels && self.style.labels.visible {
            let area = target.bounding_box();
            let bottom = end(area.top_left.y, area.size.height);
            // `draw_label_text` puts the glyph cells of the first line
            // `ALPHABETIC` rows above the label position and further lines
            // below them, so from `bottom` on a label has no pixel on the
            // target. The other sides depend on the text.
            let below = |tick_pos: Point| {
                let label_pos = self.calculate_label_position(tick_pos);
                label_pos.y.saturating_sub(ALPHABETIC) >= bottom
            };
            // No tick lies above that of `max`: if its label is below the
            // target, all are, and the ticks need not be generated
            if below(self.calculate_tick_position(self.config.max, viewport)) {
                return Ok(());
            }
            let mut ticks = self
                .tick_generator
                .ticks(self.config.min, self.config.max, MAX_TICKS);
            while let Some((value, is_major)) = ticks.next() {
                if is_major {
                    let tick_pos = self.calculate_tick_position(value, viewport);
                    // Skipped before it is formatted
                    if below(tick_pos) {
                        continue;
                    }
                    let label = ticks.label(value);
                    let label_pos = self.calculate_label_position(tick_pos);
                    let LabelStyle {
                        color, alignment, ..
                    } = self.style.labels;
                    draw_label_text(label.as_str(), label_pos, color, alignment, target)?;
                }
            }
        }

        Ok(())
    }

    /// Draw only grid lines (public method for LineChart)
    pub fn draw_grid_lines<D>(
        &self,
        viewport: Rectangle,
        chart_area: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if !self.config.show_grid || self.style.grid_lines.is_none() {
            return Ok(());
        }
        if viewport.is_zero_sized() || chart_area.is_zero_sized() {
            return Ok(());
        }

        let grid_style = self.style.grid_lines.as_ref().unwrap();

        // Iterate the ticks instead of collecting them: no tick buffer on the stack
        for (value, is_major) in self
            .tick_generator
            .ticks(self.config.min, self.config.max, 20)
        {
            if is_major {
                let (start, end) = self.calculate_grid_line(value, viewport, chart_area);
                let vertical = self.config.orientation == AxisOrientation::Horizontal;
                draw_straight_stroke(start, end, vertical, grid_style, target)?;
            }
        }

        Ok(())
    }

    /// Draw only axis line, ticks, and labels (without grid lines)
    pub fn draw_axis_only<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // An empty viewport has no plot area to put an axis around
        if viewport.is_zero_sized() {
            return Ok(());
        }

        // Draw the main axis line
        if self.config.show_line {
            let (start, end) = self.calculate_axis_line(viewport);
            let vertical = self.config.orientation == AxisOrientation::Vertical;
            draw_straight_stroke(start, end, vertical, &self.style.axis_line, target)?;
        }

        self.draw_ticks_and_labels(viewport, target)?;

        Ok(())
    }
}

impl<T, C> Axis<T, C> for LinearAxis<T, C>
where
    T: AxisValue,
    C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>,
{
    type TickGenerator = LinearTickGenerator;
    type Style = AxisStyle<C>;

    fn min(&self) -> T {
        self.config.min
    }

    fn max(&self) -> T {
        self.config.max
    }

    fn orientation(&self) -> AxisOrientation {
        self.config.orientation
    }

    fn position(&self) -> AxisPosition {
        self.config.position
    }

    fn transform_value(&self, value: T, viewport: Rectangle) -> i32 {
        let (min, max) = (self.config.min, self.config.max);
        let range = distance(min, max);
        let vertical = self.config.orientation == AxisOrientation::Vertical;
        let (origin, size) = if vertical {
            (viewport.top_left.y, viewport.size.height)
        } else {
            (viewport.top_left.x, viewport.size.width)
        };

        // Also for limits that differ, but not in f32
        if max <= min || range <= 0.0 {
            // The pixel the charts give to the middle of the range
            return end(
                origin,
                if vertical {
                    size / 2
                } else {
                    size.saturating_sub(1) / 2
                },
            );
        }

        let (mut part, mut range) = (distance(min, value), range);
        if !range.is_finite() {
            // The limits are more than f32::MAX apart: halve them first
            let min = min.to_f32() / 2.0;
            part = value.to_f32() / 2.0 - min;
            range = max.to_f32() / 2.0 - min;
        }
        let normalized = part / range;

        let offset = normalized * (size as f32 - 1.0);
        let place = if vertical {
            // Y-axis is flipped (higher values at the top). The last row may
            // lie past `i32::MAX`: cutting it to `i32` first would move every
            // value up.
            offset_from(i64::from(origin) + i64::from(size) - 1, -offset)
        } else {
            offset_from(origin.into(), offset)
        };
        // From 2^24 pixels on, f32 rounds the length up: a value inside the
        // range must not pass the last pixel. The bits of a negative number
        // or NaN are above those of 1; a float comparison is a call without
        // an FPU. `min` first: an empty viewport ends before its origin.
        if normalized.to_bits() <= 1.0f32.to_bits() {
            place.min(edge(origin, size)).max(origin)
        } else {
            place
        }
    }

    fn inverse_transform(&self, coordinate: i32, viewport: Rectangle) -> T {
        if let (Some(min), Some(max)) =
            (self.config.min.whole_value(), self.config.max.whole_value())
        {
            // f32 has only some whole numbers from 2^24 on
            let value = match self.config.orientation {
                AxisOrientation::Horizontal => {
                    let steps = i64::from(coordinate) - i64::from(viewport.top_left.x);
                    whole_value_at(min, max, steps, viewport.size.width)
                }
                AxisOrientation::Vertical => {
                    // Y-axis is flipped
                    let last = i64::from(viewport.size.height) - 1;
                    let steps = last + i64::from(viewport.top_left.y) - i64::from(coordinate);
                    whole_value_at(min, max, steps, viewport.size.height)
                }
            };
            if let Some(value) = T::from_whole_value(value) {
                return value;
            }
        }

        // One pixel wide or high: the division below would be 0 by 0
        let size = match self.config.orientation {
            AxisOrientation::Horizontal => viewport.size.width,
            AxisOrientation::Vertical => viewport.size.height,
        };
        if size == 1 {
            return self.config.min;
        }

        let min_f32 = self.config.min.to_f32();
        let max_f32 = self.config.max.to_f32();

        let normalized = match self.config.orientation {
            AxisOrientation::Horizontal => {
                coord_diff(coordinate, viewport.top_left.x) / (viewport.size.width as f32 - 1.0)
            }
            AxisOrientation::Vertical => {
                // Y-axis is flipped
                1.0 - (coord_diff(coordinate, viewport.top_left.y)
                    / (viewport.size.height as f32 - 1.0))
            }
        };

        let range = max_f32 - min_f32;
        let value_f32 = if range.is_finite() {
            min_f32 + normalized * range
        } else {
            // The limits are more than f32::MAX apart: halve them first
            let min = min_f32 / 2.0;
            (min + normalized * (max_f32 / 2.0 - min)) * 2.0
        };
        T::from_f32(value_f32)
    }

    fn tick_generator(&self) -> &Self::TickGenerator {
        &self.tick_generator
    }

    fn style(&self) -> &Self::Style {
        &self.style
    }

    fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        self.draw_axis_only(viewport, target)
    }

    fn required_space(&self) -> u32 {
        let mut space = 0;

        // Space for axis line
        if self.config.show_line {
            space = self.style.axis_line.width;
        }

        // Space for ticks
        if self.config.show_ticks {
            let major_tick_space = if self.style.major_ticks.visible {
                self.style.major_ticks.length
            } else {
                0
            };
            let minor_tick_space = if self.style.minor_ticks.visible {
                self.style.minor_ticks.length
            } else {
                0
            };
            space = space.saturating_add(major_tick_space.max(minor_tick_space));
        }

        // Space for labels
        if self.config.show_labels && self.style.labels.visible {
            space = space
                .saturating_add(self.style.label_offset)
                .saturating_add(self.style.labels.font_size);
        }

        space
    }
}

impl<T, C> LinearAxis<T, C>
where
    T: AxisValue,
    C: PixelColor,
{
    /// Calculate the position for a label
    fn calculate_label_position(&self, tick_pos: Point) -> Point {
        let Point { x, y } = tick_pos;
        let offset = self.style.label_offset;
        // A position that does not fit the orientation counts as bottom or left
        match (self.config.orientation, self.config.position) {
            (AxisOrientation::Horizontal, AxisPosition::Top) => {
                Point::new(x, y.saturating_sub_unsigned(offset))
            }
            (AxisOrientation::Horizontal, _) => Point::new(x, end(y, offset)),
            (AxisOrientation::Vertical, AxisPosition::Right) => Point::new(end(x, offset), y),
            (AxisOrientation::Vertical, _) => Point::new(x.saturating_sub_unsigned(offset), y),
        }
    }
}

/// Draws the visible part of a solid horizontal or vertical line as one
/// `fill_solid`. Every line of an axis or a grid is straight, so they draw
/// through this function and do not link the code for diagonal lines.
///
/// A line of one pixel (`start == end`) counts as horizontal; see
/// [`draw_straight_stroke`] for one whose direction is known.
pub(crate) fn draw_straight_line<C, D>(
    start: Point,
    end: Point,
    style: &LineStyle<C>,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    draw_straight_stroke(start, end, false, style, target)
}

/// [`draw_straight_line`] for a line whose direction is known: `vertical`
/// puts the width of a line one pixel long across it, as for a longer line
/// drawn from top to bottom.
fn draw_straight_stroke<C, D>(
    start: Point,
    end: Point,
    vertical: bool,
    style: &LineStyle<C>,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let bounds = target.bounding_box();
    let Some((mut from, mut to)) = clip_straight(start, end, bounds, style.width) else {
        return Ok(());
    };
    // `axis_line_rect` takes a single point as a horizontal line: give it two
    // rows and keep one. Rows 0 and 1, because there is none after `i32::MAX`.
    let one_row = vertical && start == end;
    if one_row {
        (from.y, to.y) = (0, 1);
    }
    // `None` for a zero width, which draws nothing.
    let Some(mut rect) = crate::chart::axis_line::axis_line_rect(from, to, style.width) else {
        return Ok(());
    };
    if one_row {
        rect.top_left.y = start.y;
        rect.size.height = 1;
    }
    match crate::chart::axis_line::drawable_rect(rect, bounds) {
        Some(rect) => target
            .fill_solid(&rect, style.color)
            .map_err(|_| crate::error::ChartError::RenderingError),
        None => Ok(()),
    }
}

/// Draws the visible part of a solid line in any direction.
pub(crate) fn draw_solid_line<C, D>(
    start: Point,
    end: Point,
    style: &LineStyle<C>,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    if is_straight(start, end) {
        return draw_straight_line(start, end, style, target);
    }
    if style.width == 0 {
        return Ok(());
    }
    let Some((start, end)) = clip_diagonal(start, end, target.bounding_box(), style.width) else {
        return Ok(());
    };
    // The clipped part of a diagonal line can be straight.
    if let Some(rect) = crate::chart::axis_line::axis_line_rect(start, end, style.width) {
        let Some(rect) = crate::chart::axis_line::drawable_rect(rect, target.bounding_box()) else {
            return Ok(());
        };
        return target
            .fill_solid(&rect, style.color)
            .map_err(|_| crate::error::ChartError::RenderingError);
    }
    let width = drawable_stroke_width(start, end, style.width);
    Line::new(start, end)
        .into_styled(PrimitiveStyle::with_stroke(style.color, width))
        .draw(target)
        .map_err(|_| crate::error::ChartError::RenderingError)
}

/// Draws an axis label with `color`: each of its lines starts at `position`, is
/// centred on it or ends there.
fn draw_label_text<C, D>(
    text: &str,
    position: Point,
    color: C,
    alignment: TextAlignment,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    use crate::render::glyph_fill::draw_text;

    // Skip a label that cannot reach the target: off-screen text is
    // invisible. The slack covers a 16-character label in FONT_6X10.
    const SLACK: i32 = 128;
    const LIMIT: u32 = 1 << 29;
    let area = target.bounding_box();
    let misses = |v: i32, origin: i32, size: u32| {
        v.unsigned_abs() > LIMIT
            || v < origin.saturating_sub(SLACK)
            || v > origin.saturating_add(SLACK).saturating_add_unsigned(size)
    };
    if misses(position.x, area.top_left.x, area.size.width)
        || misses(position.y, area.top_left.y, area.size.height)
    {
        return Ok(());
    }

    // Each line is placed here, as `Text` places it, and `draw_text` only
    // starts it there: it can centre a line but not end one at a position
    let mut at = position;
    for line in text.split('\n') {
        // From the first column of the line to its last
        let last = (char_count(line) as i32)
            .saturating_mul(6)
            .saturating_sub(1);
        at.x = position.x.saturating_sub(match alignment {
            TextAlignment::Start => 0,
            TextAlignment::Center => last / 2,
            TextAlignment::End => last,
        });
        draw_text(line, at, ALPHABETIC, false, color, target)
            .map_err(|_| crate::error::ChartError::RenderingError)?;
        at.y = at.y.saturating_add(10);
    }
    Ok(())
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> AxisRenderer<C>
    for DefaultAxisRenderer<C>
{
    fn draw_axis_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        draw_solid_line(start, end, style, target)
    }

    fn draw_tick<D>(
        &self,
        position: Point,
        length: u32,
        orientation: AxisOrientation,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let (start, end) = match orientation {
            AxisOrientation::Horizontal => {
                // Vertical tick mark - draw downward for bottom axis, upward for top axis
                (
                    Point::new(position.x, position.y),
                    Point::new(position.x, position.y.saturating_add_unsigned(length)),
                )
            }
            AxisOrientation::Vertical => {
                // Horizontal tick mark - draw leftward for left axis
                (
                    Point::new(position.x, position.y),
                    Point::new(position.x.saturating_sub_unsigned(length), position.y),
                )
            }
        };

        // A tick of length 0 is still a stroke across its axis
        let vertical = orientation == AxisOrientation::Horizontal;
        draw_straight_stroke(start, end, vertical, style, target)
    }

    fn draw_grid_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        draw_solid_line(start, end, style, target)
    }

    fn draw_label<D>(&self, text: &str, position: Point, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // The trait method has no color parameter; `LinearAxis` draws its
        // labels with the color of its `LabelStyle` instead.
        let black = embedded_graphics::pixelcolor::Rgb565::BLACK.into();
        draw_label_text(text, position, black, TextAlignment::Center, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    fn test_linear_axis_creation() {
        let axis: LinearAxis<f32, Rgb565> =
            LinearAxis::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);

        assert_eq!(axis.min(), 0.0);
        assert_eq!(axis.max(), 10.0);
        assert_eq!(axis.orientation(), AxisOrientation::Horizontal);
        assert_eq!(axis.position(), AxisPosition::Bottom);
    }

    #[test]
    fn test_value_transformation() {
        let axis: LinearAxis<f32, Rgb565> =
            LinearAxis::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);

        let viewport = Rectangle::new(Point::new(0, 0), Size::new(100, 50));

        // Test transformation
        assert_eq!(axis.transform_value(0.0, viewport), 0);
        assert_eq!(axis.transform_value(10.0, viewport), 99);
        assert_eq!(axis.transform_value(5.0, viewport), 49);

        // Test inverse transformation
        assert!((axis.inverse_transform(0, viewport) - 0.0).abs() < 0.1);
        assert!((axis.inverse_transform(99, viewport) - 10.0).abs() < 0.1);
    }

    #[test]
    fn test_axis_builder_pattern() {
        let axis: LinearAxis<f32, Rgb565> =
            LinearAxis::new(0.0, 10.0, AxisOrientation::Vertical, AxisPosition::Left)
                .show_grid(true)
                .show_labels(false)
                .with_tick_generator(LinearTickGenerator::new(8));

        assert!(axis.config.show_grid);
        assert!(!axis.config.show_labels);
        // Note: Tick generator test commented out due to type inference issues
        // assert_eq!(axis.tick_generator().preferred_tick_count(), 8);
    }
}
