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
