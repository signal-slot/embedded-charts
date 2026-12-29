//! Core traits for grid implementations.

use crate::error::ChartResult;
use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::axes::linear::{drawable_stroke_width, offset_coord};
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

    /// Set the spacing between grid lines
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
        use crate::error::ChartError;
        use embedded_graphics::primitives::{Line, PrimitiveStyle};

        // Only the part on the target is drawn: long lines stay cheap and
        // embedded-graphics never sees coordinates near the i32 limits.
        let Some((clipped_start, clipped_end)) = crate::axes::linear::clip_segment(
            start,
            end,
            target.bounding_box(),
            style.width / 2 + 1,
        ) else {
            return Ok(());
        };

        // For dashed/dotted lines, we need to implement pattern drawing
        match style.pattern {
            // Custom patterns fall back to solid
            crate::style::LinePattern::Solid | crate::style::LinePattern::Custom => {
                let (start, end) = (clipped_start, clipped_end);
                if style.width == 0 {
                    // A zero-width stroke draws nothing.
                } else if let Some(rect) =
                    crate::chart::axis_line::axis_line_rect(start, end, style.width)
                {
                    if let Some(rect) = drawable_rect(rect, target.bounding_box()) {
                        target
                            .fill_solid(&rect, style.color)
                            .map_err(|_| ChartError::RenderingError)?;
                    }
                } else {
                    let width = drawable_stroke_width(start, end, style.width);
                    Line::new(start, end)
                        .into_styled(PrimitiveStyle::with_stroke(style.color, width))
                        .draw(target)
                        .map_err(|_| ChartError::RenderingError)?;
                }
            }
            // A pattern is laid out from the unclipped start, so its phase
            // does not depend on the target; only the dashes and dots that
            // can reach the target are drawn.
            pattern => {
                let line = PatternLine::new(start, end, clipped_start, clipped_end);
                match pattern {
                    crate::style::LinePattern::Dashed => {
                        self.draw_dashed_line(&line, style, target)?;
                    }
                    crate::style::LinePattern::Dotted => {
                        self.draw_dotted_line(&line, style, target)?;
                    }
                    _ => {
                        self.draw_dash_dot_line(&line, style, target)?;
                    }
                }
            }
        }

        Ok(())
    }
}

/// A patterned line: the full line that fixes the pattern's phase, and the
/// part of it (distances from `start`, in pixels) that can reach the target.
struct PatternLine {
    start: Point,
    unit_x: f32,
    unit_y: f32,
    length: f32,
    /// First distance worth drawing.
    lo: i64,
    /// Last distance worth drawing.
    hi: i64,
}

impl PatternLine {
    /// `clipped_start..clipped_end` is the part of `start..end` on the target.
    fn new(start: Point, end: Point, clipped_start: Point, clipped_end: Point) -> Self {
        let dx = end.x.saturating_sub(start.x);
        let dy = end.y.saturating_sub(start.y);
        let length = segment_length(dx, dy);
        let (unit_x, unit_y) = if length < 1.0 {
            (0.0, 0.0)
        } else {
            (dx as f32 / length, dy as f32 / length)
        };

        // Distance of a point of the line from `start`, measured along the
        // longer axis (f64 holds every i32 difference exactly).
        let along_x = start.x.abs_diff(end.x) >= start.y.abs_diff(end.y);
        let distance = |p: Point| -> f64 {
            let (part, whole) = if along_x {
                (start.x.abs_diff(p.x), start.x.abs_diff(end.x))
            } else {
                (start.y.abs_diff(p.y), start.y.abs_diff(end.y))
            };
            if whole == 0 {
                0.0
            } else {
                part as f64 / whole as f64 * length as f64
            }
        };
        // Two pixels of slack for the rounding of the clipped ends.
        let lo = (distance(clipped_start) as i64 - 2).max(0);
        let hi = distance(clipped_end) as i64 + 3;

        Self {
            start,
            unit_x,
            unit_y,
            length,
            lo,
            hi,
        }
    }

    /// Pixel at `distance` from the start.
    fn point_at(&self, distance: f32) -> Point {
        Point::new(
            offset_coord(self.start.x, (distance * self.unit_x) as i64),
            offset_coord(self.start.y, (distance * self.unit_y) as i64),
        )
    }

    /// Start of the pattern period (of `period` pixels) that holds the first
    /// distance worth drawing; the periods before it are skipped.
    fn first_period(&self, period: i64) -> i64 {
        self.lo / period * period
    }
}

impl DefaultGridRenderer {
    /// Draw a dashed line
    fn draw_dashed_line<C, D>(
        &self,
        line: &PatternLine,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        const DASH_LENGTH: i64 = 8;
        const GAP_LENGTH: i64 = 4;

        let length = line.length;
        if length < 1.0 {
            return Ok(());
        }

        // Distances are whole pixels: counted in i64 they always advance
        // (an f32 stops advancing past 2^24).
        let mut current_pos = line.first_period(DASH_LENGTH + GAP_LENGTH);
        let mut drawing = true;

        while (current_pos as f32) < length && current_pos <= line.hi {
            let next = current_pos + if drawing { DASH_LENGTH } else { GAP_LENGTH };

            if drawing && next >= line.lo {
                let next_pos = (next as f32).min(length);
                let seg_start = line.point_at(current_pos as f32);
                let seg_end = line.point_at(next_pos);

                draw_dash(seg_start, seg_end, style, target)?;
            }

            current_pos = next;
            drawing = !drawing;
        }

        Ok(())
    }

    /// Draw a dotted line
    fn draw_dotted_line<C, D>(
        &self,
        line: &PatternLine,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        use embedded_graphics::primitives::PrimitiveStyle;

        const DOT_SPACING: i64 = 6;
        let primitive_style = PrimitiveStyle::with_fill(style.color);

        let length = line.length;
        if length < 1.0 {
            return Ok(());
        }

        let mut current_pos = line.first_period(DOT_SPACING);

        while (current_pos as f32) <= length && current_pos <= line.hi {
            if current_pos >= line.lo {
                draw_dot(line.point_at(current_pos as f32), primitive_style, target)?;
            }
            current_pos += DOT_SPACING;
        }

        Ok(())
    }

    /// Draw a dash-dot line
    fn draw_dash_dot_line<C, D>(
        &self,
        line: &PatternLine,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        use embedded_graphics::primitives::PrimitiveStyle;

        let dot_style = PrimitiveStyle::with_fill(style.color);
        // dash, gap, dot, gap
        const PATTERN: [i64; 4] = [8, 3, 2, 3];
        const PERIOD: i64 = 16;

        let length = line.length;
        if length < 1.0 {
            return Ok(());
        }

        let mut current_pos = line.first_period(PERIOD);
        let mut pattern_index = 0;

        while (current_pos as f32) < length && current_pos <= line.hi {
            let next = current_pos + PATTERN[pattern_index % 4];

            if next >= line.lo {
                match pattern_index % 4 {
                    0 => {
                        // Draw dash
                        let next_pos = (next as f32).min(length);
                        let seg_start = line.point_at(current_pos as f32);
                        let seg_end = line.point_at(next_pos);

                        draw_dash(seg_start, seg_end, style, target)?;
                    }
                    2 => {
                        // Draw dot
                        draw_dot(line.point_at(current_pos as f32), dot_style, target)?;
                    }
                    _ => {
                        // Gap - do nothing
                    }
                }
            }

            current_pos = next;
            pattern_index += 1;
        }

        Ok(())
    }
}

/// Draws a 2 px dot centred on `center`. Dots beyond `±2^29` are skipped:
/// embedded-graphics doubles circle coordinates and would overflow.
fn draw_dot<C, D>(
    center: Point,
    style: embedded_graphics::primitives::PrimitiveStyle<C>,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    use embedded_graphics::primitives::Circle;
    const LIMIT: i32 = 1 << 29;
    if center.x.unsigned_abs() > LIMIT as u32 || center.y.unsigned_abs() > LIMIT as u32 {
        return Ok(());
    }
    Circle::new(Point::new(center.x - 1, center.y - 1), 2)
        .into_styled(style)
        .draw(target)
        .map_err(|_| crate::error::ChartError::RenderingError)
}

/// Draw one dash of a patterned grid line.
///
/// Horizontal and vertical dashes are a single `fill_solid` rectangle: for
/// those, [`axis_line_rect`](crate::chart::axis_line::axis_line_rect) covers exactly the pixels the styled `Line`
/// draws through per-pixel `draw_iter` (same truncation of the endpoints, so
/// the output is pixel-identical). Other orientations and widths 0 keep the
/// styled `Line`.
fn draw_dash<C, D>(
    start: Point,
    end: Point,
    style: &crate::style::LineStyle<C>,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    use crate::error::ChartError;
    use embedded_graphics::primitives::{Line, PrimitiveStyle};

    if style.width == 0 {
        // The styled `Line` draws nothing either, but may overflow next to the
        // `i32` limits.
        return Ok(());
    }
    if let Some(rect) = crate::chart::axis_line::axis_line_rect(start, end, style.width) {
        let Some(rect) = drawable_rect(rect, target.bounding_box()) else {
            return Ok(());
        };
        target
            .fill_solid(&rect, style.color)
            .map_err(|_| ChartError::RenderingError)
    } else {
        let width = drawable_stroke_width(start, end, style.width);
        Line::new(start, end)
            .into_styled(PrimitiveStyle::with_stroke(style.color, width))
            .draw(target)
            .map_err(|_| ChartError::RenderingError)
    }
}

/// Length of the segment `(dx, dy)` in pixels, computed through the math backend.
///
/// With an `f32` [`Number`](crate::math::Number) this is `sqrt(dx² + dy²)`
/// as before. The fixed-point (`I16F16`, about ±32768) and integer (`i32`
/// scaled by 1000) backends cannot hold `dx²` for screen-sized segments, so
/// there the components are halved until they fit, and the result is scaled
/// back up.
fn segment_length(dx: i32, dy: i32) -> f32 {
    #[cfg(any(feature = "floating-point", feature = "libm-math"))]
    {
        let dx_num = (dx as f32).to_number();
        let dy_num = (dy as f32).to_number();
        f32::from_number(Math::sqrt(dx_num * dx_num + dy_num * dy_num))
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
