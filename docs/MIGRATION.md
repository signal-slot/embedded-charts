# Migrating from 0.4.0 to the next release

This guide covers the breaking changes since 0.4.0 that concern the prelude,
the chart module paths, the series iterators, the error types, the fluent
builders, builds without `std`, the minimum dependency versions and the
`#[non_exhaustive]` config types of the axes, aggregation, ring-buffer, legend,
memory, style, interpolation, grid, streaming, animation, fluent, layout and
dashboard modules. [Section 7](#7-behaviour-changes) lists the main calls that
still compile but fail or give another result. The full list of changes is under
`[Unreleased]` in [CHANGELOG.md](CHANGELOG.md) and in the `Changelog (breaking):`
entries of newer commit messages; the reasoning is in
[API_REVIEW.md](https://github.com/signal-slot/embedded-charts/blob/main/docs/API_REVIEW.md).

MSRV 1.88, heapless 0.9, the default features and the math backend precedence
are not new in the next release. They came with 0.4.0; see the `[0.4.0]` entry
in [CHANGELOG.md](CHANGELOG.md).

Most breakage is a compile error of the form "cannot find type `X` in this
scope". Fix it by importing `X` from the path in the tables below.

## 1. The prelude is narrower

`use embedded_charts::prelude::*;` now brings in only the chart-user essentials:

- traits `Chart`, `ChartBuilder`, `ChartConfig`, `Margins`
- the chart types of the `line`, `bar`, `pie`, `scatter`, `gauge`,
  `stacked-bars`, `stacked-lines`, `heatmap`, `box-plot` and `error-bars`
  features with their builders, styles and parameter types (such as
  `InterpolationType`, `InterpolationConfig` and `BarWidth`; the gauge's
  `TickStyle` is named `GaugeTickStyle` here), except those listed under
  [Chart types and parameter types to import](#chart-types-and-parameter-types-to-import)
- `Point2D`, `StaticDataSeries`, `MultiSeries`, `DataBounds`, `DataSeries`, `DataPoint`
- `LineStyle`, `LinePattern`, `StrokeStyle`, `FillStyle`, `BorderStyle`, `ColorPalette`, `Theme`
- `ChartError`, `ChartResult`
- from embedded-graphics: `Rgb565`, `BinaryColor`, `PixelColor`, `RgbColor`, `WebColors`,
  `Point`, `Size`, `DrawTarget`, `Drawable`, `Circle`, `Line`, `Rectangle`
- the macro `data_points!`

Everything else is still public; import it by module path. That includes the
`interaction` items (`embedded_charts::interaction`) and the grid types
(`embedded_charts::grid::{LinearGrid, GridSpacing, GridOrientation}`).

Before:

```rust,ignore
use embedded_charts::prelude::*;

let axis = LinearAxis::<f32, Rgb565>::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
let legend = StandardLegend::<Rgb565>::new(LegendPos::Right);
```

After:

```rust
use embedded_charts::prelude::*;
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::legend::{LegendPosition, StandardLegend};

let axis = LinearAxis::<f32, Rgb565>::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
let legend = StandardLegend::<Rgb565>::new(LegendPosition::Right);
```

### Chart types and parameter types to import

The prelude does not have these, so import them by path:

| Names | Path | Features |
|---|---|---|
| `AnimatedLineChart`, `AnimatedLineChartBuilder` | `embedded_charts::chart::<Name>` | `line` + `animations` |
| `AnimatedBarChart`, `AnimatedBarChartBuilder` | `embedded_charts::chart::<Name>` | `bar` + `animations` |
| `CustomChart`, `CustomChartBuilder` | `embedded_charts::chart::<Name>` | `custom` |
| `LabelStyle`, `PieSlice` (pie) | `embedded_charts::chart::<Name>` | `pie` |
| `ConnectionStyle`, `BorderStyle`, `LinePattern` (scatter) | `embedded_charts::chart::<Name>` | `scatter` |
| `ValueDisplayPosition`, `ValueFormat` (gauge) | `embedded_charts::chart::<Name>` | `gauge` |
| `LinearAxis` (`with_x_axis`, `with_y_axis`) | `embedded_charts::axes::LinearAxis` | |
| `GridSystem` (`with_grid`) | `embedded_charts::grid::GridSystem` | |
| `AntiAlias` (the `anti_alias` field of the line, pie and scatter styles) | `embedded_charts::render::aa::AntiAlias` | `anti-aliasing` |
| `ChartAnimator`, `EasingFunction`, `Progress`, `StreamingAnimator` (used by the `AnimatedChart` and `StreamingChart` methods and by `AnimatedLineChart::interpolate_with_animator`) | `embedded_charts::animation::<Name>` | `animations` |

The prelude also has a `BorderStyle` and a `LinePattern`, from
`embedded_charts::style`. They are other types than the scatter chart's, so
import the scatter ones under another name:

```rust,ignore
// needs the `line`, `bar`, `pie`, `scatter`, `gauge`, `custom`, `animations` and `anti-aliasing` features
use embedded_charts::prelude::*;
use embedded_charts::animation::{ChartAnimator, EasingFunction, Progress, StreamingAnimator};
use embedded_charts::axes::LinearAxis;
use embedded_charts::chart::{AnimatedBarChart, AnimatedBarChartBuilder};
use embedded_charts::chart::{AnimatedLineChart, AnimatedLineChartBuilder};
use embedded_charts::chart::BorderStyle as ScatterBorderStyle;
use embedded_charts::chart::LinePattern as ScatterLinePattern;
use embedded_charts::chart::{ConnectionStyle, CustomChart, CustomChartBuilder};
use embedded_charts::chart::{LabelStyle, PieSlice, ValueDisplayPosition, ValueFormat};
use embedded_charts::grid::GridSystem;
use embedded_charts::render::aa::AntiAlias;
```

### Name to path table

`<Name>` means the name is unchanged. "(feature)" means the path exists only
with that Cargo feature.

| Names | New path |
|---|---|
| `Math`, `Number` | `embedded_charts::math::{Math, Number}` (the crate root no longer re-exports `Math`) |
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
| `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow` | removed with the `memory` module; see [Memory](#memory) |
| `MemoryStats` | `embedded_charts::data::streaming::MemoryStats` (`animations`; also `embedded_charts::data::MemoryStats`) |
| `ColorInterpolation`, `ColorUtils`, `FillPattern`, `LineCap`, `LineJoin`, `rgb565_palettes` | `embedded_charts::style::<name>`. Only `rgb565_palettes` needs `color-support` to be named; the `Rgb565` implementation of `ColorInterpolation` and the `ColorUtils` methods (`from_hex`, `contrasting_color`) need it too |
| `ChartLayout`, `ComponentPositioning`, `Viewport` | `embedded_charts::layout::<Name>` |
| `DataError`, `DataResult`, `LayoutError`, `LayoutResult`, `RenderError`, `RenderResult` | `embedded_charts::error::<Name>` (`?` still converts them into `ChartError`) |
| `FluentChart`, `ChartPreset` | `embedded_charts::fluent::{Chart as FluentChart, ChartPreset}`. Keep the `as FluentChart`: a plain `Chart` hides the trait `Chart` of the prelude, and `chart.draw(..)` then fails with E0599 |
| `fluent_quick` | `embedded_charts::fluent::quick` |
| `chart_config!` | `embedded_charts::chart_config!` |

With `FluentChart`, the trait `Chart` stays in scope for `draw`:

```rust
use embedded_charts::prelude::*;
use embedded_charts::fluent::Chart as FluentChart;

fn draw_line<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    let data = data_points![(0.0, 10.0), (1.0, 20.0)];
    let chart = FluentChart::line().build()?;
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    chart.draw(&data, chart.config(), viewport, display) // Chart
}
```

### Other prelude changes

- **`heapless::String` / `heapless::Vec` are no longer re-exported**, so a glob
  import no longer shadows the standard `String` and `Vec`. Use
  `embedded_charts::heapless::{String, Vec}` where you need them. With `std`
  the errors are E0747 on `Vec<T, N>`, E0107 on `String<N>` and E0599 on the
  result of `.push()`.
- **`embedded_graphics::prelude::*` is no longer re-exported.** If you call
  `.into_styled(..)`, `.bounding_box()` or `.size()`, or name `Pixel`,
  `Primitive`, `Dimensions` or `OriginDimensions`, add
  `use embedded_graphics::prelude::*;`.
- **`prelude::types`, `prelude::constants`, `prelude::quick` are removed.**

  | Removed | Use instead |
  |---|---|
  | `types::StandardMemoryManager` | none: it only kept counters; `data::streaming::MemoryStats` has the same ones |
  | `types::StandardLabelStorage` | `heapless::Vec<heapless::String<32>, 16>` |
  | other `types::*` aliases | write the generic out: `LineChart<Rgb565>`, `StaticDataSeries<Point2D, 256>`, `ColorPalette<Rgb565, 8>` |
  | `constants::*` | `Margins::all(10)`, `Margins::all(5)`, `Size::new(..)` |
  | `quick::line_chart`, `quick::curve_chart` | `LineChart::builder()`, `CurveChart::builder()` |
  | `quick::professional_line_chart`, `quick::professional_curve_chart` | the builder with `.line_color(Rgb565::new(8, 32, 22)).line_width(2)`; for the curve also `.interpolation_type(InterpolationType::CubicSpline).subdivisions(12)` |
  | `quick::data_series_from_tuples(&points)` | `StaticDataSeries::<Point2D, 256>::from_tuples(&points)`. Its error is `DataError`; `?` converts it to `ChartError` |
  | `quick::*` themes | `Theme::light()` etc. |
  | `quick::*` palettes | `embedded_charts::style::rgb565_palettes::*_palette()` (`color-support`) |

- **`heapless_utils` is removed** (`sizes`, `string`, `vec`, `CircularBuffer`,
  `HeaplessConfig`, `HeaplessPool`, macros `heapless_string!`, `heapless_vec!`).
  Use heapless directly: `heapless::String::try_from("..")`,
  `heapless::Vec::from_slice(&[..])`.
- **`embedded_charts::Number` is removed**; use `embedded_charts::math::Number`.
- **`config::system_category()` is removed**; use `config::math_backend()`.
- **Traits left the prelude too**, so some method calls need an import; see
  [the next section](#traits-to-import-for-their-methods).

### Traits to import for their methods

Without the import, the call fails with "no method named ..." (E0599).

| Method | Import |
|---|---|
| `.build()` on legend builders | `embedded_charts::legend::LegendBuilder` |
| `.render()` on legend renderers | `embedded_charts::legend::LegendRenderer` |
| `.calculate_size()`, `.position()` and `.entries()` on legends other than `DefaultLegend`, which has its own | `embedded_charts::legend::Legend` |
| `.draw_animated()` on animated charts (`animations`) | `embedded_charts::chart::traits::AnimatedChart` |
| `.current_time_ms()` on time providers | `embedded_charts::time::TimeProvider` |

The other traits in the [name to path table](#name-to-path-table) work the same
way.

```rust
use embedded_charts::prelude::*;
use embedded_charts::legend::{Legend, LegendBuilder, LegendPosition, StandardLegendBuilder};
use embedded_charts::time::{ManualTimeProvider, TimeProvider};

let legend = StandardLegendBuilder::<Rgb565>::new()
    .position(LegendPosition::Right)
    .add_line_entry("Temp", Rgb565::RED)
    .unwrap()
    .build() // LegendBuilder
    .unwrap();
let size = legend.calculate_size(); // Legend
let now = ManualTimeProvider::new().current_time_ms(); // TimeProvider
```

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

```rust
use embedded_charts::error::ChartError;

fn handle_data() {}
fn handle_render() {}
fn handle_other() {}

fn handle(err: ChartError) {
    match err {
        ChartError::InvalidData => handle_data(),
        ChartError::RenderingError => handle_render(),
        _ => handle_other(),
    }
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

```rust
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::error::{ChartError, DataError};

type Buf = StaticDataSeries<Point2D, 64>;

fn fill(buf: &mut Buf, p: Point2D) -> Result<(), DataError> {
    buf.push(p).map_err(|_| DataError::BufferFull)
}

fn check(err: ChartError) {
    if let ChartError::DataError(DataError::BufferFull) = err { /* ... */ }
}
```

`ChartError::source()` now only returns the wrapped `DataError`. `ChartError`
and `ChartResult` shrink from 56 to 1 byte on x86-64.

## 3. Axes, aggregation, ring-buffer, legend and memory types are `#[non_exhaustive]`

Outside this crate, a `#[non_exhaustive]` struct cannot be built with a struct
literal or `..Default::default()` (error E0639) or destructured without `..`.
A `#[non_exhaustive]` enum needs a wildcard arm in every `match`. Fields stay
public for reading. Use `new()` or `Default` and the `with_*` methods instead.

| Module | Structs | Enums |
|---|---|---|
| `axes` | `AxisConfig`, `RangeCalculationConfig`, `ScaleConfig`, `AxisStyle`, `TickStyle`, `LabelStyle` | `AxisScaleType`, `AxisScale` |
| `data::aggregation` | `AggregationConfig`, `DownsamplingConfig`, `GroupStats` | `AggregationStrategy` |
| `data::ring_buffer` | `RingBufferConfig`, `RingBufferStats` | `OverflowMode`, `RingBufferEvent` |
| `legend` | `DefaultLegendEntry`, `LegendMargins`, `LegendStyle`, `TextStyle`, `SymbolStyle`, `BackgroundStyle`, `SpacingStyle` | `LegendPosition`, `SymbolQuality`, `LegendOrientation` |
| `legend::types` | `MarkerStyle`, `CompactLegendEntry`, `CustomLayoutParams` | `LegendEntryType`, `MarkerShape`, `SymbolShape` |
| `data::streaming` | `MemoryStats` (the other streaming types are in section 4) | |

`LegendAlignment`, `TextAlignment`, `Padding` and `Margins` stay plain data.
`GroupStats` and `RingBufferStats` are output-only
(you read them, the crate builds them), so they have no constructor.

### Match on an enum: add a wildcard arm

Applies to every enum in the table (`AxisScaleType`, `AxisScale`,
`AggregationStrategy`, `OverflowMode`, `RingBufferEvent`, `LegendPosition`,
`SymbolQuality`, `LegendOrientation`, `LegendEntryType`, `MarkerShape`,
`SymbolShape`).

Before:

```rust,ignore
let name = match mode {
    OverflowMode::Overwrite => "overwrite",
    OverflowMode::Reject => "reject",
};
```

After:

```rust
use embedded_charts::data::ring_buffer::OverflowMode;

fn name(mode: OverflowMode) -> &'static str {
    match mode {
        OverflowMode::Overwrite => "overwrite",
        OverflowMode::Reject => "reject",
        _ => "other",
    }
}
```

### Axes

| Before | After |
|---|---|
| `AxisConfig { show_grid: true, ..AxisConfig::new(min, max, o, p) }` | `AxisConfig::new(min, max, o, p).with_show_grid(true)`; also `with_show_line`, `with_show_ticks`, `with_show_labels` |
| `RangeCalculationConfig { target_tick_count: 6, ..Default::default() }` | `RangeCalculationConfig::new().with_target_tick_count(6)`; also `with_zero_threshold`, `with_negative_margin`, `with_far_from_zero_margin` |
| `ScaleConfig { min: 0.0, max: 100.0, include_zero: true, ..Default::default() }` | `ScaleConfig::new(0.0, 100.0).with_include_zero(true)`; also `with_nice_bounds` |
| `AxisStyle { .. }`, `LabelStyle { .. }` | `AxisStyle::new()` with `with_axis_line`, `with_major_ticks`, `with_minor_ticks`, `with_grid_lines`, `with_labels`, `with_label_offset`; `LabelStyle::new(color)` with `with_color`, `with_font_size`, `with_alignment`, `with_rotation` |
| `TickStyle { .. }` | `TickStyle::new(color, length)` with `with_line` (new), `with_color`, `with_width`, `with_length` |

```rust
use embedded_charts::axes::{AxisConfig, AxisOrientation, AxisPosition, RangeCalculationConfig, ScaleConfig};

let axis = AxisConfig::<f32>::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
    .with_show_grid(true)
    .with_show_labels(false);
let range = RangeCalculationConfig::new().with_target_tick_count(6);
let scale = ScaleConfig::new(0.0, 100.0).with_include_zero(true).with_nice_bounds(false);
```

### Aggregation and ring buffer

| Before | After |
|---|---|
| `AggregationConfig { strategy, target_points: 50, ..Default::default() }` | `AggregationConfig::new().with_strategy(strategy).with_target_points(50)`; also `with_preserve_endpoints`, `with_min_group_size` |
| `DownsamplingConfig { max_points: 50, ..Default::default() }` | `DownsamplingConfig::new().with_max_points(50)`; also `with_preserve_endpoints`, `with_min_reduction_ratio` |
| `RingBufferConfig { overflow_mode: OverflowMode::Reject, ..Default::default() }` | `RingBufferConfig::new().with_overflow_mode(OverflowMode::Reject)`; also `with_enable_events`, `with_preallocate`, `with_track_bounds` |

`GroupStats` and `RingBufferStats` are returned by the crate; read their
fields, do not construct them.

```rust
use embedded_charts::data::aggregation::{AggregationConfig, AggregationStrategy, DownsamplingConfig};
use embedded_charts::data::ring_buffer::{OverflowMode, RingBufferConfig};

let agg = AggregationConfig::new()
    .with_strategy(AggregationStrategy::MinMax)
    .with_target_points(50);
let down = DownsamplingConfig::new().with_max_points(50);
let ring = RingBufferConfig::new().with_overflow_mode(OverflowMode::Reject);
```

### Legend

| Before | After |
|---|---|
| `LegendStyle { text, ..Default::default() }` | `LegendStyle::new().with_text(text)`; also `with_symbol`, `with_background`, `with_spacing` |
| `TextStyle { font_size: 8, ..Default::default() }` | `TextStyle::new().with_font_size(8)`; also `with_color`, `with_line_height`, `with_char_width`, `with_max_text_width`, `with_alignment` |
| `SymbolStyle { size: 10, ..Default::default() }` | `SymbolStyle::new().with_size(10)`; also `with_border_width`, `with_default_color`, `with_quality` |
| `BackgroundStyle { opacity: 200, ..Default::default() }` | `BackgroundStyle::new().with_opacity(200)`; also `with_color`, `with_border_color`, `with_border_width`, `with_corner_radius` |
| `SpacingStyle { entry_spacing: 4, ..Default::default() }` | `SpacingStyle::new().with_entry_spacing(4)`; also `with_symbol_width`, `with_symbol_text_gap`, `with_padding`, `with_margins` |
| `LegendMargins { top: 2, ..Default::default() }` | `LegendMargins::default().with_top(2)`; also `with_right`, `with_bottom`, `with_left` |
| `MarkerStyle { shape, color, size, filled }` | `MarkerStyle::new(shape, color, size, filled)`; also `with_shape`, `with_color`, `with_size`, `with_filled` |
| `CustomLayoutParams { auto_layout: false, ..Default::default() }` | `CustomLayoutParams::default().with_auto_layout(false)`; also `with_entry_spacing`, `with_symbol_size`, `with_text_offset` |
| `DefaultLegendEntry { label, entry_type, visible }`, `CompactLegendEntry { .. }` | `DefaultLegendEntry::new(label, entry_type)?` / `CompactLegendEntry::new(label, entry_type)?` (they return `ChartResult`, and fail when the label does not fit), then `.with_visible(false)` |
| `legend.entries`, `.position`, `.orientation`, `.style` (public fields of `DefaultLegend`) | `legend.entries()`, `.position()`, `.orientation()`, `.style()`; change with `add_entry`, `set_orientation`, `set_style`. For `set_position`, `remove_entry`, `clear_entries` and `entries_mut`, import the trait `embedded_charts::legend::Legend` |

```rust
use embedded_charts::legend::types::{CompactLegendEntry, MarkerShape, MarkerStyle};
use embedded_charts::legend::{
    BackgroundStyle, DefaultLegend, DefaultLegendEntry, LegendEntryType, LegendPosition,
    LegendStyle, TextStyle,
};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

let entry_type = LegendEntryType::Bar {
    color: Rgb565::RED,
    border_color: None,
    border_width: 0,
};
let entry = DefaultLegendEntry::new("Temp", entry_type.clone())?.with_visible(false);
let compact = CompactLegendEntry::new("T", entry_type)?;
let style = LegendStyle::<Rgb565>::new()
    .with_text(TextStyle::new().with_font_size(8).with_color(Rgb565::BLACK))
    .with_background(BackgroundStyle::new().with_opacity(200));
let marker = MarkerStyle::new(MarkerShape::Circle, Rgb565::RED, 6, true);

let legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopRight);
let count = legend.entries().len();
```

### Memory

The `embedded_charts::memory` module is gone. `MemoryStats` is at
`embedded_charts::data::streaming::MemoryStats` (feature `animations`) and
cannot be built with a struct literal or destructured without `..`; its public
fields can still be read.

| Before | After |
|---|---|
| `MemoryStats { total_allocated: n, used: 0, available: n, peak_usage: 0 }` | `MemoryStats::new(n)` (then `update_usage(used)` to record usage) |
| `memory::ChartMemoryManager<N>` | `MemoryStats::new(N)`: `peak_usage` is the high water mark |
| `memory::LabelStorage<LABELS, LEN>` | `heapless::Vec<heapless::String<LEN>, LABELS>` |
| `memory::FixedCapacityCollections::data_vec()` and the like | `heapless::Vec::new()` |
| `memory::ManagedSlidingWindow<T, N>` | `data::SlidingWindowSeries<T, N>` for data points (feature `animations`) |
| `memory::pool::*` | none: the pools counted blocks and held no memory; use a pool crate |

## 4. Style, interpolation, grid, streaming, animation, layout and dashboard types are `#[non_exhaustive]`

The same rules as section 3 apply: no struct literal or `..Default::default()`
outside the crate (E0639), a wildcard arm in every `match` on a marked enum,
public fields stay readable.

| Module | Structs | Enums |
|---|---|---|
| `style` | `LineStyle`, `BorderStyle`, `StrokeStyle`, `Theme`, `PatternFill`, `FontConfig` | `LinePattern`, `FillPattern`, `GradientDirection`, `PatternType` |
| `math::interpolation` | `InterpolationConfig` | `InterpolationType` |
| `grid` | `GridStyle`, `MajorGridStyle`, `MinorGridStyle`, `GridLineStyle`, `GridVisibility` | `GridContainer`, `GridSpacing`, `GridType` |
| `data::streaming` (`animations`) | `StreamingConfig`, `StreamingMetrics`, `PipelineConfig`, `PipelineMetrics`, `SourceConfig`, `ManagerConfig`, `ChartInstanceConfig`, `ManagerMetrics` | `SyncMode`, `SourceState`, `MemoryStrategy`, `MonitoringLevel`, `ChartType` |
| `animation` (`animations`) | | `EasingFunction` |
| `fluent` | | `ChartPreset` |
| `layout` | `ChartLayout`, `Viewport` | `LegendPosition` (of `layout`) |
| `dashboard` | `GridPosition`, `GridLayout` | `DashboardLayout`, `LayoutPreset` |

`LineCap`, `LineJoin`, `FillStyle`, `GradientStop`, `GridOrientation`,
`fluent::Chart`, `layout::ComponentPositioning` and the fluent builders stay
exhaustive. The `*Metrics` structs are output-only: read them, do not build them.
`ChartInstance` and `SyncState` (streaming) and `GridSystem` (grid) are not
marked; their fields are now private, and the tables below say what to use. A
`match` on `EasingFunction`, `ChartPreset` or any enum above needs a `_ =>` arm,
as in section 3.

### Style and interpolation

| Before | After |
|---|---|
| `LineStyle { color, width: 2, pattern, cap, join }` | `LineStyle::solid(color).width(2)`; also `dashed(color)`, `dotted(color)`, `.color()`, `.pattern()`, `.cap()`, `.join()` |
| `BorderStyle { line, radius: 4, visible: true }` | `BorderStyle::new(line)` or `BorderStyle::rounded(line, 4)`; `.radius()`, `.visible()` |
| `StrokeStyle { color, width }` | `StrokeStyle::new(color, width)` or `StrokeStyle::from(line_style)` |
| `PatternFill { foreground, background, pattern }` | `PatternFill::new(fg, bg, pattern)` |
| `FontConfig { color, size, .. }` | `FontConfig::new(color, size)` or `FontConfig::default()` |
| `Theme { background, primary, secondary, text, grid, accent, .. }` | `Theme::new(background, primary, secondary, text, grid)` (new) with `.with_accent()`, `.with_success()`, `.with_warning()`, `.with_error()`, or a preset such as `Theme::light()` |
| `InterpolationConfig { interpolation_type, subdivisions: 16, tension: 0.7, closed: true }` | `InterpolationConfig::new(interpolation_type).with_subdivisions(16).with_tension(0.7).with_closed(true)` (also `with_interpolation_type`) |

```rust
use embedded_charts::math::interpolation::{InterpolationConfig, InterpolationType};
use embedded_charts::style::{BorderStyle, FontConfig, LineStyle, StrokeStyle, Theme};
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

let line = LineStyle::dashed(Rgb565::RED).width(2);
let border = BorderStyle::rounded(line, 4).visible(true);
let stroke = StrokeStyle::new(Rgb565::BLUE, 3);
let font = FontConfig::new(Rgb565::BLACK, 12);
let theme = Theme::new(Rgb565::WHITE, Rgb565::BLUE, Rgb565::GREEN, Rgb565::BLACK, Rgb565::CSS_GRAY)
    .with_accent(Rgb565::RED);
let interp = InterpolationConfig::new(InterpolationType::CatmullRom)
    .with_subdivisions(16)
    .with_tension(0.7)
    .with_closed(true);
```

### Grid

| Before | After |
|---|---|
| `GridStyle { major, minor, visibility, opacity }` | `GridStyle::new()` or `GridStyle::from_parts(major, minor)`, then `with_major`, `with_minor`, `with_visibility`, `with_opacity` |
| `MajorGridStyle { enabled: false, .. }` / `MinorGridStyle { .. }` | `MajorGridStyle::new(line_style).with_enabled(false)`; also `with_line`, `with_spacing`, and for the minor style `with_subdivisions` |
| `GridLineStyle { line_style, .. }` | `GridLineStyle::new(line_style)` with `with_line_style`, `with_anti_alias`, `with_opacity` |
| `GridVisibility { horizontal, vertical, major, minor }` | `GridVisibility::new(h, v, major, minor)` or `.with_horizontal(..)`, `.with_vertical(..)`, `.with_major(..)`, `.with_minor(..)` |
| `grid_system.horizontal`, `.vertical`, `.style`, `.enabled` (public fields) | `grid_system.horizontal_grid()`, `.vertical_grid()`, `.style()`, `.is_enabled()`; change with `set_horizontal_grid`, `set_vertical_grid`, `set_style`, `set_enabled` |

`GridSystem` has no mutable getter for a grid and no call that removes one. To
edit a grid or drop it, start again from `GridSystem::new()` and set the grids
you want.

```rust
use embedded_charts::grid::style::{GridLineStyle, GridStyle, GridVisibility, MajorGridStyle};
use embedded_charts::style::LineStyle;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

let major = MajorGridStyle::new(LineStyle::solid(Rgb565::CSS_GRAY)).with_enabled(true);
let style = GridStyle::<Rgb565>::new()
    .with_major(major)
    .with_visibility(GridVisibility::new(true, true, true, false));
let line = GridLineStyle::new(LineStyle::dotted(Rgb565::CSS_GRAY)).with_opacity(0.5);
```

### Streaming

| Before | After |
|---|---|
| `StreamingConfig { buffer_capacity: 150, ..Default::default() }` | `StreamingConfig::new().with_buffer_capacity(150)`; also `with_update_interval`, `with_max_data_age`, `with_auto_scale`, `with_auto_prune`, `with_memory_threshold` |
| `PipelineConfig { .. }` | `PipelineConfig::new()` with `with_max_sources`, `with_sync_mode`, `with_error_recovery`, `with_monitoring_enabled` |
| `SourceConfig { .. }` | `SourceConfig::new()` with `with_update_interval`, `with_priority`, `with_max_errors`, `with_validate_data` |
| `ManagerConfig { .. }` | `ManagerConfig::new()` with `with_global_update_rate`, `with_memory_strategy`, `with_monitoring_level`, `with_enable_sync` |
| `ChartInstanceConfig { .. }` | `ChartInstanceConfig::new()` with `with_priority`, `with_animations_enabled`, `with_memory_limit_bytes` |
| `ChartInstance { .. }`, `instance.id` and its other fields | None: no public function returns a `ChartInstance`. `StreamingChartManager::add_chart(chart_type, pipeline_id, config)` registers a chart and returns its id |
| `sync_state.last_sync_time`, `.pending_sync_count`, `.sync_drift_us` | `sync_state.last_sync_time()`, `.pending_sync_count()`, `.sync_drift_us()` |

`new()` returns the same value as `Default::default()`.

```rust,ignore
// needs the `animations` feature
use embedded_charts::data::streaming::{ErrorRecovery, PipelineConfig, StreamingConfig, SyncMode};

let streaming = StreamingConfig::new().with_buffer_capacity(150).with_auto_scale(true);
let pipeline = PipelineConfig::new()
    .with_max_sources(2)
    .with_sync_mode(SyncMode::Synchronized)
    .with_error_recovery(ErrorRecovery::ContinueOnError);
```

### Layout and dashboard

| Before | After |
|---|---|
| `ChartLayout { .. }` | `ChartLayout::new(area)` with `with_margins`, `with_title(h)?`, `with_legend(pos, size)?`, `with_x_axis(h)?`, `with_y_axis(h)?` (the last four return `LayoutResult`) |
| `Viewport { .. }` | `Viewport::new(area)` with `with_zoom`, `with_offset` |
| `GridPosition { row, col, row_span, col_span }` | `GridPosition::new(row, col)` or `GridPosition::with_span(row, col, row_span, col_span)` (a span of 0 becomes 1) |
| `GridLayout { rows, cols }` | `GridLayout::new(rows, cols)` or `GridLayout::default()` |

```rust
use embedded_charts::dashboard::{GridLayout, GridPosition};
use embedded_charts::layout::{ChartLayout, Viewport};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;

let area = Rectangle::new(Point::zero(), Size::new(320, 240));
let layout = ChartLayout::new(area).with_title(20).unwrap();
let view = Viewport::new(area).with_zoom(2.0).with_offset(Point::new(4, 4));
let grid = GridLayout::new(2, 3);
let pos = GridPosition::with_span(0, 0, 1, 2);
```

## 5. Smaller changes that can break callers

- `StaticDataSeries::iter()` and `SlidingWindowSeries::iter()` (feature
  `animations`) are now inherent methods that borrow the series. Code breaks if
  it names the old iterator type, keeps the iterator after the series is moved
  or dropped (for example returns it from a function), or changes the series
  (for example with `push`) while iterating. The `SlidingWindowSeries` iterator
  is now only an `Iterator`, so `clone`, `rev`, `len` and `{:?}` no longer
  compile on it. For the old owning iterator, call `DataSeries::iter(&series)`.
  A `use ...DataSeries` kept only for `.iter()` now warns as unused.
- A build with neither the `std` nor the `no_std` feature no longer links the
  standard library. A `#![no_std]` program that relied on that needs its own
  `#[panic_handler]` (and a `#[global_allocator]` if it uses `alloc`), or the
  `std` feature, which also selects the `floating-point` math backend.
- The minimum versions of `micromath` (2.2), `fixed` (1.16) and `cordic`
  (0.1.5) rose. If your `Cargo.toml` pins an older one, Cargo reports
  "failed to select a version"; raise that requirement.
- The `memory` module is removed; section 3 lists the replacements.
- The `fluent` builders and `fluent::quick` functions no longer take data,
  series or a title. They used to discard them, so the built chart is the same
  without them. Pass the data to `draw`, once per series:

  | Before | After |
  |---|---|
  | `Chart::line().data_from_tuples(&points).build()?` | `Chart::line().build()?`, then `chart.draw(&data, chart.config(), viewport, &mut display)?` |
  | `Chart::line().series("a", &a).series("b", &b)` | one `chart.draw(..)` per series; for labels use a legend (`embedded_charts::legend`) |
  | `Chart::bar().data_from_tuples(&points)` | as for the line chart |
  | `.title("Title")` | draw it with `embedded_graphics::text::Text` |
  | `quick::line_chart(&points)`, `quick::professional_line_chart(&points)`, `quick::embedded_line_chart(&points)`, `quick::bar_chart(&points)` | the same function without the argument |

  `data` is a `StaticDataSeries`, for example `data_points![(0.0, 10.0), (1.0, 20.0)]`
  or `StaticDataSeries::from_tuples(&points)?`, which returns an error when the
  points do not fit.

## 6. The chart submodules are private

The modules `chart::{line, bar, pie, scatter, gauge, stacked, custom, curve}`
are now private. Every item is at `embedded_charts::chart::<Name>`, under the
same name.

Before:

```rust,ignore
use embedded_charts::chart::bar::{BarChart, BarWidth};
```

After:

```rust
use embedded_charts::chart::{BarChart, BarWidth};
```

## 7. Behaviour changes

These calls compile as before. They fail or give another result. The table is
not complete: most fixes that only change pixels are left out, and so are some
that change a returned value or an order. They are in
[CHANGELOG.md](CHANGELOG.md) and in the entries of newer commit messages.
"Before" is what 0.4.0 does. Both sides of every row were measured: a program
ran the same calls with 0.4.0 from crates.io and with this version, and
`tests/migration_behaviour.rs` checks what each row says happens now.

Many charts look different from 0.4.0. If your tests compare pictures, make the
reference pictures again.

| What you do | What happens now | What to do |
|---|---|---|
| Ask `SimpleDashboard::get_all_viewports` or `DashboardLayout::calculate_viewports` for more panels than the grid has cells | `Err(ChartError::InvalidConfiguration)`. Before, you got only as many rectangles as the grid has cells, or `ChartError::MemoryFull` if the result could not hold even those | Use a larger grid or ask for fewer panels |
| Call `calculate_bounds`, or `bounds()` on a series, when every point has a NaN coordinate | `Err(DataError::InsufficientData)`. Before, `Ok` with NaN bounds. Points with a NaN coordinate are now skipped as a whole, so their other coordinate no longer counts and bounds can shrink | Handle the error as for empty data |
| Draw a `LineChart` or `CurveChart` with data in which no point is finite | `Err(ChartError::DataError(DataError::InsufficientData))`, and nothing is drawn, not even the background. Before, `Ok`. A `BarChart` still returns `Ok`: it draws no bar for a NaN or infinite `y`, and it does not use `x` | Handle the error as for empty data |
| Draw a `ScatterChart` with data in which every point has a NaN coordinate | The same error, and nothing is drawn. Before, `Ok`. If the values are infinite instead, the result is still `Ok`, with only the background; before, it had markers in the wrong place | Handle the error as for empty data |
| Draw a `LineChart`, `CurveChart` or `ScatterChart` with a NaN or infinite value among finite ones | The point is left out and does not count for the automatic range. A line has a gap there: no marker, no line to its neighbours and no fill. In a curve the gap can be wider. Before, a line ran to the edge of the plot and the fill went across, and an infinite value flattened all others | Remove such points first if you want a line without a gap |
| Call `validate_point` with a NaN coordinate | `Err(DataError::InvalidDataPoint)`. Before, `Ok` | Remove or replace such points |
| Call `DataBounds::new` with a NaN limit | `Err(DataError::InvalidDataPoint)`, as for reversed limits. Before, `Ok`. Infinite limits are still accepted | Give numbers as limits, or handle the error |
| Call `LinearAxisBuilder::build` or `CustomAxisBuilder::build` with a NaN or infinite limit | `Err(ChartError::InvalidConfiguration)`, as for an empty range. Before, `Ok` | Give two finite limits |
| Build a gauge with `value_range` where both ends are equal, one is NaN or infinite, or `max - min` overflows `f32` | `Err(ChartError::InvalidConfiguration)`. Before, `Ok` | Give two different finite values |
| Call `LinearScale::new`, `LogarithmicScale::new` or `AxisScale::new` with a limit or a logarithm base that is NaN or infinite | `Err(ChartError::InvalidRange)` for a limit, `Err(ChartError::InvalidConfiguration)` for a base. Before, `Ok` for most of them, and the scale gave wrong or NaN positions. `LogarithmicScale::base10` and `natural` and `CustomScale::get_ticks` also refuse such limits | Give finite values, or handle the errors |
| Call `StackedData::calculate_cumulative` with a NaN or infinite value, or with values whose sum overflows | `Err(ChartError::DataError(DataError::InvalidDataPoint))`. Before, `Ok` with values that were not finite | Remove or replace such values first |
| Draw a `PieChart` with an `f32::INFINITY` value and no finite value above zero | `Err(ChartError::InsufficientData)`. Before, `Ok`, and one colour filled the whole pie (default features). NaN and infinite values are now skipped like negative ones | Handle the error as for a pie of zeros |
| Draw a `BarChart` or `AnimatedBarChart` | Bars start at zero, so their length is proportional to the value, and negative bars go down from the zero line. Before, they started at the smallest value of the data | To show small differences, subtract a base value from the data |
| Use `BarWidth::Percentage` | The share is of each bar's slot, not of the whole chart. Bar positions change, and with two or more bars also their width | Choose the share of one slot, for example `Percentage(0.8)` |
| Use `StackedBarWidth::Auto` with two or more bars and a spacing above 0 (the default is 5) | The spacing is taken off the width before it is shared out, so bars are narrower, but at least 1 px wide | Nothing. For the old width, set `StackedBarWidth::Fixed` |
| Call `donut_percentage` (or `balanced_donut`, `thin_donut`, `thick_donut`) before `radius` | The percentage applies to the final radius, so the call order does not matter. Between `donut` and these, the last call still wins | For a fixed hole size, use `donut(pixels)` |
| Read a ring buffer that has wrapped with `pop`, `peek`, `peek_newest`, `recent`, `moving_average` or `rate_of_change` | They use time order, oldest to newest. `iter`, `find`, `for_each` and `downsample*` still use storage order, which a `pop` after a wrap puts into time order | Use `iter_chronological` where you need time order |
| Read `bounds()` of a ring buffer filled with `push_point` after points were overwritten or popped | The bounds shrink when a lowest or highest point leaves. Before, they kept it | Keep your own minimum and maximum if you need all values ever pushed |
| Count ring-buffer events or `stats` | With events enabled, `DataAdded` is sent for every stored point and `DataOverwritten` for every replaced one. A push refused by `OverflowMode::Reject` no longer counts in `total_writes` | Check counters in your event handler and statistics |
| Handle the ring-buffer event `BufferFull`, or read `overflow_count` in `OverflowMode::Callback` | `BufferFull` is sent once, by the push that fills the buffer. Before, later pushes that overwrote a point sent it too. `overflow_count` counts the overwritten points; before, it stayed 0 in this mode | Count lost points with `DataOverwritten` or `overflow_count`. Ask `is_full()` whether the buffer is full |
| Call `rate_of_change` | Very close `x` values now give a value instead of `None`. A result that is not finite gives `None` | Handle `None` |
| Call `moving_average` on a ring buffer | Finite values give a finite average between the smallest and the largest one: five points at `x = 16777215.0` give that value, and two at 3e38 give 3e38. Before, 16777214.0 and infinity. The last digits of other averages can differ | Update expected values |
| Push into a `UnifiedStreamingBuffer` or `StreamingDataSource` that is more than 80 % full, with the default `StreamingConfig` (`animations`) | The point is stored; a full buffer drops its oldest point. Before, the push failed with `DataError::BufferFull` | For the old limit of a buffer, use `StreamingConfig::new().with_memory_threshold(80.0)`. `StreamingDataSource` has no such setting |
| Read `StreamingMetrics::dropped_points` (`animations`) | It counts refused and overwritten points. Before, always 0 | Check limits and alarms that use it |
| Read `avg_latency_us` or `avg_update_latency_us` of the streaming metrics (`animations`) | Always 0. Before, an invented 1000 | Measure the time yourself |
| Read `PipelineMetrics::total_processed` (`animations`) | The number of points that the sources had accepted at the last `update`, if monitoring is on. Before, 0 | Nothing |
| Call `downsample_uniform` with `preserve_endpoints` (the default) | It keeps the first and the last point. 10 points cut to 5 give the points 0, 2, 5, 7, 9. Before, they gave 0, 2, 4, 6, 8 | For the old choice, use `with_preserve_endpoints(false)` |
| Call `downsample_lttb` | It can keep other points. With `max_points` 0 the result is empty; before, it held one point | Update expected values |
| Call `aggregate` with `Median` on groups of more than 32 points, or with `Median`, `Max`, `Min` or `MinMax` on data with NaN values | The median is that of the whole group, not of its first 32 points, and does not depend on where a NaN stands. `Max`, `Min` and `MinMax` skip NaN values. Before, a NaN could give NaN or a wrong value | Update expected values |
| Call `FloatBounds::nice_bounds` | Each end is rounded outwards to a round step: 13..20 stays 13..20, and 0..97 gives 0..100. Before, they gave 11.5..21.5 and -1.5..98.5 | For space around the data, add it yourself |
| Call `Point2D::distance_to` with the default features or the `libm-math` backend | The straight distance: (0, 0) to (3, 4) gives 5. Before, 5.125 with the default features, and `dx + dy`, which is 7, with `libm-math`. The other backends still give `dx + dy` | Check limits that you compare it with |
| Call `i32::from_number` with a negative fraction and the `fixed-point` backend | It rounds towards zero, as with the other backends: -1.5 gives -1. Before, -2 | Round down before the conversion if you need that |
| Call `ChartAnimator::value_at` with a progress above 100 | You get the value at 100. Before, `Linear` went past the target, and `EaseOut` at 200 was back at the start | Work out an overshoot yourself |
| Read `TimeBasedProgress` percentages (`animations`) | Rounded down exactly: 53 of 100 ms gives 53. Before, 52 | Nothing |
| Call `AnimationFrameRenderer::update` (`animations`) | It returns `true` at the frame rate that you set, at most twice in a row after a stall, and it loses no time when the millisecond clock wraps. Before, 60 fps ran at 62.5 and 30 fps at 30.3, and after a stall it returned `true` until it had caught up | Do not count frames to measure time |
| Set a series label over 32 bytes with `set_label` or `with_label` | The label is cut to at most 32 bytes, at a character boundary. Before, it was ignored | Use a shorter label if the cut text is not enough |
| Call `StackedData::add_layer` with a label over 32 bytes | It still returns an error, and now adds no layer. Before, it returned the error but left the layer behind, without its label and colour | Use a shorter label |
| Set a chart title over 64 bytes with `with_title` | The title is cut to at most 64 bytes, at a character boundary. A pie shows it and moves down to make room. Before, the title was not set | Use a shorter title. On a pie, one character takes 6 px |
| Call `Viewport::visible_data_bounds` with a zoom, an offset or a zero-size area | The result is the part of the data in view. It has size zero if nothing is in view. Before, you always got the full bounds; you still do if the public `zoom` field is NaN, infinite, zero or negative | Pass the full data bounds, and handle an empty result |
| Call `Viewport::transform_point` with a point left of or above the data bounds | The result is rounded down, not towards zero, so it can be 1 px further left or up. Without an offset, a point just outside the bounds lands on -1 instead of 0, and `is_point_visible` is false for it | Nothing |
| Ask `SimpleDashboard::get_viewport` or `GridLayout::calculate_cell_viewport` for a position outside the grid, or a span past its edge | A position outside gives a zero-size rectangle and a span is cut at the edge. Before, the rectangle reached outside the dashboard | Keep positions and spans inside the grid |
| Pass such a position or span to `GridLayout::calculate_viewports` | `Err(ChartError::InvalidConfiguration)`. Before, `Ok` if the result could hold all rectangles | Keep positions and spans inside the grid |
| Call `ChartLayout::with_legend` with a `Top` or `Bottom` legend wider than the chart area, or a `Left` or `Right` one taller than it | `Err(LayoutError::InsufficientSpace)`. Before, `Ok` if the legend fitted in the other direction | Handle the error |
| Call `ComponentPositioning::distribute_horizontal` or `distribute_vertical` with a component larger than the container across the direction of distribution | `Err(LayoutError::InsufficientSpace)`. Before, `Ok` if the components fitted along that direction | Handle the error |
| Call `ChartLayout::with_margins` after `with_title`, `with_legend`, `with_x_axis`, `with_y_axis` or another `with_margins` | The margins are taken off the area that is left, so the chart area is smaller. Before, they were taken off the total area, and the space reserved earlier was lost | Do not allow for that space twice |
| Pass `draw` of a line, bar, scatter or curve chart a config with other margins than those set in the chart | The margins of the config passed to `draw` place the chart. Before, they had no effect: line, bar and scatter charts used the margins set in the chart, and a curve had margins of 10 px, but its markers and a curve of one point used the margins set in the chart | Pass `chart.config()`, or set the margins in the config you pass |
| Draw a line, bar, scatter or curve chart whose margins leave no plot area | `Ok`, and only the background is drawn. Before, a few pixels of the line, bars, markers or axes were still drawn, and a curve was drawn in full | Reduce the margins or enlarge the viewport |
| Draw a `LineChart` or `CurveChart` with an axis and data outside the range of that axis | The line, its fill and its markers are cut at the plot area. Before, a line ran over the margins and labels, and a debug build could panic for values far outside; a curve ignored the range of the axis | Widen the range of the axis to see the points |
| Draw a `LineChart` with axis labels, markers or a wide line that reach over the edge of its viewport | They are cut at the edge of the viewport. Before, they were drawn outside it, over whatever lay there | Give the chart margins with room for the labels |
| Draw a `LineChart`, `CurveChart` or `AnimatedStackedLineChart` with a single point and no markers | The point is a dot as wide as the line, one for each layer of a stacked chart. Before, only the background was drawn | Check that the series has two points if you do not want the dot |
| Draw a `LineChart` with `anti_alias(..)` and also `smooth(true)` or `fill_area(..)` | The smoothed line is curved; before, only the area fill was. The edge of a line on its fill is blended with the colour of the fill; before, a pale seam lay between them | Leave out `smooth` for straight segments |
| Draw a `LineChart` with the `fixed-point` or `integer-math` backend and values that the backend cannot hold | The values are in the right place, for example 40000 with `fixed-point`, or steps below 0.001 with `integer-math`. Before, the chart panicked, or the line was flat or in the wrong place | Remove any scaling of the data that you added only for this |
| Draw a `CurveChart` that has an axis or a grid, with two or more points | The axis and the grid are drawn. Before, they were missing unless the data had one point | Nothing. Build the chart without them for the old picture |
| Draw a `CurveChart` with the default `CubicSpline` | The curve has another shape. Points on a straight line now give a straight line | For straight parts between the points, use `interpolation_type(InterpolationType::Linear)` |
| Draw a `CurveChart` with `closed(true)`, with `CatmullRom` and a `tension` other than 0.5, or with markers other than circles | These settings have an effect. Before, they were ignored | Remove the setting for the old curve |
| Draw a `ScatterChart` with `Dashed` or `Dotted` connections, or with `PointShape::Star` | You get dashes, dots and stars. Before, solid lines and circles | Use `LinePattern::Solid` or `PointShape::Circle` for the old picture |
| Draw a `ScatterChart` with values outside the range of its axes | Those markers are left out. Before, they were drawn on the edge of the plot | Widen the range of the axis |
| Draw a `ScatterChart` with an axis that runs from a higher value to a lower one, such as 10 to 0 | The markers and connection lines are mirrored: 10 is at the left or bottom. Before, they were all in the middle of the plot on that axis. As before, such a `LinearAxis` draws no ticks | For the usual direction, give the lower value first |
| Draw a `ScatterChart` with `ColorMappingStrategy::DistanceBased` | The last colour goes to the point farthest from the origin, whatever its signs. Before, distances were measured against the corner of the largest x and the largest y, so with data at or below zero, near and far points could share a colour. A point near a colour boundary can also get the neighbouring colour | Check the colours and the legend that explains them |
| Draw a `ScatterChart` with `CollisionStrategy::Offset` | A moved point stays in the plot area: where a move right or down would leave it, the point moves left or up, or else onto the edge. Before, it could be drawn outside the plot | Nothing |
| Draw a `PieChart` without `anti_alias` in which only one value is above zero | The whole disc, or the ring of a donut, has the colour of that value. Before, only a line 1 px wide from the centre to the rim was drawn | Remove any workaround, such as a second small value or a circle that you drew yourself |
| Draw a `PieChart` without `anti_alias` and with a radius that fits | The disc has the full radius: `radius(100)` is 201 px wide. Before, 193 px with the default features. With `anti_alias` it was full already | Use a smaller radius if something stands close to the pie |
| Draw a `PieChart` with a radius that does not fit the viewport | It is drawn with the largest radius that fits. Half the width or height does not fit: `radius(32)` in 64x64 pixels is drawn with 31. With a title, the pie has 30 rows less. `radius()` still returns the value you set | For a larger pie, use a viewport of at least `2 * radius + 1` pixels each way |
| Draw a `PieChart` with a title in a viewport of fewer than 18 rows | The title is not drawn. Before, it was | Use a higher viewport |
| Draw a `PieChart` with a title and a black background in the config passed to `draw` | The title is white. Before, it was black, so it could not be seen | Nothing. On another dark background the title is still black: draw it yourself with `embedded_graphics::text::Text` |
| Draw a donut with a background in the config passed to `draw` | The hole has that colour. Before, it had the background colour set on the chart, or white | Pass the colour of the hole as the background |
| Draw a stacked chart with a background in the config passed to `draw` | The viewport is filled with it. Before, it was ignored | Set `background_color` to `None` to keep what is on the display |
| Draw a stacked chart with negative, NaN or infinite values | The scale reaches up to the highest running total, so nothing is drawn above the plot. NaN and infinite values count as 0. Before, bars could reach past the plot, and an infinite value left the chart empty | Remove or replace such values if 0 is misleading |
| Draw an `AnimatedStackedLineChart` | The fill ends at the zero line and reaches the right edge of the plot. Before, it went one row below the plot and left out the last column | Make reference pictures again |
| Draw a `LinearAxis` with a range such as 0..1, -45..45 or 13..97, or with values above 2^31 | It has at least two ticks, and labels with the decimals they need: 0..1 gives "0.0", "0.5" and "1.0". Before, each of these three ranges had a single tick, with the label "0" on 0..1. Above 2^31, every `f32` label was "2147483647" | Check that the margins leave room for the labels |
| Draw a `LinearAxis` with minor ticks on `i32` values, or with values above about 16 million | Minor ticks are not repeated: 0..8 with `with_minor_ticks(4)` has 1, 3, 5 and 7. Before, 0, 1, 1, 2, 2, 3, 3 and so on. Large ticks are exact multiples of the step: 1700001000 instead of 1700001024. An `i32` axis over its whole range no longer panics in debug builds | Nothing |
| Call `AxisValue::format` on an `f32` | 42.7 gives "42.7", and 3e9 gives "3e9". Before, "42" and "2147483647" | Round the value first if you want a whole number |
| Call `f32::nice_step` of `AxisValue` with a value below 1 or above 1e10 | 0.03 gives 0.05, and 1e17 gives 1e17. Before, 5 and 1 | Remove any scaling that you added only for this |
| Set a label colour in `AxisStyle` | `LinearAxis` uses it. Before, labels were always black | Check the colour against the background |
| Set the label `alignment` of an axis style to `TextAlignment::Start` or `End` | A label begins at its position with `Start` and ends there with `End`, on all four axes. Before, the setting was ignored and every label was centred, as it still is with `Center`, the default | Leave out the setting for the old picture, or check that the chart margins leave room for the labels |
| Call `LinearAxis::inverse_transform` on a plot one pixel wide or high, or on an `i32` axis with values above 2^24 | One pixel gives the lower limit. Before, an `f32` axis gave NaN or an infinite value there, and an `i32` axis 0 or an end of the `i32` range (default features). Large `i32` values are read to the nearest whole number: on 1700000000..1700000060 with 61 pixels, each pixel has its own value. Before, every pixel read 1700000000 | Update expected values. To detect a plot of one pixel, check the size of the viewport |
| Call `get_ticks` of a logarithmic scale | The ticks are spread over the whole range: a base-10 scale gives 1, 10, 100 and 1000 for 1..1000. Ticks at 2 to 9 times a power are added only if all of them fit. Before, the 16 places were filled from the bottom, and the last tick was 70 | Nothing |
| Call `LogTickGenerator::generate_ticks` with more powers in the range than `max_ticks` | You get evenly spread powers: 1..1e20 with 5 gives 1, 1e5, 1e10, 1e15 and 1e20. Before, the lowest ones, 1 to 10000. The labels of powers below 0.1 are right; before, 0.001 had the label "0.1" | Raise `max_ticks` to get every power |
| Call `LogTickGenerator::generate_ticks` after `with_minor_ticks` | Unlabelled minor ticks are added at the whole multiples of each power, up to `max_ticks` and never more than 32: base 10 gives 28 ticks on 1..1000. Before, you got only the 4 powers. Base 2 and bases above 32 have no minor ticks, nor do ranges in which some powers are left out | For the powers only, leave out `with_minor_ticks` |
| Call `format_value` of a `LinearScale`, or of a base-10 `LogarithmicScale` just below 1 | Values of a narrow scale have the decimals that tell ticks apart: on 2..3, 2.5 gives "2.5". Before, "2". 1150 on 0..5000 gives "1.2k"; before, "1.1k". On the logarithmic scale, 0.99 gives "10^0"; before, "10^-0" | Leave room for longer labels |
| Set `ScaleConfig::include_zero` for a `LinearScale` | The limits are widened to zero: 2..9 starts at 0. Before, the setting was ignored | Set it to `false` for the old scale |
| Draw a grid along the ticks of an axis, with `GridSystem::draw_with_axes` or a `TickBasedGrid` | Every tick has a line. Before, `draw_with_axes` stopped after 10 ticks and `TickBasedGrid` after 16, so lines at the right or the top were missing | Leave out the minor ticks if the grid is too dense |
| Set a style or the visibility of a grid with `GridBuilder::style`, `minimal`, `major_grid` or `visibility`, or with `TickBasedGridBuilder::visible(false)` | The setting has an effect, in `GridSystem::draw_with_axes` too. Before, grids were drawn in their default style and were always visible | Remove the setting for the old grid |
| Draw a grid made with `GridBuilder::dashed()` | The lines are dashed and a lighter grey. Before, they were solid | Leave out `dashed()` for the old grid |
| Draw `grid::builder::presets::horizontal_only_grid()` or `vertical_only_grid()` with `GridSystem::draw_with_axes` and both axes | Only horizontal, or only vertical, lines are drawn. Before, both directions were | For both directions, use `presets::professional_grid()` |
| Draw a legend with `professional_style()`, or with a text colour or background border of your own | Labels have `style.text.color` and the border is drawn. Before, labels were always black and there was no border. `professional_style()` gives dark gray labels and a 1 px gray border | For the old colours, call `set_style(LegendStyle::professional().with_text(TextStyle::professional().with_color(Rgb565::BLACK)).with_background(BackgroundStyle::professional().with_border_color(None)))` on the legend |
| Draw a legend with `professional_style()`, `compact_style()`, `minimal_style()` or spacing of your own | Labels start at `symbol_width + symbol_text_gap`: 36, 22 and 16 px. Before, always 25 px, which the default spacing (20 and 8) keeps, so labels of a horizontal compact or minimal legend ran into the next entry. `calculate_size` counts at least 6 px for each character, so compact and minimal legends are wider | Place the legend from the returned size |
| Draw a legend into a viewport smaller than `calculate_size` | Entries that do not fit in the running direction are left out. Before, they were drawn outside the viewport | Pass a viewport of at least `calculate_size` |
| Draw a legend with line markers, line patterns, borders or a `SymbolShape` other than `Circle` | They are drawn. Before, all of them but the `Square` of a `StandardLegend` were ignored | Leave out the setting for the old symbol |
| Call `calculate_size` of a vertical `DefaultLegend`, or of a `DefaultLegend` or `StandardLegend` with non-ASCII labels | The width follows the longest label, counted in characters. Before, a vertical `DefaultLegend` reserved `max_text_width` for the text, and a non-ASCII character counted as several | Place the legend from the returned size |
| Call `calculate_size` of a `CompactLegend` or `CustomLegend` | The size of the visible entries and the gaps between them, and zero without a visible entry. Before, a guess with a fixed width of 80 px or `symbol_size + 100` when vertical, also for an empty legend. Most sizes are smaller now | Place the legend from the returned size |
| Call `remove_entry` on a `CompactLegend` or `CustomLegend` | The other entries keep their order. Before, the last entry moved into the gap: removing `a` from `a, b, c, d` left `d, b, c` | Check indices that you keep |
| Call `ColorUtils::from_hex` with a sign in the digits, such as `"#+1+2+3"` | `None`. Before, `Some` | Pass `#` and six hex digits |
| Call `ColorUtils::contrasting_color` | It gives black for more colours, such as red and mid grey | Check the colours |
| Call `ColorInterpolation::gradient` with three or more colours, or with more than 256 steps | The steps are spread evenly over all colours, and with two or more steps the last one is the last colour. Before, the gradient could stop short of it | Check the colours |
| Use a built-in `Theme` other than `dark` and `cyberpunk` | Some colours changed so that they can be read on the background. `Theme::pastel` is now a dark theme: its background, text and grid changed, its other colours did not | Do not put the colours of `pastel` on a light background. For an old colour, set the field of the theme |
| Call `ChartRenderer::draw_grid` | Lines stay inside the area. Before, they ended one pixel past it. A spacing of 0 draws no lines in that direction; before, the call never returned | For a closing line at the far edge, pass an area one pixel longer |
| Draw with a `Dashed`, `Dotted` or `DashDot` line style through `ChartRenderer` | The line has gaps. Before, it was solid | Use `LineStyle::solid` for a solid line |
| Fill a rectangle, circle, triangle or diamond with a gradient or pattern through `ChartRenderer` or `PrimitiveRenderer` | It is filled. Before, `Ok` and no fill | Leave out the fill if you relied on that |
| Fill a circle, triangle or diamond that is wider or higher than about 2^20 pixels with a gradient or a pattern | `Err(RenderError::DrawingFailed)`. Before, `Ok`, and nothing was drawn | Use a solid fill or a smaller shape |
| Draw a diagonal or radial gradient with `draw_linear_gradient_rect_rgb565` or `draw_radial_gradient_rect_rgb565` | It stays inside the rectangle. Before, it could go 1 or 2 px over the right and bottom edges | Nothing |
| Draw a diamond or triangle with a stroke through `PrimitiveRenderer` | The outline is on top of a solid fill; before, the fill hid part or all of it. A diamond has only its four edges; before, it also had a vertical line through its middle | Nothing |
| Call `ClippingRenderer::clip_line` | The end point is the last pixel inside the bounds, and empty bounds give `None`. Before, it was one pixel outside, and empty bounds could give a line | Do not subtract that pixel yourself |
| Call `TextRenderer::text_size` or `draw_centered_text` with non-ASCII text or line breaks | Characters, their spacing and lines are measured. Before, bytes: "°C" in a 6 px font was 18 px wide, not 12 | Remove your own corrections |
