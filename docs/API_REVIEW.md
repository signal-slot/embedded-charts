# Public API review for v1.0.0 (proposal)

**Status: proposal only.** Nothing in `src/` is changed by this document. ROADMAP.md v1.0.0 asks to "review and narrow the public API (prelude, error types)"; this is the input for that step.

**Snapshot:** inventory taken at commit `0bc54ab` (tip of `main`, 0.4.0). Plans #707 and #709 are still changing `src/` (chart, render, platform, data, axes, grid, math). Re-run the inventory greps (section 1) against the integration tip before carrying anything out. Line numbers below are for `0bc54ab`.

Usage counts below are "number of files under that tree that mention the item" (`grep -rl`), for `examples/`, `tests/`, `benches/`; `README` is the number of matching lines in README.md. They are rough: a name match, not a type-resolved one.

## 1. Inventory

### 1.1 `src/lib.rs`

| Item | Line | Gate | Used by (ex / tests / benches / README) |
|---|---|---|---|
| `pub mod math` | 368 | always | 1 / 3 / 2 / 1 |
| `pub mod chart` | 371 | always (children gated) | 13 / 19 / 6 / 1 |
| `pub mod data` | 372 | always | 12 / 27 / 6 / 2 |
| `pub mod fluent` | 373 | always | 0 / 0 / 0 / 0 |
| `pub mod layout` | 374 | always | 5 / 1 / 0 / 0 |
| `pub mod render` | 375 | always | 1 / 2 / 2 / 0 |
| `pub mod style` | 376 | always | 1 / 9 / 0 / 1 |
| `pub mod grid` | 379 | always | 0 / 5 / 0 / 0 |
| `pub mod animation` | 383 | `animations` | 2 / 2 / 0 / 1 |
| `pub mod time` | 386 | always | 14 / 6 / 3 / 1 |
| `pub mod axes` | 388 | always | 1 / 13 / 0 / 0 |
| `pub mod legend` | 390 | always | 0 / 0 / 0 / 0 |
| `pub mod memory` | 393 | always | 0 / 1 / 0 / 0 |
| `pub mod platform` | 396 | always (children gated by target feature) | 1 / 1 / 1 / 0 |
| `pub mod heapless_utils` | 399 | always | 0 / 0 / 0 / 0 |
| `pub mod dashboard` | 402 | always | 1 / 1 / 0 / 1 |
| `pub mod prelude` | 405 | always | 36 / 6 / 3 / 13 |
| `pub mod error` | 408 | always | 20 / 15 / 0 / 4 |
| `pub mod interaction` | 412 | `interaction` | 1 / 1 / 0 / 0 |
| `pub use embedded_graphics` | 415 | always | 0 / 0 / 0 / 0 (as `embedded_charts::embedded_graphics`) |
| `pub use heapless` | 416 | always | 0 / 0 / 0 / 0 (as `embedded_charts::heapless`); `heapless::` directly is used in 12 / 19 |
| `pub use math::{Math, Number}` | 419 | always | `Number` 1 / 1 / 1; `Math::` 0 |
| `pub const VERSION` | 422 | always | 0 / 0 / 0 / 0 |
| `pub mod config` | 425 | always | 0 / 0 / 0 / 0 |

`config` holds `has_std`, `has_floating_point`, `has_fixed_point`, `has_integer_math`, `has_animations`, `math_backend`, `system_category` (lines 427-510; all `const fn`, no users anywhere in the repo).

`#![deny(missing_docs)]` and `#![deny(unsafe_code)]` (lib.rs) mean every `pub` item added or kept must be documented. Hiding with `pub(crate)` also removes that cost.

Macros: `data_points!` and `chart_config!` are `#[macro_export]` in `src/prelude.rs` (around lines 576-632), so they live at the crate root (`embedded_charts::data_points!`) and are *also* re-exported by the prelude as `pub use data_points;` / `pub use chart_config;` (lines 632, 634). `heapless_string!` / `heapless_vec!` are re-exported at prelude line 336 (they come from `heapless_utils`). Usage: `data_points!` tests 1, README 6; `chart_config!` none; heapless macros none.

### 1.2 `src/prelude.rs` (634 lines, 270+ names)

Re-exports by module. Gates are the feature the `pub use` is behind (ungated = always).

| Source module | Names | Gate | Lines |
|---|---|---|---|
| `math` | `Math`, `Number`, `NumericConversion` | none | 128 |
| `chart::traits` | `Chart`, `ChartBuilder`, `ChartConfig`, `IncrementalChart`, `Margins`, `StylableChart` | none | 131 |
| `chart::traits` | `AnimatedChart`, `StreamingChart` | `animations` | 135-136 |
| `chart::traits` | `AxisChart`, `LegendChart` | none | 138 |
| `legend` | 27 names (`Legend`, `LegendStyle`, `StandardLegend`, `CompactLegend`, `CustomLegend`, builders, renderers, `PositionCalculator`, `TextStyle`, ...) | none | 141-146 |
| `legend::types`, `legend::position` | `CompactLegendEntry`, `CustomLayoutParams`, `CustomLegendEntry`, `MarkerShape as LegendMarkerShape`, `LegendPosition as LegendPos` | none | 149-154 |
| `axes`, `axes::builder`, `axes::traits`, `axes::range` | `AxisConfig`, `LinearAxis`, `LinearAxisBuilder`, `TickStyle`, `presets`, `Axis`, `AxisRenderer`, `Tick`, `TickGenerator`, range-calculation types, ... | none | 157-169 |
| `grid`, `grid::traits` | `GridSystem`, `LinearGrid`, `GridStyle`, `GridContainer`, `Grid`, `GridRenderer`, `TickAlignedGrid`, ... | none | 173-183 |
| `chart` | `LineChart`, `LineChartBuilder`, `LineChartStyle`, `MarkerShape`, `MarkerStyle`, `CurveChart`, `CurveChartBuilder` | `line` | 186-190 |
| `math::interpolation` | `InterpolationConfig`, `InterpolationType` | `line` | 193 |
| `chart` | `AnimatedLineChart(+Builder)` | `line`+`animations` | 195-196 |
| `chart` | `BarChart`, `BarChartBuilder`, `BarChartStyle`, `BarOrientation`; `bar::BarWidth` | `bar` | 198-205 |
| `chart` | `AnimatedBarChart(+Builder)` | `bar`+`animations` | 201-202 |
| `chart` | `PieChart`, `PieChartBuilder`, `PieChartStyle` | `pie` | 207-208 |
| `chart` | `ScatterChart` family, `CollisionSettings`, `CollisionStrategy`, `ColorMapping(Strategy)`, `PointShape`, `PointStyle`, `SizeMapping`, `SizeScaling` | `scatter` | 210-214 |
| `chart` | `GaugeChart` family, `ArcStyle`, `CenterStyle`, `GaugeType`, `NeedleShape/Style`, `ThresholdZone`, `TickStyle as GaugeTickStyle`, `ValueDisplayStyle`, `ValueRange` | `gauge` | 216-220 |
| `chart::stacked` | `AnimatedStackedBarChart(+Builder)`, `AnimatedStackedLineChart(+Builder)`, `StackedBarWidth`, `StackedData` | `stacked-charts` | 222-226 |
| `chart` | `HeatmapChart` family, `ColorRamp` | `heatmap` | 228-229 |
| `chart` | `BoxPlotChart` family, `BoxWidth` | `box-plot` | 231-234 |
| `chart` | `ErrorBarData`, `ErrorBarRenderer(+Builder)`, `ErrorBarStyle`, `ErrorPoint`, `ErrorValue` | `error-bars` | 236-239 |
| `interaction` | `draw_highlight`, `find_nearest_point`, `DataViewport`, `HighlightStyle`, `HitResult` | `interaction` | 241-245 |
| `data` | `calculate_bounds`, `calculate_multi_series_bounds`, `DataBounds`, `DataPoint`, `DataSeries`, `FloatBounds`, `IntBounds`, `IntPoint`, `MultiSeries`, `Point2D`, `StaticDataSeries`, `TimestampedPoint` | none | 247-250 |
| `data` | `SlidingWindowSeries` | `animations` | 252-253 |
| `data::streaming` | 24 names (`StreamingChartManager`, `StreamingDataPipeline`, `UnifiedStreamingBuffer`, `*Config`, `*Metrics`, ...) | `animations` | 256-262 |
| `style` | `BorderStyle`, `ColorInterpolation`, `ColorPalette`, `ColorUtils`, `FillPattern`, `FillStyle`, `LineCap`, `LineJoin`, `LinePattern`, `LineStyle`, `StrokeStyle`; `themes::Theme` | none | 265-271 |
| `style` | `rgb565_palettes` (module) | `color-support` | 273-274 |
| `layout` | `ChartLayout`, `ComponentPositioning`, `Viewport` | none | 277 |
| `render`, `render::text` | `ChartRenderer`, `ClippingRenderer`, `EnhancedChartRenderer`, `PrimitiveRenderer`, `TextRenderer`; `AnimationFrameRenderer` (`animations`) | mixed | 280-287 |
| `memory` | `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow`, `MemoryStats` | none | 290-292 |
| `error` | `ChartError`, `ChartResult`, `DataError`, `DataResult`, `LayoutError`, `LayoutResult`, `RenderError`, `RenderResult` | none | 295-298 |
| `error` | `AnimationError`, `AnimationResult` | `animations` | 300-302 |
| `animation` | `ChartAnimator`, `EasingFunction`, `Interpolatable`, `MultiStateAnimator`, `Progress`, `StreamingAnimator`, `TimeBasedProgress` | `animations` | 304-308 |
| `time` | `ManualTimeProvider`, `Microseconds`, `Milliseconds`, `MonotonicTimeProvider`, `TimeProvider`; `StdTimeProvider` (`std`) | mixed | 311-316 |
| `fluent` | `quick as fluent_quick`, `Chart as FluentChart`, `ChartPreset` | none | 319-320 |
| `embedded_graphics` | `pixelcolor::{BinaryColor, Rgb565}`, **glob** `prelude::*`, `primitives::{Circle, Line, Rectangle}` | none | 323-328 |
| `heapless` | `String`, `Vec` | none | 330 |
| `heapless_utils` | `sizes`, `string`, `vec` (modules), `CircularBuffer`, `HeaplessConfig`, `HeaplessPool`; macros `heapless_string`, `heapless_vec` | none | 333, 336 |
| inline | `pub mod types` (aliases `Rgb565LineChart`, `StandardDataSeries`, ... lines 339-392), `pub mod constants` (`DEFAULT_MARGINS`, grid spacings; 396-422), `pub mod quick` (`line_chart()`, `*_colors()`, `*_theme()`; 426-570) | mixed | as shown |
| macros | `data_points`, `chart_config` | none | 632, 634 |

Not in the prelude although public: `dashboard` (whole module), `platform`, `render::optimized` (`OLEDRenderer`, ...), `math::interpolation` beyond the two names, `chart::curve` internals, `config`, `ErrorContext`, `DataErrorKind`.

Prelude usage: 36 example files, 6 test files, 3 benches and 13 README lines use `embedded_charts::prelude`. Within the prelude, names used by no example/test/bench/README (name grep) include `fluent_quick`, `FluentChart`, `ChartPreset`, `quick::*`, `constants::*`, `chart_config!`, `heapless_string!`, `heapless_vec!`, `HeaplessPool`, `CircularBuffer`, `LegendPos`; `types::*` is only used by 3 test files.

### 1.3 `src/error.rs` (742 lines)

All derive `Debug, Clone, Copy, PartialEq, Eq`. All are `pub`, none `#[non_exhaustive]`.

| Item | Line | Gate | Variants / members | Used by (ex / tests) |
|---|---|---|---|---|
| `ErrorContext` | 82 | none | fields `operation`, `hint`, `numeric_context: Option<usize>`; `new`, `with_numeric` (91, 93, 102) | 0 / 1 |
| `ChartError` | 145 | none | `InsufficientData`, `InvalidRange`, `InvalidData`, `MemoryFull`, `RenderingError`, `InvalidConfiguration`, `ConfigurationError`, `RenderError(RenderError)`, `LayoutError(LayoutError)`, `DataError(DataError)`, `AnimationError(AnimationError)` (`animations`, line 193) | 20 / 14 |
| `DataError` | 231 | none | struct variants with `context: Option<ErrorContext>`: `SeriesNotFound`, `IndexOutOfBounds`, `InvalidDataPoint`, `ScalingError`, `BufferFull`, `InsufficientData`. Constructors `buffer_full`, `insufficient_data`, `index_out_of_bounds`, `invalid_data_point`, `simple` (280-333); assoc. consts `SERIES_NOT_FOUND`, `INDEX_OUT_OF_BOUNDS`, `INVALID_DATA_POINT`, `SCALING_ERROR`, `BUFFER_FULL`, `INSUFFICIENT_DATA` (346-363) | 0 / 8 |
| `DataErrorKind` | 368 | none | "for backwards compatibility": same six names as `DataError`, used only by `DataError::simple` | 0 / 1 |
| `AnimationError` | 420 | `animations` | `InvalidDuration`, `AnimationNotFound`, `SchedulerFull`, `InterpolationError`, `InvalidState` | 0 / 1 |
| `LayoutError` | 480 | none | `InsufficientSpace`, `InvalidConfiguration`, `PositioningFailed` | 0 / 2 |
| `RenderError` | 530 | none | `DrawingFailed`, `TextRenderingFailed`, `ClippingFailed`, `ColorConversionFailed` | 0 / 1 |
| `ChartResult<T>` | 587 | none | alias for `Result<T, ChartError>` | 30 / 9 |
| `DataResult<T>` / `LayoutResult<T>` / `RenderResult<T>` | 590 / 597 / 600 | none | aliases | 0 / 2, 1, 1 |
| `AnimationResult<T>` | 594 | `animations` | alias | 0 / 1 |

Conversions:

| Impl | Line | Note |
|---|---|---|
| `From<&str> for DataError` | 553 | discards the message, returns `InvalidDataPoint` |
| `From<DataError> for ChartError` | 561 | lossless (wraps) |
| `From<AnimationError> for ChartError` | 568 (`animations`) | lossless (wraps) |
| `From<LayoutError> for ChartError` | 574 | **lossy**: always `InvalidConfiguration` |
| `From<RenderError> for ChartError` | 580 | **lossy**: always `RenderingError` |

`std::error::Error` impls (all `#[cfg(feature = "std")]`): `ChartError` (604, with `source()` that returns the wrapped enum), `DataError` (618), `AnimationError` (622, also `animations`), `LayoutError` (625), `RenderError` (628). `Display` for all five (631-733, `AnimationError` gated by `animations`). `ErrorContext` and `DataErrorKind` have no `Display`/`Error` impl. There is no `From<core::fmt::Error>`, nor a conversion from a `DrawTarget::Error`.

Note on gating: `std::error::Error` is gated on the crate's own `std` feature. Since 1.81 `core::error::Error` is stable and the MSRV is 1.88, so the gate is no longer needed.

### 1.4 Other `pub` surface reached by glob

`src/chart/mod.rs` lines 233-262 do `pub use bar::*; line::*; pie::*; traits::*; scatter::*; gauge::*; stacked::*; custom::*; heatmap::*; boxplot::*; error_bar::*; curve::*;` under the matching feature gates, and each of those modules is also `pub mod` (lines 201-230). So every chart type is reachable at both `chart::X` and `chart::<module>::X`, and whatever each file marks `pub` is part of `chart::*` without anybody having decided so. `src/render/mod.rs` also re-exports `optimized::{DisplayType, EPaperRenderer, OLEDRenderer, OptimizedRenderer, TFTRenderer}` (line 24) and `pub mod optimized` (line 9).

## 2. Findings

**F1. The same item has several paths.** Examples: `LineChart` is `embedded_charts::chart::LineChart`, `embedded_charts::chart::line::LineChart` and `embedded_charts::prelude::LineChart`. `Math`/`Number` are at the crate root, `embedded_charts::math::*` and the prelude. `ChartError` is at `error::` and `prelude::`. `heapless::{String, Vec}` is at `embedded_charts::heapless`, the prelude (`String`, `Vec`) and the real crate. `data_points!` is at the crate root *and* in the prelude. `embedded_graphics::pixelcolor::Rgb565` is at the prelude and `embedded_charts::embedded_graphics`. Renderers are at `render::OLEDRenderer` and `render::optimized::OLEDRenderer`. Rust treats these as one item, but docs, tests and semver all see multiple stable paths.

**F2. Glob re-exports.** `pub use embedded_graphics::prelude::*` in our prelude (line 325) makes our prelude's content depend on the embedded-graphics version (a name added upstream silently appears in ours, and can collide with an own name). It also pulls in `Point`, `Size`, `DrawTarget`, `Drawable`, `Pixel`, ... that users then see as ours. The `chart::*` globs (section 1.4) have the same problem inside the crate.

**F3. Prelude names that shadow std/core.** The prelude exports `String` and `Vec` (line 330, the heapless ones) and modules `string` and `vec` (line 333). With `use embedded_charts::prelude::*;` in a `std` build, the glob `String`/`Vec` do not override the std prelude silently in all cases: they are explicit-glob imports that shadow the std prelude names, so `Vec::new()` in user code means `heapless::Vec`, which has different semantics (fixed capacity, `Vec<T, N>`). This is a trap for std users, who are the default feature set.

**F4. Prelude is feature-shaped.** Its contents change with `line`, `bar`, `pie`, `scatter`, `gauge`, `stacked-charts`, `heatmap`, `box-plot`, `error-bars`, `interaction`, `animations`, `color-support`, `std`. Two consequences: (a) `AnimationError`/`AnimationResult` appear only with `animations`, so code written with it on and compiled with it off fails to resolve names; (b) `animations` is implied by `std` (Cargo.toml line 36), so the default build has ~40 names (streaming pipeline, sliding window) that a no_std build does not. Features are additive, so the prelude only ever grows; but `ChartError::AnimationError` makes the *enum itself* feature-shaped, which breaks exhaustive `match` across feature unification (a dependency enabling `animations` adds a variant to everybody's `ChartError`).

**F5. The prelude is far too large to be a prelude.** 270+ names, including internal-looking ones: `PositionCalculator`, `DefaultLegendRenderer`, `StandardLegendRenderer`, `CustomTickGenerator`, `RangeCalculationConfig`, `ManagerMetrics`, `PipelineMetrics`, `SyncState`, `SourceState`, `HeaplessPool`, `FixedCapacityCollections`. Beginners need roughly: one chart + builder per type, `Point2D`, `StaticDataSeries`, `ChartError`/`ChartResult`, `Chart`/`ChartBuilder`, a style type, and the display colours.

**F6. Internal helpers leak.** `heapless_utils` (`HeaplessPool`, `CircularBuffer`, `HeaplessConfig`, `sizes`) has zero users in examples/tests/benches/README. `memory` is used by one test only. `config` and `VERSION` have no users. `quick` and `types` are inlined into the prelude *module* but are `pub mod`s reachable as `prelude::quick::...`, an odd place for API. `prelude::types`/`constants` are only exercised by tests.

**F7. Stubs or unused-by-charts.** No chart calls anything in `src/platform` (`PlatformOptimized`, `get_platform`, `GenericPlatform`, `arm::CortexM0Platform`/`M4`, `esp32::ESP32Platform`, `riscv`) or `src/render/optimized.rs` (`OLEDRenderer`, `TFTRenderer`, `EPaperRenderer`, `DisplayType`, `OptimizedRenderer`). `OptimizedRenderer` is not a `DrawTarget`, so a chart cannot take one. The only users are `examples/platform_optimized_chart.rs` and benches (`platform_*`, `display_optimizations`, `simple_display_bench`) plus `tests/platform_tests.rs`. `create_optimized_renderer` is commented out (optimized.rs line 383). A comment in prelude `types` says animated chart aliases "are not yet implemented". Whether to keep them depends on the board measurements planned in hardware/MEASURING.md (ROADMAP v0.5.0: "remove the ones that show no benefit"). **This review does not decide that**; it proposes `#[doc(hidden)]`/`pub(crate)` only for the case the measurements show no benefit (section 3).

**F8. Overlapping error types.** `ChartError` has both `InvalidConfiguration` and `ConfigurationError`; `InsufficientData` and `InvalidData` both exist in `ChartError` and `DataError` (`InsufficientData`/`InvalidDataPoint`); `MemoryFull` (`ChartError`) overlaps `DataError::BufferFull`; `RenderingError` (unit) overlaps `RenderError(RenderError)`; `LayoutError::InvalidConfiguration` overlaps `ChartError::InvalidConfiguration`. `ChartError` therefore has both flat variants and wrapper variants (`DataError(DataError)`), and the `From` impls for layout and render *drop* the detail (lines 574-583) although the wrapper variants exist: nothing constructs `ChartError::LayoutError` via `?`. `DataErrorKind` duplicates `DataError`'s variants "for backwards compatibility" in a 0.x crate. `ErrorContext` is a public struct inside every `DataError` variant, which makes `DataError` larger and its public shape a struct-variant API (`{ context }`), awkward to keep stable. Five `Result` aliases exist; only `ChartResult` is used by examples (30 files). None of the enums are `#[non_exhaustive]`, so adding a variant is a breaking change today.

**F9. Gating mismatch on std.** `impl std::error::Error` needs `std`, although `core::error::Error` is available at the MSRV (F8 note in 1.3). `no_std` users cannot use `?` into `Box<dyn Error>`-like containers or `anyhow`-style libraries that accept `core::error::Error`.

**F10. Public-dependency exposure.** `heapless` and `embedded-graphics` appear in signatures (docs/POLICY.md "Public dependency policy"). The crate root re-exports both entire crates (lib.rs 415-416) plus an embedded-graphics glob in the prelude. This makes every upstream item part of our semver surface by re-export. Zero repo users use `embedded_charts::embedded_graphics` or `embedded_charts::heapless` by path (the examples depend on the crates directly), so the re-exports serve a documented-but-unused purpose: avoiding version skew.

## 3. Proposed v1.0.0 surface

Principles: (1) a small prelude with a stable meaning, (2) one canonical path per item, (3) experimental or unmeasured code is not public, (4) one error type that is `non_exhaustive` and feature-independent.

### 3.1 Prelude (keep)

- Traits: `Chart`, `ChartBuilder`, `StylableChart`, `DataSeries`, `DataPoint`, `TimeProvider` is *not* included (rarely used).
- Per-feature chart types and their `Builder` and `Style`: `LineChart`, `CurveChart`, `BarChart`, `PieChart`, `ScatterChart`, `GaugeChart`, `HeatmapChart`, `BoxPlotChart`, plus `Margins`.
- Data: `Point2D`, `StaticDataSeries`, `MultiSeries`, `DataBounds`.
- Style: `LineStyle`, `FillStyle`, `BorderStyle`, `ColorPalette`, `Theme`.
- Errors: `Error` (name TBD, see 3.3) and `Result`.
- Macros `data_points!` (only at crate root; drop the prelude re-export).
- Colours: `BinaryColor`, `Rgb565` (keep: used constantly), but **not** the `embedded_graphics::prelude::*` glob (replace with the explicit short list `Point`, `Size`, `DrawTarget`, `Drawable`, `Primitive`, `PixelColor`, `RgbColor`, `WebColors` if the usage review confirms it).
- Drop `String`/`Vec` (F3). Users write `heapless::Vec`.

Everything else moves to explicit module paths (`embedded_charts::legend::*`, `axes::*`, `grid::*`, `animation::*`, `data::streaming::*`, `interaction::*`, `time::*`). The prelude then has no `animations`-gated names, resolving F4 except for chart features.

### 3.2 Modules

| Module | Proposal |
|---|---|
| `chart`, `data`, `style`, `layout`, `axes`, `grid`, `legend`, `error`, `time`, `animation`, `interaction`, `dashboard`, `render` (traits only), `math` (types) | stay `pub`; remove the `chart::*` glob in favour of an explicit list per module; keep `chart::<Type>` as the one canonical path and make the per-type modules `pub(crate)` (or keep modules pub and stop re-exporting at `chart::`; pick one). |
| `fluent` | `pub`, but flag as unstable or fold into `prelude`: no users in the repo. Decision in open questions. |
| `heapless_utils`, `memory` | `#[doc(hidden)]` in 0.5 and `pub(crate)` in 1.0 unless users are found (no users). |
| `platform`, `render::optimized` | **Conditional on measurements.** If a measured optimization shows benefit and is wired into a chart or a public trait: keep and document. Otherwise `#[doc(hidden)]` + `#[deprecated]` in 0.x, removed in 1.0. Do not stabilise them in 1.0 either way as they are today. |
| `config`, `VERSION` | keep `VERSION`; fold `config::*` into a single `build_info()`-style or remove (no users). |
| `prelude::{types, constants, quick}` | move out of the prelude: `quick` -> `embedded_charts::quick`, `types` -> `embedded_charts::types` (or remove: aliases of the form `Rgb565LineChart` are trivial); `constants` -> remove or make associated consts on `Margins`/`Size`. |

### 3.3 Error type design

Replace the five enums and five aliases with:

```rust
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    // data
    BufferFull, InsufficientData, InvalidData, IndexOutOfBounds, SeriesNotFound,
    // config / layout
    InvalidConfiguration, InvalidRange, InsufficientSpace,
    // render
    Render(RenderKind),   // Drawing | Text | Clipping | ColorConversion
    // feature-independent: the animation variants always exist, never gated
    Animation(AnimationKind),
}
pub type Result<T> = core::result::Result<T, Error>;
impl core::error::Error for Error {}
```

Points: one enum; `#[non_exhaustive]` so adding variants is non-breaking; no feature-gated variant (F4); `core::error::Error` unconditionally (F9); `ErrorContext` dropped (it is the only reason `DataError` is not a plain `Copy` enum of a few bytes) or kept as an optional `Display`-only detail behind a method `fn context(&self) -> Option<&ErrorContext>` if the detail is still wanted: open question. Keep `ChartError`/`ChartResult` as deprecated aliases for one 0.x release (`pub type ChartError = Error;`) so that 90% of the usage (examples: 20 files for `ChartError`, 30 for `ChartResult`) keeps compiling. `DataError`, `LayoutError`, `RenderError` become deprecated type aliases only where a variant mapping is unambiguous; otherwise removed. Real `From<DrawTarget::Error>` is not proposed because the error type is not `Copy`; keep `Render(RenderKind::Drawing)` mapping done by `map_err`.

Alternative (smaller change): keep `ChartError` as the only public error, make it `#[non_exhaustive]`, remove duplicated variants, make the `Animation` variant ungated, and fold `DataError` etc. into `pub(crate)`. This keeps the name and breaks fewer users. Recommended if the maintainers prefer fewer renames; the table in 4 shows the cost of both.

### 3.4 heapless and embedded-graphics re-exports

Recommendation: **keep** `pub use embedded_graphics; pub use heapless;` at the crate root, with the docs/POLICY.md wording as the justification (they are public dependencies and the re-export guarantees version match). **Remove** the glob and the `String`/`Vec` re-exports from the prelude. A re-export is a promise to follow the dependency's major version, which POLICY.md already says: an upgrade of either crate is a breaking release of embedded-charts. The additional promise that a re-export carries is *no new one*, since the types are already in public signatures. Alternative: drop the root re-exports, require users to depend directly (as every repo example already does); smaller promise but easier version skew. Whichever is chosen, POLICY.md should say it explicitly (this review does not edit POLICY.md).

## 4. What breaks

"Proposed" is the recommended end state. "Who" is based on repo usage plus public-docs assumptions.

| Item | Current path | Proposed | Who is affected |
|---|---|---|---|
| Prelude breadth (legend, axes, grid, streaming, ...) | `prelude::*` | explicit module paths | users of `prelude::*` who use those names (examples: legend/axes/grid users; 36 example files import the prelude, few use these names) |
| `String`, `Vec` | `prelude::{String, Vec}` | removed; use `heapless::{String, Vec}` | users relying on heapless types from the prelude (README/examples: no direct uses found by grep, but check) |
| `embedded_graphics::prelude::*` glob | `prelude::*` | explicit short list | every example that uses `Point`, `Size`, `DrawTarget` through our prelude |
| `types`, `constants`, `quick` | `prelude::types::*` etc. | `embedded_charts::{types,quick}` or removed | tests (3 files use `types`); no examples |
| `fluent_quick`, `FluentChart`, `ChartPreset` | `prelude::*` | `embedded_charts::fluent::*` | none in repo |
| `HeaplessPool`, `CircularBuffer`, `HeaplessConfig`, `sizes`, `string`, `vec`, `heapless_string!`, `heapless_vec!` | `prelude::*`, `heapless_utils::*` | hidden/`pub(crate)` | none in repo |
| `ChartMemoryManager`, `LabelStorage`, `MemoryStats`, ... | `prelude::*`, `memory::*` | hidden/`pub(crate)` | 1 test |
| `ChartError` | `error::ChartError`, `prelude` | alias of `Error` (deprecated), then removed | 20 example files, 14 test files, README (4 lines) |
| `ChartResult` | `error::ChartResult`, `prelude` | alias of `Result` (deprecated) | 30 example files, 9 tests, README (8 lines) |
| `DataError` + `DataResult` | `error::`, `prelude` | folded into `Error` | tests (8 files) |
| `LayoutError`, `RenderError` + results | `error::`, `prelude` | folded into `Error` | tests (1-2 files) |
| `AnimationError` + result | `error::`, `prelude` (`animations`) | folded into `Error` (ungated) | 1 test |
| `DataErrorKind`, `ErrorContext` | `error::` | removed | 1 test each |
| Matching on `ChartError` variants | `ChartError::ConfigurationError`, `::RenderingError`, `::MemoryFull`, `::LayoutError(_)`, ... | renamed/merged | anyone matching exhaustively; `#[non_exhaustive]` makes later changes safe |
| `std::error::Error` gate | `cfg(feature="std")` | `core::error::Error` always | nobody breaks; additive |
| `chart::<module>::X` vs `chart::X` | both | only `chart::X` | users who import `chart::line::LineChart` etc. (not in repo greps beyond a few tests, check) |
| `platform::*` | `embedded_charts::platform` | hidden + deprecated, or removed after measurement | `examples/platform_optimized_chart.rs`, `tests/platform_tests.rs`, platform benches |
| `render::optimized::*`, `render::{OLED,TFT,EPaper}Renderer`, `OptimizedRenderer`, `DisplayType` | `render::`, `render::optimized` | same condition | 2 benches |
| `config::*` | `embedded_charts::config` | removed or merged | none |
| `math::{Math, Number}` at the crate root | `embedded_charts::{Math, Number}` | keep at `math::` only | 1 example, 1 test, 1 bench use `Number` |
| `pub use embedded_graphics`, `pub use heapless` | crate root | keep (recommended) | nobody if kept |

## 5. Migration note (for users, draft)

Do it in a 0.x release first, so users get warnings before 1.0:

1. **0.5 (additive + deprecations).** Add `Error`, `Result`, `ErrorKind` types. Mark `ChartError`, `ChartResult`, `DataError`, `LayoutError`, `RenderError`, `AnimationError` and the result aliases `#[deprecated(since = "0.5.0", note = "use embedded_charts::error::Error")]` (aliases make this a pure rename for most code). Mark the prelude names to be removed with `#[deprecated]` where Rust allows it. Note `#[deprecated]` does not fire on a `pub use` of a deprecated item in all cases, so for glob-prelude removals the practical mechanism is a documented "prelude v2" module: add `embedded_charts::prelude::v1` containing the proposed narrow set, keep the wide `prelude` as is, and mark the wide one deprecated in docs. Mark `heapless_utils`, `memory`, `platform`, `render::optimized` `#[doc(hidden)]` (and `#[deprecated]` on the public structs) so they stay usable.
2. **0.6 (warnings are errors in CI for the repo).** Examples/tests/README move to the new paths. `std::error::Error` impls move to `core::error::Error`.
3. **1.0.** Delete the deprecated items and swap `prelude` to the narrow set; `v1` stays as an alias for one release.

Old to new:

| Old | New |
|---|---|
| `use embedded_charts::prelude::*;` | unchanged for chart/data/style/error names; add `use embedded_charts::{legend::*, axes::*, grid::*};` for those, `use embedded_charts::animation::*;` etc. |
| `ChartError`, `ChartResult<T>` | `embedded_charts::error::{Error, Result}` (or the prelude names) |
| `DataError::BufferFull { .. }` | `Error::BufferFull` |
| `ChartError::RenderError(RenderError::DrawingFailed)` | `Error::Render(RenderKind::Drawing)` |
| `ChartError::ConfigurationError` | `Error::InvalidConfiguration` |
| `String`, `Vec` from the prelude | `use heapless::{String, Vec};` (or `embedded_charts::heapless::...`) |
| `prelude::quick::*`, `prelude::types::*` | `embedded_charts::{quick, types}` |
| `chart::line::LineChart` | `chart::LineChart` |
| `embedded_charts::config::*` | removed: use `cfg!(feature = ...)` |

## 6. Open questions

1. **Platform / optimized renderer fate.** Depends on the board measurements (hardware/MEASURING.md); until they exist, mark only, do not remove.
2. **One error enum (3.3) or keep `ChartError` as the single public error?** The second is cheaper for users.
3. **`ErrorContext`:** drop, or keep as optional detail? It makes `DataError` struct-like and bigger on 24 KiB parts; check `size_of::<DataError>()` before deciding.
4. **`chart::*` shape:** keep the type-per-module `pub mod`s or hide them?
5. **`fluent`, `dashboard`, `legend`:** unused in the repo (fluent/legend) or used by one example (dashboard). Are they supported API for 1.0 or should they be `unstable`/feature-gated?
6. **Feature-gated enum variants:** the proposal removes `ChartError::AnimationError`'s gate. Alternatively gate nothing and accept that unused variants exist in no_std builds.
7. **Re-exporting `embedded_graphics`/`heapless`:** keep (recommended) or drop; POLICY.md should state the decision.
8. **Is a `#[deprecated]` re-export honoured?** Verify on MSRV 1.88 how the lint behaves for glob/prelude paths; the plan in section 5 assumes a `prelude::v1` module instead of deprecating names in a glob.
9. **Counting method.** Usage counts here are name greps, not resolved paths; re-run on the integration tip with `cargo public-api` (or `cargo doc --document-private-items` diff) to get the exact surface.

### Dependency on plans #707 and #709

Both plans change `src/` (charts, render, platform, data, axes, grid, math). Items they may add, rename or remove will change the inventory in 1.1-1.2 and the tables in 4; in particular chart type names in the prelude, the `render`/`platform` modules (F7) and `math::{Math, Number}`. Nothing in this proposal should be carried out until both have landed; then re-run the greps and update the commit hash at the top.

### Changelog wording (for the later changelog item)

`docs: add docs/API_REVIEW.md, a proposal to narrow the prelude and consolidate the error types for 1.0.0 (no API change).`

---

# Part 2: Decisions for plan #713 (binding for the narrowing steps)

Part 1 above (sections 1-6) is the proposal written for plan #711. This part is the decision table that the plan #713 steps (errors-narrow, prelude-slim, lib-internals, api-verify) follow mechanically. Where the two differ, this part wins for those steps:

- **One error type.** Part 2 takes the "smaller change" of section 3.3. `ChartError`/`ChartResult` stay the main error. There is no new `Error` and no deprecation cycle. `DataError`, `LayoutError` and `RenderError` stay as types because they appear in public signatures (`StaticDataSeries::push -> DataResult`, `ChartLayout::with_* -> LayoutResult`, the `render` renderers `-> RenderResult`). Their dead variants go.
- **Breaking changes are made directly in 0.x** and listed under `## [Unreleased]` / `### Breaking changes` in docs/CHANGELOG.md, as docs/POLICY.md asks.
- **Files owned by other plans are not touched.** A variant that is built in those files stays. A prelude name that a doctest in those files needs stays. Both are listed in section 11.

Snapshot: commit `daddf77` (tip of `main`). `src/lib.rs`, `src/prelude.rs` and `src/error.rs` are byte-identical to `0bc54ab`, which Part 1 used, so its line numbers still hold.

## 7. Tooling

| What | Value |
|---|---|
| Listing tool | `public-api` 0.53.0, the library behind `cargo-public-api` 0.53.0 (newest on crates.io), through a 15-line wrapper, `$CONNECTED_DEPS_DIR/public-api-list` |
| Why a wrapper | `cargo install --locked cargo-public-api` fails on this image: its `curl` -> `openssl-sys` dependency needs the OpenSSL headers, which are not installed. Its listing code is the `public-api` crate, which has no network or OpenSSL dependency. The wrapper calls `public_api::Builder::from_rustdoc_json(..).omit_blanket_impls(true).omit_auto_trait_impls(true).build()` and prints every item with `{item}`. That is the same output as `cargo public-api -ss` (`--simplified --simplified`). |
| rustdoc JSON | `rustc 1.102.0-nightly (fb83c26bd 2026-12-12)`, installed with `rustup toolchain install nightly --profile minimal`. JSON format version 61, which matches `rustdoc-types` 0.61 used by `public-api` 0.53. |
| Baselines | `docs/api/public-api-default.txt` (10180 items: 251 under `prelude::`, 85 modules) and `docs/api/public-api-all-features.txt` (13078 items: 276 under `prelude::`, 97 modules). Each file starts with a `#` header that names the commit and the commands. |

Commands (run from the repository root; `CARGO_TARGET_DIR` may point anywhere):

```sh
# one-off: the wrapper (Cargo.toml: public-api = "=0.53.0"; src/main.rs as described above)
cargo build --release --manifest-path "$CONNECTED_DEPS_DIR/public-api-list/Cargo.toml"
P="$CONNECTED_DEPS_DIR/public-api-list/target/release/public-api-list"

cargo +nightly rustdoc --lib -- -Z unstable-options --output-format json
"$P" target/doc/embedded_charts.json > public-api-default.body
cargo +nightly rustdoc --lib --all-features -- -Z unstable-options --output-format json
"$P" target/doc/embedded_charts.json > public-api-all-features.body
```

To diff against the baseline later, drop the 8 header lines: `diff <(tail -n +9 docs/api/public-api-default.txt) public-api-default.body`. If the OpenSSL headers are present, `cargo public-api -ss` and `cargo public-api -ss --all-features` give the same listing.

Usage counts below come from name greps over `examples/`, `tests/`, `benches/` and README.md. "via prelude" counts files that mention the name and also import `embedded_charts::prelude`. "any" counts every file that mentions the name. Like Part 1, they are name matches, not resolved paths. So for traits (whose methods are used without naming the trait), the compile in step 12 decides.

Decision words: **keep** = stays public, unchanged in shape. **keep (narrowed)** = the line stays, but some names leave it (they are listed). **hide** = `#[doc(hidden)]`, or `pub(crate)` where nothing outside the crate uses it. **remove** = deleted from that path. For prelude rows, "remove" means "remove from the prelude"; the item stays at its module path unless section 9 or 10 says otherwise.

## 8. Decisions: `src/prelude.rs`

### 8.1 The 53 `pub use` lines

| # | Line | `pub use` (gate) | Usage: via prelude / any | Decision | Reason |
|---|---|---|---|---|---|
| 1 | 128 | `math::{Math, Number, NumericConversion}` | `Math` 1/2, `Number` 1/2, `NumericConversion` 0/0 | remove | These are math-backend internals. A chart user passes `f32`/`Point2D`. If needed, the path is `embedded_charts::math::*`. |
| 2 | 131 | `chart::traits::{Chart, ChartBuilder, ChartConfig, IncrementalChart, Margins, StylableChart}` | `Chart` 30/53, `ChartBuilder` 1/19, `ChartConfig` 14/37, `Margins` 14/21, other two 0/0 | keep (narrowed): keep `Chart`, `ChartBuilder`, `ChartConfig`, `Margins`; remove `IncrementalChart`, `StylableChart` | `Chart::draw` and `ChartBuilder::build` are trait methods that every example calls, so those two traits must be in scope. `ChartConfig` and `Margins` go into every `draw`/builder call. `IncrementalChart` and `StylableChart` have no users. |
| 3 | 136 | `chart::traits::{AnimatedChart, StreamingChart}` (`animations`) | 1/2, 0/0 | remove | Feature-shaped prelude (Part 1 F4), and almost unused. Path: `chart::traits::*`. |
| 4 | 138 | `chart::traits::{AxisChart, LegendChart}` | 0/1, 0/0 | remove | Setter traits for axes and legends. Nobody names them. If a method call (`set_legend`, `legend_size`, `set_x_axis`) breaks, add `use embedded_charts::chart::traits::...` at that call site. |
| 5 | 141 | `legend::{BackgroundStyle, ... TextStyle}` (24 names) | `StandardLegendBuilder` 16/16, `StandardLegendRenderer` 16/16, `LegendOrientation` 15/15, `PositionCalculator` 7/7, `Legend` 3/3, `LegendAlignment`/`LegendMargins`/`StandardLegend` 2/2, the other 16 names 0/0 | remove | Legends are an add-on with their own 31-name module. The examples that draw a legend use renderer internals (`StandardLegendRenderer`, `PositionCalculator`). One `use embedded_charts::legend::{...};` line per file replaces this. |
| 6 | 149 | `legend::types::{CompactLegendEntry, CustomLayoutParams, CustomLegendEntry, MarkerShape as LegendMarkerShape, MarkerStyle as LegendMarkerStyle, StandardLegendEntry, SymbolShape}` | `SymbolShape` 2/2, others 0/0 | remove | Same as row 5. The `as` renames also exist only to avoid clashes inside the prelude. |
| 7 | 154 | `legend::position::LegendPosition as LegendPos` | 16/16 | remove | Same as row 5. The alias exists only because of a clash with `layout::LegendPosition`. Outside the prelude, users write `legend::LegendPosition`. Keep the `LegendPos` alias only if line 409 of `src/chart/line.rs` or a board crate needs it (section 11). |
| 8 | 157 | `axes::{AxisConfig, ... TickStyle}` (11 names) | `LinearAxis` 1/7, `AxisOrientation` 1/8, `AxisPosition` 1/7, rest 0/x | remove | Axes are configured through their own module. The prelude name `TickStyle` also clashes with the gauge `TickStyle` (hence `GaugeTickStyle`). |
| 9 | 162 | `axes::builder::presets` | 4/5 | remove | A module in the prelude. Path: `axes::presets`, which `axes` already re-exports. |
| 10 | 164 | `axes::traits::{Axis, AxisRenderer, Tick, TickGenerator}` | `Axis` 1/5, rest 0/x | remove | Axis implementation traits. The compile in step 12 decides whether a call site needs the trait in scope. |
| 11 | 167 | `axes::range::{calculate_nice_range, calculate_nice_ranges_from_bounds, calculate_nice_ranges_separate_config, RangeCalculationConfig}` | 0/0, 1/1, 0/0, 1/1 | remove | Helper functions. Path: `axes::range::*`. |
| 12 | 173 | `grid::{CustomGrid, ... TickBasedGridBuilder}` (16 names) | `GridSystem` 2/4, `GridSpacing` 1/4, rest 0/x | keep (narrowed) **for now**: keep only `GridSpacing` and `LinearGrid`; remove the other 14 | Grids have their own module. `LinearGrid` and `GridSpacing` stay **only** because the doctest at `src/chart/line.rs:409` (plan #709) uses them through the prelude. Remove them when that doctest imports them itself (section 11, D1). |
| 13 | 179 | `grid::traits::{DefaultGridRenderer, Grid, GridConfiguration, GridOrientation, GridRenderer}` | `Grid` 3/7, rest 0/x | keep (narrowed) **for now**: keep only `GridOrientation`; remove the other 4 | Same doctest as row 12 (D1). |
| 14 | 183 | `grid::traits::TickAlignedGrid` | 0/2 | remove | Implementation trait. |
| 15 | 187 | `chart::{LineChart, LineChartBuilder, LineChartStyle, MarkerShape, MarkerStyle}` (`line`) | `LineChart` 24/39, `MarkerStyle` 7/13, `MarkerShape` 5/11 | keep | A chart type, its builder, its style, and the marker types passed to the builder. |
| 16 | 190 | `chart::{CurveChart, CurveChartBuilder}` (`line`) | 6/7, 1/2 | keep | A chart type and its builder. |
| 17 | 193 | `math::interpolation::{InterpolationConfig, InterpolationType}` (`line`) | 2/5, 5/8 | keep | Passed to `CurveChartBuilder::interpolation_type` / `subdivisions`. |
| 18 | 196 | `chart::{AnimatedLineChart, AnimatedLineChartBuilder}` (`line`+`animations`) | 1/2, 0/0 | remove | Gated on `animations`, which `std` turns on. So the default prelude differs from the no_std one (F4). Path: `chart::AnimatedLineChart`. |
| 19 | 199 | `chart::{BarChart, BarChartBuilder, BarChartStyle, BarOrientation}` (`bar`) | 12/17, 0/0, 0/1, 0/3 | keep | A chart type, its builder and style, and a builder parameter. |
| 20 | 202 | `chart::{AnimatedBarChart, AnimatedBarChartBuilder}` (`bar`+`animations`) | 0/1, 0/0 | remove | Same as row 18. |
| 21 | 205 | `chart::bar::BarWidth` (`bar`) | 7/12 | keep | A builder parameter. |
| 22 | 208 | `chart::{PieChart, PieChartBuilder, PieChartStyle}` (`pie`) | 12/16 | keep | A chart type, its builder and its style. |
| 23 | 211 | `chart::{CollisionSettings, ... SizeScaling}` (`scatter`, 11 names) | `ScatterChart` 7/9, `PointShape` 5/7, `ColorMapping*` 3/3, `Collision*`/`Size*` 2/2 | keep | A chart type, its builder and style, and the builder parameters. |
| 24 | 217 | `chart::{ArcStyle, ... ValueRange}` (`gauge`, 12 names) | `GaugeChart` 5/5, `GaugeType` 3/3, `NeedleShape` 2/2, rest 0/0 | keep | A chart type, its builder and style, and the builder parameters. `TickStyle as GaugeTickStyle` keeps its alias. Once row 8 is gone the clash is gone, but renaming is not part of this step. |
| 25 | 223 | `chart::stacked::{AnimatedStackedBarChart, AnimatedStackedBarChartBuilder, AnimatedStackedLineChart, AnimatedStackedLineChartBuilder, StackedBarWidth, StackedData}` (`stacked-charts`) | 2/3, 0/0, 1/2, 0/0, 1/2, 2/3 | keep | These are the only stacked chart types. Gated on a chart feature, not on `animations`. |
| 26 | 229 | `chart::{ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData, HeatmapStyle}` (`heatmap`) | 2/2 each | keep | A chart type, its builder and style, and its data. The module belongs to plan #707 (section 11, D4). |
| 27 | 232 | `chart::{BoxPlotChart, ... BoxWidth}` (`box-plot`) | 2/2 each | keep | Same as row 26. |
| 28 | 237 | `chart::{ErrorBarData, ... ErrorValue}` (`error-bars`) | 2/2 each | keep | Same as row 26. |
| 29 | 242 | `interaction::{draw_highlight, find_nearest_point, DataViewport, HighlightStyle, HitResult}` (`interaction`) | 2/2, 2/2, 2/2, 2/2, 1/1 | keep **for now** | Not a chart type, so the target is `interaction::*` only. But plan #707 still owns `src/interaction.rs` and its examples and tests. Decide when #707 lands (D4). |
| 30 | 247 | `data::{calculate_bounds, ... TimestampedPoint}` (12 names) | `Point2D` 40/75, `StaticDataSeries` 40/69, `DataBounds` 5/6, `DataSeries` 1/12, `MultiSeries` 1/2, `DataPoint` 0/5, the rest 0/x | keep (narrowed): keep `DataBounds`, `DataPoint`, `DataSeries`, `MultiSeries`, `Point2D`, `StaticDataSeries`; remove `calculate_bounds`, `calculate_multi_series_bounds`, `FloatBounds`, `IntBounds`, `IntPoint`, `TimestampedPoint` | The kept names are what you need to feed a chart. `DataSeries` and `DataPoint` are traits whose methods (`iter`, `len`, `x`, `y`) are called everywhere. Bounds helpers and other point types have module paths. |
| 31 | 253 | `data::SlidingWindowSeries` (`animations`) | 2/3 | remove | Feature-shaped (F4). Path: `data::SlidingWindowSeries`. |
| 32 | 257 | `data::streaming::{ChartInstance, ... UnifiedStreamingBuffer}` (`animations`, 20 names) | at most 1/1 each, 13 names 0/0 | remove | Streaming pipeline internals (metrics, sync state). Path: `data::streaming::*`. |
| 33 | 265 | `style::{BorderStyle, ColorInterpolation, ColorPalette, ColorUtils, FillPattern, FillStyle, LineCap, LineJoin, LinePattern, LineStyle, StrokeStyle}` | `LineStyle` 1/7, `FillStyle` 1/5, `BorderStyle` 1/6, `LinePattern` 1/3, `StrokeStyle` 0/2, `ColorPalette` 0/1, rest 0/1 | keep (narrowed): keep `BorderStyle`, `ColorPalette`, `FillStyle`, `LinePattern`, `LineStyle`, `StrokeStyle`; remove `ColorInterpolation`, `ColorUtils`, `FillPattern`, `LineCap`, `LineJoin` | The kept ones are the style types that builders take. The removed ones are a colour-math trait, a utility struct and fine-grained line options. |
| 34 | 271 | `style::themes::Theme` | 2/2 | keep | A style type that builders and `quick` use. |
| 35 | 274 | `style::rgb565_palettes` (`color-support`) | 0/1 | remove | A module in the prelude. Path: `style::rgb565_palettes`. |
| 36 | 277 | `layout::{ChartLayout, ComponentPositioning, Viewport}` | 0/1, 0/1, 0/4 | remove | Layout internals that charts use themselves. |
| 37 | 280 | `render::{ChartRenderer, ClippingRenderer, EnhancedChartRenderer, PrimitiveRenderer}` | 0/3, 0/1, 0/1, 0/1 | remove | Render primitives. Path: `render::*`. |
| 38 | 285 | `render::AnimationFrameRenderer` (`animations`) | 0/1 | remove | Render primitive, and feature-shaped. |
| 39 | 287 | `render::text::TextRenderer` | 0/1 | remove | Render primitive. |
| 40 | 290 | `memory::{ChartMemoryManager, FixedCapacityCollections, LabelStorage, ManagedSlidingWindow, MemoryStats}` | 0/1 each | remove | Memory pools are internals. The module becomes hidden (section 9, row `memory`). |
| 41 | 295 | `error::{ChartError, ChartResult, DataError, DataResult, LayoutError, LayoutResult, RenderError, RenderResult}` | `ChartError` 21/30, `ChartResult` 32/39, the other six 0/x | keep (narrowed): keep `ChartError`, `ChartResult`; remove the other six | Chart code returns `ChartResult`, and `?` converts `DataError` through `From`, so users rarely name the sub-errors. They stay at `error::*`. |
| 42 | 301 | `error::{AnimationError, AnimationResult}` (`animations`) | 0/1, 0/1 | remove | The types are removed in section 10. |
| 43 | 305 | `animation::{ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator, Progress, StreamingAnimator, TimeBasedProgress}` (`animations`) | `ChartAnimator` 7/10, `EasingFunction` 6/9, `Progress` 4/6, `TimeBasedProgress` 4/5, rest at most 2 | remove | Feature-shaped (F4). Animation users add `use embedded_charts::animation::*;`. |
| 44 | 311 | `time::{ManualTimeProvider, Microseconds, Milliseconds, MonotonicTimeProvider, TimeProvider}` | `ManualTimeProvider` 3/4, `MonotonicTimeProvider` 1/1, rest 0/0 | remove | Only animation and streaming code uses these. Path: `time::*`. |
| 45 | 316 | `time::StdTimeProvider` (`std`) | 1/1 | remove | Same as row 44, and feature-shaped. |
| 46 | 319 | `fluent::quick as fluent_quick` | 0/0 | remove | Unused. It is a module in the prelude, and it duplicates `prelude::quick`. |
| 47 | 320 | `fluent::{Chart as FluentChart, ChartPreset}` | 0/0, 0/0 | remove | Unused. The renamed `Chart` exists only to avoid a clash with the `Chart` trait. |
| 48 | 323 | `embedded_graphics::{pixelcolor::{BinaryColor, Rgb565}, prelude::*, primitives::{Circle, Line, Rectangle}}` | `Rgb565` 40 files via prelude (16 of them do not import embedded-graphics at all), `Rectangle` 32 (6), `Size` 30 (6), `Point` 29 (4), `Circle` 11 (4), `DrawTarget` 12 (2), `Line` 9 (2) | keep (narrowed): keep `BinaryColor`, `Rgb565`, `Circle`, `Line`, `Rectangle`; replace the `prelude::*` glob with exactly `geometry::{Point, Size}`, `draw_target::DrawTarget`, `Drawable`, `pixelcolor::{PixelColor, RgbColor, WebColors}` | Users need the colour types and the geometry types, and `Rgb565::RED` / `Rgb565::CSS_*` only resolve with the `RgbColor` / `WebColors` traits in scope. A glob of another crate's prelude puts every upstream addition into our semver surface (F2). If the compile in step 12 needs another name from `embedded_graphics::prelude`, add that one name explicitly and record it. |
| 49 | 330 | `heapless::{String, Vec}` | `Vec` 6/32, `String` 0/4 | remove | Under the default `std` feature, these shadow std's `String`/`Vec` for every `use prelude::*` user (F3). Users write `heapless::Vec` (or `embedded_charts::heapless::Vec`). |
| 50 | 333 | `heapless_utils::{sizes, string, vec, CircularBuffer, HeaplessConfig, HeaplessPool}` | 0/0 for the types. `sizes`/`string`/`vec` match only std and heapless paths. | remove | The module is removed (section 9). The modules named `string`/`vec` also shadow nothing useful. |
| 51 | 336 | `crate::{heapless_string, heapless_vec}` | 0/0 | remove | The macros are removed together with `heapless_utils` (section 9). |
| 52 | 632 | `chart_config` (macro, `#[macro_export]`) | 0/0 | remove from the prelude; the macro stays at `embedded_charts::chart_config!` | No users. The crate root is already its canonical path, so the prelude copy is a second path (F1). |
| 53 | 634 | `data_points` (macro, `#[macro_export]`) | 2/2, README 6 lines, `src/chart/bar.rs` doctest | keep | It is the shortest way to build a `StaticDataSeries`. The `bar.rs` doctest (plan #709) uses it through the prelude. |

### 8.2 Inline modules of the prelude

| Item | Lines | Usage | Decision | Reason |
|---|---|---|---|---|
| `pub mod types` (`Rgb565LineChart`, `Rgb565LineChartBuilder`, `Rgb565CurveChart`, `Rgb565CurveChartBuilder`, `StandardDataSeries`, `StandardMultiSeries`, `StandardColorPalette`, `StandardSlidingWindow`, `StandardMemoryManager`, `StandardLabelStorage`) | 339-393 | 3 test files, 0 examples, `quick::data_series_from_tuples` | remove | These are one-line aliases (`LineChart<Rgb565>`), and two of them name memory internals. The "not yet implemented" comment block goes with it. Tests that use them write the generic type out. |
| `pub mod constants` (`DEFAULT_MARGINS`, `MINIMAL_MARGINS`, `DEFAULT_GRID_SPACING`, `FINE_GRID_SPACING`, `COARSE_GRID_SPACING`) | 396-423 | 0 | remove | No users. `Margins::all(10)` / `Margins::all(5)` and `Size::new(..)` say the same thing. |
| `pub mod quick` (`line_chart`, `professional_line_chart`, `curve_chart`, `professional_curve_chart`, `data_series_from_tuples`, 10 `*_colors`, 10 `*_theme`) | 426-573 | 0 | remove | No users. It duplicates `LineChart::builder()`, `Theme::*()` and `rgb565_palettes::*()`, and `fluent::quick` covers the same ground. A prelude should not hold functions. |

## 9. Decisions: `src/lib.rs`

| Item | Line | Usage (examples / tests / benches / README, from Part 1) | Decision | Reason |
|---|---|---|---|---|
| `pub mod math` | 368 | 1 / 3 / 2 / 1 | keep | `Number` and the interpolation types appear in public signatures. |
| `pub mod chart` | 371 | 13 / 19 / 6 / 1 | keep | Core. The `chart::*` glob re-exports (Part 1, 1.4) are not part of this step: their files are mostly owned by #709/#707 (D5). |
| `pub mod data` | 372 | 12 / 27 / 6 / 2 | keep | Core. |
| `pub mod fluent` | 373 | 0 / 0 / 0 / 0 | keep | It is a user-facing API, not an internal helper, so it stays. It leaves the prelude (rows 46-47). Whether it is supported in 1.0 is Part 1 open question 5. That question is not part of this step. |
| `pub mod layout` | 374 | 5 / 1 / 0 / 0 | keep | `ChartLayout` returns `LayoutResult` and is used by the dashboard. |
| `pub mod render` | 375 | 1 / 2 / 2 / 0 | keep | It contains `render::aa` (`anti-aliasing`) and the renderer traits. `render::optimized` is plan #711's (D3). |
| `pub mod style` | 376 | 1 / 9 / 0 / 1 | keep | Core. |
| `pub mod grid` | 379 | 0 / 5 / 0 / 0 | keep | It appears in `LineChart::set_grid(Option<GridSystem<C>>)`. |
| `pub mod animation` (`animations`) | 383 | 2 / 2 / 0 / 1 | keep | It is the public animation API, and leaves the prelude (row 43). |
| `pub mod time` | 386 | 14 / 6 / 3 / 1 | keep | Animation and streaming users need a `TimeProvider`. |
| `pub mod axes` | 388 | 1 / 13 / 0 / 0 | keep | It appears in the line/scatter `AxisChart` impls. |
| `pub mod legend` | 390 | 0 / 0 / 0 / 0 by path, 16 examples via the prelude | keep | Rows 5-7 move these users to the module path. |
| `pub mod memory` | 393 | 0 / 1 (`tests/memory_comprehensive.rs`) / 0 / 0 | hide: `#[doc(hidden)] pub mod memory`, plus `pub use crate::memory::MemoryStats;` in `src/data/streaming.rs` | These are internal pools. `pub(crate)` is not possible because `UnifiedStreamingBuffer::memory_stats() -> &MemoryStats` (`src/data/streaming.rs:156`) is public, and because the integration test uses the module. The re-export gives `MemoryStats` a documented path. |
| `pub mod platform` | 396 | 1 / 1 / 1 / 0 | keep **for now** | Owned by plan #711 (the measure-or-remove decision). See D3. |
| `pub mod heapless_utils` | 399 | 0 / 0 / 0 / 0. Nothing in `src/` outside the file uses it, and no other crate either. | remove: delete `src/heapless_utils.rs`, the `pub mod`, and its two `#[macro_export]` macros (`heapless_string!`, `heapless_vec!`) | It is dead code. `pub(crate)` would trip `dead_code`, and so `clippy -D warnings`. The macros expand to `$crate::heapless_utils::...`, so they cannot outlive the module. |
| `pub mod dashboard` | 402 | 1 / 1 / 0 / 1 | keep | It has a user-facing layout API, an example and README text. |
| `pub mod prelude` | 405 | 36 / 6 / 3 / 13 | keep | Narrowed per section 8. |
| `pub mod error` | 408 | 20 / 15 / 0 / 4 | keep | Narrowed per section 10. |
| `pub mod interaction` (`interaction`) | 412 | 1 / 1 / 0 / 0 | keep | Owned by plan #707 (D4). |
| `pub use embedded_graphics` | 415 | 0 by path | keep | docs/POLICY.md names it as the version-matched way to reach a public dependency. |
| `pub use heapless` | 416 | 0 by path | keep | Same as above, and it is needed once row 49 drops `String`/`Vec` from the prelude. |
| `pub use math::{Math, Number}` | 419 | 0 by the root path (`embedded_charts::Number`); `math::Number` 1 / 1 / 1 | remove | It is a second path for `math::Math` / `math::Number` (F1), and nobody uses the root path. |
| `pub const VERSION` | 422 | 0 | keep | Cheap, conventional and stable. |
| `pub mod config` | 425 | 0 | keep (narrowed): keep `has_std`, `has_floating_point`, `has_fixed_point`, `has_integer_math`, `has_animations`, `math_backend`; remove `system_category` | It is the only way a downstream crate can see which math backend won the feature precedence across its dependency graph, and 0.4.0 documented it (CHANGELOG 0.4.0, "The `config::*` helpers now report the active backend"). `system_category()` returns labels ("minimal", "balanced", ...) that are defined nowhere else. |
| `#[macro_export] data_points!` / `chart_config!` (defined in `src/prelude.rs`) | 576 / 605 | 2 / 0 | keep both at the crate root | Only their prelude re-exports change (rows 52-53). |

## 10. Decisions: `src/error.rs`

"Built in" lists the files outside `error.rs` that construct the item. Files marked * belong to other plans and cannot change here. All four enums that remain get `#[non_exhaustive]`. Inside the crate that changes nothing. In `tests/`, `examples/` and `benches/` (separate crates), any exhaustive `match` needs a `_ =>` arm.

### 10.1 Types

| Item | Line | Decision | Reason |
|---|---|---|---|
| `ErrorContext` (struct: `operation`, `hint`, `numeric_context`; `new`, `with_numeric`) | 82-111 | remove | Only `tests/error_comprehensive.rs` reads it, and no code in `src/` reads `ctx.*`. It is 48 of the 56 bytes of `DataError` on x86-64. It makes `ChartError` 56 bytes on x86-64 (about 28 bytes on 32-bit MCUs), and every `ChartResult<()>` carries that on the stack (measured with `size_of` against `daddf77`, `integer-math,line`). Without it, `ChartError` is 2 bytes. |
| `ChartError` | 145 | keep, `#[non_exhaustive]`. Variants per 10.2. | It is the main error, used by 20 example files, 14 test files and the README. |
| `DataError` | 231 | keep, `#[non_exhaustive]`, unit variants only (no `{ context }`). Variants per 10.3. | It appears in public signatures (`DataResult` from `StaticDataSeries::push`, `grid::types::...::add_line`, the `data::*` helpers). |
| `DataErrorKind` | 368 | remove | Its doc calls it "for backwards compatibility": it is a copy of `DataError`'s variant names. Its only user is `DataError::simple`, which `From<&str>` and one test call. |
| `AnimationError` (`animations`) | 420 | remove | None of its 5 variants is built anywhere in `src/`. Its alias's only user, `StreamingAnimator::update_with_delta` (`src/animation.rs:446`), always returns `Ok(false)`. Removing it also removes the only feature-gated `ChartError` variant (F4). |
| `LayoutError` | 480 | keep, `#[non_exhaustive]`. Variants per 10.4. | `ChartLayout` (`src/layout.rs`) returns it. |
| `RenderError` | 530 | keep, `#[non_exhaustive]`. Variants per 10.5. | `src/render/base.rs` (`ChartRenderer` and friends) returns it. |

### 10.2 `ChartError` variants

| Variant | Built in | Decision | Reason / replacement |
|---|---|---|---|
| `InsufficientData` | line*, bar*, pie*, scatter*, heatmap*, boxplot*, error_bar*, curve, math/interpolation | keep | Widely used. |
| `InvalidRange` | heatmap*, boxplot*, axes/scale, math/interpolation | keep | Distinct meaning (min > max). |
| `InvalidData` | boxplot* (11x), axes/scale; matched in 2 examples | keep | It overlaps `DataError::InvalidDataPoint`, but boxplot* builds it, so it stays (D4). |
| `MemoryFull` | line*, bar*, pie*, scatter*, heatmap*, boxplot*, error_bar*, curve, stacked, dashboard/{grid,simple,layout}, style/gradient, math/interpolation | keep | It overlaps `DataError::BufferFull` (D2), but it is built in 7 files owned by other plans. |
| `RenderingError` | line*, bar*, pie*, scatter*, heatmap*, boxplot*, error_bar*, interaction*, curve, gauge, axes/linear, grid/{mod,traits}, legend/{mod,traits,types} | keep | It is the de-facto render error: the drawing code maps every `DrawTarget` error to it with `map_err`. It becomes the only one once `RenderError(..)` goes. |
| `InvalidConfiguration` | line*, bar*, pie*, scatter*, heatmap*, boxplot*, axes/scale, legend/types, style/gradient | keep | It is the canonical configuration error. |
| `ConfigurationError` | legend/{builder,traits,types,mod}, axes/builder, dashboard/layout; tests/error_comprehensive | remove; replace with `InvalidConfiguration` | Its doc ("more specific configuration error, typically with additional context") describes context it does not carry, so it is a duplicate. None of its builders are in forbidden files. |
| `RenderError(RenderError)` | chart/stacked (3x `RenderError::DrawingFailed`); tests/error_comprehensive | remove; replace with `RenderingError` | `From<RenderError> for ChartError` already maps every `RenderError` to `RenderingError`, so this wrapper is a second way to say the same thing. |
| `LayoutError(LayoutError)` | none (only tests/error_comprehensive) | remove | Never built. `From<LayoutError>` maps to `InvalidConfiguration`, and that stays. |
| `DataError(DataError)` | animation, chart/stacked, data/{ring_buffer,streaming} (and every `?` through `From<DataError>`) | keep | Lossless wrapper, used. |
| `AnimationError(AnimationError)` (`animations`) | none | remove | The type is removed (10.1). A variant that exists only with a feature breaks exhaustive matches when features unify (F4). |

### 10.3 `DataError` variants and helpers

| Item | Built in | Decision | Replacement |
|---|---|---|---|
| `SeriesNotFound { context }`, `SERIES_NOT_FOUND` | none | remove | - |
| `IndexOutOfBounds { context }`, `INDEX_OUT_OF_BOUNDS`, `index_out_of_bounds()` | none | remove | - |
| `ScalingError { context }`, `SCALING_ERROR` | none | remove | - |
| `InvalidDataPoint { context }`, `INVALID_DATA_POINT`, `invalid_data_point()` | data/{bounds,streaming}, memory | keep as unit variant `InvalidDataPoint` | `DataError::INVALID_DATA_POINT`, `DataError::invalid_data_point(..)` and `DataError::InvalidDataPoint { .. }` all become `DataError::InvalidDataPoint` |
| `BufferFull { context }`, `BUFFER_FULL`, `buffer_full()` | animation, chart/stacked, data/{ring_buffer,series,streaming}, grid/types, memory, style/colors, heapless_utils | keep as unit variant `BufferFull` | as above, `DataError::BufferFull` |
| `InsufficientData { context }`, `INSUFFICIENT_DATA`, `insufficient_data()` | data/{aggregation,bounds,series} | keep as unit variant `InsufficientData` | as above, `DataError::InsufficientData` |
| `simple(DataErrorKind)` | `From<&str>` only, plus 1 test | remove | Write the variant. |
| the six associated consts | (above) | remove | Each is now identical to its unit variant. |
| the four constructor fns | (above) | remove | They existed to fill `context`. |

### 10.4 `LayoutError` variants

| Variant | Built in | Decision | Reason |
|---|---|---|---|
| `InsufficientSpace` | layout (6x) | keep | Used. |
| `InvalidConfiguration` | none | remove | Never built, and duplicates `ChartError::InvalidConfiguration`. |
| `PositioningFailed` | none | remove | Never built. |

### 10.5 `RenderError` variants

| Variant | Built in | Decision | Reason |
|---|---|---|---|
| `DrawingFailed` | render/base, chart/stacked (inside the wrapper being removed) | keep | Used by `render::base`. |
| `TextRenderingFailed` | render/base | keep | Used. |
| `ClippingFailed` | none | remove | Never built. |
| `ColorConversionFailed` | none | remove | Never built. |

### 10.6 Aliases, conversions, trait impls

| Item | Line | Decision | Reason |
|---|---|---|---|
| `ChartResult<T>` | 587 | keep | 30 example files. |
| `DataResult<T>` | 590 | keep | In public signatures of `data::*`. |
| `AnimationResult<T>` (`animations`) | 594 | remove | Its type is removed. `StreamingAnimator::update_with_delta` returns `ChartResult<bool>` instead. |
| `LayoutResult<T>` | 597 | keep | `ChartLayout` returns it. |
| `RenderResult<T>` | 600 | keep | `render::base` returns it. |
| `impl From<&str> for DataError` | 553 | remove | It throws the message away and always yields `InvalidDataPoint`, so any `?` on a `&str` error turns silently into a wrong variant. If the compile in step 10 shows a user, keep it and record it. |
| `impl From<DataError> for ChartError` | 561 | keep | Lossless. It is what makes `?` work from data code. |
| `impl From<AnimationError> for ChartError` (`animations`) | 568 | remove | Its type is removed. |
| `impl From<LayoutError> for ChartError` | 574 | keep (maps to `InvalidConfiguration`) | Behaviour unchanged. Its doc should say it is lossy. |
| `impl From<RenderError> for ChartError` | 580 | keep (maps to `RenderingError`) | Same as above. |
| `impl std::error::Error` for `ChartError` / `DataError` / `LayoutError` / `RenderError` (`std`) | 603-628 | keep. `ChartError::source()` keeps only the `DataError` arm. | Moving to `core::error::Error` (stable since 1.81, MSRV is 1.88) would be additive, not a narrowing, so it is not part of this step. It is listed for the planner in the report. |
| `impl std::error::Error for AnimationError` | 620-622 | remove | Its type is removed. |
| `impl Display` for the five enums | 631-742 | keep for the four kept types, drop removed arms and the `AnimationError` impl | Messages of kept variants are unchanged, except that `DataError` loses the context text. |
| `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` on all | - | keep | `Copy` is cheaper still without `ErrorContext`. |

## 11. Deferred changes

These are changes the decisions imply in files the plan #713 steps must not edit. They are for plans #709, #711 and #707, or for whoever narrows after they land.

| Id | Owner | File(s) | What stays now | Change to make later |
|---|---|---|---|---|
| D1 | #709 | `src/chart/line.rs:403-412` (doctest of `LineChart::set_grid`) | Prelude rows 12-13 keep `LinearGrid`, `GridSpacing`, `GridOrientation`. | Add `use embedded_charts::grid::{GridOrientation, GridSpacing, LinearGrid};` to the doctest, then drop the three names from the prelude. |
| D2 | #709 (+#707) | `src/chart/{line,bar,pie,scatter}.rs` (and heatmap/boxplot/error_bar) | `ChartError::MemoryFull` is built for heapless capacity overflow. | The merge I would make: replace `ChartError::MemoryFull` with `ChartError::DataError(DataError::BufferFull)` (via `From`) and remove `MemoryFull`. Only do it after both plans land, so that every builder changes in one commit. |
| D3 | #711 | `src/platform/`, `src/render/optimized.rs`, `src/render/mod.rs:9,24` (re-exports of `optimized::*`) | `pub mod platform`, `pub mod optimized`, the `render::{DisplayType, EPaperRenderer, OLEDRenderer, OptimizedRenderer, TFTRenderer}` re-exports. Neither is in the prelude today. Neither builds an error variant. | Following Part 1 F7: if the board measurements show no benefit, `#[doc(hidden)]` both modules and drop the `render::` re-exports (keep `render::optimized::*` as the one path). `examples/platform_optimized_chart.rs` matches `ChartError::RenderingError`, which stays. |
| D4 | #707 | `src/chart/{heatmap,boxplot,error_bar}.rs`, `src/interaction.rs` and their examples/tests | They build `ChartError::{InsufficientData, InvalidRange, InvalidData, MemoryFull, InvalidConfiguration, RenderingError}`, all kept. Prelude rows 26-29 stay. | (a) Move `interaction::*` out of the prelude (row 29); its 2 example/test users add `use embedded_charts::interaction::*;`. (b) The merge I would make: `ChartError::InvalidData` -> `ChartError::DataError(DataError::InvalidDataPoint)`, since boxplot is its main builder (11x). Then remove `InvalidData`. (c) Builders that report `MemoryFull` follow D2. |
| D5 | #709/#707 | `src/chart/mod.rs` globs `pub use {bar,line,pie,scatter,...}::*` together with `pub mod` of each file | Both paths (`chart::LineChart`, `chart::line::LineChart`) stay. | Part 1 F1/open question 4: pick one path. This needs every chart file to agree on what is `pub`, so it waits until #709 and #707 land. |
| D6 | #709 | `hardware/frdm-mcxa153`, `hardware/m5stack-core-basic` (`use embedded_charts::prelude::*;` plus an explicit `embedded_graphics` import) | - | Name greps show they need `LineChart`/`BarChart`/`PieChart`, `Point2D`, `StaticDataSeries`, `Chart`, `ChartBuilder`, `ChartConfig`, `Margins`, `Rgb565`/`BinaryColor`, `Point`, `Size`, `Rectangle`, `DrawTarget`, all kept. If a build of these crates (outside the workspace) fails after prelude-slim, add the missing import there; prelude-slim does not touch them. |
| D7 | #709 | `src/chart/{line,bar}.rs` doc comments `Ok::<(), embedded_charts::error::DataError>(())` (`line.rs:129`, `bar.rs:138`) | Still valid: `DataError` stays. | None. They only need to match on `DataError::BufferFull` without `{ .. }` if they ever pattern-match. |

## 12. Execution order

The steps run in this order. Each step ends with all the project checks green: `cargo fmt --all -- --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo test` and `cargo test --all-features` (includes doctests); `cargo +1.88.0 check`; `cargo build --no-default-features --features "<each CI matrix set>" --target thumbv6m-none-eabi`; and a `cargo check --no-default-features` per math backend (`floating-point`, `libm-math`, `fixed-point`, `cordic-math`, `integer-math`). No step adds an `alloc` use outside the `alloc` feature. Each step adds its entries to `## [Unreleased]` -> `### Breaking changes` in docs/CHANGELOG.md, and changes "Status" in this document to say what has landed.

Before each step, re-run the greps of the step against the integration tip. Files of plans #709/#711/#707 may have changed since `daddf77`. Anything that now builds a variant scheduled for removal stays, and goes into section 11.

### Step 1: errors-narrow

Changes:
1. `#[non_exhaustive]` on `ChartError`, `DataError`, `LayoutError`, `RenderError`.
2. Remove `ErrorContext`, `DataErrorKind`, `DataError::simple`, the four `DataError` constructor fns and the six associated consts. Make `DataError` = `{ InvalidDataPoint, BufferFull, InsufficientData }` as unit variants (10.3).
3. Remove `ChartError::{ConfigurationError, RenderError(_), LayoutError(_), AnimationError(_)}`. Replace `ConfigurationError` with `InvalidConfiguration`, and `RenderError(RenderError::DrawingFailed)` with `RenderingError`.
4. Remove `LayoutError::{InvalidConfiguration, PositioningFailed}` and `RenderError::{ClippingFailed, ColorConversionFailed}`.
5. Remove `AnimationError`, `AnimationResult`, `From<AnimationError>`, and its `Error`/`Display` impls. `StreamingAnimator::update_with_delta` returns `ChartResult<bool>`.
6. Remove `impl From<&str> for DataError`.
7. Update `Display`, `std::error::Error::source`, the module docs and examples in `error.rs`, and the doc of the lossy `From<LayoutError>`/`From<RenderError>`.
8. Remove the line `pub use crate::error::{AnimationError, AnimationResult};` from `src/prelude.rs` (row 42; otherwise the build breaks).

Files (none in the forbidden set): `src/error.rs`, `src/prelude.rs` (line 300-301 only), `src/animation.rs`, `src/chart/stacked.rs`, `src/legend/{mod,builder,traits,types}.rs`, `src/axes/builder.rs`, `src/dashboard/layout.rs`, `src/data/{aggregation,bounds,ring_buffer,series,streaming}.rs`, `src/grid/types.rs`, `src/memory.rs`, `src/style/colors.rs`, `src/heapless_utils.rs` (its `DataError::buffer_full` calls; step 3 deletes the file). Tests: `tests/error_comprehensive.rs`, `tests/{data_aggregation,data_bounds,data_series,colors,memory,stacked_chart}_comprehensive.rs`, `tests/ring_buffer_tests.rs`, `tests/layout_comprehensive.rs`. Examples and README: none build removed items (re-check with `grep -rnE "ConfigurationError|ChartError::(RenderError|LayoutError|AnimationError)|DataError::[A-Z_]{4,}|context:" examples README.md`). Also `docs/CHANGELOG.md` and this file.

### Step 2: prelude-slim

Changes in `src/prelude.rs`, exactly per section 8:
1. Delete the `pub use` lines of rows 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 14, 18, 20, 31, 32, 35, 36, 37, 38, 39, 40, 42 (gone in step 1), 43, 44, 45, 46, 47, 49, 50, 51, 52.
2. Narrow rows 2, 12, 13, 30, 33, 41 and 48 to the names listed. Row 48 becomes `pub use embedded_graphics::{draw_target::DrawTarget, geometry::{Point, Size}, pixelcolor::{BinaryColor, PixelColor, Rgb565, RgbColor, WebColors}, primitives::{Circle, Line, Rectangle}, Drawable};`.
3. Delete `pub mod types`, `pub mod constants`, `pub mod quick` (8.2).
4. Keep unchanged: rows 15, 16, 17, 19, 21-29, 34, 53.
5. Update the prelude module docs (lines 1-125) so they list what remains.

Then add explicit imports wherever the build breaks: `examples/**` (incl. `examples/common/`, and the board crates `examples/boards/{stm32f4-ssd1306,rp2040-st7789}`, which CI builds separately), `tests/**`, `benches/**`, the doc comments in `src/lib.rs`, `src/error.rs`, `src/prelude.rs`, `src/axes/range.rs`, `src/chart/{mod,curve}.rs`, `src/data/{mod,aggregation}.rs`, `src/fluent.rs`, `src/style/mod.rs`, README.md and docs/EXAMPLES.md. Use module paths (`embedded_charts::legend::{...}`, `embedded_charts::animation::*`, `heapless::Vec`). Do not edit `src/chart/{line,bar,pie,scatter,heatmap,boxplot,error_bar}.rs`, `src/interaction.rs` or `hardware/`. If one of their doctests fails, put the name back and add it to section 11. Run `cargo test --doc --all-features` and `cargo test --doc` to catch these.

### Step 3: lib-internals

Changes, per section 9:
1. Delete `src/heapless_utils.rs` and `pub mod heapless_utils;` (with `heapless_string!`/`heapless_vec!`).
2. `#[doc(hidden)]` on `pub mod memory;`, and add `pub use crate::memory::MemoryStats;` to `src/data/streaming.rs`.
3. Remove `pub use math::{Math, Number};` from `src/lib.rs`. Fix any `crate::Number`/`crate::Math` paths in `src/` (none at `daddf77`).
4. Remove `config::system_category()`.
5. Leave `pub mod platform`, `pub mod interaction`, `pub use embedded_graphics`, `pub use heapless`, `VERSION` and the other `config` fns unchanged.

Files: `src/lib.rs`, `src/heapless_utils.rs` (deleted), `src/data/streaming.rs`, `tests/memory_comprehensive.rs` (only if `#[doc(hidden)]` needs a change there; it should not), `docs/CHANGELOG.md`, this file.

### Step 4: api-verify (read-only)

Regenerate both listings with the commands in section 7 and diff them against `docs/api/*.txt`. Every removed line must map to a row in sections 8-10 that says remove/hide. Every added line must be one of: `#[non_exhaustive]` attributes, `data::streaming::MemoryStats`, or the explicit embedded-graphics names of row 48. Check that every breaking item is in docs/CHANGELOG.md, and re-run the project checks.

---

# Part 3: Review for plan #715 (v1.0.0 API stability)

Parts 1 and 2 above were written for plans #711 and #713. This part is the review for plan #715. Its items **errors-narrow**, **prelude-narrow** and **prelude-pin** follow this part (section 19). Section 20 lists where it differs from Part 2. Where they differ, this part is the one #715's items follow. Part 3 does not change Parts 1 and 2.

**Status:** proposal only. No code is changed by this part.

## 13. Scope, snapshot and method

**Snapshot:** commit `2720c0a` (tip of `main`). `src/prelude.rs`, `src/lib.rs`, `src/error.rs`, `src/data/streaming.rs` and `src/animation.rs` are byte-identical to `daddf77` (Part 2) and `0bc54ab` (Part 1), so the line numbers of all three parts agree.

**Files reserved for other open plans.** A proposal is tagged **DEFERRED** if carrying it out means editing one of these. Otherwise it is **NOW**:

| Reserved for | Files |
|---|---|
| #709 | `src/chart/**` (chart draw code, including its doctests), `tests/stack-usage/**` and the QEMU tests |
| #711 | `src/platform/**`, `src/render/optimized.rs` (and its re-exports in `src/render/mod.rs:9,24`). **No decision here: these are pending #711's measurements.** |
| #710 | `hardware/**` |
| #707 | `src/chart/heatmap.rs`, `src/chart/boxplot.rs`, `src/chart/error_bar.rs`, `src/interaction.rs` |

**Hard rule:** every name that `hardware/frdm-mcxa153`, `hardware/m5stack-core-basic` or `examples/boards/*` gets through `use embedded_charts::prelude::*` stays in the prelude (section 18). The reserved `tests/stack-usage` crate is held to the same rule. So is every name that a doctest in a reserved file gets through the prelude, because the prelude is used outside the crate and reserved files cannot add their own imports.

**Usage columns.** Each column is the number of `.rs` files that contain the identifier as a whole word. The match is by name and is not type-resolved, so it counts uses through the prelude and by module path alike (`use embedded_charts::prelude::*` hides the import, so the identifier itself is searched):

| Column | Tree |
|---|---|
| ex | `examples/` without `examples/boards/` (includes `examples/common/`) |
| boards | `examples/boards/{stm32f4-ssd1306,rp2040-st7789}/src` |
| tests | `tests/*.rs` and `tests/common/` |
| nal | `tests/no-alloc-link/src` |
| su | `tests/stack-usage/src` (reserved, #709) |
| bench | `benches/` |
| frdm | `hardware/frdm-mcxa153/src` (reserved, #710) |
| m5 | `hardware/m5stack-core-basic/src` (reserved, #710) |

`-` means 0. **H** after a name means that a hardware crate, a board crate or `tests/stack-usage` needs it through the prelude (section 18). Some names also match unrelated identifiers, so their counts are too high: `Line`, `String`, `Vec`, `Point`, `Size`, `Chart`, `Axis`, `Tick`, `Grid`, `Legend`, `Viewport`, `Progress`, `Transform`, `sizes`, `string`, `vec`, `types`, `constants`, `quick`, the `*_colors`/`*_theme` names (the examples have their own `configs::professional_colors` etc.), `line_chart`/`curve_chart` (test function names) and `presets` (`examples/common/window.rs` has its own `presets`). Trait names are undercounted: a trait is used whenever one of its methods is called (`Chart::draw`, `ChartBuilder::build`, `RgbColor` constants such as `Rgb565::RED`), even if the trait is never named. So the compile run in each item decides in the end, not these counts.

Proposal words: **keep** = stays in the prelude. **move out** = leaves the prelude but stays reachable at the given path (relative to `embedded_charts::`). **remove** = the item itself is deleted. **merge** = folded into another item. **non_exhaustive** = `#[non_exhaustive]` is added.

## 14. Prelude: inventory, usage and proposal

### 14.1 The `pub use` lines of `src/prelude.rs` (lines 127-336)

Grouped as the file groups them. "Gate" is the `#[cfg]` on the `pub use` (empty = always).

| Name | Line | Gate | ex | boards | tests | nal | su | bench | frdm | m5 | Proposal | Tag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `Math` | 128 |  | - | - | 1 | - | - | - | - | - | move out: `math::Math` | NOW |
| `Number` | 128 |  | 1 | - | 1 | - | - | - | - | - | move out: `math::Number` | NOW |
| `NumericConversion` | 128 |  | - | - | - | - | - | - | - | - | move out: `math::NumericConversion` | NOW |
| `Chart` **H** | 131 |  | 33 | - | 17 | - | - | 4 | - | - | keep | NOW |
| `ChartBuilder` **H** | 131 |  | 6 | - | 9 | - | - | 4 | - | - | keep | NOW |
| `ChartConfig` | 131 |  | 16 | - | 15 | - | - | 7 | - | - | keep | NOW |
| `IncrementalChart` | 131 |  | - | - | - | - | - | - | - | - | move out: `chart::traits::IncrementalChart` | NOW |
| `Margins` | 131 |  | 13 | - | 8 | - | - | 1 | - | - | keep | NOW |
| `StylableChart` | 131 |  | - | - | - | - | - | - | - | - | move out: `chart::traits::StylableChart` | NOW |
| `AnimatedChart` | 136 | animations | - | - | 2 | - | - | - | - | - | move out: `chart::traits::AnimatedChart` | NOW |
| `StreamingChart` | 136 | animations | - | - | - | - | - | - | - | - | move out: `chart::traits::StreamingChart` | NOW |
| `AxisChart` | 138 |  | - | - | 1 | - | - | - | - | - | move out: `chart::traits::AxisChart` | NOW |
| `LegendChart` | 138 |  | - | - | - | - | - | - | - | - | move out: `chart::traits::LegendChart` | NOW |
| `BackgroundStyle` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::BackgroundStyle` | NOW |
| `CompactLegend` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::CompactLegend` | NOW |
| `CompactLegendBuilder` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::CompactLegendBuilder` | NOW |
| `CustomLegend` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::CustomLegend` | NOW |
| `CustomLegendBuilder` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::CustomLegendBuilder` | NOW |
| `DefaultLegend` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::DefaultLegend` | NOW |
| `DefaultLegendEntry` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::DefaultLegendEntry` | NOW |
| `DefaultLegendRenderer` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::DefaultLegendRenderer` | NOW |
| `Legend` | 141 |  | 2 | - | - | - | - | - | - | - | move out: `legend::Legend` | NOW |
| `LegendAlignment` | 141 |  | 2 | - | - | - | - | - | - | - | move out: `legend::LegendAlignment` | NOW |
| `LegendBuilder` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::LegendBuilder` | NOW |
| `LegendEntry` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::LegendEntry` | NOW |
| `LegendEntryType` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::LegendEntryType` | NOW |
| `LegendMargins` | 141 |  | 2 | - | - | - | - | - | - | - | move out: `legend::LegendMargins` | NOW |
| `LegendOrientation` | 141 |  | 15 | - | - | - | - | - | - | - | move out: `legend::LegendOrientation` | NOW |
| `LegendRenderer` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::LegendRenderer` | NOW |
| `LegendStyle` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::LegendStyle` | NOW |
| `PositionCalculator` | 141 |  | 7 | - | - | - | - | - | - | - | move out: `legend::PositionCalculator` | NOW |
| `SpacingStyle` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::SpacingStyle` | NOW |
| `StandardLegend` | 141 |  | 2 | - | - | - | - | - | - | - | move out: `legend::StandardLegend` | NOW |
| `StandardLegendBuilder` | 141 |  | 15 | - | - | - | - | - | - | - | move out: `legend::StandardLegendBuilder` | NOW |
| `StandardLegendRenderer` | 141 |  | 16 | - | - | - | - | - | - | - | move out: `legend::StandardLegendRenderer` | NOW |
| `SymbolStyle` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::SymbolStyle` | NOW |
| `TextStyle` | 141 |  | - | - | - | - | - | - | - | - | move out: `legend::TextStyle` | NOW |
| `CompactLegendEntry` | 149 |  | - | - | - | - | - | - | - | - | move out: `legend::types::CompactLegendEntry` | NOW |
| `CustomLayoutParams` | 149 |  | - | - | - | - | - | - | - | - | move out: `legend::types::CustomLayoutParams` | NOW |
| `CustomLegendEntry` | 149 |  | - | - | - | - | - | - | - | - | move out: `legend::types::CustomLegendEntry` | NOW |
| `LegendMarkerShape` | 149 |  | - | - | - | - | - | - | - | - | move out: `legend::types::MarkerShape` | NOW |
| `LegendMarkerStyle` | 149 |  | - | - | - | - | - | - | - | - | move out: `legend::types::MarkerStyle` | NOW |
| `StandardLegendEntry` | 149 |  | - | - | - | - | - | - | - | - | move out: `legend::types::StandardLegendEntry` | NOW |
| `SymbolShape` | 149 |  | 2 | - | - | - | - | - | - | - | move out: `legend::types::SymbolShape` | NOW |
| `LegendPos` | 154 |  | 15 | - | - | - | - | - | - | - | move out: `legend::LegendPosition` | NOW |
| `AxisConfig` | 157 |  | - | - | - | - | - | - | - | - | move out: `axes::AxisConfig` | NOW |
| `AxisOrientation` | 157 |  | - | - | 8 | - | - | - | - | - | move out: `axes::AxisOrientation` | NOW |
| `AxisPosition` | 157 |  | - | - | 7 | - | - | - | - | - | move out: `axes::AxisPosition` | NOW |
| `AxisStyle` | 157 |  | - | - | 1 | - | - | - | - | - | move out: `axes::AxisStyle` | NOW |
| `AxisValue` | 157 |  | - | - | 3 | - | - | - | - | - | move out: `axes::AxisValue` | NOW |
| `CustomAxisBuilder` | 157 |  | - | - | - | - | - | - | - | - | move out: `axes::CustomAxisBuilder` | NOW |
| `CustomTickGenerator` | 157 |  | - | - | 3 | - | - | - | - | - | move out: `axes::CustomTickGenerator` | NOW |
| `LinearAxis` | 157 |  | - | - | 7 | - | - | - | - | - | move out: `axes::LinearAxis` | NOW |
| `LinearAxisBuilder` | 157 |  | - | - | 1 | - | - | - | - | - | move out: `axes::LinearAxisBuilder` | NOW |
| `LinearTickGenerator` | 157 |  | - | - | 8 | - | - | - | - | - | move out: `axes::LinearTickGenerator` | NOW |
| `TickStyle` | 157 |  | - | - | 1 | - | - | - | - | - | move out: `axes::TickStyle` | NOW |
| `presets` | 162 |  | 3 | - | 1 | - | - | - | - | - | move out: `axes::presets` | NOW |
| `Axis` | 164 |  | 1 | - | 4 | - | - | - | - | - | move out: `axes::traits::Axis` | NOW |
| `AxisRenderer` | 164 |  | - | - | 2 | - | - | - | - | - | move out: `axes::traits::AxisRenderer` | NOW |
| `Tick` | 164 |  | - | - | 5 | - | - | - | - | - | move out: `axes::traits::Tick` | NOW |
| `TickGenerator` | 164 |  | - | - | 5 | - | - | - | - | - | move out: `axes::traits::TickGenerator` | NOW |
| `calculate_nice_range` | 167 |  | - | - | - | - | - | - | - | - | move out: `axes::range::calculate_nice_range` | NOW |
| `calculate_nice_ranges_from_bounds` | 167 |  | 1 | - | - | - | - | - | - | - | move out: `axes::range::calculate_nice_ranges_from_bounds` | NOW |
| `calculate_nice_ranges_separate_config` | 167 |  | - | - | - | - | - | - | - | - | move out: `axes::range::calculate_nice_ranges_separate_config` | NOW |
| `RangeCalculationConfig` | 167 |  | 1 | - | - | - | - | - | - | - | move out: `axes::range::RangeCalculationConfig` | NOW |
| `CustomGrid` | 173 |  | - | - | 2 | - | - | - | - | - | move out: `grid::CustomGrid` | NOW |
| `CustomGridBuilder` | 173 |  | - | - | - | - | - | - | - | - | move out: `grid::CustomGridBuilder` | NOW |
| `GridBuilder` | 173 |  | - | - | 1 | - | - | - | - | - | move out: `grid::GridBuilder` | NOW |
| `GridContainer` | 173 |  | - | - | 1 | - | - | - | - | - | move out: `grid::GridContainer` | NOW |
| `GridLineStyle` | 173 |  | - | - | - | - | - | - | - | - | move out: `grid::GridLineStyle` | NOW |
| `GridSpacing` | 173 |  | 1 | - | 3 | - | - | - | - | - | keep: removal waits for the `src/chart/line.rs:403` doctest (#709) | DEFERRED |
| `GridStyle` | 173 |  | - | - | 3 | - | - | - | - | - | move out: `grid::GridStyle` | NOW |
| `GridSystem` | 173 |  | 1 | - | 3 | - | - | - | - | - | move out: `grid::GridSystem` | NOW |
| `GridType` | 173 |  | - | - | 1 | - | - | - | - | - | move out: `grid::GridType` | NOW |
| `GridVisibility` | 173 |  | - | - | - | - | - | - | - | - | move out: `grid::GridVisibility` | NOW |
| `LinearGrid` | 173 |  | - | - | 3 | - | - | - | - | - | keep: removal waits for the `src/chart/line.rs:403` doctest (#709) | DEFERRED |
| `LinearGridBuilder` | 173 |  | - | - | - | - | - | - | - | - | move out: `grid::LinearGridBuilder` | NOW |
| `MajorGridStyle` | 173 |  | - | - | 1 | - | - | - | - | - | move out: `grid::MajorGridStyle` | NOW |
| `MinorGridStyle` | 173 |  | - | - | 1 | - | - | - | - | - | move out: `grid::MinorGridStyle` | NOW |
| `TickBasedGrid` | 173 |  | - | - | 2 | - | - | - | - | - | move out: `grid::TickBasedGrid` | NOW |
| `TickBasedGridBuilder` | 173 |  | - | - | - | - | - | - | - | - | move out: `grid::TickBasedGridBuilder` | NOW |
| `DefaultGridRenderer` | 179 |  | - | - | 2 | - | - | - | - | - | move out: `grid::DefaultGridRenderer` | NOW |
| `Grid` | 179 |  | 3 | - | 4 | - | - | - | - | - | move out: `grid::Grid` | NOW |
| `GridConfiguration` | 179 |  | - | - | 1 | - | - | - | - | - | move out: `grid::GridConfiguration` | NOW |
| `GridOrientation` | 179 |  | - | - | 3 | - | - | - | - | - | keep: removal waits for the `src/chart/line.rs:403` doctest (#709) | DEFERRED |
| `GridRenderer` | 179 |  | - | - | 1 | - | - | - | - | - | move out: `grid::GridRenderer` | NOW |
| `TickAlignedGrid` | 183 |  | - | - | 2 | - | - | - | - | - | move out: `grid::TickAlignedGrid` | NOW |
| `LineChart` **H** | 187 | line | 19 | 2 | 8 | 1 | 1 | 7 | 1 | 1 | keep | NOW |
| `LineChartBuilder` | 187 | line | - | - | - | - | - | - | - | - | keep | NOW |
| `LineChartStyle` | 187 | line | - | - | 3 | - | - | - | - | - | keep | NOW |
| `MarkerShape` | 187 | line | 6 | - | 4 | - | - | 1 | - | - | keep | NOW |
| `MarkerStyle` | 187 | line | 7 | - | 4 | - | - | 1 | - | - | keep | NOW |
| `CurveChart` | 190 | line | 2 | - | 2 | - | - | 2 | - | - | keep | NOW |
| `CurveChartBuilder` | 190 | line | - | - | 2 | - | - | - | - | - | keep | NOW |
| `InterpolationConfig` | 193 | line | - | - | 3 | - | - | 2 | - | - | keep | NOW |
| `InterpolationType` | 193 | line | 1 | - | 3 | - | - | 3 | - | - | keep | NOW |
| `AnimatedLineChart` | 196 | line, animations | - | - | 2 | - | - | - | - | - | keep | NOW |
| `AnimatedLineChartBuilder` | 196 | line, animations | - | - | - | - | - | - | - | - | keep | NOW |
| `BarChart` **H** | 199 | bar | 4 | 2 | 5 | - | 1 | 4 | 1 | 1 | keep | NOW |
| `BarChartBuilder` | 199 | bar | - | - | - | - | - | - | - | - | keep | NOW |
| `BarChartStyle` | 199 | bar | - | - | 1 | - | - | - | - | - | keep | NOW |
| `BarOrientation` | 199 | bar | - | - | 2 | - | - | 1 | - | - | keep | NOW |
| `AnimatedBarChart` | 202 | bar, animations | - | - | 1 | - | - | - | - | - | keep | NOW |
| `AnimatedBarChartBuilder` | 202 | bar, animations | - | - | - | - | - | - | - | - | keep | NOW |
| `BarWidth` **H** | 205 | bar | 3 | - | 4 | - | 1 | 4 | 1 | 1 | keep | NOW |
| `PieChart` **H** | 208 | pie | 4 | 2 | 6 | - | 1 | 3 | 1 | 1 | keep | NOW |
| `PieChartBuilder` | 208 | pie | - | - | - | - | - | - | - | - | keep | NOW |
| `PieChartStyle` | 208 | pie | - | - | - | - | - | - | - | - | keep | NOW |
| `CollisionSettings` | 211 | scatter | 1 | - | 1 | - | - | - | - | - | keep | NOW |
| `CollisionStrategy` | 211 | scatter | 1 | - | 1 | - | - | - | - | - | keep | NOW |
| `ColorMapping` | 211 | scatter | 2 | - | 1 | - | - | - | - | - | keep | NOW |
| `ColorMappingStrategy` | 211 | scatter | 2 | - | 1 | - | - | - | - | - | keep | NOW |
| `PointShape` | 211 | scatter | 3 | - | 3 | - | - | 1 | - | - | keep | NOW |
| `PointStyle` | 211 | scatter | - | - | 1 | - | - | - | - | - | keep | NOW |
| `ScatterChart` | 211 | scatter | 4 | - | 3 | - | - | 2 | - | - | keep | NOW |
| `ScatterChartBuilder` | 211 | scatter | - | - | - | - | - | - | - | - | keep | NOW |
| `ScatterChartStyle` | 211 | scatter | - | - | - | - | - | - | - | - | keep | NOW |
| `SizeMapping` | 211 | scatter | 1 | - | 1 | - | - | - | - | - | keep | NOW |
| `SizeScaling` | 211 | scatter | 1 | - | 1 | - | - | - | - | - | keep | NOW |
| `ArcStyle` | 217 | gauge | - | - | - | - | - | - | - | - | keep | NOW |
| `CenterStyle` | 217 | gauge | - | - | - | - | - | - | - | - | keep | NOW |
| `GaugeChart` | 217 | gauge | 2 | - | 1 | - | - | 2 | - | - | keep | NOW |
| `GaugeChartBuilder` | 217 | gauge | - | - | - | - | - | - | - | - | keep | NOW |
| `GaugeChartStyle` | 217 | gauge | - | - | - | - | - | - | - | - | keep | NOW |
| `GaugeType` | 217 | gauge | 1 | - | 1 | - | - | 1 | - | - | keep | NOW |
| `NeedleShape` | 217 | gauge | 1 | - | 1 | - | - | - | - | - | keep | NOW |
| `NeedleStyle` | 217 | gauge | - | - | - | - | - | - | - | - | keep | NOW |
| `ThresholdZone` | 217 | gauge | - | - | - | - | - | - | - | - | keep | NOW |
| `GaugeTickStyle` | 217 | gauge | - | - | - | - | - | - | - | - | keep | NOW |
| `ValueDisplayStyle` | 217 | gauge | - | - | - | - | - | - | - | - | keep | NOW |
| `ValueRange` | 217 | gauge | - | - | - | - | - | - | - | - | keep | NOW |
| `AnimatedStackedBarChart` | 223 | stacked-charts | 2 | - | 1 | - | - | - | - | - | keep | NOW |
| `AnimatedStackedBarChartBuilder` | 223 | stacked-charts | - | - | - | - | - | - | - | - | keep | NOW |
| `AnimatedStackedLineChart` | 223 | stacked-charts | 1 | - | 1 | - | - | - | - | - | keep | NOW |
| `AnimatedStackedLineChartBuilder` | 223 | stacked-charts | - | - | - | - | - | - | - | - | keep | NOW |
| `StackedBarWidth` | 223 | stacked-charts | 1 | - | 1 | - | - | - | - | - | keep | NOW |
| `StackedData` | 223 | stacked-charts | 2 | - | 1 | - | - | - | - | - | keep | NOW |
| `ColorRamp` | 229 | heatmap | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `HeatmapChart` | 229 | heatmap | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `HeatmapChartBuilder` | 229 | heatmap | - | - | - | - | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `HeatmapData` | 229 | heatmap | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `HeatmapStyle` | 229 | heatmap | - | - | - | - | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `BoxPlotChart` | 232 | box-plot | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `BoxPlotChartBuilder` | 232 | box-plot | - | - | - | - | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `BoxPlotData` | 232 | box-plot | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `BoxPlotStats` | 232 | box-plot | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `BoxPlotStyle` | 232 | box-plot | - | - | - | - | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `BoxWidth` | 232 | box-plot | - | - | - | - | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `ErrorBarData` | 237 | error-bars | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `ErrorBarRenderer` | 237 | error-bars | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `ErrorBarRendererBuilder` | 237 | error-bars | - | - | - | - | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `ErrorBarStyle` | 237 | error-bars | - | - | - | - | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `ErrorPoint` | 237 | error-bars | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `ErrorValue` | 237 | error-bars | 1 | - | - | 1 | - | - | - | - | keep: chart type; any change waits for #707 | NOW |
| `draw_highlight` | 242 | interaction | 1 | - | - | 1 | - | - | - | - | keep: move to `interaction::draw_highlight` after #707 lands | DEFERRED |
| `find_nearest_point` | 242 | interaction | 1 | - | - | 1 | - | - | - | - | keep: move to `interaction::find_nearest_point` after #707 lands | DEFERRED |
| `DataViewport` | 242 | interaction | 1 | - | - | 1 | - | - | - | - | keep: move to `interaction::DataViewport` after #707 lands | DEFERRED |
| `HighlightStyle` | 242 | interaction | 1 | - | - | 1 | - | - | - | - | keep: move to `interaction::HighlightStyle` after #707 lands | DEFERRED |
| `HitResult` | 242 | interaction | 1 | - | - | - | - | - | - | - | keep: move to `interaction::HitResult` after #707 lands | DEFERRED |
| `calculate_bounds` | 247 |  | - | - | 3 | - | - | - | - | - | move out: `data::calculate_bounds` | NOW |
| `calculate_multi_series_bounds` | 247 |  | - | - | 1 | - | - | - | - | - | move out: `data::calculate_multi_series_bounds` | NOW |
| `DataBounds` | 247 |  | 3 | - | 1 | - | - | 2 | - | - | keep | NOW |
| `DataPoint` | 247 |  | 1 | - | 3 | - | - | 1 | - | - | keep | NOW |
| `DataSeries` | 247 |  | 2 | - | 8 | - | - | 1 | - | - | keep | NOW |
| `FloatBounds` | 247 |  | - | - | 1 | 1 | - | - | - | - | move out: `data::FloatBounds` | NOW |
| `IntBounds` | 247 |  | - | - | 1 | - | - | - | - | - | move out: `data::IntBounds` | NOW |
| `IntPoint` | 247 |  | - | - | 2 | - | - | - | - | - | move out: `data::IntPoint` | NOW |
| `MultiSeries` | 247 |  | - | - | 1 | - | - | 1 | - | - | keep | NOW |
| `Point2D` **H** | 247 |  | 34 | 2 | 28 | 1 | 1 | 8 | 1 | 1 | keep | NOW |
| `StaticDataSeries` **H** | 247 |  | 34 | 2 | 23 | 1 | 1 | 7 | 1 | 1 | keep | NOW |
| `TimestampedPoint` | 247 |  | - | - | - | - | - | - | - | - | move out: `data::TimestampedPoint` | NOW |
| `SlidingWindowSeries` | 253 | animations | - | - | 1 | - | - | 1 | - | - | move out: `data::SlidingWindowSeries` | NOW |
| `ChartInstance` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::ChartInstance` | NOW |
| `ChartInstanceConfig` | 257 | animations | 1 | - | - | - | - | - | - | - | move out: `data::streaming::ChartInstanceConfig` | NOW |
| `ChartType` | 257 | animations | 1 | - | - | - | - | - | - | - | move out: `data::streaming::ChartType` | NOW |
| `ErrorRecovery` | 257 | animations | - | - | - | - | - | - | - | - | remove: type deleted, see 16.9 | NOW |
| `ManagerConfig` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::ManagerConfig` | NOW |
| `ManagerMetrics` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::ManagerMetrics` | NOW |
| `MemoryStrategy` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::MemoryStrategy` | NOW |
| `MonitoringLevel` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::MonitoringLevel` | NOW |
| `PipelineConfig` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::PipelineConfig` | NOW |
| `PipelineMetrics` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::PipelineMetrics` | NOW |
| `SourceConfig` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::SourceConfig` | NOW |
| `SourceState` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::SourceState` | NOW |
| `StreamingChartManager` | 257 | animations | 1 | - | - | - | - | - | - | - | move out: `data::streaming::StreamingChartManager` | NOW |
| `StreamingConfig` | 257 | animations | 1 | - | - | - | - | - | - | - | move out: `data::streaming::StreamingConfig` | NOW |
| `StreamingDataPipeline` | 257 | animations | 1 | - | - | - | - | - | - | - | move out: `data::streaming::StreamingDataPipeline` | NOW |
| `StreamingDataSource` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::StreamingDataSource` | NOW |
| `StreamingMetrics` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::StreamingMetrics` | NOW |
| `SyncMode` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::SyncMode` | NOW |
| `SyncState` | 257 | animations | - | - | - | - | - | - | - | - | move out: `data::streaming::SyncState` | NOW |
| `UnifiedStreamingBuffer` | 257 | animations | 1 | - | - | - | - | - | - | - | move out: `data::streaming::UnifiedStreamingBuffer` | NOW |
| `BorderStyle` | 265 |  | 1 | - | 5 | - | - | - | - | - | keep | NOW |
| `ColorInterpolation` | 265 |  | - | - | 1 | - | - | - | - | - | move out: `style::ColorInterpolation` | NOW |
| `ColorPalette` | 265 |  | - | - | 1 | - | - | - | - | - | keep | NOW |
| `ColorUtils` | 265 |  | - | - | 1 | - | - | - | - | - | move out: `style::ColorUtils` | NOW |
| `FillPattern` | 265 |  | - | - | 1 | - | - | - | - | - | move out: `style::FillPattern` | NOW |
| `FillStyle` | 265 |  | 2 | - | 3 | - | - | - | - | - | keep | NOW |
| `LineCap` | 265 |  | - | - | 2 | - | - | - | - | - | move out: `style::LineCap` | NOW |
| `LineJoin` | 265 |  | - | - | 2 | - | - | - | - | - | move out: `style::LineJoin` | NOW |
| `LinePattern` | 265 |  | - | - | 4 | - | - | - | - | - | keep | NOW |
| `LineStyle` | 265 |  | 1 | - | 7 | - | - | - | - | - | keep | NOW |
| `StrokeStyle` | 265 |  | - | - | 2 | - | - | - | - | - | keep | NOW |
| `Theme` | 271 |  | 1 | - | - | - | - | - | - | - | keep | NOW |
| `rgb565_palettes` | 274 | color-support | - | - | 1 | - | - | - | - | - | move out: `style::rgb565_palettes` | NOW |
| `ChartLayout` | 277 |  | - | - | 1 | - | - | - | - | - | move out: `layout::ChartLayout` | NOW |
| `ComponentPositioning` | 277 |  | - | - | 1 | - | - | - | - | - | move out: `layout::ComponentPositioning` | NOW |
| `Viewport` | 277 |  | - | - | 4 | - | - | - | - | - | move out: `layout::Viewport` | NOW |
| `ChartRenderer` | 280 |  | 1 | - | 2 | - | - | - | - | - | move out: `render::ChartRenderer` | NOW |
| `ClippingRenderer` | 280 |  | - | - | 1 | - | - | - | - | - | move out: `render::ClippingRenderer` | NOW |
| `EnhancedChartRenderer` | 280 |  | - | - | 1 | - | - | - | - | - | move out: `render::EnhancedChartRenderer` | NOW |
| `PrimitiveRenderer` | 280 |  | - | - | 1 | - | - | - | - | - | move out: `render::PrimitiveRenderer` | NOW |
| `AnimationFrameRenderer` | 285 | animations | - | - | 1 | - | - | - | - | - | move out: `render::AnimationFrameRenderer` | NOW |
| `TextRenderer` | 287 |  | - | - | 1 | - | - | - | - | - | move out: `render::text::TextRenderer` | NOW |
| `ChartMemoryManager` | 290 |  | - | - | 1 | - | - | - | - | - | move out: `memory::ChartMemoryManager` | NOW |
| `FixedCapacityCollections` | 290 |  | - | - | 1 | - | - | - | - | - | move out: `memory::FixedCapacityCollections` | NOW |
| `LabelStorage` | 290 |  | - | - | 1 | - | - | - | - | - | move out: `memory::LabelStorage` | NOW |
| `ManagedSlidingWindow` | 290 |  | - | - | 1 | - | - | - | - | - | move out: `memory::ManagedSlidingWindow` | NOW |
| `MemoryStats` | 290 |  | - | - | 1 | - | - | - | - | - | move out: `memory::MemoryStats` | NOW |
| `ChartError` | 295 |  | 20 | - | 14 | - | - | - | - | - | keep | NOW |
| `ChartResult` | 295 |  | 30 | - | 9 | - | - | - | - | - | keep | NOW |
| `DataError` | 295 |  | - | - | 8 | - | - | - | - | - | keep | NOW |
| `DataResult` | 295 |  | - | - | 2 | - | - | - | - | - | keep | NOW |
| `LayoutError` | 295 |  | - | - | 2 | - | - | - | - | - | move out: `error::LayoutError` | NOW |
| `LayoutResult` | 295 |  | - | - | 1 | - | - | - | - | - | move out: `error::LayoutResult` | NOW |
| `RenderError` | 295 |  | - | - | 1 | - | - | - | - | - | move out: `error::RenderError` | NOW |
| `RenderResult` | 295 |  | - | - | 1 | - | - | - | - | - | move out: `error::RenderResult` | NOW |
| `AnimationError` | 301 | animations | - | - | 1 | - | - | - | - | - | remove: type deleted (errors-narrow) | NOW |
| `AnimationResult` | 301 | animations | - | - | 1 | - | - | - | - | - | remove: type deleted (errors-narrow) | NOW |
| `ChartAnimator` | 305 | animations | 7 | - | 2 | - | - | - | - | - | move out: `animation::ChartAnimator` | NOW |
| `EasingFunction` | 305 | animations | 6 | - | 2 | - | - | - | - | - | move out: `animation::EasingFunction` | NOW |
| `Interpolatable` | 305 | animations | 1 | - | 2 | - | - | - | - | - | move out: `animation::Interpolatable` | NOW |
| `MultiStateAnimator` | 305 | animations | - | - | 2 | - | - | - | - | - | move out: `animation::MultiStateAnimator` | NOW |
| `Progress` | 305 | animations | 5 | - | 1 | - | - | - | - | - | move out: `animation::Progress` | NOW |
| `StreamingAnimator` | 305 | animations | 2 | - | 2 | - | - | - | - | - | move out: `animation::StreamingAnimator` | NOW |
| `TimeBasedProgress` | 305 | animations | 3 | - | 2 | - | - | - | - | - | move out: `animation::TimeBasedProgress` | NOW |
| `ManualTimeProvider` | 311 |  | 2 | - | 2 | - | - | - | - | - | move out: `time::ManualTimeProvider` | NOW |
| `Microseconds` | 311 |  | - | - | - | - | - | - | - | - | move out: `time::Microseconds` | NOW |
| `Milliseconds` | 311 |  | - | - | - | - | - | - | - | - | move out: `time::Milliseconds` | NOW |
| `MonotonicTimeProvider` | 311 |  | 1 | - | - | - | - | - | - | - | move out: `time::MonotonicTimeProvider` | NOW |
| `TimeProvider` | 311 |  | - | - | - | - | - | - | - | - | move out: `time::TimeProvider` | NOW |
| `StdTimeProvider` | 316 | std | 1 | - | - | - | - | - | - | - | move out: `time::StdTimeProvider` | NOW |
| `fluent_quick` | 319 |  | - | - | - | - | - | - | - | - | move out: `fluent::quick` | NOW |
| `FluentChart` | 320 |  | - | - | - | - | - | - | - | - | move out: `fluent::Chart` | NOW |
| `ChartPreset` | 320 |  | - | - | - | - | - | - | - | - | move out: `fluent::ChartPreset` | NOW |
| `BinaryColor` | 323 |  | 1 | 1 | 9 | 1 | 1 | 5 | 1 | - | keep | NOW |
| `Rgb565` | 323 |  | 41 | 1 | 30 | - | - | 8 | - | 1 | keep | NOW |
| `Circle` | 323 |  | 12 | - | 8 | - | - | 3 | - | - | keep | NOW |
| `Line` | 323 |  | 9 | - | 5 | - | - | 2 | - | 1 | keep | NOW |
| `Rectangle` | 323 |  | 30 | 2 | 29 | 1 | 1 | 6 | 1 | 1 | keep | NOW |
| `String` | 330 |  | 10 | - | 10 | - | - | - | - | - | move out: `heapless::String` (or `embedded_charts::heapless::String` | NOW |
| `Vec` | 330 |  | 10 | - | 26 | - | - | 4 | - | - | move out: `heapless::Vec` (or `embedded_charts::heapless::Vec` | NOW |
| `sizes` | 333 |  | 2 | - | 7 | - | 1 | 3 | 1 | - | remove: module deleted (prelude-narrow) | NOW |
| `string` | 333 |  | 1 | - | 6 | - | - | - | - | - | remove: module deleted (prelude-narrow) | NOW |
| `vec` | 333 |  | 2 | - | 10 | - | - | 4 | - | - | remove: module deleted (prelude-narrow) | NOW |
| `CircularBuffer` | 333 |  | - | - | - | - | - | - | - | - | remove: module deleted (prelude-narrow) | NOW |
| `HeaplessConfig` | 333 |  | - | - | - | - | - | - | - | - | remove: module deleted (prelude-narrow) | NOW |
| `HeaplessPool` | 333 |  | - | - | - | - | - | - | - | - | remove: module deleted (prelude-narrow) | NOW |
| `heapless_string` | 336 |  | - | - | - | - | - | - | - | - | remove: module deleted (prelude-narrow) | NOW |
| `heapless_vec` | 336 |  | - | - | - | - | - | - | - | - | remove: module deleted (prelude-narrow) | NOW |

### 14.2 The `embedded_graphics::prelude::*` glob (line 325)

The glob re-exports every name of embedded-graphics 0.8.1's prelude (`embedded-graphics-0.8.1/src/prelude.rs`). Our prelude's contents should not change when that crate's prelude does. Proposal (NOW): replace the glob with an explicit list of the names marked keep below. These are the names that boards, hardware and the reserved doctests need, plus the colour and drawing traits a chart user calls methods of. The others stay one import away in `embedded_graphics::prelude`. If the prelude-narrow compile run shows that another one is needed by a reserved file or a hardware/board crate, it stays and is recorded.

| Name | Line | Gate | ex | boards | tests | nal | su | bench | frdm | m5 | Proposal | Tag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `DrawTarget` **H** | 325 |  | 8 | - | 8 | 1 | 1 | 1 | 1 | 1 | keep: explicit re-export | NOW |
| `DrawTargetExt` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::DrawTargetExt` | NOW |
| `Angle` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::Angle` | NOW |
| `AngleUnit` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::AngleUnit` | NOW |
| `Dimensions` | 325 |  | - | - | - | - | - | - | - | - | keep: explicit re-export | NOW |
| `OriginDimensions` | 325 |  | - | - | 6 | 1 | 1 | 1 | 1 | - | keep: explicit re-export | NOW |
| `Point` **H** | 325 |  | 27 | 2 | 31 | 1 | 1 | 7 | 1 | 1 | keep: explicit re-export | NOW |
| `Size` **H** | 325 |  | 28 | 2 | 30 | 1 | 1 | 6 | 1 | 1 | keep: explicit re-export | NOW |
| `ImageDrawable` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::ImageDrawable` | NOW |
| `ImageDrawableExt` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::ImageDrawableExt` | NOW |
| `ContiguousIteratorExt` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::ContiguousIteratorExt` | NOW |
| `PixelIteratorExt` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::PixelIteratorExt` | NOW |
| `RawData` | 325 |  | - | - | 1 | - | - | - | - | - | move out: `embedded_graphics::prelude::RawData` | NOW |
| `ToBytes` | 325 |  | - | - | - | - | - | - | - | - | move out: was `ToBytes as _` (trait in scope only); `embedded_graphics::pixelcolor::raw::ToBytes` | NOW |
| `GrayColor` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::GrayColor` | NOW |
| `IntoStorage` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::IntoStorage` | NOW |
| `PixelColor` | 325 |  | 1 | - | 5 | - | - | 3 | - | - | keep: explicit re-export | NOW |
| `RgbColor` **H** | 325 |  | - | - | 11 | - | - | - | - | - | keep: explicit re-export | NOW |
| `WebColors` | 325 |  | - | - | - | - | - | - | - | - | keep: explicit re-export | NOW |
| `ContainsPoint` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::ContainsPoint` | NOW |
| `OffsetOutline` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::OffsetOutline` | NOW |
| `PointsIter` | 325 |  | - | - | - | - | - | - | - | - | move out: `embedded_graphics::prelude::PointsIter` | NOW |
| `Primitive` | 325 |  | - | - | - | - | - | - | - | - | keep: explicit re-export | NOW |
| `Transform` | 325 |  | 1 | - | 1 | - | - | 2 | - | - | move out: `embedded_graphics::prelude::Transform` | NOW |
| `Drawable` | 325 |  | 2 | - | - | - | - | - | - | - | keep: explicit re-export | NOW |
| `Pixel` | 325 |  | - | - | 10 | 1 | 1 | 1 | 1 | - | keep: explicit re-export | NOW |

### 14.3 Inline modules `types`, `constants`, `quick` (lines 338-573)

None of these has a user anywhere in the repository. The rows with non-zero counts are name collisions (see 13): the examples' own `configs::professional_*`, `presets::dark_theme` and test function names. Nothing in `src/` outside these modules uses them either (only `quick` uses `types`). They duplicate `LineChart::builder()`, `Theme::*()`, `style::rgb565_palettes` and `fluent::quick`. Proposal (NOW): **remove** all three modules (`prelude::types`, `prelude::constants`, `prelude::quick`) with every item in them.

| Name | Line | Gate | ex | boards | tests | nal | su | bench | frdm | m5 | Proposal | Tag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `types` | 339 |  | 5 | - | 12 | - | - | 3 | - | - | remove: no user; see note | NOW |
| `Rgb565LineChart` | 344 | line | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `Rgb565LineChartBuilder` | 348 | line | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `Rgb565CurveChart` | 352 | line | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `Rgb565CurveChartBuilder` | 356 | line | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `StandardDataSeries` | 376 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `StandardMultiSeries` | 379 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `StandardColorPalette` | 382 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `StandardSlidingWindow` | 386 | animations | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `StandardMemoryManager` | 389 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `StandardLabelStorage` | 392 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `constants` | 396 |  | 6 | - | 2 | - | - | - | - | - | remove: no user; see note | NOW |
| `DEFAULT_MARGINS` | 400 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `MINIMAL_MARGINS` | 408 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `DEFAULT_GRID_SPACING` | 416 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `FINE_GRID_SPACING` | 419 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `COARSE_GRID_SPACING` | 422 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `quick` | 426 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `line_chart` | 431 | line | 2 | - | 2 | - | - | 1 | - | - | remove: no user; see note | NOW |
| `professional_line_chart` | 437 | line | 3 | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `curve_chart` | 445 | line | 1 | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `professional_curve_chart` | 451 | line | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `data_series_from_tuples` | 460 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `default_colors` | 466 | color-support | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `professional_colors` | 472 | color-support | 5 | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `pastel_colors` | 478 | color-support | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `vibrant_colors` | 484 | color-support | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `nature_colors` | 490 | color-support | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `ocean_colors` | 496 | color-support | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `sunset_colors` | 502 | color-support | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `cyberpunk_colors` | 508 | color-support | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `minimal_colors` | 514 | color-support | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `retro_colors` | 520 | color-support | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `light_theme` | 525 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `dark_theme` | 530 |  | 1 | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `vibrant_theme` | 535 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `pastel_theme` | 540 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `nature_theme` | 545 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `ocean_theme` | 550 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `sunset_theme` | 555 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `cyberpunk_theme` | 560 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `minimal_theme` | 565 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |
| `retro_theme` | 570 |  | - | - | - | - | - | - | - | - | remove: no user; see note | NOW |

### 14.4 Macros

`data_points!` and `chart_config!` are `#[macro_export]` (`src/prelude.rs:576`, `:605`), so their canonical path is the crate root. `heapless_string!`/`heapless_vec!` come from `src/heapless_utils.rs` and are re-exported at line 336 (rows in 14.1).

| Name | Line | Gate | ex | boards | tests | nal | su | bench | frdm | m5 | Proposal | Tag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `data_points!` | 634 |  | - | - | 1 | - | - | - | - | - | keep: also at crate root | NOW |
| `chart_config!` | 632 |  | - | - | - | - | - | - | - | - | move out: `embedded_charts::chart_config!` (crate root, already there) | NOW |

`data_points!` stays because the `src/chart/bar.rs:73` doctest (reserved, #709) uses it through the prelude.

### 14.5 Doctests in reserved files that use the prelude

These doctests do `use embedded_charts::prelude::*;` and use the names listed without importing them. Every one of these names is **kept** by 14.1-14.4, except `LinearGrid`, `GridSpacing` and `GridOrientation`, which are kept only until `src/chart/line.rs:403` imports them (DEFERRED, #709):

| Doctest | Prelude names used |
|---|---|
| `src/chart/bar.rs:27,55,73,130,142,168,219,249,271,285,299,323,344,371` | `BarChart`, `BarChartStyle`, `BarOrientation`, `BarWidth`, `BorderStyle`, `LineStyle`, `ChartConfig`, `ChartError`, `MultiSeries`, `Point`, `Point2D`, `Rectangle`, `Size`, `StaticDataSeries`, `data_points!`, plus the traits `ChartBuilder`, `Chart`, `RgbColor` (`Rgb565::BLUE`) |
| `src/chart/line.rs:20,47,68,121,133,165,223,291,314,340,403` | `LineChart`, `LineChartStyle`, `MarkerShape`, `MarkerStyle`, `Circle`, `ChartConfig`, `ChartError`, `Point`, `Point2D`, `Rectangle`, `Size`, `StaticDataSeries`, `LinearGrid`, `GridOrientation`, `GridSpacing` |
| `src/chart/curve.rs:32,45` | `CurveChart`, `InterpolationType`, `MarkerStyle`, `ChartError` |
| `src/chart/pie.rs:786,812` | `PieChart`, `ChartError` |
| `src/chart/mod.rs:11-186` (one per chart type) | `LineChart`, `MarkerShape`, `MarkerStyle`, `Circle`, `BarChart`, `BarOrientation`, `BarWidth`, `PieChart`, `ScatterChart`, `PointShape`, `CollisionSettings`, `CollisionStrategy`, `GaugeChart`, `GaugeType`, `NeedleShape`, `AnimatedStackedBarChart`, `StackedBarWidth`, `StackedData`, `Point2D`, `HeatmapChart`, `HeatmapData`, `ColorRamp`, `BoxPlotChart`, `BoxPlotData`, `ErrorBarData`, `ErrorBarRenderer`, `ChartError` |
| `src/chart/error_bar.rs:13`, `src/chart/heatmap.rs:7`, `src/interaction.rs:27` (#707) | `ErrorBarData`, `ErrorBarRenderer`, `ErrorPoint`, `ErrorValue`, `Point`, `Size` |

The list was made by name matching inside the fenced blocks. Traits whose methods are called (`Chart`, `ChartBuilder`, `RgbColor`, `DataSeries`, `Dimensions`, `Primitive`, `Drawable`) are kept anyway. `cargo test --doc` and `cargo test --doc --all-features` in prelude-narrow are the final check.

## 15. Crate root (`src/lib.rs`): inventory and proposal

Usage = files that name the module by path (`embedded_charts::<module>`). Columns as in 13. Prelude users are not counted here.

| Item | Line | Gate | ex | boards | tests | nal | su | bench | frdm | m5 | Verdict | Tag |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `pub mod math` | 368 | | 1 | - | 2 | - | - | 2 | - | - | keep: `Number`, `Math` and `math::interpolation` are in public signatures | NOW |
| `pub mod chart` | 371 | children gated | 12 | - | 18 | 1 | - | 6 | - | - | keep. Making only one of `chart::X` / `chart::<file>::X` public is a separate question (Part 1 F1, Part 2 D5) | DEFERRED (#709, #707) |
| `pub mod data` | 372 | | - | - | 14 | 1 | - | 2 | - | - | keep | NOW |
| `pub mod fluent` | 373 | | - | - | - | - | - | - | - | - | keep the module, but its names leave the prelude (14.1). Whether it is supported in 1.0 is Part 1 question 5 | NOW |
| `pub mod layout` | 374 | | - | - | 1 | - | - | - | - | - | keep. Leaves the prelude | NOW |
| `pub mod render` | 375 | | - | - | 2 | - | - | 1 | - | - | keep (`render::aa`, `render::text`, base renderer traits). Leaves the prelude. `render::optimized` and the `render::{OLEDRenderer, TFTRenderer, EPaperRenderer, OptimizedRenderer, DisplayType}` re-exports: **pending plan #711's measurements, no decision here** | NOW / #711 |
| `pub mod style` | 376 | | - | - | 4 | - | - | - | - | - | keep | NOW |
| `pub mod grid` | 379 | | - | - | 2 | - | - | - | - | - | keep (`LineChart::set_grid` takes `GridSystem`). Leaves the prelude except the DEFERRED trio | NOW |
| `pub mod animation` | 383 | `animations` | 2 | - | 2 | - | - | - | - | - | keep. Leaves the prelude | NOW |
| `pub mod time` | 386 | | - | - | 1 | - | - | - | - | - | keep. Leaves the prelude | NOW |
| `pub mod axes` | 388 | | 1 | - | 13 | - | - | - | - | - | keep. Leaves the prelude | NOW |
| `pub mod legend` | 390 | | - | - | - | - | - | - | - | - | keep. Leaves the prelude, so its 16 example users import `embedded_charts::legend::{...}` | NOW |
| `pub mod memory` | 393 | | - | - | 1 | - | - | - | - | - | keep public, because `UnifiedStreamingBuffer::memory_stats() -> &MemoryStats` (`src/data/streaming.rs:156`) is public. Leaves the prelude | NOW |
| `pub mod platform` | 396 | children gated by target | 1 | - | 1 | - | - | 1 | - | - | **pending plan #711's measurements, no decision here** | DEFERRED (#711) |
| `pub mod heapless_utils` | 399 | | - | - | - | - | - | - | - | - | **remove** the module, `src/heapless_utils.rs` and its `heapless_string!`/`heapless_vec!` macros. Nothing in the repository outside the file uses it | NOW |
| `pub mod dashboard` | 402 | | 1 | - | 1 | - | - | - | - | - | keep (never was in the prelude) | NOW |
| `pub mod prelude` | 405 | | 34 | 2 | 4 | 1 | 1 | 3 | 1 | 1 | keep, narrowed per 14 | NOW |
| `pub mod error` | 408 | | 1 | - | 12 | - | - | - | - | - | keep, narrowed per 17 | NOW |
| `pub mod interaction` | 412 | `interaction` | 1 | - | - | 1 | - | - | - | - | keep. Owned by #707 | DEFERRED (#707) |
| `pub use embedded_graphics` | 415 | | - | - | - | - | - | - | - | - | keep: docs/POLICY.md names the root re-exports as the version-matched path to public dependencies | NOW |
| `pub use heapless` | 416 | | - | - | - | - | - | - | - | - | keep (same reason). It also becomes the documented replacement for the prelude's `String`/`Vec` | NOW |
| `pub use math::{Math, Number}` | 419 | | - | - | - | - | - | - | - | - | **remove**: a second path for `math::Math`/`math::Number`. No user of `embedded_charts::{Math, Number}` exists, and `src/` has no `crate::Math`/`crate::Number` | NOW |
| `pub const VERSION` | 422 | | - | - | - | - | - | - | - | - | keep | NOW |
| `pub mod config` (`has_std`, `has_floating_point`, `has_fixed_point`, `has_integer_math`, `has_animations`, `math_backend`, `system_category`) | 425-521 | | - | - | - | - | - | - | - | - | keep unchanged. It is documented in 0.4.0 ("The `config::*` helpers now report the active backend"), small, and never in the prelude. Part 2 removes `system_category()`. This part leaves that to the v1.0.0 release review, since it is neither prelude nor error type | NOW (no change) |
| `#[macro_export] data_points!`, `chart_config!` | `prelude.rs:576,605` | | see 14.4 | | | | | | | | keep at the crate root | NOW |

`#![deny(missing_docs)]` applies, so anything that stays public stays documented.

## 16. Error types: inventory

All of the following are in `src/error.rs` and derive `Debug, Clone, Copy, PartialEq, Eq`. None is `#[non_exhaustive]`. Only `ErrorRecovery` lives in `src/data/streaming.rs`, and it derives `Debug, Clone, Copy, PartialEq`.

### 16.1 Types

| Item | Line | Gate | Members | Display | `std::error::Error` |
|---|---|---|---|---|---|
| `ErrorContext` (struct) | 82 | | `operation: &'static str`, `hint: &'static str`, `numeric_context: Option<usize>`; `new` (93), `with_numeric` (102) | no | no |
| `ChartError` | 145 | | 11 variants (16.2) | 631 | 604, `source()` returns the wrapped error of the four wrapper variants |
| `DataError` | 231 | | 6 struct variants `{ context: Option<ErrorContext> }` (16.3); constructors `buffer_full` (282), `insufficient_data` (293), `index_out_of_bounds` (308), `invalid_data_point` (323), `simple` (333); associated consts (348-363) | 650, prints the context | 618 |
| `DataErrorKind` | 368 | | 6 unit variants, the same names as `DataError` ("for backwards compatibility") | no | no |
| `AnimationError` | 420 | `animations` | 5 unit variants (16.5) | 709 | 622 |
| `LayoutError` | 480 | | 3 unit variants (16.6) | 723 | 625 |
| `RenderError` | 530 | | 4 unit variants (16.7) | 733 | 628 |
| `ChartResult<T>` / `DataResult<T>` / `AnimationResult<T>` (`animations`) / `LayoutResult<T>` / `RenderResult<T>` | 587 / 590 / 594 / 597 / 600 | | `Result` aliases | | |
| `ErrorRecovery` (`src/data/streaming.rs`) | 274 | `animations` (module gate) | `StopOnError`, `ContinueOnError`, `RetryOnError` | no | no |

### 16.2-16.7 Every variant: where the crate builds or matches it

"src" lists the files (relative to `src/`) and lines outside `src/error.rs` that build or match the item, in-file unit tests included. Inside `src/error.rs` every variant is also matched by its `Display` impl, and the wrappers also by `source()` and the `From` impls. "external" lists the files under `examples/`, `tests/`, `benches/` and `hardware/` that mention it. A file under `src/chart/`, or `src/interaction.rs`, is reserved (13).

#### 16.2 `ChartError` (line 145)

| Item | error.rs line | src (built or matched) | external |
|---|---|---|---|
| `ChartError::InsufficientData` | 150 | `chart/bar.rs`:596; `chart/heatmap.rs`:58,520; `chart/boxplot.rs`:86,270,617,642; `chart/error_bar.rs`:133,276; `chart/pie.rs`:158,616; `chart/curve.rs`:242,361,869; `chart/line.rs`:858,1392; `chart/scatter.rs`:839; `math/interpolation.rs`:73 | `tests/line_chart_comprehensive.rs`, `tests/chart_curve_tests.rs`, `tests/bar_chart_comprehensive.rs`, `tests/common/chart_testing.rs`, `tests/curve_chart_comprehensive.rs`, `tests/error_comprehensive.rs`, `tests/math_interpolation_comprehensive.rs` |
| `ChartError::InvalidRange` | 155 | `chart/heatmap.rs`:217,472,546,641; `chart/boxplot.rs`:475; `math/interpolation.rs`:298; `axes/scale.rs`:64,84,148,152,207 | `tests/common/performance.rs`, `tests/common/chart_testing.rs`, `tests/curve_chart_comprehensive.rs`, `tests/error_comprehensive.rs`, `tests/math_interpolation_comprehensive.rs`, `tests/axis_scales_comprehensive.rs` |
| `ChartError::InvalidData` | 160 | `chart/boxplot.rs`:63,74,91,109,609,613,621,625; `axes/scale.rs`:75,189,193 | `examples/basic/stacked_bar_chart.rs`, `examples/basic/stacked_line_chart.rs`, `tests/error_comprehensive.rs`, `tests/axis_scales_comprehensive.rs` |
| `ChartError::MemoryFull` | 165 | `chart/bar.rs`:871; `chart/heatmap.rs`:61,73,84,516; `chart/boxplot.rs`:150,646; `chart/error_bar.rs`:112,558; `chart/pie.rs`:183,401; `chart/curve.rs`:344,795,804; `chart/line.rs`:630; `chart/stacked.rs`:49,51,52,55,115,120,355; `chart/scatter.rs`:768,784; `style/gradient.rs`:85,273; `math/interpolation.rs`:96,105,111,132,151,170,175,205,228,233,266,280,285,328,337; `dashboard/grid.rs`:105; `dashboard/layout.rs`:38; `dashboard/simple.rs`:50 | `examples/basic/bubble_chart.rs`, `examples/basic/scatter_chart.rs`, `examples/interactive/multi_series_chart.rs`, `tests/stacked_chart_comprehensive.rs`, `tests/common/performance.rs`, `tests/common/mod.rs`, `tests/error_comprehensive.rs`, `tests/math_interpolation_comprehensive.rs` |
| `ChartError::RenderingError` | 169 | `legend/types.rs`:618,631,645,656,663,728,741,755,766,773,859,871,885,894,901; `legend/traits.rs`:236,347,402,513; `legend/mod.rs`:184,196,212; `chart/bar.rs`:546,557,604; `chart/heatmap.rs`:365,396; `chart/boxplot.rs`:381; `chart/error_bar.rs`:289; `chart/pie.rs`:307,337,388,624,679; `chart/curve.rs`:289; `chart/line.rs`:593,672,681,695,708,786,870,938; `chart/gauge.rs`:305,355,384,416,426,446,482; `chart/scatter.rs`:481,490,498,511,524,533,546,555,566,581,590,600,640,647,673,850; `interaction.rs`:528; `grid/traits.rs`:242,258,328,385,455,467; `grid/mod.rs`:192,220; `axes/linear.rs`:536,571,588,610 | `examples/basic/streaming_animation_demo.rs`, `examples/basic/theme_showcase.rs`, `examples/basic/data_transition_demo.rs`, `examples/basic/dashboard_layouts_showcase.rs`, `examples/interactive/interactive_scatter_demo.rs`, `examples/interactive/zoom_pan_hit_test.rs`, `examples/interactive/multi_series_chart.rs`, `examples/common/window.rs`, `examples/platform_optimized_chart.rs`, `tests/axes_traits_comprehensive.rs`, `tests/common/chart_testing.rs`, `tests/common/mod.rs`, `tests/curve_chart_comprehensive.rs`, `tests/error_comprehensive.rs` |
| `ChartError::InvalidConfiguration` | 173 | `legend/types.rs`:213,357; `chart/bar.rs`:539; `chart/heatmap.rs`:379,466,468,633; `chart/boxplot.rs`:310,480; `chart/pie.rs`:199,370; `chart/line.rs`:1600,1604,1736,1740; `chart/scatter.rs`:1100,1104; `style/gradient.rs`:71,259; `axes/scale.rs`:156,425 | `tests/bar_chart_comprehensive.rs`, `tests/error_comprehensive.rs`, `tests/axis_scales_comprehensive.rs` |
| `ChartError::ConfigurationError` | 177 | `legend/builder.rs`:139,159,173,193,207,223,232,311; `legend/types.rs`:174,204,260,318,348,416,477,485,553,570,680,805; `legend/traits.rs`:276,294,442,460; `legend/mod.rs`:64,74,136,234,242; `dashboard/layout.rs`:47; `axes/builder.rs`:133,134,137,239,240,243 | `tests/error_comprehensive.rs` |
| `ChartError::RenderError` | 181 | `chart/stacked.rs`:485,793,882 | `tests/error_comprehensive.rs` |
| `ChartError::LayoutError` | 185 | none | `tests/error_comprehensive.rs` |
| `ChartError::DataError` | 189 | `chart/stacked.rs`:95,135; `data/ring_buffer.rs`:150,168; `data/streaming.rs`:101,328,334,464,469,669,682; `animation.rs`:248,252 | `tests/ring_buffer_tests.rs`, `tests/stacked_chart_comprehensive.rs`, `tests/error_comprehensive.rs` |
| `ChartError::AnimationError` | 194 | none | `tests/error_comprehensive.rs` |

#### 16.3 `DataError` (line 231): variants, consts, constructors

| Item | error.rs line | src (built or matched) | external |
|---|---|---|---|
| `DataError::SeriesNotFound` | 236 | none | `tests/error_comprehensive.rs` |
| `DataError::IndexOutOfBounds` | 243 | none | `tests/error_comprehensive.rs` |
| `DataError::InvalidDataPoint` | 251 | none | `tests/error_comprehensive.rs` |
| `DataError::ScalingError` | 259 | none | `tests/error_comprehensive.rs` |
| `DataError::BufferFull` | 266 | none | `tests/colors_comprehensive.rs`, `tests/data_series_comprehensive.rs`, `tests/error_comprehensive.rs` |
| `DataError::InsufficientData` | 274 | none | `tests/data_aggregation_comprehensive.rs`, `tests/data_series_comprehensive.rs`, `tests/error_comprehensive.rs` |
| `DataError::SERIES_NOT_FOUND` | 348 | none | `tests/error_comprehensive.rs` |
| `DataError::INDEX_OUT_OF_BOUNDS` | 351 | none | `tests/error_comprehensive.rs` |
| `DataError::INVALID_DATA_POINT` | 354 | `data/bounds.rs`:32; `data/streaming.rs`:464,469; `memory.rs`:243 | `tests/memory_comprehensive.rs`, `tests/error_comprehensive.rs`, `tests/data_bounds_comprehensive.rs` |
| `DataError::SCALING_ERROR` | 357 | none | `tests/error_comprehensive.rs` |
| `DataError::BUFFER_FULL` | 360 | `chart/stacked.rs`:95,135; `data/ring_buffer.rs`:150,168; `data/streaming.rs`:101,328,334,669,682; `animation.rs`:248,252; `memory.rs`:248 | `tests/memory_comprehensive.rs`, `tests/ring_buffer_tests.rs`, `tests/stacked_chart_comprehensive.rs`, `tests/error_comprehensive.rs` |
| `DataError::INSUFFICIENT_DATA` | 363 | `data/bounds.rs`:205,234 | `tests/error_comprehensive.rs`, `tests/data_bounds_comprehensive.rs` |
| `DataError::buffer_full` | 282 | `heapless_utils.rs`:94,107,114,157,177,194,196; `data/series.rs`:137,506; `style/colors.rs`:35; `grid/types.rs`:515 | `tests/colors_comprehensive.rs`, `tests/error_comprehensive.rs` |
| `DataError::insufficient_data` | 293 | `data/aggregation.rs`:464,536,622; `data/series.rs`:543 | `tests/error_comprehensive.rs` |
| `DataError::index_out_of_bounds` | 308 | none | `tests/error_comprehensive.rs` |
| `DataError::invalid_data_point` | 323 | none | `tests/error_comprehensive.rs` |
| `DataError::simple` | 333 | none | `tests/error_comprehensive.rs` |

#### 16.4 `DataErrorKind` (line 368)

| Item | error.rs line | src (built or matched) | external |
|---|---|---|---|
| `DataErrorKind::SeriesNotFound` | 370 | none | `tests/error_comprehensive.rs` |
| `DataErrorKind::IndexOutOfBounds` | 372 | none | `tests/error_comprehensive.rs` |
| `DataErrorKind::InvalidDataPoint` | 374 | none | `tests/error_comprehensive.rs` |
| `DataErrorKind::ScalingError` | 376 | none | `tests/error_comprehensive.rs` |
| `DataErrorKind::BufferFull` | 378 | none | `tests/error_comprehensive.rs` |
| `DataErrorKind::InsufficientData` | 380 | none | `tests/error_comprehensive.rs` |

#### 16.5 `AnimationError` (line 420, `animations`)

| Item | error.rs line | src (built or matched) | external |
|---|---|---|---|
| `AnimationError::InvalidDuration` | 425 | none | `tests/error_comprehensive.rs` |
| `AnimationError::AnimationNotFound` | 430 | none | `tests/error_comprehensive.rs` |
| `AnimationError::SchedulerFull` | 435 | none | `tests/error_comprehensive.rs` |
| `AnimationError::InterpolationError` | 440 | none | `tests/error_comprehensive.rs` |
| `AnimationError::InvalidState` | 445 | none | `tests/error_comprehensive.rs` |

#### 16.6 `LayoutError` (line 480)

| Item | error.rs line | src (built or matched) | external |
|---|---|---|---|
| `LayoutError::InsufficientSpace` | 485 | `layout.rs`:46,74,97,120,139,164,190,221,386,397,420,431 | `tests/layout_comprehensive.rs`, `tests/error_comprehensive.rs` |
| `LayoutError::InvalidConfiguration` | 490 | none | `tests/error_comprehensive.rs` |
| `LayoutError::PositioningFailed` | 495 | none | `tests/error_comprehensive.rs` |

#### 16.7 `RenderError` (line 530)

| Item | error.rs line | src (built or matched) | external |
|---|---|---|---|
| `RenderError::DrawingFailed` | 535 | `chart/stacked.rs`:485,793,882; `render/base.rs`:37,82,124,163,238,278,329,355,375,409,448,508,798,805,909,958,977 | `tests/error_comprehensive.rs` |
| `RenderError::TextRenderingFailed` | 540 | `render/base.rs`:637 | `tests/error_comprehensive.rs` |
| `RenderError::ClippingFailed` | 545 | none | `tests/error_comprehensive.rs` |
| `RenderError::ColorConversionFailed` | 550 | none | `tests/error_comprehensive.rs` |

#### Other types and aliases (whole-name matches)

| Item | error.rs line | src (built or matched) | external |
|---|---|---|---|
| `ChartResult` | 587 | nearly every module (the crate-wide result type) | 30 example files, 9 test files |
| `ErrorContext` | 82 | none | `tests/error_comprehensive.rs` |
| `DataErrorKind` | 368 | none | `tests/error_comprehensive.rs` |
| `AnimationResult` | 594 | `prelude.rs`:301; `animation.rs`:446 | `tests/error_comprehensive.rs` |
| `LayoutResult` | 597 | `prelude.rs`:296; `layout.rs`:4,44,70,162,188,219,375,409 | `tests/error_comprehensive.rs` |
| `RenderResult` | 600 | `prelude.rs`:297; `render/base.rs`:3,24,47,70,103,136,174,201,215,292,341,367,385,463,630,655,683,712,789,817,900,944,969,989,1004 | `tests/error_comprehensive.rs` |
| `DataResult` | 590 | `prelude.rs`:296; `heapless_utils.rs`:6,93,104,111,148,175,181,192,567,572; `data/bounds.rs`:4,30,195,223; `data/point.rs`:3,194; `data/aggregation.rs`:87,191,207,219,228,253,318,428,462,534,620; `data/series.rs`:5,81,134,141,152,477,502,536; `memory.rs`:4,240 | `tests/data_series_comprehensive.rs`, `tests/error_comprehensive.rs` |

### 16.8 Conversions

| Impl | Line | Behaviour | Used by |
|---|---|---|---|
| `From<&str> for DataError` | 553 | drops the message, returns `DataError::simple(DataErrorKind::InvalidDataPoint)` | nothing in `src/` relies on it (no `Err("...")?` into `DataResult`). Only `tests/error_comprehensive.rs` calls it |
| `From<DataError> for ChartError` | 561 | lossless, `ChartError::DataError(e)` | every `?` from data code into `ChartResult` |
| `From<AnimationError> for ChartError` | 568 (`animations`) | lossless | never (no `AnimationError` is ever built) |
| `From<LayoutError> for ChartError` | 574 | lossy, always `InvalidConfiguration` | `?` from `layout.rs` users |
| `From<RenderError> for ChartError` | 580 | lossy, always `RenderingError` | `?` from `render/base.rs` users |

### 16.9 `ErrorRecovery` (`src/data/streaming.rs:274`)

It is a configuration enum, not an error type. Its only use is the field `PipelineConfig::error_recovery` (`streaming.rs:256`) and its default `ContinueOnError` (`streaming.rs:303`). **Nothing ever reads the field.** `StreamingDataPipeline` behaves the same for all three values. It is in the prelude (line 258) and has no user in examples, tests, benches or hardware.

### 16.10 Unused, duplicate and overlapping items

| Finding | Items |
|---|---|
| Never built anywhere in `src/` | `ChartError::LayoutError(_)`, `ChartError::AnimationError(_)`, the whole `AnimationError` (all 5 variants), `DataError::{SeriesNotFound, IndexOutOfBounds, ScalingError}`, `DataError::{SERIES_NOT_FOUND, INDEX_OUT_OF_BOUNDS, SCALING_ERROR}`, `DataError::{index_out_of_bounds, invalid_data_point, simple}` (except `simple` from `From<&str>`), `DataErrorKind` (except inside `simple`), `LayoutError::{InvalidConfiguration, PositioningFailed}`, `RenderError::{ClippingFailed, ColorConversionFailed}`, `ErrorContext::with_numeric` outside the `DataError` constructors |
| Exact duplicate | `ChartError::ConfigurationError` = `ChartError::InvalidConfiguration` (the doc promises context that it does not carry). `DataErrorKind` = the variant names of `DataError`. `DataError::X { context: None }` = `DataError::X_CONST` = `DataError::x(..)` (three spellings of one value) |
| Overlap | `ChartError::MemoryFull` vs `DataError::BufferFull`. `ChartError::InvalidData` vs `DataError::InvalidDataPoint`. `ChartError::InsufficientData` vs `DataError::InsufficientData`. `ChartError::RenderingError` vs `ChartError::RenderError(RenderError::DrawingFailed)` (which `From<RenderError>` turns into `RenderingError` anyway). `LayoutError::InvalidConfiguration` vs `ChartError::InvalidConfiguration` |
| Feature-shaped | `ChartError::AnimationError` exists only with `animations`. A dependency that turns on `animations` changes `ChartError` for every crate in the build, and breaks their exhaustive `match`es |
| Size | `ErrorContext` is the payload of every `DataError` variant. It makes `DataError`, and with it `ChartError` and every `ChartResult<()>`, about 56 bytes on x86-64 (measured in Part 2, 10.1), and roughly half that on 32-bit MCUs. Without it, both are 1-2 bytes |
| Not an error | `ErrorRecovery` (16.9) is a dead configuration knob |

## 17. Error types: proposal

| Item | Proposal | Tag | Reason / constraint |
|---|---|---|---|
| `ChartError` | **non_exhaustive**, keep | NOW | The main error (20 example files, 14 test files, README). Adding a variant must not be breaking after 1.0 |
| `ChartError::{InsufficientData, InvalidRange, InvalidConfiguration, RenderingError, DataError(_)}` | keep | NOW | Used widely, distinct meanings |
| `ChartError::ConfigurationError` | **merge** into `InvalidConfiguration` | NOW | All builders are outside reserved files: `legend/{builder,types,traits,mod}.rs`, `axes/builder.rs`, `dashboard/layout.rs`. `tests/error_comprehensive.rs` is updated |
| `ChartError::LayoutError(_)` | **remove** | NOW | Never built. `From<LayoutError>` keeps mapping to `InvalidConfiguration` (doc it as lossy) |
| `ChartError::AnimationError(_)` | **remove** (with `AnimationError`) | NOW | Never built, and feature-shaped |
| `ChartError::RenderError(_)` | **merge** into `RenderingError`, then remove | DEFERRED (#709) | Built only in `src/chart/stacked.rs:485,793,882` (reserved). Until #709 lands it stays, covered by `#[non_exhaustive]` |
| `ChartError::MemoryFull` | keep. A merge into `DataError(DataError::BufferFull)` is the later option | DEFERRED (#709, #707) | Built in `src/chart/{bar,pie,line,curve,scatter,stacked}.rs` (#709) and `heatmap/boxplot/error_bar` (#707), as well as non-reserved `math/interpolation.rs`, `style/gradient.rs`, `dashboard/*`. One merge commit after both plans land |
| `ChartError::InvalidData` | keep. A merge into `DataError(DataError::InvalidDataPoint)` is the later option | DEFERRED (#707) | Built mostly in `src/chart/boxplot.rs` (#707), also `axes/scale.rs`. Matched by 2 examples |
| `DataError` | **non_exhaustive**. Becomes a plain enum of **unit** variants `InvalidDataPoint`, `BufferFull`, `InsufficientData` | NOW | In public signatures (`StaticDataSeries::push -> DataResult<()>` and the `data::*` helpers). Struct variants with a public `context` field are a large API to keep stable, and they cost stack (16.10) |
| `DataError::{SeriesNotFound, IndexOutOfBounds, ScalingError}` and their consts | **remove** | NOW | Never built |
| `DataError::{buffer_full, insufficient_data, index_out_of_bounds, invalid_data_point, simple}` | **remove**. Callers write the unit variant | NOW | Callers: `data/series.rs:137,506,543`, `data/aggregation.rs:464,536,622`, `style/colors.rs:35`, `grid/types.rs:515` (and `heapless_utils.rs`, which prelude-narrow deletes; if errors-narrow lands first, it updates those 7 calls too). None is in a reserved file |
| `DataError::{INVALID_DATA_POINT, INSUFFICIENT_DATA}` | **remove** | NOW | Callers `data/bounds.rs:32,205,234`, `data/streaming.rs:464,469`, `memory.rs:243` are not reserved |
| `DataError::BUFFER_FULL` | keep as `#[doc(hidden)] pub const BUFFER_FULL: Self = Self::BufferFull;`, and remove it later | removal DEFERRED (#709) | `src/chart/stacked.rs:95,135` builds `ChartError::DataError(DataError::BUFFER_FULL)`. Do not use `#[deprecated]`: the use inside the crate would fail `clippy -D warnings`. The non-reserved callers (`data/ring_buffer.rs`, `data/streaming.rs`, `animation.rs`, `memory.rs:248`) switch to `DataError::BufferFull` NOW |
| `ErrorContext` | **remove** | NOW | Decision: no code reads it. It only feeds the `Display` suffix "during X (hint: Y)". It is the whole size cost of `DataError` (16.10). With unit variants, the `Display` text is the variant's message. If context is wanted again later, it can be added behind a `#[non_exhaustive]` enum without breaking anyone |
| `DataErrorKind` | **remove** | NOW | A copy of `DataError`'s variant names "for backwards compatibility" in a 0.x crate. If it were kept, it would get `#[non_exhaustive]` |
| `AnimationError` (+ its `Display`, `Error`, `From`) | **remove** | NOW | Never built. Its alias's only user is `StreamingAnimator::update_with_delta` (`src/animation.rs:446`, which always returns `Ok(false)`); that becomes `ChartResult<bool>`. If maintainers prefer to keep it, then: non_exhaustive, and make `ChartError::AnimationError` ungated |
| `AnimationResult` | **remove** | NOW | see above |
| `LayoutError` | **non_exhaustive**, keep `InsufficientSpace`. **Remove** `InvalidConfiguration`, `PositioningFailed` | NOW | `layout.rs` returns it. The two removed variants are never built |
| `RenderError` | **non_exhaustive**, keep `DrawingFailed`, `TextRenderingFailed`. **Remove** `ClippingFailed`, `ColorConversionFailed` | NOW | `render/base.rs` returns it. The two removed variants are never built. `src/render/optimized.rs` (#711) builds none of them |
| `ChartResult`, `DataResult`, `LayoutResult`, `RenderResult` | keep | NOW | In public signatures |
| `From<&str> for DataError` | **remove** | NOW | It silently turns any message into `InvalidDataPoint`. If the errors-narrow compile finds a user, keep it and record it |
| `From<DataError>`, `From<LayoutError>`, `From<RenderError>` for `ChartError` | keep. Document the last two as lossy | NOW | `?` across layers |
| `impl std::error::Error` (gated on `std`) | keep, and drop the removed arms from `source()` | NOW | Moving to `core::error::Error` (stable since 1.81, MSRV 1.88) would add API rather than narrow it, so it is not in this plan (see the report/Handoff) |
| `ErrorRecovery` | **remove**, together with the never-read field `PipelineConfig::error_recovery` | NOW | Decision (16.9): a knob that changes nothing should not be stabilised. Only `src/data/streaming.rs` (lines 256, 272-281, 303) and the prelude line 258 change. Fallback, if the maintainers want to keep the knob for a future implementation: keep it and add `#[non_exhaustive]`, document that the pipeline ignores it today, and move it out of the prelude |

## 18. Names the hardware and board crates need

Found by reading the four crates (`hardware/frdm-mcxa153/src/main.rs`, `hardware/m5stack-core-basic/src/main.rs`, `examples/boards/stm32f4-ssd1306/src/main.rs`, `examples/boards/rp2040-st7789/src/main.rs`) and the reserved `tests/stack-usage/src/main.rs`. All of them do `use embedded_charts::prelude::*;`. "explicit" means the crate also imports the name itself from `embedded_graphics`, so it does not depend on the prelude for it.

| Name | Kind | frdm | m5 | stm32f4 | rp2040 | stack-usage | Needs the prelude? |
|---|---|---|---|---|---|---|---|
| `LineChart`, `BarChart`, `PieChart` | chart types | yes | yes | yes | yes | yes | **yes** |
| `BarWidth` | builder parameter | yes | yes | - | - | yes | **yes** |
| `StaticDataSeries`, `Point2D` | data | yes | yes | yes | yes | yes | **yes** |
| `Chart` | trait (`chart.draw(..)`) | yes | yes | yes | yes | yes | **yes** |
| `ChartBuilder` | trait (`builder.build()`; line/bar/pie builders have no inherent `build`) | yes | yes | yes | yes | yes | **yes** |
| `Point` | embedded-graphics | yes (`Point::zero()`) | explicit (`embedded_graphics::prelude::*`) | yes | yes | yes | **yes** |
| `Size` | embedded-graphics | explicit | explicit | yes | yes | explicit | **yes** (boards) |
| `DrawTarget` | trait (`display.clear(..)`) | explicit | explicit | yes | yes | explicit | **yes** (boards) |
| `RgbColor` | trait (`Rgb565::BLACK`, `Rgb565::GREEN`) | - | explicit | - | yes | - | **yes** (rp2040) |
| `Rectangle`, `BinaryColor`, `Rgb565` | embedded-graphics | explicit | explicit | explicit | explicit | explicit | no, but kept anyway (14.1) |
| `OriginDimensions`, `Pixel` | embedded-graphics | explicit | - | - | - | explicit | no, but kept anyway (14.2) |
| `ChartConfig` | returned by `chart.config()`, never named | - | - | - | - | - | no, kept anyway |

So prelude-narrow must keep at least: **`Chart`, `ChartBuilder`, `LineChart`, `BarChart`, `PieChart`, `BarWidth`, `StaticDataSeries`, `Point2D`, `Point`, `Size`, `DrawTarget`, `RgbColor`** (marked **H** in 14). The m5stack crate also imports `embedded_graphics::prelude::*` itself, so names that are in both globs resolve to the same item and do not conflict. `WebColors` (`Rgb565::CSS_*`) comes from that import. It is kept in the prelude anyway.

How to check: `hardware/frdm-mcxa153` builds for `thumbv8m.main-none-eabi`. `examples/boards/*` build in CI's Board Examples job (`thumbv7em-none-eabihf` and `thumbv6m-none-eabi`). `tests/stack-usage` builds for `thumbv8m.main-none-eabi`. `hardware/m5stack-core-basic` needs the esp (Xtensa) toolchain, which this machine pool does not have. Its names are listed above, and it uses no name that the other crates do not also use, except `WebColors`, which comes from its own import.

## 19. Implementation split

Each item ends with the project checks green: `cargo fmt --all -- --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo test` and `cargo test --all-features` (doctests included); `cargo +1.88.0 check`; the `thumbv6m-none-eabi` no_std build without `alloc` (`cargo build --no-default-features --features "<CI set>" --target thumbv6m-none-eabi`, and `tests/no-alloc-link`); and, if any name `hardware/frdm-mcxa153` imports could change, `cargo build --release --target thumbv8m.main-none-eabi` in `hardware/frdm-mcxa153` (it should not need edits; hardware/ is off limits). Each item adds its lines under `## [Unreleased]` / `### Breaking changes` in docs/CHANGELOG.md. That section does not exist yet, so the first item to land creates it directly under `## [Unreleased]`, above `### Added`, as in 0.4.0. Before starting, each item re-runs the greps of section 16 or 14 on the current tip, because #707/#709 may have changed reserved files. Anything that has since started using an item scheduled for removal stays, and is recorded here as DEFERRED.

### 19a. errors-narrow

Files: `src/error.rs`; `src/data/streaming.rs` (the `DataError` callers and `ErrorRecovery`/`PipelineConfig::error_recovery` only); `src/animation.rs` (`update_with_delta` signature and the `BUFFER_FULL` uses); `src/legend/{builder,types,traits,mod}.rs`, `src/axes/builder.rs`, `src/dashboard/layout.rs` (`ConfigurationError` -> `InvalidConfiguration`); `src/data/{series,aggregation,bounds,ring_buffer}.rs`, `src/style/colors.rs`, `src/grid/types.rs`, `src/memory.rs`, `src/heapless_utils.rs` (if it still exists) for the `DataError` callers; `src/prelude.rs` **only** lines 258 (`ErrorRecovery`) and 300-301 (`AnimationError`, `AnimationResult`), which would no longer compile; and the tests that use removed items (`tests/error_comprehensive.rs` mostly, plus `tests/{colors,data_series,data_aggregation,data_bounds,memory,ring_buffer,layout}_comprehensive.rs`/`tests/ring_buffer_tests.rs`). Not to be touched: `src/chart/**`, `src/interaction.rs`, `src/platform/**`, `src/render/optimized.rs`, `hardware/**`.

Steps:
1. Add `#[non_exhaustive]` to `ChartError`, `DataError`, `LayoutError`, `RenderError`.
2. `DataError` = `InvalidDataPoint | BufferFull | InsufficientData` (unit variants). Delete `ErrorContext`, `DataErrorKind`, the five constructor fns, and the consts except a `#[doc(hidden)] pub const BUFFER_FULL` (until #709 lets `src/chart/stacked.rs` change). Rewrite the `Display` text without context.
3. `ChartError`: delete `ConfigurationError` (callers use `InvalidConfiguration`), `LayoutError(_)`, `AnimationError(_)`. Keep `RenderError(_)` (DEFERRED, stacked.rs). Update `source()` and `Display`.
4. Delete `AnimationError`, `AnimationResult` and their impls. `StreamingAnimator::update_with_delta -> ChartResult<bool>`.
5. `LayoutError`: delete `InvalidConfiguration`, `PositioningFailed`. `RenderError`: delete `ClippingFailed`, `ColorConversionFailed`.
6. Delete `impl From<&str> for DataError`. Document `From<LayoutError>`/`From<RenderError>` as lossy.
7. Delete `ErrorRecovery` and `PipelineConfig::error_recovery`.
8. Update the module docs and doctests of `src/error.rs`. The `src/chart/{line,bar}.rs` doctests use `Ok::<(), embedded_charts::error::DataError>(())`, which still compiles.
9. Optional, as a pin of this item's work: a `compile_fail` doctest in `src/error.rs` with an exhaustive `match` on `ChartError` without `_`, which proves `#[non_exhaustive]`.

CHANGELOG (`### Breaking changes`), to paste as is:

```markdown
- **Error enums are `#[non_exhaustive]`:** `ChartError`, `DataError`, `LayoutError` and `RenderError`. A `match` on them outside the crate needs a wildcard arm.
- **`DataError` has unit variants only:** `InvalidDataPoint`, `BufferFull`, `InsufficientData`. `ErrorContext`, `DataErrorKind`, `DataError::simple`, the constructors `buffer_full`/`insufficient_data`/`index_out_of_bounds`/`invalid_data_point` and the never-returned `SeriesNotFound`, `IndexOutOfBounds` and `ScalingError` (with their constants) are removed. Write `DataError::BufferFull` instead of `DataError::BufferFull { .. }`, `DataError::BUFFER_FULL` or `DataError::buffer_full(..)`. `ChartError` and `ChartResult` become much smaller.
- **`ChartError::ConfigurationError` is merged into `ChartError::InvalidConfiguration`.** `ChartError::LayoutError(_)` (never returned) is removed; `From<LayoutError>` still gives `InvalidConfiguration`.
- **`AnimationError`, `AnimationResult` and `ChartError::AnimationError` are removed** (never returned). `StreamingAnimator::update_with_delta` returns `ChartResult<bool>`.
- **Removed never-returned variants:** `LayoutError::InvalidConfiguration`, `LayoutError::PositioningFailed`, `RenderError::ClippingFailed`, `RenderError::ColorConversionFailed`.
- **`impl From<&str> for DataError` is removed** (it discarded the message and always gave `InvalidDataPoint`).
- **`ErrorRecovery` and `PipelineConfig::error_recovery` are removed**; the streaming pipeline never read them.
```

### 19b. prelude-narrow

Files: `src/prelude.rs`, `src/lib.rs`, `src/heapless_utils.rs` (deleted), then whatever stops compiling in `examples/**` (not `examples/boards`, which must not need changes), `tests/**` (not `tests/stack-usage`), `benches/**`, doc comments outside reserved files (`src/lib.rs`, `src/prelude.rs`, `src/error.rs`, `src/data/**`, `src/axes/**`, `src/fluent.rs`, `src/style/**`, ...), `README.md`, `docs/EXAMPLES.md`. Not to be touched: `src/chart/**`, `src/interaction.rs`, `src/platform/**`, `src/render/optimized.rs`, `hardware/**`, `tests/stack-usage/**`.

What the prelude keeps (everything else in 14 goes):
- Traits: `Chart`, `ChartBuilder`, `ChartConfig`, `Margins`, `DataPoint`, `DataSeries`.
- Charts, per feature: `LineChart`, `LineChartBuilder`, `LineChartStyle`, `MarkerShape`, `MarkerStyle`, `CurveChart`, `CurveChartBuilder`, `InterpolationConfig`, `InterpolationType`, `AnimatedLineChart(+Builder)`; `BarChart`, `BarChartBuilder`, `BarChartStyle`, `BarOrientation`, `BarWidth`, `AnimatedBarChart(+Builder)`; `PieChart`, `PieChartBuilder`, `PieChartStyle`; the 11 scatter names; the 12 gauge names (incl. `GaugeTickStyle`); the 6 stacked names; the heatmap, box-plot and error-bar names (#707); the 5 `interaction` names (DEFERRED, #707).
- Data: `Point2D`, `StaticDataSeries`, `MultiSeries`, `DataBounds`.
- Style: `LineStyle`, `FillStyle`, `BorderStyle`, `StrokeStyle`, `LinePattern`, `ColorPalette`, `Theme`.
- Grid, until #709 changes `src/chart/line.rs:403`: `LinearGrid`, `GridSpacing`, `GridOrientation`.
- Errors: `ChartError`, `ChartResult`, `DataError`, `DataResult`.
- embedded-graphics, explicit (replaces the glob): `BinaryColor`, `Rgb565`, `Circle`, `Line`, `Rectangle`, `Point`, `Size`, `DrawTarget`, `Drawable`, `Pixel`, `PixelColor`, `RgbColor`, `WebColors`, `Dimensions`, `OriginDimensions`, `Primitive`.
- Macro: `data_points!`.

Names dropped from the prelude, and where users find them afterwards:

| Dropped from the prelude | Afterwards |
|---|---|
| `Math`, `Number`, `NumericConversion` | `embedded_charts::math::{Math, Number, NumericConversion}` (the crate-root `embedded_charts::{Math, Number}` is removed too) |
| `IncrementalChart`, `StylableChart`, `AnimatedChart`, `StreamingChart`, `AxisChart`, `LegendChart` | `embedded_charts::chart::traits::*` |
| the 24 `legend::` names, `CompactLegendEntry`, `CustomLayoutParams`, `CustomLegendEntry`, `StandardLegendEntry`, `SymbolShape` | `embedded_charts::legend::{..}` / `legend::types::{..}` |
| `LegendMarkerShape`, `LegendMarkerStyle`, `LegendPos` (aliases) | `legend::types::{MarkerShape, MarkerStyle}`, `legend::LegendPosition` |
| the 11 `axes::` names, `presets`, `Axis`, `AxisRenderer`, `Tick`, `TickGenerator`, `calculate_nice_range*`, `RangeCalculationConfig` | `embedded_charts::axes::{..}` (`axes` re-exports its submodules), `axes::presets` |
| the grid names except the DEFERRED three, `TickAlignedGrid` | `embedded_charts::grid::{..}` |
| `calculate_bounds`, `calculate_multi_series_bounds`, `FloatBounds`, `IntBounds`, `IntPoint`, `TimestampedPoint`, `SlidingWindowSeries` | `embedded_charts::data::{..}` |
| the 20 `data::streaming` names (except `ErrorRecovery`, removed by 19a) | `embedded_charts::data::streaming::{..}` (also `data::{..}`) |
| `ColorInterpolation`, `ColorUtils`, `FillPattern`, `LineCap`, `LineJoin`, `rgb565_palettes` | `embedded_charts::style::{..}` |
| `ChartLayout`, `ComponentPositioning`, `Viewport` | `embedded_charts::layout::{..}` |
| `ChartRenderer`, `ClippingRenderer`, `EnhancedChartRenderer`, `PrimitiveRenderer`, `AnimationFrameRenderer`, `TextRenderer` | `embedded_charts::render::{..}`, `render::text::TextRenderer` |
| `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow`, `MemoryStats` | `embedded_charts::memory::{..}` |
| `LayoutError`, `LayoutResult`, `RenderError`, `RenderResult` | `embedded_charts::error::{..}` |
| `AnimationError`, `AnimationResult` | removed by 19a |
| `ChartAnimator`, `EasingFunction`, `Interpolatable`, `MultiStateAnimator`, `Progress`, `StreamingAnimator`, `TimeBasedProgress` | `embedded_charts::animation::{..}` |
| `ManualTimeProvider`, `Microseconds`, `Milliseconds`, `MonotonicTimeProvider`, `TimeProvider`, `StdTimeProvider` | `embedded_charts::time::{..}` |
| `fluent_quick`, `FluentChart`, `ChartPreset` | `embedded_charts::fluent::{quick, Chart, ChartPreset}` |
| embedded-graphics glob names not in the kept list (`DrawTargetExt`, `Angle`, `AngleUnit`, `ImageDrawable`, `ImageDrawableExt`, `ContiguousIteratorExt`, `PixelIteratorExt`, `RawData`, `ToBytes as _`, `GrayColor`, `IntoStorage`, `ContainsPoint`, `OffsetOutline`, `PointsIter`, `Transform`) | `embedded_graphics::prelude::*` (or `embedded_charts::embedded_graphics::prelude::*`) |
| `String`, `Vec` (heapless) | `heapless::{String, Vec}` or `embedded_charts::heapless::{String, Vec}`. With the `std` feature, a bare `Vec`/`String` under `use prelude::*` now means std's |
| `sizes`, `string`, `vec`, `CircularBuffer`, `HeaplessConfig`, `HeaplessPool`, `heapless_string!`, `heapless_vec!` | removed with `heapless_utils` |
| `prelude::types::*`, `prelude::constants::*`, `prelude::quick::*` | removed. Write `LineChart<Rgb565>`, `StaticDataSeries<Point2D, 256>`, `Margins::all(10)`, `LineChart::builder()`, `Theme::dark()` etc. |
| `chart_config!` (prelude re-export) | `embedded_charts::chart_config!` |

Also in `src/lib.rs`: delete `pub mod heapless_utils;` and `pub use math::{Math, Number};`. Leave `pub mod platform`, `pub mod interaction`, the two dependency re-exports, `VERSION` and `config` unchanged. Rewrite the prelude module doc (lines 1-125) to describe the new contents.

Expected fallout, from the name greps (the compile run is final): 16 example files that draw legends (`StandardLegendBuilder`, `StandardLegendRenderer`, `LegendOrientation`, `LegendPos`, `PositionCalculator`, `SymbolShape`); 7 example/test files that animate (`ChartAnimator`, `EasingFunction`, `TimeBasedProgress`, ...); 3 for time providers; 3 that use `presets`; `examples/basic/axis_demo.rs` (range helpers); `examples/interactive/unified_streaming_demo.rs` (streaming); `examples/basic/data_transition_demo.rs` (`Number`); `examples/basic/production_ready_demo.rs` and `tests/chart_curve_tests.rs` (`GridSystem`, axes); `tests/animation_integration_tests.rs` (`AnimatedChart`); `benches/chart_benchmarks.rs` (`SlidingWindowSeries`); and every file that used heapless `Vec`/`String` through the prelude. If a doctest in a reserved file (14.5) or a board/hardware crate (18) fails, put that name back, and record it here as DEFERRED.

CHANGELOG (`### Breaking changes`), to paste as is:

```markdown
- **The prelude is narrowed.** It now holds the chart types with their builders and styles, the data series and point types, the core traits (`Chart`, `ChartBuilder`, `ChartConfig`, `Margins`, `DataSeries`, `DataPoint`), the main style types, `ChartError`/`ChartResult`/`DataError`/`DataResult`, the `data_points!` macro and an explicit list of embedded-graphics names. Legend, axis, grid (except `LinearGrid`, `GridSpacing`, `GridOrientation`), streaming, memory, renderer, layout, animation, time, fluent and math items moved out; import them from their modules (`embedded_charts::legend`, `::axes`, `::grid`, `::data::streaming`, `::memory`, `::render`, `::layout`, `::animation`, `::time`, `::fluent`, `::math`).
- **The prelude no longer re-exports `embedded_graphics::prelude::*`** but a fixed list (`BinaryColor`, `Rgb565`, `Circle`, `Line`, `Rectangle`, `Point`, `Size`, `DrawTarget`, `Drawable`, `Pixel`, `PixelColor`, `RgbColor`, `WebColors`, `Dimensions`, `OriginDimensions`, `Primitive`). Import other names from `embedded_graphics::prelude`.
- **The prelude no longer re-exports `heapless::String` and `heapless::Vec`.** Use `heapless::{String, Vec}` (or `embedded_charts::heapless`). With `std`, a bare `Vec`/`String` now means the standard library's.
- **Removed `prelude::types`, `prelude::constants` and `prelude::quick`**, the `heapless_utils` module with the `heapless_string!`/`heapless_vec!` macros, and the crate-root re-exports `embedded_charts::{Math, Number}` (use `embedded_charts::math`).
```

### 19c. prelude-pin

Built on 19b's result. Files: `tests/prelude_api.rs` (new) and doc comments in `src/prelude.rs` (`compile_fail` doctests). Not a breaking change.

What it pins:
1. **Positive (tests/prelude_api.rs):** with only `use embedded_charts::prelude::*;`, every name kept in 19b resolves, each under its feature `#[cfg]`. Name each type in a type position (`let _: Option<LineChart<Rgb565>> = None;`), each trait in a bound (`fn _t<T: Chart<Rgb565>>() {}`), and call the macro once. Include one function that reproduces the board scenario (section 18) using the prelude only: build line/bar/pie with `ChartBuilder::build`, draw them with `Chart::draw` into a small `DrawTarget`, and use `Point`, `Size`, `Rgb565::BLACK` (`RgbColor`) and `BarWidth::Fixed`. Under `#[cfg(feature = "std")]`, check that a bare `Vec<u8>` is std's (`let v: Vec<u8> = Vec::new();`, which does not compile with heapless's `Vec<T, N>`).
2. **Negative (`compile_fail` doctests in `src/prelude.rs`):** one doctest per removed group, each otherwise valid, so it fails for the missing name only. Write a positive twin with the module path next to each. Representative names: `StandardLegendBuilder`, `LegendPos`, `LinearAxis`, `presets`, `TickBasedGrid`, `calculate_bounds`, `ChartMemoryManager`, `ChartRenderer`, `ChartLayout`, `LayoutError`, `Math` (also `embedded_charts::Number` at the root), `FluentChart`, `ManualTimeProvider`, `ChartAnimator` and `StreamingChartManager` (both `animations`, which the default `std` enables), `DrawTargetExt`, `HeaplessPool`, `prelude::types::StandardDataSeries`, `prelude::constants::DEFAULT_MARGINS`, `prelude::quick::line_chart`, `AnimationError`, `ErrorRecovery`. Doctests run with the default features, so pick names that exist with the defaults, or gate the doctest's body.
3. Do not pin the DEFERRED names (`LinearGrid`, `GridSpacing`, `GridOrientation`, the `interaction` names) either way. They are expected to move when #709/#707 land.

CHANGELOG: no `Breaking changes` line. Optionally, under `### Added`:

```markdown
- **Prelude API test:** `tests/prelude_api.rs` and `compile_fail` doctests pin the contents of the prelude.
```

## 20. Differences from Part 2 (plan #713)

| Topic | Part 2 | Part 3 (#715) | Why |
|---|---|---|---|
| Reserved files | specific chart files of #709/#707 | all of `src/chart/**` (#709), `hardware/**` (#710), `tests/stack-usage` | #715's plan constraints |
| `DataError::BUFFER_FULL` | removed | kept `#[doc(hidden)]` until #709 lands | `src/chart/stacked.rs:95,135` builds it |
| `ChartError::RenderError(_)` | removed | DEFERRED | built in `src/chart/stacked.rs` |
| `DataError`, `DataResult` in the prelude | removed | kept | `StaticDataSeries::push -> DataResult`, called by every user; guidance "error and result types in the prelude" |
| `AnimatedLineChart(+Builder)`, `AnimatedBarChart(+Builder)` | removed from the prelude | kept | they are chart types and builders, like the `AnimatedStacked*` types that both parts keep |
| `MemoryStats` re-export in `data::streaming`, `#[doc(hidden)] memory` | yes | no: `memory` stays public, only leaves the prelude | not needed for narrowing the prelude/errors |
| `config::system_category()` | removed | unchanged | neither prelude nor error type |
| `ErrorRecovery` | not covered | removed (16.9, 17) | in #715's scope |
| e-g explicit list | `Point, Size, DrawTarget, Drawable, PixelColor, RgbColor, WebColors` (+ colours, primitives) | adds `Pixel`, `Dimensions`, `OriginDimensions`, `Primitive` | `Pixel`/`OriginDimensions` are what a `DrawTarget` impl needs (boards, stack-usage, no-alloc-link); `Dimensions`/`Primitive` are what drawing code calls (`bounding_box`, `into_styled`), so reserved doctests are safe |
