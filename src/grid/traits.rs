//! Core traits for grid implementations.

use crate::error::ChartResult;
use core::cmp::Ordering;
use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::axes::linear::{
    clip_diagonal, clip_straight, draw_solid_line, draw_straight_line, drawable_stroke_width,
    is_straight, offset_coord,
};
use crate::chart::axis_line::drawable_rect;
use crate::math::{Math, NumericConversion};

/// Core trait for all grid types
pub trait Grid<C: PixelColor> {
    /// Draw the grid lines to the target
    ///
    /// # Arguments
    /// * `viewport` - The area to draw the grid in
    /// * `target` - The display target to draw to
    fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;

    /// Get the grid orientation (horizontal or vertical)
    fn orientation(&self) -> GridOrientation;

    /// Check if the grid is visible
    fn is_visible(&self) -> bool;

    /// Set grid visibility
    fn set_visible(&mut self, visible: bool);

    /// Get the grid style
    fn style(&self) -> &crate::grid::style::GridStyle<C>;

    /// Set the grid style
    fn set_style(&mut self, style: crate::grid::style::GridStyle<C>);

    /// Calculate the positions where grid lines should be drawn
    /// Returns a vector of positions in screen coordinates
    fn calculate_positions(&self, viewport: Rectangle) -> heapless::Vec<i32, 64>;

    /// Get the spacing between grid lines
    fn spacing(&self) -> f32;

    /// Set the spacing between grid lines, in data units
    ///
    /// The library's grids do not place any line by this value:
    /// [`LinearGrid`](crate::grid::LinearGrid) switches to
    /// [`GridSpacing::DataUnits`](crate::grid::GridSpacing::DataUnits), which
    /// ignores the number, and tick-based and custom grids ignore the call.
    fn set_spacing(&mut self, spacing: f32);

    /// Support for downcasting to concrete types
    fn as_any(&self) -> &dyn core::any::Any;
}

/// Trait for rendering grid lines
pub trait GridRenderer<C: PixelColor> {
    /// Draw a major grid line
    ///
    /// # Arguments
    /// * `start` - Start point of the grid line
    /// * `end` - End point of the grid line
    /// * `style` - Line style to use
    /// * `target` - The display target to draw to
    fn draw_major_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;

    /// Draw a minor grid line
    ///
    /// # Arguments
    /// * `start` - Start point of the grid line
    /// * `end` - End point of the grid line
    /// * `style` - Line style to use
    /// * `target` - The display target to draw to
    fn draw_minor_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;

    /// Draw a grid line with custom style
    ///
    /// # Arguments
    /// * `start` - Start point of the grid line
    /// * `end` - End point of the grid line
    /// * `style` - Line style to use
    /// * `target` - The display target to draw to
    fn draw_grid_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;
}

/// Trait for configuring grid systems
pub trait GridConfiguration<C: PixelColor> {
    /// Configure major grid lines
    ///
    /// # Arguments
    /// * `enabled` - Whether major grid lines are enabled
    /// * `spacing` - Spacing between major grid lines
    /// * `style` - Style for major grid lines
    fn configure_major_grid(
        &mut self,
        enabled: bool,
        spacing: f32,
        style: crate::grid::style::MajorGridStyle<C>,
    );

    /// Configure minor grid lines
    ///
    /// # Arguments
    /// * `enabled` - Whether minor grid lines are enabled
    /// * `spacing` - Spacing between minor grid lines
    /// * `style` - Style for minor grid lines
    fn configure_minor_grid(
        &mut self,
        enabled: bool,
        spacing: f32,
        style: crate::grid::style::MinorGridStyle<C>,
    );

    /// Set the overall grid visibility
    ///
    /// # Arguments
    /// * `visible` - Whether the grid is visible
    fn set_grid_visible(&mut self, visible: bool);

    /// Get the current grid configuration
    fn grid_config(&self) -> &crate::grid::style::GridStyle<C>;
}

/// Trait for grids that align with axis ticks
pub trait TickAlignedGrid<T, C>: Grid<C>
where
    T: crate::axes::traits::AxisValue,
    C: PixelColor,
{
    /// Draw grid lines aligned with axis ticks
    ///
    /// # Arguments
    /// * `viewport` - The area to draw the grid in
    /// * `axis` - The axis to align with
    /// * `target` - The display target to draw to
    fn draw_with_axis<D, A>(
        &self,
        viewport: Rectangle,
        axis: &A,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
        A: crate::axes::traits::Axis<T, C>;

    /// Calculate grid positions based on axis ticks
    ///
    /// # Arguments
    /// * `viewport` - The viewport area
    /// * `axis` - The axis to get ticks from
    fn calculate_tick_positions<A>(&self, viewport: Rectangle, axis: &A) -> heapless::Vec<i32, 64>
    where
        A: crate::axes::traits::Axis<T, C>;

    /// Set whether to show grid lines for major ticks only
    ///
    /// # Arguments
    /// * `major_only` - If true, only show grid lines for major ticks
    fn set_major_ticks_only(&mut self, major_only: bool);

    /// Check if only major tick grid lines are shown
    fn is_major_ticks_only(&self) -> bool;
}

/// Grid orientation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridOrientation {
    /// Horizontal grid lines (parallel to X-axis)
    Horizontal,
    /// Vertical grid lines (parallel to Y-axis)
    Vertical,
}

/// Default grid renderer implementation
#[derive(Debug, Clone)]
pub struct DefaultGridRenderer;

impl<C: PixelColor> GridRenderer<C> for DefaultGridRenderer {
    fn draw_major_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        self.draw_grid_line(start, end, style, target)
    }

    fn draw_minor_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        self.draw_grid_line(start, end, style, target)
    }

    fn draw_grid_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if is_straight(start, end) {
            return self.draw_straight_line(start, end, style, target);
        }
        if is_solid(style) {
            return draw_solid_line(start, end, style, target);
        }
        match clip_diagonal(start, end, target.bounding_box(), style.width) {
            Some(visible) => {
                let dx = end.x.checked_sub(start.x);
                let dy = end.y.checked_sub(start.y);
                if let (Some(dx), Some(dy)) = (dx, dy) {
                    PatternLine::diagonal(start, end, (dx, dy), visible).draw(
                        style,
                        target,
                        draw_diagonal_dash,
                    )
                } else {
                    PatternLine::long_diagonal(start, end, visible).draw(
                        style,
                        target,
                        draw_diagonal_dash,
                    )
                }
            }
            None => Ok(()),
        }
    }
}

impl DefaultGridRenderer {
    /// Draws a horizontal or vertical grid line.
    ///
    /// The grids draw through this method and not through [`GridRenderer`],
    /// whose lines may be diagonal: clipping those needs several KB of `f64`
    /// code on a core without a double-precision FPU.
    pub(crate) fn draw_straight_line<C, D>(
        &self,
        start: Point,
        end: Point,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if is_solid(style) {
            return draw_straight_line(start, end, style, target);
        }
        match clip_straight(start, end, target.bounding_box(), style.width) {
            Some(visible) => {
                PatternLine::straight(start, end, visible).draw(style, target, draw_straight_dash)
            }
            None => Ok(()),
        }
    }
}

/// Custom patterns fall back to solid.
fn is_solid<C: PixelColor>(style: &crate::style::LineStyle<C>) -> bool {
    use crate::style::LinePattern;
    matches!(style.pattern, LinePattern::Solid | LinePattern::Custom)
}

/// `part * length / whole` in whole pixels, for `part <= whole` and `whole > 0`.
///
/// Gives the distance of a point of a straight line from its start: `part` of
/// the `whole` pixels, on a line of the given length.
fn straight_distance(part: u32, whole: u32, length: u32) -> u32 {
    if length == whole {
        return part;
    }
    // Only a line above 2^24 pixels, whose length is rounded. Long division bit
    // by bit, because a 64-bit division links about 900 bytes.
    let (part, whole) = (part as u64, whole as u64);
    let (mut quotient, mut rest) = (0u32, 0u64);
    for bit in (0..32).rev() {
        quotient <<= 1;
        rest <<= 1;
        if length >> bit & 1 != 0 {
            rest += part;
        }
        // `rest < 3 * whole`, so at most twice.
        while rest >= whole {
            rest -= whole;
            quotient += 1;
        }
    }
    quotient
}

/// Like [`straight_distance`], for diagonal lines. In `f64`, which they need
/// for the clipping as well; the rounding decides whether a wide dash next to
/// the target is drawn.
fn diagonal_distance(part: u32, whole: u32, length: f32) -> u32 {
    (part as f64 / whole as f64 * length as f64) as u32
}

/// `distance` rounded to the 24 bits of an `f32`, without the slow conversion
/// for the distances that fit.
fn round_to_f32(distance: u32) -> u32 {
    if distance <= 1 << 24 {
        distance
    } else {
        distance as f32 as u32
    }
}

/// How a [`PatternLine`] turns distances from its start, in whole pixels, into
/// points.
trait Course {
    /// Compares `distance` with the length of the line.
    fn compare(&self, distance: u32) -> Ordering;

    /// Pixel at `distance` from the start, or the end if that comes first.
    fn point_at(&self, distance: u32) -> Point;
}

/// A horizontal or vertical line. In integers, because every `f32` operation is
/// a slow call on processors without an FPU.
struct Straight {
    start: Point,
    end: Point,
    length: u32,
}

impl Course for Straight {
    fn compare(&self, distance: u32) -> Ordering {
        round_to_f32(distance).cmp(&self.length)
    }

    fn point_at(&self, distance: u32) -> Point {
        let offset = round_to_f32(distance).min(self.length);
        let step = |from: i32, to: i32| match to.cmp(&from) {
            Ordering::Less => from.saturating_sub_unsigned(offset),
            Ordering::Equal => from,
            Ordering::Greater => from.saturating_add_unsigned(offset),
        };
        Point::new(
            step(self.start.x, self.end.x),
            step(self.start.y, self.end.y),
        )
    }
}

/// A line that is neither horizontal nor vertical, with differences that fit an
/// `i32`.
struct Diagonal {
    start: Point,
    unit_x: f32,
    unit_y: f32,
    length: f32,
}

impl Course for Diagonal {
    fn compare(&self, distance: u32) -> Ordering {
        (distance as f32).total_cmp(&self.length)
    }

    fn point_at(&self, distance: u32) -> Point {
        let distance = (distance as f32).min(self.length);
        Point::new(
            offset_coord(self.start.x, distance * self.unit_x),
            offset_coord(self.start.y, distance * self.unit_y),
        )
    }
}

/// A sloping line whose ends are too far apart for an `i32` on some axis. In
/// `f64`: at such distances an `f32` is off by more than 100 pixels, on each
/// axis separately, which moves the dashes off the line.
struct LongDiagonal {
    start: Point,
    end: Point,
    length: f64,
    /// Distance of the pattern's position 0 from `start`, a whole number of
    /// periods. The line may be longer than 2^32 pixels, so positions are
    /// counted from here.
    base: f64,
}

impl Course for LongDiagonal {
    fn compare(&self, distance: u32) -> Ordering {
        (self.base + distance as f64).total_cmp(&self.length)
    }

    fn point_at(&self, distance: u32) -> Point {
        let part = ((self.base + distance as f64) / self.length).min(1.0);
        // Both axes use the same `part`, so an error in it or in the length
        // moves the point along the line only.
        let step = |from: i32, to: i32| {
            let offset = (part * from.abs_diff(to) as f64 + 0.5) as u32;
            if to < from {
                from.saturating_sub_unsigned(offset)
            } else {
                from.saturating_add_unsigned(offset)
            }
        };
        Point::new(
            step(self.start.x, self.end.x),
            step(self.start.y, self.end.y),
        )
    }
}

/// A patterned line: the full line that fixes the pattern's phase, and the
/// part of it (distances from its start, in pixels) that can reach the target.
struct PatternLine<L> {
    course: L,
    /// First distance worth drawing.
    lo: u32,
    /// Last distance worth drawing.
    hi: u32,
}

impl PatternLine<Straight> {
    /// `visible` holds the ends of the part of `start..end` on the target.
    fn straight(start: Point, end: Point, visible: (Point, Point)) -> Self {
        // One of the two differences is 0.
        let between = |a: Point, b: Point| a.x.abs_diff(b.x) | a.y.abs_diff(b.y);
        let whole = between(start, end);
        // Lines of 2^31 pixels and more count as 2^31 or one less, which are the
        // same length in an `f32`.
        let length = round_to_f32(whole.min(1 << 31));
        let distance = |p: Point| straight_distance(between(start, p), whole.max(1), length);
        let (lo, hi) = (distance(visible.0), distance(visible.1));
        Self::new(Straight { start, end, length }, lo, hi)
    }
}

impl PatternLine<Diagonal> {
    /// `(dx, dy)` is `end - start`; `visible` holds the ends of the part of
    /// `start..end` on the target.
    fn diagonal(start: Point, end: Point, (dx, dy): (i32, i32), visible: (Point, Point)) -> Self {
        let length = segment_length(dx, dy);
        // Distance of a point of the line from `start`, measured along the
        // longer axis. The length is below 2^32, so distances fit in u32.
        let (width, height) = (start.x.abs_diff(end.x), start.y.abs_diff(end.y));
        let distance = |p: Point| {
            let (part, whole) = if width >= height {
                (start.x.abs_diff(p.x), width)
            } else {
                (start.y.abs_diff(p.y), height)
            };
            diagonal_distance(part, whole, length)
        };
        let (lo, hi) = (distance(visible.0), distance(visible.1));
        // Both differences are at least 1, and so is the length.
        let course = Diagonal {
            start,
            unit_x: dx as f32 / length,
            unit_y: dy as f32 / length,
            length,
        };
        Self::new(course, lo, hi)
    }
}

impl PatternLine<LongDiagonal> {
    /// Like [`PatternLine::diagonal`], for a line with a difference that does
    /// not fit an `i32`.
    fn long_diagonal(start: Point, end: Point, visible: (Point, Point)) -> Self {
        /// A multiple of every pattern's period (6, 12 and 16).
        const PERIODS: f64 = 48.0;

        // Half of any difference fits an `i32`.
        let half = |from: i32, to: i32| ((to as i64 - from as i64) / 2) as i32;
        let length = segment_length(half(start.x, end.x), half(start.y, end.y)) as f64 * 2.0;
        // Along the longer axis, as in `diagonal`.
        let (width, height) = (start.x.abs_diff(end.x), start.y.abs_diff(end.y));
        let distance = |p: Point| {
            let (part, whole) = if width >= height {
                (start.x.abs_diff(p.x), width)
            } else {
                (start.y.abs_diff(p.y), height)
            };
            part as f64 / whole as f64 * length
        };
        let (lo, hi) = (distance(visible.0), distance(visible.1));
        // At least 2 pixels before `lo`, for the slack that `new` adds.
        let base = ((lo - 2.0).max(0.0) / PERIODS) as u32 as f64 * PERIODS;
        let course = LongDiagonal {
            start,
            end,
            length,
            base,
        };
        // Only a target with a side near 2^32 shows more than 2^32 pixels of
        // the line; the rest of them is not drawn. 32 is room for the slack and
        // one step.
        let hi = ((hi - base) as u32).min(u32::MAX - 32);
        Self::new(course, (lo - base) as u32, hi)
    }
}

impl<L: Course> PatternLine<L> {
    /// A line whose visible part goes from about `lo` to about `hi`.
    fn new(course: L, lo: u32, hi: u32) -> Self {
        Self {
            course,
            // Slack for the rounding of the clipped ends.
            lo: lo.saturating_sub(2),
            hi: hi.saturating_add(3),
        }
    }

    /// Draws the dashes and dots that can reach the target. The pattern is
    /// laid out from the unclipped start, so its phase does not depend on the
    /// target.
    fn draw<C, D>(
        &self,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
        draw_dash: fn(Point, Point, &crate::style::LineStyle<C>, &mut D) -> ChartResult<()>,
    ) -> ChartResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        use crate::style::LinePattern;

        // Dash, gap, dot, gap; lengths in pixels, 0 for a part that is absent.
        let pattern: [u32; 4] = match style.pattern {
            LinePattern::Dashed => [8, 4, 0, 0],
            LinePattern::Dotted => [0, 0, 6, 0],
            _ => [8, 3, 2, 3],
        };
        let period: u32 = pattern.iter().sum();
        let dotted = pattern[0] == 0;

        if self.course.compare(0).is_eq() {
            return Ok(());
        }

        // Distances are whole pixels: counted in u32 they always advance (an
        // f32 stops advancing past 2^24). They stay below 2^32, because `hi`
        // is about 1.42 * 2^31 at most, or clamped by `long_diagonal`. The
        // periods before `lo` are skipped.
        let mut position = self.lo / period * period;
        for part in (0..4usize).cycle() {
            let step = pattern[part];
            if step == 0 {
                continue;
            }
            // A dotted line may end with a dot exactly at its end.
            let order = self.course.compare(position);
            if position > self.hi || order.is_gt() || (order.is_eq() && !dotted) {
                break;
            }
            let next = position + step;
            if part == 0 && next >= self.lo {
                let (from, to) = (self.course.point_at(position), self.course.point_at(next));
                draw_dash(from, to, style, target)?;
            } else if part == 2 && (if dotted { position } else { next }) >= self.lo {
                draw_dot(self.course.point_at(position), style.color, target)?;
            }
            position = next;
        }

        Ok(())
    }
}

/// Draws a 2 px dot centred on `center`. Dots beyond `±2^29` are skipped:
/// embedded-graphics doubles circle coordinates and would overflow.
fn draw_dot<C, D>(center: Point, color: C, target: &mut D) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    use embedded_graphics::primitives::{Circle, PrimitiveStyle};
    const LIMIT: i32 = 1 << 29;
    if center.x.unsigned_abs() > LIMIT as u32 || center.y.unsigned_abs() > LIMIT as u32 {
        return Ok(());
    }
    // Two fills of 2x1 pixels, but not written as such: the code of the circle
    // would then be inlined into the chart that shares it, whose stack grows.
    Circle::new(Point::new(center.x - 1, center.y - 1), 2)
        .into_styled(PrimitiveStyle::with_fill(color))
        .draw(target)
        .map_err(|_| crate::error::ChartError::RenderingError)
}

/// Draws one dash of a horizontal or vertical grid line, as one `fill_solid`:
/// [`axis_line_rect`](crate::chart::axis_line::axis_line_rect) covers exactly
/// the pixels of the styled `Line`.
fn draw_straight_dash<C, D>(
    start: Point,
    end: Point,
    style: &crate::style::LineStyle<C>,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let rect = crate::chart::axis_line::axis_line_rect(start, end, style.width)
        .and_then(|rect| drawable_rect(rect, target.bounding_box()));
    match rect {
        Some(rect) => target
            .fill_solid(&rect, style.color)
            .map_err(|_| crate::error::ChartError::RenderingError),
        None => Ok(()),
    }
}

/// Draws one dash of a diagonal grid line.
fn draw_diagonal_dash<C, D>(
    start: Point,
    end: Point,
    style: &crate::style::LineStyle<C>,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    use embedded_graphics::primitives::{Line, PrimitiveStyle};

    if style.width == 0 {
        // The styled `Line` draws nothing either, but may overflow next to the
        // `i32` limits.
        return Ok(());
    }
    if is_straight(start, end) {
        return draw_straight_dash(start, end, style, target);
    }
    let width = drawable_stroke_width(start, end, style.width);
    Line::new(start, end)
        .into_styled(PrimitiveStyle::with_stroke(style.color, width))
        .draw(target)
        .map_err(|_| crate::error::ChartError::RenderingError)
}

/// Length of the segment `(dx, dy)` in pixels.
///
/// Only sloping lines are measured here; the library's own grids draw
/// horizontal and vertical ones, which need no root. With an `f32`
/// [`Number`](crate::math::Number) this is `sqrt(dx² + dy²)`. The fixed-point
/// (`I16F16`, about ±32768) and integer (`i32` scaled by 1000) backends cannot
/// hold `dx²` for screen-sized segments, so there the components are halved
/// until they fit, and the result is scaled back up.
fn segment_length(dx: i32, dy: i32) -> f32 {
    if dx == 0 || dy == 0 {
        return dx.unsigned_abs().max(dy.unsigned_abs()) as f32;
    }

    #[cfg(any(feature = "floating-point", feature = "libm-math"))]
    {
        let dx_num = (dx as f32).to_number();
        let dy_num = (dy as f32).to_number();
        let square = dx_num * dx_num + dy_num * dy_num;
        let mut root = f32::from_number(Math::sqrt(square));
        if cfg!(feature = "floating-point") {
            // Newton steps: micromath's root is up to 6 % too long, and a
            // pattern is shortened by as much.
            root = 0.5 * (root + square / root);
            root = 0.5 * (root + square / root);
        }
        root
    }

    #[cfg(not(any(feature = "floating-point", feature = "libm-math")))]
    {
        // 32² + 32² = 2048 fits I16F16 and, scaled by 1000, the integer i32.
        const LIMIT: f32 = 32.0;
        let mut sx = dx as f32;
        let mut sy = dy as f32;
        let mut scale = 1.0f32;
        while sx > LIMIT || sx < -LIMIT || sy > LIMIT || sy < -LIMIT {
            sx *= 0.5;
            sy *= 0.5;
            scale *= 2.0;
        }
        // Square in f32: the integer backend's `i32 * i32` is not rescaled.
        let squared = (sx * sx + sy * sy).to_number();
        f32::from_number(Math::sqrt(squared)) * scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_orientation() {
        assert_eq!(GridOrientation::Horizontal, GridOrientation::Horizontal);
        assert_ne!(GridOrientation::Horizontal, GridOrientation::Vertical);
    }

    #[test]
    fn test_default_grid_renderer() {
        let renderer = DefaultGridRenderer;
        // Basic instantiation test
        assert_eq!(core::mem::size_of_val(&renderer), 0); // Zero-sized type
    }

    #[test]
    fn test_segment_length() {
        // Short, long and off-screen segments on every backend; the fixed and
        // integer backends cannot square these lengths directly.
        for &(dx, dy, expected) in &[
            (3, 4, 5.0f32),
            (0, 0, 0.0),
            (-300, 400, 500.0),
            (1200, 0, 1200.0),
            (0, -30000, 30000.0),
            (100_000, 100_000, 141_421.36),
        ] {
            let length = segment_length(dx, dy);
            // micromath's sqrt (floating-point) is a fast approximation.
            assert!(
                (length - expected).abs() <= expected * 0.05 + 0.05,
                "segment_length({dx}, {dy}) = {length}, expected {expected}"
            );
        }
    }

    /// Counts drawn pixels; no buffer, so it works without alloc.
    struct CountingTarget(u32);

    impl OriginDimensions for CountingTarget {
        fn size(&self) -> Size {
            Size::new(2000, 2000)
        }
    }

    impl DrawTarget for CountingTarget {
        type Color = embedded_graphics::pixelcolor::Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Self::Color>>,
        {
            self.0 += pixels.into_iter().count() as u32;
            Ok(())
        }
    }

    #[test]
    fn test_patterned_lines_across_large_spans() {
        use crate::style::{LinePattern, LineStyle};
        use embedded_graphics::pixelcolor::Rgb565;

        let renderer = DefaultGridRenderer;
        for pattern in [
            LinePattern::Dashed,
            LinePattern::Dotted,
            LinePattern::DashDot,
        ] {
            let style = LineStyle::solid(Rgb565::WHITE).pattern(pattern);
            let mut target = CountingTarget(0);
            renderer
                .draw_grid_line(Point::new(0, 10), Point::new(1500, 10), &style, &mut target)
                .unwrap();
            // The pattern must cover the whole 1500 px span, not stop where
            // the backend's number range ran out.
            assert!(target.0 > 500, "{pattern:?} drew only {} px", target.0);
        }
    }
}
