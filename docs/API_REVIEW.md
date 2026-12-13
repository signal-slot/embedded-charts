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
