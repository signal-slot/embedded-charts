//! Fluent API for creating charts with an intuitive, readable syntax.
//!
//! Short builders for line and bar charts with preset colors. They build the
//! same `LineChart` and `BarChart` as the core builders, without
//! heap allocation.
//!
//! # Builders configure style only
//!
//! The builders and the [`quick`] functions take style settings only, because
//! the charts they return hold no data. Pass the data to
//! [`Chart::draw`](crate::chart::traits::Chart::draw), one series per call, as
//! with the core builders. Line and bar charts do not draw a title, so draw it
//! yourself, for example with `embedded_graphics::text::Text`.
//!
//! # Examples
//!
//! ## Line Chart
//! ```rust
//! # #[cfg(feature = "line")]
//! # {
//! use embedded_charts::fluent::Chart;
//! use embedded_charts::prelude::*;
//! // `fluent::Chart` hides the prelude's `Chart` trait, which provides `draw`.
//! use embedded_charts::chart::traits::Chart as _;
//!
//! pub fn draw_temperature<D>(display: &mut D) -> Result<(), embedded_charts::error::ChartError>
//! where
//!     D: DrawTarget<Color = Rgb565>,
//! {
//!     let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
//!     let chart = Chart::line().color(Rgb565::BLUE).build()?;
//!
//!     // The chart holds the style; the data goes to `draw`.
//!     let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
//!     chart.draw(&data, chart.config(), viewport, display)?;
//!     Ok(())
//! }
//! # let mut display = embedded_graphics::mock_display::MockDisplay::<Rgb565>::new();
//! # display.set_allow_overdraw(true);
//! # display.set_allow_out_of_bounds_drawing(true);
//! # draw_temperature(&mut display).unwrap();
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
//!
//! # Removed inputs
//!
//! Earlier versions accepted data, series and a title here and discarded them.
//! Those methods and arguments are gone, so passing them does not compile:
//!
//! ```compile_fail,E0599
//! use embedded_charts::{fluent::Chart, prelude::Rgb565};
//! let _ = Chart::line::<Rgb565>().data_from_tuples(&[(0.0, 1.0)]);
//! ```
//!
//! ```compile_fail,E0599
//! use embedded_charts::{fluent::Chart, prelude::Rgb565};
//! let _ = Chart::line::<Rgb565>().series("label", &[(0.0, 1.0)]);
//! ```
//!
//! ```compile_fail,E0599
//! use embedded_charts::{fluent::Chart, prelude::Rgb565};
//! let _ = Chart::line::<Rgb565>().title("title");
//! ```
//!
//! ```compile_fail,E0599
//! use embedded_charts::{fluent::Chart, prelude::Rgb565};
//! let _ = Chart::bar::<Rgb565>().data_from_tuples(&[(0.0, 1.0)]);
//! ```
//!
//! ```compile_fail,E0599
//! use embedded_charts::{fluent::Chart, prelude::Rgb565};
//! let _ = Chart::bar::<Rgb565>().title("title");
//! ```
//!
//! ```compile_fail,E0061
//! use embedded_charts::{fluent::quick, prelude::Rgb565};
//! let _ = quick::line_chart::<Rgb565>(&[(0.0, 1.0)]);
//! ```

#[cfg(any(feature = "line", feature = "bar"))]
use crate::chart::traits::ChartBuilder;
#[cfg(any(feature = "line", feature = "bar"))]
use crate::error::ChartResult;
#[cfg(any(feature = "line", feature = "bar"))]
use embedded_graphics::prelude::*;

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
/// It sets the style only; pass the data to `draw` of the built chart.
#[cfg(feature = "line")]
pub struct FluentLineChartBuilder<C: PixelColor> {
    color: Option<C>,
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
            color: None,
            preset: None,
            line_width: None,
            show_markers: false,
            marker_size: None,
        }
    }

    /// Set the line color, also used for markers
    pub fn color(mut self, color: C) -> Self {
        self.color = Some(color);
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

    /// Build the line chart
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
/// It sets the style only; pass the data to `draw` of the built chart.
#[cfg(feature = "bar")]
pub struct FluentBarChartBuilder<C: PixelColor> {
    color: Option<C>,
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
            color: None,
            preset: None,
            bar_width: None,
        }
    }

    /// Set the color of all bars
    pub fn color(mut self, color: C) -> Self {
        self.color = Some(color);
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

    /// Build the bar chart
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
/// The functions return a chart with a fixed style. Pass the data to `draw`.
pub mod quick {
    #[cfg(any(feature = "line", feature = "bar"))]
    use super::*;

    /// Create a simple line chart.
    #[cfg(feature = "line")]
    pub fn line_chart<C>() -> ChartResult<crate::chart::LineChart<C>>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        Chart::line().build()
    }

    /// Create a line chart with the `Professional` preset and markers.
    #[cfg(feature = "line")]
    pub fn professional_line_chart<C>() -> ChartResult<crate::chart::LineChart<C>>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        Chart::line()
            .preset(ChartPreset::Professional)
            .with_markers()
            .build()
    }

    /// Create a simple bar chart.
    #[cfg(feature = "bar")]
    pub fn bar_chart<C>() -> ChartResult<crate::chart::BarChart<C>>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        Chart::bar().build()
    }

    /// Create a line chart with the `Embedded` preset.
    #[cfg(feature = "line")]
    pub fn embedded_line_chart<C>() -> ChartResult<crate::chart::LineChart<C>>
    where
        C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    {
        Chart::line().preset(ChartPreset::Embedded).build()
    }
}
