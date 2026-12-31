//! Legend positioning and layout calculation.

use crate::error::ChartResult;
use crate::legend::clamp_i32;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// Legend position options
///
/// A legend's position does not move it when it is rendered: only the viewport
/// given to `render` does.
/// [`PositionCalculator::calculate_legend_rect`] turns a position into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum LegendPosition {
    /// Top of the chart
    Top,
    /// Bottom of the chart
    Bottom,
    /// Left side of the chart
    Left,
    /// Right side of the chart
    #[default]
    Right,
    /// Top-left corner
    TopLeft,
    /// Top-right corner
    TopRight,
    /// Bottom-left corner
    BottomLeft,
    /// Bottom-right corner
    BottomRight,
    /// Custom position with specific coordinates
    Custom(Point),
    /// Floating position (overlays the chart)
    Floating(Point),
}

/// Legend alignment within its position
///
/// The alignment has no effect at the four corners, `Custom` and `Floating`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LegendAlignment {
    /// Start alignment (left for horizontal, top for vertical)
    #[default]
    Start,
    /// Center alignment
    Center,
    /// End alignment (right for horizontal, bottom for vertical)
    End,
}

/// Margins around the legend
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LegendMargins {
    /// Top margin
    pub top: u32,
    /// Right margin
    pub right: u32,
    /// Bottom margin
    pub bottom: u32,
    /// Left margin
    pub left: u32,
}

/// Position calculator for legend layout
///
/// Computed corners saturate at `i32::MAX`, so rectangles that reach past it
/// can overlap.
#[derive(Debug, Clone)]
pub struct PositionCalculator {
    /// Chart area (total available space)
    chart_area: Rectangle,
    /// Plot area (area for actual chart content)
    plot_area: Rectangle,
    /// Legend margins
    margins: LegendMargins,
    /// Legend alignment
    alignment: LegendAlignment,
}

impl PositionCalculator {
    /// Create a new position calculator
    pub fn new(chart_area: Rectangle, plot_area: Rectangle) -> Self {
        Self {
            chart_area,
            plot_area,
            margins: LegendMargins::default(),
            alignment: LegendAlignment::Start,
        }
    }

    /// Set legend margins
    ///
    /// The margins have no effect on `Custom` and `Floating` positions.
    pub fn with_margins(mut self, margins: LegendMargins) -> Self {
        self.margins = margins;
        self
    }

    /// Set legend alignment
    ///
    /// The alignment has no effect at the four corners, `Custom` and `Floating`.
    pub fn with_alignment(mut self, alignment: LegendAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Calculate the legend rectangle for a given position and size
    pub fn calculate_legend_rect(
        &self,
        position: LegendPosition,
        legend_size: Size,
    ) -> ChartResult<Rectangle> {
        match position {
            LegendPosition::Top => self.calculate_top_position(legend_size),
            LegendPosition::Bottom => self.calculate_bottom_position(legend_size),
            LegendPosition::Left => self.calculate_left_position(legend_size),
            LegendPosition::Right => self.calculate_right_position(legend_size),
            LegendPosition::TopLeft => self.calculate_corner_position(legend_size, true, true),
            LegendPosition::TopRight => self.calculate_corner_position(legend_size, true, false),
            LegendPosition::BottomLeft => self.calculate_corner_position(legend_size, false, true),
            LegendPosition::BottomRight => {
                self.calculate_corner_position(legend_size, false, false)
            }
            LegendPosition::Custom(point) => Ok(Rectangle::new(point, legend_size)),
            LegendPosition::Floating(point) => Ok(Rectangle::new(point, legend_size)),
        }
    }

    /// Calculate the adjusted plot area when legend is positioned outside the chart
    ///
    /// A legend and margins larger than the plot area leave it empty along that
    /// side; for `Top` and `Left` its corner then lies outside the plot area.
    pub fn calculate_adjusted_plot_area(
        &self,
        position: LegendPosition,
        legend_size: Size,
    ) -> ChartResult<Rectangle> {
        match position {
            LegendPosition::Top => {
                let height_reduction = legend_size.height.saturating_add(self.margins.vertical());
                Ok(Rectangle::new(
                    Point::new(
                        self.plot_area.top_left.x,
                        clamp_i32(self.plot_area.top_left.y as i64 + height_reduction as i64),
                    ),
                    Size::new(
                        self.plot_area.size.width,
                        self.plot_area.size.height.saturating_sub(height_reduction),
                    ),
                ))
            }
            LegendPosition::Bottom => {
                let height_reduction = legend_size.height.saturating_add(self.margins.vertical());
                Ok(Rectangle::new(
                    self.plot_area.top_left,
                    Size::new(
                        self.plot_area.size.width,
                        self.plot_area.size.height.saturating_sub(height_reduction),
                    ),
                ))
            }
            LegendPosition::Left => {
                let width_reduction = legend_size.width.saturating_add(self.margins.horizontal());
                Ok(Rectangle::new(
                    Point::new(
                        clamp_i32(self.plot_area.top_left.x as i64 + width_reduction as i64),
                        self.plot_area.top_left.y,
                    ),
                    Size::new(
                        self.plot_area.size.width.saturating_sub(width_reduction),
                        self.plot_area.size.height,
                    ),
                ))
            }
            LegendPosition::Right => {
                let width_reduction = legend_size.width.saturating_add(self.margins.horizontal());
                Ok(Rectangle::new(
                    self.plot_area.top_left,
                    Size::new(
                        self.plot_area.size.width.saturating_sub(width_reduction),
                        self.plot_area.size.height,
                    ),
                ))
            }
            // Corner and floating positions don't affect plot area
            _ => Ok(self.plot_area),
        }
    }

    /// Check if the legend fits within the available space
    ///
    /// Only the edges of the chart area are checked, not the margins to them: a
    /// legend 92 wide in a chart 100 wide with margins of 8 fits at `Right`,
    /// leaving nothing of the left margin.
    pub fn validate_legend_fit(
        &self,
        position: LegendPosition,
        legend_size: Size,
    ) -> ChartResult<bool> {
        let legend_rect = self.calculate_legend_rect(position, legend_size)?;

        // For legends positioned outside the plot area (like Right position),
        // we need to check if they fit within a reasonable extended area
        // For all positions, check if legend rectangle is within chart area
        let (cx, cy) = (
            self.chart_area.top_left.x as i64,
            self.chart_area.top_left.y as i64,
        );
        let (lx, ly) = (legend_rect.top_left.x as i64, legend_rect.top_left.y as i64);
        let fits_horizontally =
            lx >= cx && lx + legend_size.width as i64 <= cx + self.chart_area.size.width as i64;
        let fits_vertically =
            ly >= cy && ly + legend_size.height as i64 <= cy + self.chart_area.size.height as i64;

        Ok(fits_horizontally && fits_vertically)
    }

    // Private helper methods (all arithmetic in i64, clamped into i32)

    fn aligned_x(&self, legend_size: Size) -> i32 {
        let left = self.chart_area.top_left.x as i64;
        let width = self.chart_area.size.width as i64;
        clamp_i32(match self.alignment {
            LegendAlignment::Start => left + self.margins.left as i64,
            LegendAlignment::Center => left + (width - legend_size.width as i64) / 2,
            LegendAlignment::End => {
                left + width - legend_size.width as i64 - self.margins.right as i64
            }
        })
    }

    fn aligned_y(&self, legend_size: Size) -> i32 {
        let top = self.chart_area.top_left.y as i64;
        let height = self.chart_area.size.height as i64;
        clamp_i32(match self.alignment {
            LegendAlignment::Start => top + self.margins.top as i64,
            LegendAlignment::Center => top + (height - legend_size.height as i64) / 2,
            LegendAlignment::End => {
                top + height - legend_size.height as i64 - self.margins.bottom as i64
            }
        })
    }

    fn near_x(&self) -> i32 {
        clamp_i32(self.chart_area.top_left.x as i64 + self.margins.left as i64)
    }

    fn far_x(&self, legend_size: Size) -> i32 {
        clamp_i32(
            self.chart_area.top_left.x as i64 + self.chart_area.size.width as i64
                - legend_size.width as i64
                - self.margins.right as i64,
        )
    }

    fn near_y(&self) -> i32 {
        clamp_i32(self.chart_area.top_left.y as i64 + self.margins.top as i64)
    }

    fn far_y(&self, legend_size: Size) -> i32 {
        clamp_i32(
            self.chart_area.top_left.y as i64 + self.chart_area.size.height as i64
                - legend_size.height as i64
                - self.margins.bottom as i64,
        )
    }

    fn calculate_top_position(&self, legend_size: Size) -> ChartResult<Rectangle> {
        let p = Point::new(self.aligned_x(legend_size), self.near_y());
        Ok(Rectangle::new(p, legend_size))
    }

    fn calculate_bottom_position(&self, legend_size: Size) -> ChartResult<Rectangle> {
        let p = Point::new(self.aligned_x(legend_size), self.far_y(legend_size));
        Ok(Rectangle::new(p, legend_size))
    }

    fn calculate_left_position(&self, legend_size: Size) -> ChartResult<Rectangle> {
        let p = Point::new(self.near_x(), self.aligned_y(legend_size));
        Ok(Rectangle::new(p, legend_size))
    }

    fn calculate_right_position(&self, legend_size: Size) -> ChartResult<Rectangle> {
        let p = Point::new(self.far_x(legend_size), self.aligned_y(legend_size));
        Ok(Rectangle::new(p, legend_size))
    }

    fn calculate_corner_position(
        &self,
        legend_size: Size,
        top: bool,
        left: bool,
    ) -> ChartResult<Rectangle> {
        let x = if left {
            self.near_x()
        } else {
            self.far_x(legend_size)
        };
        let y = if top {
            self.near_y()
        } else {
            self.far_y(legend_size)
        };
        Ok(Rectangle::new(Point::new(x, y), legend_size))
    }
}

impl LegendMargins {
    /// Create uniform margins
    pub const fn all(value: u32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// Create symmetric margins
    pub const fn symmetric(horizontal: u32, vertical: u32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    /// Create custom margins
    pub const fn new(top: u32, right: u32, bottom: u32, left: u32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// Get total horizontal margins
    pub const fn horizontal(&self) -> u32 {
        self.left.saturating_add(self.right)
    }

    /// Get total vertical margins
    pub const fn vertical(&self) -> u32 {
        self.top.saturating_add(self.bottom)
    }
}

impl LegendMargins {
    /// Set the top
    #[must_use]
    pub fn with_top(mut self, top: u32) -> Self {
        self.top = top;
        self
    }

    /// Set the right
    #[must_use]
    pub fn with_right(mut self, right: u32) -> Self {
        self.right = right;
        self
    }

    /// Set the bottom
    #[must_use]
    pub fn with_bottom(mut self, bottom: u32) -> Self {
        self.bottom = bottom;
        self
    }

    /// Set the left
    #[must_use]
    pub fn with_left(mut self, left: u32) -> Self {
        self.left = left;
        self
    }
}

impl Default for LegendMargins {
    fn default() -> Self {
        Self::all(8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_legend_margins() {
        let margins = LegendMargins::all(10);
        assert_eq!(margins.horizontal(), 20);
        assert_eq!(margins.vertical(), 20);

        let margins = LegendMargins::symmetric(5, 8);
        assert_eq!(margins.horizontal(), 10);
        assert_eq!(margins.vertical(), 16);
    }

    #[test]
    fn test_position_calculator() {
        let chart_area = Rectangle::new(Point::zero(), Size::new(200, 150));
        let plot_area = Rectangle::new(Point::new(20, 20), Size::new(160, 110));
        let calculator = PositionCalculator::new(chart_area, plot_area);

        let legend_size = Size::new(60, 40);

        // Test right position
        let legend_rect = calculator
            .calculate_legend_rect(LegendPosition::Right, legend_size)
            .unwrap();
        // Legend should be positioned within chart area, on the right side
        assert!(
            legend_rect.top_left.x + legend_size.width as i32
                <= chart_area.top_left.x + chart_area.size.width as i32
        );
        assert!(legend_rect.top_left.x >= chart_area.top_left.x);

        // Test that legend fits
        assert!(calculator
            .validate_legend_fit(LegendPosition::Right, legend_size)
            .unwrap());
    }

    #[test]
    fn test_adjusted_plot_area() {
        let chart_area = Rectangle::new(Point::zero(), Size::new(200, 150));
        let plot_area = Rectangle::new(Point::new(20, 20), Size::new(160, 110));
        let calculator = PositionCalculator::new(chart_area, plot_area);

        let legend_size = Size::new(60, 40);

        // Test right position adjustment
        let adjusted = calculator
            .calculate_adjusted_plot_area(LegendPosition::Right, legend_size)
            .unwrap();
        assert!(adjusted.size.width < plot_area.size.width);

        // Test bottom position adjustment
        let adjusted = calculator
            .calculate_adjusted_plot_area(LegendPosition::Bottom, legend_size)
            .unwrap();
        assert!(adjusted.size.height < plot_area.size.height);
    }
}
