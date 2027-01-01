//! The common chart API in one glob import.
//!
//! `use embedded_charts::prelude::*;` brings in what a program needs to build
//! a chart, feed it data and draw it: the chart types listed below with their
//! builders and styles, the data series, the style types builders take, [`ChartError`] /
//! [`ChartResult`], and the embedded-graphics colour and geometry types.
//! Everything else is public at its module path (see
//! [Not in the prelude](#not-in-the-prelude)).
//!
//! # Usage
//!
//! ```rust
//! use embedded_charts::prelude::*;
//!
//! let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
//! data.push(Point2D::new(0.0, 10.0))?;
//!
//! # #[cfg(feature = "line")]
//! let chart = LineChart::builder()
//!     .line_color(Rgb565::BLUE)
//!     .build()?;
//! # Ok::<(), embedded_charts::error::ChartError>(())
//! ```
//!
//! # What's Included
//!
//! ## Core traits and chart configuration
//! - [`Chart`] (for `.draw()`), [`ChartBuilder`] (for `.build()`),
//!   [`ChartConfig`], [`Margins`]
//!
//! ## Chart types (feature-gated)
//! - `line`: `LineChart`, `CurveChart`, their builders and styles,
//!   `MarkerShape`, `MarkerStyle`, `InterpolationType`, `InterpolationConfig`
//! - `bar`: `BarChart`, its builder and style, `BarOrientation`, `BarWidth`
//! - `pie`: `PieChart`, its builder and style
//! - `scatter`, `gauge`, `stacked-charts`, `heatmap`, `box-plot`,
//!   `error-bars`: each chart type with its builder, style and parameters
//!   (the stacked names need only one of `stacked-bars` or `stacked-lines`,
//!   which `stacked-charts` both enables)
//! - `interaction` (viewport zoom/pan, hit testing, highlights) is not in the
//!   prelude: import it from `embedded_charts::interaction`
//!
//! ## Data
//! - [`Point2D`], [`StaticDataSeries`], [`MultiSeries`], [`DataBounds`]
//! - The [`DataSeries`] and [`DataPoint`] traits (for `.iter()`, `.len()`, `.x()`, `.y()`)
//! - The [`data_points!`](crate::data_points) macro
//!
//! ## Style
//! - [`LineStyle`], [`LinePattern`], [`StrokeStyle`], [`FillStyle`],
//!   [`BorderStyle`], [`ColorPalette`], [`Theme`]
//!
//! ## Errors
//! - [`ChartError`] and [`ChartResult`]. The other error types are in
//!   [`crate::error`]; `?` converts them into [`ChartError`].
//!
//! ## embedded-graphics
//! - [`Rgb565`], [`BinaryColor`], [`PixelColor`], [`RgbColor`] and
//!   [`WebColors`] (so `Rgb565::RED` and `Rgb565::CSS_*` resolve)
//! - [`Point`], [`Size`], [`DrawTarget`], [`Drawable`]
//! - [`Circle`], [`Line`], [`Rectangle`]
//!
//! The prelude does not glob `embedded_graphics::prelude`. Code that draws
//! its own primitives (`.into_styled(..)`, `.bounding_box()`, `.size()`,
//! `Pixel`) adds `use embedded_charts::embedded_graphics::prelude::*;` itself.
//!
//! # Not in the prelude
//!
//! These items are public but are imported by their module path:
//!
//! | Items | Path |
//! |---|---|
//! | Math layer: `Math`, `Number`, `NumericConversion` | [`crate::math`] |
//! | Legends: `StandardLegend`, `StandardLegendBuilder`, `StandardLegendRenderer`, `LegendPosition` (was `LegendPos`), `LegendOrientation`, `LegendAlignment`, `PositionCalculator`, the `Legend`, `LegendBuilder`, `LegendRenderer`, `LegendEntry` traits, compact/custom legends and styles | [`crate::legend`] |
//! | Legend entry types, `SymbolShape`, legend `MarkerShape`/`MarkerStyle` | [`crate::legend::types`] |
//! | Axes: `LinearAxis`, `LinearAxisBuilder`, `AxisPosition`, `AxisOrientation`, `AxisConfig`, `TickGenerator`, ..., `presets` | [`crate::axes`] |
//! | The `Axis` trait | [`crate::axes::traits`] |
//! | Range helpers (`calculate_nice_range`, `RangeCalculationConfig`, ...) | [`crate::axes::range`] |
//! | `GridSystem`, `GridStyle`, `GridSpacing`, `LinearGrid`, `GridOrientation`, the `Grid` trait, grid builders and renderers | [`crate::grid`] |
//! | `CustomChart`, `CustomChartBuilder` (feature `custom`) | `crate::chart` |
//! | Further chart option types: `PieSlice`, `LabelStyle` (feature `pie`); `ValueDisplayPosition`, `ValueFormat` (feature `gauge`); `ConnectionStyle` and the scatter chart's own `BorderStyle` and `LinePattern`, which are not the prelude types of those names (feature `scatter`) | `crate::chart` |
//! | Chart traits `IncrementalChart`, `StylableChart`, `AxisChart`, `LegendChart`, `AnimatedChart` and `StreamingChart` (both feature `animations`) | [`crate::chart::traits`] |
//! | `AnimatedLineChart`, `AnimatedBarChart` and their builders (features `line`/`bar` + `animations`) | `crate::chart` |
//! | Animation: `ChartAnimator`, `EasingFunction`, `Interpolatable`, `MultiStateAnimator`, `Progress`, `StreamingAnimator`, `TimeBasedProgress` (feature `animations`) | `crate::animation` |
//! | Time: `TimeProvider`, `ManualTimeProvider`, `MonotonicTimeProvider`, `StdTimeProvider` (feature `std`), `Milliseconds`, `Microseconds` | [`crate::time`] |
//! | Data helpers: `calculate_bounds`, `calculate_multi_series_bounds`, `FloatBounds`, `IntBounds`, `IntPoint`, `TimestampedPoint`, `SlidingWindowSeries` (feature `animations`) | [`crate::data`] |
//! | Streaming manager, pipeline, buffers and configs (feature `animations`) | `crate::data::streaming` |
//! | Style helpers: `ColorInterpolation`, `ColorUtils`, `FillPattern`, `LineCap`, `LineJoin`, `rgb565_palettes` (feature `color-support`) | [`crate::style`] |
//! | Layout: `ChartLayout`, `ComponentPositioning`, `Viewport` | [`crate::layout`] |
//! | Errors: `DataError`, `DataResult`, `LayoutError`, `LayoutResult`, `RenderError`, `RenderResult` | [`crate::error`] |
//! | Fluent API: `fluent::Chart`, `ChartPreset`, `fluent::quick` | [`crate::fluent`] |
//! | Renderers (`ChartRenderer`, `PrimitiveRenderer`, `TextRenderer`, ...) | [`crate::render`], [`crate::render::text`] |
//! | `MemoryStats` (returned by `UnifiedStreamingBuffer::memory_stats`, feature `animations`) | `crate::data::streaming` |
//! | The `chart_config!` macro | crate root |
//! | `heapless::String`, `heapless::Vec` | [`crate::heapless`] |
//! | The rest of `embedded_graphics::prelude` (`Primitive`, `Dimensions`, `OriginDimensions`, `Pixel`, ...) | `embedded_charts::embedded_graphics::prelude` |
//!
//! The prelude does not re-export `String` or `Vec`, so a glob import of it
//! leaves the standard (or `alloc`) types in scope.
//!
//! # Where the removed names live now
//!
//! The prelude keeps the chart-user essentials listed above; everything that
//! left it is still public. This is the full path of each moved name (see
//! the `Breaking changes` list in `docs/CHANGELOG.md` for the history).
//! Paths that need a feature are code spans only.
//!
//! | Module | Names |
//! |---|---|
//! | [`embedded_charts::math`](crate::math) | `Number`, `Math`, `NumericConversion` |
//! | [`embedded_charts::legend`](crate::legend) | `StandardLegend`, `StandardLegendBuilder`, `StandardLegendRenderer`, `Legend`, `LegendBuilder`, `LegendRenderer`, `LegendEntry`, `LegendEntryType`, `LegendStyle`, `LegendOrientation`, `LegendAlignment`, `LegendPosition` (was `LegendPos`), `PositionCalculator`, `CompactLegend`, `CompactLegendBuilder`, `CustomLegend`, `CustomLegendBuilder`, `DefaultLegend`, `DefaultLegendEntry`, `DefaultLegendRenderer`, `BackgroundStyle`, `LegendMargins`, `SpacingStyle`, `SymbolStyle`, `TextStyle` |
//! | [`embedded_charts::legend::types`](crate::legend::types) | `CompactLegendEntry`, `CustomLayoutParams`, `CustomLegendEntry`, `StandardLegendEntry`, `SymbolShape`, `MarkerShape`, `MarkerStyle` (were `LegendMarkerShape`, `LegendMarkerStyle`) |
//! | [`embedded_charts::axes`](crate::axes) | `LinearAxis`, `LinearAxisBuilder`, `AxisPosition`, `AxisOrientation`, `AxisConfig`, `AxisStyle`, `AxisValue`, `AxisRenderer`, `CustomAxisBuilder`, `CustomTickGenerator`, `LinearTickGenerator`, `Tick`, `TickGenerator`, `TickStyle`, `presets` |
//! | [`embedded_charts::axes::traits`](crate::axes::traits) | `Axis` |
//! | [`embedded_charts::axes::range`](crate::axes::range) | `calculate_nice_range`, `calculate_nice_ranges_from_bounds`, `calculate_nice_ranges_separate_config`, `RangeCalculationConfig` |
//! | [`embedded_charts::grid`](crate::grid) | `GridSystem`, `GridStyle`, `Grid`, `GridBuilder`, `GridConfiguration`, `GridContainer`, `GridLineStyle`, `GridRenderer`, `DefaultGridRenderer`, `GridType`, `GridVisibility`, `LinearGridBuilder`, `MajorGridStyle`, `MinorGridStyle`, `CustomGrid`, `CustomGridBuilder`, `TickBasedGrid`, `TickBasedGridBuilder`, `TickAlignedGrid`, `GridSpacing`, `LinearGrid`, `GridOrientation` |
//! | [`embedded_charts::chart::traits`](crate::chart::traits) | `IncrementalChart`, `StylableChart`, `AxisChart`, `LegendChart`; with `animations`: `AnimatedChart`, `StreamingChart` |
//! | `embedded_charts::chart` | with `animations` and `line`/`bar`: `AnimatedLineChart`, `AnimatedLineChartBuilder`, `AnimatedBarChart`, `AnimatedBarChartBuilder` |
//! | `embedded_charts::animation` | with `animations`: `ChartAnimator`, `EasingFunction`, `Interpolatable`, `MultiStateAnimator`, `Progress`, `StreamingAnimator`, `TimeBasedProgress` |
//! | [`embedded_charts::time`](crate::time) | `TimeProvider`, `ManualTimeProvider`, `MonotonicTimeProvider`, `Milliseconds`, `Microseconds`; with `std`: `StdTimeProvider` |
//! | [`embedded_charts::data`](crate::data) | `calculate_bounds`, `calculate_multi_series_bounds`, `FloatBounds`, `IntBounds`, `IntPoint`, `TimestampedPoint`; with `animations`: `SlidingWindowSeries` |
//! | `embedded_charts::data::streaming` | with `animations`: `ErrorRecovery`, `ChartInstance`, `ChartInstanceConfig`, `ChartType`, `ManagerConfig`, `ManagerMetrics`, `MemoryStats`, `MemoryStrategy`, `MonitoringLevel`, `PipelineConfig`, `PipelineMetrics`, `SourceConfig`, `SourceState`, `StreamingChartManager`, `StreamingConfig`, `StreamingDataPipeline`, `StreamingDataSource`, `StreamingMetrics`, `SyncMode`, `SyncState`, `UnifiedStreamingBuffer` |
//! | [`embedded_charts::style`](crate::style) | `ColorInterpolation`, `ColorUtils`, `FillPattern`, `LineCap`, `LineJoin`, `rgb565_palettes` (feature `color-support`) |
//! | [`embedded_charts::layout`](crate::layout) | `ChartLayout`, `ComponentPositioning`, `Viewport` |
//! | [`embedded_charts::error`](crate::error) | `DataError`, `DataResult`, `LayoutError`, `LayoutResult`, `RenderError`, `RenderResult` |
//! | [`embedded_charts::fluent`](crate::fluent) | `Chart` (was `FluentChart`), `ChartPreset`, `quick` (was `fluent_quick`) |
//! | [`embedded_charts::render`](crate::render) | `ChartRenderer`, `ClippingRenderer`, `EnhancedChartRenderer`, `PrimitiveRenderer`; with `animations`: `AnimationFrameRenderer` |
//! | [`embedded_charts::render::text`](crate::render::text) | `TextRenderer` |
//! | `embedded_charts::interaction` | with `interaction`: `draw_highlight`, `find_nearest_point`, `DataViewport`, `HighlightStyle`, `HitResult` |
//! | none (the `embedded_charts::memory` module is gone) | `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow`; `MemoryStats` is at `embedded_charts::data::streaming` (feature `animations`) |
//! | crate root | the `chart_config!` macro |
//! | [`embedded_charts::heapless`](crate::heapless) | `String`, `Vec` |
//!
//! Removed outright, with no replacement in the prelude: the `heapless_utils`
//! module (`sizes`, `string`, `vec`, `CircularBuffer`, `HeaplessConfig`,
//! `HeaplessPool`, `heapless_string!`, `heapless_vec!`), and the
//! `prelude::types`, `prelude::constants` and `prelude::quick` modules.
//!
//! # Pinned by doctests
//!
//! `tests/prelude_api.rs` pins every name the prelude keeps. The examples
//! below pin the other direction: a name that was moved out of the prelude
//! must not come back. Each `compile_fail` example fails with `E0432`
//! (unresolved import) for a name from one group of the table above, and the
//! example after it shows the module path that works.
//!
//! Math layer:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::Math;
//! use embedded_charts::prelude::NumericConversion;
//! ```
//!
//! ```rust
//! use embedded_charts::math::{Math, NumericConversion};
//! ```
//!
//! Grid:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::GridSpacing;
//! use embedded_charts::prelude::LinearGrid;
//! use embedded_charts::prelude::GridOrientation;
//! ```
//!
//! ```rust
//! use embedded_charts::grid::{GridOrientation, GridSpacing, LinearGrid};
//! ```
//!
//! Legends:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::StandardLegendBuilder;
//! use embedded_charts::prelude::LegendPos;
//! use embedded_charts::prelude::CompactLegend;
//! ```
//!
//! ```rust
//! use embedded_charts::legend::{CompactLegend, LegendPosition, StandardLegendBuilder};
//! ```
//!
//! Legend entry types:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::SymbolShape;
//! use embedded_charts::prelude::CompactLegendEntry;
//! ```
//!
//! ```rust
//! use embedded_charts::legend::types::{CompactLegendEntry, SymbolShape};
//! ```
//!
//! Axes:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::LinearAxis;
//! use embedded_charts::prelude::Axis;
//! use embedded_charts::prelude::AxisConfig;
//! ```
//!
//! ```rust
//! use embedded_charts::axes::{traits::Axis, AxisConfig, LinearAxis};
//! ```
//!
//! Range helpers:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::calculate_nice_range;
//! use embedded_charts::prelude::RangeCalculationConfig;
//! ```
//!
//! ```rust
//! use embedded_charts::axes::range::{calculate_nice_range, RangeCalculationConfig};
//! ```
//!
//! Grids:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::GridSystem;
//! use embedded_charts::prelude::Grid;
//! use embedded_charts::prelude::CustomGrid;
//! ```
//!
//! ```rust
//! use embedded_charts::grid::{CustomGrid, Grid, GridSystem};
//! ```
//!
//! Chart traits:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::IncrementalChart;
//! use embedded_charts::prelude::LegendChart;
//! ```
//!
//! ```rust
//! use embedded_charts::chart::traits::{IncrementalChart, LegendChart};
//! ```
//!
//! Animation and animated charts (feature `animations`):
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::ChartAnimator;
//! use embedded_charts::prelude::AnimatedLineChart;
//! ```
//!
//! ```rust
//! # #[cfg(all(feature = "animations", feature = "line"))]
//! # {
//! use embedded_charts::animation::{ChartAnimator, EasingFunction};
//! use embedded_charts::chart::AnimatedLineChart;
//! # }
//! ```
//!
//! Interaction (feature `interaction`). The first example turns the feature
//! on, so it can only fail because the names are missing from the prelude:
//!
//! ```compile_fail,E0432
//! # #![cfg(feature = "interaction")]
//! use embedded_charts::prelude::DataViewport;
//! use embedded_charts::prelude::HitResult;
//! use embedded_charts::prelude::HighlightStyle;
//! use embedded_charts::prelude::draw_highlight;
//! use embedded_charts::prelude::find_nearest_point;
//! ```
//!
//! ```rust
//! # #[cfg(feature = "interaction")]
//! # {
//! use embedded_charts::interaction::{
//!     draw_highlight, find_nearest_point, DataViewport, HighlightStyle, HitResult,
//! };
//! # }
//! ```
//!
//! Time providers:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::TimeProvider;
//! use embedded_charts::prelude::ManualTimeProvider;
//! ```
//!
//! ```rust
//! use embedded_charts::time::{ManualTimeProvider, TimeProvider};
//! ```
//!
//! Data helpers:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::calculate_bounds;
//! use embedded_charts::prelude::TimestampedPoint;
//! ```
//!
//! ```rust
//! use embedded_charts::data::{calculate_bounds, TimestampedPoint};
//! ```
//!
//! Streaming (feature `animations`):
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::StreamingChartManager;
//! use embedded_charts::prelude::ErrorRecovery;
//! ```
//!
//! ```rust
//! # #[cfg(feature = "animations")]
//! # {
//! use embedded_charts::data::streaming::{ErrorRecovery, StreamingChartManager};
//! # }
//! ```
//!
//! Style helpers:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::ColorUtils;
//! use embedded_charts::prelude::LineCap;
//! ```
//!
//! ```rust
//! use embedded_charts::style::{ColorUtils, LineCap};
//! ```
//!
//! Layout:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::Viewport;
//! use embedded_charts::prelude::ChartLayout;
//! ```
//!
//! ```rust
//! use embedded_charts::layout::{ChartLayout, Viewport};
//! ```
//!
//! Error sub-types:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::DataError;
//! use embedded_charts::prelude::RenderResult;
//! ```
//!
//! ```rust
//! use embedded_charts::error::{DataError, RenderResult};
//! ```
//!
//! Fluent API:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::FluentChart;
//! use embedded_charts::prelude::ChartPreset;
//! ```
//!
//! ```rust
//! use embedded_charts::fluent::{Chart as FluentChart, ChartPreset};
//! ```
//!
//! The removed inline modules and the `chart_config!` re-export:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::quick;
//! use embedded_charts::prelude::constants;
//! use embedded_charts::prelude::types;
//! use embedded_charts::prelude::chart_config;
//! ```
//!
//! ```rust
//! use embedded_charts::chart_config;
//! ```
//!
//! Renderers:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::ChartRenderer;
//! use embedded_charts::prelude::PrimitiveRenderer;
//! ```
//!
//! ```rust
//! use embedded_charts::render::{ChartRenderer, PrimitiveRenderer};
//! ```
//!
//! Text renderer:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::TextRenderer;
//! ```
//!
//! ```rust
//! use embedded_charts::render::text::TextRenderer;
//! ```
//!
//! Removed memory managers:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::ChartMemoryManager;
//! use embedded_charts::prelude::LabelStorage;
//! ```
//!
//! The embedded-graphics prelude is no longer globbed:
//!
//! ```compile_fail,E0432
//! use embedded_charts::prelude::Primitive;
//! use embedded_charts::prelude::OriginDimensions;
//! ```
//!
//! ```rust
//! use embedded_charts::embedded_graphics::prelude::{OriginDimensions, Primitive};
//! ```
//!
//! # Quick Start Examples
//!
//! ## Simple Line Chart
//! ```rust
//! # #[cfg(feature = "line")]
//! # {
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//!
//! let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
//! let chart: LineChart<Rgb565> = LineChart::builder().build()?;
//! # Ok(())
//! # }
//! # }
//! ```
//!
//! ## Styled Chart
//!
//! The configuration takes effect when it is passed to `draw`. A line chart
//! draws no title, so none is set here (see
//! [`chart_config!`](crate::chart_config)).
//!
//! ```rust
//! # #[cfg(feature = "line")]
//! # {
//! use embedded_charts::chart_config;
//! use embedded_charts::prelude::*;
//!
//! pub fn draw_styled<D>(display: &mut D) -> Result<(), embedded_charts::error::ChartError>
//! where
//!     D: DrawTarget<Color = Rgb565>,
//! {
//!     let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
//!     let chart = LineChart::builder()
//!         .line_color(Rgb565::CSS_STEEL_BLUE)
//!         .line_width(2)
//!         .with_markers(MarkerStyle::default())
//!         .build()?;
//!
//!     let config = chart_config! {
//!         background: Rgb565::WHITE,
//!         margins: Margins::all(10),
//!     };
//!     let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
//!     chart.draw(&data, &config, viewport, display)?;
//!     Ok(())
//! }
//! # let mut display = embedded_graphics::mock_display::MockDisplay::<Rgb565>::new();
//! # display.set_allow_overdraw(true);
//! # display.set_allow_out_of_bounds_drawing(true);
//! # draw_styled(&mut display).unwrap();
//! # }
//! ```
//!
//! ## Multiple Series
//!
//! [`MultiSeries`] holds several series, but no chart's `draw` takes it:
//! `LineChart::draw` takes one [`StaticDataSeries`].
//!
//! ```rust
//! use embedded_charts::prelude::*;
//!
//! let mut multi_series: MultiSeries<Point2D, 8, 256> = MultiSeries::new();
//! let temp_data = data_points![(0.0, 22.5), (1.0, 23.1), (2.0, 24.2)];
//! let humidity_data = data_points![(0.0, 65.0), (1.0, 68.0), (2.0, 72.0)];
//!
//! multi_series.add_series(temp_data)?;
//! multi_series.add_series(humidity_data)?;
//! # Ok::<(), embedded_charts::error::DataError>(())
//! ```
//!
//! # Memory Efficiency
//!
//! All re-exported types are designed for embedded systems:
//! - Static allocation with compile-time bounds
//! - No heap usage in `no_std` environments
//! - Configurable memory usage through type parameters

// Core traits: `Chart::draw` and `ChartBuilder::build` are trait methods,
// so both traits must be in scope.
pub use crate::chart::traits::{Chart, ChartBuilder, ChartConfig, Margins};

// Chart types
#[cfg(feature = "line")]
pub use crate::chart::{LineChart, LineChartBuilder, LineChartStyle, MarkerShape, MarkerStyle};

#[cfg(feature = "line")]
pub use crate::chart::{CurveChart, CurveChartBuilder};

#[cfg(feature = "line")]
pub use crate::math::interpolation::{InterpolationConfig, InterpolationType};

#[cfg(feature = "bar")]
pub use crate::chart::{BarChart, BarChartBuilder, BarChartStyle, BarOrientation};

#[cfg(feature = "bar")]
pub use crate::chart::BarWidth;

#[cfg(feature = "pie")]
pub use crate::chart::{PieChart, PieChartBuilder, PieChartStyle};

#[cfg(feature = "scatter")]
pub use crate::chart::{
    CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy, PointShape,
    PointStyle, ScatterChart, ScatterChartBuilder, ScatterChartStyle, SizeMapping, SizeScaling,
};

#[cfg(feature = "gauge")]
pub use crate::chart::{
    ArcStyle, CenterStyle, GaugeChart, GaugeChartBuilder, GaugeChartStyle, GaugeType, NeedleShape,
    NeedleStyle, ThresholdZone, TickStyle as GaugeTickStyle, ValueDisplayStyle, ValueRange,
};

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
pub use crate::chart::{
    AnimatedStackedBarChart, AnimatedStackedBarChartBuilder, AnimatedStackedLineChart,
    AnimatedStackedLineChartBuilder, StackedBarWidth, StackedData,
};

#[cfg(feature = "heatmap")]
pub use crate::chart::{ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData, HeatmapStyle};

#[cfg(feature = "box-plot")]
pub use crate::chart::{
    BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats, BoxPlotStyle, BoxWidth,
};

#[cfg(feature = "error-bars")]
pub use crate::chart::{
    ErrorBarData, ErrorBarRenderer, ErrorBarRendererBuilder, ErrorBarStyle, ErrorPoint, ErrorValue,
};

// Data types
pub use crate::data::{DataBounds, DataPoint, DataSeries, MultiSeries, Point2D, StaticDataSeries};

// Style types
pub use crate::style::{BorderStyle, ColorPalette, FillStyle, LinePattern, LineStyle, StrokeStyle};

// Theme types
pub use crate::style::themes::Theme;

// Error types
pub use crate::error::{ChartError, ChartResult};

// embedded-graphics types commonly used with charts. `RgbColor` and
// `WebColors` bring `Rgb565::RED` and `Rgb565::CSS_*` into scope.
pub use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    pixelcolor::{BinaryColor, PixelColor, Rgb565, RgbColor, WebColors},
    primitives::{Circle, Line, Rectangle},
    Drawable,
};

/// Build a `StaticDataSeries<Point2D, 256>` from `(x, y)` pairs.
///
/// Both coordinates are `f32`, so write `1.0`, not `1`.
///
/// # Panics
///
/// Panics if more than 256 pairs are given.
///
/// ```rust
/// use embedded_charts::prelude::*;
///
/// let data = data_points![(0.0, 10.0), (1.0, 20.0)];
/// assert_eq!(data.len(), 2);
/// ```
#[macro_export]
macro_rules! data_points {
    [$(($x:expr, $y:expr)),* $(,)?] => {
        {
            // Use a reasonable default capacity of 256 points
            let mut series = $crate::data::StaticDataSeries::<$crate::data::Point2D, 256>::new();
            $(
                series.push($crate::data::Point2D::new($x, $y)).unwrap();
            )*
            series
        }
    };
}

/// Macro for creating a `ChartConfig`.
///
/// Each field is optional. The ones given must be in the order `title`,
/// `background`, `margins`, `grid`, and each must be followed by a comma,
/// the last one too.
///
/// A configuration takes effect when it is passed to `Chart::draw`. Of these
/// fields:
///
/// - `title`: only `PieChart` draws it.
/// - `grid`: sets `ChartConfig::show_grid`, which no chart reads, so it draws
///   no grid. Line, curve and scatter builders take a grid with `with_grid`.
///
/// # Panics
///
/// Panics if `title` is longer than 64 bytes of UTF-8.
///
/// # Examples
///
/// ```rust,no_run
/// use embedded_charts::chart_config;
/// use embedded_charts::prelude::*;
///
/// let config = chart_config! {
///     title: "My Chart",
///     background: Rgb565::CSS_WHITE,
///     margins: Margins::symmetric(10, 10),
///     grid: true,
/// };
/// ```
#[macro_export]
macro_rules! chart_config {
    (
        $(title: $title:expr,)?
        $(background: $bg:expr,)?
        $(margins: $margins:expr,)?
        $(grid: $grid:expr,)?
    ) => {
        {
            let mut config = $crate::chart::traits::ChartConfig::default();
            $(
                config.title = Some($crate::heapless::String::try_from($title).unwrap());
            )?
            $(
                config.background_color = Some($bg);
            )?
            $(
                config.margins = $margins;
            )?
            $(
                config.show_grid = $grid;
            )?
            config
        }
    };
}

/// Re-export of the [`data_points!`](crate::data_points) macro.
pub use data_points;
