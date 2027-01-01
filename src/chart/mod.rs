//! Chart types and implementations.
//!
//! This module provides all chart types supported by the embedded-charts library.
//! Each chart type is feature-gated to allow fine-grained control over binary size
//! and memory usage.
//!
//! ## Available Chart Types
//!
//! ### Line Charts (feature: "line")
//! Line charts of one data series, with markers, area filling, and smooth curves:
//! ```rust
//! # #[cfg(feature = "line")]
//! # fn main() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = LineChart::builder()
//!     .line_color(Rgb565::BLUE)
//!     .line_width(2)
//!     .with_markers(MarkerStyle {
//!         shape: MarkerShape::Circle,
//!         size: 6,
//!         color: Rgb565::RED,
//!         visible: true,
//!     })
//!     .build()?;
//! # let _ = chart;
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "line"))]
//! # fn main() {}
//! ```
//!
//! ### Bar Charts (feature: "bar")
//! Vertical and horizontal bar charts of one data series, with customizable spacing:
//! ```rust,no_run
//! # #[cfg(feature = "bar")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = BarChart::builder()
//!     .orientation(BarOrientation::Vertical)
//!     .bar_width(BarWidth::Fixed(20))
//!     .colors(&[Rgb565::GREEN])
//!     .spacing(5)
//!     .build()?;
//! Ok(())
//! # }
//! ```
//!
//! ### Pie Charts (feature: "pie")
//! Full circle and donut charts with custom slice styling:
//! ```rust,no_run
//! # #[cfg(feature = "pie")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = PieChart::builder()
//!     .donut(30) // Donut chart with inner radius of 30
//!     .start_angle(0.0)
//!     .colors(&[Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN])
//!     .build()?;
//! Ok(())
//! # }
//! ```
//!
//! ### Scatter Charts (feature: "scatter")
//! Data point visualization with collision detection (points are not clustered):
//! ```rust,no_run
//! # #[cfg(feature = "scatter")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = ScatterChart::builder()
//!     .point_shape(PointShape::Circle)
//!     .point_size(8)
//!     .point_color(Rgb565::BLUE)
//!     .with_collision_detection(CollisionSettings {
//!         enabled: true,
//!         min_distance: 5,
//!         strategy: CollisionStrategy::Hide,
//!     })
//!     .build()?;
//! Ok(())
//! # }
//! ```
//!
//! ### Gauge Charts (feature: "gauge")
//! Semicircle gauges with threshold zones and custom indicators:
//! ```rust,no_run
//! # #[cfg(feature = "gauge")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = GaugeChart::builder()
//!     .gauge_type(GaugeType::Semicircle)
//!     .value_range(0.0, 100.0)
//!     .add_threshold_zone(70.0, 100.0, Rgb565::RED)
//!     .needle_style(NeedleShape::Arrow, Rgb565::BLACK, 0.8, 2)
//!     .build()?;
//! Ok(())
//! # }
//! ```
//!
//! ### Stacked Charts (feature: "stacked-charts")
//! Stacked bar and line charts for comparative data visualization:
//! ```rust,no_run
//! # #[cfg(feature = "stacked-charts")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let stacked_data: StackedData<Point2D, 256> = StackedData::new();
//! // Add data series...
//!
//! let chart: AnimatedStackedBarChart<Rgb565> = AnimatedStackedBarChart::builder()
//!     .bar_width(StackedBarWidth::Fixed(25))
//!     .spacing(5)
//!     .build()?;
//! Ok(())
//! # }
//! ```
//!
//! ### Heatmaps (feature: "heatmap")
//! A grid of cells coloured through a value-to-colour ramp (no allocator needed):
//! ```rust,no_run
//! # #[cfg(feature = "heatmap")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let ramp = ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::RED])?;
//! let chart = HeatmapChart::<Rgb565>::builder().ramp(ramp).build()?;
//! let data = HeatmapData::<4, 4>::new();
//! # let _ = (chart, data);
//! Ok(())
//! # }
//! ```
//!
//! ### Box Plots (feature: "box-plot")
//! Min, quartiles, median and max per category (no allocator needed):
//! ```rust,no_run
//! # #[cfg(feature = "box-plot")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = BoxPlotChart::<Rgb565>::builder().build()?;
//! let data = BoxPlotData::<8>::new();
//! # let _ = (chart, data);
//! Ok(())
//! # }
//! ```
//!
//! ### Error Bars (feature: "error-bars")
//! A standalone renderer drawing value±error whiskers that line and scatter
//! users can overlay (no allocator needed):
//! ```rust,no_run
//! # #[cfg(feature = "error-bars")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let renderer = ErrorBarRenderer::<Rgb565>::builder().build();
//! let data = ErrorBarData::<16>::new();
//! # let _ = (renderer, data);
//! Ok(())
//! # }
//! ```
//!
//! ## One path per chart type
//!
//! Every chart type, builder and style lives at the flat path
//! `embedded_charts::chart::<Name>` (for example `chart::LineChart` or `chart::GaugeChart`).
//! The per-type modules (`line`, `bar`, `pie`, `scatter`, `gauge`, `stacked`, `custom`,
//! `heatmap`, `boxplot`, `error_bar`, `curve`) are private, so the submodule path does not
//! compile:
//!
//! ```compile_fail
//! use embedded_charts::chart::line::LineChart;
//! ```
//!
//! ```compile_fail
//! use embedded_charts::chart::bar::BarWidth;
//! ```
//!
//! ## Chart Traits
//!
//! The line, curve, bar, pie, scatter, gauge and stacked charts (including
//! `AnimatedLineChart` and `AnimatedBarChart`) implement the [`Chart`] trait,
//! which provides:
//! - `draw()` - Render the chart to a display target
//! - `data_bounds()` - Returns `ChartResult<()>`, so it gives no bounds. Take them
//!   from the data, for example with `DataSeries::bounds()`
//!
//! The heatmap, box plot and error bar types do not implement [`Chart`]: each has
//! its own inherent `draw` method. `CustomChart` does not implement it either and
//! has no draw method.
//!
//! Additional traits:
//! - [`AxisChart`] - Configure chart axes (line and scatter charts)
//! - `AnimatedChart` - Animation support (feature "animations"; the animated line,
//!   bar and stacked charts)
//! - [`StylableChart`], [`LegendChart`] and `StreamingChart` (feature
//!   "animations") are declared, but no type in this crate implements them
//!
//! ## Builder Pattern
//!
//! All charts use the builder pattern for fluent configuration:
//! ```rust,no_run
//! # #[cfg(feature = "line")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = LineChart::builder()
//!     .line_color(Rgb565::BLUE)
//!     .line_width(2)
//!     .build()?;
//! Ok(())
//! # }
//! ```

// The per-type modules are private: every chart type has one public path, the flat
// `embedded_charts::chart::<Name>` re-export below (API review D5).
#[cfg(feature = "bar")]
mod bar;
#[cfg(any(
    feature = "bar",
    feature = "scatter",
    feature = "stacked-bars",
    feature = "stacked-lines",
    all(feature = "line", feature = "anti-aliasing")
))]
mod clip;
#[cfg(feature = "line")]
mod line;
#[cfg(feature = "pie")]
mod pie;
pub mod traits;

#[cfg(feature = "scatter")]
mod scatter;

#[cfg(feature = "gauge")]
mod gauge;

#[cfg(feature = "gauge")]
mod gauge_spans;

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked;

#[cfg(feature = "custom")]
mod custom;

#[cfg(feature = "heatmap")]
mod heatmap;

#[cfg(feature = "box-plot")]
mod boxplot;

#[cfg(feature = "error-bars")]
mod error_bar;

// Crate-internal helper that turns a solid axis-aligned line into a `fill_solid` rectangle, so the
// line is drawn with one fill call instead of pixel by pixel.
pub(crate) mod axis_line;

#[cfg(feature = "line")]
mod curve;

#[cfg(all(feature = "bar", feature = "animations"))]
pub use bar::{AnimatedBarChart, AnimatedBarChartBuilder};
#[cfg(feature = "bar")]
pub use bar::{BarChart, BarChartBuilder, BarChartStyle, BarOrientation, BarWidth};

#[cfg(all(feature = "line", feature = "animations"))]
pub use line::{AnimatedLineChart, AnimatedLineChartBuilder};
#[cfg(feature = "line")]
pub use line::{LineChart, LineChartBuilder, LineChartStyle, MarkerShape, MarkerStyle};

#[cfg(feature = "pie")]
pub use pie::{LabelStyle, PieChart, PieChartBuilder, PieChartStyle, PieSlice};
pub use traits::*;

#[cfg(feature = "scatter")]
pub use scatter::{
    BorderStyle, CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy,
    ConnectionStyle, LinePattern, PointShape, PointStyle, ScatterChart, ScatterChartBuilder,
    ScatterChartStyle, SizeMapping, SizeScaling,
};

#[cfg(feature = "gauge")]
pub use gauge::{
    ArcStyle, CenterStyle, GaugeChart, GaugeChartBuilder, GaugeChartStyle, GaugeType, NeedleShape,
    NeedleStyle, ThresholdZone, TickStyle, ValueDisplayPosition, ValueDisplayStyle, ValueFormat,
    ValueRange,
};

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
pub use stacked::{
    AnimatedStackedBarChart, AnimatedStackedBarChartBuilder, AnimatedStackedLineChart,
    AnimatedStackedLineChartBuilder, StackedBarWidth, StackedData,
};

#[cfg(feature = "custom")]
pub use custom::{CustomChart, CustomChartBuilder};

#[cfg(feature = "heatmap")]
pub use heatmap::{ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData, HeatmapStyle};

#[cfg(feature = "box-plot")]
pub use boxplot::{
    BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats, BoxPlotStyle, BoxWidth,
};

#[cfg(feature = "error-bars")]
pub use error_bar::{
    ErrorBarData, ErrorBarRenderer, ErrorBarRendererBuilder, ErrorBarStyle, ErrorPoint, ErrorValue,
};

#[cfg(feature = "line")]
pub use curve::{CurveChart, CurveChartBuilder};
