//! Bar chart implementation with no_std compatibility.
//!
//! This module provides a comprehensive bar chart implementation optimized for embedded systems.
//! It supports both vertical and horizontal orientations, multiple styling options, and efficient
//! rendering while maintaining memory efficiency suitable for resource-constrained environments.
//!
//! # Features
//!
//! - **Dual orientation**: Support for both vertical and horizontal bar charts
//! - **Flexible bar width**: Fixed width, proportional width, or automatic sizing
//! - **Multi-color support**: Up to 16 different bar colors with automatic cycling
//! - **Customizable spacing**: Configurable spacing between bars
//! - **Border styling**: Optional borders with customizable styles
//! - **Stacked bars**: Not drawn by `BarChart`; use `AnimatedStackedBarChart`
//!   (feature `stacked-charts`)
//! - **Memory efficient**: Static allocation with compile-time bounds
//!
//! # Baseline
//!
//! Every bar starts at the value zero, so its length is proportional to its
//! value, rounded to whole pixels. The value axis runs from the smallest value
//! or 0, whichever is lower, to the largest value or 0, whichever is higher,
//! and fills the draw area. Positive bars grow up (vertical) or right
//! (horizontal), negative ones down or left.
//!
//! - **No negative value**: the bars stand on the bottom (left) edge.
//! - **All values negative**: the bars hang from the top (right) edge.
//! - **All values equal**: every bar fills the draw area, or is 1 pixel long
//!   if the values are 0.
//! - **0, or too small for a pixel**: a bar is at least 1 pixel long and stays
//!   inside the draw area. 0 is drawn on the positive side of the baseline, or
//!   on the negative side if there is no positive value but a negative one.
//! - **NaN and infinite values**: no bar is drawn, its place stays empty, and
//!   the value does not change the other bars.
//!
//! `AnimatedBarChart` draws the same way, with the range of the data of each
//! frame.
//!
//! # Anti-aliasing
//!
//! Bars are axis-aligned rectangles at integer pixel positions, with an
//! optional rectangular border. They stay crisp when the `anti-aliasing`
//! feature is enabled: no coverage blending is applied, because blending an
//! axis-aligned edge would only blur it. Output is identical with the feature
//! on or off.
//!
//! # Basic Usage
//!
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! // Create sample data
//! let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
//! data.push(Point2D::new(0.0, 10.0))?;
//! data.push(Point2D::new(1.0, 20.0))?;
//! data.push(Point2D::new(2.0, 15.0))?;
//!
//! // Create a basic bar chart
//! let chart = BarChart::builder()
//!     .orientation(BarOrientation::Vertical)
//!     .bar_width(BarWidth::Fixed(20))
//!     .colors(&[Rgb565::BLUE])
//!     .build()?;
//!
//! // Configure the chart
//! let config: ChartConfig<Rgb565> = ChartConfig::default();
//! let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
//!
//! // Render to display (display would be provided by your embedded target)
//! // chart.draw(&data, &config, viewport, &mut display)?;
//! # Ok::<(), embedded_charts::error::ChartError>(())
//! ```
//!
//! # Advanced Styling
//!
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let line_style = LineStyle::solid(Rgb565::BLACK);
//! let border_style = BorderStyle::new(line_style);
//! let chart = BarChart::builder()
//!     .orientation(BarOrientation::Horizontal)
//!     .bar_width(BarWidth::Percentage(0.8)) // 80% of each bar's slot
//!     .spacing(5)
//!     .with_border(border_style)
//!     .colors(&[Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN])
//!     .build()?;
//! # Ok::<(), embedded_charts::error::ChartError>(())
//! ```
//!
//! # Multi-Series Bar Charts
//!
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! // Create multi-series data
//! let mut multi_series: MultiSeries<Point2D, 8, 256> = MultiSeries::new();
//! let series1 = data_points![(0.0, 10.0), (1.0, 15.0), (2.0, 12.0)];
//! let series2 = data_points![(0.0, 8.0), (1.0, 18.0), (2.0, 14.0)];
//!
//! multi_series.add_series(series1)?;
//! multi_series.add_series(series2)?;
//!
//! // Create chart with multiple colors
//! let chart = BarChart::builder()
//!     .bar_width(BarWidth::Auto)
//!     .spacing(2)
//!     .colors(&[Rgb565::BLUE, Rgb565::RED])
//!     .build()?;
//! # Ok::<(), embedded_charts::error::ChartError>(())
//! ```

use crate::chart::traits::{shortened_title, Chart, ChartBuilder, ChartConfig};
use crate::data::{DataPoint, DataSeries};
use crate::error::{ChartError, ChartResult};
use crate::style::BorderStyle;
use embedded_graphics::{
    draw_target::DrawTarget,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use heapless::Vec;

/// Bar chart implementation for displaying categorical data.
///
/// A bar chart displays data using rectangular bars with lengths proportional to the values
/// they represent, starting at the value zero (see the module documentation
/// for negative, equal and non-finite values). This implementation supports both vertical and horizontal orientations,
/// making it suitable for various data visualization needs on embedded displays.
///
/// # Features
///
/// - Configurable bar orientation (vertical/horizontal)
/// - Flexible bar width options (fixed, proportional, automatic)
/// - Multi-color support with automatic color cycling
/// - Customizable spacing and borders
/// - No stacking: for stacked bars use `AnimatedStackedBarChart` (feature
///   `stacked-charts`)
/// - Memory-efficient static allocation
///
/// # Memory Usage
///
/// The bar chart uses static allocation with:
/// - Up to 16 bar colors stored in a heapless vector
/// - Screen coordinate calculations for bar positioning
/// - Efficient rendering with minimal temporary storage
///
/// # Examples
///
/// Basic vertical bar chart:
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_graphics::pixelcolor::Rgb565;
///
/// let chart: BarChart<Rgb565> = BarChart::new();
/// let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
/// data.push(Point2D::new(0.0, 10.0))?;
/// data.push(Point2D::new(1.0, 20.0))?;
/// # Ok::<(), embedded_charts::error::DataError>(())
/// ```
///
/// Horizontal bar chart with custom styling:
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_graphics::pixelcolor::Rgb565;
///
/// let chart = BarChart::builder()
///     .orientation(BarOrientation::Horizontal)
///     .bar_width(BarWidth::Fixed(25))
///     .spacing(3)
///     .colors(&[Rgb565::GREEN])
///     .build()?;
/// # Ok::<(), embedded_charts::error::ChartError>(())
/// ```
#[derive(Debug, Clone)]
pub struct BarChart<C: PixelColor> {
    style: BarChartStyle<C>,
    config: ChartConfig<C>,
    orientation: BarOrientation,
}

/// Style configuration for bar charts.
///
/// This structure contains all visual styling options for bar charts,
/// including colors, dimensions, spacing, and border styles.
///
/// # Examples
///
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_graphics::pixelcolor::Rgb565;
///
/// let mut colors = heapless::Vec::new();
/// colors.push(Rgb565::BLUE).unwrap();
/// colors.push(Rgb565::RED).unwrap();
///
/// let style = BarChartStyle {
///     bar_colors: colors,
///     bar_width: BarWidth::Fixed(20),
///     spacing: 5,
///     border: None,
///     stacked: false,
/// };
/// ```
#[derive(Debug, Clone)]
pub struct BarChartStyle<C: PixelColor> {
    /// Colors for the bars.
    ///
    /// The chart cycles through these colors, one bar after the other. At most
    /// 16 colors are kept.
    ///
    /// With an empty list, `draw` returns
    /// [`ChartError::InvalidConfiguration`] when it comes to draw a bar, after
    /// the background has been painted. With an empty draw area (margins as
    /// large as the viewport) there is no bar to draw and `draw` succeeds.
    pub bar_colors: Vec<C, 16>,
    /// Width configuration for bars.
    ///
    /// Determines how bar widths are calculated based on available space.
    pub bar_width: BarWidth,
    /// Spacing between bars in pixels.
    ///
    /// This spacing is applied between individual bars and between groups
    /// in multi-series charts.
    pub spacing: u32,
    /// Optional border style for bars.
    ///
    /// When `Some`, draws borders around each bar with the specified style.
    /// When `None`, bars are drawn without borders.
    pub border: Option<BorderStyle<C>>,
    /// Has no effect: `BarChart` draws a single data series, so there is
    /// nothing to stack. For stacked bars use `AnimatedStackedBarChart`
    /// (feature `stacked-charts`).
    pub stacked: bool,
}

/// Bar orientation options.
///
/// Determines whether bars extend vertically (from bottom to top) or
/// horizontally (from left to right). Negative values extend the other way.
///
/// # Examples
///
/// ```rust
/// use embedded_charts::prelude::*;
///
/// // Vertical bars (traditional bar chart)
/// let vertical = BarOrientation::Vertical;
///
/// // Horizontal bars (useful for long category names)
/// let horizontal = BarOrientation::Horizontal;
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarOrientation {
    /// Vertical bars extending from bottom to top.
    ///
    /// This is the traditional bar chart orientation where bars grow upward
    /// from a baseline at zero, and downward for negative values. The baseline
    /// is the bottom edge if no value is negative. Best for time-series data or
    /// when category names are short.
    Vertical,
    /// Horizontal bars extending from left to right.
    ///
    /// Useful when category names are long or when you want to emphasize
    /// the comparison between values. The baseline is at zero: the left edge if
    /// no value is negative. Negative values extend to the left of it.
    Horizontal,
}

/// Bar width configuration options.
///
/// Determines how the width of bars is calculated based on the available
/// chart space and the number of data points.
///
/// # Examples
///
/// ```rust
/// use embedded_charts::prelude::*;
///
/// // Fixed width bars
/// let fixed = BarWidth::Fixed(20); // 20 pixels wide
///
/// // Percentage width (80% of the slot of each bar)
/// let percentage = BarWidth::Percentage(0.8);
///
/// // Automatic width calculation
/// let auto = BarWidth::Auto;
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BarWidth {
    /// Fixed width in pixels.
    ///
    /// Each bar gets the specified width regardless of the available space or
    /// number of data points, and the bars follow each other `spacing` pixels
    /// apart. They may leave space unused, or not all fit: a bar that crosses
    /// the end of the draw area is cut off there, and bars that start past it
    /// are not drawn. `draw` reports no error for this. (A border 2 pixels or
    /// more wide can still show at that end for a bar that is not drawn.)
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::prelude::*;
    ///
    /// let width = BarWidth::Fixed(25); // 25 pixels wide
    /// ```
    Fixed(u32),
    /// Percentage of available space per bar (0.0 to 1.0).
    ///
    /// Each bar gets a slot of `(available size - total spacing) / number of
    /// bars` pixels, rounded down, where the available size is the width of the
    /// draw area for vertical bars and its height for horizontal bars. The bar
    /// takes this share of its slot, rounded down, and is centred in it. For
    /// example, 0.8 means each bar uses 80% of its slot, leaving 20% empty.
    ///
    /// Values are clamped to `0.0..=1.0`; 0.0 and NaN draw no bar. A share
    /// above 0 is at least 1 pixel wide. If the slot would be less than 1
    /// pixel, bars are 1 pixel wide with the spacing between them, and those
    /// past the end of the draw area are not drawn.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::prelude::*;
    ///
    /// let width = BarWidth::Percentage(0.7); // 70% of allocated space
    /// ```
    Percentage(f32),
    /// Automatic width calculation based on available space and data count.
    ///
    /// Each bar is `(available size - total spacing) / number of bars` pixels
    /// wide, rounded down, but at least 5 pixels. When that minimum applies,
    /// not all bars may fit: a bar that crosses the end of the draw area is cut
    /// off there, and bars that start past it are not drawn. `draw` reports no
    /// error for this. (A border 2 pixels or more wide can still show at that
    /// end for a bar that is not drawn.)
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::prelude::*;
    ///
    /// let width = BarWidth::Auto; // Automatic calculation
    /// ```
    Auto,
}

impl<C: PixelColor> BarChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new bar chart with default styling.
    ///
    /// This creates a bar chart with:
    /// - Vertical orientation
    /// - Single blue bar color
    /// - Automatic bar width
    /// - 5-pixel spacing between bars
    /// - No borders
    /// - Default margins (10 pixels on all sides)
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::prelude::*;
    /// use embedded_graphics::pixelcolor::Rgb565;
    ///
    /// let chart: BarChart<Rgb565> = BarChart::new();
    /// ```
    pub fn new() -> Self {
        Self {
            style: BarChartStyle::default(),
            config: ChartConfig::default(),
            orientation: BarOrientation::Vertical,
        }
    }

    /// Create a builder for configuring the bar chart.
    ///
    /// The builder pattern provides a fluent interface for configuring
    /// all aspects of the bar chart before creation.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::prelude::*;
    /// use embedded_graphics::pixelcolor::Rgb565;
    ///
    /// let chart = BarChart::builder()
    ///     .orientation(BarOrientation::Horizontal)
    ///     .bar_width(BarWidth::Fixed(30))
    ///     .spacing(8)
    ///     .colors(&[Rgb565::GREEN])
    ///     .build()?;
    /// # Ok::<(), embedded_charts::error::ChartError>(())
    /// ```
    pub fn builder() -> BarChartBuilder<C> {
        BarChartBuilder::new()
    }

    /// Set the bar chart style configuration.
    ///
    /// This replaces the entire style configuration with the provided one.
    /// Use the builder pattern for more granular control.
    ///
    /// # Arguments
    ///
    /// * `style` - The new bar chart style configuration
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::prelude::*;
    /// use embedded_graphics::pixelcolor::Rgb565;
    ///
    /// let mut chart: BarChart<Rgb565> = BarChart::new();
    /// let mut colors = heapless::Vec::new();
    /// colors.push(Rgb565::BLUE).unwrap();
    /// colors.push(Rgb565::RED).unwrap();
    ///
    /// let style = BarChartStyle {
    ///     bar_colors: colors,
    ///     bar_width: BarWidth::Fixed(25),
    ///     spacing: 3,
    ///     border: None,
    ///     stacked: false,
    /// };
    /// chart.set_style(style);
    /// ```
    pub fn set_style(&mut self, style: BarChartStyle<C>) {
        self.style = style;
    }

    /// Get the current bar chart style configuration.
    ///
    /// Returns a reference to the current style configuration,
    /// allowing inspection of current settings.
    ///
    /// # Returns
    ///
    /// A reference to the current `BarChartStyle`
    pub fn style(&self) -> &BarChartStyle<C> {
        &self.style
    }

    /// Set the chart configuration.
    ///
    /// This includes general chart settings like title, background color,
    /// margins, and grid visibility.
    ///
    /// [`Chart::draw`] uses the config passed to it, not this one. To draw with
    /// this config, pass [`config()`](Self::config) to `draw`.
    ///
    /// # Arguments
    ///
    /// * `config` - The new chart configuration
    pub fn set_config(&mut self, config: ChartConfig<C>) {
        self.config = config;
    }

    /// Get the chart configuration
    pub fn config(&self) -> &ChartConfig<C> {
        &self.config
    }

    /// Set the bar orientation
    pub fn set_orientation(&mut self, orientation: BarOrientation) {
        self.orientation = orientation;
    }

    /// Get the bar orientation
    pub fn orientation(&self) -> BarOrientation {
        self.orientation
    }

    /// Calculate each bar's rectangle and draw it immediately (no intermediate buffer)
    fn draw_bars<D>(
        &self,
        target: &mut D,
        data: &crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>,
        config: &ChartConfig<C>,
        viewport: Rectangle,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let draw_area = config.margins.apply_to(viewport);

        let data_count = data.len();
        if data_count == 0 {
            return Ok(());
        }

        // Calculate bar width, its offset from where the bar's space starts,
        // and the distance from one bar to the next
        let available_width = match self.orientation {
            BarOrientation::Vertical => draw_area.size.width,
            BarOrientation::Horizontal => draw_area.size.height,
        };
        let total_spacing = self
            .style
            .spacing
            .saturating_mul((data_count as u32).saturating_sub(1));
        let slot_width = available_width.saturating_sub(total_spacing) / data_count as u32;
        let (bar_width, offset, step) = match self.style.bar_width {
            BarWidth::Fixed(width) => (width, 0, width),
            BarWidth::Percentage(pct) => {
                let share = pct.clamp(0.0, 1.0);
                // A share above zero is at least one pixel wide, and then the
                // slot is too: bars with no whole pixel to share follow each
                // other and are clipped at the end of the draw area.
                let (min_width, slot) = if share > 0.0 {
                    (1, slot_width.max(1))
                } else {
                    (0, slot_width)
                };
                let width = ((slot as f32 * share) as u32).max(min_width).min(slot);
                (width, (slot - width) / 2, slot)
            }
            BarWidth::Auto => {
                // Ensure minimum bar width for visibility
                let width = slot_width.max(5);
                (width, 0, width)
            }
        };
        let step = step as i64 + self.style.spacing as i64;

        // Nothing to draw in an empty draw area (viewport smaller than margins)
        if draw_area.size.width == 0 || draw_area.size.height == 0 {
            return Ok(());
        }

        // Calculate positions and sizes for each bar. Positions are kept in i64
        // and every bar is clipped to the draw area, so no coordinate overflows
        // (the viewport corner may sit at the i32 limits) and no rectangle can
        // be wider or taller than the draw area.
        let area_left = draw_area.top_left.x as i64;
        let area_top = draw_area.top_left.y as i64;
        // Sizes above i32::MAX cannot be converted to a Point by
        // embedded-graphics, so the area is capped at i32::MAX.
        let area_right =
            (area_left + draw_area.size.width.min(i32::MAX as u32) as i64).min(i32::MAX as i64);
        let area_bottom =
            (area_top + draw_area.size.height.min(i32::MAX as u32) as i64).min(i32::MAX as i64);
        if area_right <= area_left || area_bottom <= area_top {
            return Ok(());
        }

        // The value axis covers the finite values and zero.
        let (mut lowest, mut highest) = (0.0f32, 0.0f32);
        for point in data.iter() {
            let y = point.y();
            if y.is_finite() {
                lowest = lowest.min(y);
                highest = highest.max(y);
            }
        }
        let length = match self.orientation {
            BarOrientation::Vertical => area_bottom - area_top,
            BarOrientation::Horizontal => area_right - area_left,
        };
        let below = Self::pixels_below_zero(lowest, highest, length);
        let above = length - below;

        let mut current_pos: i64 = offset as i64;
        for (index, point) in data.iter().enumerate() {
            // A bar whose value is not finite (NaN, ±inf) has no length and is
            // skipped.
            let y = point.y();
            if !y.is_finite() {
                current_pos += step;
                continue;
            }

            // The pixels the bar covers, counted from the low end of the value
            // axis. Zero belongs to the positive side if there is one; in an
            // area of one pixel both signs share the side that has it.
            let (start, end) = if above > 0 && (y >= 0.0 || below == 0) {
                (below, below + Self::bar_length(y, highest, above))
            } else {
                (below - Self::bar_length(y, lowest, below), below)
            };

            let (left, top, right, bottom) = match self.orientation {
                BarOrientation::Vertical => (
                    area_left + current_pos,
                    area_bottom - end,
                    area_left + current_pos + bar_width as i64,
                    area_bottom - start,
                ),
                BarOrientation::Horizontal => (
                    area_left + start,
                    area_top + current_pos,
                    area_left + end,
                    area_top + current_pos + bar_width as i64,
                ),
            };

            // Clip to the draw area: a bar past the area collapses to a
            // zero-sized rectangle and draws nothing.
            let left = left.clamp(area_left, area_right);
            let right = right.clamp(area_left, area_right);
            let top = top.clamp(area_top, area_bottom);
            let bottom = bottom.clamp(area_top, area_bottom);
            let bar_rect = Rectangle::new(
                Point::new(left as i32, top as i32),
                Size::new((right - left) as u32, (bottom - top) as u32),
            );

            self.draw_bar(bar_rect, index, target)?;
            current_pos += step;
        }

        Ok(())
    }

    /// How many of the `length` pixels of the value axis lie below zero, for an
    /// axis from `lowest` (at most 0) to `highest` (at least 0). Each sign that
    /// occurs gets at least one pixel if `length` allows it.
    fn pixels_below_zero(lowest: f32, highest: f32, length: i64) -> i64 {
        if lowest >= 0.0 {
            return 0;
        }
        if highest <= 0.0 {
            return length;
        }
        let range = highest - lowest;
        let share = if range.is_finite() {
            -lowest / range
        } else {
            // The range overflows f32 (e.g. f32::MIN..f32::MAX): halve every
            // term first so the subtraction stays finite.
            -lowest * 0.5 / (highest * 0.5 - lowest * 0.5)
        };
        // `length` is at least 1, so this is at least 0
        ((share * length as f32 + 0.5) as i64)
            .max(1)
            .min(length - 1)
    }

    /// Length in pixels of the bar of `y`, on a side of the baseline that is
    /// `side` pixels long and ends at the value `extreme`: at least 1, for
    /// visibility, and at most `side`.
    fn bar_length(y: f32, extreme: f32, side: i64) -> i64 {
        // 0 / 0 is NaN, which converts to 0
        ((y / extreme * side as f32 + 0.5) as i64).min(side).max(1)
    }

    /// Draw a single bar
    fn draw_bar<D>(
        &self,
        bar_rect: Rectangle,
        color_index: usize,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // Get bar color (cycle through available colors)
        let bar_color = if !self.style.bar_colors.is_empty() {
            self.style.bar_colors[color_index % self.style.bar_colors.len()]
        } else {
            return Err(ChartError::InvalidConfiguration);
        };

        // Draw filled bar directly. A fill-only `PrimitiveStyle` draws a
        // rectangle with exactly this one `fill_solid` call (its fill area is
        // the rectangle itself); calling it here keeps the `Styled` value and
        // its draw frame off the stack.
        target
            .fill_solid(&bar_rect, bar_color)
            .map_err(|_| ChartError::RenderingError)?;

        // Draw border if specified
        if let Some(border) = &self.style.border {
            if border.visible {
                bar_rect
                    .into_styled(PrimitiveStyle::with_stroke(
                        border.line.color,
                        border.line.width,
                    ))
                    .draw(target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }

        Ok(())
    }
}

impl<C: PixelColor> Default for BarChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor> Chart<C> for BarChart<C>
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
        <<Self::Data as DataSeries>::Item as DataPoint>::X: Into<f32> + Copy + PartialOrd,
        <<Self::Data as DataSeries>::Item as DataPoint>::Y: Into<f32> + Copy + PartialOrd,
    {
        if data.is_empty() {
            return Err(ChartError::InsufficientData);
        }

        // Draw background if specified
        if let Some(bg_color) = config.background_color {
            // Clip to what an i32 coordinate can reach: embedded-graphics
            // computes the rectangle centre (`top_left + size / 2`) when
            // filling, which overflows (panic in debug builds) for a viewport
            // whose far edge is past i32::MAX.
            let max_w =
                (i32::MAX as i64 - viewport.top_left.x as i64).clamp(0, i32::MAX as i64) as u32;
            let max_h =
                (i32::MAX as i64 - viewport.top_left.y as i64).clamp(0, i32::MAX as i64) as u32;
            Rectangle::new(
                viewport.top_left,
                Size::new(
                    viewport.size.width.min(max_w),
                    viewport.size.height.min(max_h),
                ),
            )
            .into_styled(PrimitiveStyle::with_fill(bg_color))
            .draw(target)
            .map_err(|_| ChartError::RenderingError)?;
        }

        // A series of NaN points only is an error, like an empty one
        data.bounds()?;

        // Compute and draw each bar in turn
        self.draw_bars(target, data, config, viewport)
    }
}

impl<C: PixelColor> Default for BarChartStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        let mut colors = Vec::new();
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::BLUE.into());
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::RED.into());
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::GREEN.into());
        let _ = colors.push(embedded_graphics::pixelcolor::Rgb565::YELLOW.into());

        Self {
            bar_colors: colors,
            bar_width: BarWidth::Auto,
            spacing: 2,
            border: None,
            stacked: false,
        }
    }
}

/// Builder for bar charts
#[derive(Debug)]
pub struct BarChartBuilder<C: PixelColor> {
    style: BarChartStyle<C>,
    config: ChartConfig<C>,
    orientation: BarOrientation,
}

impl<C: PixelColor> BarChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new bar chart builder
    pub fn new() -> Self {
        Self {
            style: BarChartStyle::default(),
            config: ChartConfig::default(),
            orientation: BarOrientation::Vertical,
        }
    }

    /// Set the bar orientation
    pub fn orientation(mut self, orientation: BarOrientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Set bar colors
    ///
    /// Only the first 16 are kept. An empty list makes `draw` fail, see
    /// [`BarChartStyle::bar_colors`].
    pub fn colors(mut self, colors: &[C]) -> Self {
        self.style.bar_colors.clear();
        for &color in colors {
            if self.style.bar_colors.push(color).is_err() {
                break; // Reached capacity
            }
        }
        self
    }

    /// Set bar width
    pub fn bar_width(mut self, width: BarWidth) -> Self {
        self.style.bar_width = width;
        self
    }

    /// Set spacing between bars
    pub fn spacing(mut self, spacing: u32) -> Self {
        self.style.spacing = spacing;
        self
    }

    /// Add a border to bars
    pub fn with_border(mut self, border: BorderStyle<C>) -> Self {
        self.style.border = Some(border);
        self
    }

    /// Set [`BarChartStyle::stacked`]. It has no effect: the chart draws a
    /// single data series. For stacked bars use `AnimatedStackedBarChart`
    /// (feature `stacked-charts`).
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.style.stacked = stacked;
        self
    }

    /// Set the chart title
    ///
    /// At most 64 bytes are kept: a longer title is cut at the last character
    /// boundary that fits.
    ///
    /// The title is stored in the chart's config; this chart does not draw it.
    pub fn with_title(mut self, title: &str) -> Self {
        self.config.title = Some(shortened_title(title));
        self
    }

    /// Set the background color
    pub fn background_color(mut self, color: C) -> Self {
        self.config.background_color = Some(color);
        self
    }
}

impl<C: PixelColor> ChartBuilder<C> for BarChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Chart = BarChart<C>;
    type Error = ChartError;

    fn build(self) -> Result<Self::Chart, Self::Error> {
        Ok(BarChart {
            style: self.style,
            config: self.config,
            orientation: self.orientation,
        })
    }
}

impl<C: PixelColor> Default for BarChartBuilder<C>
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
    fn test_bar_chart_creation() {
        let chart: BarChart<Rgb565> = BarChart::new();
        assert_eq!(chart.orientation(), BarOrientation::Vertical);
        assert!(!chart.style().stacked);
    }

    #[test]
    fn test_bar_chart_builder() {
        let chart: BarChart<Rgb565> = BarChart::builder()
            .orientation(BarOrientation::Horizontal)
            .colors(&[Rgb565::RED, Rgb565::BLUE])
            .bar_width(BarWidth::Fixed(30))
            .spacing(5)
            .with_title("Test Bar Chart")
            .build()
            .unwrap();

        assert_eq!(chart.orientation(), BarOrientation::Horizontal);
        assert_eq!(chart.style().bar_colors.len(), 2);
        assert_eq!(chart.style().spacing, 5);
        assert_eq!(
            chart.config().title.as_ref().map(|s| s.as_str()),
            Some("Test Bar Chart")
        );
    }

    #[test]
    fn test_bar_width_types() {
        assert_eq!(BarWidth::Fixed(20), BarWidth::Fixed(20));

        let percentage = BarWidth::Percentage(0.8);
        if let BarWidth::Percentage(pct) = percentage {
            assert_eq!(pct, 0.8);
        }

        assert_eq!(BarWidth::Auto, BarWidth::Auto);
    }
}

/// Animated bar chart that extends BarChart with animation capabilities
#[cfg(feature = "animations")]
#[derive(Debug, Clone)]
pub struct AnimatedBarChart<C: PixelColor> {
    /// Base bar chart
    base_chart: BarChart<C>,
    /// Current animated data (interpolated values)
    current_data: Option<crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>>,
}

#[cfg(feature = "animations")]
impl<C: PixelColor> AnimatedBarChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new animated bar chart
    pub fn new() -> Self {
        Self {
            base_chart: BarChart::new(),
            current_data: None,
        }
    }

    /// Create a builder for configuring the animated bar chart
    pub fn builder() -> AnimatedBarChartBuilder<C> {
        AnimatedBarChartBuilder::new()
    }

    /// Set the bar chart style
    pub fn set_style(&mut self, style: BarChartStyle<C>) {
        self.base_chart.set_style(style);
    }

    /// Get the current bar chart style
    pub fn style(&self) -> &BarChartStyle<C> {
        self.base_chart.style()
    }

    /// Set the chart configuration
    pub fn set_config(&mut self, config: ChartConfig<C>) {
        self.base_chart.set_config(config);
    }

    /// Get the chart configuration
    pub fn config(&self) -> &ChartConfig<C> {
        self.base_chart.config()
    }

    /// Set the bar orientation
    pub fn set_orientation(&mut self, orientation: BarOrientation) {
        self.base_chart.set_orientation(orientation);
    }

    /// Get the bar orientation
    pub fn orientation(&self) -> BarOrientation {
        self.base_chart.orientation()
    }

    /// Get the current animated data or fallback to empty series
    fn get_render_data(
        &self,
    ) -> crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256> {
        self.current_data.clone().unwrap_or_default()
    }

    /// Interpolate between two data series based on animation progress
    #[allow(dead_code)]
    fn interpolate_data(
        &self,
        from_data: &crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>,
        to_data: &crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>,
        progress: f32,
    ) -> ChartResult<crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>> {
        let mut result = crate::data::series::StaticDataSeries::new();

        // Handle different data sizes by taking the minimum
        let min_len = from_data.len().min(to_data.len());

        for i in 0..min_len {
            if let (Some(from_point), Some(to_point)) = (from_data.get(i), to_data.get(i)) {
                let interpolated_x = from_point.x() + (to_point.x() - from_point.x()) * progress;
                let interpolated_y = from_point.y() + (to_point.y() - from_point.y()) * progress;

                result
                    .push(crate::data::point::Point2D::new(
                        interpolated_x,
                        interpolated_y,
                    ))
                    .map_err(|_| crate::error::ChartError::MemoryFull)?;
            }
        }

        Ok(result)
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor> Default for AnimatedBarChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor> Chart<C> for AnimatedBarChart<C>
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
        Self::Data: crate::data::DataSeries,
        <Self::Data as crate::data::DataSeries>::Item: crate::data::DataPoint,
        <<Self::Data as crate::data::DataSeries>::Item as crate::data::DataPoint>::X:
            Into<f32> + Copy + PartialOrd,
        <<Self::Data as crate::data::DataSeries>::Item as crate::data::DataPoint>::Y:
            Into<f32> + Copy + PartialOrd,
    {
        // Use animated data if available, otherwise use provided data
        if self.current_data.is_some() {
            let render_data = self.get_render_data();
            self.base_chart.draw(&render_data, config, viewport, target)
        } else {
            self.base_chart.draw(data, config, viewport, target)
        }
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor> crate::chart::traits::AnimatedChart<C> for AnimatedBarChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type AnimatedData = crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>;

    fn draw_animated<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: embedded_graphics::primitives::Rectangle,
        target: &mut D,
        _progress: crate::animation::Progress,
    ) -> ChartResult<()>
    where
        D: embedded_graphics::draw_target::DrawTarget<Color = C>,
    {
        // Use the provided data which should already be interpolated by the caller
        self.base_chart.draw(data, config, viewport, target)
    }

    fn create_transition_animator(
        &self,
        from_data: Self::AnimatedData,
        to_data: Self::AnimatedData,
        easing: crate::animation::EasingFunction,
    ) -> crate::animation::ChartAnimator<Self::AnimatedData> {
        crate::animation::ChartAnimator::new(from_data, to_data, easing)
    }

    fn extract_animated_data(&self, data: &Self::Data) -> ChartResult<Self::AnimatedData> {
        // Clone the data series for animation
        Ok(data.clone())
    }
}

/// Builder for animated bar charts
#[cfg(feature = "animations")]
#[derive(Debug)]
pub struct AnimatedBarChartBuilder<C: PixelColor> {
    base_builder: BarChartBuilder<C>,
    frame_rate: u32,
}

#[cfg(feature = "animations")]
impl<C: PixelColor> AnimatedBarChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new animated bar chart builder
    pub fn new() -> Self {
        Self {
            base_builder: BarChartBuilder::new(),
            frame_rate: 60,
        }
    }

    /// Set the target frame rate
    pub fn frame_rate(mut self, fps: u32) -> Self {
        self.frame_rate = fps.clamp(1, 120);
        self
    }

    /// Set the bar orientation
    pub fn orientation(mut self, orientation: BarOrientation) -> Self {
        self.base_builder = self.base_builder.orientation(orientation);
        self
    }

    /// Set bar colors
    ///
    /// Only the first 16 are kept. An empty list makes `draw` fail, see
    /// [`BarChartStyle::bar_colors`].
    pub fn colors(mut self, colors: &[C]) -> Self {
        self.base_builder = self.base_builder.colors(colors);
        self
    }

    /// Set bar width
    pub fn bar_width(mut self, width: BarWidth) -> Self {
        self.base_builder = self.base_builder.bar_width(width);
        self
    }

    /// Set spacing between bars
    pub fn spacing(mut self, spacing: u32) -> Self {
        self.base_builder = self.base_builder.spacing(spacing);
        self
    }

    /// Add a border to bars
    pub fn with_border(mut self, border: BorderStyle<C>) -> Self {
        self.base_builder = self.base_builder.with_border(border);
        self
    }

    /// Set [`BarChartStyle::stacked`]. It has no effect: the chart draws a
    /// single data series. For stacked bars use `AnimatedStackedBarChart`
    /// (feature `stacked-charts`).
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.base_builder = self.base_builder.stacked(stacked);
        self
    }

    /// Set the chart title
    ///
    /// At most 64 bytes are kept: a longer title is cut at the last character
    /// boundary that fits.
    ///
    /// The title is stored in the chart's config; this chart does not draw it.
    pub fn with_title(mut self, title: &str) -> Self {
        self.base_builder = self.base_builder.with_title(title);
        self
    }

    /// Set the background color
    pub fn background_color(mut self, color: C) -> Self {
        self.base_builder = self.base_builder.background_color(color);
        self
    }

    /// Build the animated bar chart
    pub fn build(self) -> ChartResult<AnimatedBarChart<C>> {
        let base_chart = self.base_builder.build()?;

        Ok(AnimatedBarChart {
            base_chart,
            current_data: None,
        })
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor> Default for AnimatedBarChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}
