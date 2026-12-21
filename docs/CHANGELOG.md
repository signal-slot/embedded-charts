# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Breaking changes
- **`GridSpacing`, `LinearGrid` and `GridOrientation` left the prelude.** Import them from `embedded_charts::grid` instead: `use embedded_charts::grid::{GridOrientation, GridSpacing, LinearGrid};`.
- **Chart types have one public path: `embedded_charts::chart::<Name>`.** The per-type modules `chart::{line, bar, pie, scatter, gauge, stacked, custom, heatmap, boxplot, error_bar, curve}` are now private, so `embedded_charts::chart::line::LineChart`, `chart::bar::BarWidth`, `chart::stacked::StackedData` and the like no longer compile. Import the same name from `embedded_charts::chart` instead (for example `use embedded_charts::chart::{LineChart, BarWidth, StackedData};`) or from the prelude. No item was renamed: every name that was public under a submodule is re-exported under the same name at `chart::`. `chart::traits` is unchanged.
- **Aggregation and ring-buffer types are `#[non_exhaustive]`.** `AggregationStrategy`, `AggregationConfig`, `DownsamplingConfig`, `GroupStats`, `OverflowMode`, `RingBufferEvent`, `RingBufferConfig` and `RingBufferStats` can no longer be built with a struct literal or `..Default::default()` outside the crate, and `match`es on the enums need a wildcard arm. Build the configs with `AggregationConfig::new()`, `DownsamplingConfig::new()` or `RingBufferConfig::new()` and the `with_<field>` methods (for example `AggregationConfig::new().with_target_points(50)`); `GroupStats` and `RingBufferStats` are output-only.
- **The legend types are now `#[non_exhaustive]`, and `DefaultLegend`'s fields are private.** Structs `DefaultLegendEntry`, `LegendMargins`, `LegendStyle`, `TextStyle`, `SymbolStyle`, `BackgroundStyle`, `SpacingStyle`, `legend::types::MarkerStyle`, `CompactLegendEntry` and `CustomLayoutParams`, and enums `legend::LegendPosition`, `SymbolQuality`, `LegendOrientation`, `LegendEntryType`, `legend::types::MarkerShape` and `SymbolShape`. Outside the crate, struct literals and `..Default::default()` on those structs no longer compile, and a `match` on those enums needs a wildcard arm. Build structs with their `new()` or `Default` and the new `with_*` methods (for example `MarkerStyle::new(shape, color, size, filled)`, `DefaultLegendEntry::new(label, entry_type)`, `LegendStyle::new().with_text(..)`). `LegendAlignment`, `TextAlignment`, `Padding` and `Margins` stay plain data. `DefaultLegend` has no public fields; read them with `entries()`, `position()`, `orientation()` and `style()`, and change them with `add_entry`, `set_orientation` and `set_style`.
- **`InterpolationType` and `InterpolationConfig` are `#[non_exhaustive]`** (`embedded_charts::math::interpolation`, both in the prelude). New interpolation methods or config fields can be added without a major release. Outside the crate, `InterpolationConfig { .. }` literals (also with `..Default::default()`) no longer compile and `match` on `InterpolationType` needs a `_` arm. Build configs with `InterpolationConfig::new(InterpolationType::CatmullRom).with_subdivisions(16).with_tension(0.7).with_closed(true)` (also `with_interpolation_type`), or `InterpolationConfig::default()` and the `with_*` methods.
- **Streaming types are `#[non_exhaustive]`.** In `embedded_charts::data::streaming`, `StreamingConfig`, `StreamingMetrics`, `PipelineConfig`, `PipelineMetrics`, `SourceConfig`, `ManagerConfig`, `ChartInstanceConfig`, `ManagerMetrics` and the enums `SyncMode`, `SourceState`, `MemoryStrategy`, `MonitoringLevel`, `ChartType` can no longer be built with struct literals or `..Default::default()` outside the crate, and enum matches need a wildcard arm. Use `new()` (or `Default`) plus the new `with_*` methods on the five config structs, for example `StreamingConfig::new().with_buffer_capacity(150)`. The fields of `ChartInstance` and `SyncState` are now private; read them through `id()`, `chart_type()`, `pipeline_id()`, `config()` and `last_sync_time()`, `pending_sync_count()`, `sync_drift_us()`.
- **The prelude is narrower.** `use embedded_charts::prelude::*` now brings in the common chart API only; the items below stay public and are imported by module path. (A second step, below, narrows it further and lists what the prelude keeps.) Removed from the prelude, and where they are now:
  - `Math`, `Number`: `embedded_charts::math`; `NumericConversion`: `embedded_charts::math::NumericConversion`.
  - `BackgroundStyle`, `CompactLegend`, `CompactLegendBuilder`, `CustomLegend`, `CustomLegendBuilder`, `DefaultLegend`, `DefaultLegendEntry`, `DefaultLegendRenderer`, `LegendMargins`, `SpacingStyle`, `SymbolStyle`, `TextStyle`: `embedded_charts::legend::<Name>`.
  - `CompactLegendEntry`, `CustomLayoutParams`, `CustomLegendEntry`, `StandardLegendEntry`, `SymbolShape`: `embedded_charts::legend::types::<Name>`. The prelude-only aliases `LegendMarkerShape` and `LegendMarkerStyle` are gone; use `embedded_charts::legend::types::{MarkerShape, MarkerStyle}`.
  - `AxisConfig`, `AxisStyle`, `AxisValue`, `CustomAxisBuilder`, `CustomTickGenerator`, `LinearTickGenerator`, `TickStyle`, `AxisRenderer`, `Tick`, `TickGenerator`, `presets`: `embedded_charts::axes::<name>`.
  - `calculate_nice_range`, `calculate_nice_ranges_from_bounds`, `calculate_nice_ranges_separate_config`, `RangeCalculationConfig`: `embedded_charts::axes::range::<name>` (also `embedded_charts::axes::<name>`).
  - `CustomGrid`, `CustomGridBuilder`, `GridBuilder`, `GridContainer`, `GridLineStyle`, `GridType`, `GridVisibility`, `LinearGridBuilder`, `MajorGridStyle`, `MinorGridStyle`, `TickBasedGrid`, `TickBasedGridBuilder`, `DefaultGridRenderer`, `GridConfiguration`, `GridRenderer`, `TickAlignedGrid`: `embedded_charts::grid::<Name>`.
  - `ChartInstance`, `ChartInstanceConfig`, `ChartType`, `ErrorRecovery`, `ManagerConfig`, `ManagerMetrics`, `MemoryStrategy`, `MonitoringLevel`, `PipelineConfig`, `PipelineMetrics`, `SourceConfig`, `SourceState`, `StreamingChartManager`, `StreamingConfig`, `StreamingDataPipeline`, `StreamingDataSource`, `StreamingMetrics`, `SyncMode`, `SyncState`, `UnifiedStreamingBuffer` (feature `animations`): `embedded_charts::data::streaming::<Name>`.
  - `ChartRenderer`, `ClippingRenderer`, `EnhancedChartRenderer`, `PrimitiveRenderer`, `AnimationFrameRenderer` (feature `animations`): `embedded_charts::render::<Name>`; `TextRenderer`: `embedded_charts::render::text::TextRenderer`.
  - `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow`, `MemoryStats`: `embedded_charts::memory::<Name>`.
  - `fluent_quick`: `embedded_charts::fluent::quick`.
  - `sizes`, `string`, `vec`, `CircularBuffer`, `HeaplessConfig`, `HeaplessPool` and the macros `heapless_string!`, `heapless_vec!`: removed together with the `heapless_utils` module (see below).
- **`interaction` is out of the prelude.** `draw_highlight`, `find_nearest_point`, `DataViewport`, `HighlightStyle` and `HitResult` (feature `interaction`) are now imported from `embedded_charts::interaction::<Name>`. The heatmap, box-plot and error-bar names (chart, builder, style and data types) stay in the prelude.
- **`embedded_charts::Math` is removed from the crate root.** Import the trait from `embedded_charts::math` instead: `use embedded_charts::math::Math;`. `Number` and `NumericConversion` are unchanged at `embedded_charts::math`.
- **The prelude no longer re-exports `heapless::String` and `heapless::Vec`.** A glob import of the prelude used to replace the standard `String` and `Vec`. Use `embedded_charts::heapless::{String, Vec}`.
- **`prelude::types::StandardMemoryManager` and `prelude::types::StandardLabelStorage` are removed.** Use `embedded_charts::memory::ChartMemoryManager<4096>` and `embedded_charts::memory::LabelStorage<16, 32>`.
- **The error enums are now `#[non_exhaustive]`:** `ChartError`, `DataError`, `LayoutError` and `RenderError`. A `match` on one of them outside the crate needs a wildcard (`_ =>`) arm.
- **`ErrorContext` and `DataErrorKind` are removed, and `DataError` has unit variants only.** `DataError` is now `InvalidDataPoint`, `BufferFull` or `InsufficientData`, with no `{ context }` field, so `ChartError` and every `ChartResult` shrink from 56 bytes to 1 byte on x86-64. Write `DataError::BufferFull` where you wrote `DataError::BufferFull { .. }`, `DataError::BUFFER_FULL` or `DataError::buffer_full(..)`; the same goes for `InvalidDataPoint` and `InsufficientData`. `DataError`'s `Display` text no longer has the "during ... (hint: ...)" suffix.
- **Removed `DataError` items:** the variants `SeriesNotFound`, `IndexOutOfBounds` and `ScalingError` (never returned), the constants `SERIES_NOT_FOUND`, `INDEX_OUT_OF_BOUNDS`, `INVALID_DATA_POINT`, `SCALING_ERROR`, `BUFFER_FULL` and `INSUFFICIENT_DATA`, and the functions `simple`, `buffer_full`, `insufficient_data`, `index_out_of_bounds` and `invalid_data_point`.
- **`impl From<&str> for DataError` is removed.** It dropped the message and always gave `InvalidDataPoint`.
- **`ChartError::ConfigurationError` is removed.** The axis builders, legends and dashboard layouts that returned it now return `ChartError::InvalidConfiguration`, which meant the same.
- **`ChartError::RenderError(_)` and `ChartError::LayoutError(_)` are removed.** `From<RenderError>` still gives `ChartError::RenderingError` and `From<LayoutError>` still gives `ChartError::InvalidConfiguration`; the stacked charts, which built `ChartError::RenderError(RenderError::DrawingFailed)`, now return `ChartError::RenderingError` like every other chart. `ChartError::source()` now only returns the wrapped `DataError`.
- **`AnimationError`, `AnimationResult` and `ChartError::AnimationError(_)` are removed** (`animations` feature), together with their re-export in the prelude. Nothing returned them. `StreamingAnimator::update_with_delta` now returns `ChartResult<bool>`. `ChartError` no longer has a variant that exists only with some features.
- **Unused layout and render variants are removed:** `LayoutError::InvalidConfiguration`, `LayoutError::PositioningFailed`, `RenderError::ClippingFailed` and `RenderError::ColorConversionFailed`. None of them was returned.
- **The prelude is narrowed to the chart-user essentials** (second step). It keeps: the traits `Chart`, `ChartBuilder`, `ChartConfig`, `Margins`; every chart type with its builder, style and builder parameters (`line`, `bar`, `pie`, `scatter`, `gauge`, `stacked-charts`, `heatmap`, `box-plot`, `error-bars`), `InterpolationType`, `InterpolationConfig`, `BarWidth`; `Point2D`, `StaticDataSeries`, `MultiSeries`, `DataBounds`, `DataSeries`, `DataPoint`; `LineStyle`, `LinePattern`, `StrokeStyle`, `FillStyle`, `BorderStyle`, `ColorPalette`, `Theme`; `ChartError`, `ChartResult`; from embedded-graphics `Rgb565`, `BinaryColor`, `PixelColor`, `RgbColor`, `WebColors`, `Point`, `Size`, `DrawTarget`, `Drawable`, `Circle`, `Line`, `Rectangle`; and `data_points!`. Everything else left the prelude and stays public at its module path (this includes the grid types and the `interaction` items):
  - `StandardLegend`, `StandardLegendBuilder`, `StandardLegendRenderer`, `Legend`, `LegendBuilder`, `LegendRenderer`, `LegendEntry`, `LegendEntryType`, `LegendStyle`, `LegendOrientation`, `LegendAlignment`, `PositionCalculator`: `embedded_charts::legend::<Name>`. The prelude alias `LegendPos` is gone; use `embedded_charts::legend::LegendPosition`. Legend builders and renderers need the `LegendBuilder` / `LegendRenderer` traits in scope for `.build()` / `.render()`.
  - `LinearAxis`, `LinearAxisBuilder`, `AxisPosition`, `AxisOrientation`: `embedded_charts::axes::<Name>`; the `Axis` trait: `embedded_charts::axes::traits::Axis`.
  - `GridSystem`, `GridStyle`, the `Grid` trait: `embedded_charts::grid::<Name>`.
  - The traits `IncrementalChart`, `StylableChart`, `AxisChart`, `LegendChart`, and `AnimatedChart`, `StreamingChart` (feature `animations`): `embedded_charts::chart::traits::<Name>`.
  - `AnimatedLineChart`, `AnimatedLineChartBuilder`, `AnimatedBarChart`, `AnimatedBarChartBuilder` (features `line`/`bar` plus `animations`): `embedded_charts::chart::<Name>`.
  - `ChartAnimator`, `EasingFunction`, `Interpolatable`, `MultiStateAnimator`, `Progress`, `StreamingAnimator`, `TimeBasedProgress` (feature `animations`): `embedded_charts::animation::<Name>`.
  - `TimeProvider`, `ManualTimeProvider`, `MonotonicTimeProvider`, `Milliseconds`, `Microseconds`, `StdTimeProvider` (feature `std`): `embedded_charts::time::<Name>`.
  - `calculate_bounds`, `calculate_multi_series_bounds`, `FloatBounds`, `IntBounds`, `IntPoint`, `TimestampedPoint`, `SlidingWindowSeries` (feature `animations`): `embedded_charts::data::<name>`.
  - `ColorInterpolation`, `ColorUtils`, `FillPattern`, `LineCap`, `LineJoin`, `rgb565_palettes` (feature `color-support`): `embedded_charts::style::<name>`.
  - `ChartLayout`, `ComponentPositioning`, `Viewport`: `embedded_charts::layout::<Name>`.
  - `DataError`, `DataResult`, `LayoutError`, `LayoutResult`, `RenderError`, `RenderResult`: `embedded_charts::error::<Name>`. `?` still converts them into `ChartError`.
  - `FluentChart`, `ChartPreset`: `embedded_charts::fluent::{Chart, ChartPreset}`.
  - `chart_config!`: `embedded_charts::chart_config!` (crate root).
  - The `embedded_graphics::prelude::*` glob is no longer re-exported. Code that calls `.into_styled(..)`, `.bounding_box()` or `.size()`, or names `Pixel`, `Primitive`, `Dimensions` or `OriginDimensions`, adds `use embedded_graphics::prelude::*;`.
- **`prelude::types`, `prelude::constants` and `prelude::quick` are removed.** They had no users. Write the generic types out (`LineChart<Rgb565>`, `StaticDataSeries<Point2D, 256>`, `ColorPalette<Rgb565, 8>`), use `Margins::all(10)` / `Margins::all(5)` and `Size::new(..)` for the constants, `LineChart::builder()` / `CurveChart::builder()` for the chart functions, `Theme::light()` etc. for the themes and `embedded_charts::style::rgb565_palettes::*_palette()` for the colour palettes.
- **Internal helpers are no longer part of the public API** (crate root):
  - **`heapless_utils` is removed**, with everything in it (`sizes`, `string`, `vec`, `CircularBuffer`, `HeaplessConfig`, `HeaplessPool`) and its two `#[macro_export]` macros `heapless_string!` and `heapless_vec!`. Nothing in the crate used it. Use `heapless::{String, Vec}` (also `embedded_charts::heapless`) directly: `heapless::String::try_from("..")`, `heapless::Vec::from_slice(&[..])`.
  - **`memory` is `#[doc(hidden)]`.** Its pools and managers (`ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow`, `MemoryStats`, `memory::pool::*`) are internal and not covered by semver; the path still compiles but may change in any release. `MemoryStats`, which `UnifiedStreamingBuffer::memory_stats()` returns, has a documented path: `embedded_charts::data::streaming::MemoryStats` (also `embedded_charts::data::MemoryStats`; feature `animations`).
  - **`embedded_charts::Number` is removed.** Use `embedded_charts::math::Number`.
  - **`config::system_category()` is removed.** Its labels ("minimal", "balanced", ...) were defined nowhere else; use `config::math_backend()`.
- **`StaticDataSeries::iter()` is now an inherent method returning `core::iter::Copied<core::slice::Iter<'_, T>>`** instead of the `DataSeries::iter` result `StaticDataSeriesIter<T, N>` (which owned a copy of the series). Code breaks only if it names the returned type or keeps the iterator after the series is dropped; code that imported `DataSeries` only to call `.iter()` gets an unused-import warning. `SlidingWindowSeries::iter()` is added. Inside generic `D: DataSeries` code `iter()` still copies.
- **`data::streaming::ErrorRecovery` is now `#[non_exhaustive]`.** A `match` on it outside the crate needs a wildcard arm.
- **The axes config types are now `#[non_exhaustive]`:** `AxisConfig`, `RangeCalculationConfig`, `ScaleConfig`, `AxisStyle`, `TickStyle`, `LabelStyle` (structs) and `AxisScaleType`, `AxisScale` (enums). Outside the crate, struct literals and `..Default::default()` no longer compile (E0639) and a `match` on the enums needs a wildcard arm. Build structs with `AxisConfig::new(..)` plus `with_show_line/ticks/labels/grid`, `RangeCalculationConfig::new()` plus `with_target_tick_count/zero_threshold/negative_margin/far_from_zero_margin`, `ScaleConfig::new(min, max)` plus `with_include_zero/with_nice_bounds`, and the existing `AxisStyle`, `TickStyle` (new `with_line`) and `LabelStyle` `with_*` builders.
- **`memory::MemoryStats`, `memory::pool::PoolSize`, `PoolStats` and `MemoryUsage` are now `#[non_exhaustive]`.** Outside the crate a `match` on `PoolSize` needs a wildcard arm, and `MemoryStats`, `PoolStats` and `MemoryUsage` can no longer be built with a struct literal or destructured without `..`; read their public fields as before, and use `MemoryStats::new(total)` to create one. (`memory` is `#[doc(hidden)]`; `PoolStats` and `MemoryUsage` have no constructor because only `MemoryPoolManager` returns them.)
- **`animation::EasingFunction` is now `#[non_exhaustive]`.** A `match` on it outside the crate needs a wildcard arm. The other public types in `animation` have private fields and are unchanged.
- **The grid types are now `#[non_exhaustive]`, and `GridSystem`'s fields are private.** Structs `grid::GridStyle`, `MajorGridStyle`, `MinorGridStyle`, `GridLineStyle` and `GridVisibility`, and enums `GridContainer`, `GridSpacing` and `GridType`. Outside the crate, struct literals and `..Default::default()` on those structs no longer compile (E0639), and a `match` on those enums needs a wildcard arm. Build the structs with their constructors and `with_*` methods: `GridStyle::new()` or `GridStyle::from_parts(major, minor)` plus `with_major`, `with_minor`, `with_visibility`, `with_opacity`; `MajorGridStyle::new(line_style)` / `MinorGridStyle::new(line_style)` plus `with_line`, `with_enabled`, `with_spacing` (and `with_subdivisions`); `GridLineStyle::new(line_style)` plus `with_line_style`, `with_anti_alias`, `with_opacity`; `GridVisibility::new(horizontal, vertical, major, minor)` plus `with_horizontal`, `with_vertical`, `with_major`, `with_minor`. `GridSystem` has no public fields: read them with `horizontal_grid()`, `vertical_grid()`, `style()` and `is_enabled()`, and change them with `set_horizontal_grid`, `set_vertical_grid`, `set_style` and `set_enabled`. `GridOrientation` stays exhaustive.
- **The dashboard types are now `#[non_exhaustive]`:** `dashboard::GridPosition` and `dashboard::GridLayout` (structs) and `dashboard::DashboardLayout` and `dashboard::LayoutPreset` (enums). Outside the crate, struct literals like `GridPosition { row, col, row_span, col_span }` or `GridLayout { rows, cols }` (also with `..Default::default()`) no longer compile (E0639), and a `match` on those enums needs a wildcard arm. The fields stay readable and writable. Build them as before with `GridPosition::new(row, col)`, `GridPosition::with_span(row, col, row_span, col_span)`, `GridLayout::new(rows, cols)` or `GridLayout::default()`; the enums are constructed by naming a variant, as before. `SimpleDashboard` (private fields) and `MAX_DASHBOARD_CHARTS` are unchanged.
- **`fluent::ChartPreset`, `layout::LegendPosition`, `layout::ChartLayout` and `layout::Viewport` are now `#[non_exhaustive]`.** Outside the crate a `match` on `ChartPreset` or `layout::LegendPosition` needs a wildcard arm, and `ChartLayout` and `Viewport` can no longer be built with a struct literal or destructured without `..`. Create them with `ChartLayout::new(area)` plus `with_margins`/`with_title`/`with_legend`/`with_x_axis`/`with_y_axis`, and `Viewport::new(area)` plus `with_zoom`/`with_offset`; their public fields stay readable and writable. `fluent::Chart` and `layout::ComponentPositioning` (fieldless namespaces) and the private-field builders `FluentLineChartBuilder` and `FluentBarChartBuilder` are unchanged.
- **The `style` module's public types are now `#[non_exhaustive]`.** Enums `LinePattern`, `FillPattern`, `GradientDirection` and `PatternType` need a wildcard arm in an outside `match`. Structs `LineStyle`, `BorderStyle`, `StrokeStyle`, `Theme`, `PatternFill` and `FontConfig` can no longer be built with a struct literal or `..Default::default()` outside the crate (E0639). Use `LineStyle::solid/dashed/dotted(color)` with `.width()/.color()/.pattern()/.cap()/.join()`, `BorderStyle::new(line)` / `rounded(line, radius)` with `.radius()/.visible()`, `StrokeStyle::new(color, width)` (or `From<LineStyle>`), `PatternFill::new(fg, bg, pattern)`, `FontConfig::new(color, size)` or `FontConfig::default()`, and the new `Theme::new(background, primary, secondary, text, grid)` with `.with_accent()/.with_success()/.with_warning()/.with_error()`, or a preset such as `Theme::light()`. Fields stay public to read and assign on an existing value. `LineCap`, `LineJoin`, `FillStyle` and `GradientStop` are unchanged.

### Added
- `scripts/stack_usage.sh` prints each scenario's ok status and checks line32/bar6/pie5 against their 0.4.0 stack and FNV references
- **`core::error::Error` for the error types:** `ChartError`, `DataError`, `LayoutError` and `RenderError` implement `core::error::Error` in every feature set, not only with `std` (`std::error::Error` is the same trait). `ChartError::source()` still returns the wrapped `DataError`. Not a breaking change.
- **Robustness test harness:** `proptest` as a dev-dependency, `tests/robustness_support/` (an in-memory `RecordingTarget` and adversarial strategies for floats, points, series and viewports), `tests/robustness_smoke.rs`, and `scripts/robustness_matrix.sh` to run the `tests/robustness_*.rs` property tests under default features, `--all-features` and each math backend.
- **In-place animation interpolation:** `Interpolatable::interpolate_into` (a provided method, so existing implementors still compile), `ChartAnimator::value_into` and `MultiStateAnimator::value_into` interpolate `heapless::Vec<f32, N>`, `StaticDataSeries<Point2D, 256>` and `StackedData` into a caller-owned value without whole-series stack copies.
- Prelude contents are pinned by `tests/prelude_api.rs` and by `compile_fail` doctests in `src/prelude.rs`.
- **Link-time size script and README table:** `scripts/board_sizes.sh` reports flash and static RAM of each `examples/boards` crate from the linked ELF; the README publishes the table, labelled as link-time sizes and not on-board measurements.
- **Board examples** under `examples/boards/` (`stm32f4-ssd1306`, `rp2040-st7789`): standalone no-allocator crates that draw line, bar and pie charts, plus a `Board Examples` CI job that builds each one for its target. They are not run on a board by CI.
- **Real-board crates** under `hardware/`: `frdm-mcxa153` measures cycles, stack use and a frame checksum on an NXP FRDM-MCXA153 (Cortex-M33, 24 KiB RAM) and reports them over RTT; `m5stack-core-basic` draws line, bar and pie charts on an M5Stack Core Basic (ESP32, ILI9342C) without a frame buffer. See `hardware/README.md` for the first measurements.

- **Heatmap chart** (opt-in `heatmap` feature): a grid of cells coloured through a `ColorRamp`. Builds without an allocator.
- **Box plot chart** (opt-in `box-plot` feature): min, quartiles, median and max per category. Builds without an allocator.
- **Error bars** (opt-in `error-bars` feature): a standalone `ErrorBarRenderer` drawing value±error whiskers that line and scatter users can overlay. Builds without an allocator.
- **Viewport zoom/pan and nearest-point hit testing** (opt-in `interaction` feature): `DataViewport`, `find_nearest_point` and `draw_highlight`, independent of the input device. Builds without an allocator.
- **Camera check of the M5Stack Core Basic screen:** `hardware/camera-check/render` renders the frames the `hardware/m5stack-core-basic` image draws to 320x240 PNG reference images, and `hardware/camera-check/compare` finds the screen in a camera still, straightens it and prints a coarse `CAMCHECK` verdict against a reference; see `hardware/CAMERA.md` and `hardware/camera-check/README.md`. These are host tools outside the library and add no dependency to the published crate.
- **Board commands instead of reflashing:** the real-board measurement crates under `hardware/` (FRDM-MCXA153 and M5Stack Core Basic) now take commands at run time (RTT down channel, or serial at 115200), so one flash serves many measurements. They print fixed `RUN`/`END` lines with a frame checksum; a host reference example prints the expected lines, and `hardware/run.sh` attaches the USB/IP adapter, flashes only when the image changed, and checks a run against the reference. These crates are not part of the published library and the library API is unchanged.
- **FRDM-MCXA153 shield output and a second screen in the camera check:** `hardware/frdm-mcxa153` has an optional `shield` feature that shows each chart-bench frame, with a scenario label strip, on the Waveshare 2.8" ST7789 shield (`hardware/frdm-shield` holds the layout); `hardware/camera-check` renders references for it (`--screen frdm-mcxa153`), compares it with per-screen calibration sections, finds its corners from a boot pattern (`camera-calibrate`), and loops over scenarios with `check.sh`. The exact shield calibration waits for a person to flash the board; see `hardware/camera-check/README.md`. These are hardware crates outside the published library and add no dependency to it.
- **Robustness CI workflow:** `.github/workflows/robustness.yml` runs the `tests/robustness_*.rs` property tests with `PROPTEST_CASES=1024` in release mode under default features, `--all-features` and each math backend.

### Changed
- **The crate is now `no_std` whenever `std` is off, so every math backend builds bare-metal.** `--no-default-features --features basic-charts,<backend>` (`libm-math`, `fixed-point`, `cordic-math`, `integer-math`) now builds for targets such as `thumbv6m-none-eabi` instead of failing with `can't find crate for std`. **Feature semantics did not change:** the `no_std` feature is unchanged (an alias that enables `floating-point`), and the backend precedence is unchanged (`floating-point` > `libm-math` > `fixed-point` > `cordic-math` > `integer-math`; `std` and `no_std` still enable `floating-point`). What changed is the crate attribute: leaving out `std` now implies `no_std`. Builds that relied on std being implicitly available without the `std` feature now lose the std-only items (the `Box`/`String`/`Vec` re-exports in the prelude, the `std::error::Error` impls) and must enable `std` or `alloc`. The `f32` calls that needed `std` or micromath in `axes/scale.rs`, `data/aggregation.rs` and `render/base.rs` now go through a private helper that uses micromath, libm or a core-only fallback per backend. To pick a backend for an FPU-less MCU, see the crate docs and README: `default-features = false, features = ["basic-charts", "fixed-point"]`.
- **GitHub Actions workflows `ci.yml` and `hardware.yml` moved off Node 20 actions** to `actions/checkout@v7` and `actions/cache@v6`, matching the other workflows. Jobs, feature matrices and build targets are unchanged.
- **Gradient and pattern fills draw one row (or column) per call:** pattern and radial-gradient rectangle fills use `fill_contiguous` per row, linear gradient columns and `draw_horizontal_line` use `fill_solid`, instead of one `Pixel` or 1-px `Line` draw each. Colours are unchanged. Far fewer bus transactions on SPI panels without a frame buffer.
- **Far less stack to draw a chart.** Measured with `scripts/stack_usage.sh` (QEMU `mps2-an505`, `thumbv8m.main-none-eabi`, opt-level "s", LTO, stack painting, the method of the FRDM-MCXA153 board harness, not measured on a board; see `tests/stack-usage/README.md`). Peak stack of one draw into a 128x64 one-bit frame buffer, including the 2092-byte `StaticDataSeries<Point2D, 256>` the scenario holds, before (0.4.0, commit 0fa795b) and after (measured on commit 7171b38, 2026-12-20):
  - line chart, 32 points: 17,740 B (15,648 beyond the series) -> 3,684 B (1,592 beyond);
  - bar chart, 6 bars, `BarWidth::Fixed(12)`: 18,716 B (16,624) -> 2,384 B (292);
  - pie chart, 5 slices, radius 28: 11,148 B (9,056) -> 3,360 B (1,268).

  All three are now under 4 KiB beyond the series (the board's 24 KiB MCU measured 17.7, 18.7 and 11.1 KiB before). The frame buffer contents are unchanged for line and bar (hashes `0072c9ca`, `20baa026`). This is a host measurement; the board numbers will be re-measured by a person.
- **Where the stack went:** line, bar, scatter, pie, curve and stacked charts, axes and grids, and animation interpolation no longer build screen-point, rectangle, tick-position or interpolated-point buffers (for example `Vec<Point, 512>` in the line chart, `Vec<Rectangle, 256>` in the bar chart, a 4 KiB interpolation result in `CurveChart`, 16 KiB of nested point buffers in stacked charts); they draw while iterating. `StaticDataSeries::iter()` and `bounds()` no longer copy the whole series (about 2 KiB for 256 points) on every call. The anti-aliased and smoothed paths are measured separately, see the next entries.

### Fixed
- **`Point2D::distance_to` now returns the Euclidean distance under the `libm-math` backend:** it previously returned the Manhattan distance (|dx| + |dy|), because the square root was only used under `floating-point`.
- **`AnimatedStackedLineChart` no longer overflows under the fixed-point backends when the viewport is far from the origin:** the scan-line crossing of the area fill is now rounded with integer arithmetic instead of the math backend.
- **`AnimatedStackedLineChart` no longer hangs or draws outside its viewport on negative, NaN or overflowing stacks:** the cumulative top edge is now clamped into the draw area, and a zero-sized draw area draws nothing.
- **`AnimatedStackedBarChart` no longer panics or draws outside its viewport on bad data or layout:** a negative or NaN cumulative stack, margins larger than the viewport, a viewport near `i32::MIN`/`i32::MAX`, a `Fixed` bar width or spacing of `u32::MAX` and a zero-sized draw area used to overflow `i32`/`u32` arithmetic. Segments are clamped into the draw area and bars are clipped to its right edge.
- **Anti-aliased pie: no overflow for a huge radius.** `radius(u32::MAX)` overflowed `reach * reach` in the anti-aliased fill; the products now saturate.
- **Donut: no overflow for a huge inner radius or extreme centre.** The centre hole is skipped when its radius is 0, above 8192 px, or it would leave a quarter of the `i32` range, because embedded-graphics' `Circle` overflows there.
- **Pie chart: no `i32` overflow at extreme viewports.** `PieChart::draw` added the viewport origin and half its size without saturating, so a viewport near `i32::MAX` or `i32::MIN` panicked in debug builds.
- **`aggregate` with `Median` no longer panics on NaN values.** The coordinates are sorted with a total order.
- **`aggregate` no longer overflows with a huge `min_group_size`.** The group end index saturates.
- **`aggregate` no longer divides by zero when `target_points` is 0.** The target is treated as 1.
- **`ComponentPositioning` no longer overflows:** `center_in_container`, the `align_*` functions and `distribute_horizontal`/`distribute_vertical` panicked in debug builds with components or margins near `u32::MAX` or containers at the edge of the `i32` range; the sums are now 64-bit and the positions saturate.
- **`Viewport::transform_point` and `is_point_visible` no longer overflow:** a viewport or data bounds at the edge of the `i32` range, or a large offset, panicked in debug builds; the coordinates are now computed in 64 bits and saturated.
- **`ChartLayout` and `Margins` no longer overflow on extreme areas:** margins or reserved title, legend and axis sizes near `u32::MAX`, or an area at the edge of the `i32` range, panicked in debug builds in `ChartLayout::with_*` and `Margins::apply_to`/`horizontal`/`vertical`; the offsets now saturate.
- **`GridLayout` and `SimpleDashboard` no longer panic on extreme grids:** a grid with 0 rows or columns, a spacing of up to `u32::MAX`, a position or span of up to 255 and a viewport at the edge of the `i32` range overflowed or divided by zero in `calculate_cell_viewport`; the arithmetic is now 64-bit and saturating.
- **`stacked-bars` and `stacked-lines` now each enable their stacked chart without `stacked-charts`.** The `stacked` module and its prelude re-exports were gated on the umbrella feature only, so enabling either feature alone exposed no stacked chart.
- **Curve interpolation with a NaN, infinite or out-of-range tension produced non-finite points:** `CurveInterpolator`, `InterpolationIter` and `CurveChart` now limit the tension to `0.0..=1.0` (NaN counts as `0.0`), so `set_interpolation_config` with such a value no longer overflows the fixed-point and integer-math line transform.
- **`CurveChart` markers could overflow the circle primitive in viewports far from the origin:** markers whose screen position or size exceeds a quarter of the `i32` range are skipped, and the marker position is computed with saturating arithmetic.
- **`GridBuilder::dashed()` now draws dashed grid lines.** It used to leave the output identical to a solid grid: `build()` never passed the dashed style to the horizontal and vertical grids, and `GridSystem::draw_with_axes` drew every line as a solid fill regardless of its pattern. Solid and dotted grids render exactly as before.
- **Legends with more than 8 entries failed to render:** `StandardLegendRenderer` and `DefaultLegendRenderer` laid out entries in an 8-element buffer, so rendering a `StandardLegend` of 9 to 16 entries returned `ConfigurationError` and drew nothing. Entry bounds are now computed on the fly with no buffer, so every entry is drawn; pixels for legends of 8 entries or fewer are unchanged. `LegendRenderer::calculate_layout` still returns at most 8 rectangles.
- **Gauges draw correctly under the `integer-math` backend:** the needle and arrow-head ends multiplied two x1000-scaled `Number`s and unscaled the product once, so the needle ended about 1000 times too far out and drawing panicked in embedded-graphics; the zone edges used the backend's piecewise-linear `sin`/`cos` (off by up to 0.21). Under `integer-math` the gauge now computes these directions in `f32`, and the pinned gauge frames match `libm-math` pixel for pixel. Output under the other backends is unchanged.
- **Gauge: no `i32` overflow for a huge viewport or huge margins.** `GaugeChart::draw` placed the centre with unchecked `i32` and `u32` additions, so a viewport wider or higher than `i32::MAX`, a viewport at the `i32` limits, or margins summing past `u32::MAX` panicked in debug builds. The centre is now computed in `i64` and clamped; it is unchanged for ordinary viewports.
- **Gauge: no overflow when the centre is near the `i32` limits.** The needle end was added to the centre in `i32`, and embedded-graphics' `Line` and `Circle` double their coordinates, so a viewport placed there panicked in debug builds. The needle and the hub are now left out when the centre is beyond a quarter of the `i32` range; the arcs are still drawn.
- **Gauge: no overflow for a long or wide needle.** embedded-graphics' thick line squares `2 * width * length` in `i32`, so a needle of 800 px with width 30 (radius 1000), or any longer or wider one, panicked in debug builds and drew garbage in release builds. The needle's stroke width is now limited to what its length allows (about `23170 / length - 1`; nothing is drawn beyond about 11,500 px) and its length to 16384 px. Needles of ordinary size are unchanged.
- **Gauge: no overflow when a background colour is set and the viewport reaches past `i32::MAX`.** The background was filled as the whole viewport rectangle, and embedded-graphics adds a rectangle's size to its corner in `i32`, which panicked in debug builds. Only the part of the viewport on the draw target is filled now; the pixels are the same.
- **`Math::sqrt` keeps the ×1000 scale under the `integer-math` backend:** it took a plain integer square root of the scaled value, so `Math::sqrt(4.0.to_number())` read back as 0.063 instead of 2.0 (this skewed the scatter chart's `SizeScaling::SquareRoot` point sizes). It now returns `sqrt(x * 1000)`, computed in 64 bits. The grid's dashed-line segment length, which relied on the old behaviour, squares in `f32` first and is unchanged.
- **The crate did not compile for Xtensa (ESP32) targets:** an unused `unsafe` helper in `platform::esp32` violated the crate's `#![deny(unsafe_code)]`. It is removed.
- **The fixed-point, cordic and integer backends no longer panic on out-of-range values in tick and axis computation:** tick steps, log ticks, axis labels and patterned grid lines overflowed `I16F16` or the scaled `i32` and panicked in debug builds. The backends' `sqrt`, `abs`, `ceil`, `cos`, `to_radians`, `to_degrees` and `atan2` and the `f32` conversions now saturate or reduce their input instead (a NaN converts to 0 under `fixed-point`), and the grid computes dash lengths without squaring beyond the backend's range. Results under `floating-point` are unchanged.
- **Dead-code warning in `platform::esp32`:** removed the unused crate-private `intrinsics::mac` helper (and its test), so the module builds without warnings for `xtensa-esp32-none-elf`.
- **CI now builds for `xtensa-esp32-none-elf`:** a new `xtensa-build` job builds `no_std,line,bar,pie` with the esp toolchain and `-D warnings`, so the platform modules compiled only for Xtensa cannot break again unnoticed.
- **Dead unsafe code removed from the platform modules, and they are now compiled on the host:** the `asm!` block under `cfg(target_feature = "fpu")` in `platform::arm` (a cfg value rustc never reports, so it was dead code that would also violate `#![deny(unsafe_code)]`) is gone; `arm`, `riscv` and `esp32` are declared with `cfg(any(target_arch = .., test))`, so `cargo test` and `cargo clippy --all-targets` compile them and apply `deny(unsafe_code)` and `unexpected_cfgs`, and a new `unsafe` block there fails the lint. This also fixed latent lint errors in `esp32` (a never-true `target_cpu` cfg, unused `mut`) and `riscv` (redundant casts).
- **What was built for Xtensa:** `cargo +esp build -Zbuild-std=core --target xtensa-esp32-none-elf --no-default-features --features no_std,line,bar,pie` with the esp toolchain (espup) finished with no errors and no warnings after the `prefetch` and `mac` removals (run once by hand on a machine with the esp toolchain, see commit 4076fcc). CI builds `xtensa-esp32-none-elf` (the `xtensa-build` job above), `thumbv6m-none-eabi`, `thumbv7em-none-eabihf`, `riscv32imac-unknown-none-elf` and `thumbv8m.main-none-eabi` with `no_std,line,bar,pie`. No code was run on an ESP32 by this change.
- **Axis ticks, labels and grid dashes no longer overflow under `fixed-point`, `integer-math` and `cordic-math`** (see the entry above; the saturating backends, a floor that does not depend on the backend and a decade-based nice step keep tick generation in range). Limits that remain: a tick step above about 32768 under these backends is taken as 10^4 (denser ticks than asked for, still capped at 32), and the integer backend's `sqrt` still ignores its x1000 scale.
- **Line chart no longer panics on a viewport at the `i32` limits:** `Margins::apply_to`, `horizontal` and `vertical` saturate instead of overflowing, and the line chart draws nothing for a viewport reaching beyond +-2^30 (where `embedded-graphics` line arithmetic overflows) instead of panicking.
- **Line chart no longer panics or hangs on extreme data, strokes or markers:** screen points are kept within a bounded distance of the plot area (non-finite and out-of-axis-range data), stroke widths and segments are reduced or skipped when embedded-graphics would overflow `i32` squaring them, markers are limited to 4096 px, and the area fill only walks the columns of the plot area and returns early when margins leave no plot area.
- **Line chart no longer overflows the fixed-point `Number` on a wide data range:** the normalisation subtracts in `f32` instead of `I16F16`.
- **Box plot:** stats whose quartiles are out of order (`q1` above `q3`) no longer wrap the box height and panic or draw a huge rectangle.
- **Box plot:** a viewport reaching past `i32::MAX` no longer panics with an overflow while drawing the background or boxes; rectangles are clipped before they are drawn.
- **Box plot:** viewports at extreme `i32` coordinates (near `i32::MIN` or `i32::MAX`) no longer panic with an overflow; box, cap and whisker positions use saturating arithmetic.
- **Legend symbol line no longer overflows at extreme coordinates.** `draw_symbol_line` used unchecked `i32` arithmetic and panicked in debug builds for bounds at or near `i32::MIN`/`i32::MAX`; it now clamps.
- **Legend entry symbols no longer overflow at extreme coordinates or sizes.** `render_symbol` of the standard, compact and custom entries (and `DefaultLegendEntry`) panicked in debug builds for bounds near `i32::MIN`/`i32::MAX`, bounds wider than `i32::MAX`, and huge custom symbol sizes; centring now uses clamped `i64` maths, symbols farther than 2^28 px from the origin are skipped and custom symbols are capped at 256 px.
- **Legend positioning no longer overflows.** `PositionCalculator` (`calculate_legend_rect`, `calculate_adjusted_plot_area`, `validate_legend_fit`) and `LegendMargins::horizontal`/`vertical` used unchecked `i32`/`u32` arithmetic and panicked in debug builds for huge margins, huge legend sizes or chart areas at `i32::MIN`/`i32::MAX`; they now compute in `i64` and clamp or saturate.
- **Legend size and layout no longer overflow.** `calculate_size` of the standard, compact, custom and default legends, their entry sizes, the entry layout in the legend renderers and the background fill used unchecked `u32`/`i32` arithmetic and panicked in debug builds for huge spacing, symbol size, line height, character width, or a viewport at `i32::MIN`/`i32::MAX`; they now saturate or skip the unreachable fill.
- **`RingBuffer<_, 0>::push` no longer panics.** A zero-capacity ring buffer divided by zero when pushing in `Overwrite` or `Callback` mode; it now returns `Err(DataError::BufferFull)`.
- **`RingBuffer::downsample(0)` no longer panics.** A factor of 0 divided by zero; it now returns every point, like a factor of 1.
- **`UnifiedStreamingBuffer<0>::push` no longer panics.** It indexed past the end of a zero-length window; it now returns `Err(DataError::BufferFull)`.
- **Streaming clocks no longer overflow.** `StreamingChartManager::update` and `UnifiedStreamingBuffer::push` multiplied a `u32` millisecond counter by 1000 and subtracted timestamps without wrapping, which panicked in debug builds after about 4.3 million calls; the arithmetic now wraps and the latency averages saturate.
- **`interaction`: no overflow panic in `screen_to_data` / `zoom_at_screen`.** A plot area or pixel near `i32::MIN`/`i32::MAX` overflowed the pixel offset arithmetic in debug builds; it is now computed in `i64`.
- **`interaction`: no overflow panic in `draw_highlight` / `highlight_bounds`.** A hit whose screen point lies within the marker size of `i32::MIN`/`i32::MAX` overflowed the marker coordinates in debug builds; they now saturate.
- **`BarChart` no longer panics on extreme viewports, widths or spacings.** Bar positions were accumulated in `u32`/`i32` and added to the viewport corner unchecked, and `total_spacing = spacing * (count - 1)` could overflow, which panicked in debug builds for a viewport at the `i32` limits, a `u32::MAX` bar width or spacing, or many bars; positions are now `i64`, every bar is clipped to the margin-reduced draw area, the sums saturate and an empty draw area draws nothing; the background fill is clipped to the range an `i32` coordinate can reach, because embedded-graphics computes the rectangle centre (`top_left + size / 2`) when filling and that overflowed for a viewport past `i32::MAX`. Bars with a NaN or infinite value are skipped, and an `f32::MIN..f32::MAX` data range no longer yields a NaN bar height.
- **`HeatmapChart` no longer panics on extreme gaps, margins or viewport corners:** `cell_size` overflowed `u32` on `cell_gap * (cols - 1)` and `left + right` margins, and `draw` overflowed `i32` placing cells (or filling the background) for viewports near `i32::MAX`. Sizes now saturate and cells that do not fit the `i32` plane are skipped.

- **`calculate_bounds` skips points with a NaN coordinate:** a NaN first point used to make every min/max NaN; a series of only NaN points now returns `InsufficientData`.
- **`SlidingWindowSeries::push` no longer panics with capacity 0:** it indexed an empty buffer (and took `% 0`); a zero-capacity window now ignores pushes.
- **Error bars no longer overflow for viewports or margins near the `i32`/`u32` limits** (`ErrorBarRenderer::to_screen`/`draw` and axis-aligned line rectangles): coordinates now saturate instead of panicking in debug builds.
- **Error bar whiskers and caps are clipped to the viewport when the data bounds are inverted (`min > max`) or the error is huge:** a whisker used to be drawn billions of pixels long, far outside the viewport.
- **Scatter chart: non-finite or extreme data no longer panics.** Screen offsets are clamped before the `i64` add, and the bubble size ratio is clamped to 0..1 before reaching the number backend (fixed-point overflowed).
- **Scatter and bubble charts no longer overflow on huge marker sizes.** `ScatterChart` caps the drawn marker diameter at 512 px and does the bounds check in `i64`, so a point size such as `u32::MAX` no longer panics in debug builds.
- **`Margins` arithmetic saturates.** `Margins::horizontal`, `vertical` and `apply_to` no longer overflow for huge margins or a rectangle at the edge of the `i32` range.
- **Scatter markers near the edge of the `i32` range are skipped** instead of overflowing inside embedded-graphics, and point borders are capped at 512 px.
- **Scatter chart point placement no longer overflows** when the viewport (plus margins) reaches the edge of the `i32` range; the transform is computed in `i64` and clamped to the drawing area.
- **Bubble size mapping with `min_size > max_size` no longer panics** (subtraction overflow in debug builds); the range is read swapped and the result stays within it.
- **Scatter markers more than a quarter of the `i32` range away from the origin are skipped**, because embedded-graphics doubles circle coordinates and overflowed (debug panic) for a viewport at extreme coordinates.
- **Scatter connection lines no longer overflow** the visibility check when the target bounds are at the edge of the `i32` range.
- **Scatter chart with an empty colour palette no longer panics** (`len() - 1` underflow and `index % 0`); the point colour is used instead.
- **Scatter collision detection no longer overflows** with huge point sizes, huge `min_distance` or points far apart: the check compares squared integer distances in `u64`, and the `Offset` strategy saturates.
- **Scatter connection lines with a huge stroke width or very long segments no longer overflow** inside embedded-graphics' thick-line code: the width is capped at 512 px, thinned until it fits and segments longer than 8192 px are skipped.
- **Scatter connection lines whose endpoints are next to the edge of the `i32` range are skipped** instead of overflowing in embedded-graphics' line stepping.
- **Scatter distance-based colour mapping no longer overflows under `fixed-point` and `integer-math`** for large coordinates (squares of `I16F16`/scaled `i32` values); non-finite values count as 0 and the values are scaled before squaring.
- **Scatter connection lines no longer overflow in embedded-graphics' thick-line accumulator** for long segments; the segment length limit is tightened to 8192 px.
- **The bench targets declare the features they need:** `required-features` is set on each `[[bench]]` in `Cargo.toml`, so `cargo bench` and `cargo check --benches` skip a bench instead of failing to compile it when its chart features are off, and `memory_benchmarks` needs only `line` and `bar`, so it runs without `std`.
- **`StackedData::calculate_cumulative` rejects non-finite input:** NaN, ±infinity and sums that overflow to infinity (for example `f32::MAX + f32::MAX`) now return `Err(DataError(InvalidDataPoint))` instead of `Ok` with non-finite cumulative values.
- Error bars: an unbounded `line_width` is clamped to 4096 px when drawing (the stored style is unchanged), so huge widths can no longer overflow or hang.

### Performance
- **Smoothed line: 17.1 KiB -> 4.2 KiB of stack.** `LineChart::draw_smoothed` streams the Catmull-Rom points through `InterpolationIter` instead of building a 512-point interpolated array, so its frame went from 8368 to 264 bytes and `CurveInterpolator::interpolate` and `linear_interpolation` are no longer linked into it. QEMU `mps2-an505` (`scripts/stack_usage.sh`, scenarios `smooth_line_bw` / `smooth_line_565`): 17,124 / 17,212 B -> 4,220 / 4,316 B. What is left is the harness frame (series 2092 B plus `LineChart` 1020 B) and about 1 KiB of draw calls. Pixels and draw calls are identical (248 `draw_iter` calls, 653 pixels on 128x64). The 256-point limit is now an explicit `MemoryFull` check.
- **Anti-aliased paths: fewer draw calls and less stack, same pixels.** The anti-aliased polyline is drawn as row spans, each row through the emitter that needs fewer calls: 1114 -> 425 calls in the 128x64 line, 5736 -> 2000 on 320x240 (width 2) and 3881 -> 1981 for width 1 (no per-pixel `draw_iter` left there). The anti-aliased pie and donut draw each row run with one `fill_contiguous` (315 -> 57 and 1157 -> 201 calls on pie, 343 -> 57 and 1267 -> 201 on donut) and find slice seams with an integer pre-test instead of a `Vec<Seam, 16>`; QEMU stack of `aa_pie`/`aa_donut` 4232/4256 B -> 3800/3840 B, and of the plain pie5 3672 B -> 3360 B. Anti-aliased circles and scatter markers fill rectangles (704 -> 128 calls for bordered markers, 448 -> 96 without border), and `aa_scatter` no longer pays the 2088-byte `StaticDataSeries::iter` copy: 7492/7572 B -> 3848/3936 B. The anti-aliased line stack is 3560/3640 B -> 3584/3664 B (a few temporaries more for the merged rows). Every frame hash and lit-pixel count is unchanged (FNV-1a per scenario in `tests/stack-usage/README.md`); line32 (`0072c9ca`), bar6 (`20baa026`) and pie5 (`1d158da2`) render the same, with line32 at 3684 B (was 3700), bar6 at 2232 B (was 2352; the bar clipping fix `b158abd` had raised it to 2384 B, and filling each bar with `fill_solid` instead of a fill-only `Styled<Rectangle>` removes a 144-byte frame from its call chain, with the same single `fill_solid` call per bar; see the note in `tests/stack-usage/README.md`) and pie5 at 3360 B (was 3424). Host timings (`benches/aa_smooth_draw.rs`) showed no measurable speed change, so no speed-up is claimed.
- **perf: streaming sources can be built inside the pipeline.** New `StreamingDataPipeline::add_source_with(id, config)` (and `source_mut(index)`) builds the `StreamingDataSource` in place instead of taking one by value; `with_config` of `UnifiedStreamingBuffer` and `StreamingDataSource` are `#[inline(always)]`. On QEMU Cortex-M33 the 256-point `pipeline` scenario peaks at 30208 B instead of 33416 B (-3208 B, one source copy). `StreamingDataPipeline` rustdoc now says it is large (8 inline sources) and belongs in a `static` or at a small `N`. Existing signatures and results are unchanged.
- **`ChartAnimator::value_at` and `MultiStateAnimator::value_at` clone one state instead of three:** they clone `from` once and fill that copy through `interpolate_into`, instead of cloning both states and passing them by value to `interpolate`. Results are unchanged. On the Cortex-M33 stack harness (`scripts/stack_usage_data.sh`) the peak for `ChartAnimator<StaticDataSeries<Point2D, 256>>::value_at` drops from 18888 to 12664 bytes, `ChartAnimator<heapless::Vec<f32, 256>>::value_at` from 7308 to 5260, and `MultiStateAnimator<StaticDataSeries<Point2D, 256>, 3>::value_at` from 21024 to 16912. `StaticDataSeries`' `interpolate_into` also resets its output in place instead of assigning a fresh series.
- perf: **`ManagedSlidingWindow` stores `T` instead of `Option<T>`:** the window now holds a `heapless::Vec<T, N>` plus a head index, so `size_of::<ManagedSlidingWindow<Point2D, 256>>()` drops from 3100 to 2104 bytes (8 instead of 12 bytes per point on the target). `UnifiedStreamingBuffer<256>` (3184 → ~2.1 KiB), `StreamingDataSource<256>` (3208 → ~2.2 KiB) and `StreamingAnimator<Point2D>` shrink with it, and `clear()`/`new()` no longer build a `[None; N]` array. Public API and results are unchanged.
- **perf: `RingBuffer::downsample_into` and `downsample_iter`.** They fill a caller-owned buffer or iterate without returning a capacity-sized `heapless::Vec` by value; `downsample` is now a thin wrapper with identical results (a factor of 0 still keeps every point, like a factor of 1). `RingBuffer<Point2D, 256>` downsample peak stack on QEMU Cortex-M33: 4288 B -> 4280 B for the unchanged by-value `downsample(4)` scenario; callers that use `downsample_into` never build the 2 KiB `Vec` at all.
- perf: **`SlidingWindowSeries` stores `T` instead of `Option<T>`:** the window now holds a `heapless::Vec<T, N>` plus a head index (no count or full flag), so `size_of::<SlidingWindowSeries<Point2D, 256>>()` drops from 3124 to 2096 bytes on the target, `new()`/`clear()` no longer build or fill a `[None; N]` array, and `DataSeries::iter` copies the two contiguous halves instead of pushing point by point. QEMU Cortex-M33 (`scripts/stack_usage_data.sh`): `slidingwindow` 6304 -> 2224 B, `slidingseriesiter` 8328 -> 6304 B. Public API and results are unchanged.
- **Axis lines and ticks are drawn as `fill_solid`:** the default axis renderer drew the axis line, the major and minor ticks and its grid lines as styled `Line`s, which go through per-pixel `draw_iter`. Axis-aligned ones are now one `fill_solid` each (other angles keep the `Line` path). Output is pixel-identical. A bottom+left axes pair on 128x96 drops from 771 `draw_iter` pixels to 0, and a line chart with axes, grid and legend from 1785 to 1134, and with the grid lines as fills to 576.
- Solid horizontal and vertical grid lines are drawn with one `fill_solid` each instead of per-pixel `draw_iter` (grid 128x96: 678 → 0 `draw_iter` pixels). Pixels are unchanged. Dashed and dash-dot grid lines still went through `draw_iter` at this change; they are drawn as fills in a later entry (pixels unchanged there too).
- **Dashed and dash-dot grid segments are drawn with `fill_solid`:** `DefaultGridRenderer` drew every dash of a dashed or dash-dot grid line as a styled `Line`, which a `DrawTarget` receives one pixel at a time through `draw_iter`. Axis-aligned dashes — every grid line the renderer draws — are now one `fill_solid` of the axis-line rectangle covering exactly the pixels the styled `Line` covered, endpoints included; diagonal segments and width 0 keep the `Line` path, and dots were already fills. Output is pixel-identical: the pinned hashes in `tests/grid_dashed_draw_calls.rs` are unchanged on every math backend, and the test now requires 0 `draw_iter` calls on every axis-aligned grid (e.g. a dashed horizontal+vertical pair at width 1 went from 60 `draw_iter` calls / 516 pixels to 0, with 60 `fill_solid` / 510 pixels; under `integer-math` the dashed and dash-dot fixtures fell from 24–57 `draw_iter` calls to 0).
- **Pie slices are now filled as horizontal spans:** the plain (not anti-aliased) pie path walks the rows of the disc and emits one `fill_solid` per run of one colour, choosing each pixel's slice with integer cross products against per-slice edge vectors, instead of a `sqrt` and an `atan2` and one `Pixel` draw for every pixel of each slice's bounding box. The 5-slice radius-28 board scenario takes 137 draw calls instead of 2548, and radius 50 takes 243 instead of 7480. Pixel changes: the disc is now exactly the pixels within `radius + 0.5` of the centre; with the default `floating-point` (micromath) backend the approximate per-pixel `sqrt` used to leave out rim pixels (40 at radius 28, 588 at radius 50). A few pixels right next to a slice edge can change slice where micromath's approximate `atan2` put them on the wrong side. With `libm-math` (exact `sqrt` and `atan2`) the output is unchanged. Fixed-point, CORDIC and integer backends place slice edges more accurately than before. A single slice of 100% now fills the whole disc, where it used to draw only the pixels on its start ray. A zero-value slice draws nothing.
- **Anti-aliased pie slices are drawn as spans without per-pixel `atan2`:** the `anti_alias` pie path made three passes (rings through a per-pixel `atan2` filter, the hole, then the seams), with overdraw. It now walks the rows once and decides each pixel's final colour. The slice comes from the integer edge test of the plain path. Seam coverage comes from the signed distances to the slice edge lines, and arc and hole coverage from the radial distance, with a square root only in those edge bands. Runs of fully covered pixels are drawn with `fill_solid`. At radius 50 on 320x240 RGB565 with 5 slices this takes 573 draw calls instead of 2211, or 615 instead of 4587 for a 50/20 donut. Each pixel is written once. Output is pixel-identical to before in the 12 cases compared.
- **The gauge needle is drawn as spans:** the needle's thick lines go through a private wrapper that writes each same-colour run of pixels along a row or column as one `fill_solid`, instead of one `draw_iter` pixel at a time. The output is unchanged. On the default 320x240 radius-100 gauge, the needle and hub go from 13 calls carrying 172 `draw_iter` pixels (185 window set-ups: calls plus `draw_iter` pixels) to 111 calls and no `draw_iter` pixel. The extra stack is the wrapper's state: the target reference, a clip rectangle and one pending run.
- **Error bar whiskers and caps are drawn as solid fills:** each axis-aligned whisker or cap is one `fill_solid` rectangle (through a private helper shared with the box plot) instead of a styled `Line`, including reversed lines with an even `line_width`, which used to fall back to per-pixel `draw_iter`. Output is pixel-identical; width 0 still draws nothing.
- **Animating series no longer copies whole series on the stack:** with `Interpolatable::interpolate_into`, `ChartAnimator::value_into` and `MultiStateAnimator::value_into`, one frame takes 1096 bytes of stack instead of 5192 for a `heapless::Vec<f32, 256>`, 2120 instead of 6368 for a `StaticDataSeries<Point2D, 256>`, and 17264 instead of 70496 for a `StackedData<Point2D, 256>`. Measured as the frame of the function that owns the output, with the release profile on thumbv8m.main-none-eabi (`animations`, `-Zemit-stack-sizes`), against commit d3847d6 (before `interpolate_into`).
- **Gauge arcs and threshold zones are written as runs; same pixels as 0.4.0:** the background arc and the zones are still the thick line segments of 0.4.0 (60 for the background, one per 3 degrees or more for each zone, zones over the background), but their pixels now reach the display as `fill_solid` and `fill_contiguous` runs instead of one `draw_iter` pixel at a time. The frames equal those of 0.4.0 pixel for pixel under `floating-point`, `libm-math`, `fixed-point` and `cordic-math` (`tests/gauge_arc_identity.rs` compares the chart with the 0.4.0 drawing; `tests/gauge_render_baseline.rs` holds the hashes pinned before the change); `integer-math`, under which 0.4.0 panicked, draws the `libm-math` frames. On the default 320x240 radius-100 gauge the arcs and zones go from 120 `draw_iter` calls carrying 6120 pixels (6240 window set-ups: calls plus `draw_iter` pixels) to 150 fill calls and no `draw_iter` pixel; with the needle and hub the gauge goes from 133 calls and 6292 `draw_iter` pixels (6425 window set-ups) to 261 calls and none (261 window set-ups). The number of calls itself rises, except where zones lie over each other (180 to 150 with three more zones): an arc takes at least one run per row. The cost is CPU and stack: each segment is rasterised into a 240-byte cache once per band of 12 rows it touches, an arc end point's sine and cosine are computed about four times as often as in 0.4.0, and the QEMU gauge scenario of `scripts/stack_usage_charts.sh` peaks at 2260 bytes of stack. Gauges that 0.4.0 could not draw (a radius above 16384, a stroke width times segment length above 23170, angles beyond 100 turns, more than 1020 arc segments, a centre near the `i32` limits) and builds without a math backend get an exact ring in `fill_solid` row spans instead.
- **Heatmap computes its value range once per draw:** `HeatmapChart::draw` no longer scans the grid for every cell, so auto-range draws are linear in the cell count. Pixels are unchanged.
- **Scatter collision detection uses a smaller stack buffer:** it no longer keeps a full `PointStyle` per point, so the 256-entry buffer shrinks from 9,216 to 4,096 bytes (36 to 16 bytes per entry). Pixels are identical.
- **Interaction highlight markers are drawn as `fill_solid` spans:** `draw_highlight` draws a crosshair in 3 calls and a square outline in 4, instead of one per-pixel `draw_iter`. Pixels are unchanged.
- **Dashboard viewport calculation no longer builds an intermediate position list on the stack;** layouts are unchanged.
- perf: `StaticDataSeries::sort_by_x`/`sort_by_y` sort in place without a full-capacity scratch buffer (stable rotation-based merge sort): the 256-point `sort_by_x` scenario drops from 4732 B to 3448 B of peak stack. Order of equal keys and public signatures are unchanged.
- **Legend line symbols are drawn as one `fill_solid` span** instead of a per-pixel `Line`, so a panel without a frame buffer sets up one window per symbol. Pixels are unchanged.
- **Anti-aliased discs, rings and sectors fill row interiors with `fill_solid`:** `fill_aa_circle`, `draw_aa_ring` and `fill_aa_sector` use one `fill_solid` per run of fully covered pixels instead of one `draw_iter` per pixel; a radius-20 disc goes from 1313 draw calls to 119 with identical pixels. Pie draw calls are asserted in `tests/draw_call_counts.rs`: plain pie, 5 slices, radius 28 on 128x64 one-bit: 2548 -> 137 calls (all `fill_solid`, no `draw_iter`); radius 50 on 320x240 RGB565: 7480 -> 243 calls. Pie draw time on the boards (11.1 M cycles, 790 ms) was dominated by per-pixel `atan2` and per-pixel draws; it is not re-measured on a board.
- perf: **Aggregation and downsampling can write into a caller-owned series:** new `StaticDataSeries::aggregate_into`, `downsample_lttb_into` and `downsample_uniform_into` clear and fill one `&mut StaticDataSeries<_, N>`; a caller that keeps the output as a local drops about 1.9 KiB of peak stack for 256 -> 64 points (6568 -> 4656 B for `aggregate`, 6472 -> 4424 B for LTTB, 6416 -> 4368 B for uniform, QEMU Cortex-M33). The by-value `aggregate`, `downsample_lttb` and `downsample_uniform` are thin wrappers over them with identical results (pinned by `tests/aggregation_pins.rs`, `tests/aggregation_into.rs`); the by-value call itself is about 40 B deeper than before.
- **`MultiSeries::push_series(label)` adds an empty series in place:** it returns `&mut StaticDataSeries` and gives the same indices and `BufferFull` as `add_series` (kept), without building the 2 KiB series on the caller's stack and moving it twice. The stack-usage-data `multiaddseries` scenario (3 series of 256 points) drops from 12712 to 8528 B with the same check value. `SlidingWindowSeries::clear` now resets its storage with `fill(None)` instead of assigning a `[None; N]` temporary.
- **Scatter drawing no longer copies the series on the stack:** `ScatterChart` draws from the series' borrowed point slice instead of `DataSeries::iter()`, which cloned the whole 2 KiB point vector of a `StaticDataSeries`. Anti-aliased scatter frames go from 7492 to 3848 bytes (black and white) and 7572 to 3928 bytes (`Rgb565`) of stack on the Cortex-M33 emulation; pixels are unchanged.
- **perf: streaming types can be reset in place.** New `UnifiedStreamingBuffer::reset_with_config`, `StreamingDataSource::reset_with_config` and `StreamingDataPipeline::reset_with_config` (and the internal `ManagedSlidingWindow::reset`) re-initialise an existing value to the state of its by-value constructor without building a full-capacity temporary (about 2 KB per source and 18 KB per pipeline at `N = 256`) and moving it in. Existing signatures and results are unchanged.

### Documentation
- The eight README examples that were marked `rust,ignore` (gradient fills, animations, dashboard layout, data aggregation, no_std usage, real-time streaming, multi-chart dashboard, themes) are rewritten against the current API and compiled as doctests, gated on the features they need.
- The crate-level docs in `src/lib.rs` list every public module (`dashboard`, `platform` and `interaction` were missing), name all chart types, and no longer link to the non-existent `API_DOCUMENTATION.md`.
- Stack and draw-call measurements per chart type (gauge, scatter, stacked bars and lines, curve, heatmap, box plot, error bars, line with legend, axes and grid, dashboard layout) in docs/STACK_AND_DRAW_CALLS.md, with the QEMU scenarios (`scripts/stack_usage_charts.sh`) and the host draw-call test (`tests/chart_draw_call_counts.rs`). Box plot and dashboard layouts needed no draw-call change: the box plot already fills everything with `fill_solid` (30 calls, 0 `draw_iter` pixels) and a dashboard draws exactly the sum of its panels (243 calls for a 2x2 layout); both are pinned by tests. Scatter and stacked charts are measured only.
- Stack use and code size of the non-drawing paths (data pipeline, animation, interaction, memory pools): peak stack per scenario from the new QEMU harness `tests/stack-usage-data`, `size_of` and per-function frame and code-size tables, and the measured outliers, in docs/STACK_DATA_PATHS.md.
- Before/after stack and `size_of` numbers for every outlier of the data, animation, interaction and memory paths, with a final status (cut or stays, with the reason) for each, in docs/STACK_DATA_PATHS.md.
- MSRV and public-dependency policy in docs/POLICY.md.
- Public API policy in docs/POLICY.md: prelude scope, `#[non_exhaustive]`, what counts as breaking, and release rules.
- Public API review for v1.0.0 in docs/API_REVIEW.md: what uses each prelude name, crate-root item and error variant, and which ones to keep, move out of the prelude, merge, remove or mark `#[non_exhaustive]`.
- Removed the outdated planning docs `docs/ADDING_GIF_CAPTURE.md` and `docs/GENERATE_RING_BUFFER_GIF.md` (use `scripts/capture_gifs.sh` and `examples/common/capture.rs`).
- Removed `docs/EXAMPLES.md` (a stale Feature Guide written before the prelude and error-type changes) and its README link; the `examples/` link remains.
- `docs/BENCHMARK_TRACKING.md` now lists the `chart_types_draw` benchmark and drops an unverified thumbv7em line; `benches/README.md` links its CI section.
- docs/CONTRIBUTING.md: corrected the MSRV (1.88.0), the lint and pull request commands, the project layout and the `--no-default-features` instructions (`cargo build`, since three lib tests fail under `cargo test --no-default-features`), and removed the link to the nonexistent docs/RELEASE_CHECKLIST.md.
- README examples are compiled as doctests (`cargo test --doc`) and updated for the narrowed prelude; examples that use APIs the crate does not have are marked `ignore`.

## [0.4.0] - 2026-12-13

### Breaking changes
- **MSRV raised from 1.83 to 1.88** (required by heapless 0.9.4).
- **heapless 0.8 -> 0.9.4.** heapless types appear in the public API, so downstream crates must use a compatible heapless 0.9 version.
- **`AxisScale::Custom(Box<dyn ScaleTransform>)` now requires the `alloc` feature.** It is enabled by `std` (the default), but `no_std` users who relied on it must enable `alloc` and provide a global allocator.
- **`GridContainer::Custom` now holds `CustomGrid<C>` directly instead of `Box<CustomGrid<C>>`**, so custom grids need no heap allocation.
- **Default features changed:** `integer-math` is no longer in `default` (now `std` + `basic-charts`). `std` already enabled `floating-point`, so the default backend is unchanged in practice, but builds that depended on `integer-math` being enabled by default must enable it explicitly.
- **Math backend selection now follows a documented precedence** (`floating-point` > `libm-math` > `fixed-point` > `cordic-math` > `integer-math`). `std` and `no_std` enable `floating-point`, so to use another backend, disable default features and do not enable `std`/`no_std`. The `config::*` helpers now report the active backend.
- The unused optional `nb` dependency and the optional `embedded-graphics-simulator` dependency were removed (the simulator remains a dev-dependency). Any `nb` or `embedded-graphics-simulator` implicit features no longer exist.

### Added
- **Anti-aliased line rendering** (`render::aa`): coverage-based anti-aliased polylines with rounded joints and caps, enabled via the `anti-aliasing` feature and `LineChartBuilder::anti_alias(background)`. Colors are blended against the named background colour.
- **Anti-aliased pie charts and scatter markers:** the `anti-aliasing` feature now also covers pie charts (slices, outer arc edges, donut hole and blended edges between slices) and circular scatter markers through `PieChartBuilder::anti_alias(background)` / `ScatterChartBuilder::anti_alias(background)` (the `anti_alias` style option). Bar charts need no option and stay crisp because their edges are axis-aligned.
- **Optional `alloc` feature**, enabled by `std`. Without it the crate never references the `alloc` crate.
- **Display-specific rendering optimizations** (`render::optimized`).
- **Platform-specific optimizations** for ARM, RISC-V and ESP32 (`platform` module), plus a windowed platform optimization demo example.
- **Memory pool management** for fragmentation prevention (`memory::pool`).
- **Benchmarking infrastructure** (criterion benches) and simple examples without SDL2 dependency for release artifacts.
- **No-allocator link check:** a standalone `tests/no-alloc-link` binary crate and a `no-alloc-link` CI job that link the crate for `thumbv6m-none-eabi` without a global allocator.
- Comprehensive CI checks for the release workflow.

### Changed
- Legends are now rendered without heap allocation (no temporary `Vec` of visible entries), and custom grids are stored without `Box`.
- `no_std` builds no longer need a global allocator; `alloc` is only used when the `alloc` feature is enabled.
- Updated `micromath` to 2.2.0 and `criterion` to 0.6.
- Math backend precedence is documented in `Cargo.toml`, the crate docs and `math`, and applied consistently to `Number` and the `Math` provider.
- Updated GitHub Actions to Node 24 majors, replaced archived release actions, and fixed Dependabot configuration.
- Replaced the roadmap with a release-focused plan and removed outdated planning documents.
- Test coverage raised from 44% to 68% with new tests for axes, grid, layout, style and chart modules; tests are gated for `no_std` and all math backends.

### Fixed
- **Issue #50:** `no_std` binaries using `default-features = false, features = ["no_std"]` failed to link with "no global memory allocator found".
- Anti-aliased line width is now independent of direction and sub-pixel position (sqrt refinement for approximate backends, blending in approximately linear light); the edge ramp was sharpened and restored to unit slope.
- Fixed `micromath` `F32Ext` import for `no_std` builds without a math backend.
- Fixed `fixed-point` feature compilation issues, benchmark out-of-bounds drawing and `MockDisplay` bounds in examples.
- Resolved Clippy errors from Rust 1.97, rustfmt issues and CI failures across feature combinations.

### Security
- Resolved RustSec advisories by updating `serde_json` (1.0.157), `heapless` (0.9.4), `crossbeam-epoch`, `rand` and `anyhow`.

## [0.3.0] - 2025-06-23

### Added
- **Gradient Fills & Advanced Styling** - Linear/radial gradients, pattern fills (lines, dots, checkerboard, cross-hatch), multi-stop gradients with optimized rendering
- **Chart Animations & Transitions** - Smooth transitions with easing functions, real-time streaming animations, multi-state animations, time-based progress tracking
- **Advanced Axis Scales** - Logarithmic scales for wide data ranges, custom scale functions, automatic tick generation, scale transformations with inverse mapping
- **Dashboard Layouts** - Grid-based layouts for multi-chart displays, flexible positioning with span support, pre-built layout presets
- **Data Aggregation & Downsampling** - LTTB algorithm for visually lossless downsampling, statistical aggregations (mean, min/max, median), memory-efficient processing
- **Test Coverage Improvements** - Increased coverage from 44% to 65%+ across critical components

### Changed
- Improved memory efficiency for data series operations
- Enhanced rendering pipeline for better performance with gradients
- Updated window system for proper frame synchronization

### Fixed
- Fixed RGB565 color calculations in theme showcase
- Corrected viewport coordinate calculations for proper rendering
- Fixed window update timing to ensure content displays correctly
- Resolved issues with no_std builds and gradient rendering

## [0.2.0] - 2025-06-15

### Added
- **Smooth Curve Interpolation System** - Comprehensive smooth curve rendering with multiple algorithms:
  - Linear, Cubic Spline, Catmull-Rom, and Bezier interpolation methods
  - Memory-bounded operations with configurable subdivision counts
  - Full integration with CurveChart for professional data visualization
- **Enhanced Testing Infrastructure**:
  - Comprehensive test suites for CurveChart with all interpolation algorithms
  - Comprehensive data series testing framework (Phase 1.3)
  - Significantly improved test coverage infrastructure and organization
- **Improved no_std Support**:
  - Enhanced heapless support for embedded environments
  - Better memory management for resource-constrained systems
  - Fixed no_std floating-point math operations
- **Enhanced Donut Chart Support**:
  - Comprehensive improvements to donut chart rendering
  - Better layout and visual quality
  - Improved CI coverage for donut charts

### Changed
- Updated MSRV to 1.83.0 for Cargo.lock v4 support
- Improved CI/CD pipeline with real-world feature combination scenarios
- Changed screenshot save path from assets/ to docs/assets/ for better organization
- Enhanced documentation with comprehensive examples and showcases

### Fixed
- Resolved all 52 failing documentation tests
- Fixed all clippy warnings (reduced from 19 to 0)
- Resolved rustfmt formatting issues across the entire codebase
- Fixed CI failures for various feature combinations:
  - std,pie,donut combination
  - std,color-support combination
  - no_std floating-point operations
  - Advanced-charts feature dependencies
- Fixed doctest return types for proper error handling
- Resolved benchmark CI failures
- Fixed no-std target build failures
- **Examples cleanup**: Comprehensive cleanup of all examples
  - Resolved all compilation errors across all examples
  - Removed unused imports and dead code warnings
  - Streamlined common utilities module (633 → ~330 lines)
  - Standardized error handling patterns for no_std cases
  - Fixed missing function exports and import issues
  - Verified functionality across all chart types
  - Maintained backward compatibility while improving maintainability

## [0.1.0] - 2025-06-02

### Added
- **Complete Chart Types**
  - Line charts with multi-series support, markers (circle, square, triangle, diamond, cross, x, star), area filling, and smooth curves
  - Bar charts with vertical/horizontal orientation, spacing control, custom colors, and stacked support
  - Pie charts with full circles, donut charts, labels, and professional styling
  - Scatter charts with multiple point shapes, size mapping for bubble charts, color mapping, collision detection, and connection lines
  - Gauge charts with multiple types (semicircle, three-quarter, full circle), animated needles, threshold zones, and value display
  - Stacked charts (both bar and line variants) with animated transitions and multi-layer data management

- **Advanced Rendering System**
  - Linear axes system with customizable ticks, labels, and formatting
  - Grid system with major/minor grids, tick-aligned grids, and custom spacing
  - Legend system with multiple orientations (horizontal/vertical) and positioning (TopLeft, TopRight, BottomLeft, BottomRight, Custom)
  - Triangle filling algorithms for efficient area rendering
  - Professional color palettes and themes optimized for different display types

- **Animation Framework**
  - Core animation system with state management, controllers, and easing functions (Linear, EaseIn, EaseOut, EaseInOut)
  - Data transition system with smooth interpolation for value changes
  - Streaming animation with unified streaming buffer, automatic memory management, and real-time updates
  - Multi-state animation with keyframe-based system and configurable easing
  - Time-based progress control with external timeline management

- **Memory Management**
  - Static allocation patterns with compile-time memory bounds
  - Heapless collections for no_std compatibility
  - Configurable capacity management with sliding window buffers
  - Memory-efficient streaming data handling

- **System Target Support**
  - Memory-constrained system support (<64KB RAM) with integer-only math
  - Standard system support (128-512KB RAM) with fixed-point arithmetic
  - Full-featured system support (>512KB RAM) with full floating-point math and animations
  - Multiple math backends (integer, fixed-point, floating-point, CORDIC, libm)

- **Comprehensive Examples**
  - 24 working examples demonstrating all chart types and features
  - Basic examples: line_chart, bar_chart, pie_chart, scatter_chart, gauge_chart, stacked charts
  - Animation examples: streaming_animation_demo, data_transition_demo
  - Interactive examples: multi_series_chart, real_time_dashboard, unified_streaming_demo
  - Production examples: temperature_monitor, production_ready_demo, theme_showcase

- **Development Infrastructure**
  - Comprehensive integration tests for all chart types and animation systems
  - Performance tests for large datasets (10,000+ points)
  - Memory usage validation and monitoring
  - CI/CD workflows with automated testing, benchmarking, and security scanning
  - Code quality tools (clippy, fmt, deny) with automated enforcement

### Changed
- Project name from "embedded-graphics-graph" to "embedded-charts" for better clarity
- API design to use consistent builder patterns across all chart types
- Memory allocation strategy to prioritize static allocation for embedded compatibility

### Fixed
- Clippy warnings reduced from 57 to 22 through comprehensive code quality improvements
- CORDIC API compatibility issues with embedded math backends
- Animation interpolation type mismatches in streaming data transitions
- Memory bounds validation in sliding window buffers
- Triangle filling algorithm edge cases for complex polygon shapes

### Security
- Added comprehensive security scanning with cargo-audit and cargo-deny
- Implemented dependency vulnerability monitoring through GitHub Dependabot
- Added security-focused CI workflows for continuous vulnerability assessment

[Unreleased]: https://github.com/signal-slot/embedded-charts/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/signal-slot/embedded-charts/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/signal-slot/embedded-charts/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/signal-slot/embedded-charts/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/signal-slot/embedded-charts/releases/tag/v0.1.0
