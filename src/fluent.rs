//! Fluent API for creating charts with an intuitive, readable syntax.
//!
//! Short builders for line and bar charts with preset colors. They build the
//! same `LineChart` and `BarChart` as the core builders, without
//! heap allocation. The fluent builders themselves are larger than those
//! charts, because they hold the data they are given until `build`: the line
//! builder has room for one 256-point series and a further eight, which is
//! about 19 KB of stack with `Rgb565`.
//!
//! # Builders configure style only
//!
//! The charts returned by these builders and by [`quick`] hold no data and no
//! title. `data_from_tuples`, `series`, `title` and the `data` argument of the
//! [`quick`] functions are accepted, but `build` does not carry them
//! into the chart. Pass the data to
//! [`Chart::draw`](crate::chart::traits::Chart::draw). Line and bar charts do
//! not draw a title, so draw it yourself, for example with
//! `embedded_graphics::text::Text`.
//!
//! # Examples
//!
//! ## Line Chart
//! ```rust
//! # #[cfg(feature = "line")]
//! # {
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::fluent::Chart;
//! use embedded_charts::prelude::*;
//! // `fluent::Chart` hides the prelude's `Chart` trait, which provides `draw`.
//! use embedded_charts::chart::traits::Chart as _;
//!
//! # let mut display = embedded_graphics::mock_display::MockDisplay::<Rgb565>::new();
//! # display.set_allow_overdraw(true);
//! # display.set_allow_out_of_bounds_drawing(true);
//! let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
//! let chart = Chart::line().color(Rgb565::BLUE).build()?;
//!
//! // The data goes to `draw`, not to the fluent builder.
//! let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
//! chart.draw(&data, chart.config(), viewport, &mut display)?;
//! # Ok(())
//! # }
//! # test().unwrap();
//! # }
//! ```
//!
//! ## Preset Style
//! ```rust
//! # #[cfg(feature = "line")]
//! # {
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::fluent::{Chart, ChartPreset};
//! use embedded_charts::prelude::*;
//!
//! let chart: LineChart<Rgb565> = Chart::line()
//!     .preset(ChartPreset::Professional)
//!     .with_markers()
//!     .build()?;
//! # Ok(())
//! # }
//! # test().unwrap();
//! # }
//! ```

#[cfg(any(feature = "line", feature = "bar"))]
use crate::chart::traits::ChartBuilder;
#[allow(unused_imports)]
use crate::data::MultiSeries;
#[cfg(any(feature = "line", feature = "bar"))]
use crate::data::{Point2D, StaticDataSeries};
#[cfg(any(feature = "line", feature = "bar"))]
use crate::error::ChartResult;
#[cfg(any(feature = "line", feature = "bar"))]
use embedded_graphics::prelude::*;
#[cfg(any(feature = "line", feature = "bar"))]
use heapless::String;

/// Chart presets for common styling patterns.
///
/// A preset sets the line or bar color and, for line charts, the line width.
/// It changes nothing else (no background or text colors). A color or width
/// set on the builder wins over the preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChartPreset {
    /// Blue; 2 px lines
    Professional,
    /// Green; 1 px lines
    Embedded,
    /// Pink, 3 px lines; red bars
    Vibrant,
    /// Light blue, 2 px lines; light green bars
    Pastel,
    /// Light grey, 1 px lines; darker grey bars. It sets no dark background
    Dark,
}

/// Fluent API builder for creating charts
pub struct Chart;

impl Chart {
    /// Start building a line chart
    #[cfg(feature = "line")]
    pub fn line<C>() -> FluentLineChartBuilder<C>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        FluentLineChartBuilder::new()
    }

    /// Start building a bar chart
    #[cfg(feature = "bar")]
    pub fn bar<C>() -> FluentBarChartBuilder<C>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        FluentBarChartBuilder::new()
    }
}

/// Fluent builder for line charts.
///
/// The built chart holds the style only, no data and no title.
#[cfg(feature = "line")]
pub struct FluentLineChartBuilder<C: PixelColor> {
    data: Option<StaticDataSeries<Point2D, 256>>,
    multi_data: Option<MultiSeries<Point2D, 8, 256>>,
    color: Option<C>,
    title: Option<String<64>>,
    preset: Option<ChartPreset>,
    line_width: Option<u32>,
    show_markers: bool,
    marker_size: Option<u32>,
}

#[cfg(feature = "line")]
impl<C: PixelColor + 'static> FluentLineChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn new() -> Self {
        Self {
            data: None,
            multi_data: None,
            color: None,
            title: None,
            preset: None,
            line_width: None,
            show_markers: false,
            marker_size: None,
        }
    }

    /// Set data from an array of tuples.
    ///
    /// The data is discarded: the built chart does not keep it. Pass the data
    /// to `draw`.
    pub fn data_from_tuples(mut self, tuples: &[(f32, f32)]) -> Self {
        let series =
            StaticDataSeries::from_tuples(tuples).unwrap_or_else(|_| StaticDataSeries::new());
        self.data = Some(series);
        self
    }

    /// Add a data series with a label.
    ///
    /// The series and its label are discarded: the built chart does not keep
    /// them. `draw` takes one series per call.
    pub fn series(mut self, label: &str, tuples: &[(f32, f32)]) -> Self {
        if self.multi_data.is_none() {
            self.multi_data = Some(MultiSeries::new());
        }

        if let Some(ref mut multi_data) = self.multi_data {
            let mut series = StaticDataSeries::with_label(label);
            for &(x, y) in tuples {
                if series.push(Point2D::new(x, y)).is_err() {
                    break; // Stop if buffer is full
                }
            }
            let _ = multi_data.add_series(series);
        }
        self
    }

    /// Set the line color, also used for markers
    pub fn color(mut self, color: C) -> Self {
        self.color = Some(color);
        self
    }

    /// Set the chart title.
    ///
    /// The title is discarded: the built chart does not keep it. Line and bar
    /// charts do not draw a title, so draw it yourself, for example with
    /// `embedded_graphics::text::Text`.
    pub fn title(mut self, title: &str) -> Self {
        if let Ok(title_string) = String::try_from(title) {
            self.title = Some(title_string);
        }
        self
    }

    /// Apply a preset style
    pub fn preset(mut self, preset: ChartPreset) -> Self {
        self.preset = Some(preset);
        self
    }

    /// Set line width, limited to 1 to 10 pixels
    pub fn line_width(mut self, width: u32) -> Self {
        self.line_width = Some(width);
        self
    }

    /// Enable circle markers on data points.
    ///
    /// Markers take the color given to [`color`](Self::color), or blue without
    /// one, also when a preset colors the line.
    pub fn with_markers(mut self) -> Self {
        self.show_markers = true;
        self
    }

    /// Set marker size and enable markers (the default size is 4)
    pub fn marker_size(mut self, size: u32) -> Self {
        self.marker_size = Some(size);
        self.show_markers = true;
        self
    }

    /// Build the line chart.
    ///
    /// Only the style settings reach the chart. The data, series and title
    /// given to this builder are discarded.
    pub fn build(self) -> ChartResult<crate::chart::LineChart<C>> {
        let mut builder = crate::chart::LineChart::builder();

        // Apply preset styling first
        if let Some(preset) = self.preset {
            builder = self.apply_preset_to_line_builder(builder, preset);
        }

        // Apply specific customizations
        if let Some(color) = self.color {
            builder = builder.line_color(color);
        }

        if let Some(width) = self.line_width {
            builder = builder.line_width(width);
        }

        if self.show_markers {
            let marker_style = crate::chart::MarkerStyle {
                shape: crate::chart::MarkerShape::Circle,
                size: self.marker_size.unwrap_or(4),
                color: self
                    .color
                    .unwrap_or_else(|| C::from(embedded_graphics::pixelcolor::Rgb565::BLUE)),
                visible: true,
            };
            builder = builder.with_markers(marker_style);
        }

        builder.build()
    }

    fn apply_preset_to_line_builder(
        &self,
        mut builder: crate::chart::LineChartBuilder<C>,
        preset: ChartPreset,
    ) -> crate::chart::LineChartBuilder<C> {
        match preset {
            ChartPreset::Professional => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(
                    70 >> 3,
                    130 >> 2,
                    180 >> 3,
                ));
                builder = builder.line_color(color).line_width(2);
            }
            ChartPreset::Embedded => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(0, 31, 0)); // Bright green
                builder = builder.line_color(color).line_width(1);
            }
            ChartPreset::Vibrant => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(
                    236 >> 3,
                    72 >> 2,
                    153 >> 3,
                ));
                builder = builder.line_color(color).line_width(3);
            }
            ChartPreset::Pastel => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(
                    147 >> 3,
                    197 >> 2,
                    253 >> 3,
                ));
                builder = builder.line_color(color).line_width(2);
            }
            ChartPreset::Dark => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(
                    200 >> 3,
                    200 >> 2,
                    200 >> 3,
                ));
                builder = builder.line_color(color).line_width(1);
            }
        }
        builder
    }
}

/// Fluent builder for bar charts.
///
/// The built chart holds the style only, no data and no title.
#[cfg(feature = "bar")]
pub struct FluentBarChartBuilder<C: PixelColor> {
    data: Option<StaticDataSeries<Point2D, 256>>,
    color: Option<C>,
    title: Option<String<64>>,
    preset: Option<ChartPreset>,
    bar_width: Option<u32>,
}

#[cfg(feature = "bar")]
impl<C: PixelColor + 'static> FluentBarChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn new() -> Self {
        Self {
            data: None,
            color: None,
            title: None,
            preset: None,
            bar_width: None,
        }
    }

    /// Set data from an array of tuples.
    ///
    /// The data is discarded: the built chart does not keep it. Pass the data
    /// to `draw`.
    pub fn data_from_tuples(mut self, tuples: &[(f32, f32)]) -> Self {
        let series =
            StaticDataSeries::from_tuples(tuples).unwrap_or_else(|_| StaticDataSeries::new());
        self.data = Some(series);
        self
    }

    /// Set the color of all bars
    pub fn color(mut self, color: C) -> Self {
        self.color = Some(color);
        self
    }

    /// Set the chart title.
    ///
    /// The title is discarded: the built chart does not keep it. Line and bar
    /// charts do not draw a title, so draw it yourself, for example with
    /// `embedded_graphics::text::Text`.
    pub fn title(mut self, title: &str) -> Self {
        if let Ok(title_string) = String::try_from(title) {
            self.title = Some(title_string);
        }
        self
    }

    /// Apply a preset style
    pub fn preset(mut self, preset: ChartPreset) -> Self {
        self.preset = Some(preset);
        self
    }

    /// Set a fixed bar width in pixels
    pub fn bar_width(mut self, width: u32) -> Self {
        self.bar_width = Some(width);
        self
    }

    /// Build the bar chart.
    ///
    /// Only the style settings reach the chart. The data and title
    /// given to this builder are discarded.
    pub fn build(self) -> ChartResult<crate::chart::BarChart<C>> {
        let mut builder = crate::chart::BarChart::builder();

        // Apply preset styling first
        if let Some(preset) = self.preset {
            builder = self.apply_preset_to_bar_builder(builder, preset);
        }

        // Apply specific customizations
        if let Some(color) = self.color {
            builder = builder.colors(&[color]);
        }

        if let Some(width) = self.bar_width {
            builder = builder.bar_width(crate::chart::BarWidth::Fixed(width));
        }

        builder.build()
    }

    fn apply_preset_to_bar_builder(
        &self,
        mut builder: crate::chart::BarChartBuilder<C>,
        preset: ChartPreset,
    ) -> crate::chart::BarChartBuilder<C> {
        match preset {
            ChartPreset::Professional => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(
                    59 >> 3,
                    130 >> 2,
                    246 >> 3,
                ));
                builder = builder.colors(&[color]);
            }
            ChartPreset::Embedded => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(0, 31, 0));
                builder = builder.colors(&[color]);
            }
            ChartPreset::Vibrant => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(
                    245 >> 3,
                    101 >> 2,
                    101 >> 3,
                ));
                builder = builder.colors(&[color]);
            }
            ChartPreset::Pastel => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(
                    167 >> 3,
                    243 >> 2,
                    208 >> 3,
                ));
                builder = builder.colors(&[color]);
            }
            ChartPreset::Dark => {
                let color = C::from(embedded_graphics::pixelcolor::Rgb565::new(
                    150 >> 3,
                    150 >> 2,
                    150 >> 3,
                ));
                builder = builder.colors(&[color]);
            }
        }
        builder
    }
}

// Similar implementations for other chart types would follow...

/// Quick creation functions for common chart types.
///
/// The functions ignore their `data` argument and the returned charts hold no
/// data: pass it to `draw`.
pub mod quick {
    #[cfg(any(feature = "line", feature = "bar"))]
    use super::*;

    /// Create a simple line chart.
    ///
    /// `data` is ignored: the returned chart holds no data. Pass it to `draw`.
    #[cfg(feature = "line")]
    pub fn line_chart<C>(data: &[(f32, f32)]) -> ChartResult<crate::chart::LineChart<C>>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        Chart::line().data_from_tuples(data).build()
    }

    /// Create a line chart with the `Professional` preset and markers.
    ///
    /// `data` is ignored: the returned chart holds no data. Pass it to `draw`.
    #[cfg(feature = "line")]
    pub fn professional_line_chart<C>(
        data: &[(f32, f32)],
    ) -> ChartResult<crate::chart::LineChart<C>>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        Chart::line()
            .data_from_tuples(data)
            .preset(ChartPreset::Professional)
            .with_markers()
            .build()
    }

    /// Create a simple bar chart.
    ///
    /// `data` is ignored: the returned chart holds no data. Pass it to `draw`.
    #[cfg(feature = "bar")]
    pub fn bar_chart<C>(data: &[(f32, f32)]) -> ChartResult<crate::chart::BarChart<C>>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        Chart::bar().data_from_tuples(data).build()
    }

    /// Create a line chart with the `Embedded` preset.
    ///
    /// `data` is ignored: the returned chart holds no data. Pass it to `draw`.
    #[cfg(feature = "line")]
    pub fn embedded_line_chart<C>(data: &[(f32, f32)]) -> ChartResult<crate::chart::LineChart<C>>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        Chart::line()
            .data_from_tuples(data)
            .preset(ChartPreset::Embedded)
            .build()
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "line")]
    use super::*;
    #[cfg(feature = "line")]
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    #[cfg(feature = "line")]
    fn test_fluent_line_chart() {
        let data = [(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
        let chart = Chart::line::<Rgb565>()
            .data_from_tuples(&data)
            .color(Rgb565::BLUE)
            .title("Test Chart")
            .with_markers()
            .build();

        assert!(chart.is_ok());
    }

    #[test]
    #[cfg(feature = "line")]
    fn test_quick_line_chart() {
        let data = [(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
        let chart = quick::line_chart::<Rgb565>(&data);
        assert!(chart.is_ok());
    }

    #[test]
    #[cfg(feature = "line")]
    fn test_professional_preset() {
        let data = [(0.0, 10.0), (1.0, 20.0)];
        let chart = Chart::line::<Rgb565>()
            .data_from_tuples(&data)
            .preset(ChartPreset::Professional)
            .build();

        assert!(chart.is_ok());
    }

    #[test]
    #[cfg(feature = "line")]
    fn test_multi_series() {
        let chart = Chart::line::<Rgb565>()
            .series("Series 1", &[(0.0, 10.0), (1.0, 20.0)])
            .series("Series 2", &[(0.0, 15.0), (1.0, 25.0)])
            .preset(ChartPreset::Vibrant)
            .build();

        assert!(chart.is_ok());
    }
}
