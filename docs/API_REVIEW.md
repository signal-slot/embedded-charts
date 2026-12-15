# Public API review for v1.0.0

ROADMAP.md v1.0.0 asks to "review and narrow the public API (prelude, error types)". This document is the review: an inventory of the prelude, the crate root and the error types, who uses each item, and the keep / hide / remove decision for each with the reason. The rules it applies are in [POLICY.md](POLICY.md#public-api-policy). Every breaking change it records as done is listed under `[Unreleased]` / `### Breaking changes` in [CHANGELOG.md](CHANGELOG.md).

**Inventory tool:** `public-api` 0.53.0, the library behind `cargo-public-api` 0.53.0, reading nightly rustdoc JSON (format version 61); see section 7 for the wrapper and the commands.

**How to read this file.** It has two parts, written at different times:

- **Part 1 (sections 1 to 6)** is the inventory and the first proposal, written against commits `0ba9011` to `2d06214`. Its inventories, usage counts and "still open" tags describe the code *before* the narrowing steps below. They are kept as the record of what was measured. **Where Part 1 and the status below differ, the status below and Part 2 are current.**
- **Part 2 (sections 7 to 12)** is the decision table the narrowing steps followed. Each row carries its outcome. Section 13 gives the current result per type and the open follow-ups.

**Status at `74178f1` (`main` HEAD; earlier status text was written at `f84237f`; `a95f67f`, the integration tip the narrowing was checked at, is its ancestor, and the commits since touch no file this review covers). The tip contains the narrowing commits `18436f7`, `26a53f5`, `b48a896` and `5fbf8c3` (checked with `grep` and `cargo build` against `src/`).**

- [x] **Inventory (api-inventory): done.** Sections 1 to 3 and 7 to 10.
- [x] **Errors (errors-narrow): done.** Final commit on `main`: `74178f1`. `ChartError`, `DataError`, `LayoutError` and `RenderError` are `#[non_exhaustive]`. `ErrorContext`, `DataErrorKind` and `AnimationError` (with `AnimationResult`) are removed; redundant variants are removed or merged (section 13.1). Commits `18436f7` and `26a53f5`.
- [x] **Prelude (prelude-slim): done.** `src/prelude.rs` has 22 `pub use` lines (it had 53 in the section 8.1 baseline and 262 top-level names at `0ba9011`). `prelude::types`, `prelude::constants` and `prelude::quick` are gone. Pinned by `tests/prelude_api.rs`. Commit `b48a896`. Four groups stay on purpose (D1, D4): the three grid names `GridSpacing`, `LinearGrid`, `GridOrientation`, and `interaction::*`.
- [x] **Crate-root internals (lib-internals): done.** `heapless_utils` (with `heapless_string!` and `heapless_vec!`), `embedded_charts::Number` and `config::system_category` are removed; `memory` is `#[doc(hidden)]`. Commit `5fbf8c3`.
- [x] **Verify (api-verify): done.** Listings regenerated and diffed against the baseline; project checks green.
- [ ] **Follow-ups owned by other plans, not done here:** D1, D2, D4 (plans #709 and #707), D3 (plan #711), D8 (`hardware/`). See section 13.2.
- [x] **`ErrorRecovery` (D9): done in `74178f1`.** It is `#[non_exhaustive]`, out of the prelude, and its doc comment says the pipeline stores it and does not act on it. **Decided and done:** the move to `core::error::Error` (10.6). **Not decided:** the `chart::*` duplicate-path question (D5). `src/dashboard/panel.rs` (dead file, section 3.10) is being deleted by item dashboard-panel.

**Snapshot of the inventories.** Sections 1 and 2 list `src/prelude.rs` and `src/lib.rs` at `2d06214`; section 3 lists `src/error.rs` at `32d879d` and `2d06214`. Those listings are the *before* state. For the current state read section 13, `src/prelude.rs`, `src/error.rs` and `src/lib.rs`. The usage counts were taken at `32d879d` and `5bf221a` and not re-run.

**Summary of the outcome.**

- Prelude: 262 top-level names, a glob of `embedded_graphics::prelude` and 40 names in three submodules at `0ba9011`. `e2d427c` moved 95 names out; `b48a896` removed the rest of what Part 2 section 8 lists. What remains is the chart traits, the chart types with builders and styles, `Point2D`/`StaticDataSeries` and friends, the style and theme types, `ChartError`/`ChartResult`, a short list of embedded-graphics names and the `data_points!` macro. Everything removed stays reachable by its module path.
- Errors: four `#[non_exhaustive]` enums (`ChartError` 7 variants, `DataError` 3, `LayoutError` 1, `RenderError` 2), all unit variants except `ChartError::DataError(DataError)`. `ChartError` and `ChartResult<()>` are 1 byte (were 56 on x86-64).
- Crate root: dead helpers removed, `memory` hidden. `platform` and `render::optimized` stay public until plan #711 decides (D3).

## How usage was measured

Two methods, because `use embedded_charts::prelude::*` hides which names a file takes from the prelude.

1. **Name search (the tables in sections 1 to 3).** Each cell is the number of `.rs` files in that consumer that contain the identifier as a whole word, with `//` comments and string literals removed. `·` means none. A search by name counts a use by module path as well as a use through the glob, and it cannot see a trait that is only needed for its methods (`Chart` for `.draw()`, `ChartBuilder` for `.build()`). Common words (`Line`, `Vec`, `String`, `Chart`, `Grid`, `Axis`, `Tick`, `Theme`, `Legend`) also match other things. Module-like names (`presets`, `sizes`, `string`, `vec`, `quick`, `types`, `constants`, `rgb565_palettes`, `fluent_quick`) are counted only as `name::`, macros only as `name!`.
2. **Compilation (sections 4.5 and 4.6).** For the hardware and board crates the glob was replaced with an explicit `use embedded_charts::prelude::{...}` list that was grown until the crate compiled. That list is exact. The proposal was also applied to a scratch copy and every consumer that can be built here was built.

Consumer columns:

| Column | Files | `.rs` files | of which `use ...prelude::*` |
|---|---|--:|--:|
| EX | `examples/` without `examples/boards` | 42 | 42 |
| BD | `examples/boards/stm32f4-ssd1306`, `examples/boards/rp2040-st7789` | 2 | 2 |
| TS | `tests/*.rs`, `tests/common/` | 51 | 34 |
| NS | `tests/no-alloc-link`, `tests/stack-usage` | 3 | 2 |
| BN | `benches/` | 9 | 8 |
| FR | `hardware/frdm-mcxa153` | 2 | 1 |
| M5 | `hardware/m5stack-core-basic` | 2 | 1 |
| HW | `hardware/chart-bench`, `hardware/host-reference` (added to `hardware/` after the plan was written) | 10 | 2 |
| DOC | doc comments in `src/` (doc-tests), `README.md`, `docs/*.md` except this file and the changelog | 82 | – |

## 1. Inventory of the prelude (`src/prelude.rs`)

The groups and their order are those of the file at `2d06214`; every name in the tables below is exported by `src/prelude.rs` now, and 1.6 lists the names that `e2d427c` removed. "From" is the module the name is re-exported from, relative to the crate root. "Proposal" is explained in section 4. The usage counts are from `32d879d`.

### 1.1 Top-level re-exports

#### Core traits

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `Chart` | `chart::traits` | – | 6 | · | 18 | · | 3 | · | · | · | 15 | keep |
| `ChartBuilder` | `chart::traits` | – | 6 | · | 10 | · | 4 | · | · | · | · | keep |
| `ChartConfig` | `chart::traits` | – | 16 | · | 16 | · | 7 | · | · | · | 3 | keep |
| `IncrementalChart` | `chart::traits` | – | · | · | · | · | · | · | · | · | · | keep |
| `Margins` | `chart::traits` | – | 13 | · | 8 | · | 1 | · | · | · | 6 | keep |
| `StylableChart` | `chart::traits` | – | · | · | · | · | · | · | · | · | 1 | keep |
| `AnimatedChart` | `chart::traits` | `animations` | · | · | · | · | · | · | · | · | 1 | keep |
| `StreamingChart` | `chart::traits` | `animations` | · | · | · | · | · | · | · | · | 1 | keep |
| `AxisChart` | `chart::traits` | – | · | · | 1 | · | · | · | · | · | 1 | keep |
| `LegendChart` | `chart::traits` | – | · | · | · | · | · | · | · | · | 1 | keep |

#### Legend types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `Legend` | `legend` | – | · | · | · | · | · | · | · | · | 10 | keep |
| `LegendAlignment` | `legend` | – | 2 | · | · | · | · | · | · | · | · | keep |
| `LegendBuilder` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `LegendEntry` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `LegendEntryType` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `LegendOrientation` | `legend` | – | 15 | · | · | · | · | · | · | · | 1 | keep |
| `LegendRenderer` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `LegendStyle` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `PositionCalculator` | `legend` | – | 7 | · | · | · | · | · | · | · | · | keep |
| `StandardLegend` | `legend` | – | 2 | · | · | · | · | · | · | · | · | keep |
| `StandardLegendBuilder` | `legend` | – | 15 | · | · | · | · | · | · | · | 1 | keep |
| `StandardLegendRenderer` | `legend` | – | 16 | · | · | · | · | · | · | · | · | keep |
| `LegendPos` | `legend::position` | – | 15 | · | · | · | · | · | · | · | 1 | keep |

#### Axes types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `AxisOrientation` | `axes` | – | · | · | 8 | · | · | · | · | · | · | keep |
| `AxisPosition` | `axes` | – | · | · | 7 | · | · | · | · | · | · | keep |
| `LinearAxis` | `axes` | – | · | · | 7 | · | · | · | · | · | 3 | keep |
| `LinearAxisBuilder` | `axes` | – | · | · | 1 | · | · | · | · | · | · | keep |
| `Axis` | `axes::traits` | – | · | · | 3 | · | · | · | · | · | 7 | keep |

#### Grid types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `GridSpacing` | `grid` | – | 1 | · | 3 | · | · | · | · | · | 2 | keep |
| `GridStyle` | `grid` | – | · | · | 3 | · | · | · | · | · | 1 | keep |
| `GridSystem` | `grid` | – | 1 | · | 3 | · | · | · | · | · | 1 | keep |
| `LinearGrid` | `grid` | – | · | · | 3 | · | · | · | · | · | 2 | keep |
| `Grid` | `grid::traits` | – | · | · | 3 | · | · | · | · | · | 15 | keep |
| `GridOrientation` | `grid::traits` | – | · | · | 3 | · | · | · | · | · | 1 | kept by `e2d427c`; move out, DEFERRED (#709) |

#### Chart types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `LineChart` | `chart` | `line` | 19 | 2 | 8 | 2 | 7 | 1 | 1 | 2 | 12 | keep |
| `LineChartBuilder` | `chart` | `line` | · | · | · | · | · | · | · | · | · | keep |
| `LineChartStyle` | `chart` | `line` | · | · | 3 | · | · | · | · | · | 1 | keep |
| `MarkerShape` | `chart` | `line` | 6 | · | 4 | · | 1 | · | · | · | 5 | keep |
| `MarkerStyle` | `chart` | `line` | 7 | · | 4 | · | 1 | · | · | · | 7 | keep |
| `CurveChart` | `chart` | `line` | 2 | · | 2 | · | 2 | · | · | · | 3 | keep |
| `CurveChartBuilder` | `chart` | `line` | · | · | 2 | · | · | · | · | · | · | keep |
| `InterpolationConfig` | `math::interpolation` | `line` | · | · | 3 | · | 2 | · | · | · | · | keep |
| `InterpolationType` | `math::interpolation` | `line` | 1 | · | 3 | · | 3 | · | · | · | 3 | keep |
| `AnimatedLineChart` | `chart` | `line` + `animations` | · | · | 2 | · | · | · | · | · | · | keep |
| `AnimatedLineChartBuilder` | `chart` | `line` + `animations` | · | · | · | · | · | · | · | · | · | keep |
| `BarChart` | `chart` | `bar` | 4 | 2 | 6 | 1 | 4 | 1 | 1 | 2 | 6 | keep |
| `BarChartBuilder` | `chart` | `bar` | · | · | · | · | · | · | · | · | · | keep |
| `BarChartStyle` | `chart` | `bar` | · | · | 1 | · | · | · | · | · | 1 | keep |
| `BarOrientation` | `chart` | `bar` | · | · | 2 | · | 1 | · | · | · | 4 | keep |
| `AnimatedBarChart` | `chart` | `bar` + `animations` | · | · | 1 | · | · | · | · | · | · | keep |
| `AnimatedBarChartBuilder` | `chart` | `bar` + `animations` | · | · | · | · | · | · | · | · | · | keep |
| `BarWidth` | `chart::bar` | `bar` | 3 | · | 5 | 1 | 4 | 1 | 1 | 2 | 5 | keep |
| `PieChart` | `chart` | `pie` | 4 | 2 | 6 | 1 | 3 | 1 | 1 | 2 | 5 | keep |
| `PieChartBuilder` | `chart` | `pie` | · | · | · | · | · | · | · | · | · | keep |
| `PieChartStyle` | `chart` | `pie` | · | · | · | · | · | · | · | · | 1 | keep |
| `CollisionSettings` | `chart` | `scatter` | 1 | · | 1 | · | · | · | · | · | 1 | keep |
| `CollisionStrategy` | `chart` | `scatter` | 1 | · | 1 | · | · | · | · | · | 1 | keep |
| `ColorMapping` | `chart` | `scatter` | 2 | · | 1 | · | · | · | · | · | 1 | keep |
| `ColorMappingStrategy` | `chart` | `scatter` | 2 | · | 1 | · | · | · | · | · | 1 | keep |
| `PointShape` | `chart` | `scatter` | 3 | · | 3 | · | 1 | · | · | · | 3 | keep |
| `PointStyle` | `chart` | `scatter` | · | · | 1 | · | · | · | · | · | 1 | keep |
| `ScatterChart` | `chart` | `scatter` | 4 | · | 3 | · | 2 | · | · | · | 3 | keep |
| `ScatterChartBuilder` | `chart` | `scatter` | · | · | · | · | · | · | · | · | · | keep |
| `ScatterChartStyle` | `chart` | `scatter` | · | · | · | · | · | · | · | · | · | keep |
| `SizeMapping` | `chart` | `scatter` | 1 | · | 1 | · | · | · | · | · | 1 | keep |
| `SizeScaling` | `chart` | `scatter` | 1 | · | 1 | · | · | · | · | · | · | keep |
| `ArcStyle` | `chart` | `gauge` | · | · | · | · | · | · | · | · | · | keep |
| `CenterStyle` | `chart` | `gauge` | · | · | · | · | · | · | · | · | 1 | keep |
| `GaugeChart` | `chart` | `gauge` | 2 | · | 1 | · | 2 | · | · | · | 4 | keep |
| `GaugeChartBuilder` | `chart` | `gauge` | · | · | · | · | · | · | · | · | · | keep |
| `GaugeChartStyle` | `chart` | `gauge` | · | · | · | · | · | · | · | · | · | keep |
| `GaugeType` | `chart` | `gauge` | 1 | · | 1 | · | 1 | · | · | · | 3 | keep |
| `NeedleShape` | `chart` | `gauge` | 1 | · | 1 | · | · | · | · | · | 2 | keep |
| `NeedleStyle` | `chart` | `gauge` | · | · | · | · | · | · | · | · | 1 | keep |
| `ThresholdZone` | `chart` | `gauge` | · | · | · | · | · | · | · | · | 1 | keep |
| `GaugeTickStyle` | `chart` | `gauge` | · | · | · | · | · | · | · | · | · | keep |
| `ValueDisplayStyle` | `chart` | `gauge` | · | · | · | · | · | · | · | · | 1 | keep |
| `ValueRange` | `chart` | `gauge` | · | · | · | · | · | · | · | · | 1 | keep |
| `AnimatedStackedBarChart` | `chart::stacked` | `stacked-charts` | 2 | · | 1 | · | · | · | · | · | 1 | keep |
| `AnimatedStackedBarChartBuilder` | `chart::stacked` | `stacked-charts` | · | · | · | · | · | · | · | · | · | keep |
| `AnimatedStackedLineChart` | `chart::stacked` | `stacked-charts` | 1 | · | 1 | · | · | · | · | · | · | keep |
| `AnimatedStackedLineChartBuilder` | `chart::stacked` | `stacked-charts` | · | · | · | · | · | · | · | · | · | keep |
| `StackedBarWidth` | `chart::stacked` | `stacked-charts` | 1 | · | 1 | · | · | · | · | · | 1 | keep |
| `StackedData` | `chart::stacked` | `stacked-charts` | 2 | · | 1 | · | · | · | · | · | 2 | keep |
| `ColorRamp` | `chart` | `heatmap` | 1 | · | · | 1 | · | · | · | · | 4 | keep; DEFERRED (#707) |
| `HeatmapChart` | `chart` | `heatmap` | 1 | · | · | 1 | · | · | · | · | 4 | keep; DEFERRED (#707) |
| `HeatmapChartBuilder` | `chart` | `heatmap` | · | · | · | · | · | · | · | · | · | keep; DEFERRED (#707) |
| `HeatmapData` | `chart` | `heatmap` | 1 | · | · | 1 | · | · | · | · | 4 | keep; DEFERRED (#707) |
| `HeatmapStyle` | `chart` | `heatmap` | · | · | · | · | · | · | · | · | · | keep; DEFERRED (#707) |
| `BoxPlotChart` | `chart` | `box-plot` | 1 | · | · | 1 | · | · | · | · | 3 | keep; DEFERRED (#707) |
| `BoxPlotChartBuilder` | `chart` | `box-plot` | · | · | · | · | · | · | · | · | · | keep; DEFERRED (#707) |
| `BoxPlotData` | `chart` | `box-plot` | 1 | · | · | 1 | · | · | · | · | 3 | keep; DEFERRED (#707) |
| `BoxPlotStats` | `chart` | `box-plot` | 1 | · | · | 1 | · | · | · | · | 2 | keep; DEFERRED (#707) |
| `BoxPlotStyle` | `chart` | `box-plot` | · | · | · | · | · | · | · | · | · | keep; DEFERRED (#707) |
| `BoxWidth` | `chart` | `box-plot` | · | · | · | · | · | · | · | · | · | keep; DEFERRED (#707) |
| `ErrorBarData` | `chart` | `error-bars` | 1 | · | · | 1 | · | · | · | · | 3 | keep; DEFERRED (#707) |
| `ErrorBarRenderer` | `chart` | `error-bars` | 1 | · | · | 1 | · | · | · | · | 3 | keep; DEFERRED (#707) |
| `ErrorBarRendererBuilder` | `chart` | `error-bars` | · | · | · | · | · | · | · | · | · | keep; DEFERRED (#707) |
| `ErrorBarStyle` | `chart` | `error-bars` | · | · | · | · | · | · | · | · | · | keep; DEFERRED (#707) |
| `ErrorPoint` | `chart` | `error-bars` | 1 | · | · | 1 | · | · | · | · | 2 | keep; DEFERRED (#707) |
| `ErrorValue` | `chart` | `error-bars` | 1 | · | · | 1 | · | · | · | · | 1 | keep; DEFERRED (#707) |
| `draw_highlight` | `interaction` | `interaction` | 1 | · | · | 1 | · | · | · | · | 2 | keep; DEFERRED (#707) |
| `find_nearest_point` | `interaction` | `interaction` | 1 | · | · | 1 | · | · | · | · | 3 | keep; DEFERRED (#707) |
| `DataViewport` | `interaction` | `interaction` | 1 | · | · | 1 | · | · | · | · | 3 | keep; DEFERRED (#707) |
| `HighlightStyle` | `interaction` | `interaction` | 1 | · | · | 1 | · | · | · | · | · | keep; DEFERRED (#707) |
| `HitResult` | `interaction` | `interaction` | 1 | · | · | · | · | · | · | · | · | keep; DEFERRED (#707) |

#### Data types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `calculate_bounds` | `data` | – | · | · | 2 | · | · | · | · | · | · | keep |
| `calculate_multi_series_bounds` | `data` | – | · | · | 1 | · | · | · | · | · | · | keep |
| `DataBounds` | `data` | – | 3 | · | 1 | · | 2 | · | · | · | · | keep |
| `DataPoint` | `data` | – | 1 | · | 3 | · | 1 | · | · | · | · | keep |
| `DataSeries` | `data` | – | 2 | · | 8 | · | 1 | · | · | · | 3 | keep |
| `FloatBounds` | `data` | – | · | · | 1 | 1 | · | · | · | · | 2 | keep |
| `IntBounds` | `data` | – | · | · | 1 | · | · | · | · | · | · | keep |
| `IntPoint` | `data` | – | · | · | 2 | · | · | · | · | · | 2 | keep |
| `MultiSeries` | `data` | – | · | · | 1 | · | 1 | · | · | · | 6 | keep |
| `Point2D` | `data` | – | 34 | 2 | 29 | 2 | 8 | 1 | 1 | 2 | 14 | keep |
| `StaticDataSeries` | `data` | – | 34 | 2 | 24 | 2 | 7 | 1 | 1 | 2 | 13 | keep |
| `TimestampedPoint` | `data` | – | · | · | · | · | · | · | · | · | 1 | keep |
| `SlidingWindowSeries` | `data` | `animations` | · | · | 1 | · | 1 | · | · | · | 5 | keep |

#### Style types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `BorderStyle` | `style` | – | 1 | · | 5 | · | · | · | · | · | 2 | keep |
| `ColorInterpolation` | `style` | – | · | · | 1 | · | · | · | · | · | · | keep |
| `ColorPalette` | `style` | – | · | · | 1 | · | · | · | · | · | 2 | keep |
| `ColorUtils` | `style` | – | · | · | 1 | · | · | · | · | · | 1 | keep |
| `FillPattern` | `style` | – | · | · | 1 | · | · | · | · | · | 1 | keep |
| `FillStyle` | `style` | – | 2 | · | 4 | · | · | · | · | · | 1 | keep |
| `LineCap` | `style` | – | · | · | 2 | · | · | · | · | · | 1 | keep |
| `LineJoin` | `style` | – | · | · | 2 | · | · | · | · | · | 1 | keep |
| `LinePattern` | `style` | – | · | · | 4 | · | · | · | · | · | 1 | keep |
| `LineStyle` | `style` | – | 1 | · | 7 | · | · | · | · | · | 2 | keep |
| `StrokeStyle` | `style` | – | · | · | 2 | · | · | · | · | · | · | keep |

#### Theme types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `Theme` | `style::themes` | – | 1 | · | · | · | · | · | · | · | 3 | keep |
| `rgb565_palettes` | `style` | `color-support` | · | · | 1 | · | · | · | · | · | · | keep |

#### Layout types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `ChartLayout` | `layout` | – | · | · | 1 | · | · | · | · | · | · | keep |
| `ComponentPositioning` | `layout` | – | · | · | 1 | · | · | · | · | · | · | keep |
| `Viewport` | `layout` | – | · | · | 1 | · | · | · | · | · | 4 | keep |

#### Error types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `ChartError` | `error` | – | 20 | · | 14 | · | · | · | · | · | 15 | keep |
| `ChartResult` | `error` | – | 30 | · | 9 | · | · | · | · | · | 3 | keep |
| `DataError` | `error` | – | · | · | 8 | · | · | · | · | · | 8 | keep |
| `DataResult` | `error` | – | · | · | 2 | · | · | · | · | · | · | keep |
| `LayoutError` | `error` | – | · | · | 2 | · | · | · | · | · | 1 | keep |
| `LayoutResult` | `error` | – | · | · | 1 | · | · | · | · | · | · | keep |
| `RenderError` | `error` | – | · | · | 1 | · | · | · | · | · | 2 | keep |
| `RenderResult` | `error` | – | · | · | 1 | · | · | · | · | · | · | keep |
| `AnimationError` | `error` | `animations` | · | · | 1 | · | · | · | · | · | 1 | keep |
| `AnimationResult` | `error` | `animations` | · | · | 1 | · | · | · | · | · | · | keep |

#### Animation types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `ChartAnimator` | `animation` | `animations` | 6 | · | 2 | · | · | · | · | · | 3 | keep |
| `EasingFunction` | `animation` | `animations` | 6 | · | 2 | · | · | · | · | · | 2 | keep |
| `Interpolatable` | `animation` | `animations` | · | · | 1 | · | · | · | · | · | · | keep |
| `MultiStateAnimator` | `animation` | `animations` | · | · | 2 | · | · | · | · | · | · | keep |
| `Progress` | `animation` | `animations` | 2 | · | 1 | · | · | · | · | · | 4 | keep |
| `StreamingAnimator` | `animation` | `animations` | 2 | · | 2 | · | · | · | · | · | · | keep |
| `TimeBasedProgress` | `animation` | `animations` | 3 | · | 2 | · | · | · | · | · | · | keep |

#### Time abstraction types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `ManualTimeProvider` | `time` | – | 2 | · | 2 | · | · | · | · | · | · | keep |
| `Microseconds` | `time` | – | · | · | · | · | · | · | · | · | 1 | keep |
| `Milliseconds` | `time` | – | · | · | · | · | · | · | · | · | · | keep |
| `MonotonicTimeProvider` | `time` | – | 1 | · | · | · | · | · | · | · | 1 | keep |
| `TimeProvider` | `time` | – | · | · | · | · | · | · | · | · | · | keep |
| `StdTimeProvider` | `time` | `std` | 1 | · | · | · | · | · | · | · | · | keep |

#### Fluent API

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `FluentChart` | `fluent` | – | · | · | · | · | · | · | · | · | · | keep |
| `ChartPreset` | `fluent` | – | · | · | · | · | · | · | · | · | 1 | keep |

#### embedded-graphics

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `BinaryColor` | `embedded_graphics` | – | 1 | 1 | 10 | 2 | 5 | 1 | · | 5 | 2 | keep |
| `Rgb565` | `embedded_graphics` | – | 41 | 1 | 32 | · | 8 | · | 1 | 6 | 16 | keep |
| `Circle` | `embedded_graphics` | – | 12 | · | 8 | · | 3 | · | · | · | 7 | keep |
| `Line` | `embedded_graphics` | – | 5 | · | 2 | · | 1 | · | 1 | 5 | 18 | keep |
| `Rectangle` | `embedded_graphics` | – | 30 | 2 | 32 | 2 | 6 | 1 | 1 | 5 | 10 | keep |

#### Macros

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `data_points!` | crate root (`#[macro_export]`) | – | · | · | 1 | · | · | · | · | · | 7 | keep |
| `chart_config!` | crate root (`#[macro_export]`) | – | · | · | · | · | · | · | · | · | 4 | keep |

### 1.2 `embedded_graphics::prelude::*`

`src/prelude.rs:307` also re-exports the whole embedded-graphics prelude as a glob. These are the names from it that some consumer uses; the others (`GrayColor`, `IntoStorage`, `PointsIter`, `ContainsPoint`, `Angle`, `AngleUnit`, `OffsetOutline`, `ImageDrawable`, `DrawTargetExt`, `StyledDrawable` and so on) are not named anywhere. Proposal: keep the glob (section 4.1).

| Name | EX | BD | TS | NS | BN | FR | M5 | HW | DOC |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| `Point` | 27 | 2 | 33 | 2 | 7 | 1 | 1 | 4 | 11 |
| `Size` | 28 | 2 | 32 | 2 | 6 | 1 | 1 | 4 | 16 |
| `Drawable` | 2 | · | · | · | · | · | · | · | · |
| `DrawTarget` | 8 | · | 11 | 2 | 1 | 1 | 1 | 5 | 4 |
| `Dimensions` | · | · | · | · | · | · | · | 2 | · |
| `OriginDimensions` | · | · | 9 | 2 | 1 | 1 | 1 | 2 | · |
| `Pixel` | · | · | 11 | 2 | 1 | 1 | 1 | 4 | 1 |
| `PixelColor` | 1 | · | 6 | · | 3 | · | · | 3 | 2 |
| `RgbColor` | · | · | 12 | · | · | · | · | 2 | · |
| `WebColors` | · | · | · | · | · | · | · | 1 | · |
| `RawData` | · | · | 1 | · | · | · | · | 1 | · |
| `Primitive` | · | · | · | · | · | · | · | · | 1 |
| `Transform` | · | · | · | · | · | · | · | · | 6 |
| `Gray8` | · | · | 4 | · | 1 | · | · | · | · |

### 1.3 Submodules `types`, `constants`, `quick`

`prelude::types`, `prelude::constants` and `prelude::quick` are public modules defined in `src/prelude.rs` (lines 314, 365, 395). No consumer names `prelude::types::` or `types::` from the prelude. `constants::` and `quick::` are used through the glob as shown.

#### `prelude::types`

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `Rgb565LineChart` | `prelude::types` | `line` | · | · | · | · | · | · | · | · | · | keep |
| `Rgb565LineChartBuilder` | `prelude::types` | `line` | · | · | · | · | · | · | · | · | · | keep |
| `Rgb565CurveChart` | `prelude::types` | `line` | · | · | · | · | · | · | · | · | · | keep |
| `Rgb565CurveChartBuilder` | `prelude::types` | `line` | · | · | · | · | · | · | · | · | · | keep |
| `StandardDataSeries` | `prelude::types` | – | · | · | · | · | · | · | · | · | · | keep |
| `StandardMultiSeries` | `prelude::types` | – | · | · | · | · | · | · | · | · | · | keep |
| `StandardColorPalette` | `prelude::types` | – | · | · | · | · | · | · | · | · | · | keep |
| `StandardSlidingWindow` | `prelude::types` | `animations` | · | · | · | · | · | · | · | · | · | keep |

#### `prelude::constants`

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `DEFAULT_MARGINS` | `prelude::constants` | – | · | · | · | · | · | · | · | · | 2 | keep |
| `MINIMAL_MARGINS` | `prelude::constants` | – | · | · | · | · | · | · | · | · | 1 | keep |
| `DEFAULT_GRID_SPACING` | `prelude::constants` | – | · | · | · | · | · | · | · | · | · | keep |
| `FINE_GRID_SPACING` | `prelude::constants` | – | · | · | · | · | · | · | · | · | · | keep |
| `COARSE_GRID_SPACING` | `prelude::constants` | – | · | · | · | · | · | · | · | · | · | keep |

#### `prelude::quick`

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `line_chart` | `prelude::quick` | `line` | 1 | · | 2 | · | 1 | · | · | · | 5 | keep |
| `professional_line_chart` | `prelude::quick` | `line` | 3 | · | · | · | · | · | · | · | 2 | keep |
| `curve_chart` | `prelude::quick` | `line` | 1 | · | · | · | · | · | · | · | · | keep |
| `professional_curve_chart` | `prelude::quick` | `line` | · | · | · | · | · | · | · | · | · | keep |
| `data_series_from_tuples` | `prelude::quick` | – | · | · | · | · | · | · | · | · | · | keep |
| `light_theme` | `prelude::quick` | – | · | · | · | · | · | · | · | · | 2 | keep |
| `dark_theme` | `prelude::quick` | – | 1 | · | · | · | · | · | · | · | 4 | keep |
| `vibrant_theme` | `prelude::quick` | – | · | · | · | · | · | · | · | · | 1 | keep |
| `pastel_theme` | `prelude::quick` | – | · | · | · | · | · | · | · | · | · | keep |
| `nature_theme` | `prelude::quick` | – | · | · | · | · | · | · | · | · | · | keep |
| `ocean_theme` | `prelude::quick` | – | · | · | · | · | · | · | · | · | · | keep |
| `sunset_theme` | `prelude::quick` | – | · | · | · | · | · | · | · | · | · | keep |
| `cyberpunk_theme` | `prelude::quick` | – | · | · | · | · | · | · | · | · | 2 | keep |
| `minimal_theme` | `prelude::quick` | – | · | · | · | · | · | · | · | · | · | keep |
| `retro_theme` | `prelude::quick` | – | · | · | · | · | · | · | · | · | · | keep |
| `default_colors` | `prelude::quick` | `color-support` | · | · | · | · | · | · | · | · | · | keep |
| `professional_colors` | `prelude::quick` | `color-support` | 5 | · | · | · | · | · | · | · | 3 | keep |
| `pastel_colors` | `prelude::quick` | `color-support` | · | · | · | · | · | · | · | · | · | keep |
| `vibrant_colors` | `prelude::quick` | `color-support` | · | · | · | · | · | · | · | · | · | keep |
| `nature_colors` | `prelude::quick` | `color-support` | · | · | · | · | · | · | · | · | 2 | keep |
| `ocean_colors` | `prelude::quick` | `color-support` | · | · | · | · | · | · | · | · | 2 | keep |
| `sunset_colors` | `prelude::quick` | `color-support` | · | · | · | · | · | · | · | · | · | keep |
| `cyberpunk_colors` | `prelude::quick` | `color-support` | · | · | · | · | · | · | · | · | · | keep |
| `minimal_colors` | `prelude::quick` | `color-support` | · | · | · | · | · | · | · | · | · | keep |
| `retro_colors` | `prelude::quick` | `color-support` | · | · | · | · | · | · | · | · | · | keep |

### 1.4 Macros

`data_points!` and `chart_config!` (defined in `src/prelude.rs:546` and `:575`, re-exported at `:601` and `:603`) are `#[macro_export]`, so they live at the crate root (`embedded_charts::data_points!`) as well as in the prelude. `heapless_string!` and `heapless_vec!` (defined in `src/heapless_utils.rs`) are also `#[macro_export]`; since `e2d427c` the prelude no longer re-exports them (1.6). Their rows are in the "Macros" table of 1.1. `data_points!` unwraps on a full series (256 points); that is a behaviour question, not a naming one, and is left as it is.

### 1.5 What the numbers show

These observations were made before `e2d427c`; the groups they mention as having no consumer are the ones it removed (1.6).

- 131 of the 262 top-level names are not named by any consumer (EX to HW). Most are builders and style structs that are reached through `X::builder()` and never spelled out, so "not named" is not "not needed"; it is a reason to look, not a verdict.
- Whole groups with no consumer outside one test file or one example: the streaming manager types (20 names, 1 example), `memory` (5 names, 1 test file), `render` (6 names, 1 example and 3 test files), `heapless_utils` (6 names, none), the compact, custom and default legend variants (none), `prelude::types` (none).
- `String` and `Vec` are `heapless::String` and `heapless::Vec`. A glob import replaces the standard `String` and `Vec` with them in the importing file. Only `examples/basic/stacked_bar_chart.rs` relies on this (section 4.6); every other file that uses heapless collections imports them by path.
- `TextStyle` (legend) has the same name as `embedded_graphics::text::TextStyle`. `LegendMarkerShape`, `LegendMarkerStyle`, `LegendPos` and `GaugeTickStyle` exist only as prelude aliases, because their real names (`MarkerShape`, `MarkerStyle`, `LegendPosition`, `TickStyle`) collide with other prelude names.
- `fluent_quick` (an alias of `fluent::quick`) and `prelude::quick` are two different "quick start" modules. Nothing uses `fluent_quick`.

### 1.6 Removed from the prelude by `e2d427c`

Commit `e2d427c` ("refactor!: narrow the prelude to the common chart api") carried out the NOW prelude rows of section 4.1 and 5(b). The 95 names below are no longer in `src/prelude.rs`; each stays reachable by the path shown. The two aliases `prelude::types::StandardMemoryManager` and `prelude::types::StandardLabelStorage` were removed outright. They are not in the tables above any more. `GridOrientation` was kept as planned (DEFERRED, section 4.1).

| Name | Was in group | Reach it as |
|---|---|---|
| `Math` | Math abstraction layer | `embedded_charts::math` |
| `Number` | Math abstraction layer | `embedded_charts::math` |
| `NumericConversion` | Math abstraction layer | `embedded_charts::math` |
| `BackgroundStyle` | Legend types | `embedded_charts::legend` |
| `CompactLegend` | Legend types | `embedded_charts::legend` |
| `CompactLegendBuilder` | Legend types | `embedded_charts::legend` |
| `CustomLegend` | Legend types | `embedded_charts::legend` |
| `CustomLegendBuilder` | Legend types | `embedded_charts::legend` |
| `DefaultLegend` | Legend types | `embedded_charts::legend` |
| `DefaultLegendEntry` | Legend types | `embedded_charts::legend` |
| `DefaultLegendRenderer` | Legend types | `embedded_charts::legend` |
| `LegendMargins` | Legend types | `embedded_charts::legend` |
| `SpacingStyle` | Legend types | `embedded_charts::legend` |
| `SymbolStyle` | Legend types | `embedded_charts::legend` |
| `TextStyle` | Legend types | `embedded_charts::legend` |
| `CompactLegendEntry` | Legend types | `embedded_charts::legend::types` |
| `CustomLayoutParams` | Legend types | `embedded_charts::legend::types` |
| `CustomLegendEntry` | Legend types | `embedded_charts::legend::types` |
| `LegendMarkerShape` | Legend types | `embedded_charts::legend::types` |
| `LegendMarkerStyle` | Legend types | `embedded_charts::legend::types` |
| `StandardLegendEntry` | Legend types | `embedded_charts::legend::types` |
| `SymbolShape` | Legend types | `embedded_charts::legend::types` |
| `AxisConfig` | Axes types | `embedded_charts::axes` |
| `AxisStyle` | Axes types | `embedded_charts::axes` |
| `AxisValue` | Axes types | `embedded_charts::axes` |
| `CustomAxisBuilder` | Axes types | `embedded_charts::axes` |
| `CustomTickGenerator` | Axes types | `embedded_charts::axes` |
| `LinearTickGenerator` | Axes types | `embedded_charts::axes` |
| `TickStyle` | Axes types | `embedded_charts::axes` |
| `presets` | Axes types | `embedded_charts::axes::presets` |
| `AxisRenderer` | Axes types | `embedded_charts::axes::traits` |
| `Tick` | Axes types | `embedded_charts::axes::traits` |
| `TickGenerator` | Axes types | `embedded_charts::axes::traits` |
| `calculate_nice_range` | Axis range calculation | `embedded_charts::axes::range` |
| `calculate_nice_ranges_from_bounds` | Axis range calculation | `embedded_charts::axes::range` |
| `calculate_nice_ranges_separate_config` | Axis range calculation | `embedded_charts::axes::range` |
| `RangeCalculationConfig` | Axis range calculation | `embedded_charts::axes::range` |
| `CustomGrid` | Grid types | `embedded_charts::grid` |
| `CustomGridBuilder` | Grid types | `embedded_charts::grid` |
| `GridBuilder` | Grid types | `embedded_charts::grid` |
| `GridContainer` | Grid types | `embedded_charts::grid` |
| `GridLineStyle` | Grid types | `embedded_charts::grid` |
| `GridType` | Grid types | `embedded_charts::grid` |
| `GridVisibility` | Grid types | `embedded_charts::grid` |
| `LinearGridBuilder` | Grid types | `embedded_charts::grid` |
| `MajorGridStyle` | Grid types | `embedded_charts::grid` |
| `MinorGridStyle` | Grid types | `embedded_charts::grid` |
| `TickBasedGrid` | Grid types | `embedded_charts::grid` |
| `TickBasedGridBuilder` | Grid types | `embedded_charts::grid` |
| `DefaultGridRenderer` | Grid types | `embedded_charts::grid::traits` |
| `GridConfiguration` | Grid types | `embedded_charts::grid::traits` |
| `GridRenderer` | Grid types | `embedded_charts::grid::traits` |
| `TickAlignedGrid` | Grid types | `embedded_charts::grid::traits` |
| `ChartInstance` | Streaming types | `embedded_charts::data::streaming` |
| `ChartInstanceConfig` | Streaming types | `embedded_charts::data::streaming` |
| `ChartType` | Streaming types | `embedded_charts::data::streaming` |
| `ErrorRecovery` | Streaming types | `embedded_charts::data::streaming` |
| `ManagerConfig` | Streaming types | `embedded_charts::data::streaming` |
| `ManagerMetrics` | Streaming types | `embedded_charts::data::streaming` |
| `MemoryStrategy` | Streaming types | `embedded_charts::data::streaming` |
| `MonitoringLevel` | Streaming types | `embedded_charts::data::streaming` |
| `PipelineConfig` | Streaming types | `embedded_charts::data::streaming` |
| `PipelineMetrics` | Streaming types | `embedded_charts::data::streaming` |
| `SourceConfig` | Streaming types | `embedded_charts::data::streaming` |
| `SourceState` | Streaming types | `embedded_charts::data::streaming` |
| `StreamingChartManager` | Streaming types | `embedded_charts::data::streaming` |
| `StreamingConfig` | Streaming types | `embedded_charts::data::streaming` |
| `StreamingDataPipeline` | Streaming types | `embedded_charts::data::streaming` |
| `StreamingDataSource` | Streaming types | `embedded_charts::data::streaming` |
| `StreamingMetrics` | Streaming types | `embedded_charts::data::streaming` |
| `SyncMode` | Streaming types | `embedded_charts::data::streaming` |
| `SyncState` | Streaming types | `embedded_charts::data::streaming` |
| `UnifiedStreamingBuffer` | Streaming types | `embedded_charts::data::streaming` |
| `ChartRenderer` | Rendering types | `embedded_charts::render` |
| `ClippingRenderer` | Rendering types | `embedded_charts::render` |
| `EnhancedChartRenderer` | Rendering types | `embedded_charts::render` |
| `PrimitiveRenderer` | Rendering types | `embedded_charts::render` |
| `AnimationFrameRenderer` | Rendering types | `embedded_charts::render` |
| `TextRenderer` | Rendering types | `embedded_charts::render::text` |
| `ChartMemoryManager` | Memory management | `embedded_charts::memory` |
| `FixedCapacityCollections` | Memory management | `embedded_charts::memory` |
| `LabelStorage` | Memory management | `embedded_charts::memory` |
| `ManagedSlidingWindow` | Memory management | `embedded_charts::memory` |
| `MemoryStats` | Memory management | `embedded_charts::memory` |
| `fluent_quick` | Fluent API | `embedded_charts::fluent::quick` |
| `String` | heapless | `embedded_charts::heapless` |
| `Vec` | heapless | `embedded_charts::heapless` |
| `sizes` | heapless utilities | `embedded_charts::heapless_utils` |
| `string` | heapless utilities | `embedded_charts::heapless_utils` |
| `vec` | heapless utilities | `embedded_charts::heapless_utils` |
| `CircularBuffer` | heapless utilities | `embedded_charts::heapless_utils` |
| `HeaplessConfig` | heapless utilities | `embedded_charts::heapless_utils` |
| `HeaplessPool` | heapless utilities | `embedded_charts::heapless_utils` |
| `heapless_string!` | Macros | `embedded_charts::heapless_string!` (crate root) |
| `heapless_vec!` | Macros | `embedded_charts::heapless_vec!` (crate root) |

## 2. Inventory of the crate root (`src/lib.rs`)

The cells count files that name the item through `embedded_charts::<item>` (in a `use` or a path).

| Item | Line | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | Verdict |
|---|--:|---|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `pub mod math` | 368 | – | 1 | · | 3 | · | 2 | · | · | · | Keep. `math::backends::*` is re-exported as a glob; trimming it waits for plan #716 (math backends), no change here. |
| `pub mod chart` | 371 | children per chart feature | 13 | · | 19 | 1 | 6 | · | · | · | Keep. Every chart file is re-exported with `pub use x::*`, so each `pub` item in them is API. Reserved for #709 and #707: DEFERRED. |
| `pub mod data` | 372 | `streaming` needs `animations` | 6 | · | 27 | 1 | 6 | · | · | · | Keep. `data::streaming::*` is also re-exported at `data::`; the documented path after the prelude change is `data::streaming::`. |
| `pub mod fluent` | 373 | – | · | · | · | · | · | · | · | · | Keep. No consumer uses it; only its own doc-tests do. `FluentChart` and `ChartPreset` stay in the prelude, `fluent_quick` leaves it. |
| `pub mod layout` | 374 | – | · | · | 1 | · | · | · | · | · | Keep. |
| `pub mod render` | 375 | `aa` needs `anti-aliasing` | 1 | · | 4 | · | 2 | · | 1 | · | Keep `render::base` items by path, out of the prelude. `render::optimized` and its re-exports (`DisplayType`, `EPaperRenderer`, `OLEDRenderer`, `OptimizedRenderer`, `TFTRenderer`): removed or hidden only if the board measurements of `hardware/MEASURING.md` show no benefit; no decision here. |
| `pub mod style` | 376 | – | 1 | · | 10 | · | · | · | · | · | Keep. |
| `pub mod grid` | 379 | – | · | · | 5 | · | · | · | · | · | Keep. Only the core names stay in the prelude. |
| `pub mod animation` | 383 | `animations` | 2 | · | 2 | · | · | · | · | · | Keep. |
| `pub mod time` | 386 | – | · | · | 1 | · | · | · | · | · | Keep. |
| `pub mod axes` | 388 | – | 1 | · | 13 | · | · | · | · | · | Keep. Only the core names stay in the prelude. |
| `pub mod legend` | 390 | – | · | · | · | · | · | · | · | · | Keep. Only the standard legend stays in the prelude. |
| `pub mod memory` | 393 | – | · | · | 1 | · | · | · | · | · | Keep by path; out of the prelude since `e2d427c`. One test file is its only consumer. |
| `pub mod platform` | 396 | children per target | 1 | · | 1 | · | 1 | · | 1 | · | Removed or hidden only if the board measurements of `hardware/MEASURING.md` show no benefit; no decision here. |
| `pub mod heapless_utils` | 399 | – | · | · | · | · | · | · | · | · | Keep by path; out of the prelude since `e2d427c`. No consumer. |
| `pub mod dashboard` | 402 | – | 1 | · | 1 | · | · | · | · | · | Keep. Not in the prelude, which is right. `src/dashboard/panel.rs` is not in the module tree (section 3.10). |
| `pub mod prelude` | 405 | – | 42 | 2 | 34 | 2 | 8 | 1 | 1 | 2 | Narrowed by `e2d427c` (section 4.1, done); `GridOrientation` is the remaining DEFERRED name. The counts are the files with `prelude::*`. |
| `pub mod error` | 408 | – | 1 | · | 21 | · | · | · | · | · | Keep, narrow (section 4.2). |
| `pub mod interaction` | 412 | `interaction` | 1 | · | · | 1 | · | · | · | · | Reserved for #707, no decision here. |
| `pub use embedded_graphics` | 415 | – | · | · | · | · | · | · | · | · | Keep. POLICY.md tells users to prefer it. |
| `pub use heapless` | 416 | – | · | · | · | · | · | · | 1 | · | Keep. POLICY.md tells users to prefer it. `hardware/m5stack-core-basic` uses `embedded_charts::heapless::String`. |
| `pub use math::{Math, Number}` | 419 | – | · | · | · | · | · | · | 1 | · | Keep. `hardware/m5stack-core-basic` uses `embedded_charts::Math`. |
| `pub const VERSION` | 422 | – | · | · | · | · | · | · | · | · | Keep. |
| `pub mod config` | 425 | – | · | · | · | · | · | · | · | · | Keep. `has_std`, `has_floating_point`, `has_fixed_point`, `has_integer_math`, `has_animations`, `math_backend`, `system_category`, all `const fn`. No consumer, but the crate docs point to `config::math_backend`. |

Private items: `extern crate std` (line 360) and `extern crate alloc` (line 365). The crate-level attributes `#![deny(missing_docs)]` and `#![deny(unsafe_code)]` stay.

The table above is the `0ba9011` snapshot (line numbers included). `src/lib.rs` has changed since then: `5fbf8c3` (lib-internals) removed `heapless_utils` (with `heapless_string!` and `heapless_vec!`), marked `memory` `#[doc(hidden)]`, narrowed `pub use math::{Math, Number}` to `pub use math::Math` (`Number` stays reachable as `math::Number`) and removed `config::system_category`; `32d879d` and `2ef94dc` made the crate `no_std` whenever `std` is off and `extern crate alloc` conditional on the `alloc` feature (so the "private items" line above, `extern crate std` and `extern crate alloc` unconditional, no longer holds). At `bba5136` it exports 23 items: 19 `pub mod` (`memory` is `#[doc(hidden)]`; `animation` and `interaction` are feature-gated; `config` is inline), `pub use embedded_graphics`, `pub use heapless`, `pub use math::Math`, `pub const VERSION`. The module list in its docs (lines 351 to 363) still does not mention `dashboard`, `platform` or `interaction`; that documentation gap is open (`heapless_utils` is gone, so it no longer applies).

## 3. Error types

`src/error.rs` defines `ErrorContext`, `ChartError`, `DataError`, `DataErrorKind`, `AnimationError` (feature `animations`), `LayoutError`, `RenderError`, five `*Result` aliases, five `From` impls, `Display` for the five enums and, with `std`, `std::error::Error` for them. `ErrorRecovery` was in `src/data/streaming.rs:274` (it is at `:278` at `bba5136`). The paragraph above and the tables in 3.1 to 3.8 describe `src/error.rs` at `0ba9011`/`32d879d` and are kept as the record of that state; **they are not current**. At `bba5136`: `ChartError`, `DataError`, `LayoutError` and `RenderError` are `#[non_exhaustive]` (`18436f7`); `ErrorContext`, `DataErrorKind`, `AnimationError` and `AnimationResult` are removed and redundant variants merged (`26a53f5`, section 13.1), so the file defines four enums, four `*Result` aliases, three `From` impls (`DataError`, `LayoutError`, `RenderError` into `ChartError`) and `Display` for the four enums; the `Error` impls are `core::error::Error` and no longer need `std` (`630d9f5`, core-error-trait). `ErrorRecovery` is still not `#[non_exhaustive]` (D9, plan #464). The line numbers in 3.1 to 3.8 do not match the current file. `ErrorRecovery` left the prelude in `e2d427c` (1.6).

In the tables, "constructed" is every place that builds the value (including `map_err` closures), "matched" is every `match` arm, `matches!`, `if let` or comparison. Unit tests inside `src/` and doc comments are not listed as sites; they are counted in the last column. A plan number after a file means the file is reserved for that plan. The only `src/` matches are the `Display` and `Error::source` impls in `src/error.rs`: no code in the crate ever inspects an error it receives.

### 3.1 `ChartError`

| Variant | Constructed in `src/` | Matched in `src/` | Outside `src/` (files) |
|---|---|---|---|
| `InsufficientData` | `src/chart/bar.rs:596` (#709); `src/chart/boxplot.rs:86,270` (#707); `src/chart/error_bar.rs:133,276` (#707); `src/chart/heatmap.rs:58` (#707); `src/chart/line.rs:858` (#709); `src/chart/pie.rs:158,775` (#709); `src/chart/scatter.rs:839` (#709); `src/math/interpolation.rs:73,381` | `src/error.rs:634` | src unit tests 4; tests 7 |
| `InvalidRange` | `src/axes/scale.rs:64,84,148,152,207`; `src/chart/boxplot.rs:475` (#707); `src/chart/heatmap.rs:217,472` (#707); `src/math/interpolation.rs:298` | `src/error.rs:635` | src unit tests 1; tests 6 |
| `InvalidData` | `src/axes/scale.rs:75,189,193`; `src/chart/boxplot.rs:63,74,91,109` (#707) | `src/error.rs:636` | src unit tests 1; tests 2; examples 2 |
| `MemoryFull` | `src/chart/boxplot.rs:150` (#707); `src/chart/error_bar.rs:112` (#707); `src/chart/heatmap.rs:61,73,84` (#707); `src/chart/line.rs:630` (#709); `src/chart/pie.rs:183,214,371` (#709); `src/chart/scatter.rs:768,784` (#709); `src/chart/stacked.rs:49,51,52,55,115,120,355` (#709); `src/dashboard/grid.rs:105`; `src/dashboard/layout.rs:38`; `src/dashboard/simple.rs:50`; `src/math/interpolation.rs:96,105,111,132,151,170,175,205,228,233,266,280,285,328,337`; `src/style/gradient.rs:85,273` | `src/error.rs:637` | src unit tests 5; tests 5; examples 3 |
| `RenderingError` | `src/axes/linear.rs:512,547,564,586`; `src/chart/bar.rs:546,557,604` (#709); `src/chart/boxplot.rs:381` (#707); `src/chart/error_bar.rs:289` (#707); `src/chart/gauge.rs:305,355,384,416,426,446,482` (#709); `src/chart/heatmap.rs:365,396` (#707); `src/chart/line.rs:593,672,681,695,708,786,870,938` (#709); `src/chart/pie.rs:236,307,358,783,835` (#709); `src/chart/scatter.rs:481,490,498,511,524,533,546,555,566,581,590,600,640,647,673,850` (#709); `src/error.rs:582`; `src/grid/mod.rs:192,220`; `src/grid/traits.rs:242,258,328,385,455,467`; `src/interaction.rs:528` (#707); `src/legend/mod.rs:184,196,212`; `src/legend/traits.rs:236,347,402,513`; `src/legend/types.rs:618,631,645,656,663,728,741,755,766,773,859,871,885,894,901` | `src/error.rs:638` | src unit tests 1; tests 5; examples 9 |
| `InvalidConfiguration` | `src/axes/scale.rs:156,425`; `src/chart/bar.rs:539` (#709); `src/chart/boxplot.rs:310,480` (#707); `src/chart/heatmap.rs:379,466,468` (#707); `src/chart/pie.rs:207,340` (#709); `src/chart/scatter.rs:1100,1104` (#709); `src/error.rs:576`; `src/legend/types.rs:213,357`; `src/math/interpolation.rs:384`; `src/style/gradient.rs:71,259` | `src/error.rs:639` | src unit tests 2; tests 3 |
| `ConfigurationError` | `src/axes/builder.rs:133,134,137,239,240,243`; `src/dashboard/layout.rs:47`; `src/legend/builder.rs:139,159,173,193,207,223,232,311`; `src/legend/mod.rs:64,74,136,234,242`; `src/legend/traits.rs:276,294,442,460`; `src/legend/types.rs:174,204,260,318,348,416,477,485,553,570,680,805` | `src/error.rs:640` | `tests/error_comprehensive.rs` |
| `RenderError` | `src/chart/stacked.rs:485,793,882` (#709) | `src/error.rs:608,641` | `tests/error_comprehensive.rs` |
| `LayoutError` | – | `src/error.rs:609,642` | `tests/error_comprehensive.rs` |
| `DataError` | `src/animation.rs:248,252`; `src/chart/stacked.rs:95,135` (#709); `src/data/ring_buffer.rs:150,168`; `src/data/streaming.rs:101,328,334,464,469,669,682`; `src/error.rs:563` | `src/error.rs:607,643` | tests 3 |
| `AnimationError` | `src/error.rs:570` | `src/error.rs:611,645` | `tests/error_comprehensive.rs` |

### 3.2 `DataError`

| Variant | Constructed in `src/` | Matched in `src/` | Outside `src/` (files) |
|---|---|---|---|
| `SeriesNotFound` | – | `src/error.rs:653` | `tests/error_comprehensive.rs` |
| `IndexOutOfBounds` | – | `src/error.rs:660` | `tests/error_comprehensive.rs` |
| `InvalidDataPoint` | – | `src/error.rs:670` | `tests/error_comprehensive.rs` |
| `ScalingError` | – | `src/error.rs:677` | `tests/error_comprehensive.rs` |
| `BufferFull` | – | `src/error.rs:684` | tests 3 |
| `InsufficientData` | – | `src/error.rs:694` | tests 3 |

### 3.3 `DataError` helpers and constants

| Item | Constructed in `src/` | Matched in `src/` | Outside `src/` (files) |
|---|---|---|---|
| `buffer_full()` | `src/data/series.rs:137,506`; `src/grid/types.rs:533`; `src/heapless_utils.rs:94,107,114,157,177,194,196`; `src/style/colors.rs:35` | – | `tests/colors_comprehensive.rs`; `tests/error_comprehensive.rs` |
| `insufficient_data()` | `src/data/aggregation.rs:464,536,622`; `src/data/series.rs:543` | – | `tests/error_comprehensive.rs` |
| `index_out_of_bounds()` | – | – | `tests/error_comprehensive.rs` |
| `invalid_data_point()` | – | – | `tests/error_comprehensive.rs` |
| `simple()` | `src/error.rs:557` | – | `tests/error_comprehensive.rs` |
| `SERIES_NOT_FOUND` | – | – | `tests/error_comprehensive.rs` |
| `INDEX_OUT_OF_BOUNDS` | – | – | `tests/error_comprehensive.rs` |
| `INVALID_DATA_POINT` | `src/data/bounds.rs:32`; `src/data/streaming.rs:464,469`; `src/memory.rs:243` | – | tests 3 |
| `SCALING_ERROR` | – | – | `tests/error_comprehensive.rs` |
| `BUFFER_FULL` | `src/animation.rs:248,252`; `src/chart/stacked.rs:95,135` (#709); `src/data/ring_buffer.rs:150,168`; `src/data/streaming.rs:101,328,334,669,682`; `src/memory.rs:248` | – | tests 4 |
| `INSUFFICIENT_DATA` | `src/data/bounds.rs:205,234` | – | `tests/data_bounds_comprehensive.rs`; `tests/error_comprehensive.rs` |

### 3.4 `DataErrorKind`

| Variant | Constructed in `src/` | Matched in `src/` | Outside `src/` (files) |
|---|---|---|---|
| `SeriesNotFound` | – | `src/error.rs:335` | `tests/error_comprehensive.rs` |
| `IndexOutOfBounds` | – | `src/error.rs:336` | `tests/error_comprehensive.rs` |
| `InvalidDataPoint` | `src/error.rs:557` | `src/error.rs:337` | `tests/error_comprehensive.rs` |
| `ScalingError` | – | `src/error.rs:338` | `tests/error_comprehensive.rs` |
| `BufferFull` | – | `src/error.rs:339` | `tests/error_comprehensive.rs` |
| `InsufficientData` | – | `src/error.rs:340` | `tests/error_comprehensive.rs` |

### 3.5 `AnimationError`

| Variant | Constructed in `src/` | Matched in `src/` | Outside `src/` (files) |
|---|---|---|---|
| `InvalidDuration` | – | `src/error.rs:712` | `tests/error_comprehensive.rs` |
| `AnimationNotFound` | – | `src/error.rs:713` | `tests/error_comprehensive.rs` |
| `SchedulerFull` | – | `src/error.rs:716` | `tests/error_comprehensive.rs` |
| `InterpolationError` | – | `src/error.rs:717` | `tests/error_comprehensive.rs` |
| `InvalidState` | – | `src/error.rs:718` | `tests/error_comprehensive.rs` |

### 3.6 `LayoutError`

| Variant | Constructed in `src/` | Matched in `src/` | Outside `src/` (files) |
|---|---|---|---|
| `InsufficientSpace` | `src/layout.rs:46,74,97,120,139,164,190,221,386,397,420,431` | `src/error.rs:726` | `tests/error_comprehensive.rs`; `tests/layout_comprehensive.rs` |
| `InvalidConfiguration` | – | `src/error.rs:727` | `tests/error_comprehensive.rs` |
| `PositioningFailed` | – | `src/error.rs:728` | `tests/error_comprehensive.rs` |

### 3.7 `RenderError`

| Variant | Constructed in `src/` | Matched in `src/` | Outside `src/` (files) |
|---|---|---|---|
| `DrawingFailed` | `src/chart/stacked.rs:485,793,882` (#709); `src/render/base.rs:37,82,124,163,236,276,331,355,373,405,444,504,796,899,948,967` | `src/error.rs:736` | `tests/error_comprehensive.rs` |
| `TextRenderingFailed` | `src/render/base.rs:633` | `src/error.rs:737` | `tests/error_comprehensive.rs` |
| `ClippingFailed` | – | `src/error.rs:738` | `tests/error_comprehensive.rs` |
| `ColorConversionFailed` | – | `src/error.rs:739` | `tests/error_comprehensive.rs` |

### 3.8 Aliases, conversions and other impls

| Item | Line | Notes |
|---|--:|---|
| `ChartResult<T>` | 587 | In the prelude. Used by 30 example files and 9 test files. |
| `DataResult<T>` | 590 | In the prelude. 2 test files. |
| `AnimationResult<T>` | 594 | `animations`. In the prelude. 1 test file. |
| `LayoutResult<T>` | 597 | In the prelude. 1 test file. |
| `RenderResult<T>` | 600 | In the prelude. 1 test file. |
| `From<&str> for DataError` | 553 | Discards the message and returns `InvalidDataPoint { context: None }`. Only user: `tests/error_comprehensive.rs:213`. |
| `From<DataError> for ChartError` | 561 | Wraps: `ChartError::DataError(e)`. |
| `From<AnimationError> for ChartError` | 568 | Wraps: `ChartError::AnimationError(e)`. |
| `From<LayoutError> for ChartError` | 574 | **Discards** the error and returns `ChartError::InvalidConfiguration`, although `ChartError::LayoutError(LayoutError)` exists. |
| `From<RenderError> for ChartError` | 580 | **Discards** the error and returns `ChartError::RenderingError`, although `ChartError::RenderError(RenderError)` exists. |
| `std::error::Error for ChartError` (now `core::error::Error`, no `std` gate, `630d9f5`) | 604 | `source()` returns the wrapped `DataError`, `RenderError`, `LayoutError`, `AnimationError`. |
| `ErrorContext` | 82 | `Copy` struct with three public fields (`operation`, `hint`, `numeric_context`) and two `const fn` constructors: `new` (called at `src/error.rs:325`) and `with_numeric` (`:284`, `:299`, `:314`). Read by `Display for DataError`. No struct literal outside `src/error.rs`; `tests/error_comprehensive.rs` calls the constructors. Not in the prelude. |
| `DataErrorKind` | 368 | Not in the prelude. |

### 3.9 `ErrorRecovery`

`pub enum ErrorRecovery { StopOnError, ContinueOnError, RetryOnError }` (`src/data/streaming.rs:274`, feature `animations`) is the type of the public field `PipelineConfig::error_recovery` (`:256`). The field is set once, in `PipelineConfig::default()` (`:303`), and **never read**: the pipeline behaves the same for every value. `StopOnError` and `RetryOnError` are never constructed. No example, test, bench or hardware crate names the type or the field. It was in the prelude; `e2d427c` removed it (reach it as `data::streaming::ErrorRecovery`).

### 3.10 Findings

Unused:

- `AnimationError` is never constructed by the crate, in any variant. Only its `Display`, the `From` impl and `tests/error_comprehensive.rs` touch it.
- `DataError::SeriesNotFound`, `IndexOutOfBounds` and `ScalingError` are never produced: no site constructs them, and the helpers and constants that would (`index_out_of_bounds()`, `SERIES_NOT_FOUND`, `INDEX_OUT_OF_BOUNDS`, `SCALING_ERROR`) have no caller. `invalid_data_point()` has no caller either.
- `LayoutError::InvalidConfiguration`, `LayoutError::PositioningFailed`, `RenderError::ClippingFailed` and `RenderError::ColorConversionFailed` are never constructed.
- `ChartError::LayoutError(_)` is never constructed, because the `From` impl returns something else. `ChartError::RenderError(_)` is constructed only in `src/chart/stacked.rs` (3 sites).
- `DataError::insufficient_data(_, _required, _)` and `index_out_of_bounds(_, _index, _)` take an argument they ignore.
- `ErrorRecovery` has no effect (3.9).
- `src/dashboard/panel.rs` is not declared in `src/dashboard/mod.rs`, so it is never compiled. It refers to `ChartError::NotImplemented` (line 112), which does not exist.

Duplicate:

- `DataErrorKind` repeats the six `DataError` variants one to one. Its only use is `DataError::simple(kind)`, and the six `DataError::*` constants give the same values. The crate uses the constants (18 sites) and calls `simple()` once, inside `From<&str>`.
- `ChartError::InvalidConfiguration` and `ChartError::ConfigurationError` mean the same thing. Which one a module returns is an accident of when it was written: axes builders, legend and dashboard use `ConfigurationError`; charts, scales and gradients use `InvalidConfiguration`; `src/legend/types.rs` uses both.

Overlapping:

- `ChartError::RenderingError` (78 sites) and `ChartError::RenderError(RenderError)` (3 sites).
- `ChartError::InvalidConfiguration`, `ChartError::LayoutError(LayoutError::InvalidConfiguration)` and the `From<LayoutError>` mapping.
- `ChartError::InsufficientData` and `ChartError::DataError(DataError::InsufficientData { .. })`.
- `ChartError::MemoryFull` and `ChartError::DataError(DataError::BufferFull { .. })`: a full fixed-capacity collection is reported as either, depending on the module.
- `ChartError::InvalidData` and `ChartError::DataError(DataError::InvalidDataPoint { .. })`.

## 4. Proposal

> **Outcome at `a95f67f`.** The proposals of 4.1 to 4.3 were carried out as Part 2 refined them (sections 8 to 10 and 13). Differences: the error enums lost `ErrorContext`, `DataErrorKind` and `AnimationError` outright (4.2 proposed keeping `DataError` with its context); `ChartError::MemoryFull` and `InvalidData` stay (D2, D4). The statements "still open" and "still a proposal" below describe `2d06214`. **Final state on `main` (`74178f1`):** the 4.2 rows carry a done or superseded status. Superseded rows: `DataErrorKind`, `ErrorContext`, `AnimationError`, `ChartError::LayoutError(_)`/`RenderError(_)` (removed, so `From<LayoutError>`/`From<RenderError>` keep returning `InvalidConfiguration`/`RenderingError` instead of wrapping variants) and the `DataError` constants and helpers. See `src/error.rs` and the `[Unreleased]` entries of CHANGELOG.md.

**Status column.** Rows of 4.1 tagged NOW and carried out by `e2d427c` are marked *done in `e2d427c`*. Everything else in 4.2 to 4.5 is still a proposal.

**NOW** means a follow-up item of this plan can do it without touching a reserved file. **DEFERRED** means it needs an edit in `src/chart/**` (plan #709), `src/platform/**` or `src/render/optimized.rs` (#711), `hardware/**` (#710), or `src/chart/heatmap.rs`, `src/chart/boxplot.rs`, `src/chart/error_bar.rs`, `src/interaction.rs` (#707); it waits for that plan to finish and is not part of the follow-up items. Per-name proposals for the prelude are in the last column of the tables in section 1; the tables here give them per area with the reason.

Hard constraint, applied throughout: a name that `hardware/frdm-mcxa153`, `hardware/m5stack-core-basic` or `examples/boards/*` takes from `prelude::*` stays in the prelude (section 4.5).

### 4.1 Prelude

| Area | Proposal | Tag | Names | Reason |
|---|---|---|---|---|
| Math | move out | NOW, **done in `e2d427c`** | `Math`, `Number`, `NumericConversion` | Backend plumbing. `Math` and `Number` are also at the crate root. |
| Core traits | keep | – | all 10 | Needed for `.draw()`, `.build()`, `.config()`. |
| Legend, standard | keep | – | `Legend`, `LegendBuilder`, `LegendEntry`, `LegendEntryType`, `LegendRenderer`, `LegendStyle`, `LegendOrientation`, `LegendAlignment`, `LegendPos`, `PositionCalculator`, `StandardLegend`, `StandardLegendBuilder`, `StandardLegendRenderer` | The legend the examples build. `PositionCalculator` is how 7 examples place it. |
| Legend, other | move out | NOW, **done in `e2d427c`** | `BackgroundStyle`, `CompactLegend`, `CompactLegendBuilder`, `CustomLegend`, `CustomLegendBuilder`, `DefaultLegend`, `DefaultLegendEntry`, `DefaultLegendRenderer`, `LegendMargins`, `SpacingStyle`, `SymbolStyle`, `TextStyle`, `CompactLegendEntry`, `CustomLayoutParams`, `CustomLegendEntry`, `LegendMarkerShape`, `LegendMarkerStyle`, `StandardLegendEntry`, `SymbolShape` | Variants and style parts no consumer names, except `LegendMargins` and `SymbolShape` (3 examples). `TextStyle` collides with embedded-graphics. |
| Axes, core | keep | – | `Axis`, `AxisOrientation`, `AxisPosition`, `LinearAxis`, `LinearAxisBuilder` | What a chart with axes needs. |
| Axes, internals | move out | NOW, **done in `e2d427c`** | `AxisConfig`, `AxisStyle`, `AxisValue`, `CustomAxisBuilder`, `CustomTickGenerator`, `LinearTickGenerator`, `TickStyle`, `presets`, `AxisRenderer`, `Tick`, `TickGenerator` | Tick generation and rendering internals. `presets` is a lowercase module name in a glob. |
| Axis range helpers | move out | NOW, **done in `e2d427c`** | `calculate_nice_range`, `calculate_nice_ranges_from_bounds`, `calculate_nice_ranges_separate_config`, `RangeCalculationConfig` | Helpers; one example uses them. |
| Grid, core | keep | – | `Grid`, `GridSystem`, `GridStyle`, `GridSpacing`, `LinearGrid` | What a chart with a grid needs. |
| Grid, internals | move out | NOW, **done in `e2d427c`** | `CustomGrid`, `CustomGridBuilder`, `GridBuilder`, `GridContainer`, `GridLineStyle`, `GridType`, `GridVisibility`, `LinearGridBuilder`, `MajorGridStyle`, `MinorGridStyle`, `TickBasedGrid`, `TickBasedGridBuilder`, `DefaultGridRenderer`, `GridConfiguration`, `GridRenderer`, `TickAlignedGrid` | Grid internals. The grid tests already import them by path. |
| Grid | move out | DEFERRED (#709) | `GridOrientation` | The doc-test of `LineChart::set_grid` (`src/chart/line.rs:403`) takes it from the prelude. Move it out when that doc-test can be edited. |
| Chart types: line, curve, bar, pie, scatter, gauge, stacked, animated | keep | – | all | Chart types, builders and their styles are what the prelude is for. A second pass over the scatter and gauge style structs waits for #709. |
| Chart types: heatmap, box plot, error bars; interaction | keep | DEFERRED (#707) | 22 names | Plan #707 owns these modules and decides what of them belongs in the prelude. No change here. |
| Data | keep | – | all 13 | Series, points and bounds. |
| Streaming | move out | NOW, **done in `e2d427c`** | all 20, including `ErrorRecovery` | Streaming manager and pipeline internals. `ChartType`, `SyncMode`, `SourceState` are generic names. One example uses 5 of them. |
| Style, theme, palettes | keep | – | all 13 | Styles. |
| Layout | keep | – | `ChartLayout`, `ComponentPositioning`, `Viewport` | Small, and layout is part of placing a chart. |
| Rendering | move out | NOW, **done in `e2d427c`** | `ChartRenderer`, `ClippingRenderer`, `EnhancedChartRenderer`, `PrimitiveRenderer`, `AnimationFrameRenderer`, `TextRenderer` | Renderers. |
| Memory | move out | NOW, **done in `e2d427c`** | `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow`, `MemoryStats` | Memory managers. |
| Errors and results | keep | – | all 10 | Error and result types. `ErrorContext` and `DataErrorKind` stay out of the prelude, reached as `error::`. |
| Animation | keep | – | all 7 | The `animations` feature's user-facing types. |
| Time | keep | – | all 6 | Needed to drive animations. |
| Fluent | keep `FluentChart`, `ChartPreset`; move out `fluent_quick` | NOW, **done in `e2d427c`** | `fluent_quick` | An alias nobody uses, next to `prelude::quick`. |
| embedded-graphics | keep | – | `BinaryColor`, `Rgb565`, `Circle`, `Line`, `Rectangle`, the prelude glob | The board crates take `Point`, `Size`, `DrawTarget`, `RgbColor` and `PixelColor` from it (section 4.5). |
| heapless | move out | NOW, **done in `e2d427c`** | `String`, `Vec` | They replace the standard `String` and `Vec` in every file that imports the glob. |
| heapless utilities | move out | NOW, **done in `e2d427c`** | `sizes`, `string`, `vec`, `CircularBuffer`, `HeaplessConfig`, `HeaplessPool`, `heapless_string!`, `heapless_vec!` | Heapless pools and helpers; no consumer. The macros stay at the crate root. |
| Macros | keep | – | `data_points!`, `chart_config!` | Used by the docs. |
| `prelude::types` | remove two aliases | NOW, **done in `e2d427c`** | `StandardMemoryManager`, `StandardLabelStorage` | Aliases of memory types that leave the prelude. They exist only here, so they are removed, not moved. No user. |
| `prelude::types` (rest), `prelude::constants`, `prelude::quick` | keep | – | 38 names | No change. |

Nothing is merged or renamed in the prelude, and nothing is added. After `e2d427c` the only open prelude row is `GridOrientation` (DEFERRED, #709); the doc-test of `LineChart::set_grid` still takes it from the prelude. The "Fluent" row (keep `FluentChart`, `ChartPreset`; move out `fluent_quick`) is done: the prelude has `pub use crate::fluent::{Chart as FluentChart, ChartPreset}` only.

### 4.2 Error types

| Item | Proposal | Tag | Reason |
|---|---|---|---|
| `ChartError`, `DataError`, `DataErrorKind`, `AnimationError`, `LayoutError`, `RenderError` | mark `#[non_exhaustive]` (on the enum, not on the variants) | NOW, **done, `74178f1`, `18436f7`, `26a53f5`; superseded for two types:** `ChartError`, `DataError`, `LayoutError`, `RenderError` and `ErrorRecovery` are `#[non_exhaustive]`; `DataErrorKind` and `AnimationError` were removed instead of marked non_exhaustive | POLICY.md: error enums and error kinds are `#[non_exhaustive]`. It makes every later clean-up below a non-breaking or smaller change. Compiles with no caller change (section 4.6). |
| `ErrorContext` | mark `#[non_exhaustive]`, keep the public fields | NOW, **superseded: `ErrorContext` removed instead of marked `#[non_exhaustive]`** (`26a53f5`); `DataError` is unit variants only | **Decision: yes.** POLICY.md: structs with public fields that may grow. The fields stay readable; construction goes through `ErrorContext::new` and `with_numeric`, which is already the only way anyone builds one. |
| `ErrorRecovery` | mark `#[non_exhaustive]`, move out of the prelude, say in its doc comment that the pipeline does not act on it yet | NOW, **done, `74178f1`:** `ErrorRecovery` is `#[non_exhaustive]`, out of the prelude, and its doc comment says the pipeline does not act on it | **Decision: keep it, as a configuration enum under the policy.** It is inert today (3.9). Removing it would also remove the public field `PipelineConfig::error_recovery`, and `PipelineConfig` belongs to a streaming review that this plan does not do. |
| `ErrorRecovery` and `PipelineConfig::error_recovery` | remove or implement | DEFERRED (open question, see 4.4) | Not blocked by a reserved file, but out of this plan's scope. |
| `ChartError::ConfigurationError` | merge into `ChartError::InvalidConfiguration` and remove | NOW, **done, `18436f7`/`26a53f5`** | Duplicate. All 36 sites are in `src/axes/builder.rs`, `src/dashboard/layout.rs` and `src/legend/{builder,mod,traits,types}.rs`, none reserved. |
| `From<LayoutError> for ChartError` | return `ChartError::LayoutError(e)` | NOW, **superseded: `ChartError::LayoutError(_)` removed; `From<LayoutError>` still returns `InvalidConfiguration`, now documented as lossy** | Stops discarding the error; gives the unused variant its purpose. Only `tests/error_comprehensive.rs:86` observes the old mapping. |
| `From<RenderError> for ChartError` | return `ChartError::RenderError(e)` | NOW, **superseded: `ChartError::RenderError(_)` removed; `From<RenderError>` still returns `RenderingError`, now documented as lossy** | Same. Only `tests/error_comprehensive.rs:91` observes the old mapping. |
| `ChartError::RenderingError` | merge into `ChartError::RenderError(RenderError)` | DEFERRED (#709, #707) | 44 of the 78 sites are in reserved files. |
| `ChartError::InsufficientData`, `MemoryFull`, `InvalidData` | merge with the `DataError` variants they overlap | DEFERRED (#709, #707) | Most sites are in `src/chart/**`. |
| `DataError::SERIES_NOT_FOUND` and the other five constants | replace with `DataError::simple(kind)` or the helper functions, then remove | DEFERRED (#709), **superseded at the tip:** the six constants and the helper functions were removed instead (`DataError` has unit variants only). The `ChartError` overlaps stay deferred | `BUFFER_FULL` is used in `src/chart/stacked.rs:95,135`. Removing only the unused three would leave the set uneven. |
| `DataErrorKind`, `DataError::simple` | keep | **superseded: `DataErrorKind` and `DataError::simple` were removed** (`26a53f5`) | Kept as the name of the kind. A `DataError::kind()` accessor would make it useful; that is an addition, free to make at any time. |
| `DataError::index_out_of_bounds`, `invalid_data_point`; the ignored `_required` and `_index` parameters | keep | **superseded: the helpers were removed** (`26a53f5`) | Unused but harmless helpers; changing the signatures is a breaking change with no user asking for it. |
| Never-constructed variants (`DataError::SeriesNotFound`, `IndexOutOfBounds`, `ScalingError`; `LayoutError::InvalidConfiguration`, `PositioningFailed`; `RenderError::ClippingFailed`, `ColorConversionFailed`; all of `AnimationError`) | keep | **done: all of them removed** (`26a53f5`; `AnimationError` removed whole) | Once the enums are `#[non_exhaustive]` an unused variant costs a line. Removing them is a breaking change that buys nothing. `AnimationError` is reviewed with the animation module, not here. |
| `From<&str> for DataError` | remove | NOW, **done** (`26a53f5`) | It silently turns any string into `InvalidDataPoint`. One test uses it. |
| `*Result` aliases, `Display` and `std::error::Error` impls, `From<DataError>`, `From<AnimationError>` | keep | **done where it applies:** the `AnimationError` impls are removed; the rest is kept | No change. |
| `src/dashboard/panel.rs` | delete the file | NOW, **done by item dashboard-panel (in progress at this review's last edit): `src/dashboard/panel.rs` is being deleted** | Dead file that names a variant that does not exist. Not public API, so no changelog entry. |

### 4.3 Crate root

No change to `src/lib.rs` items (section 2). `platform` and `render::optimized` are removed (or hidden with `#[doc(hidden)]`, and the `render::` re-exports dropped) only if the board measurements in `hardware/MEASURING.md` show no benefit; with a benefit they stay. No decision here. **Would break** (if removed): `hardware/m5stack-core-basic` (`platform::{GenericPlatform, PlatformOptimized}`, `platform::esp32::ESP32Platform`, `render::{OptimizedRenderer, TFTRenderer}`) and `examples/platform_optimized_chart.rs`. **Migration:** none for the default build, which uses the generic path; board crates drop the platform types.

### 4.4 Not covered, left open

- **Other public enums and structs.** `src/` has 61 public enums; none is `#[non_exhaustive]`. POLICY.md asks for it on configuration enums and on public-field structs that may grow. This review covers only the error types and `ErrorRecovery`, as the plan asks. A second pass (styles, `ChartConfig`, `Margins`, the streaming config structs) is needed before 1.0 and overlaps #707 and #709.
- **`ErrorRecovery`: remove or implement.** See 4.2.
- **`fluent`, `memory`, `heapless_utils`.** No consumer in this repository uses them (one test file for `memory`). They stay public by path here. Whether they stay in 1.0 at all is a larger decision than narrowing the prelude.
- **Glob re-exports** (`chart::*`, `axes::*`, `data::*`, `style::*`, `math::backends::*`) make every `pub` item of the underlying files API. Listing them needs `cargo public-api` or rustdoc JSON on the tip that #707, #709 and #711 leave behind.

### 4.5 Names the hardware and board crates need

Still true on the tip: `e2d427c` kept every name below (its message says so).

Measured by replacing `use embedded_charts::prelude::*;` with an explicit list and compiling (`cargo check`, each crate for its own target) until no name was missing. `hardware/m5stack-core-basic` could not be compiled here (no Xtensa toolchain on this machine), so its row comes from reading `src/main.rs`: the chart types it names plus the two traits its `.build()`, `.draw()` and `.config()` calls need. It imports `embedded_graphics::prelude::*` and its primitives itself.

| Crate | Names it takes from `embedded_charts::prelude::*` |
|---|---|
| `hardware/frdm-mcxa153` | `BarChart`, `BarWidth`, `Chart`, `ChartBuilder`, `LineChart`, `PieChart`, `Point`, `Point2D`, `StaticDataSeries` |
| `hardware/m5stack-core-basic` (read, not compiled) | `BarChart`, `BarWidth`, `Chart`, `ChartBuilder`, `LineChart`, `PieChart`, `Point2D`, `StaticDataSeries` |
| `hardware/chart-bench` (`src/scenario.rs`) | `BarChart`, `BarWidth`, `Chart`, `ChartBuilder`, `LineChart`, `PieChart`, `PixelColor`, `Point2D`, `StaticDataSeries` |
| `hardware/host-reference` | `BarChart`, `BarWidth`, `Chart`, `ChartBuilder`, `LineChart`, `PieChart`, `Point`, `Point2D`, `StaticDataSeries` |
| `examples/boards/stm32f4-ssd1306` | `BarChart`, `Chart`, `ChartBuilder`, `DrawTarget`, `LineChart`, `PieChart`, `Point`, `Point2D`, `Size`, `StaticDataSeries` |
| `examples/boards/rp2040-st7789` | `BarChart`, `Chart`, `ChartBuilder`, `DrawTarget`, `LineChart`, `PieChart`, `Point`, `Point2D`, `RgbColor`, `Size`, `StaticDataSeries` |
| `tests/no-alloc-link` | `Chart`, `ChartBuilder`, `LineChart`, `Point`, `Point2D`, `StaticDataSeries` |
| `tests/stack-usage` | `BarChart`, `BarWidth`, `Chart`, `ChartBuilder`, `LineChart`, `PieChart`, `Point`, `Point2D`, `StaticDataSeries` |

The names that must stay in the prelude because of these crates:

- from embedded-charts: `BarChart`, `BarWidth`, `Chart`, `ChartBuilder`, `LineChart`, `PieChart`, `Point2D`, `StaticDataSeries`;
- from the `embedded_graphics::prelude::*` glob: `Point`, `Size`, `DrawTarget`, `RgbColor`, `PixelColor`.

All of them are "keep" in section 4.1. Outside the prelude, `hardware/m5stack-core-basic` also uses `embedded_charts::Math`, `embedded_charts::heapless::String`, `embedded_charts::platform::{GenericPlatform, PlatformOptimized}`, `embedded_charts::platform::esp32::ESP32Platform` and `embedded_charts::render::{OptimizedRenderer, TFTRenderer}`; the proposal changes none of these paths. No hardware or board crate names an error type, `ErrorContext` or `ErrorRecovery`.

### 4.6 The proposal was tried

This trial predates `e2d427c`; its prelude half is what `e2d427c` then did. The NOW rows were applied to a scratch copy of commit `32d879d` and built. The scratch copy is not part of this change.

Prelude (section 4.1):

| Check | Result |
|---|---|
| `cargo check --all-features` (library) | passes |
| `cargo check --all-targets --all-features` and `cargo check --all-targets` | 6 example files need explicit imports (section 5b); all tests and benches compile unchanged |
| `cargo test --doc --all-features`, `cargo test --doc` | one failure, `LineChart::set_grid` (`src/chart/line.rs:403`), which needs `GridOrientation`. With `GridOrientation` kept: 97 and 93 doc-tests pass |
| `hardware/frdm-mcxa153` (`thumbv8m.main-none-eabi`), `examples/boards/stm32f4-ssd1306` (`thumbv7em-none-eabihf`), `examples/boards/rp2040-st7789` and `tests/no-alloc-link` (`thumbv6m-none-eabi`), `tests/stack-usage` (`thumbv8m.main-none-eabi`), `cargo build --release` | build unchanged |
| `hardware/chart-bench`, `hardware/host-reference`, `cargo check --all-targets` | pass unchanged |
| `hardware/m5stack-core-basic` | not built (no Xtensa toolchain); none of the names it uses is moved |

Error types (section 4.2), on top of the above:

| Change | Result |
|---|---|
| `#[non_exhaustive]` on the six enums, `ErrorContext` and `ErrorRecovery` | `cargo check --all-targets --all-features`, `hardware/chart-bench`, `hardware/host-reference` and `hardware/frdm-mcxa153` pass with no caller change |
| `From<LayoutError>` and `From<RenderError>` keep the source | `cargo test --all-features`: one test fails, `test_chart_error_from_sub_errors` (`tests/error_comprehensive.rs:77`, assertions at lines 86 and 91) |
| `ConfigurationError` merged into `InvalidConfiguration` | `cargo test --all-features`: `tests/error_comprehensive.rs:66` no longer compiles (it lists the variant); nothing else changes |
| `From<&str> for DataError` removed, `src/dashboard/panel.rs` deleted | `cargo check --all-targets --all-features`: only `test_data_error_from_str` (`tests/error_comprehensive.rs:213`) no longer compiles |

## 5. Implementation split

> **Outcome at `a95f67f`:** (a), (b) and (c) are done; see the headings.

Each item adds its entries under `## [Unreleased]` in `docs/CHANGELOG.md`, in a `### Breaking changes` section placed first (as in `[0.4.0]`); the section does not exist under Unreleased yet, so the first item to land creates it. Each runs the project checks: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo test --all-features`, `cargo +1.88.0 check --all-features`, and the `thumbv6m-none-eabi` build without `alloc`. No item changes the imports of `hardware/frdm-mcxa153`, so its `thumbv8m.main-none-eabi` build is only needed as a safety check for (b).

### (a) errors-narrow — DONE (Part 2, step 1; commits `18436f7`, `26a53f5`)

Not on the tip. Work of the same name is in flight in plans #713 and #715 (not merged here); reconcile this section with whichever lands.

Files: `src/error.rs`, `src/data/streaming.rs` (`ErrorRecovery` only), `src/axes/builder.rs`, `src/dashboard/layout.rs`, `src/dashboard/panel.rs`, `src/legend/builder.rs`, `src/legend/mod.rs`, `src/legend/traits.rs`, `src/legend/types.rs`, `tests/error_comprehensive.rs`. No file under `src/chart/`, `src/platform/`, `hardware/`, and not `src/render/optimized.rs` or `src/interaction.rs`.

1. Add `#[non_exhaustive]` to `ChartError`, `DataError`, `DataErrorKind`, `AnimationError`, `LayoutError`, `RenderError` and `ErrorContext` in `src/error.rs`, and to `ErrorRecovery` in `src/data/streaming.rs`. On the enum or struct, not on variants. Add one sentence to `ErrorRecovery`'s doc comment: the pipeline stores the value and does not act on it yet.
2. Replace `ChartError::ConfigurationError` with `ChartError::InvalidConfiguration` at the 36 sites listed in section 3 (`src/axes/builder.rs`, `src/dashboard/layout.rs`, `src/legend/{builder,mod,traits,types}.rs`), then remove the variant and its `Display` arm (`src/error.rs:177`, `:640`). Move anything worth keeping from its doc comment to `InvalidConfiguration`. Plan #719 has open work in `src/legend/traits.rs`; rebase on it if it lands first.
3. Change `From<LayoutError> for ChartError` to return `ChartError::LayoutError(error)` and `From<RenderError> for ChartError` to return `ChartError::RenderError(error)`.
4. Remove `impl From<&str> for DataError`.
5. Delete `src/dashboard/panel.rs`.
6. In `tests/error_comprehensive.rs`: drop `ConfigurationError` from the list at line 66, change the two assertions at lines 86 and 91 to the wrapping variants, and remove the `From<&str>` test at line 213. Add a `compile_fail` doc-test to the `ChartError` docs that matches on a `ChartError` without a wildcard arm, so that `#[non_exhaustive]` cannot be dropped unnoticed. Update the examples in the doc comments of `src/error.rs` if they match exhaustively.
7. Do not touch `ChartError::RenderingError`, `InsufficientData`, `MemoryFull`, `InvalidData`, or the `DataError` constants: DEFERRED.

Draft proposal for CHANGELOG, under `### Breaking changes`. **Superseded:** the entries that landed differ (the error types `DataErrorKind`, `AnimationError` and `ErrorContext` were removed, not marked, and `ChartError::LayoutError(_)`/`RenderError(_)` were removed, so `From<LayoutError>`/`From<RenderError>` did not change); read the real text under `[Unreleased]` in CHANGELOG.md. The draft as first proposed:

> - **Error types are now `#[non_exhaustive]`:** `ChartError`, `DataError`, `DataErrorKind`, `AnimationError`, `LayoutError`, `RenderError`, the `ErrorContext` struct and `data::streaming::ErrorRecovery`. A `match` on one of the enums needs a wildcard arm, and `ErrorContext` is built with `ErrorContext::new` or `ErrorContext::with_numeric`, not with a struct literal.
> - **`ChartError::ConfigurationError` is removed.** The axis builders, legends and dashboard layouts that returned it now return `ChartError::InvalidConfiguration`, which already meant the same.
> - **Converting a `LayoutError` or `RenderError` into a `ChartError` keeps the source error:** `From<LayoutError>` now gives `ChartError::LayoutError(e)` (it was `ChartError::InvalidConfiguration`) and `From<RenderError>` gives `ChartError::RenderError(e)` (it was `ChartError::RenderingError`). Code that matched the old variants after a `?` must match the new ones.
> - **`impl From<&str> for DataError` is removed.** It discarded the message and returned `DataError::InvalidDataPoint`; use `DataError::invalid_data_point(operation)`.

### (b) prelude-narrow — DONE in `e2d427c`

**Status: carried out by `e2d427c` at `2d06214`.** The list below is kept as the record of what moved and the migration table; check names against 1.6. The module docs of `src/prelude.rs` were rewritten as step 5 asked; the changelog entries are in `docs/CHANGELOG.md`.

Files: `src/prelude.rs`, `src/lib.rs` (docs only, if at all), and the 6 example files below. No hardware crate, board example, bench or test needs a change.

1. Remove these 95 names from the re-exports in `src/prelude.rs`. Users reach them by the path shown.

| Dropped from the prelude | Reach it as |
|---|---|
| `Math`, `Number` | `embedded_charts::{Math, Number}` or `embedded_charts::math::{Math, Number}` |
| `NumericConversion` | `embedded_charts::math::NumericConversion` |
| `BackgroundStyle`, `CompactLegend`, `CompactLegendBuilder`, `CustomLegend`, `CustomLegendBuilder`, `DefaultLegend`, `DefaultLegendEntry`, `DefaultLegendRenderer`, `LegendMargins`, `SpacingStyle`, `SymbolStyle`, `TextStyle` | `embedded_charts::legend::<Name>` |
| `CompactLegendEntry`, `CustomLayoutParams`, `CustomLegendEntry`, `StandardLegendEntry`, `SymbolShape` | `embedded_charts::legend::types::<Name>` |
| `LegendMarkerShape`, `LegendMarkerStyle` | `embedded_charts::legend::types::{MarkerShape, MarkerStyle}` (the aliases existed only in the prelude) |
| `AxisConfig`, `AxisStyle`, `AxisValue`, `CustomAxisBuilder`, `CustomTickGenerator`, `LinearTickGenerator`, `TickStyle`, `AxisRenderer`, `Tick`, `TickGenerator` | `embedded_charts::axes::<Name>` |
| `presets` | `embedded_charts::axes::presets` |
| `calculate_nice_range`, `calculate_nice_ranges_from_bounds`, `calculate_nice_ranges_separate_config`, `RangeCalculationConfig` | `embedded_charts::axes::range::<name>` (also `embedded_charts::axes::<name>`) |
| `CustomGrid`, `CustomGridBuilder`, `GridBuilder`, `GridContainer`, `GridLineStyle`, `GridType`, `GridVisibility`, `LinearGridBuilder`, `MajorGridStyle`, `MinorGridStyle`, `TickBasedGrid`, `TickBasedGridBuilder`, `DefaultGridRenderer`, `GridConfiguration`, `GridRenderer`, `TickAlignedGrid` | `embedded_charts::grid::<Name>` |
| `ChartInstance`, `ChartInstanceConfig`, `ChartType`, `ErrorRecovery`, `ManagerConfig`, `ManagerMetrics`, `MemoryStrategy`, `MonitoringLevel`, `PipelineConfig`, `PipelineMetrics`, `SourceConfig`, `SourceState`, `StreamingChartManager`, `StreamingConfig`, `StreamingDataPipeline`, `StreamingDataSource`, `StreamingMetrics`, `SyncMode`, `SyncState`, `UnifiedStreamingBuffer` | `embedded_charts::data::streaming::<Name>` (feature `animations`) |
| `ChartRenderer`, `ClippingRenderer`, `EnhancedChartRenderer`, `PrimitiveRenderer`, `AnimationFrameRenderer` (feature `animations`) | `embedded_charts::render::<Name>` |
| `TextRenderer` | `embedded_charts::render::text::TextRenderer` |
| `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow`, `MemoryStats` | `embedded_charts::memory::<Name>` |
| `fluent_quick` | `embedded_charts::fluent::quick` |
| `String`, `Vec` | `embedded_charts::heapless::{String, Vec}` |
| `sizes`, `string`, `vec`, `CircularBuffer`, `HeaplessConfig`, `HeaplessPool` | `embedded_charts::heapless_utils::<name>` |
| `heapless_string!`, `heapless_vec!` | `embedded_charts::heapless_string!`, `embedded_charts::heapless_vec!` |

2. Remove the aliases `prelude::types::StandardMemoryManager` and `prelude::types::StandardLabelStorage`. Their replacements are `embedded_charts::memory::ChartMemoryManager<4096>` and `embedded_charts::memory::LabelStorage<16, 32>`.
3. Keep `GridOrientation` in the prelude (DEFERRED), and keep everything else. What remains of the legend, axes and grid lines:

```rust
pub use crate::legend::{
    Legend, LegendAlignment, LegendBuilder, LegendEntry, LegendEntryType, LegendOrientation,
    LegendRenderer, LegendStyle, PositionCalculator, StandardLegend, StandardLegendBuilder,
    StandardLegendRenderer,
};
pub use crate::legend::position::LegendPosition as LegendPos;
pub use crate::axes::{AxisOrientation, AxisPosition, LinearAxis, LinearAxisBuilder};
pub use crate::axes::traits::Axis;
pub use crate::grid::{GridSpacing, GridStyle, GridSystem, LinearGrid};
pub use crate::grid::traits::{Grid, GridOrientation};
```

4. Add explicit imports to the examples that used a dropped name through the glob. These six lines made every target compile in the scratch copy:

| File | Add |
|---|---|
| `examples/basic/axis_demo.rs` | `use embedded_charts::axes::{calculate_nice_ranges_from_bounds, presets, RangeCalculationConfig};` |
| `examples/basic/legend_demo.rs` | `use embedded_charts::legend::{types::SymbolShape, LegendMargins};` |
| `examples/basic/stacked_bar_chart.rs` | `use embedded_charts::heapless::Vec;` and `use embedded_charts::legend::LegendMargins;` |
| `examples/interactive/interactive_scatter_demo.rs` | `use embedded_charts::legend::types::SymbolShape;` |
| `examples/interactive/unified_streaming_demo.rs` | `use embedded_charts::data::streaming::{ChartInstanceConfig, ChartType, StreamingChartManager, StreamingConfig, UnifiedStreamingBuffer};` |
| `examples/interactive/zoom_pan_hit_test.rs` | `use embedded_charts::axes::presets;` |

5. Rewrite the module docs of `src/prelude.rs` ("What's Included", lines 24 to 53): drop "Memory management tools", "Rendering primitives and utilities" and "Streaming data support", and say where the moved groups are. Update the README or `docs/` if they show a moved name through the prelude.
6. Build `hardware/frdm-mcxa153` for `thumbv8m.main-none-eabi` and the two board examples as a check; none of them should need an edit. If one does, the name stays in the prelude.

Draft proposal for CHANGELOG, under `### Breaking changes`. **Superseded:** the entries that landed differ (the error types `DataErrorKind`, `AnimationError` and `ErrorContext` were removed, not marked, and `ChartError::LayoutError(_)`/`RenderError(_)` were removed, so `From<LayoutError>`/`From<RenderError>` did not change); read the real text under `[Unreleased]` in CHANGELOG.md. The draft as first proposed:

> - **The prelude is narrower.** `use embedded_charts::prelude::*` no longer brings in specialised items; import them by module path. Moved out: the math layer (`Math`, `Number`, `NumericConversion`; `Math` and `Number` are also at the crate root), the compact, custom and default legend types and the legend style parts (`embedded_charts::legend`, `legend::types`), axis internals, `presets` and the range helpers (`embedded_charts::axes`), grid builders, renderers and the custom and tick-based grids (`embedded_charts::grid`), all streaming types (`embedded_charts::data::streaming`), the renderers (`embedded_charts::render`), the memory managers (`embedded_charts::memory`), `fluent_quick` (`embedded_charts::fluent::quick`) and the heapless utilities with `heapless_string!` and `heapless_vec!` (`embedded_charts::heapless_utils`, crate root). docs/API_REVIEW.md section 5 lists every name with its new path.
> - **The prelude no longer re-exports `heapless::String` and `heapless::Vec`.** A glob import of the prelude used to replace the standard `String` and `Vec`. Use `embedded_charts::heapless::{String, Vec}`.
> - **`prelude::types::StandardMemoryManager` and `prelude::types::StandardLabelStorage` are removed.** Use `memory::ChartMemoryManager<4096>` and `memory::LabelStorage<16, 32>`.

### (c) prelude-pin — DONE (`tests/prelude_api.rs`, commits `e7dd8dc` and `b48a896`)

Not started; `e2d427c` added no pin tests. It can run now that (b) is done.

It runs after (b). Files: a new `tests/prelude_pin.rs`, and `compile_fail` doc-tests in the module docs of `src/prelude.rs`. What it pins:

1. **Every kept name, by name.** `tests/prelude_pin.rs` imports each name that stays with an explicit `use embedded_charts::prelude::{...};`, one block per cfg of section 1 (`line`, `bar`, `pie`, `scatter`, `gauge`, `stacked-charts`, `heatmap`, `box-plot`, `error-bars`, `interaction`, `animations`, `color-support`, `std`, and the combinations `line` + `animations`, `bar` + `animations`), with `#[allow(unused_imports)]`. Removing or renaming a kept name then fails to compile. Include the submodule items: `prelude::types::*` aliases, `prelude::constants::*`, the `prelude::quick` functions, and the macros `data_points!` and `chart_config!`. The test must compile with default features and with `--all-features`.
2. **The names the hardware and board crates need** (section 4.5), in a block of their own with a comment that says why: `BarChart`, `BarWidth`, `Chart`, `ChartBuilder`, `LineChart`, `PieChart`, `Point2D`, `StaticDataSeries`, and from the embedded-graphics glob `Point`, `Size`, `DrawTarget`, `RgbColor`, `PixelColor`.
3. **A typical program needs only the glob.** One test builds and draws a line, a bar and a pie chart into a mock display with `use embedded_charts::prelude::*;` as its only embedded-charts import.
4. **The glob no longer replaces `String` and `Vec`.** In a module whose only import is the glob, `let _: Vec<u8> = Vec::new(); let _ = String::new();` compiles under `std` (with `heapless::Vec` it would not: the capacity parameter is missing).
5. **Dropped names stay dropped.** `compile_fail` doc-tests in `src/prelude.rs`, one per moved group, each importing a single name so that it can fail for one reason only: `use embedded_charts::prelude::StreamingChartManager;`, `ChartMemoryManager`, `ChartRenderer`, `HeaplessPool`, `CustomGrid`, `LinearTickGenerator`, `CompactLegend`, `NumericConversion`, `Vec`. (Integration tests cannot assert a compile failure without a new dev-dependency.)
6. **Moved names are still reachable.** `tests/prelude_pin.rs` imports every moved name by the path in the table of 5(b), so that a later clean-up cannot remove one silently.

It does not pin `GridOrientation` as a kept name (it is DEFERRED to leave), and it does not pin the 22 names of the #707 modules beyond importing them under their features, so that #707 can decide.

CHANGELOG: no breaking change. One line under `### Added`:

> - Compile tests that pin the contents of the prelude (`tests/prelude_pin.rs` and `compile_fail` doc-tests in `src/prelude.rs`).

## 6. Breakage list and migration

Refreshed at `2d06214`. Section 6.1 lists what the proposals that are still open would break; 6.2 is the migration note for each, and for the part that `e2d427c` already broke. All of it is 0.x, so each lands directly under `### Breaking changes` in `docs/CHANGELOG.md` (POLICY.md).

### 6.1 Breakage list

| # | Proposal (section) | State | Who breaks | Where it shows in this repository |
|---|---|---|---|---|
| B0 | Prelude narrowed, 95 names + 2 aliases (4.1, 5b) | **done, `e2d427c`** | Any `use embedded_charts::prelude::*` file that names a moved item, and any file that relied on the glob's `String`/`Vec` being `heapless`'s | 6 examples (fixed in the commit); no hardware crate, board example, bench or test |
| B1 | `#[non_exhaustive]` on `ChartError`, `DataError`, `DataErrorKind`, `AnimationError`, `LayoutError`, `RenderError`, `ErrorContext`, `ErrorRecovery` (4.2) | **done, `74178f1`; `DataErrorKind`, `AnimationError`, `ErrorContext` removed instead** | A `match` on one of the enums without a wildcard arm; a struct literal of `ErrorContext` | `tests/error_comprehensive.rs`; none in examples, benches, hardware |
| B2 | `ChartError::ConfigurationError` merged into `InvalidConfiguration` (4.2) | **done** | Code that names or matches `ConfigurationError` | `tests/error_comprehensive.rs:66` |
| B3 | `From<LayoutError>` and `From<RenderError>` for `ChartError` keep the source (4.2) | **superseded:** `ChartError::LayoutError(_)`/`RenderError(_)` removed; the `From` impls are unchanged | Code that matched `InvalidConfiguration` or `RenderingError` after a `?` on those errors | `tests/error_comprehensive.rs:86,91` |
| B4 | `From<&str> for DataError` removed (4.2) | **done** | Code that turned a `&str` into a `DataError` with `?` or `.into()` | `tests/error_comprehensive.rs:213` |
| B5 | `GridOrientation` out of the prelude (4.1, DEFERRED #709) | open, waits for #709 | Files that take it from the glob | doc-test of `LineChart::set_grid` (`src/chart/line.rs:403`); 3 test files |
| B6 | `ErrorRecovery` and `PipelineConfig::error_recovery` removed or implemented (4.2, open question) | **superseded:** `ErrorRecovery` kept, `#[non_exhaustive]`, documented as inert (`74178f1`) | Code that sets the field | none in this repository |
| B7 | `ChartError::RenderingError`, `InsufficientData`, `MemoryFull`, `InvalidData` merged with the `DataError`/`RenderError` variants; the `DataError` constants replaced (4.2, DEFERRED #709/#707) | open, waits | Matches and constructions of the merged variants | 44 of 78 `RenderingError` sites are in `src/chart/**`; tests 5 to 7 files |
| B8 | `platform` and `render::optimized` removed or hidden (4.3) | **only if `hardware/MEASURING.md` shows no benefit** | Code that imports `platform::*`, `render::OptimizedRenderer` and the other four re-exports | `hardware/m5stack-core-basic`, `examples/platform_optimized_chart.rs` |

### 6.2 Migration

- **B0 (already in the tip).** Import by module path; the table in 5(b) and section 1.6 give the path of every moved name. Glob users who relied on `String`/`Vec` now get the standard types; use `embedded_charts::heapless::{String, Vec}` for the heapless ones. `StandardMemoryManager` becomes `memory::ChartMemoryManager<4096>`, `StandardLabelStorage` becomes `memory::LabelStorage<16, 32>`.
- **B1.** Add `_ => ...` to every `match` on these enums. Build an `ErrorContext` with `ErrorContext::new(..)` or `with_numeric(..)`, never a struct literal; read its public fields as before.
- **B2.** Replace `ChartError::ConfigurationError` with `ChartError::InvalidConfiguration`; it already meant the same.
- **B3.** `?` now gives `ChartError::LayoutError(e)` and `ChartError::RenderError(e)`. Match those, or `e.source()` under `std`, instead of `InvalidConfiguration` / `RenderingError`.
- **B4.** Use `DataError::invalid_data_point(operation)`, or write the variant.
- **B5.** Add `use embedded_charts::grid::traits::GridOrientation;` (also reachable as `embedded_charts::grid::GridOrientation` through the module glob).
- **B6.** If it is removed, drop the assignment; the pipeline never read the field.
- **B7.** Not yet specified beyond 4.2; do after #709 and #707 land, in one commit per merge, with a `_` arm already in place from B1.
- **B8.** Only after the measurements. If removed, switch the board firmware to the generic renderer and the generic `PlatformOptimized` default; if kept, no migration.

Changelog wording for the open items is the quoted text in 5(a); the wording for B0 is already in `docs/CHANGELOG.md`.

---

# Part 2: Decisions for plan #713 (binding for the narrowing steps)

> **Status at the integration tip `a95f67f`.** Part 2 has been carried out: steps 1 to 3 of section 12 are done and each row of sections 8 to 10 is tagged with its outcome. Rows tagged *(done, step 2; already gone since `e2d427c`)* were removed by the earlier prelude commit, before Part 2's steps ran. Rows tagged *keep* are unchanged at the tip. The 53 `pub use` lines of section 8.1 are the baseline at `5bf221a`; the tip has 22 (`grep -c 'pub use' src/prelude.rs`). Line numbers in sections 8 to 10 are those of `5bf221a` and no longer match the files. What is left open is in section 11 (D1 to D8) and summarised in section 13.

> **Note added when this part was carried onto `main`.** Part 2 was written against the earlier proposal that was in this file (commit `65b0cd4`; read it with `git show 65b0cd4:docs/API_REVIEW.md`). `main` has since replaced that text with sections 1 to 5 above (plan #715). In Part 2, "Part 1", its section numbers 1 to 6, its findings F1 to F7 and its open questions all mean the `65b0cd4` text, not the sections above. Part 2 and sections 1 to 5 have not been reconciled: the plan #713 steps (section 12) follow Part 2, the plan #715 items follow section 5. The baselines (section 7, generated, not committed) serve both.

Part 1 above (sections 1-6) is the earlier proposal. This part is the decision table that the plan #713 steps (errors-narrow, prelude-slim, lib-internals, api-verify) follow mechanically. Where the two differ, this part wins for those steps:

- **One error type.** Part 2 takes the "smaller change" of section 3.3. `ChartError`/`ChartResult` stay the main error. There is no new `Error` and no deprecation cycle. `DataError`, `LayoutError` and `RenderError` stay as types because they appear in public signatures (`StaticDataSeries::push -> DataResult`, `ChartLayout::with_* -> LayoutResult`, the `render` renderers `-> RenderResult`). Their dead variants go.
- **Breaking changes are made directly in 0.x** and listed under `## [Unreleased]` / `### Breaking changes` in docs/CHANGELOG.md, as docs/POLICY.md asks.
- **Files owned by other plans are not touched.** A variant that is built in those files stays. A prelude name that a doctest in those files needs stays. Both are listed in section 11.

Snapshot: `src/`, `examples/`, `benches/` and `hardware/` at commit `5bf221a` (tip of `main`). `src/lib.rs`, `src/prelude.rs` and `src/error.rs` are byte-identical to `0bc54ab`, which Part 1 used, so its line numbers still hold. Every "built in" and "used by" statement in this part was re-run with `grep` at `5bf221a`. The prelude decisions were also tried out in a scratch worktree (section 8.3).

## 7. Tooling

| What | Value |
|---|---|
| Listing tool | `public-api` 0.53.0, the library behind `cargo-public-api` 0.53.0 (newest on crates.io), through a 15-line wrapper, `$CONNECTED_DEPS_DIR/public-api-list` |
| Why a wrapper | `cargo install --locked cargo-public-api --root "$CONNECTED_DEPS_DIR/cargo-public-api"` fails on this image: its `curl` -> `openssl-sys` dependency needs the OpenSSL headers, which are not installed. Its listing code is the `public-api` crate, which has no network or OpenSSL dependency. The wrapper calls `public_api::Builder::from_rustdoc_json(..).omit_blanket_impls(true).omit_auto_trait_impls(true).build()` and prints every item with `{item}`. That is the same output as `cargo public-api -ss` (`--simplified --simplified`). |
| rustdoc JSON | `rustc 1.102.0-nightly (fb83c26bd 2026-12-12)`, installed with `rustup toolchain install nightly --profile minimal`. JSON format version 61, which matches `rustdoc-types` 0.61 used by `public-api` 0.53. |
| Baselines | Not committed. Generate them at the snapshot commit with the commands below: `public-api-default.body` (default features) and `public-api-all-features.body`. Counts at the snapshot: default 10198 items, 803 lines mention `embedded_charts::prelude::`, 85 `pub mod` lines; all features 13096 items, 1000 lines, 97 `pub mod` lines. Count with `wc -l F`, `grep -c 'embedded_charts::prelude::' F`, `grep -c '^pub mod' F`. |

Commands (run from the repository root; `CARGO_TARGET_DIR` may point anywhere):

```sh
# one-off: the wrapper (source below)
cargo build --release --manifest-path "$CONNECTED_DEPS_DIR/public-api-list/Cargo.toml"
P="$CONNECTED_DEPS_DIR/public-api-list/target/release/public-api-list"

cargo +nightly rustdoc --lib -- -Z unstable-options --output-format json
"$P" target/doc/embedded_charts.json > public-api-default.body
cargo +nightly rustdoc --lib --all-features -- -Z unstable-options --output-format json
"$P" target/doc/embedded_charts.json > public-api-all-features.body
```

The wrapper, `$CONNECTED_DEPS_DIR/public-api-list`:

```toml
# Cargo.toml
[package]
name = "public-api-list"
version = "0.1.0"
edition = "2021"

[dependencies]
public-api = "=0.53.0"
```

```rust
// src/main.rs: prints the public API in a rustdoc JSON file, like `cargo public-api -ss`.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let json = std::env::args()
        .nth(1)
        .ok_or("usage: public-api-list <rustdoc.json>")?;
    let api = public_api::Builder::from_rustdoc_json(json)
        .omit_blanket_impls(true)
        .omit_auto_trait_impls(true)
        .build()?;
    for item in api.items() {
        println!("{item}");
    }
    Ok(())
}
```

To diff against the baseline later, generate the `.body` files at the snapshot commit (for example in a `git worktree`), keep them, and diff them against the files generated at the later commit: `diff public-api-default.body.old public-api-default.body`. If the OpenSSL headers are present, `cargo public-api -ss` and `cargo public-api -ss --all-features` (cargo-public-api 0.53.0, nightly rustdoc JSON) give the same listing.

Usage counts below come from name greps over `examples/`, `tests/`, `benches/` and README.md. "via prelude" counts files that mention the name and also import `embedded_charts::prelude`. "any" counts every file that mentions the name. Like Part 1, they are name matches, not resolved paths. A name grep does not see trait methods (they are called without naming the trait), so for traits the compile in each step of section 12 decides, and section 8.3 gives the result of a trial compile.

Decision words: **keep** = stays public, unchanged in shape. **keep (narrowed)** = the line stays, but some names leave it (they are listed). **hide** = `#[doc(hidden)]`, or `pub(crate)` where nothing outside the crate uses it. **remove** = deleted from that path. For prelude rows, "remove" means "remove from the prelude"; the item stays at its module path unless section 9 or 10 says otherwise.

## 8. Decisions: `src/prelude.rs`

### 8.1 The 53 `pub use` lines

Baseline listing at `5bf221a`. Outcome at the tip: every row that says *remove* is done; the rows that say *keep* or *keep (narrowed)* are what the 22 `pub use` lines of `src/prelude.rs` hold (section 13.1). Rows 12 and 13 still keep `GridSpacing`, `LinearGrid` and `GridOrientation` (D1), and row 29 keeps `interaction::*` (D4).

| # | Line | `pub use` (gate) | Usage: via prelude / any | Decision | Reason |
|---|---|---|---|---|---|
| 1 | 128 | `math::{Math, Number, NumericConversion}` | `Math` 1/2, `Number` 1/2, `NumericConversion` 0/0 | remove **(done, step 2; already gone since `e2d427c`)** | These are math-backend internals. A chart user passes `f32`/`Point2D`. If needed, the path is `embedded_charts::math::*`. |
| 2 | 131 | `chart::traits::{Chart, ChartBuilder, ChartConfig, IncrementalChart, Margins, StylableChart}` | `Chart` 30/53, `ChartBuilder` 1/19, `ChartConfig` 14/37, `Margins` 14/21, other two 0/0 | keep (narrowed): keep `Chart`, `ChartBuilder`, `ChartConfig`, `Margins`; remove `IncrementalChart`, `StylableChart` **(done, step 2)** | `Chart::draw` and `ChartBuilder::build` are trait methods that every example calls, so those two traits must be in scope. `ChartConfig` and `Margins` go into every `draw`/builder call. `IncrementalChart` and `StylableChart` have no users. |
| 3 | 136 | `chart::traits::{AnimatedChart, StreamingChart}` (`animations`) | 1/2, 0/0 | remove **(done, step 2)** | Feature-shaped prelude (Part 1 F4), and almost unused. Path: `chart::traits::*`. |
| 4 | 138 | `chart::traits::{AxisChart, LegendChart}` | 0/1, 0/0 | remove **(done, step 2)** | Setter traits for axes and legends. Nobody names them. If a method call (`set_legend`, `legend_size`, `set_x_axis`) breaks, add `use embedded_charts::chart::traits::...` at that call site. |
| 5 | 141 | `legend::{BackgroundStyle, ... TextStyle}` (24 names) | `StandardLegendBuilder` 16/16, `StandardLegendRenderer` 16/16, `LegendOrientation` 15/15, `PositionCalculator` 7/7, `Legend` 3/3, `LegendAlignment`/`LegendMargins`/`StandardLegend` 2/2, the other 16 names 0/0 | remove **(done, step 2)** | Legends are an add-on with their own 31-name module. The examples that draw a legend use renderer internals (`StandardLegendRenderer`, `PositionCalculator`). One `use embedded_charts::legend::{...};` line per file replaces this. |
| 6 | 149 | `legend::types::{CompactLegendEntry, CustomLayoutParams, CustomLegendEntry, MarkerShape as LegendMarkerShape, MarkerStyle as LegendMarkerStyle, StandardLegendEntry, SymbolShape}` | `SymbolShape` 2/2, others 0/0 | remove **(done, step 2; already gone since `e2d427c`)** | Same as row 5. The `as` renames also exist only to avoid clashes inside the prelude. |
| 7 | 154 | `legend::position::LegendPosition as LegendPos` | 16/16 | remove **(done, step 2)** | Same as row 5. The alias exists only because of a clash with `layout::LegendPosition`. Outside the prelude, users write `legend::LegendPosition`. No file of another plan uses `LegendPos` (section 8.3). |
| 8 | 157 | `axes::{AxisConfig, ... TickStyle}` (11 names) | `LinearAxis` 1/7, `AxisOrientation` 1/8, `AxisPosition` 1/7, rest 0/x | remove **(done, step 2)** | Axes are configured through their own module. The prelude name `TickStyle` also clashes with the gauge `TickStyle` (hence `GaugeTickStyle`). |
| 9 | 162 | `axes::builder::presets` | 4/5 | remove **(done, step 2; already gone since `e2d427c`)** | A module in the prelude. Path: `axes::presets`, which `axes` already re-exports. |
| 10 | 164 | `axes::traits::{Axis, AxisRenderer, Tick, TickGenerator}` | `Axis` 1/5, rest 0/x | remove **(done, step 2)** | Axis implementation traits. If a call site needs the trait in scope, it imports `embedded_charts::axes::traits::*`. |
| 11 | 167 | `axes::range::{calculate_nice_range, calculate_nice_ranges_from_bounds, calculate_nice_ranges_separate_config, RangeCalculationConfig}` | 0/0, 1/1, 0/0, 1/1 | remove **(done, step 2; already gone since `e2d427c`)** | Helper functions. Path: `axes::range::*`. |
| 12 | 173 | `grid::{CustomGrid, ... TickBasedGridBuilder}` (16 names) | `GridSystem` 2/4, `GridSpacing` 1/4, rest 0/x | keep (narrowed) **for now**: keep only `GridSpacing` and `LinearGrid`; remove the other 14 **(done, step 2)** | Grids have their own module. `LinearGrid` and `GridSpacing` stay **only** because the doctest at `src/chart/line.rs:409` (plan #709) uses them through the prelude. Remove them when that doctest imports them itself (section 11, D1). |
| 13 | 179 | `grid::traits::{DefaultGridRenderer, Grid, GridConfiguration, GridOrientation, GridRenderer}` | `Grid` 3/7, rest 0/x | keep (narrowed) **for now**: keep only `GridOrientation`; remove the other 4 **(done, step 2)** | Same doctest as row 12 (D1). |
| 14 | 183 | `grid::traits::TickAlignedGrid` | 0/2 | remove **(done, step 2; already gone since `e2d427c`)** | Implementation trait. |
| 15 | 187 | `chart::{LineChart, LineChartBuilder, LineChartStyle, MarkerShape, MarkerStyle}` (`line`) | `LineChart` 24/39, `MarkerStyle` 7/13, `MarkerShape` 5/11 | keep | A chart type, its builder, its style, and the marker types passed to the builder. |
| 16 | 190 | `chart::{CurveChart, CurveChartBuilder}` (`line`) | 6/7, 1/2 | keep | A chart type and its builder. |
| 17 | 193 | `math::interpolation::{InterpolationConfig, InterpolationType}` (`line`) | 2/5, 5/8 | keep | Passed to `CurveChartBuilder::interpolation_type` / `subdivisions`. |
| 18 | 196 | `chart::{AnimatedLineChart, AnimatedLineChartBuilder}` (`line`+`animations`) | 1/2, 0/0 | remove **(done, step 2)** | Gated on `animations`, which `std` turns on. So the default prelude differs from the no_std one (F4). Path: `chart::AnimatedLineChart`. |
| 19 | 199 | `chart::{BarChart, BarChartBuilder, BarChartStyle, BarOrientation}` (`bar`) | 12/17, 0/0, 0/1, 0/3 | keep | A chart type, its builder and style, and a builder parameter. |
| 20 | 202 | `chart::{AnimatedBarChart, AnimatedBarChartBuilder}` (`bar`+`animations`) | 0/1, 0/0 | remove **(done, step 2)** | Same as row 18. |
| 21 | 205 | `chart::bar::BarWidth` (`bar`) | 7/12 | keep | A builder parameter. |
| 22 | 208 | `chart::{PieChart, PieChartBuilder, PieChartStyle}` (`pie`) | 12/16 | keep | A chart type, its builder and its style. |
| 23 | 211 | `chart::{CollisionSettings, ... SizeScaling}` (`scatter`, 11 names) | `ScatterChart` 7/9, `PointShape` 5/7, `ColorMapping*` 3/3, `Collision*`/`Size*` 2/2 | keep | A chart type, its builder and style, and the builder parameters. |
| 24 | 217 | `chart::{ArcStyle, ... ValueRange}` (`gauge`, 12 names) | `GaugeChart` 5/5, `GaugeType` 3/3, `NeedleShape` 2/2, rest 0/0 | keep | A chart type, its builder and style, and the builder parameters. `TickStyle as GaugeTickStyle` keeps its alias. Once row 8 is gone the clash is gone, but renaming is not part of this step. |
| 25 | 223 | `chart::stacked::{AnimatedStackedBarChart, AnimatedStackedBarChartBuilder, AnimatedStackedLineChart, AnimatedStackedLineChartBuilder, StackedBarWidth, StackedData}` (`stacked-charts`) | 2/3, 0/0, 1/2, 0/0, 1/2, 2/3 | keep | These are the only stacked chart types. Gated on a chart feature, not on `animations`. |
| 26 | 229 | `chart::{ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData, HeatmapStyle}` (`heatmap`) | 2/2 each | keep | A chart type, its builder and style, and its data. The module belongs to plan #707 (section 11, D4). |
| 27 | 232 | `chart::{BoxPlotChart, ... BoxWidth}` (`box-plot`) | 2/2 each | keep | Same as row 26. |
| 28 | 237 | `chart::{ErrorBarData, ... ErrorValue}` (`error-bars`) | 2/2 each | keep | Same as row 26. |
| 29 | 242 | `interaction::{draw_highlight, find_nearest_point, DataViewport, HighlightStyle, HitResult}` (`interaction`) | 2/2, 2/2, 2/2, 2/2, 1/1 | keep **for now** | Not a chart type, so the target is `interaction::*` only. But plan #707 still owns `src/interaction.rs` and its examples and tests. Decide when #707 lands (D4). |
| 30 | 247 | `data::{calculate_bounds, ... TimestampedPoint}` (12 names) | `Point2D` 40/75, `StaticDataSeries` 40/69, `DataBounds` 5/6, `DataSeries` 1/12, `MultiSeries` 1/2, `DataPoint` 0/5, the rest 0/x | keep (narrowed): keep `DataBounds`, `DataPoint`, `DataSeries`, `MultiSeries`, `Point2D`, `StaticDataSeries`; remove `calculate_bounds`, `calculate_multi_series_bounds`, `FloatBounds`, `IntBounds`, `IntPoint`, `TimestampedPoint` **(done, step 2)** | The kept names are what you need to feed a chart. `DataSeries` and `DataPoint` are traits whose methods (`iter`, `len`, `x`, `y`) are called everywhere. Bounds helpers and other point types have module paths. |
| 31 | 253 | `data::SlidingWindowSeries` (`animations`) | 2/3 | remove **(done, step 2)** | Feature-shaped (F4). Path: `data::SlidingWindowSeries`. |
| 32 | 257 | `data::streaming::{ChartInstance, ... UnifiedStreamingBuffer}` (`animations`, 20 names) | at most 1/1 each, 13 names 0/0 | remove **(done, step 2; already gone since `e2d427c`)** | Streaming pipeline internals (metrics, sync state). Path: `data::streaming::*`. |
| 33 | 265 | `style::{BorderStyle, ColorInterpolation, ColorPalette, ColorUtils, FillPattern, FillStyle, LineCap, LineJoin, LinePattern, LineStyle, StrokeStyle}` | `LineStyle` 1/7, `FillStyle` 1/5, `BorderStyle` 1/6, `LinePattern` 1/3, `StrokeStyle` 0/2, `ColorPalette` 0/1, rest 0/1 | keep (narrowed): keep `BorderStyle`, `ColorPalette`, `FillStyle`, `LinePattern`, `LineStyle`, `StrokeStyle`; remove `ColorInterpolation`, `ColorUtils`, `FillPattern`, `LineCap`, `LineJoin` **(done, step 2)** | The kept ones are the style types that builders take. The removed ones are a colour-math trait, a utility struct and fine-grained line options. |
| 34 | 271 | `style::themes::Theme` | 2/2 | keep | A style type that builders and `quick` use. |
| 35 | 274 | `style::rgb565_palettes` (`color-support`) | 0/1 | remove **(done, step 2)** | A module in the prelude. Path: `style::rgb565_palettes`. |
| 36 | 277 | `layout::{ChartLayout, ComponentPositioning, Viewport}` | 0/1, 0/1, 0/4 | remove **(done, step 2)** | Layout internals that charts use themselves. |
| 37 | 280 | `render::{ChartRenderer, ClippingRenderer, EnhancedChartRenderer, PrimitiveRenderer}` | 0/3, 0/1, 0/1, 0/1 | remove **(done, step 2; already gone since `e2d427c`)** | Render primitives. Path: `render::*`. |
| 38 | 285 | `render::AnimationFrameRenderer` (`animations`) | 0/1 | remove **(done, step 2; already gone since `e2d427c`)** | Render primitive, and feature-shaped. |
| 39 | 287 | `render::text::TextRenderer` | 0/1 | remove **(done, step 2; already gone since `e2d427c`)** | Render primitive. |
| 40 | 290 | `memory::{ChartMemoryManager, FixedCapacityCollections, LabelStorage, ManagedSlidingWindow, MemoryStats}` | 0/1 each | remove **(done, step 2; already gone since `e2d427c`)** | Memory pools are internals. The module becomes hidden (section 9, row `memory`). |
| 41 | 295 | `error::{ChartError, ChartResult, DataError, DataResult, LayoutError, LayoutResult, RenderError, RenderResult}` | `ChartError` 21/30, `ChartResult` 32/39, the other six 0/x | keep (narrowed): keep `ChartError`, `ChartResult`; remove the other six **(done, step 2)** | Chart code returns `ChartResult`, and `?` converts `DataError` through `From`, so users rarely name the sub-errors. They stay at `error::*`. |
| 42 | 301 | `error::{AnimationError, AnimationResult}` (`animations`) | 0/1, 0/1 | remove **(done, step 1)** | The types are removed in section 10. |
| 43 | 305 | `animation::{ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator, Progress, StreamingAnimator, TimeBasedProgress}` (`animations`) | `ChartAnimator` 7/10, `EasingFunction` 6/9, `Progress` 4/6, `TimeBasedProgress` 4/5, rest at most 2 | remove **(done, step 2)** | Feature-shaped (F4). Animation users add `use embedded_charts::animation::*;`. |
| 44 | 311 | `time::{ManualTimeProvider, Microseconds, Milliseconds, MonotonicTimeProvider, TimeProvider}` | `ManualTimeProvider` 3/4, `MonotonicTimeProvider` 1/1, rest 0/0 | remove **(done, step 2)** | Only animation and streaming code uses these. Path: `time::*`. |
| 45 | 316 | `time::StdTimeProvider` (`std`) | 1/1 | remove **(done, step 2)** | Same as row 44, and feature-shaped. |
| 46 | 319 | `fluent::quick as fluent_quick` | 0/0 | remove **(done, step 2; already gone since `e2d427c`)** | Unused. It is a module in the prelude, and it duplicates `prelude::quick`. |
| 47 | 320 | `fluent::{Chart as FluentChart, ChartPreset}` | 0/0, 0/0 | remove **(done, step 2)** | Unused. The renamed `Chart` exists only to avoid a clash with the `Chart` trait. |
| 48 | 323 | `embedded_graphics::{pixelcolor::{BinaryColor, Rgb565}, prelude::*, primitives::{Circle, Line, Rectangle}}` | `Rgb565` 40 files via prelude (16 of them do not import embedded-graphics at all), `Rectangle` 32 (6), `Size` 30 (6), `Point` 29 (4), `Circle` 11 (4), `DrawTarget` 12 (2), `Line` 9 (2) | keep (narrowed): keep `BinaryColor`, `Rgb565`, `Circle`, `Line`, `Rectangle`; replace the `prelude::*` glob with exactly `geometry::{Point, Size}`, `draw_target::DrawTarget`, `Drawable`, `pixelcolor::{PixelColor, RgbColor, WebColors}` **(done, step 2)** | Users need the colour types and the geometry types, and `Rgb565::RED` / `Rgb565::CSS_*` only resolve with the `RgbColor` / `WebColors` traits in scope. A glob of another crate's prelude puts every upstream addition into our semver surface (F2). Call sites in `examples/`, `tests/` and `benches/` that draw their own primitives (`.into_styled(..)`, `.bounding_box()`, `.size()`, `Pixel`, `OriginDimensions`) add `use embedded_graphics::prelude::*;` themselves (section 8.3). Only if a file of another plan needs a further name does that one name go back into the prelude, with an entry in section 11. |
| 49 | 330 | `heapless::{String, Vec}` | `Vec` 6/32, `String` 0/4 | remove **(done, step 2; already gone since `e2d427c`)** | Under the default `std` feature, these shadow std's `String`/`Vec` for every `use prelude::*` user (F3). Users write `heapless::Vec` (or `embedded_charts::heapless::Vec`). |
| 50 | 333 | `heapless_utils::{sizes, string, vec, CircularBuffer, HeaplessConfig, HeaplessPool}` | 0/0 for the types. `sizes`/`string`/`vec` match only std and heapless paths. | remove **(done, step 2; already gone since `e2d427c`)** | The module is removed (section 9). The modules named `string`/`vec` also shadow nothing useful. |
| 51 | 336 | `crate::{heapless_string, heapless_vec}` | 0/0 | remove **(done, step 2; already gone since `e2d427c`)** | The macros are removed together with `heapless_utils` (section 9). |
| 52 | 632 | `chart_config` (macro, `#[macro_export]`) | 0/0 | remove from the prelude; the macro stays at `embedded_charts::chart_config!` **(done, step 2)** | No users. The crate root is already its canonical path, so the prelude copy is a second path (F1). |
| 53 | 634 | `data_points` (macro, `#[macro_export]`) | 2/2, README 6 lines, `src/chart/bar.rs` doctest | keep | It is the shortest way to build a `StaticDataSeries`. The `bar.rs` doctest (plan #709) uses it through the prelude. |

### 8.2 Inline modules of the prelude

| Item | Lines | Usage | Decision | Reason |
|---|---|---|---|---|
| `pub mod types` (`Rgb565LineChart`, `Rgb565LineChartBuilder`, `Rgb565CurveChart`, `Rgb565CurveChartBuilder`, `StandardDataSeries`, `StandardMultiSeries`, `StandardColorPalette`, `StandardSlidingWindow`, `StandardMemoryManager`, `StandardLabelStorage`) | 339-393 | 3 test files, 0 examples, `quick::data_series_from_tuples` | remove **(done, step 2)** | These are one-line aliases (`LineChart<Rgb565>`), and two of them name memory internals. The "not yet implemented" comment block goes with it. Tests that use them write the generic type out. |
| `pub mod constants` (`DEFAULT_MARGINS`, `MINIMAL_MARGINS`, `DEFAULT_GRID_SPACING`, `FINE_GRID_SPACING`, `COARSE_GRID_SPACING`) | 396-423 | 0 | remove **(done, step 2)** | No users. `Margins::all(10)` / `Margins::all(5)` and `Size::new(..)` say the same thing. |
| `pub mod quick` (`line_chart`, `professional_line_chart`, `curve_chart`, `professional_curve_chart`, `data_series_from_tuples`, 10 `*_colors`, 10 `*_theme`) | 426-573 | 0 | remove **(done, step 2)** | No users. It duplicates `LineChart::builder()`, `Theme::*()` and `rgb565_palettes::*()`, and `fluent::quick` covers the same ground. A prelude should not hold functions. |

### 8.3 Trial of the prelude decisions

The prelude of sections 8.1 and 8.2 was applied to a scratch worktree of `5bf221a` (and thrown away) to see what the name greps cannot: trait methods, doctests, and the crates under `hardware/`. Nothing else was changed in the trial, so it says nothing about the error changes of section 10.

| Check | Result |
|---|---|
| `cargo check --lib`, `--lib --all-features`, `--lib --no-default-features --features integer-math,line,bar,pie` | pass. No code in `src/` depends on a removed prelude name. |
| `cargo check --locked --all-targets --manifest-path hardware/chart-bench/Cargo.toml`, the same for `hardware/host-reference`, and `cargo check --locked` run inside `hardware/frdm-mcxa153` (target `thumbv8m.main-none-eabi`), each with `CARGO_TARGET_DIR` outside the repository | pass, unchanged sources. |
| `hardware/m5stack-core-basic` | not compiled (needs the esp toolchain). See D6. |
| `cargo test --doc --all-features` | 82 pass, 15 fail. All 15 are in files step 2 may edit: `src/lib.rs` (lines 170, 189, 204), `src/prelude.rs` (58, 73, and the `chart_config` doctest), `src/error.rs` (21), `src/data/mod.rs` (109, 147), `src/fluent.rs` (31), `src/style/mod.rs` (11, 36, 54, 91, 141). **No doctest in `src/chart/{line,bar,pie,scatter,heatmap,boxplot,error_bar}.rs`, `src/interaction.rs`, `src/platform/` or `src/render/optimized.rs` fails**, given that rows 12-13 keep the three grid names (D1). |
| `cargo check --all-targets --all-features --keep-going` | 32 files need imports: 29 under `examples/` (16 in `basic/`, 6 in `interactive/`, 5 at the top level, `common/` twice through `../common`), 1 under `tests/`, 1 under `benches/`. The missing names, most frequent first: `EasingFunction`, `LegendPos`, `StandardLegendRenderer`, `StandardLegendBuilder`, `LegendOrientation`, `ChartAnimator`, `TimeBasedProgress`, `PositionCalculator`, `.into_styled()` (the embedded-graphics `Primitive` trait), `UnifiedStreamingBuffer`, `ChartType`, `SymbolShape`, `StreamingAnimator`, `LegendMargins`, `LegendAlignment`, `MultiStateAnimator`, `presets`, `ManualTimeProvider`, `StandardLegend`, `.size()`/`.bounding_box()` (`OriginDimensions`/`Dimensions`), `ChartInstanceConfig`, `StreamingChartManager`, `Progress`, `StreamingConfig`, `StdTimeProvider`, `RangeCalculationConfig`, `MonotonicTimeProvider`, `GridSystem`, `AnimatedLineChart`, `.interpolate()` and `.draw_animated()` (trait methods of the animation API), `calculate_nice_ranges_from_bounds`, `Pixel`, `OriginDimensions`. Each is one `use` line from `legend`, `animation`, `time`, `data::streaming`, `axes`, `grid`, `chart` or `embedded_graphics::prelude`. |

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
| `pub mod memory` | 393 | 0 / 1 (`tests/memory_comprehensive.rs`) / 0 / 0 | hide: `#[doc(hidden)] pub mod memory`, plus `pub use crate::memory::MemoryStats;` in `src/data/streaming.rs` — **done (step 3)** | These are internal pools. `pub(crate)` is not possible because `UnifiedStreamingBuffer::memory_stats() -> &MemoryStats` (`src/data/streaming.rs:156`) is public, and because the integration test uses the module. The re-export gives `MemoryStats` a documented path. |
| `pub mod platform` | 396 | 1 / 1 / 1 / 0 | keep **for now** | Owned by plan #711 (the measure-or-remove decision). See D3. |
| `pub mod heapless_utils` | 399 | 0 / 0 / 0 / 0. Nothing in `src/` outside the file uses it, and no other crate either. | remove: delete `src/heapless_utils.rs`, the `pub mod`, and its two `#[macro_export]` macros (`heapless_string!`, `heapless_vec!`) — **done (step 3)** | It is dead code. `pub(crate)` would trip `dead_code`, and so `clippy -D warnings`. The macros expand to `$crate::heapless_utils::...`, so they cannot outlive the module. |
| `pub mod dashboard` | 402 | 1 / 1 / 0 / 1 | keep | It has a user-facing layout API, an example and README text. |
| `pub mod prelude` | 405 | 36 / 6 / 3 / 13 | keep | Narrowed per section 8. |
| `pub mod error` | 408 | 20 / 15 / 0 / 4 | keep | Narrowed per section 10. |
| `pub mod interaction` (`interaction`) | 412 | 1 / 1 / 0 / 0 | keep | Owned by plan #707 (D4). |
| `pub use embedded_graphics` | 415 | 0 by path | keep | docs/POLICY.md names it as the version-matched way to reach a public dependency. |
| `pub use heapless` | 416 | 0 in `examples/`, `tests/`, `benches/`; `hardware/m5stack-core-basic/src` no longer names `embedded_charts::heapless` (checked with `grep -rn heapless` at `f84237f`; it was `main.rs:38`) | keep | Same as above, and it is needed once row 49 drops `String`/`Vec` from the prelude. |
| `pub use math::{Math, Number}` | 419 | `embedded_charts::Number`: 0 anywhere. `embedded_charts::Math`: 0 in `src/`, `examples/`, `tests/`, `benches/`; 1 in `hardware/m5stack-core-basic/src/switches.rs:51` (plan #709) | keep (narrowed) **for now**: `pub use math::Math;`; remove `Number` — **`Number` removed (step 3)**; `Math` waits for D8 | Both are a second path for `math::Math` / `math::Number` (F1). `Number` has no user. `Math` stays only because the M5Stack firmware imports it from the root and `hardware/` cannot be edited here (section 11, D8). |
| `pub const VERSION` | 422 | 0 | keep | Cheap, conventional and stable. |
| `pub mod config` | 425 | 0 | keep (narrowed): keep `has_std`, `has_floating_point`, `has_fixed_point`, `has_integer_math`, `has_animations`, `math_backend`; remove `system_category` — **done (step 3)** | It is the only way a downstream crate can see which math backend won the feature precedence across its dependency graph, and 0.4.0 documented it (CHANGELOG 0.4.0, "The `config::*` helpers now report the active backend"). `system_category()` returns labels ("minimal", "balanced", ...) that are defined nowhere else. |
| `#[macro_export] data_points!` / `chart_config!` (defined in `src/prelude.rs`) | 576 / 605 | 2 / 0 | keep both at the crate root | Only their prelude re-exports change (rows 52-53). |

## 10. Decisions: `src/error.rs`

"Built in" lists the files outside `error.rs` that construct the item. Files marked * belong to other plans and cannot change here. All four enums that remain get `#[non_exhaustive]`. Inside the crate that changes nothing. In `tests/`, `examples/` and `benches/` (separate crates), any exhaustive `match` needs a `_ =>` arm.

### 10.1 Types

| Item | Line | Decision | Reason |
|---|---|---|---|
| `ErrorContext` (struct: `operation`, `hint`, `numeric_context`; `new`, `with_numeric`) | 82-111 | remove **(done)** | Only `tests/error_comprehensive.rs` reads it, and no code in `src/` reads `ctx.*`. It is 48 of the 56 bytes of `DataError` on x86-64, and it makes `ChartError` and `ChartResult<()>` 56 bytes too, so every fallible call carries that on the stack (`size_of` at `5bf221a`, x86-64, features `integer-math,line`; `LayoutError` and `RenderError` are 1 byte each). On a 32-bit MCU the pointers and `usize` halve, so it is still tens of bytes. Without it, `DataError` is a field-less enum of 1 byte and `ChartError` fits in 2. |
| `ChartError` | 145 | keep, `#[non_exhaustive]`. Variants per 10.2. **(done)** | It is the main error, used by 20 example files, 14 test files and the README. |
| `DataError` | 231 | keep, `#[non_exhaustive]`, unit variants only (no `{ context }`). Variants per 10.3. **(done)** | It appears in public signatures (`DataResult` from `StaticDataSeries::push`, `grid::types::...::add_line`, the `data::*` helpers). |
| `DataErrorKind` | 368 | remove **(done)** | Its doc calls it "for backwards compatibility": it is a copy of `DataError`'s variant names. Its only user is `DataError::simple`, which `From<&str>` and one test call. |
| `AnimationError` (`animations`) | 420 | remove **(done)** | None of its 5 variants is built anywhere in `src/`. Its alias's only user, `StreamingAnimator::update_with_delta` (`src/animation.rs:446`), always returns `Ok(false)`. Removing it also removes the only feature-gated `ChartError` variant (F4). |
| `LayoutError` | 480 | keep, `#[non_exhaustive]`. Variants per 10.4. **(done)** | `ChartLayout` (`src/layout.rs`) returns it. |
| `RenderError` | 530 | keep, `#[non_exhaustive]`. Variants per 10.5. **(done)** | `src/render/base.rs` (`ChartRenderer` and friends) returns it. |

### 10.2 `ChartError` variants

| Variant | Built in | Decision | Reason / replacement |
|---|---|---|---|
| `InsufficientData` | line*, bar*, pie*, scatter*, heatmap*, boxplot*, error_bar*, curve, math/interpolation | keep **(done)** | Widely used. |
| `InvalidRange` | heatmap*, boxplot*, axes/scale, math/interpolation | keep **(done)** | Distinct meaning (min > max). |
| `InvalidData` | boxplot* (11x), axes/scale; matched in 2 examples | keep **(done)** | It overlaps `DataError::InvalidDataPoint`, but boxplot* builds it, so it stays (D4). |
| `MemoryFull` | line*, bar*, pie*, scatter*, heatmap*, boxplot*, error_bar*, curve, stacked, dashboard/{grid,simple,layout}, style/gradient, math/interpolation | keep **(done)** | It overlaps `DataError::BufferFull` (D2), but it is built in 7 files owned by other plans. |
| `RenderingError` | line*, bar*, pie*, scatter*, heatmap*, boxplot*, error_bar*, interaction*, curve, gauge, axes/linear, grid/{mod,traits}, legend/{mod,traits,types} | keep **(done)** | It is the de-facto render error: the drawing code maps every `DrawTarget` error to it with `map_err`. It becomes the only one once `RenderError(..)` goes. |
| `InvalidConfiguration` | line*, bar*, pie*, scatter*, heatmap*, boxplot*, axes/scale, legend/types, style/gradient | keep **(done)** | It is the canonical configuration error. |
| `ConfigurationError` | legend/{builder,traits,types,mod}, axes/builder, dashboard/layout; tests/error_comprehensive | remove; replace with `InvalidConfiguration` **(done)** | Its doc ("more specific configuration error, typically with additional context") describes context it does not carry, so it is a duplicate. None of its builders are in forbidden files. |
| `RenderError(RenderError)` | chart/stacked (3x `RenderError::DrawingFailed`); tests/error_comprehensive | remove; replace with `RenderingError` **(done)** | `From<RenderError> for ChartError` already maps every `RenderError` to `RenderingError`, so this wrapper is a second way to say the same thing. |
| `LayoutError(LayoutError)` | none (only tests/error_comprehensive) | remove **(done)** | Never built. `From<LayoutError>` maps to `InvalidConfiguration`, and that stays. |
| `DataError(DataError)` | animation, chart/stacked, data/{ring_buffer,streaming} (and every `?` through `From<DataError>`) | keep **(done)** | Lossless wrapper, used. |
| `AnimationError(AnimationError)` (`animations`) | none | remove **(done)** | The type is removed (10.1). A variant that exists only with a feature breaks exhaustive matches when features unify (F4). |

### 10.3 `DataError` variants and helpers

| Item | Built in | Decision | Replacement |
|---|---|---|---|
| `SeriesNotFound { context }`, `SERIES_NOT_FOUND` | none | remove **(done)** | - |
| `IndexOutOfBounds { context }`, `INDEX_OUT_OF_BOUNDS`, `index_out_of_bounds()` | none | remove **(done)** | - |
| `ScalingError { context }`, `SCALING_ERROR` | none | remove **(done)** | - |
| `InvalidDataPoint { context }`, `INVALID_DATA_POINT`, `invalid_data_point()` | data/{bounds,streaming}, memory | keep as unit variant `InvalidDataPoint` **(done)** | `DataError::INVALID_DATA_POINT`, `DataError::invalid_data_point(..)` and `DataError::InvalidDataPoint { .. }` all become `DataError::InvalidDataPoint` |
| `BufferFull { context }`, `BUFFER_FULL`, `buffer_full()` | animation, chart/stacked, data/{ring_buffer,series,streaming}, grid/types, memory, style/colors, heapless_utils | keep as unit variant `BufferFull` **(done)** | as above, `DataError::BufferFull` |
| `InsufficientData { context }`, `INSUFFICIENT_DATA`, `insufficient_data()` | data/{aggregation,bounds,series} | keep as unit variant `InsufficientData` **(done)** | as above, `DataError::InsufficientData` |
| `simple(DataErrorKind)` | `From<&str>` only, plus 1 test | remove **(done)** | Write the variant. |
| the six associated consts | (above) | remove **(done)** | Each is now identical to its unit variant. |
| the four constructor fns | (above) | remove **(done)** | They existed to fill `context`. |

### 10.4 `LayoutError` variants

| Variant | Built in | Decision | Reason |
|---|---|---|---|
| `InsufficientSpace` | layout (6x) | keep **(done)** | Used. |
| `InvalidConfiguration` | none | remove **(done)** | Never built, and duplicates `ChartError::InvalidConfiguration`. |
| `PositioningFailed` | none | remove **(done)** | Never built. |

### 10.5 `RenderError` variants

| Variant | Built in | Decision | Reason |
|---|---|---|---|
| `DrawingFailed` | render/base, chart/stacked (inside the wrapper being removed) | keep **(done)** | Used by `render::base`. |
| `TextRenderingFailed` | render/base | keep **(done)** | Used. |
| `ClippingFailed` | none | remove **(done)** | Never built. |
| `ColorConversionFailed` | none | remove **(done)** | Never built. |

### 10.6 Aliases, conversions, trait impls

| Item | Line | Decision | Reason |
|---|---|---|---|
| `ChartResult<T>` | 587 | keep **(done)** | 30 example files. |
| `DataResult<T>` | 590 | keep **(done)** | In public signatures of `data::*`. |
| `AnimationResult<T>` (`animations`) | 594 | remove **(done)** | Its type is removed. `StreamingAnimator::update_with_delta` returns `ChartResult<bool>` instead. |
| `LayoutResult<T>` | 597 | keep **(done)** | `ChartLayout` returns it. |
| `RenderResult<T>` | 600 | keep **(done)** | `render::base` returns it. |
| `impl From<&str> for DataError` | 553 | remove **(done)** | It throws the message away and always yields `InvalidDataPoint`, so any `?` on a `&str` error turns silently into a wrong variant. If the compile in step 1 shows a user, keep it and record it. |
| `impl From<DataError> for ChartError` | 561 | keep **(done)** | Lossless. It is what makes `?` work from data code. |
| `impl From<AnimationError> for ChartError` (`animations`) | 568 | remove **(done)** | Its type is removed. |
| `impl From<LayoutError> for ChartError` | 574 | keep (maps to `InvalidConfiguration`) **(done)** | Behaviour unchanged. Its doc should say it is lossy. |
| `impl From<RenderError> for ChartError` | 580 | keep (maps to `RenderingError`) **(done)** | Same as above. |
| `impl core::error::Error` for `ChartError` / `DataError` / `LayoutError` / `RenderError` (was `std::error::Error` under `std`) | 603-628 | keep. `ChartError::source()` keeps only the `DataError` arm. **(done)** | **Decided: adopt, done (core-error-trait).** The impls are `core::error::Error` and no longer gated on `std`; additive, not breaking (stable since 1.81, MSRV is 1.88). |
| `impl std::error::Error for AnimationError` | 620-622 | remove **(done)** | Its type is removed. |
| `impl Display` for the five enums | 631-742 | keep for the four kept types, drop removed arms and the `AnimationError` impl **(done)** | Messages of kept variants are unchanged, except that `DataError` loses the context text. |
| `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` on all | - | keep **(done)** | `Copy` is cheaper still without `ErrorContext`. |

## 11. Deferred changes

**Status at the tip: none of D1 to D8 is done.** Each row below is still open and keeps its owner; section 13.2 lists them with the current state of the code.

These are changes the decisions imply in files the plan #713 steps must not edit. They are for plans #709, #711 and #707, or for whoever narrows after they land.

| Id | Owner | File(s) | What stays now | Change to make later |
|---|---|---|---|---|
| D1 | #709 | `src/chart/line.rs:403-412` (doctest of `LineChart::set_grid`) | Prelude rows 12-13 keep `LinearGrid`, `GridSpacing`, `GridOrientation`. | Add `use embedded_charts::grid::{GridOrientation, GridSpacing, LinearGrid};` to the doctest, then drop the three names from the prelude. |
| D2 | #709 (+#707) | `src/chart/{line,bar,pie,scatter}.rs` (and heatmap/boxplot/error_bar) | `ChartError::MemoryFull` is built for heapless capacity overflow. | The merge I would make: replace `ChartError::MemoryFull` with `ChartError::DataError(DataError::BufferFull)` (via `From`) and remove `MemoryFull`. Only do it after both plans land, so that every builder changes in one commit. |
| D3 | #711 | `src/platform/`, `src/render/optimized.rs`, `src/render/mod.rs:9,24` (re-exports of `optimized::*`) | `pub mod platform`, `pub mod optimized`, the `render::{DisplayType, EPaperRenderer, OLEDRenderer, OptimizedRenderer, TFTRenderer}` re-exports. Neither is in the prelude today. Neither builds an error variant. `hardware/m5stack-core-basic` imports `platform::{GenericPlatform, PlatformOptimized}`, `platform::esp32::ESP32Platform` and `render::{OptimizedRenderer, TFTRenderer}`. | Following Part 1 F7: if the board measurements show no benefit, `#[doc(hidden)]` both modules and drop the `render::` re-exports (keep `render::optimized::*` as the one path), and change the M5Stack firmware's `render::` import in the same change. `examples/platform_optimized_chart.rs` matches `ChartError::RenderingError`, which stays. |
| D4 | #707 | `src/chart/{heatmap,boxplot,error_bar}.rs`, `src/interaction.rs` and their examples/tests | They build `ChartError::{InsufficientData, InvalidRange, InvalidData, MemoryFull, InvalidConfiguration, RenderingError}`, all kept. Prelude rows 26-29 stay. | (a) Move `interaction::*` out of the prelude (row 29); its 2 example/test users add `use embedded_charts::interaction::*;`. (b) The merge I would make: `ChartError::InvalidData` -> `ChartError::DataError(DataError::InvalidDataPoint)`, since boxplot is its main builder (11x). Then remove `InvalidData`. (c) Builders that report `MemoryFull` follow D2. |
| D5 | #709/#707 | `src/chart/mod.rs` globs `pub use {bar,line,pie,scatter,...}::*` together with `pub mod` of each file | Both paths (`chart::LineChart`, `chart::line::LineChart`) stay. | Part 1 F1/open question 4: pick one path. This needs every chart file to agree on what is `pub`, so it waits until #709 and #707 land. |
| D6 | #709 | `hardware/chart-bench`, `hardware/host-reference`, `hardware/frdm-mcxa153`, `hardware/m5stack-core-basic` (standalone crates outside the workspace; each has `use embedded_charts::prelude::*;`) | Everything they take from the prelude is kept: `LineChart`, `BarChart`, `BarWidth`, `PieChart`, `Point2D`, `StaticDataSeries`, the `Chart` and `ChartBuilder` traits (`.draw(..)`, `.config()`, `.build()`), and from the embedded-graphics names `Point`, `Size` (`chart-bench/src/profile.rs`, `host-reference`, `frdm-mcxa153` use them without their own import). None of them names an error type. | None expected: with the slim prelude of section 8, `chart-bench`, `host-reference` and `frdm-mcxa153` compile unchanged (section 8.3). `m5stack-core-basic` needs the esp toolchain and was not compiled; it has its own `embedded_graphics::prelude::*` and `embedded_charts::heapless::String` imports, and by name it needs nothing more from the prelude. If it fails on a board machine, add the missing import there. After prelude-slim, `host-reference` can write `String` instead of `std::string::String` (line 35): the heapless `String` no longer shadows it. |
| D7 | #709 | `src/chart/{line,bar}.rs` doc comments `Ok::<(), embedded_charts::error::DataError>(())` (`line.rs:129`, `bar.rs:138`) | Still valid: `DataError` stays. | None. They only need to match on `DataError::BufferFull` without `{ .. }` if they ever pattern-match. |
| D8 | #709 | `hardware/m5stack-core-basic/src/switches.rs:51` (`use embedded_charts::Math;`) | `pub use math::Math;` stays at the crate root (section 9). | Change the import to `use embedded_charts::math::Math;`, then remove the root re-export. That leaves `math::Math` as the one path. |
| D9 | none (streaming review) | `src/data/streaming.rs:275` (`ErrorRecovery`), `docs/CHANGELOG.md` | `ErrorRecovery` is a public configuration enum without `#[non_exhaustive]`; the decision is to add it (reason in 13.1). | Add the attribute and one doc sentence, and the CHANGELOG line given in 13.2 D9. Source not changed by this document. | *(done in `74178f1`.)*

## 12. Execution order

The steps run in this order. Each step ends with all the project checks green: `cargo fmt --all -- --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo test` and `cargo test --all-features` (includes doctests); `cargo +1.88.0 check`; `cargo build --no-default-features --features "<each set of the CI no_std matrix in .github/workflows/ci.yml>" --target thumbv6m-none-eabi`; and a `cargo check --no-default-features` per math backend (`floating-point`, `libm-math`, `fixed-point`, `cordic-math`, `integer-math`). After steps 2 and 3, also run the hardware checks of section 8.3 (read-only; they write nothing into `hardware/` when `CARGO_TARGET_DIR` points elsewhere). No step adds an `alloc` use outside the `alloc` feature. Each step adds its entries to `## [Unreleased]` -> `### Breaking changes` in docs/CHANGELOG.md, and changes "Status" in this document to say what has landed.

Before each step, re-run the greps of the step against the integration tip. Files of plans #709/#711/#707 may have changed since `5bf221a`. Anything that now builds a variant scheduled for removal stays, and goes into section 11.

### Step 1: errors-narrow

**Status: done.** Landed as two commits: `refactor!: make error enums non_exhaustive` and `refactor!: remove redundant error variants and types`. Every item of changes 1-8 below was made as written; no variant scheduled for removal was built in a file of another plan, so nothing new went into section 11. Two details the list did not fix: `LayoutError` now has a single variant, so it is a zero-sized type, and `ChartError`/`ChartResult<()>` are 1 byte, not 2 (the compiler packs `DataError` into the niche). `docs/EXAMPLES.md:1018` was changed as planned; its `match` also named variants that never existed (`InvalidData(msg)`, `MemoryError(err)`), so it now uses `InvalidData`, `RenderingError`, `MemoryFull` and a wildcard arm.

Changes:
1. `#[non_exhaustive]` on `ChartError`, `DataError`, `LayoutError`, `RenderError`.
2. Remove `ErrorContext`, `DataErrorKind`, `DataError::simple`, the four `DataError` constructor fns and the six associated consts. Make `DataError` = `{ InvalidDataPoint, BufferFull, InsufficientData }` as unit variants (10.3).
3. Remove `ChartError::{ConfigurationError, RenderError(_), LayoutError(_), AnimationError(_)}`. Replace `ConfigurationError` with `InvalidConfiguration`, and `RenderError(RenderError::DrawingFailed)` with `RenderingError`.
4. Remove `LayoutError::{InvalidConfiguration, PositioningFailed}` and `RenderError::{ClippingFailed, ColorConversionFailed}`.
5. Remove `AnimationError`, `AnimationResult`, `From<AnimationError>`, and its `Error`/`Display` impls. `StreamingAnimator::update_with_delta` returns `ChartResult<bool>`.
6. Remove `impl From<&str> for DataError`.
7. Update `Display`, `std::error::Error::source`, the module docs and examples in `error.rs`, and the doc of the lossy `From<LayoutError>`/`From<RenderError>`.
8. Remove the line `pub use crate::error::{AnimationError, AnimationResult};` from `src/prelude.rs` (row 42; otherwise the build breaks).

Files (none in the forbidden set): `src/error.rs`, `src/prelude.rs` (line 300-301 only), `src/animation.rs`, `src/chart/stacked.rs`, `src/legend/{mod,builder,traits,types}.rs`, `src/axes/builder.rs`, `src/dashboard/layout.rs`, `src/data/{aggregation,bounds,ring_buffer,series,streaming}.rs`, `src/grid/types.rs`, `src/memory.rs`, `src/style/colors.rs`, `src/heapless_utils.rs` (its `DataError::buffer_full` calls; step 3 deletes the file). Tests: `tests/error_comprehensive.rs`, `tests/{data_aggregation,data_bounds,data_series,colors,memory,stacked_chart}_comprehensive.rs`, `tests/ring_buffer_tests.rs`. `docs/EXAMPLES.md:1018` matches `ChartError::RenderError(err)`; change it to `ChartError::RenderingError`. Examples, benches, README.md and `hardware/`: none name a removed item (re-check with `grep -rnE "ErrorContext|DataErrorKind|ConfigurationError|ChartError::(RenderError|LayoutError|AnimationError)|AnimationError|AnimationResult|DataError::|context:" examples benches hardware README.md docs/EXAMPLES.md`). Exhaustive `match`es on the four enums in `tests/` and `examples/` get a `_ =>` arm where the compiler asks for one. Also `docs/CHANGELOG.md` and this file.

### Step 2: prelude-slim

**Status: done.** Landed as `refactor!: narrow the prelude to chart-user essentials`. `src/prelude.rs` went from 38 `pub use` lines (the 53 of section 8.1 minus what `e2d427c` had already removed: rows 1, 6, 9, 11, 14, 32, 37-40, 46, 49-51; and row 42, removed in step 1) to 22, exactly as changes 1-5 below say; `pub mod types`, `constants` and `quick` are gone, and `pub use chart_config;` (row 52) too. No doctest in a file of another plan broke, so nothing went back into the prelude and section 11 gained no entry; rows 12, 13 (D1) and 29 (D4) stay as decided. What needed explicit imports, beyond the 8.3 trial:
- 26 files under `examples/` (incl. `examples/common/mod.rs`), `benches/chart_benchmarks.rs`, `tests/animation_integration_tests.rs`, `tests/no-alloc-link` and `tests/stack-usage-charts` (both standalone crates; `tests/stack-usage` and both board crates in `examples/boards/` build unchanged). Besides the names, files that call `.build()` / `.render()` on a legend builder/renderer now import the `LegendBuilder` / `LegendRenderer` traits (and `Legend` for `.calculate_size()`), and files that drew their own primitives import `embedded_graphics::prelude::*`. The examples write `LegendPosition` where they wrote the alias `LegendPos`.
- The doctests in `src/lib.rs`, `src/prelude.rs`, `src/error.rs`, `src/data/mod.rs`, `src/fluent.rs` and `src/style/mod.rs` (the same 15 as the trial). The `quick::*_colors()` / `quick::*_theme()` calls there became `rgb565_palettes::*_palette()` / `Theme::*()`.
- README.md (3 snippets) and docs/EXAMPLES.md (14 snippets, incl. `constants::*` -> `Margins::all(..)`, `quick::*` -> builder / `Theme` calls). Most of these snippets did not compile before this step either (missing `fn main`, `display`, old API); only the names that left the prelude were fixed.
- `tests/prelude_api.rs` now pins the 22-line prelude, and `src/prelude.rs` has `compile_fail` doctests for every group that left.
- `hardware/` was not edited. `chart-bench`, `host-reference`, `camera-check/render` and `frdm-mcxa153` build unchanged (checked with `CARGO_TARGET_DIR` outside the repository). `m5stack-core-basic` takes nothing from `embedded_charts` directly (only through `chart-bench`).

Changes in `src/prelude.rs`, exactly per section 8:
1. Delete the `pub use` lines of rows 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 14, 18, 20, 31, 32, 35, 36, 37, 38, 39, 40, 42 (gone in step 1), 43, 44, 45, 46, 47, 49, 50, 51, 52.
2. Narrow rows 2, 12, 13, 30, 33, 41 and 48 to the names listed. Row 48 becomes `pub use embedded_graphics::{draw_target::DrawTarget, geometry::{Point, Size}, pixelcolor::{BinaryColor, PixelColor, Rgb565, RgbColor, WebColors}, primitives::{Circle, Line, Rectangle}, Drawable};`.
3. Delete `pub mod types`, `pub mod constants`, `pub mod quick` (8.2).
4. Keep unchanged: rows 15, 16, 17, 19, 21-29, 34, 53.
5. Update the prelude module docs (lines 1-125) so they list what remains.

Then add explicit imports wherever the build breaks. Section 8.3 lists what broke in the trial: 32 files under `examples/` (incl. `examples/common/`), `tests/` and `benches/`, and the doctests in `src/lib.rs`, `src/error.rs`, `src/prelude.rs`, `src/data/mod.rs`, `src/fluent.rs` and `src/style/mod.rs`. Also check the board crates `examples/boards/{stm32f4-ssd1306,rp2040-st7789}` (CI builds them separately), README.md and docs/EXAMPLES.md. Use module paths (`embedded_charts::legend::{...}`, `embedded_charts::animation::*`, `heapless::Vec`). Do not edit `src/chart/{line,bar,pie,scatter,heatmap,boxplot,error_bar}.rs`, `src/interaction.rs` or `hardware/`. If one of their doctests fails, put the name back and add it to section 11. Run `cargo test --doc --all-features` and `cargo test --doc` to catch these.

### Step 3: lib-internals

**Status: done.** Landed as `refactor!: hide internal helper modules from the public api`. Changes 1-5 below were made as written. Re-running the greps on the tip found no user of `heapless_utils`, its macros, `embedded_charts::Number` or `config::system_category` in `src/`, `examples/`, `tests/`, `benches/`, `hardware/`, README.md or `docs/`, so no test or example changed and section 11 gained no entry. `tests/memory_comprehensive.rs` still compiles against the hidden path and was kept unchanged. Beyond the list: the `memory` line left the module list in the `src/lib.rs` docs; in the `src/prelude.rs` docs the "Not in the prelude" table dropped the `heapless_utils` and `memory` rows (a `MemoryStats` row points to `data::streaming`), the `Number` mention at the crate root, and the passing `memory::{ChartMemoryManager, LabelStorage}` doctest (its `compile_fail` pin stays). `docs/EXAMPLES.md:1002` still imports `embedded_charts::memory::ChartMemoryManager`; it compiles, but shows a hidden module (left for api-verify or a docs pass).

Changes, per section 9:
1. Delete `src/heapless_utils.rs` and `pub mod heapless_utils;` (with `heapless_string!`/`heapless_vec!`).
2. `#[doc(hidden)]` on `pub mod memory;`, and add `pub use crate::memory::MemoryStats;` to `src/data/streaming.rs`.
3. Change `pub use math::{Math, Number};` in `src/lib.rs` to `pub use math::Math;` (D8 keeps `Math`). Fix any `crate::Number` path in `src/` (none at `5bf221a`).
4. Remove `config::system_category()`.
5. Leave `pub mod platform`, `pub mod interaction`, `pub use embedded_graphics`, `pub use heapless`, `VERSION` and the other `config` fns unchanged.

Files: `src/lib.rs`, `src/heapless_utils.rs` (deleted), `src/data/streaming.rs`, `tests/memory_comprehensive.rs` (only if `#[doc(hidden)]` needs a change there; it should not), `docs/CHANGELOG.md`, this file.

### Step 4: api-verify (read-only)

**Status: done.** It found no removed item without a row in sections 8 to 10, and no row that says remove or hide that is still public (except the deferred ones of section 11). The one handoff it left is this document's refresh.

Regenerate both listings with the commands in section 7 and diff them against the `.body` files generated at the snapshot commit. Every removed line must map to a row in sections 8-10 that says remove/hide. Every added line must be one of: `#[non_exhaustive]` attributes, `data::streaming::MemoryStats`, or the explicit embedded-graphics names of row 48 (they replace the single `<<embedded_graphics::prelude::*>>` line). Check that every breaking item is in docs/CHANGELOG.md, and re-run the project checks.

## 13. Outcome at the integration tip

Everything here was re-checked at `a95f67f` with `grep` over `src/`, `tests/`, `examples/`, `benches/` and `hardware/`, and with `cargo build` (host, all features; `thumbv6m-none-eabi`).

### 13.1 Per-item outcome

**Error types (`src/error.rs`).** Every type this review names:

| Type | Outcome | Done? |
|---|---|---|
| `ChartError` | kept, `#[non_exhaustive]`; 7 variants: `InsufficientData`, `InvalidRange`, `InvalidData`, `MemoryFull`, `RenderingError`, `InvalidConfiguration`, `DataError(DataError)`. Removed: `ConfigurationError` (use `InvalidConfiguration`), `RenderError(_)` (use `RenderingError`), `LayoutError(_)`, `AnimationError(_)`. | done |
| `DataError` | kept, `#[non_exhaustive]`, unit variants `InvalidDataPoint`, `BufferFull`, `InsufficientData`. Removed: `SeriesNotFound`, `IndexOutOfBounds`, `ScalingError`, the `{ context }` fields, the six associated constants, `simple`, the four constructor functions, `impl From<&str>`. | done |
| `DataErrorKind` | removed (copy of `DataError`'s variant names; only user was `DataError::simple`). | done |
| `ErrorContext` | removed (it made `DataError` 56 bytes; nothing in `src/` read it). | done |
| `AnimationError` | removed with `AnimationResult`, `From<AnimationError>` and `ChartError::AnimationError`; `StreamingAnimator::update_with_delta` returns `ChartResult<bool>`. | done |
| `LayoutError` | kept, `#[non_exhaustive]`; one variant `InsufficientSpace`. Removed `InvalidConfiguration`, `PositioningFailed` (never built). | done |
| `RenderError` | kept, `#[non_exhaustive]`; `DrawingFailed`, `TextRenderingFailed`. Removed `ClippingFailed`, `ColorConversionFailed` (never built). | done |
| `ChartResult`, `DataResult`, `LayoutResult`, `RenderResult` | kept. `AnimationResult` removed. | done |
| `From<DataError>`, `From<LayoutError>`, `From<RenderError>` for `ChartError` | kept; the last two are lossy (documented). | done |
| `ErrorRecovery` (`data::streaming`) | **Decision: keep, and make `#[non_exhaustive]`.** It is a public enum defined at `src/data/streaming.rs:275`, the type of the public field `PipelineConfig::error_recovery`, and a callable `match` target; POLICY.md asks for the attribute on public configuration enums so a strategy can be added without a breaking release. Its field is never read (3.9), so a strategy is likely to be added or removed before it does anything. Not hidden or removed: that would remove `PipelineConfig::error_recovery` too (streaming review, out of scope). Not yet applied at `f84237f` (see D9). | decided, source change open (D9) |
| `ChartError::MemoryFull`, `ChartError::InvalidData` | kept because files of plans #709 and #707 build them. | deferred (D2, D4) |

**Prelude (`src/prelude.rs`, 22 `pub use` lines).**

| Decision | Outcome | Done? |
|---|---|---|
| remove the rows of 8.1 marked remove (legend, axes, grid, streaming, render, memory, animation, time, layout, fluent, `heapless`, `heapless_utils`, `Math`/`Number`, `AnimationError`, extra embedded-graphics names, `chart_config`) | removed; each is reachable by its module path (CHANGELOG lists where). | done |
| `prelude::types`, `constants`, `quick` | removed. | done |
| keep: `Chart`, `ChartBuilder`, `ChartConfig`, `Margins`; the chart types, builders and styles; `Point2D`, `StaticDataSeries` and the other `data` names; style types and `Theme`; `ChartError`, `ChartResult`; `DrawTarget`, `Point`, `Size`, `BinaryColor`, `Rgb565` and a few other embedded-graphics names; `data_points!` | kept. | done |
| `GridSpacing`, `LinearGrid`, `GridOrientation` | kept for now. | deferred (D1, #709) |
| heatmap, box plot, error bars | kept (they are chart types). | done, no change |
| `interaction::*` | kept for now. | deferred (D4, #707) |

**Crate root (`src/lib.rs`).**

| Item | Outcome | Done? |
|---|---|---|
| `heapless_utils`, `heapless_string!`, `heapless_vec!` | removed | done |
| `embedded_charts::Number` | removed (`embedded_charts::math::Number`) | done |
| `config::system_category` | removed | done |
| `pub mod memory` | `#[doc(hidden)]`; `data::streaming::MemoryStats` gives the returned type a documented path | done |
| `pub use math::Math` | kept; second path to `math::Math` | deferred (D8) |
| `pub mod platform`, `render::optimized` and its `render::` re-exports | kept public | deferred (D3, #711) |
| `pub mod interaction`, `chart::*` glob re-exports | kept | deferred (D4, D5) |
| `math`, `chart`, `data`, `fluent`, `layout`, `render`, `style`, `grid`, `animation`, `time`, `axes`, `legend`, `dashboard`, `prelude`, `error`, `embedded_graphics`, `heapless`, `VERSION`, `config` (other fns) | kept | done, no change |

### 13.2 Open follow-ups

These are recorded here and in section 11. None is done by this plan; each waits on a plan that owns the files.

- **D8 (`hardware/`).** `hardware/m5stack-core-basic` imports `use embedded_charts::Math;` (`hardware/m5stack-core-basic/src/switches.rs:51`; section 11 now gives the same place). Change it to `use embedded_charts::math::Math;`, then remove `pub use math::Math;` from `src/lib.rs`. `hardware/` is outside this plan's scope.
- **D3 (plan #711).** Decide `src/platform` and `src/render/optimized.rs` (with the `render::` re-exports): hide or remove them if the board measurements show no benefit, and change the M5Stack firmware imports to match. The same decision clears the dead-code warnings that `cargo build --no-default-features --features integer-math,line --target thumbv6m-none-eabi` prints for `src/platform/arm.rs` (`clz`, `qadd`, `qsub` and others are never used); they are not seen on the host.
- **D1, D2 (plan #709) and D4 (plan #707).** D1: add the grid import to the `LineChart::set_grid` doctest in `src/chart/line.rs`, then drop `GridSpacing`, `LinearGrid` and `GridOrientation` from the prelude. D2: replace `ChartError::MemoryFull` with `ChartError::DataError(DataError::BufferFull)` once every chart builder can change in one commit. D4: move `interaction::*` out of the prelude and fold `ChartError::InvalidData` into `DataError::InvalidDataPoint`; both wait for the heatmap, box-plot, error-bars and interaction modules to land.
- **D5, D6, D7** are unchanged: D5 (one path per chart type) waits for #709 and #707; D6 and D7 need no change.
- **D9 (`ErrorRecovery`): done in `74178f1`.** `#[non_exhaustive]`, doc comment says the pipeline does not act on it, out of the prelude; the CHANGELOG line is under `[Unreleased]` / `### Breaking changes`. Kept `PipelineConfig::error_recovery`; implementing or removing it is open (4.4).
- `impl core::error::Error` replaced the `std`-gated impl (10.6, done).

### 13.3 CHANGELOG

Every item marked done above appears under `[Unreleased]` / `### Breaking changes` in CHANGELOG.md: the prelude removals and their new paths, the `heapless` re-export removal, `prelude::types/constants/quick`, the four `#[non_exhaustive]` enums, `ErrorContext` and `DataErrorKind`, the removed `DataError` variants, constants, constructors and `From<&str>`, `ChartError::ConfigurationError`, `RenderError(_)`, `LayoutError(_)` and `AnimationError(_)`, `AnimationError`/`AnimationResult`, the unused `LayoutError` and `RenderError` variants, `heapless_utils` with its macros, hidden `memory`, `embedded_charts::Number` and `config::system_category`.

## 14. Semver check against 0.4.0 (2026-12-15)

Tool: `cargo-semver-checks 0.52.0`. Baseline: `embedded-charts 0.4.0` from crates.io. Covers commit `038dd9e` (main). Plan #464 was still narrowing the API when this ran; changes it lands after `038dd9e` are not covered, so rerun the check on the release commit.

Commands (the current crate reports as 0.4.0, so the tool says "no change; assume minor"; the lint results are what matter):

```
cargo semver-checks check-release --baseline-version 0.4.0
cargo semver-checks check-release --baseline-version 0.4.0 --all-features
```

Both runs gave the same result: 208 checks, 193 pass, 15 fail, 0 warn, 71 skip. The summary was "semver requires new major version: 15 major and 0 minor checks failed". The two runs report the same items, so no breaking change is visible only with a non-default feature. Items that need `animations` (streaming, animator and animated-chart types) are in the default set already.

Failed lints. "In CHANGELOG" is checked against Unreleased / Breaking changes at `038dd9e`. "yes" means the item, or its group, is named there.

| Lint | Item or path (count) | Feature set | In CHANGELOG |
|---|---|---|---|
| `struct_missing` (~100) | Prelude re-exports that left the prelude (legend, axis, grid, streaming, animator, time, layout, renderer, memory types), plus `error::ErrorContext`, `heapless_utils::{HeaplessConfig, HeaplessPool, CircularBuffer, CircularBufferIter}`. All of the prelude ones still exist at their module path. | default = all | yes |
| `enum_missing` (27) | `prelude::{LegendAlignment, LegendMarkerShape, LegendPos, LegendOrientation, LegendEntryType, LineJoin, LineCap, FillPattern, SymbolShape, ChartPreset, GridType, GridContainer, ChartType, SourceState, SyncMode, MemoryStrategy, MonitoringLevel, ErrorRecovery, AxisPosition, AxisOrientation, EasingFunction, DataError, LayoutError, RenderError}`, `error::DataErrorKind`, `error::AnimationError`, `prelude::AnimationError` | default = all | yes |
| `trait_missing` (22) | `prelude::{Legend, LegendBuilder, LegendRenderer, LegendEntry, LegendChart, IncrementalChart, StylableChart, AxisChart, AnimatedChart, StreamingChart, Axis, AxisValue, AxisRenderer, TickGenerator, Grid, GridRenderer, GridConfiguration, TickAlignedGrid, TimeProvider, Interpolatable, ColorInterpolation, NumericConversion}` | default = all | yes |
| `trait_removed_supertrait` (3) | `AutoLegend: Legend`, `InteractiveLegend: Legend`, `TickAlignedGrid: Grid`. Only the supertrait's path `prelude::Legend` / `prelude::Grid` is gone; the traits are now `legend::Legend` and `grid::Grid`. | default = all | yes (as the prelude removal) |
| `function_missing` (~70) | `prelude::quick::*`, `prelude::fluent_quick::*`, `prelude::presets::*`, `prelude::rgb565_palettes::*`, `prelude::{string,vec}::*`, `heapless_utils::{string,vec}::*`, `prelude::{calculate_bounds, calculate_multi_series_bounds, calculate_nice_range, calculate_nice_ranges_from_bounds, calculate_nice_ranges_separate_config}`, `config::system_category` | default = all | yes |
| `module_missing` (21) | `prelude::{quick, fluent_quick, presets, rgb565_palettes, types, constants, sizes (+ small, medium, large, ultra), string, vec}`, `heapless_utils` (+ `sizes`, `string`, `vec`) | default = all | yes |
| `declarative_macro_missing` (3) | `chart_config!` (path `prelude`; now `embedded_charts::chart_config!`), `heapless_string!`, `heapless_vec!` | default = all | yes |
| `pub_module_level_const_missing` (5) | `prelude::{DEFAULT_MARGINS, MINIMAL_MARGINS, DEFAULT_GRID_SPACING, FINE_GRID_SPACING, COARSE_GRID_SPACING}` | default = all | yes (`prelude::constants` removed) |
| `enum_variant_missing` (11) | `ChartError::{ConfigurationError, RenderError, LayoutError, AnimationError}`, `DataError::{SeriesNotFound, IndexOutOfBounds, ScalingError}`, `LayoutError::{InvalidConfiguration, PositioningFailed}`, `RenderError::{ClippingFailed, ColorConversionFailed}` | default = all | yes |
| `enum_struct_variant_changed_kind` (3) | `DataError::{InvalidDataPoint, BufferFull, InsufficientData}` are unit variants now | default = all | yes |
| `enum_marked_non_exhaustive` (5) | `ChartError`, `DataError`, `LayoutError`, `RenderError`, `data::streaming::ErrorRecovery` | default = all | yes |
| `inherent_associated_pub_const_missing` (6) | `DataError::{SERIES_NOT_FOUND, INDEX_OUT_OF_BOUNDS, INVALID_DATA_POINT, SCALING_ERROR, BUFFER_FULL, INSUFFICIENT_DATA}` | default = all | yes |
| `inherent_method_missing` (5) | `DataError::{simple, buffer_full, insufficient_data, index_out_of_bounds, invalid_data_point}` | default = all | yes |
| `struct_now_doc_hidden` (10) | `memory::{ChartMemoryManager, FixedCapacityCollections, LabelStorage, ManagedSlidingWindow, MemoryStats}`, `memory::pool::{AllocationHandle, MemoryPool, MemoryPoolManager, MemoryUsage, PoolStats}` | default = all | yes (`memory` is `#[doc(hidden)]`; `memory::pool::*` named) |
| `enum_now_doc_hidden` (1) | `memory::pool::PoolSize` | default = all | yes (as `memory::pool::*`) |

Result: no row is "to add". Every reported item is in the CHANGELOG, individually or as part of a named group (`prelude::quick`, `presets`, `heapless_utils`, `memory::pool::*`).

Changes the CHANGELOG lists that the tool does not report (no lint covers them, or the item stayed `pub` at its path): `embedded_charts::Number` removed from the crate root (it is reported only through the prelude path), `StaticDataSeries::iter()` return type change, `From<&str> for DataError` removed, `StreamingAnimator::update_with_delta` return type, `prelude::types::{StandardMemoryManager, StandardLabelStorage}`, the prelude no longer re-exporting `heapless::{String, Vec}` and the `embedded_graphics::prelude::*` glob.

Lints that passed: 193 (for example no removed struct fields, no changed function signatures or trait items outside those listed). 71 were skipped by the tool (lints that do not apply to this crate's items, or need a rustdoc JSON feature not present in the baseline). The tool gives no information about behaviour changes (the CHANGELOG "Changed" and "Fixed" sections), the MSRV, feature removals or the `no_std` attribute change; the last two are in the CHANGELOG under "Changed".
