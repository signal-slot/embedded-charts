# Migrating from 0.4.0 to the next release

This guide covers the breaking API changes since 0.4.0 that concern the
prelude and the error types. The full list is under `[Unreleased]` in
[CHANGELOG.md](CHANGELOG.md); the reasoning is in [API_REVIEW.md](API_REVIEW.md).
Other breaking changes (MSRV 1.88, heapless 0.9, default features, math backend
precedence) are only listed in the changelog.

Most breakage is a compile error of the form "cannot find type `X` in this
scope". Fix it by importing `X` from the path in the tables below.

## 1. The prelude is narrower

`use embedded_charts::prelude::*;` now brings in only the chart-user essentials:

- traits `Chart`, `ChartBuilder`, `ChartConfig`, `Margins`
- every chart type with its builder, style and builder parameters
  (`InterpolationType`, `InterpolationConfig`, `BarWidth`), and the `interaction` items
- `Point2D`, `StaticDataSeries`, `MultiSeries`, `DataBounds`, `DataSeries`, `DataPoint`
- `LineStyle`, `LinePattern`, `StrokeStyle`, `FillStyle`, `BorderStyle`, `ColorPalette`, `Theme`
- `LinearGrid`, `GridSpacing`, `GridOrientation`
- `ChartError`, `ChartResult`
- from embedded-graphics: `Rgb565`, `BinaryColor`, `PixelColor`, `RgbColor`, `WebColors`,
  `Point`, `Size`, `DrawTarget`, `Drawable`, `Circle`, `Line`, `Rectangle`
- the macro `data_points!`

Everything else is still public; import it by module path.

Before:

```rust,ignore
use embedded_charts::prelude::*;

let axis = LinearAxis::<f32, Rgb565>::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
let legend = StandardLegend::<Rgb565>::new(LegendPos::Right);
```

After:

```rust,ignore
use embedded_charts::prelude::*;
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::legend::{LegendPosition, StandardLegend};

let axis = LinearAxis::<f32, Rgb565>::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
let legend = StandardLegend::<Rgb565>::new(LegendPosition::Right);
```

### Name to path table

`<Name>` means the name is unchanged. "(feature)" means the path exists only
with that Cargo feature.

| Names | New path |
|---|---|
| `Math`, `Number` | `embedded_charts::math::{Math, Number}` (`Math` is also `embedded_charts::Math`) |
| `NumericConversion` | `embedded_charts::math::NumericConversion` |
| `StandardLegend`, `StandardLegendBuilder`, `StandardLegendRenderer`, `Legend`, `LegendBuilder`, `LegendRenderer`, `LegendEntry`, `LegendEntryType`, `LegendStyle`, `LegendOrientation`, `LegendAlignment`, `PositionCalculator` | `embedded_charts::legend::<Name>` |
| `LegendPos` (alias) | `embedded_charts::legend::LegendPosition` |
| `BackgroundStyle`, `CompactLegend`, `CompactLegendBuilder`, `CustomLegend`, `CustomLegendBuilder`, `DefaultLegend`, `DefaultLegendEntry`, `DefaultLegendRenderer`, `LegendMargins`, `SpacingStyle`, `SymbolStyle`, `TextStyle` | `embedded_charts::legend::<Name>` |
| `CompactLegendEntry`, `CustomLayoutParams`, `CustomLegendEntry`, `StandardLegendEntry`, `SymbolShape` | `embedded_charts::legend::types::<Name>` |
| `LegendMarkerShape`, `LegendMarkerStyle` (aliases) | `embedded_charts::legend::types::{MarkerShape, MarkerStyle}` |
| `LinearAxis`, `LinearAxisBuilder`, `AxisPosition`, `AxisOrientation` | `embedded_charts::axes::<Name>` |
| `Axis` (trait) | `embedded_charts::axes::traits::Axis` |
| `AxisConfig`, `AxisStyle`, `AxisValue`, `CustomAxisBuilder`, `CustomTickGenerator`, `LinearTickGenerator`, `TickStyle`, `AxisRenderer`, `Tick`, `TickGenerator`, `presets` | `embedded_charts::axes::<name>` |
| `calculate_nice_range`, `calculate_nice_ranges_from_bounds`, `calculate_nice_ranges_separate_config`, `RangeCalculationConfig` | `embedded_charts::axes::range::<name>` (also `embedded_charts::axes::<name>`) |
| `GridSystem`, `GridStyle`, `Grid` (trait) | `embedded_charts::grid::<Name>` |
| `CustomGrid`, `CustomGridBuilder`, `GridBuilder`, `GridContainer`, `GridLineStyle`, `GridType`, `GridVisibility`, `LinearGridBuilder`, `MajorGridStyle`, `MinorGridStyle`, `TickBasedGrid`, `TickBasedGridBuilder`, `DefaultGridRenderer`, `GridConfiguration`, `GridRenderer`, `TickAlignedGrid` | `embedded_charts::grid::<Name>` |
| `IncrementalChart`, `StylableChart`, `AxisChart`, `LegendChart` | `embedded_charts::chart::traits::<Name>` |
| `AnimatedChart`, `StreamingChart` (`animations`) | `embedded_charts::chart::traits::<Name>` |
| `AnimatedLineChart`, `AnimatedLineChartBuilder` (`line` + `animations`), `AnimatedBarChart`, `AnimatedBarChartBuilder` (`bar` + `animations`) | `embedded_charts::chart::<Name>` |
| `ChartAnimator`, `EasingFunction`, `Interpolatable`, `MultiStateAnimator`, `Progress`, `StreamingAnimator`, `TimeBasedProgress` (`animations`) | `embedded_charts::animation::<Name>` |
| `TimeProvider`, `ManualTimeProvider`, `MonotonicTimeProvider`, `Milliseconds`, `Microseconds` | `embedded_charts::time::<Name>` |
| `StdTimeProvider` (`std`) | `embedded_charts::time::StdTimeProvider` |
| `calculate_bounds`, `calculate_multi_series_bounds`, `FloatBounds`, `IntBounds`, `IntPoint`, `TimestampedPoint`, `SlidingWindowSeries` (`animations`) | `embedded_charts::data::<name>` |
| `ChartInstance`, `ChartInstanceConfig`, `ChartType`, `ErrorRecovery`, `ManagerConfig`, `ManagerMetrics`, `MemoryStrategy`, `MonitoringLevel`, `PipelineConfig`, `PipelineMetrics`, `SourceConfig`, `SourceState`, `StreamingChartManager`, `StreamingConfig`, `StreamingDataPipeline`, `StreamingDataSource`, `StreamingMetrics`, `SyncMode`, `SyncState`, `UnifiedStreamingBuffer` (`animations`) | `embedded_charts::data::streaming::<Name>` |
| `ChartRenderer`, `ClippingRenderer`, `EnhancedChartRenderer`, `PrimitiveRenderer`, `AnimationFrameRenderer` (`animations`) | `embedded_charts::render::<Name>` |
| `TextRenderer` | `embedded_charts::render::text::TextRenderer` |
| `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow` | `embedded_charts::memory::<Name>` (module is `#[doc(hidden)]`, not covered by semver) |
| `MemoryStats` | `embedded_charts::data::streaming::MemoryStats` (`animations`; also `embedded_charts::data::MemoryStats`) |
| `ColorInterpolation`, `ColorUtils`, `FillPattern`, `LineCap`, `LineJoin`, `rgb565_palettes` (`color-support`) | `embedded_charts::style::<name>` |
| `ChartLayout`, `ComponentPositioning`, `Viewport` | `embedded_charts::layout::<Name>` |
| `DataError`, `DataResult`, `LayoutError`, `LayoutResult`, `RenderError`, `RenderResult` | `embedded_charts::error::<Name>` (`?` still converts them into `ChartError`) |
| `FluentChart`, `ChartPreset` | `embedded_charts::fluent::{Chart, ChartPreset}` |
| `fluent_quick` | `embedded_charts::fluent::quick` |
| `chart_config!` | `embedded_charts::chart_config!` |

### Other prelude changes

- **`heapless::String` / `heapless::Vec` are no longer re-exported**, so a glob
  import no longer shadows the standard `String` and `Vec`. Use
  `embedded_charts::heapless::{String, Vec}` where you need them.
- **`embedded_graphics::prelude::*` is no longer re-exported.** If you call
  `.into_styled(..)`, `.bounding_box()` or `.size()`, or name `Pixel`,
  `Primitive`, `Dimensions` or `OriginDimensions`, add
  `use embedded_graphics::prelude::*;`.
- **`prelude::types`, `prelude::constants`, `prelude::quick` are removed.**

  | Removed | Use instead |
  |---|---|
  | `types::StandardMemoryManager` | `embedded_charts::memory::ChartMemoryManager<4096>` |
  | `types::StandardLabelStorage` | `embedded_charts::memory::LabelStorage<16, 32>` |
  | other `types::*` aliases | write the generic out: `LineChart<Rgb565>`, `StaticDataSeries<Point2D, 256>`, `ColorPalette<Rgb565, 8>` |
  | `constants::*` | `Margins::all(10)`, `Margins::all(5)`, `Size::new(..)` |
  | `quick::*` chart functions | `LineChart::builder()`, `CurveChart::builder()` |
  | `quick::*` themes | `Theme::light()` etc. |
  | `quick::*` palettes | `embedded_charts::style::rgb565_palettes::*_palette()` (`color-support`) |

- **`heapless_utils` is removed** (`sizes`, `string`, `vec`, `CircularBuffer`,
  `HeaplessConfig`, `HeaplessPool`, macros `heapless_string!`, `heapless_vec!`).
  Use heapless directly: `heapless::String::try_from("..")`,
  `heapless::Vec::from_slice(&[..])`.
- **`embedded_charts::Number` is removed**; use `embedded_charts::math::Number`.
- **`config::system_category()` is removed**; use `config::math_backend()`.
- **Legend builders and renderers** need the `LegendBuilder` / `LegendRenderer`
  traits in scope to call `.build()` / `.render()`.

## 2. Error types

### `#[non_exhaustive]` enums: add a wildcard arm

`ChartError`, `DataError`, `LayoutError`, `RenderError` and
`data::streaming::ErrorRecovery` (`animations`) are `#[non_exhaustive]`. A
`match` on them in your crate must end with a wildcard arm, so that new
variants in later releases do not break your build.

Before:

```rust,ignore
match err {
    ChartError::InvalidData => handle_data(),
    ChartError::RenderingError => handle_render(),
    // every other variant listed by hand
}
```

After:

```rust,ignore
match err {
    ChartError::InvalidData => handle_data(),
    ChartError::RenderingError => handle_render(),
    _ => handle_other(),
}
```

### Removed error items and their replacements

| Removed | Replacement |
|---|---|
| `DataErrorKind` | Gone. Match the `DataError` variants directly: `InvalidDataPoint`, `BufferFull`, `InsufficientData` (unit variants). |
| `ErrorContext` | Gone, with the `{ context }` field of `DataError`. There is nothing to put there; write `DataError::BufferFull` for `DataError::BufferFull { .. }`. `Display` no longer prints the "during ... (hint: ...)" suffix. |
| `DataError::BUFFER_FULL`, `INVALID_DATA_POINT`, `INSUFFICIENT_DATA`, `SERIES_NOT_FOUND`, `INDEX_OUT_OF_BOUNDS`, `SCALING_ERROR` (constants) | The variant itself, e.g. `DataError::BufferFull`. The last three were never returned. |
| `DataError::simple`, `buffer_full`, `insufficient_data`, `index_out_of_bounds`, `invalid_data_point` (functions) | The variant itself, e.g. `DataError::InsufficientData`. |
| Variants `DataError::SeriesNotFound`, `IndexOutOfBounds`, `ScalingError` | None; never returned. Remove the match arms. |
| `impl From<&str> for DataError` | Construct the variant explicitly: `DataError::InvalidDataPoint`. The message was dropped before. |
| `AnimationError`, `AnimationResult`, `ChartError::AnimationError(_)` | Use `ChartError` and `ChartResult`. Nothing returned them. `StreamingAnimator::update_with_delta` now returns `ChartResult<bool>`. |
| `ChartError::ConfigurationError` | `ChartError::InvalidConfiguration` (same meaning). |
| `ChartError::RenderError(_)` | `ChartError::RenderingError`. `From<RenderError>` gives it. |
| `ChartError::LayoutError(_)` | `ChartError::InvalidConfiguration`. `From<LayoutError>` gives it. |
| `LayoutError::InvalidConfiguration`, `PositioningFailed`; `RenderError::ClippingFailed`, `ColorConversionFailed` | None; never returned. Remove the match arms. |

Before:

```rust,ignore
use embedded_charts::error::{DataError, DataErrorKind};

fn fill(buf: &mut Buf, p: Point2D) -> Result<(), DataError> {
    buf.push(p).map_err(|_| DataError::buffer_full("fill", buf.len()))
}

if let ChartError::DataError(DataError::BufferFull { .. }) = err { /* ... */ }
```

After:

```rust,ignore
use embedded_charts::error::DataError;

fn fill(buf: &mut Buf, p: Point2D) -> Result<(), DataError> {
    buf.push(p).map_err(|_| DataError::BufferFull)
}

if let ChartError::DataError(DataError::BufferFull) = err { /* ... */ }
```

`ChartError::source()` now only returns the wrapped `DataError`. `ChartError`
and `ChartResult` shrink from 56 to 1 byte on x86-64.

## 3. Smaller changes that can break callers

- `StaticDataSeries::iter()` is an inherent method returning
  `core::iter::Copied<core::slice::Iter<'_, T>>` instead of
  `StaticDataSeriesIter<T, N>`. Code breaks only if it names the iterator type
  or keeps it past the series; a `use ...DataSeries` kept only for `.iter()`
  now warns as unused.
- `memory` is `#[doc(hidden)]`: the paths above compile but may change in any release.
