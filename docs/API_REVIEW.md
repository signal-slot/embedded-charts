# Public API review for v1.0.0

ROADMAP.md v1.0.0 asks to "review and narrow the public API (prelude, error types)". This document is the review: an inventory of the prelude, the crate root and the error types, who uses each item, and the keep / hide / remove decision for each with the reason. The rules it applies are in [POLICY.md](POLICY.md#public-api-policy). Every breaking change it records as done is listed under `[Unreleased]` / `### Breaking changes` in [CHANGELOG.md](CHANGELOG.md).

**Inventory tool:** `public-api` 0.53.0, the library behind `cargo-public-api` 0.53.0, reading nightly rustdoc JSON (format version 61); see section 7 for the wrapper and the commands.

**How to read this file.** It has two parts, written at different times:

- **Part 1 (sections 1 to 6)** is the inventory and the first proposal, written against commits `0ba9011` to `2d06214`. Its inventories, usage counts and "still open" tags describe the code *before* the narrowing steps below. They are kept as the record of what was measured. **Where Part 1 and the status below differ, the status below and Part 2 are current.**
- **Part 2 (sections 7 to 12)** is the decision table the narrowing steps followed. Each row carries its outcome. Section 13 gives the current result per type and the open follow-ups.

**Status at `cf901a7` (current `main` HEAD when sections 1.1, 2 and 3 were refreshed). The tip contains the narrowing commits `18436f7`, `26a53f5`, `b48a896` and `5fbf8c3`. Sections 1.1, 1.2, 1.3, 2 and 3 were re-read against `src/prelude.rs`, `src/lib.rs` and `src/error.rs` at that commit. Plans #713 and #715 are changing `src/error.rs`: section 3 must be revisited once they land.**

- [x] **Inventory (api-inventory): done.** Sections 1 to 3 and 7 to 10.
- [x] **Errors (errors-narrow): done.** `ChartError`, `DataError`, `LayoutError` and `RenderError` are `#[non_exhaustive]`. `ErrorContext`, `DataErrorKind` and `AnimationError` (with `AnimationResult`) are removed; redundant variants are removed or merged (section 13.1). Commits `18436f7` and `26a53f5`.
- [x] **Prelude (prelude-slim): done.** `src/prelude.rs` has 22 `pub use` lines (it had 53 in the section 8.1 baseline and 262 top-level names at `0ba9011`). `prelude::types`, `prelude::constants` and `prelude::quick` are gone. Pinned by `tests/prelude_api.rs`. Commit `b48a896`. `interaction::*` left for D4a, which is now done (`1256290`); the 17 `pub use` names of heatmap, box plot and error bars stay.
- [x] **Crate-root internals (lib-internals): done.** `heapless_utils` (with `heapless_string!` and `heapless_vec!`), `embedded_charts::Number` and `config::system_category` are removed; `memory` is `#[doc(hidden)]`. Commit `5fbf8c3`.
- [x] **Verify (api-verify): done.** Listings regenerated and diffed against the baseline; project checks green.
- [x] **Deferred items owned by other plans: D1, D4(a), D5 and D8 are done** on the tip, after plans #707 and #709 closed: D1 `5656b60` (grid types out of the prelude), D4(a) `1256290` (`interaction::*` out of the prelude, the specialised chart names kept name by name), D5 `cd7c8c3` (one public path per chart type, `chart::<Name>`), D8 `aaf6942` (`embedded_charts::Math` removed, `math::Math` the only path; the M5Stack firmware import changed). The crate docs follow D8 (`543f193`). Section 13.2 lists them with commits.
- [ ] **Still open before 1.0.0: D2/B7** (merge `ChartError::MemoryFull` and `ChartError::InvalidData` into the `DataError` variants, with D4(b) and D4(c)), **which waits for plan #500**, and **D3** (`src/platform` and `src/render/optimized.rs`, which waits for the v0.5.0 board measurements). See section 13.2.
- [x] **`ErrorRecovery` (D9): done on the tip.** `data::streaming::ErrorRecovery` is `#[non_exhaustive]` (`src/data/streaming.rs:277`). **Also done:** the move to `core::error::Error` (10.6), and the `chart::*` duplicate-path question (D5, `cd7c8c3`): the one path is `embedded_charts::chart::<Name>`.

**Snapshot of the inventories.** Sections 1.1, 1.2, 1.3, 2 and 3 list the *current* `src/prelude.rs`, `src/lib.rs` and `src/error.rs` (`cf901a7`); the removed names are in 1.6, 8.1 and 13.1. The rest of Part 1 (1.5 and sections 4 to 6) is the record of the state at `0ba9011` to `2d06214`. The usage counts were taken at `32d879d` and `5bf221a` and not re-run.

**Summary of the outcome.**

- Prelude: 262 top-level names, a glob of `embedded_graphics::prelude` and 40 names in three submodules at `0ba9011`. `e2d427c` moved 95 names out; `b48a896` removed the rest of what Part 2 section 8 lists. What remains is the chart traits, the chart types with builders and styles, `Point2D`/`StaticDataSeries` and friends, the style and theme types, `ChartError`/`ChartResult`, a short list of embedded-graphics names and the `data_points!` macro. Everything removed stays reachable by its module path.
- `#[non_exhaustive]` pass: besides the error enums and `ErrorRecovery`, the config structs and enums of `axes`, `data` (aggregation, ring buffer, streaming), `legend`, `memory`, `style`, `math::interpolation`, `grid`, `animation`, `fluent`, `layout` and `dashboard` are marked, with constructors and `with_*` methods (13.4). `time`, the math backends and the core data types stay exhaustive (13.5).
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

This section lists exactly what `src/prelude.rs` exports on the tip (checked against the file at `cf901a7`): 22 `pub use` lines (the `pub use data_points;` line is the macro), 102 names plus the `data_points!` macro, in the groups below. "From" is the module the name is re-exported from, relative to the crate root; `cfg` is the Cargo feature that gates the `pub use` line. The prelude has no glob re-export, no inline `pub mod` and no re-export of `heapless`. "Proposal" is explained in section 4. The usage counts are from `32d879d` and were not re-run; names that were already counted keep their numbers. The record of what the prelude held before the narrowing is 1.6 and section 8.1.

### 1.1 Top-level re-exports

#### Core traits

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `Chart` | `chart::traits` | – | 6 | · | 18 | · | 3 | · | · | · | 15 | keep |
| `ChartBuilder` | `chart::traits` | – | 6 | · | 10 | · | 4 | · | · | · | · | keep |
| `ChartConfig` | `chart::traits` | – | 16 | · | 16 | · | 7 | · | · | · | 3 | keep |
| `Margins` | `chart::traits` | – | 13 | · | 8 | · | 1 | · | · | · | 6 | keep |

#### Grid types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `GridOrientation` | `grid::traits` | – | · | · | 3 | · | · | · | · | · | 1 | kept by `e2d427c`; move out, DEFERRED (#709) |
| `GridSpacing` | `grid` | – | 1 | · | 3 | · | · | · | · | · | 2 | keep |
| `LinearGrid` | `grid` | – | · | · | 3 | · | · | · | · | · | 2 | keep |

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
| `BarChart` | `chart` | `bar` | 4 | 2 | 6 | 1 | 4 | 1 | 1 | 2 | 6 | keep |
| `BarChartBuilder` | `chart` | `bar` | · | · | · | · | · | · | · | · | · | keep |
| `BarChartStyle` | `chart` | `bar` | · | · | 1 | · | · | · | · | · | 1 | keep |
| `BarOrientation` | `chart` | `bar` | · | · | 2 | · | 1 | · | · | · | 4 | keep |
| `BarWidth` | `chart` | `bar` | 3 | · | 5 | 1 | 4 | 1 | 1 | 2 | 5 | keep |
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
| `GaugeTickStyle` | `chart` (`TickStyle as GaugeTickStyle`) | `gauge` | · | · | · | · | · | · | · | · | · | keep |
| `ValueDisplayStyle` | `chart` | `gauge` | · | · | · | · | · | · | · | · | 1 | keep |
| `ValueRange` | `chart` | `gauge` | · | · | · | · | · | · | · | · | 1 | keep |
| `AnimatedStackedBarChart` | `chart` | `stacked-charts` | 2 | · | 1 | · | · | · | · | · | 1 | keep |
| `AnimatedStackedBarChartBuilder` | `chart` | `stacked-charts` | · | · | · | · | · | · | · | · | · | keep |
| `AnimatedStackedLineChart` | `chart` | `stacked-charts` | 1 | · | 1 | · | · | · | · | · | · | keep |
| `AnimatedStackedLineChartBuilder` | `chart` | `stacked-charts` | · | · | · | · | · | · | · | · | · | keep |
| `StackedBarWidth` | `chart` | `stacked-charts` | 1 | · | 1 | · | · | · | · | · | 1 | keep |
| `StackedData` | `chart` | `stacked-charts` | 2 | · | 1 | · | · | · | · | · | 2 | keep |
| `ColorRamp` | `chart` | `heatmap` | 1 | · | · | 1 | · | · | · | · | 4 | keep (D4, done) |
| `HeatmapChart` | `chart` | `heatmap` | 1 | · | · | 1 | · | · | · | · | 4 | keep (D4, done) |
| `HeatmapChartBuilder` | `chart` | `heatmap` | · | · | · | · | · | · | · | · | · | keep (D4, done) |
| `HeatmapData` | `chart` | `heatmap` | 1 | · | · | 1 | · | · | · | · | 4 | keep (D4, done) |
| `HeatmapStyle` | `chart` | `heatmap` | · | · | · | · | · | · | · | · | · | keep (D4, done) |
| `BoxPlotChart` | `chart` | `box-plot` | 1 | · | · | 1 | · | · | · | · | 3 | keep (D4, done) |
| `BoxPlotChartBuilder` | `chart` | `box-plot` | · | · | · | · | · | · | · | · | · | keep (D4, done) |
| `BoxPlotData` | `chart` | `box-plot` | 1 | · | · | 1 | · | · | · | · | 3 | keep (D4, done) |
| `BoxPlotStats` | `chart` | `box-plot` | 1 | · | · | 1 | · | · | · | · | 2 | keep (D4, done) |
| `BoxPlotStyle` | `chart` | `box-plot` | · | · | · | · | · | · | · | · | · | keep (D4, done) |
| `BoxWidth` | `chart` | `box-plot` | · | · | · | · | · | · | · | · | · | keep (D4, done) |
| `ErrorBarData` | `chart` | `error-bars` | 1 | · | · | 1 | · | · | · | · | 3 | keep (D4, done) |
| `ErrorBarRenderer` | `chart` | `error-bars` | 1 | · | · | 1 | · | · | · | · | 3 | keep (D4, done) |
| `ErrorBarRendererBuilder` | `chart` | `error-bars` | · | · | · | · | · | · | · | · | · | keep (D4, done) |
| `ErrorBarStyle` | `chart` | `error-bars` | · | · | · | · | · | · | · | · | · | keep (D4, done) |
| `ErrorPoint` | `chart` | `error-bars` | 1 | · | · | 1 | · | · | · | · | 2 | keep (D4, done) |
| `ErrorValue` | `chart` | `error-bars` | 1 | · | · | 1 | · | · | · | · | 1 | keep (D4, done) |
| `draw_highlight` | `interaction` | `interaction` | 1 | · | · | 1 | · | · | · | · | 2 | removed from the prelude (D4a, done); use `embedded_charts::interaction` |
| `find_nearest_point` | `interaction` | `interaction` | 1 | · | · | 1 | · | · | · | · | 3 | removed from the prelude (D4a, done); use `embedded_charts::interaction` |
| `DataViewport` | `interaction` | `interaction` | 1 | · | · | 1 | · | · | · | · | 3 | removed from the prelude (D4a, done); use `embedded_charts::interaction` |
| `HighlightStyle` | `interaction` | `interaction` | 1 | · | · | 1 | · | · | · | · | · | removed from the prelude (D4a, done); use `embedded_charts::interaction` |
| `HitResult` | `interaction` | `interaction` | 1 | · | · | · | · | · | · | · | · | removed from the prelude (D4a, done); use `embedded_charts::interaction` |

#### Data types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `DataBounds` | `data` | – | 3 | · | 1 | · | 2 | · | · | · | · | keep |
| `DataPoint` | `data` | – | 1 | · | 3 | · | 1 | · | · | · | · | keep |
| `DataSeries` | `data` | – | 2 | · | 8 | · | 1 | · | · | · | 3 | keep |
| `MultiSeries` | `data` | – | · | · | 1 | · | 1 | · | · | · | 6 | keep |
| `Point2D` | `data` | – | 34 | 2 | 29 | 2 | 8 | 1 | 1 | 2 | 14 | keep |
| `StaticDataSeries` | `data` | – | 34 | 2 | 24 | 2 | 7 | 1 | 1 | 2 | 13 | keep |

#### Style types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `BorderStyle` | `style` | – | 1 | · | 5 | · | · | · | · | · | 2 | keep |
| `ColorPalette` | `style` | – | · | · | 1 | · | · | · | · | · | 2 | keep |
| `FillStyle` | `style` | – | 2 | · | 4 | · | · | · | · | · | 1 | keep |
| `LinePattern` | `style` | – | · | · | 4 | · | · | · | · | · | 1 | keep |
| `LineStyle` | `style` | – | 1 | · | 7 | · | · | · | · | · | 2 | keep |
| `StrokeStyle` | `style` | – | · | · | 2 | · | · | · | · | · | · | keep |

#### Theme types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `Theme` | `style::themes` | – | 1 | · | · | · | · | · | · | · | 3 | keep |

#### Error types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `ChartError` | `error` | – | 20 | · | 14 | · | · | · | · | · | 15 | keep |
| `ChartResult` | `error` | – | 30 | · | 9 | · | · | · | · | · | 3 | keep |

#### embedded-graphics

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `DrawTarget` | `embedded_graphics::draw_target` | – | 8 | · | 11 | 2 | 1 | 1 | 1 | 5 | 4 | keep |
| `Point` | `embedded_graphics::geometry` | – | 27 | 2 | 33 | 2 | 7 | 1 | 1 | 4 | 11 | keep |
| `Size` | `embedded_graphics::geometry` | – | 28 | 2 | 32 | 2 | 6 | 1 | 1 | 4 | 16 | keep |
| `BinaryColor` | `embedded_graphics::pixelcolor` | – | 1 | 1 | 10 | 2 | 5 | 1 | · | 5 | 2 | keep |
| `PixelColor` | `embedded_graphics::pixelcolor` | – | 1 | · | 6 | · | 3 | · | · | 3 | 2 | keep |
| `Rgb565` | `embedded_graphics::pixelcolor` | – | 41 | 1 | 32 | · | 8 | · | 1 | 6 | 16 | keep |
| `RgbColor` | `embedded_graphics::pixelcolor` | – | · | · | 12 | · | · | · | · | 2 | · | keep |
| `WebColors` | `embedded_graphics::pixelcolor` | – | · | · | · | · | · | · | · | 1 | · | keep |
| `Circle` | `embedded_graphics::primitives` | – | 12 | · | 8 | · | 3 | · | · | · | 7 | keep |
| `Line` | `embedded_graphics::primitives` | – | 5 | · | 2 | · | 1 | · | 1 | 5 | 18 | keep |
| `Rectangle` | `embedded_graphics::primitives` | – | 30 | 2 | 32 | 2 | 6 | 1 | 1 | 5 | 10 | keep |
| `Drawable` | `embedded_graphics` | – | 2 | · | · | · | · | · | · | · | · | keep |

#### Macros

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `data_points!` | crate root (`#[macro_export]`) | – | · | · | 1 | · | · | · | · | · | 7 | keep |
| `chart_config!` | defined in `src/prelude.rs` (`#[macro_export]`), crate root only; no `pub use` in the prelude | – | · | · | · | · | · | · | · | · | 4 | keep at the crate root |

### 1.2 `embedded_graphics::prelude::*`

On the tip `src/prelude.rs` has **no** glob of `embedded_graphics::prelude`. The embedded-graphics names it exports are the twelve rows of the "embedded-graphics" table in 1.1 (`DrawTarget`, `Point`, `Size`, `BinaryColor`, `PixelColor`, `Rgb565`, `RgbColor`, `WebColors`, `Circle`, `Line`, `Rectangle`, `Drawable`). Every other name that the glob used to bring in (`Dimensions`, `OriginDimensions`, `Pixel`, `Primitive`, `Transform`, `Gray8`, `RawData` and so on) is reached by its `embedded_graphics::…` path or by `use embedded_charts::embedded_graphics::prelude::*;`. The per-name usage counts of the old glob table are not kept in this file.

### 1.3 Submodules `types`, `constants`, `quick`

`src/prelude.rs` no longer defines a public submodule: `prelude::types`, `prelude::constants` and `prelude::quick` were removed by `b48a896` (section 8.2 has the per-name decisions and 13.1 the outcome). The tables that listed them are not kept; the proposal that moved their names is in section 4.1.

### 1.4 Macros

`data_points!` and `chart_config!` are defined in `src/prelude.rs` (`:488` and `:517`) with `#[macro_export]`, so both live at the crate root (`embedded_charts::data_points!`). Only `data_points!` is also re-exported from the prelude (`pub use data_points;`, `:544`); `chart_config!` is not (1.6). Their rows are in the "Macros" table of 1.1. `data_points!` unwraps on a full series (256 points); that is a behaviour question, not a naming one, and is left as it is.

### 1.5 What the numbers show

These observations were made before `e2d427c`; the groups they mention as having no consumer are the ones it removed (1.6).

- 131 of the 262 top-level names are not named by any consumer (EX to HW). Most are builders and style structs that are reached through `X::builder()` and never spelled out, so "not named" is not "not needed"; it is a reason to look, not a verdict.
- Whole groups with no consumer outside one test file or one example: the streaming manager types (20 names, 1 example), `memory` (5 names, 1 test file), `render` (6 names, 1 example and 3 test files), `heapless_utils` (6 names, none; since removed), the compact, custom and default legend variants (none), `prelude::types` (none).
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
| `sizes` | heapless utilities | removed (`5fbf8c3`, 13.1); no path |
| `string` | heapless utilities | removed (`5fbf8c3`, 13.1); no path |
| `vec` | heapless utilities | removed (`5fbf8c3`, 13.1); no path |
| `CircularBuffer` | heapless utilities | removed (`5fbf8c3`, 13.1); no path |
| `HeaplessConfig` | heapless utilities | removed (`5fbf8c3`, 13.1); no path |
| `HeaplessPool` | heapless utilities | removed (`5fbf8c3`, 13.1); no path |
| `heapless_string!` | Macros | removed (`5fbf8c3`); no path |
| `heapless_vec!` | Macros | removed (`5fbf8c3`); no path |

## 2. Inventory of the crate root (`src/lib.rs`)

Exactly the `pub mod`, `pub use` and `pub const` items of `src/lib.rs` on the tip (checked at `cf901a7`). "Line" is the line in `src/lib.rs`. The cells count files that name the item through `embedded_charts::<item>` (in a `use` or a path); they are from `32d879d` and were not re-run, and "·" also stands for an item that has no count of its own. The Verdict column is the Part 1 text; section 9 and 13.1 give the decisions and outcome.

| Item | Line | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | Verdict |
|---|--:|---|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `pub mod math` | 382 | – | 1 | · | 3 | · | 2 | · | · | · | Keep. `math::backends::*` is re-exported as a glob; trimming it waits for plan #716 (math backends), no change here. |
| `pub mod chart` | 385 | children per chart feature | 13 | · | 19 | 1 | 6 | · | · | · | Keep. Every chart file is re-exported with `pub use x::*`, so each `pub` item in them is API. *(D5, done in `cd7c8c3`: the per-type modules are private and `chart/mod.rs` re-exports their public items by explicit list, so `chart::<Name>` is the one path.)* |
| `pub mod data` | 386 | `streaming` needs `animations` | 6 | · | 27 | 1 | 6 | · | · | · | Keep. `data::streaming::*` is also re-exported at `data::`; the documented path after the prelude change is `data::streaming::`. |
| `pub mod fluent` | 387 | – | · | · | · | · | · | · | · | · | Keep. No consumer uses it; only its own doc-tests do. |
| `pub mod layout` | 388 | – | · | · | 1 | · | · | · | · | · | Keep. |
| `pub mod render` | 389 | `aa` needs `anti-aliasing` | 1 | · | 4 | · | 2 | · | 1 | · | Keep `render::base` items by path, out of the prelude. `render::optimized` and its re-exports (`DisplayType`, `EPaperRenderer`, `OLEDRenderer`, `OptimizedRenderer`, `TFTRenderer`): removed or hidden only if the board measurements of `hardware/MEASURING.md` show no benefit; no decision here. |
| `pub mod style` | 390 | – | 1 | · | 10 | · | · | · | · | · | Keep. |
| `pub mod grid` | 393 | – | · | · | 5 | · | · | · | · | · | Keep. No grid name is in the prelude now (D1, `5656b60`); `embedded_charts::grid` is the one path. |
| `pub mod animation` | 397 | `animations` | 2 | · | 2 | · | · | · | · | · | Keep. |
| `pub mod time` | 400 | – | · | · | 1 | · | · | · | · | · | Keep. |
| `pub mod axes` | 402 | – | 1 | · | 13 | · | · | · | · | · | Keep. Only the core names stay in the prelude (none now, see 1.6). |
| `pub mod legend` | 404 | – | · | · | · | · | · | · | · | · | Keep. |
| `pub mod memory` | 409 | – | · | · | 1 | · | · | · | · | · | `#[doc(hidden)]` (`5fbf8c3`); one test file is its only consumer. (removed: section 15) |
| `pub mod platform` | 412 | children per target | 1 | · | 1 | · | 1 | · | 1 | · | Removed or hidden only if the board measurements of `hardware/MEASURING.md` show no benefit; no decision here. |
| `pub mod dashboard` | 415 | – | 1 | · | 1 | · | · | · | · | · | Keep. Not in the prelude. `src/dashboard/panel.rs` is not in the module tree (section 3.10). |
| `pub mod prelude` | 418 | – | 42 | 2 | 34 | 2 | 8 | 1 | 1 | 2 | Narrowed (section 4.1; inventory in 1.1). The counts are the files with `prelude::*`. |
| `pub mod error` | 421 | – | 1 | · | 21 | · | · | · | · | · | Keep, narrowed (section 4.2; inventory in section 3). |
| `pub mod interaction` | 425 | `interaction` | 1 | · | · | 1 | · | · | · | · | Keep, and the one path for its five names: they left the prelude in D4a (`1256290`). |
| `pub use embedded_graphics` | 428 | – | · | · | · | · | · | · | · | · | Keep. POLICY.md tells users to prefer it. |
| `pub use heapless` | 429 | – | · | · | · | · | · | · | 1 | · | Keep. POLICY.md tells users to prefer it. |
| `pub use math::Math` | 432 | – | · | · | · | · | · | · | 1 | · | Removed (D8, done); `math::Math` is the only path. |
| `pub const VERSION` | 435 | – | · | · | · | · | · | · | · | · | Keep. |
| `pub mod config` | 438 | – | · | · | · | · | · | · | · | · | Keep. Six `pub const fn`: `has_std`, `has_floating_point`, `has_fixed_point`, `has_integer_math`, `has_animations`, `math_backend`. No consumer, but the crate docs point to `config::math_backend`. |

That is 23 items: 19 `pub mod` (18 plus the inline `config`), three `pub use` (`embedded_graphics`, `heapless`, `math::Math`) and `pub const VERSION`. The private items are `extern crate std` (feature `std`) and `extern crate alloc` (feature `alloc`); the crate-level attributes `#![deny(missing_docs)]` and `#![deny(unsafe_code)]` stay. The inventory for `heapless_utils`, `embedded_charts::Number` and `config::system_category` is gone: they were removed by `5fbf8c3` (13.1).

## 3. Error types

**This section describes `src/error.rs` as it is on the tip (checked at `cf901a7`) and must be revisited once plans #713 and #715 land: both change `src/error.rs`, so every variant, alias and impl below may move.** It lists exactly what the file defines: four `pub enum`s (`ChartError`, `DataError`, `LayoutError`, `RenderError`), all `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` and `#[non_exhaustive]`; four `pub type` aliases; three `From` impls into `ChartError`; `core::error::Error` and `core::fmt::Display` for each enum. The file has no other `pub` item. `ErrorRecovery` is in `src/data/streaming.rs:278`. The types and variants that the Part 1 inventory listed and the narrowing removed are listed in 13.1, not here. `ErrorRecovery` left the prelude in `e2d427c` (1.6).

In the tables, "src files" counts the files under `src/` other than `src/error.rs` that name the variant (`grep -l`), "tests" and "examples" count files under `tests/` and `examples/`. They were counted at `cf901a7` and are not per-site lists: no code in the crate inspects an error it receives, apart from the `Display` and `Error::source` impls in `src/error.rs`.

### 3.1 `ChartError` (`src/error.rs:111`)

| Variant | src files | tests | examples |
|---|--:|--:|--:|
| `InsufficientData` | 9 | 8 | 0 |
| `InvalidRange` | 4 | 6 | 0 |
| `InvalidData` | 2 | 2 | 2 |
| `MemoryFull` | 12 | 5 | 3 |
| `RenderingError` | 16 | 5 | 9 |
| `InvalidConfiguration` | 15 | 3 | 0 |
| `DataError(DataError)` | – | – | – |

`ChartError::DataError(_)` is built by `From<DataError>`; 7 files outside `src/error.rs` name it.

### 3.2 `DataError` (`src/error.rs:180`)

| Variant | src files | tests | examples |
|---|--:|--:|--:|
| `InvalidDataPoint` | 3 | 4 | 0 |
| `BufferFull` | 8 | 6 | 0 |
| `InsufficientData` | 3 | 4 | 0 |

All three are unit variants. `DataError` has no helper function, associated constant or `From<&str>`.

### 3.3 `DataError` helpers and constants

None on the tip: `src/error.rs` defines no `impl DataError` block (13.1 lists what was removed).

### 3.4 `DataErrorKind`

Not in `src/error.rs` on the tip (removed, 13.1).

### 3.5 `AnimationError`

Not in `src/error.rs` on the tip (removed with `AnimationResult`, 13.1).

### 3.6 `LayoutError` (`src/error.rs:227`)

| Variant | src files | tests |
|---|--:|--:|
| `InsufficientSpace` | 1 | 3 |

### 3.7 `RenderError` (`src/error.rs:266`)

| Variant | src files | tests |
|---|--:|--:|
| `DrawingFailed` | 1 | 2 |
| `TextRenderingFailed` | 1 | 1 |

### 3.8 Aliases, conversions and other impls

| Item | Line | Notes |
|---|--:|---|
| `ChartResult<T>` | 300 | `Result<T, ChartError>`. In the prelude. Used by 30 example files and 11 test files. |
| `DataResult<T>` | 303 | `Result<T, DataError>`. Not in the prelude. 2 test files. |
| `LayoutResult<T>` | 306 | `Result<T, LayoutError>`. Not in the prelude. 1 test file. |
| `RenderResult<T>` | 309 | `Result<T, RenderError>`. Not in the prelude. 1 test file. |
| `From<DataError> for ChartError` | 279 | Wraps: `ChartError::DataError(e)`. |
| `From<LayoutError> for ChartError` | 286 | **Lossy**: every `LayoutError` becomes `ChartError::InvalidConfiguration`. Documented in the doc comment. |
| `From<RenderError> for ChartError` | 293 | **Lossy**: every `RenderError` becomes `ChartError::RenderingError`. Documented in the doc comment. |
| `core::error::Error for ChartError` | 312 | `source()` returns the wrapped `DataError` for `ChartError::DataError(_)` and `None` otherwise. No `std` feature needed. |
| `core::error::Error for DataError` | 321 | Default `source()`. |
| `core::error::Error for LayoutError` | 323 | Default `source()`. |
| `core::error::Error for RenderError` | 325 | Default `source()`. |
| `core::fmt::Display for ChartError` | 328 | A fixed message per variant; `DataError(e)` prints "Data error: {e}". |
| `core::fmt::Display for DataError` | 342 | A fixed message per variant. |
| `core::fmt::Display for LayoutError` | 352 | A fixed message. |
| `core::fmt::Display for RenderError` | 360 | A fixed message per variant. |

`ChartError` and `ChartResult<()>` are 1 byte; `DataError`, `LayoutError` and `RenderError` are at most one byte (stated in the module docs).

### 3.9 `ErrorRecovery`

`pub enum ErrorRecovery { StopOnError, ContinueOnError, RetryOnError }` (`src/data/streaming.rs:278`, feature `animations`) is `#[non_exhaustive]` on the tip, and its doc comment says the pipeline stores the value and does not act on it yet. It is the type of the public field `PipelineConfig::error_recovery` (`:257`). The field is set once, in `PipelineConfig::default()` (`:307`), and **never read**. `StopOnError` and `RetryOnError` are never constructed. No example, test, bench or hardware crate names the type or the field. It left the prelude in `e2d427c` (reach it as `data::streaming::ErrorRecovery`).

### 3.10 Findings

Findings at the tip, to be re-checked after #713 and #715:

- `LayoutError::InsufficientSpace` is the only variant of its enum; `From<LayoutError> for ChartError` discards it and returns `ChartError::InvalidConfiguration`, and `From<RenderError> for ChartError` discards it and returns `ChartError::RenderingError`. Both are documented as lossy.
- Overlap between `ChartError` and `DataError` remains: `ChartError::InsufficientData` and `DataError::InsufficientData`; `ChartError::MemoryFull` and `DataError::BufferFull` (a full fixed-capacity collection is reported as either, depending on the module); `ChartError::InvalidData` and `DataError::InvalidDataPoint`. D2 and D4(b) (13.2) decide these; they wait for plan #500, not for a plan that owns the files.
- `ErrorRecovery` has no effect (3.9).
- `src/dashboard/panel.rs` is not declared in `src/dashboard/mod.rs` (which has `grid`, `layout` and `simple`), so it is never compiled.

## 4. Proposal

> **Outcome at `a95f67f`.** The proposals of 4.1 to 4.3 were carried out as Part 2 refined them (sections 8 to 10 and 13). Differences: the error enums lost `ErrorContext`, `DataErrorKind` and `AnimationError` outright (4.2 proposed keeping `DataError` with its context); `ChartError::MemoryFull` and `InvalidData` stay (D2, D4). The statements "still open" and "still a proposal" below describe `2d06214`.
>
> **Since then, the DEFERRED rows of 4.1 have moved.** `5656b60` (D1) dropped `GridSpacing`, `LinearGrid` and `GridOrientation` from the prelude, so `embedded_charts::grid` is their one path; `1256290` (D4a) moved the five `interaction` names out and kept the heatmap, box-plot and error-bar names, decided name by name (the table in 13.2); `cd7c8c3` (D5) gave the chart types one path, `embedded_charts::chart::<Name>`; `aaf6942` (D8) removed `embedded_charts::Math` from the crate root, so the "Math" row's reason below is history. What is left of 4.1 to 4.3 is D2/B7 (the error merges, after plan #500) and D3 (`platform`, `render::optimized`).

**Status column.** Rows of 4.1 tagged NOW and carried out by `e2d427c` are marked *done in `e2d427c`*. Everything else in 4.2 to 4.5 is still a proposal.

**NOW** means a follow-up item of this plan can do it without touching a reserved file. **DEFERRED** means it needs an edit in `src/chart/**` (plan #709), `src/platform/**` or `src/render/optimized.rs` (#711), `hardware/**` (#710), or `src/chart/heatmap.rs`, `src/chart/boxplot.rs`, `src/chart/error_bar.rs`, `src/interaction.rs` (#707); it waits for that plan to finish and is not part of the follow-up items. Per-name proposals for the prelude are in the last column of the tables in section 1; the tables here give them per area with the reason.

Hard constraint, applied throughout: a name that `hardware/frdm-mcxa153`, `hardware/m5stack-core-basic` or `examples/boards/*` takes from `prelude::*` stays in the prelude (section 4.5).

### 4.1 Prelude

| Area | Proposal | Tag | Names | Reason |
|---|---|---|---|---|
| Math | move out | NOW, **done in `e2d427c`** | `Math`, `Number`, `NumericConversion` | Backend plumbing. They were also at the crate root then; both root re-exports are gone now (`5fbf8c3` and D8, `aaf6942`), so `embedded_charts::math` is the only path. |
| Core traits | keep | – | all 10 | Needed for `.draw()`, `.build()`, `.config()`. |
| Legend, standard | keep | – | `Legend`, `LegendBuilder`, `LegendEntry`, `LegendEntryType`, `LegendRenderer`, `LegendStyle`, `LegendOrientation`, `LegendAlignment`, `LegendPos`, `PositionCalculator`, `StandardLegend`, `StandardLegendBuilder`, `StandardLegendRenderer` | The legend the examples build. `PositionCalculator` is how 7 examples place it. |
| Legend, other | move out | NOW, **done in `e2d427c`** | `BackgroundStyle`, `CompactLegend`, `CompactLegendBuilder`, `CustomLegend`, `CustomLegendBuilder`, `DefaultLegend`, `DefaultLegendEntry`, `DefaultLegendRenderer`, `LegendMargins`, `SpacingStyle`, `SymbolStyle`, `TextStyle`, `CompactLegendEntry`, `CustomLayoutParams`, `CustomLegendEntry`, `LegendMarkerShape`, `LegendMarkerStyle`, `StandardLegendEntry`, `SymbolShape` | Variants and style parts no consumer names, except `LegendMargins` and `SymbolShape` (3 examples). `TextStyle` collides with embedded-graphics. |
| Axes, core | keep | – | `Axis`, `AxisOrientation`, `AxisPosition`, `LinearAxis`, `LinearAxisBuilder` | What a chart with axes needs. |
| Axes, internals | move out | NOW, **done in `e2d427c`** | `AxisConfig`, `AxisStyle`, `AxisValue`, `CustomAxisBuilder`, `CustomTickGenerator`, `LinearTickGenerator`, `TickStyle`, `presets`, `AxisRenderer`, `Tick`, `TickGenerator` | Tick generation and rendering internals. `presets` is a lowercase module name in a glob. |
| Axis range helpers | move out | NOW, **done in `e2d427c`** | `calculate_nice_range`, `calculate_nice_ranges_from_bounds`, `calculate_nice_ranges_separate_config`, `RangeCalculationConfig` | Helpers; one example uses them. |
| Grid, core | keep | – | `Grid`, `GridSystem`, `GridStyle`, `GridSpacing`, `LinearGrid` | What a chart with a grid needs. |
| Grid, internals | move out | NOW, **done in `e2d427c`** | `CustomGrid`, `CustomGridBuilder`, `GridBuilder`, `GridContainer`, `GridLineStyle`, `GridType`, `GridVisibility`, `LinearGridBuilder`, `MajorGridStyle`, `MinorGridStyle`, `TickBasedGrid`, `TickBasedGridBuilder`, `DefaultGridRenderer`, `GridConfiguration`, `GridRenderer`, `TickAlignedGrid` | Grid internals. The grid tests already import them by path. |
| Grid | move out | DEFERRED (#709), **done in `5656b60` (D1)** | `GridOrientation` | The doc-test of `LineChart::set_grid` (`src/chart/line.rs:403`) took it from the prelude; it imports the three grid names itself now and `GridSpacing`, `LinearGrid` and `GridOrientation` are out of the prelude. |
| Chart types: line, curve, bar, pie, scatter, gauge, stacked, animated | keep | – | all | Chart types, builders and their styles are what the prelude is for. A second pass over the scatter and gauge style structs waits for #709. |
| Chart types: heatmap, box plot, error bars; interaction | keep the chart names, move out `interaction` | DEFERRED (#707), **decided in `1256290` (D4a)** | 22 names | Decided name by name under D4 (table in 13.2): the 17 heatmap, box-plot and error-bar names stay (each is a chart type, builder, style, or an input a program must name); the five `interaction` names (`draw_highlight`, `find_nearest_point`, `DataViewport`, `HighlightStyle`, `HitResult`) moved to `embedded_charts::interaction`. |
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

Nothing is merged or renamed in the prelude, and nothing is added. After `e2d427c` the only open prelude row was `GridOrientation` (DEFERRED, #709); it is out of the prelude now (`5656b60`, D1) and the doc-test of `LineChart::set_grid` imports the grid names itself, so no 4.1 row is open. The "Fluent" row (keep `FluentChart`, `ChartPreset`; move out `fluent_quick`) is done: the prelude has `pub use crate::fluent::{Chart as FluentChart, ChartPreset}` only.

### 4.2 Error types

| Item | Proposal | Tag | Reason |
|---|---|---|---|
| `ChartError`, `DataError`, `DataErrorKind`, `AnimationError`, `LayoutError`, `RenderError` | mark `#[non_exhaustive]` (on the enum, not on the variants) | NOW | POLICY.md: error enums and error kinds are `#[non_exhaustive]`. It makes every later clean-up below a non-breaking or smaller change. Compiles with no caller change (section 4.6). |
| `ErrorContext` | mark `#[non_exhaustive]`, keep the public fields | NOW | **Decision: yes.** POLICY.md: structs with public fields that may grow. The fields stay readable; construction goes through `ErrorContext::new` and `with_numeric`, which is already the only way anyone builds one. |
| `ErrorRecovery` | mark `#[non_exhaustive]`, move out of the prelude, say in its doc comment that the pipeline does not act on it yet | NOW | **Decision: keep it, as a configuration enum under the policy.** It is inert today (3.9). Removing it would also remove the public field `PipelineConfig::error_recovery`, and `PipelineConfig` belongs to a streaming review that this plan does not do. |
| `ErrorRecovery` and `PipelineConfig::error_recovery` | remove or implement | DEFERRED (open question, see 4.4) | Not blocked by a reserved file, but out of this plan's scope. |
| `ChartError::ConfigurationError` | merge into `ChartError::InvalidConfiguration` and remove | NOW | Duplicate. All 36 sites are in `src/axes/builder.rs`, `src/dashboard/layout.rs` and `src/legend/{builder,mod,traits,types}.rs`, none reserved. |
| `From<LayoutError> for ChartError` | return `ChartError::LayoutError(e)` | NOW | Stops discarding the error; gives the unused variant its purpose. Only `tests/error_comprehensive.rs:86` observes the old mapping. |
| `From<RenderError> for ChartError` | return `ChartError::RenderError(e)` | NOW | Same. Only `tests/error_comprehensive.rs:91` observes the old mapping. |
| `ChartError::RenderingError` | merge into `ChartError::RenderError(RenderError)` | DEFERRED (#709, #707) | 44 of the 78 sites are in reserved files. |
| `ChartError::InsufficientData`, `MemoryFull`, `InvalidData` | merge with the `DataError` variants they overlap | DEFERRED (#709, #707) | Most sites are in `src/chart/**`. |
| `DataError::SERIES_NOT_FOUND` and the other five constants | replace with `DataError::simple(kind)` or the helper functions, then remove | DEFERRED (#709) | `BUFFER_FULL` is used in `src/chart/stacked.rs:95,135`. Removing only the unused three would leave the set uneven. |
| `DataErrorKind`, `DataError::simple` | keep | – | Kept as the name of the kind. A `DataError::kind()` accessor would make it useful; that is an addition, free to make at any time. |
| `DataError::index_out_of_bounds`, `invalid_data_point`; the ignored `_required` and `_index` parameters | keep | – | Unused but harmless helpers; changing the signatures is a breaking change with no user asking for it. |
| Never-constructed variants (`DataError::SeriesNotFound`, `IndexOutOfBounds`, `ScalingError`; `LayoutError::InvalidConfiguration`, `PositioningFailed`; `RenderError::ClippingFailed`, `ColorConversionFailed`; all of `AnimationError`) | keep | – | Once the enums are `#[non_exhaustive]` an unused variant costs a line. Removing them is a breaking change that buys nothing. `AnimationError` is reviewed with the animation module, not here. |
| `From<&str> for DataError` | remove | NOW | It silently turns any string into `InvalidDataPoint`. One test uses it. |
| `*Result` aliases, `Display` and `std::error::Error` impls, `From<DataError>`, `From<AnimationError>` | keep | – | No change. |
| `src/dashboard/panel.rs` | delete the file | NOW | Dead file that names a variant that does not exist. Not public API, so no changelog entry. |

### 4.3 Crate root

No change to `src/lib.rs` items (section 2). `platform` and `render::optimized` are removed (or hidden with `#[doc(hidden)]`, and the `render::` re-exports dropped) only if the board measurements in `hardware/MEASURING.md` show no benefit; with a benefit they stay. No decision here. **Would break** (if removed): `hardware/m5stack-core-basic` (`platform::{GenericPlatform, PlatformOptimized}`, `platform::esp32::ESP32Platform`, `render::{OptimizedRenderer, TFTRenderer}`) and `examples/platform_optimized_chart.rs`. **Migration:** none for the default build, which uses the generic path; board crates drop the platform types.

### 4.4 Not covered, left open

- **Other public enums and structs.** `src/` had 61 public enums, none `#[non_exhaustive]`, when this was written; 13.4 records what the later pass marked and what it left exhaustive. POLICY.md asks for it on configuration enums and on public-field structs that may grow. This review covers only the error types and `ErrorRecovery`, as the plan asks. A second pass (styles, `ChartConfig`, `Margins`, the streaming config structs) is needed before 1.0 and overlaps #707 and #709.
- **`ErrorRecovery`: remove or implement.** See 4.2. Recommendation in 15.3.
- **`fluent`, `memory`.** Decided in section 15 (2026-12-22): `fluent` stays public under POLICY.md; `memory` is narrowed (the module becomes `pub(crate)`, `ManagedSlidingWindow` and `MemoryStats` stay, the rest is removed). The claim above that "one test file" uses `memory` was wrong; 15.1 has the counts. `heapless_utils` is gone (`5fbf8c3`).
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

CHANGELOG, under `### Breaking changes`:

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
| `sizes`, `string`, `vec`, `CircularBuffer`, `HeaplessConfig`, `HeaplessPool` | removed (`5fbf8c3`); no path |
| `heapless_string!`, `heapless_vec!` | removed (`5fbf8c3`); no path |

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

CHANGELOG, under `### Breaking changes`:

> - **The prelude is narrower.** `use embedded_charts::prelude::*` no longer brings in specialised items; import them by module path. Moved out: the math layer (`Math`, `Number`, `NumericConversion`; `Number` and `Math` are not at the crate root either; `Math` is at `math::Math` (D8)), the compact, custom and default legend types and the legend style parts (`embedded_charts::legend`, `legend::types`), axis internals, `presets` and the range helpers (`embedded_charts::axes`), grid builders, renderers and the custom and tick-based grids (`embedded_charts::grid`), all streaming types (`embedded_charts::data::streaming`), the renderers (`embedded_charts::render`), the memory managers (`embedded_charts::memory`), `fluent_quick` (`embedded_charts::fluent::quick`) and the heapless utilities with `heapless_string!` and `heapless_vec!` (removed later with the `heapless_utils` module, `5fbf8c3`). docs/API_REVIEW.md section 5 lists every name with its new path.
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

It did not pin `GridOrientation` as a kept name (it was DEFERRED to leave; D1, `5656b60`, removed it and `tests/prelude_api.rs` lost its three grid names), and it does not pin the 22 names of the #707 modules beyond importing them under their features; D4 (`1256290`) decided them and pins the kept ones.

CHANGELOG: no breaking change. One line under `### Added`:

> - Compile tests that pin the contents of the prelude (`tests/prelude_pin.rs` and `compile_fail` doc-tests in `src/prelude.rs`).

## 6. Breakage list and migration

Refreshed at `2d06214`. Section 6.1 lists what the proposals that are still open would break; 6.2 is the migration note for each, and for the part that `e2d427c` already broke. All of it is 0.x, so each lands directly under `### Breaking changes` in `docs/CHANGELOG.md` (POLICY.md).

### 6.1 Breakage list

| # | Proposal (section) | State | Who breaks | Where it shows in this repository |
|---|---|---|---|---|
| B0 | Prelude narrowed, 95 names + 2 aliases (4.1, 5b) | **done, `e2d427c`** | Any `use embedded_charts::prelude::*` file that names a moved item, and any file that relied on the glob's `String`/`Vec` being `heapless`'s | 6 examples (fixed in the commit); no hardware crate, board example, bench or test |
| B1 | `#[non_exhaustive]` on `ChartError`, `DataError`, `DataErrorKind`, `AnimationError`, `LayoutError`, `RenderError`, `ErrorContext`, `ErrorRecovery` (4.2) | open | A `match` on one of the enums without a wildcard arm; a struct literal of `ErrorContext` | `tests/error_comprehensive.rs`; none in examples, benches, hardware |
| B2 | `ChartError::ConfigurationError` merged into `InvalidConfiguration` (4.2) | open | Code that names or matches `ConfigurationError` | `tests/error_comprehensive.rs:66` |
| B3 | `From<LayoutError>` and `From<RenderError>` for `ChartError` keep the source (4.2) | open | Code that matched `InvalidConfiguration` or `RenderingError` after a `?` on those errors | `tests/error_comprehensive.rs:86,91` |
| B4 | `From<&str> for DataError` removed (4.2) | open | Code that turned a `&str` into a `DataError` with `?` or `.into()` | `tests/error_comprehensive.rs:213` |
| B5 | `GridOrientation`, `GridSpacing` and `LinearGrid` out of the prelude (4.1, DEFERRED #709) | **done, `5656b60` (D1)** | Files that take them from the glob | doc-test of `LineChart::set_grid` (`src/chart/line.rs:403`); 3 test files |
| B6 | `ErrorRecovery` and `PipelineConfig::error_recovery` removed or implemented (4.2, open question) | open | Code that sets the field | none in this repository |
| B7 | `ChartError::RenderingError`, `InsufficientData`, `MemoryFull`, `InvalidData` merged with the `DataError`/`RenderError` variants; the `DataError` constants replaced (4.2, DEFERRED #709/#707) | open, waits for plan #500 (D2, D4b/c) | Matches and constructions of the merged variants | 44 of 78 `RenderingError` sites are in `src/chart/**`; tests 5 to 7 files |
| B8 | `platform` and `render::optimized` removed or hidden (4.3) | **only if `hardware/MEASURING.md` shows no benefit** | Code that imports `platform::*`, `render::OptimizedRenderer` and the other four re-exports | `hardware/m5stack-core-basic`, `examples/platform_optimized_chart.rs` |

### 6.2 Migration

- **B0 (already in the tip).** Import by module path; the table in 5(b) and section 1.6 give the path of every moved name. Glob users who relied on `String`/`Vec` now get the standard types; use `embedded_charts::heapless::{String, Vec}` for the heapless ones. `StandardMemoryManager` becomes `memory::ChartMemoryManager<4096>`, `StandardLabelStorage` becomes `memory::LabelStorage<16, 32>`.
- **B1.** Add `_ => ...` to every `match` on these enums. Build an `ErrorContext` with `ErrorContext::new(..)` or `with_numeric(..)`, never a struct literal; read its public fields as before.
- **B2.** Replace `ChartError::ConfigurationError` with `ChartError::InvalidConfiguration`; it already meant the same.
- **B3.** `?` now gives `ChartError::LayoutError(e)` and `ChartError::RenderError(e)`. Match those, or `e.source()` under `std`, instead of `InvalidConfiguration` / `RenderingError`.
- **B4.** Use `DataError::invalid_data_point(operation)`, or write the variant.
- **B5.** Add `use embedded_charts::grid::traits::GridOrientation;` (also reachable as `embedded_charts::grid::GridOrientation` through the module glob).
- **B6.** If it is removed, drop the assignment; the pipeline never read the field.
- **B7.** Not yet specified beyond 4.2; do once plan #500 stops adding error paths in `src/chart/**`, in one commit per merge, with a `_` arm already in place from B1.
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

Baseline listing at `5bf221a`. Outcome at the tip: every row that says *remove* is done; the rows that say *keep* or *keep (narrowed)* are what the 22 `pub use` lines of `src/prelude.rs` hold (section 13.1). Rows 12 and 13 kept `GridSpacing`, `LinearGrid` and `GridOrientation` until D1 (`5656b60`) and row 29 (`interaction::*`) was removed by D4a (`1256290`).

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
| 12 | 173 | `grid::{CustomGrid, ... TickBasedGridBuilder}` (16 names) | `GridSystem` 2/4, `GridSpacing` 1/4, rest 0/x | keep (narrowed) **for now**: keep only `GridSpacing` and `LinearGrid`; remove the other 14 **(done, step 2)** | Grids have their own module. `LinearGrid` and `GridSpacing` stayed **only** because the doctest at `src/chart/line.rs:409` used them through the prelude. **(done, D1 `5656b60`: the doctest imports them and `GridSpacing`, `LinearGrid` and `GridOrientation` left the prelude.)** |
| 13 | 179 | `grid::traits::{DefaultGridRenderer, Grid, GridConfiguration, GridOrientation, GridRenderer}` | `Grid` 3/7, rest 0/x | keep (narrowed) **for now**: keep only `GridOrientation`; remove the other 4 **(done, step 2; `GridOrientation` in D1, `5656b60`)** | Same doctest as row 12 (D1, done). |
| 14 | 183 | `grid::traits::TickAlignedGrid` | 0/2 | remove **(done, step 2; already gone since `e2d427c`)** | Implementation trait. |
| 15 | 187 | `chart::{LineChart, LineChartBuilder, LineChartStyle, MarkerShape, MarkerStyle}` (`line`) | `LineChart` 24/39, `MarkerStyle` 7/13, `MarkerShape` 5/11 | keep | A chart type, its builder, its style, and the marker types passed to the builder. |
| 16 | 190 | `chart::{CurveChart, CurveChartBuilder}` (`line`) | 6/7, 1/2 | keep | A chart type and its builder. |
| 17 | 193 | `math::interpolation::{InterpolationConfig, InterpolationType}` (`line`) | 2/5, 5/8 | keep | Passed to `CurveChartBuilder::interpolation_type` / `subdivisions`. |
| 18 | 196 | `chart::{AnimatedLineChart, AnimatedLineChartBuilder}` (`line`+`animations`) | 1/2, 0/0 | remove **(done, step 2)** | Gated on `animations`, which `std` turns on. So the default prelude differs from the no_std one (F4). Path: `chart::AnimatedLineChart`. |
| 19 | 199 | `chart::{BarChart, BarChartBuilder, BarChartStyle, BarOrientation}` (`bar`) | 12/17, 0/0, 0/1, 0/3 | keep | A chart type, its builder and style, and a builder parameter. |
| 20 | 202 | `chart::{AnimatedBarChart, AnimatedBarChartBuilder}` (`bar`+`animations`) | 0/1, 0/0 | remove **(done, step 2)** | Same as row 18. |
| 21 | 205 | `chart::BarWidth` (`bar`) | 7/12 | keep | A builder parameter. |
| 22 | 208 | `chart::{PieChart, PieChartBuilder, PieChartStyle}` (`pie`) | 12/16 | keep | A chart type, its builder and its style. |
| 23 | 211 | `chart::{CollisionSettings, ... SizeScaling}` (`scatter`, 11 names) | `ScatterChart` 7/9, `PointShape` 5/7, `ColorMapping*` 3/3, `Collision*`/`Size*` 2/2 | keep | A chart type, its builder and style, and the builder parameters. |
| 24 | 217 | `chart::{ArcStyle, ... ValueRange}` (`gauge`, 12 names) | `GaugeChart` 5/5, `GaugeType` 3/3, `NeedleShape` 2/2, rest 0/0 | keep | A chart type, its builder and style, and the builder parameters. `TickStyle as GaugeTickStyle` keeps its alias. Once row 8 is gone the clash is gone, but renaming is not part of this step. |
| 25 | 223 | `chart::{AnimatedStackedBarChart, AnimatedStackedBarChartBuilder, AnimatedStackedLineChart, AnimatedStackedLineChartBuilder, StackedBarWidth, StackedData}` (`stacked-charts`) | 2/3, 0/0, 1/2, 0/0, 1/2, 2/3 | keep | These are the only stacked chart types. Gated on a chart feature, not on `animations`. |
| 26 | 229 | `chart::{ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData, HeatmapStyle}` (`heatmap`) | 2/2 each | keep | A chart type, its builder and style, and its data. The module belonged to plan #707; D4 (done, `1256290`) keeps every heatmap name in the prelude. |
| 27 | 232 | `chart::{BoxPlotChart, ... BoxWidth}` (`box-plot`) | 2/2 each | keep | Same as row 26. |
| 28 | 237 | `chart::{ErrorBarData, ... ErrorValue}` (`error-bars`) | 2/2 each | keep | Same as row 26. |
| 29 | 242 | `interaction::{draw_highlight, find_nearest_point, DataViewport, HighlightStyle, HitResult}` (`interaction`) | 2/2, 2/2, 2/2, 2/2, 1/1 | remove **(done, D4a)** | Not a chart type: an optional-feature tool, specialised under the policy. Import it from `embedded_charts::interaction`. |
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
| `cargo test --doc --all-features` | 82 pass, 15 fail. All 15 are in files step 2 may edit: `src/lib.rs` (lines 170, 189, 204), `src/prelude.rs` (58, 73, and the `chart_config` doctest), `src/error.rs` (21), `src/data/mod.rs` (109, 147), `src/fluent.rs` (31), `src/style/mod.rs` (11, 36, 54, 91, 141). **No doctest in `src/chart/{line,bar,pie,scatter,heatmap,boxplot,error_bar}.rs`, `src/interaction.rs`, `src/platform/` or `src/render/optimized.rs` fails**, given that rows 12-13 kept the three grid names at the time of the trial (D1, `5656b60`, has since made the `set_grid` doctest import them). |
| `cargo check --all-targets --all-features --keep-going` | 32 files need imports: 29 under `examples/` (16 in `basic/`, 6 in `interactive/`, 5 at the top level, `common/` twice through `../common`), 1 under `tests/`, 1 under `benches/`. The missing names, most frequent first: `EasingFunction`, `LegendPos`, `StandardLegendRenderer`, `StandardLegendBuilder`, `LegendOrientation`, `ChartAnimator`, `TimeBasedProgress`, `PositionCalculator`, `.into_styled()` (the embedded-graphics `Primitive` trait), `UnifiedStreamingBuffer`, `ChartType`, `SymbolShape`, `StreamingAnimator`, `LegendMargins`, `LegendAlignment`, `MultiStateAnimator`, `presets`, `ManualTimeProvider`, `StandardLegend`, `.size()`/`.bounding_box()` (`OriginDimensions`/`Dimensions`), `ChartInstanceConfig`, `StreamingChartManager`, `Progress`, `StreamingConfig`, `StdTimeProvider`, `RangeCalculationConfig`, `MonotonicTimeProvider`, `GridSystem`, `AnimatedLineChart`, `.interpolate()` and `.draw_animated()` (trait methods of the animation API), `calculate_nice_ranges_from_bounds`, `Pixel`, `OriginDimensions`. Each is one `use` line from `legend`, `animation`, `time`, `data::streaming`, `axes`, `grid`, `chart` or `embedded_graphics::prelude`. |

## 9. Decisions: `src/lib.rs`

| Item | Line | Usage (examples / tests / benches / README, from Part 1) | Decision | Reason |
|---|---|---|---|---|
| `pub mod math` | 368 | 1 / 3 / 2 / 1 | keep | `Number` and the interpolation types appear in public signatures. |
| `pub mod chart` | 371 | 13 / 19 / 6 / 1 | keep | Core. The `chart::*` glob re-exports (Part 1, 1.4) were not part of this step because their files were owned by #709/#707; **D5 is done (`cd7c8c3`)**: the per-type modules are private, `src/chart/mod.rs` re-exports their public items by explicit list and `chart::<Name>` is the one path (`chart::traits` keeps its glob). |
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
| `pub mod memory` | 393 | 0 / 1 (`tests/memory_comprehensive.rs`) / 0 / 0 | hide: `#[doc(hidden)] pub mod memory`, plus `pub use crate::memory::MemoryStats;` in `src/data/streaming.rs` — **done (step 3)** | These are internal pools. `pub(crate)` is not possible because `UnifiedStreamingBuffer::memory_stats() -> &MemoryStats` (`src/data/streaming.rs:156`) is public, and because the integration test uses the module. The re-export gives `MemoryStats` a documented path. (removed: section 15) |
| `pub mod platform` | 396 | 1 / 1 / 1 / 0 | keep **for now** | Owned by plan #711 (the measure-or-remove decision). See D3. |
| `pub mod heapless_utils` | 399 | 0 / 0 / 0 / 0. Nothing in `src/` outside the file uses it, and no other crate either. | remove: delete `src/heapless_utils.rs`, the `pub mod`, and its two `#[macro_export]` macros (`heapless_string!`, `heapless_vec!`) — **done (step 3)** | It is dead code. `pub(crate)` would trip `dead_code`, and so `clippy -D warnings`. The macros expand to `$crate::heapless_utils::...`, so they cannot outlive the module. |
| `pub mod dashboard` | 402 | 1 / 1 / 0 / 1 | keep | It has a user-facing layout API, an example and README text. |
| `pub mod prelude` | 405 | 36 / 6 / 3 / 13 | keep | Narrowed per section 8. |
| `pub mod error` | 408 | 20 / 15 / 0 / 4 | keep | Narrowed per section 10. |
| `pub mod interaction` (`interaction`) | 412 | 1 / 1 / 0 / 0 | keep | **D4 decided it (`1256290`):** the module stays public and is the one path for its five names, which left the prelude. |
| `pub use embedded_graphics` | 415 | 0 by path | keep | docs/POLICY.md names it as the version-matched way to reach a public dependency. |
| `pub use heapless` | 416 | 0 in `examples/`, `tests/`, `benches/`; `hardware/m5stack-core-basic/src` no longer names `embedded_charts::heapless` (checked with `grep -rn heapless` at `f84237f`; it was `main.rs:38`) | keep | Same as above, and it is needed once row 49 drops `String`/`Vec` from the prelude. |
| `pub use math::{Math, Number}` | 419 | `embedded_charts::Number`: 0 anywhere. `embedded_charts::Math`: 0 in `src/`, `examples/`, `tests/`, `benches/`; 1 in `hardware/m5stack-core-basic/src/switches.rs:51` (plan #709) | remove both — **`Number` removed (step 3); `Math` removed (D8, done)** | Both are a second path for `math::Math` / `math::Number` (F1). `Number` has no user. The M5Stack firmware now imports `embedded_charts::math::Math` (D8, done). |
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

**Status at the tip: D1, D4(a), D5 and D8 are done; D2, D3, D4(b) and D4(c) are open.** Done: `5656b60` (D1), `1256290` (D4a), `cd7c8c3` (D5) and `aaf6942` (D8), plus `543f193` for the crate docs that follow D8. Open: D2 with D4(b) and D4(c) waits for plan #500, and D3 waits for the v0.5.0 board measurements. Each row below keeps its history and its owner; section 13.2 lists the same state with the commits.

These are changes the decisions imply in files the plan #713 steps must not edit. They were for plans #709, #711 and #707 (all three are closed now) or for whoever narrows after they land.

| Id | Owner | File(s) | What stays now | Change to make later |
|---|---|---|---|---|
| D1 | #709 | `src/chart/line.rs:403-412` (doctest of `LineChart::set_grid`) | Prelude rows 12-13 keep `LinearGrid`, `GridSpacing`, `GridOrientation`. | Add `use embedded_charts::grid::{GridOrientation, GridSpacing, LinearGrid};` to the doctest, then drop the three names from the prelude. *(done, `5656b60`: the doctest imports them and the three names left the prelude; `tests/prelude_api.rs` no longer pins them and a `compile_fail,E0432` doctest in `src/prelude.rs` pins that they are gone.)* |
| D2 | #709 (+#707), **open: waits for plan #500** | `src/chart/{line,bar,pie,scatter}.rs` (and heatmap/boxplot/error_bar) | `ChartError::MemoryFull` is built for heapless capacity overflow. | The merge I would make: replace `ChartError::MemoryFull` with `ChartError::DataError(DataError::BufferFull)` (via `From`) and remove `MemoryFull`. It waits until plan #500 stops adding error paths to `src/chart/**` (about 44 sites), so that every builder changes in one commit. |
| D3 | #711, **open: waits for the v0.5.0 board measurements** | `src/platform/`, `src/render/optimized.rs`, `src/render/mod.rs:9,24` (re-exports of `optimized::*`) | `pub mod platform`, `pub mod optimized`, the `render::{DisplayType, EPaperRenderer, OLEDRenderer, OptimizedRenderer, TFTRenderer}` re-exports. Neither is in the prelude today. Neither builds an error variant. `hardware/m5stack-core-basic` imports `platform::{GenericPlatform, PlatformOptimized}`, `platform::esp32::ESP32Platform` and `render::{OptimizedRenderer, TFTRenderer}`. | Following Part 1 F7: if the board measurements show no benefit, `#[doc(hidden)]` both modules and drop the `render::` re-exports (keep `render::optimized::*` as the one path), and change the M5Stack firmware's `render::` import in the same change. `examples/platform_optimized_chart.rs` matches `ChartError::RenderingError`, which stays. |
| D4 | #707, (a) **done** (`1256290`), (b) and (c) **open with D2** | `src/chart/{heatmap,boxplot,error_bar}.rs`, `src/interaction.rs` and their examples/tests | They build `ChartError::{InsufficientData, InvalidRange, InvalidData, MemoryFull, InvalidConfiguration, RenderingError}`, all kept. Prelude rows 26-28 stay. | (a) **Done (`1256290`):** move `interaction::*` out of the prelude (row 29); its users import `embedded_charts::interaction::*` by path. Per-name decisions: table in 13.2 — the heatmap, box-plot and error-bar names stay (each is an input a program must name), the five interaction names move. (b) The merge I would make: `ChartError::InvalidData` -> `ChartError::DataError(DataError::InvalidDataPoint)`, since boxplot is its main builder (11x). Then remove `InvalidData`. (c) Builders that report `MemoryFull` follow D2. (b) and (c) are error-variant merges and stay deferred with D2/B7 until plan #500 lands. |
| D5 | #709/#707 (**done**, `cd7c8c3`) | `src/chart/mod.rs` globs `pub use {bar,line,pie,scatter,...}::*` together with `pub mod` of each file | Both paths (`chart::LineChart`, `chart::line::LineChart`) stay. | Part 1 F1/open question 4: pick one path. This needed every chart file to agree on what is `pub`, so it waited until #709 and #707 landed. *(done, `cd7c8c3`: the single path is the flat `embedded_charts::chart::<Name>`. The eleven per-type modules are private (`mod line;` ...) and `src/chart/mod.rs` re-exports their public items by explicit list; `chart::traits` stays a public module with its glob. No name collided, so no item was renamed (no disambiguated names). Two `compile_fail` doctests in `src/chart/mod.rs` pin that `chart::line::LineChart` and `chart::bar::BarWidth` are gone.)* |
| D6 | #709 | `hardware/chart-bench`, `hardware/host-reference`, `hardware/frdm-mcxa153`, `hardware/m5stack-core-basic` (standalone crates outside the workspace; each has `use embedded_charts::prelude::*;`) | Everything they take from the prelude is kept: `LineChart`, `BarChart`, `BarWidth`, `PieChart`, `Point2D`, `StaticDataSeries`, the `Chart` and `ChartBuilder` traits (`.draw(..)`, `.config()`, `.build()`), and from the embedded-graphics names `Point`, `Size` (`chart-bench/src/profile.rs`, `host-reference`, `frdm-mcxa153` use them without their own import). None of them names an error type. | None expected: with the slim prelude of section 8, `chart-bench`, `host-reference` and `frdm-mcxa153` compile unchanged (section 8.3). `m5stack-core-basic` needs the esp toolchain and was not compiled; it has its own `embedded_graphics::prelude::*` and `embedded_charts::heapless::String` imports, and by name it needs nothing more from the prelude. If it fails on a board machine, add the missing import there. After prelude-slim, `host-reference` can write `String` instead of `std::string::String` (line 35): the heapless `String` no longer shadows it. |
| D7 | #709 | `src/chart/{line,bar}.rs` doc comments `Ok::<(), embedded_charts::error::DataError>(())` (`line.rs:129`, `bar.rs:138`) | Still valid: `DataError` stays. | None. They only need to match on `DataError::BufferFull` without `{ .. }` if they ever pattern-match. |
| D8 | #709 (**done**, `aaf6942`) | `hardware/m5stack-core-basic/src/switches.rs:51` (`use embedded_charts::Math;`) | **Done.** The root re-export is removed; `math::Math` is the one path. | The import is now `use embedded_charts::math::Math;`; `src/lib.rs` no longer has `pub use math::Math;`, and a `compile_fail,E0432` doctest pins it (`aaf6942`). The `hardware/m5stack-core-basic` ESP32 build was not run on the farm: this machine has no esp toolchain. |
| D9 | none (streaming review) | `src/data/streaming.rs:275` (`ErrorRecovery`), `docs/CHANGELOG.md` | `ErrorRecovery` was a public configuration enum without `#[non_exhaustive]` (now added on the tip, `src/data/streaming.rs:277`); the decision was to add it (reason in 13.1). | Add the attribute and one doc sentence, and the CHANGELOG line given in 13.2 D9. Source not changed by this document. |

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
| `ErrorRecovery` (`data::streaming`) | **Decision: keep, and make `#[non_exhaustive]`.** It is a public enum defined at `src/data/streaming.rs:278`, the type of the public field `PipelineConfig::error_recovery`, and a callable `match` target; POLICY.md asks for the attribute on public configuration enums so a strategy can be added without a breaking release. Its field is never read (3.9), so a strategy is likely to be added or removed before it does anything. Not hidden or removed: that would remove `PipelineConfig::error_recovery` too (streaming review, out of scope). Applied on the tip (`src/data/streaming.rs:277`). | done (D9) |
| `ChartError::MemoryFull`, `ChartError::InvalidData` | kept because files of plans #709 and #707 build them. | deferred (D2, D4) |

**Prelude (`src/prelude.rs`, 22 `pub use` lines).**

| Decision | Outcome | Done? |
|---|---|---|
| remove the rows of 8.1 marked remove (legend, axes, grid, streaming, render, memory, animation, time, layout, fluent, `heapless`, `heapless_utils`, `Math`/`Number`, `AnimationError`, extra embedded-graphics names, `chart_config`) | removed; each is reachable by its module path (CHANGELOG lists where). | done |
| `prelude::types`, `constants`, `quick` | removed. | done |
| keep: `Chart`, `ChartBuilder`, `ChartConfig`, `Margins`; the chart types, builders and styles; `Point2D`, `StaticDataSeries` and the other `data` names; style types and `Theme`; `ChartError`, `ChartResult`; `DrawTarget`, `Point`, `Size`, `BinaryColor`, `Rgb565` and a few other embedded-graphics names; `data_points!` | kept. | done |
| `GridSpacing`, `LinearGrid`, `GridOrientation` | removed from the prelude (`embedded_charts::grid` is their one path); the `LineChart::set_grid` doctest imports them. Commit `5656b60`. | done (D1) |
| heatmap, box plot, error bars | kept (they are chart types); decided name by name under D4 (table in 13.2). | done, no change |
| `interaction::*` | removed from the prelude (`embedded_charts::interaction`). | done (D4a) |

**Crate root (`src/lib.rs`).**

| Item | Outcome | Done? |
|---|---|---|
| `heapless_utils`, `heapless_string!`, `heapless_vec!` | removed | done |
| `embedded_charts::Number` | removed (`embedded_charts::math::Number`) | done |
| `config::system_category` | removed | done |
| `pub mod memory` | `#[doc(hidden)]`; `data::streaming::MemoryStats` gives the returned type a documented path | done (removed: section 15) |
| `pub use math::Math` | removed; `math::Math` is the only path | done (D8) |
| `pub mod platform`, `render::optimized` and its `render::` re-exports | kept public | deferred (D3, #711) |
| `pub mod interaction` | kept; it is the one path for its five names, which left the prelude (`1256290`) | done (D4a) |
| the `chart::*` glob re-exports of the per-type modules | the modules are private now and `src/chart/mod.rs` re-exports their public items by explicit list, so `chart::<Name>` is the one path (`cd7c8c3`) | done (D5) |
| `math`, `chart`, `data`, `fluent`, `layout`, `render`, `style`, `grid`, `animation`, `time`, `axes`, `legend`, `dashboard`, `prelude`, `error`, `embedded_graphics`, `heapless`, `VERSION`, `config` (other fns) | kept | done, no change |

### 13.2 Open follow-ups

These are recorded here and in section 11. **D1, D4(a), D5 and D8 are done on the tip** (`5656b60`, `1256290`, `cd7c8c3`, `aaf6942`; the crate docs that follow D8 are `543f193`), because plans #707 and #709 closed. **What is left before 1.0.0 is D2/B7** (merge `ChartError::MemoryFull` and `ChartError::InvalidData` into the `DataError` variants, together with D4(b) and D4(c)), **which waits for plan #500** to stop adding error paths in `src/chart/**`, **and D3** (`src/platform` and `src/render/optimized.rs`), **which waits for the v0.5.0 board measurements**; then the 1.0.0 release. The ESP32 build of `hardware/m5stack-core-basic` after D8 was not run on the farm (no esp toolchain).

- **D8 (`hardware/`) — done, `aaf6942`.** `hardware/m5stack-core-basic` imported `use embedded_charts::Math;` (`hardware/m5stack-core-basic/src/switches.rs:51`); it imports `use embedded_charts::math::Math;` now, `pub use math::Math;` is gone from `src/lib.rs`, and a `compile_fail,E0432` doctest pins the removed path. **The ESP32 build of `hardware/m5stack-core-basic` was not run on the farm** (this machine has no esp toolchain), so the change is verified only by the host checks and by reading the import.
- **D3 (open; waits for the v0.5.0 board measurements).** Decide `src/platform` and `src/render/optimized.rs` (with the `render::` re-exports): hide or remove them if the board measurements show no benefit, and change the M5Stack firmware imports to match. The same decision clears the dead-code warnings that `cargo build --no-default-features --features integer-math,line --target thumbv6m-none-eabi` prints for `src/platform/arm.rs` (`clz`, `qadd`, `qsub` and others are never used); they are not seen on the host.
- **D1 (done, `5656b60`), D2 (open, after plan #500) and D4.** D1: the grid import is in the `LineChart::set_grid` doctest in `src/chart/line.rs` and `GridSpacing`, `LinearGrid` and `GridOrientation` are out of the prelude (`embedded_charts::grid` is their one path). D2: replace `ChartError::MemoryFull` with `ChartError::DataError(DataError::BufferFull)` once every chart builder can change in one commit, that is, once plan #500 stops adding error paths in `src/chart/**`. D4: **(a) done, `1256290`**: `interaction::*` is out of the prelude (table below). (b) fold `ChartError::InvalidData` into `DataError::InvalidDataPoint` and (c) the `MemoryFull` builders stay deferred with D2/B7 until plan #500 lands; no error enum changed.
- **D4a, per-name decisions** (rule: the prelude holds chart types and builders, data and parameter types a user must name to build and feed the chart, styles; specialised optional-feature tools go by module path):

  | Names | Decision | Reason |
  |---|---|---|
  | `HeatmapChart`, `HeatmapChartBuilder`, `HeatmapStyle` | keep | chart type, builder, style |
  | `HeatmapData`, `ColorRamp` | keep | the data a program feeds, and the ramp passed to the builder (`.ramp(..)`) |
  | `BoxPlotChart`, `BoxPlotChartBuilder`, `BoxPlotStyle` | keep | chart type, builder, style |
  | `BoxPlotData`, `BoxPlotStats` | keep | `BoxPlotStats` is the data point a user builds (`new`, `from_samples`) and pushes into `BoxPlotData`; it is an input, not a result |
  | `BoxWidth` | keep | field type of `BoxPlotStyle`, set by users, like `BarWidth` |
  | `ErrorBarRenderer`, `ErrorBarRendererBuilder`, `ErrorBarStyle` | keep | the error-bar drawing type, builder and style |
  | `ErrorBarData`, `ErrorPoint`, `ErrorValue` | keep | the data a program feeds and its point and error types |
  | `draw_highlight`, `find_nearest_point`, `DataViewport`, `HighlightStyle`, `HitResult` | **move** to `embedded_charts::interaction` | optional-feature tool for zoom and hit testing, not a chart type; `HitResult` is a result; its 3 users already import by path |

  Nothing of heatmap, box plot or error bars moves: every name there is an input a program must name. `tests/prelude_api.rs` pins the kept names; a `compile_fail,E0432` doctest in `src/prelude.rs` pins the moved ones.
- **D5 (done, `cd7c8c3`).** One path per chart type: `embedded_charts::chart::<Name>` (for example `chart::LineChart`). The per-type modules (`line`, `bar`, `pie`, `scatter`, `gauge`, `stacked`, `custom`, `heatmap`, `boxplot`, `error_bar`, `curve`) are private and `src/chart/mod.rs` lists their public items in explicit `pub use` re-exports; `chart::traits` keeps its module path and glob. No two modules exported the same name, so nothing was renamed. Examples, tests, benches, `tests/no-alloc-link` and `tests/stack-usage` use the flat path; `compile_fail` doctests in `src/chart/mod.rs` pin the removed submodule paths. The prelude's `TickStyle as GaugeTickStyle` alias is a prelude-only name (it avoids `axes::TickStyle` there) and is unchanged.
- **D6, D7** are unchanged: they need no change.
- **D9 (`ErrorRecovery`).** Decision: keep, `#[non_exhaustive]` (see the per-item table in 13.1 and section 11). **Done on the tip:** the attribute is on the enum at `src/data/streaming.rs:277` and its doc comment says the pipeline stores the value and does not act on it. It is breaking, so it needs this line under `[Unreleased]` / `### Breaking changes` in CHANGELOG.md: "`data::streaming::ErrorRecovery` is now `#[non_exhaustive]`: a `match` on it outside the crate needs a wildcard arm." No code in this repository matches on it.
- `impl core::error::Error` replaced the `std`-gated impl (10.6, done).

**Question for the 1.0 owner: which way does `GaugeType::Semicircle` open?** Its angles are -90 to 90 degrees, with 0 pointing right and positive angles clockwise on screen (`src/chart/gauge.rs`, `get_angle_range`). The rendered gauge is therefore the **right half** of a circle: `min` at 12 o'clock, the middle of the range at 3 o'clock, `max` at 6 o'clock, open to the left. A speedometer-style semicircle would be the upper half (-180 to 0 degrees, `min` left, `max` right). Is the right half intended? Changing it changes the picture of every default gauge, so it needs a decision before 1.0.0; nothing was changed. `GaugeType::Custom { start_angle: -180.0, end_angle: 0.0 }` gives the upper half today.

### 13.3 CHANGELOG

Every item marked done above appears under `[Unreleased]` / `### Breaking changes` in CHANGELOG.md: the prelude removals and their new paths, the `heapless` re-export removal, `prelude::types/constants/quick`, the four `#[non_exhaustive]` enums, `ErrorContext` and `DataErrorKind`, the removed `DataError` variants, constants, constructors and `From<&str>`, `ChartError::ConfigurationError`, `RenderError(_)`, `LayoutError(_)` and `AnimationError(_)`, `AnimationError`/`AnimationResult`, the unused `LayoutError` and `RenderError` variants, `heapless_utils` with its macros, hidden `memory`, `embedded_charts::Number` and `config::system_category`.

### 13.4 The `#[non_exhaustive]` pass after the error types

Eleven items of the pass are merged on the tip (the four first, then `style`, `math`, `grid`, `data::streaming`, `animation`, `fluent`/`layout` and `dashboard`). Each is breaking and has its line under `[Unreleased]` / `### Breaking changes` in CHANGELOG.md. Outside the crate a struct literal or `..Default::default()` on a marked struct no longer compiles, and a `match` on a marked enum needs a wildcard arm.

| Module | Marked `#[non_exhaustive]` | Added for construction | Status |
|---|---|---|---|
| `axes` (`7c2efef`) | structs `AxisConfig`, `RangeCalculationConfig`, `ScaleConfig`, `AxisStyle`, `TickStyle`, `LabelStyle`; enums `AxisScaleType`, `AxisScale` | `AxisConfig::new` with `with_show_line`, `with_show_ticks`, `with_show_labels`, `with_show_grid`; `RangeCalculationConfig::new` with `with_target_tick_count`, `with_zero_threshold`, `with_negative_margin`, `with_far_from_zero_margin`; `ScaleConfig::new(min, max)` with `with_include_zero`, `with_nice_bounds`; `TickStyle::with_line` (new) next to the existing `with_*` builders of `AxisStyle`, `TickStyle` and `LabelStyle` | done |
| `data` aggregation and ring buffer (`3b84c71`) | `AggregationStrategy`, `AggregationConfig`, `DownsamplingConfig`, `GroupStats`, `OverflowMode`, `RingBufferEvent`, `RingBufferConfig`, `RingBufferStats` | `AggregationConfig::new` (`with_strategy`, `with_target_points`, `with_preserve_endpoints`, `with_min_group_size`); `DownsamplingConfig::new` (`with_max_points`, `with_preserve_endpoints`, `with_min_reduction_ratio`); `RingBufferConfig::new` (`with_overflow_mode`, `with_enable_events`, `with_preallocate`, `with_track_bounds`). `GroupStats` and `RingBufferStats` are output-only. | done |
| `legend` (`3fc9806`) | structs `DefaultLegendEntry`, `LegendMargins`, `LegendStyle`, `TextStyle`, `SymbolStyle`, `BackgroundStyle`, `SpacingStyle`, `types::MarkerStyle`, `CompactLegendEntry`, `CustomLayoutParams`; enums `LegendPosition`, `SymbolQuality`, `LegendOrientation`, `LegendEntryType`, `types::MarkerShape`, `SymbolShape`. `DefaultLegend`'s fields are private. | `DefaultLegendEntry::new(label, entry_type)` with `with_visible`; `MarkerStyle::new(shape, color, size, filled)` with `with_shape/color/size/filled`; `with_*` on `LegendStyle`, `TextStyle`, `SymbolStyle`, `BackgroundStyle`, `SpacingStyle`, `LegendMargins` (`with_top/right/bottom/left`), `CompactLegendEntry` and `CustomLayoutParams`. `LegendAlignment`, `TextAlignment`, `Padding` and `Margins` stay plain data. | done |
| `memory` (`8218eac`) | `MemoryStats`, `pool::PoolSize`, `pool::PoolStats`, `pool::MemoryUsage` | `MemoryStats::new(total)`. `PoolStats` and `MemoryUsage` have no constructor: only `MemoryPoolManager` returns them. `memory` is `#[doc(hidden)]`. | done |
| `style` (`de658e6`) | structs `LineStyle`, `BorderStyle`, `StrokeStyle`, `Theme`, `PatternFill`, `FontConfig`; enums `LinePattern`, `FillPattern`, `GradientDirection`, `PatternType`. `LineCap`, `LineJoin`, `FillStyle`, `GradientStop` unchanged. | `Theme::new(background, primary, secondary, text, grid)` with `with_accent`, `with_success`, `with_warning`, `with_error`; the other structs already had `new`/`solid`/`dashed`/`dotted`/`rounded` and `with_*` builders | done |
| `math::interpolation` | struct `InterpolationConfig`; enum `InterpolationType` | `InterpolationConfig::new(type)` with `with_interpolation_type`, `with_subdivisions`, `with_tension`, `with_closed` | done |
| `grid` | structs `GridStyle`, `MajorGridStyle`, `MinorGridStyle`, `GridLineStyle`, `GridVisibility`; enums `GridContainer`, `GridSpacing`, `GridType`. `GridSystem`'s fields are private. `GridOrientation` stays exhaustive. | `GridStyle::from_parts`, `with_major`, `with_minor`; `MajorGridStyle`/`MinorGridStyle::with_enabled`, `with_line`; `GridLineStyle::with_line_style`; `GridVisibility::new` with `with_horizontal`, `with_vertical`, `with_major`, `with_minor`; `GridSystem::horizontal_grid`, `vertical_grid`, `style`, `set_style` | done |
| `data::streaming` (`animations`) | structs `StreamingConfig`, `StreamingMetrics`, `PipelineConfig`, `PipelineMetrics`, `SourceConfig`, `ManagerConfig`, `ChartInstanceConfig`, `ManagerMetrics`; enums `SyncMode`, `SourceState`, `MemoryStrategy`, `MonitoringLevel`, `ChartType`. `ChartInstance` and `SyncState` have private fields. (`ErrorRecovery` was marked earlier, D9.) | `new()` (equal to `Default`) and `with_*` on `StreamingConfig`, `PipelineConfig`, `SourceConfig`, `ManagerConfig`, `ChartInstanceConfig`; accessors `ChartInstance::{id, chart_type, pipeline_id, config}`, `SyncState::{last_sync_time, pending_sync_count, sync_drift_us}`. The metrics structs are output-only. | done |
| `animation` (`animations`) | enum `EasingFunction`. The other public types have private fields. | none needed | done |
| `fluent`, `layout` | `fluent::ChartPreset`, `layout::LegendPosition`, `layout::ChartLayout`, `layout::Viewport`. `fluent::Chart`, `layout::ComponentPositioning` and the fluent builders stay exhaustive (no fields to add). | `ChartLayout::new(area)` with `with_margins`, `with_title`, `with_legend`, `with_x_axis`, `with_y_axis`; `Viewport::new(area)` with `with_zoom`, `with_offset` | done |
| `dashboard` | structs `GridPosition`, `GridLayout`; enums `DashboardLayout`, `LayoutPreset`. `SimpleDashboard` has private fields. | none new: `GridPosition::new`/`with_span`, `GridLayout::new`/`default` already existed | done |

All items of the `#[non_exhaustive]` pass are listed. The migration for callers is in [MIGRATION.md](MIGRATION.md) sections 3 and 4.

### 13.5 Modules checked and left exhaustive on purpose

These were looked at in the same pass and need no attribute. The reason is recorded so a later review does not repeat the check.

| Module | Why it stays exhaustive |
|---|---|
| `time` (`src/time.rs`) | It has no public enums; the public types are plain value types and traits. |
| `math` backends (`src/math/`) | The backends are unit structs and traits; there is nothing to add a variant or field to. |
| core data types (`Point2D`, the series types, `DataBounds`) | Plain data with public fields that callers build with literals. `DataBounds` could be marked only together with a `DataBounds::new` constructor and caller changes, among them `src/chart/error_bar.rs`, which belongs to plan #707. It is left exhaustive until #707 lands. |

## 14. Semver check against 0.4.0 (2026-12-19)

Tool: `cargo-semver-checks 0.52.0`. Baseline: the published `embedded-charts 0.4.0` from crates.io. Covers commit `c5bd7d9` (main), rerun on 2026-12-19. It refreshes the 2026-12-18 run, which covered `4f25d43`: the totals and the 18 failing lints are the same, but the item counts changed. `cd7c8c3` made the per-type chart modules private (`module_missing`, `struct_missing`, `enum_missing`), and the `#[non_exhaustive]` and private-field changes since then added the streaming, grid, dashboard and `GridSystem` items to the other rows. Plan #464 is still narrowing the API, so the types it marks `#[non_exhaustive]` or removes can still change and this section may need a refresh at release: rerun the commands on the release commit.

Commands (the current crate reports as 0.4.0, so the tool says "no change; assume minor"; the lint results are what matter):

```
cargo semver-checks check-release --baseline-version 0.4.0
cargo semver-checks check-release --baseline-version 0.4.0 --all-features
```

Both runs gave the same result: 208 checks, 190 pass, 18 fail, 0 warn, 71 skip. The summary was "semver requires new major version: 18 major and 0 minor checks failed". The two runs report the same items, so no breaking change is visible only with a non-default feature. Items that need `animations` (streaming, animator and animated-chart types) are in the default set already.

Failed lints. "In CHANGELOG" is checked against Unreleased / Breaking changes at `c5bd7d9`. "yes" means the item, or its group, is named there.

| Lint | Item or path (count) | Feature set | In CHANGELOG |
|---|---|---|---|
| `struct_missing` (143) | The chart types and their builders and styles at `chart::{bar, line, pie, scatter, gauge, stacked, custom, curve}::*` (44; the per-type modules are private, the same names are at `chart::<Name>`), prelude re-exports that left the prelude (legend, axis, grid, streaming, animator, time, layout, renderer, memory types, `Math`), plus `error::ErrorContext`, `heapless_utils::{HeaplessConfig, HeaplessPool, CircularBuffer, CircularBufferIter}`. All of the prelude ones still exist at their module path. | default = all | yes |
| `enum_missing` (42) | The chart enums at `chart::{bar, gauge, line, scatter, stacked}::*` (`BarOrientation`, `BarWidth`, `GaugeType`, `NeedleShape`, `ValueDisplayPosition`, `ValueFormat`, `MarkerShape`, `CollisionStrategy`, `ColorMappingStrategy`, `LinePattern`, `PointShape`, `SizeScaling`, `StackedBarWidth`), and `prelude::{LegendAlignment, LegendMarkerShape, LegendPos, LegendOrientation, LegendEntryType, LineJoin, LineCap, FillPattern, SymbolShape, ChartPreset, GridType, GridContainer, GridOrientation, GridSpacing, ChartType, SourceState, SyncMode, MemoryStrategy, MonitoringLevel, ErrorRecovery, AxisPosition, AxisOrientation, EasingFunction, DataError, LayoutError, RenderError}`, `error::DataErrorKind`, `error::AnimationError`, `prelude::AnimationError` | default = all | yes |
| `trait_missing` (22) | `prelude::{Legend, LegendBuilder, LegendRenderer, LegendEntry, LegendChart, IncrementalChart, StylableChart, AxisChart, AnimatedChart, StreamingChart, Axis, AxisValue, AxisRenderer, TickGenerator, Grid, GridRenderer, GridConfiguration, TickAlignedGrid, TimeProvider, Interpolatable, ColorInterpolation, NumericConversion}` | default = all | yes |
| `trait_removed_supertrait` (3) | `AutoLegend: Legend`, `InteractiveLegend: Legend`, `TickAlignedGrid: Grid`. Only the supertrait's path `prelude::Legend` / `prelude::Grid` is gone; the traits are now `legend::Legend` and `grid::Grid`. | default = all | yes (as the prelude removal) |
| `function_missing` (77) | `prelude::quick::*`, `prelude::fluent_quick::*`, `prelude::presets::*`, `prelude::rgb565_palettes::*`, `prelude::{string,vec}::*`, `heapless_utils::{string,vec}::*`, `prelude::{calculate_bounds, calculate_multi_series_bounds, calculate_nice_range, calculate_nice_ranges_from_bounds, calculate_nice_ranges_separate_config}`, `config::system_category` | default = all | yes |
| `module_missing` (29) | `chart::{bar, line, pie, scatter, gauge, stacked, custom, curve}` (now private), `prelude::{quick, fluent_quick, presets, rgb565_palettes, types, constants, sizes (+ small, medium, large, ultra), string, vec}`, `heapless_utils` (+ `sizes`, `string`, `vec`) | default = all | yes |
| `declarative_macro_missing` (3) | `chart_config!` (path `prelude`; now `embedded_charts::chart_config!`), `heapless_string!`, `heapless_vec!` | default = all | yes |
| `pub_module_level_const_missing` (5) | `prelude::{DEFAULT_MARGINS, MINIMAL_MARGINS, DEFAULT_GRID_SPACING, FINE_GRID_SPACING, COARSE_GRID_SPACING}` | default = all | yes (`prelude::constants` removed) |
| `enum_variant_missing` (11) | `ChartError::{ConfigurationError, RenderError, LayoutError, AnimationError}`, `DataError::{SeriesNotFound, IndexOutOfBounds, ScalingError}`, `LayoutError::{InvalidConfiguration, PositioningFailed}`, `RenderError::{ClippingFailed, ColorConversionFailed}` | default = all | yes |
| `enum_struct_variant_changed_kind` (3) | `DataError::{InvalidDataPoint, BufferFull, InsufficientData}` are unit variants now | default = all | yes |
| `enum_marked_non_exhaustive` (28) | `ChartError`, `DataError`, `LayoutError`, `RenderError`, `data::streaming::ErrorRecovery`; the aggregation and ring-buffer enums `data::{AggregationStrategy, OverflowMode, RingBufferEvent}`; the legend enums `legend::{LegendPosition, LegendOrientation, LegendEntryType, SymbolQuality}` and `legend::types::{MarkerShape, SymbolShape}`; the axis enums `axes::scale::{AxisScaleType, AxisScale}`; `math::interpolation::InterpolationType` `animation::EasingFunction`; the streaming enums `data::streaming::{SyncMode, SourceState, MemoryStrategy, MonitoringLevel, ChartType}`; the grid enums `grid::{GridContainer, GridSpacing, GridType}`; the dashboard enums `dashboard::{DashboardLayout, LayoutPreset}` | default = all | yes |
| `struct_marked_non_exhaustive` (37) | The aggregation and ring-buffer configs `data::{AggregationConfig, DownsamplingConfig, GroupStats, RingBufferConfig, RingBufferStats}`; the legend structs `legend::{DefaultLegendEntry, LegendMargins, LegendStyle, TextStyle, SymbolStyle, BackgroundStyle, SpacingStyle}` and `legend::types::{MarkerStyle, CompactLegendEntry, CustomLayoutParams}`; the axis configs `axes::{AxisConfig, RangeCalculationConfig, ScaleConfig, AxisStyle, TickStyle, LabelStyle}`; `math::interpolation::InterpolationConfig`; the streaming structs `data::streaming::{StreamingConfig, StreamingMetrics, PipelineConfig, PipelineMetrics, SourceConfig, ManagerConfig, ChartInstanceConfig, ManagerMetrics}`; the grid styles `grid::{GridStyle, MajorGridStyle, MinorGridStyle, GridLineStyle, GridVisibility}`; `dashboard::{GridPosition, GridLayout}`. Outside the crate they need constructors or `Default` plus the `with_*` methods instead of a struct literal or `..Default::default()`. | default = all | yes |
| `inherent_associated_pub_const_missing` (6) | `DataError::{SERIES_NOT_FOUND, INDEX_OUT_OF_BOUNDS, INVALID_DATA_POINT, SCALING_ERROR, BUFFER_FULL, INSUFFICIENT_DATA}` | default = all | yes |
| `inherent_method_missing` (5) | `DataError::{simple, buffer_full, insufficient_data, index_out_of_bounds, invalid_data_point}` | default = all | yes |
| `struct_pub_field_missing` (15) | Fields now private: `legend::DefaultLegend` (`entries`, `position`, `orientation`, `style`), `grid::GridSystem` (`enabled`, `horizontal`, `vertical`, `style`), `ChartInstance` (`id`, `chart_type`, `pipeline_id`, `config`), `SyncState` (`last_sync_time`, `pending_sync_count`, `sync_drift_us`) | default = all | yes |
| `struct_pub_field_now_doc_hidden` (15) | The same fifteen fields, reported as no longer part of the documented API | default = all | yes |
| `struct_now_doc_hidden` (10) | `memory::{ChartMemoryManager, FixedCapacityCollections, LabelStorage, ManagedSlidingWindow, MemoryStats}`, `memory::pool::{AllocationHandle, MemoryPool, MemoryPoolManager, MemoryUsage, PoolStats}` | default = all | yes (`memory` is `#[doc(hidden)]`; `memory::pool::*` named) |
| `enum_now_doc_hidden` (1) | `memory::pool::PoolSize` | default = all | yes (as `memory::pool::*`) |

Result: no row is "to add". Every reported item is in the CHANGELOG's Unreleased / Breaking changes at `c5bd7d9`, individually or as part of a named group: the chart modules by "Chart types have one public path" (it names the module list and says every name is re-exported at `chart::<Name>`, which covers the thirteen chart enums even though they are not listed one by one), the streaming types, the grid and dashboard `#[non_exhaustive]` bullets, `GridSystem`'s private fields, `ChartInstance` and `SyncState` fields (streaming bullet), `prelude::quick`, `presets`, `heapless_utils` and `memory::pool::*`.

Changes the CHANGELOG lists that the tool does not report (no lint covers them, or the item stayed `pub` at its path): `embedded_charts::Number` removed from the crate root (not reported by any lint), `StaticDataSeries::iter()` return type change, `From<&str> for DataError` removed, `StreamingAnimator::update_with_delta` return type, `prelude::types::{StandardMemoryManager, StandardLabelStorage}`, the prelude no longer re-exporting `heapless::{String, Vec}` and the `embedded_graphics::prelude::*` glob.

Lints that passed: 190 (for example no changed function signatures or trait items outside those listed). 71 were skipped by the tool (it skips a lint when it cannot apply to this crate; the reasons were not itemised in the output). The tool says nothing about behaviour changes (CHANGELOG "Changed" and "Fixed"), the MSRV or the `no_std` attribute change.

## 15. Decisions: `fluent`, `memory`, `ErrorRecovery`/`PipelineConfig` (2026-12-22)

Plan #572, item api-decisions. Docs only: nothing in the code changed with this section. The counts are files (not occurrences) that name the item, from `grep -rl` over the five directories at `7ca8490`. "crate" is `src/` outside the item's own file(s). `tests/` counts include the separate crates `tests/stack-usage-data` (SU) and `tests/no-alloc-link` (NA); `examples/`, `benches/` and `hardware/` are 0 for every row unless stated. Doc-comment mentions are counted separately as "docs".

### 15.1 Consumer counts

| Item | crate | tests/ | examples, benches, hardware | docs | Decision |
|---|---|---|---|---|---|
| `fluent::Chart`, `FluentLineChartBuilder`, `FluentBarChartBuilder` | 0 | 0 | 0 | `src/lib.rs:361`, `src/prelude.rs:86,121,347` (a doctest) | keep public (15.2) |
| `fluent::ChartPreset` | 0 | 0 | 0 | same | keep public |
| `fluent::quick` (`line_chart`, `professional_line_chart`, `bar_chart`, `embedded_line_chart`, ...) | 0 | 0 | 0 | same | keep public |
| `memory::ManagedSlidingWindow` | 2 (`src/animation.rs:468`, `src/data/streaming.rs:8`; both private fields) | 7 (`memory_comprehensive`, `memory_pins`, `sliding_window_storage`, `streaming_in_place_init`; `data_type_sizes` only in comments; SU `main.rs`; NA `bin/memory_color.rs`) | 0 | `src/prelude.rs:125` | narrowed: stays, `pub(crate)` path |
| `memory::MemoryStats` | 1 (`src/data/streaming.rs:9`, `pub use`; returned by `UnifiedStreamingBuffer::memory_stats`) | 3 (`memory_comprehensive`, `memory_pins`, NA `memory_color`) | 0 | `src/prelude.rs:88,117` | stays; public path is `data::streaming::MemoryStats` |
| `memory::ChartMemoryManager` | 0 | 3 (`memory_comprehensive`, `memory_pins`, NA `memory_color`) | 0 | `src/prelude.rs:125,387` | remove |
| `memory::FixedCapacityCollections` | 0 | 3 (same) | 0 | `src/prelude.rs:125` | remove |
| `memory::LabelStorage` | 0 | 3 (same) | 0 | `src/prelude.rs:125,388` | remove |
| `memory::pool::MemoryPoolManager` | 0 | 3 (`memory_pins`, SU, NA `memory_color`) | 0 | none | remove |
| `memory::pool::MemoryPool` | 0 | 2 (`memory_pins`, SU) | 0 | none | remove |
| `memory::pool::PoolSize` | 0 | 2 (`memory_pins`, NA `memory_color`) | 0 | none | remove |
| `memory::pool::{AllocationHandle, PoolStats, MemoryUsage}` | 0 | 0 | 0 (`MemoryUsage` in `examples/` is a different, example-local type) | none | remove |
| `ErrorRecovery` | 1 (its own file; `PipelineConfig.error_recovery` is stored, never read) | 4 (`error_api`, `streaming_pins`, `streaming_in_place_init`, `robustness_streaming`: matches or uses it) | 0 | `src/prelude.rs:117,296,302` | recommendation 15.3 |
| `PipelineConfig` | 1 (own file) | 6 (`error_api`, `streaming_pins`, `streaming_in_place_init`, `streaming_add_source_with`, `robustness_streaming`, `data_type_sizes`) + SU (`main.rs`, 2 lines) | 0 | `src/prelude.rs:117` | recommendation 15.3 |

Facts checked: `fluent` has no consumer outside `src/fluent.rs` and docs; the README example uses `LineChart::builder()`, not `fluent`. `hardware/` names neither module (its `memory`/`fluent` hits are the words in READMEs and build scripts). Every `memory` item other than `ManagedSlidingWindow` and `MemoryStats` has no user in `src/`, `examples/`, `benches/` or `hardware/`; only tests use them, and `MemoryStats` is used by `src/data/streaming.rs` only through the two lines above.

### 15.2 Decisions

**`fluent`: keep public, documented, semver-covered (POLICY.md "Public API policy").** Reasons: it is user-facing, not an internal helper (section 9 said so); it is small (528 lines, four unit tests, `ChartPreset` is already `#[non_exhaustive]`, builders have private fields, `Chart` is a fieldless namespace); 0.4.0 documented the paths `fluent::{Chart, ChartPreset, quick}` (CHANGELOG, MIGRATION.md 84-85 and 351-356), so removal would be a second break for users who just moved to those paths, for no code that depends on it. The cost is that nothing outside its own unit tests exercises it, so 1.0 would freeze an unpinned API. The follow-up pins it. No breaking change, nothing to remove, no `src/data/` interaction, no alloc. *(Later, 2026-12-23: the inputs that `build()` discarded are removed, which is breaking; see 15.4.)*

**`memory`: narrowed.** Decisions:

- `ManagedSlidingWindow` and `MemoryStats` stay (the crate needs them: `StreamingAnimator`, `UnifiedStreamingBuffer`). `MemoryStats` keeps its public path `data::streaming::MemoryStats` through the unchanged `pub use crate::memory::MemoryStats;`. `src/data/streaming.rs` compiles without any edit: it uses `crate::memory::ManagedSlidingWindow` and `crate::memory::MemoryStats`, and both keep that path, as `pub` items inside a `pub(crate) mod memory`. A `pub use` of a `pub` item from a `pub(crate)` module is allowed, and the type is not "private in public" because it is nameable at `data::streaming::MemoryStats`.
- `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage` and all of `memory::pool` (`PoolSize`, `AllocationHandle`, `MemoryPool`, `PoolStats`, `MemoryPoolManager`, `MemoryUsage`) are **removed** (code deleted, not `pub(crate)`, because nothing in the crate uses them and `dead_code` would fail `clippy -D warnings`). They are hidden today, were never reachable from the prelude (D1/section 8), and have no consumer outside tests.
- The module itself changes from `#[doc(hidden)] pub mod memory;` to `pub(crate) mod memory;`. `ManagedSlidingWindow` is in no public signature, only in private fields, so nothing public changes except the hidden path.
- Alloc: removing code adds none. The follow-up must not add any `alloc` use or `Vec` outside `heapless`.
- Not decided here: `ManagedSlidingWindow`'s methods the crate does not call (`len`, `is_empty`, `is_full`, `iter`, `clear`, ... whichever `dead_code` reports once the module is `pub(crate)`). The implementer prunes exactly those the compiler reports and keeps the rest.

### 15.3 `ErrorRecovery` / `PipelineConfig`: recommendation only

`PipelineConfig::error_recovery` is stored and exposed by `with_error_recovery`, but nothing reads it (`src/data/streaming.rs:341,410,428`); the doc comment already says so and the enum is `#[non_exhaustive]` (D9). Recommendation: **keep `ErrorRecovery` and `PipelineConfig` as they are for 1.0** (`#[non_exhaustive]`, documented as "stored, not acted on") and do not implement recovery in 1.0. Reasons: `PipelineConfig` has 6 test files and the SU crate; removing the field breaks `PipelineConfig::new().with_error_recovery(..)` and the size pin (`data_type_sizes`: 16 bytes); implementing it needs error paths in `StreamingDataPipeline` that plan #522 is measuring, and a behaviour that is later added is not breaking because the enum is `#[non_exhaustive]`. If the 1.0 owner prefers not to ship a no-op option, the alternative is to remove only `ErrorRecovery` and the `error_recovery` field and `with_error_recovery` (4 test files and `src/prelude.rs` docs would change; CHANGELOG Breaking changes). This is **carried out after #522 lands**, from the measured tip of `src/data/streaming.rs`; `src/data/` is not edited by this item, by `fluent-impl` or by `memory-impl`.

### 15.4 Exact change list: `fluent-impl`

**Status: done (2026-12-22, `a84c5fe`), then narrowed (2026-12-23, below).** `a84c5fe` pinned the surface in `tests/fluent_api.rs` and documented that `build()` discards `data_from_tuples`, `series` and `title`, which the list below did not cover.

**Decision on the discarded inputs (2026-12-23): narrow (option a).** The builders and `fluent::quick` configure style only, and the caller passes the data to `draw`, as with the core builders.

- Removed: `FluentLineChartBuilder::{data_from_tuples, series, title}`, `FluentBarChartBuilder::{data_from_tuples, title}`, and the `data` argument of `quick::{line_chart, professional_line_chart, embedded_line_chart, bar_chart}`. The four functions stay, without arguments.
- Why: `LineChart` and `BarChart` hold no data and `draw` takes it as an argument, so nothing is lost and no input is ignored. The API to keep through 1.x gets smaller. With no input left that has a capacity, there is no overflow to report (`data_from_tuples` replaced too much data by an empty series, `series` dropped the points and series beyond its capacity, and `title` dropped a title over 64 bytes). `size_of` on x86_64 with `Rgb565` goes from 19,056 to 24 bytes for the line builder and from 2,200 to 16 for the bar builder; the old line builder alone took most of a 24 KiB RAM. No alloc.
- Rejected: deliver (option b), a terminal method or return type that hands back the chart with its data and draws the title. It needs new public types with fixed capacities, an overflow error and a second way to draw, all frozen for 1.x. It copies data the caller already has into a buffer on the stack. The title needs new text drawing (font, position, reserved space), because line and bar `draw` never read `ChartConfig::title`, and changing `draw` was out of scope. Nothing in the crate, the examples or the board crates uses these inputs (15.1). Such a type can still be added in a 1.x release without a break.
- Also rejected: removing `quick`. MIGRATION.md already sends `prelude::fluent_quick` users there, and without arguments the functions ignore nothing.
- Pinned by `tests/fluent_api.rs` (surface, style, drawn output equal to the core builders, builder size) and by `compile_fail` doctests in `src/fluent.rs` for the removed inputs. A line or bar chart still has no built-in title: draw it with `embedded_graphics::text::Text`.

The original list of `fluent-impl`, kept as a record (its point 1 names the inputs removed since):

No `src/` behaviour change, no removal. Files:

1. `tests/fluent_api.rs` (new): pin the kept surface by path. `use embedded_charts::fluent::{Chart, ChartPreset}`; build `Chart::line::<Rgb565>()...build()` and `Chart::bar::<Rgb565>()...build()` with `data_from_tuples`, `series`, `color`, `title`, `preset(ChartPreset::...)`, `line_width`, `with_markers`, `marker_size`, `bar_width`; call each `fluent::quick` function (`line_chart`, `professional_line_chart`, `bar_chart`, `embedded_line_chart` and any other `pub fn` in `src/fluent.rs:426-528`); name `FluentLineChartBuilder` and `FluentBarChartBuilder` in a type position; a wildcard-arm `match` on `ChartPreset`. Use `heapless` types only; no `alloc`, no `Vec`/`String` from std outside the test harness (the test file may use `std`).
2. `src/lib.rs` (the crate docs, ~line 361): keep the `[`fluent`]` bullet; no change to `pub mod fluent;` (~line 399).
3. `docs/CHANGELOG.md`: no Breaking or Removed line. Optional under `### Added`: "`fluent` is covered by `tests/fluent_api.rs`." Do not add a breaking-change line.
4. `src/prelude.rs` is not touched by this item (it is owned by `memory-impl` for the line 125 text; the `fluent` lines 86, 121, 347 stay as they are).

### 15.5 Exact change list: `memory-impl`

**Status: done (2026-12-22).** `memory` is private and holds only `ManagedSlidingWindow` and `MemoryStats`; the rest is deleted. Where the result differs from the list below:

- The module is `#[cfg(feature = "animations")] pub(crate) mod memory;`: its two users are behind `animations`, so without the gate a build without that feature warns about dead code.
- `cargo clippy` reported one dead method, `ManagedSlidingWindow::is_full`. It was first pruned (`e63c9d3`) and then restored (`54251b1`): `UnifiedStreamingBuffer` in `src/data/streaming.rs` calls it since `1f90a0a` (incremental streaming bounds), so the two changes together did not compile. The moved tests still read the private `full` flag.
- Point 7 was wrong that `memory_color` exercises only `memory` items: it is also the link guard for the palette and theme API. The memory half is deleted and the rest is now `tests/no-alloc-link/src/bin/color_theme.rs`. No workflow names either bin (the `no-alloc-link` job builds all bins and runs `check-coverage.sh`).
- `tests/no-alloc-link/check-coverage.sh` no longer requires `memory` symbols: the window is inlined into its callers after LTO.
- `scripts/stack_usage_data.sh` expects 33 scenarios (was 37). A run after the change gave the same checks; `streambuffer`, `streamsource` and `pipeline` each use 8 B less stack, all others are unchanged.
- `docs/api/*.txt` are regenerated: `MemoryStats` is now listed in full at `data::streaming` and `data` instead of as a bare `pub use`.

Run after `fluent-impl` (both edit `src/lib.rs` and `docs/CHANGELOG.md`).

1. `src/lib.rs` (~lines 419-421): replace the comment and `#[doc(hidden)] pub mod memory;` by `pub(crate) mod memory;` with a one-line comment: "Fixed-capacity sliding window and its stats. Internal: `MemoryStats` is public as `data::streaming::MemoryStats`."
2. `src/memory.rs`: delete `FixedCapacityCollections`, `ChartMemoryManager` (and its `Default`), `LabelStorage` (and its `Default`), the `pub mod pool;` and the `pub use pool::{...}` line, and their unit tests. Keep `MemoryStats` (with its `#[non_exhaustive]`, `new`, `update_usage`, `utilization_percent`, `is_above_threshold`) and `ManagedSlidingWindow`. Prune only the methods `cargo clippy` reports as dead; do not add `#[allow(dead_code)]`.
3. `src/memory/pool.rs`: delete the file (and the `src/memory/` directory).
4. `src/prelude.rs`: line 125 (the table row for `embedded_charts::memory`) is replaced by a row saying the module is gone and `MemoryStats` is at `data::streaming::MemoryStats`; the `compile_fail,E0432` doctest at lines 384-389 keeps both `ChartMemoryManager` and `LabelStorage` imports, retitled "Removed memory managers". This leaves `src/data/streaming.rs` untouched.
5. Tests of `ManagedSlidingWindow` that import `embedded_charts::memory` can no longer compile outside the crate. Move them into `src/memory.rs` `#[cfg(test)]` unit tests, then delete the files: `tests/sliding_window_storage.rs` (5 tests) and the `ManagedSlidingWindow`/`MemoryStats` tests of `tests/memory_pins.rs` (13 tests) and `tests/memory_comprehensive.rs` (15 tests); delete both files afterwards. `tests/streaming_in_place_init.rs` (9 tests): move the `ManagedSlidingWindow::reset`/`memory_stats` tests (lines 4-80) into `src/memory.rs`, keep the streaming-pipeline tests there. `tests/data_type_sizes.rs` needs no change (comments only).
6. `tests/stack-usage-data/src/main.rs`: remove the `memory::pool::{MemoryPool, MemoryPoolManager}` import (line 42), `type PoolManager` (68), the `MemoryPool` probe (~703) and the `ManagedSlidingWindow` probes (~267, 820-824, 928). If the window's stack use is still wanted, measure it through `StreamingAnimator` or `UnifiedStreamingBuffer`, which are public. Regenerate the results table the crate documents, only if a measurement run is possible; otherwise note it in the report.
7. `tests/no-alloc-link/src/bin/memory_color.rs`: delete the bin (it exercises only removed items plus `ManagedSlidingWindow`/`MemoryStats`), and its entry in the crate's manifest or runner if one lists it. Check that `tests/no-alloc-link` still has a bin that links `ManagedSlidingWindow` through `animations.rs`; it has (`bin/animations.rs`).
8. `docs/CHANGELOG.md`, under `[Unreleased]` / `### Breaking changes`: "The hidden `embedded_charts::memory` module is removed from the public API: `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow` and `memory::pool::{AllocationHandle, MemoryPool, MemoryPoolManager, MemoryUsage, PoolSize, PoolStats}` are gone or private. None had a user in the crate or in any example, benchmark or board crate. `MemoryStats` stays at `data::streaming::MemoryStats`."
9. `docs/MIGRATION.md`: add the same removal to its memory row (it lists memory among the `#[non_exhaustive]` modules, line 4).
10. This file, sections 2 and 9 (the `pub mod memory` rows): append "(removed: section 15)".

Gates for both: `cargo fmt --check`, `cargo clippy --all-features -- -D warnings`, tests with default and with all features, the 1.88.0 check, the `thumbv6m-none-eabi` build, and `git diff --stat` shows no change under `src/data/`, `src/error.rs`, `src/platform/`, `src/render/optimized.rs`, `src/render/aa.rs`, `hardware/` or `.github/`.

## 16. Open for the 1.0 owner: `StreamingDataPipeline::current_data` (2026-12-22)

`current_data()` is always empty: the sources hold `Point2D`, the animator holds the generic `T: DataPoint`, and nothing converts one into the other. For now the rustdoc says so and `tests/streaming_pipeline_data.rs` pins it. No way was found to pass the points on without changing the public API or using `unsafe`, which the crate denies.

To decide before 1.0, which freezes the method: either add a conversion from `Point2D` (a method on `DataPoint`, a `T: From<Point2D>` bound, which breaks other `T`, or a method for `StreamingDataPipeline<Point2D, N>` only), or remove `current_data` and the animator (breaking). Forwarding every new point, not only the newest, also needs a read position per source, which grows the pipeline.

## 17. Open for the 1.0 owner: animation, streaming and gauge questions (2026-12-26)

Nothing here is decided. Each statement about the code was checked at `3970164`. "Breaks API" means that code using the public API could stop compiling; "pictures" means the pixels a chart draws. Changes of behaviour that do neither are named where they matter. The streaming types draw nothing themselves.

### 17.1 Which way does the semicircle gauge open?

`src/chart/gauge.rs`, `GaugeChart::get_angle_range`: the question, the current behaviour and the choice are in [section 13.2](#132-open-follow-ups).

### 17.2 `StreamingDataPipeline`: tie the type to `Point2D`, or convert?

`src/data/streaming.rs`, `StreamingDataPipeline::current_data`: see [section 16](#16-open-for-the-10-owner-streamingdatapipelinecurrent_data-2026-12-22). One option to add to those listed there: drop the parameter `T` and always animate `Point2D`. That breaks API for every user who names the type.

### 17.3 Options that are stored and have no effect: implement, deprecate or remove?

For all of them, `#[deprecated]` breaks no API and changes no pictures (users get warnings, which fail a build that denies them). Removal breaks API: the gauge style structs have public fields and are not `#[non_exhaustive]`, and the streaming fields, setters and enums are public.

**Gauge** (`src/chart/gauge.rs`). `GaugeChartBuilder` has no method that sets any of these: `GaugeChart::style` only reads them.

| Option | Now | Implementing it: API | Implementing it: pictures |
|---|---|---|---|
| `GaugeChartStyle::value_display` (`ValueDisplayStyle`) | no value text is drawn; `Some` by default | a builder method to set it would be an addition | every default gauge changes, unless the default becomes `None` |
| `GaugeChartStyle::tick_style` (`TickStyle`) | no tick marks are drawn; `Some` by default | as above | as above |
| `NeedleStyle::animated` | `draw` shows the value it is given; `true` by default | needs a new way to pass time or the previous value to the gauge | first and final frames can stay; frames in between are new |
| `ThresholdZone::label` | not drawn; `None` in the default zones and in zones added with `GaugeChartBuilder::add_threshold_zone` | setting it needs a new builder method, an addition | gauges without labels stay the same |

`ArcStyle::value_color` (no value arc is drawn) and the title set with `GaugeChartBuilder::with_title` (stored, not drawn) are in the same position.

**Streaming** (`src/data/streaming.rs`), the items whose rustdoc says they have no effect or are not implemented:

- `StreamingConfig::auto_prune` and `StreamingConfig::max_data_age`, and the count `StreamingMetrics::pruned_points`;
- `SourceConfig::update_interval`, `SourceConfig::priority` and `SourceConfig::max_errors`;
- `ManagerConfig::global_update_rate`, `ManagerConfig::enable_sync` (nothing is synchronized; it only controls the write in 17.4) and `ManagerConfig::memory_strategy` (`MemoryStrategy`);
- `ChartType`, the `pipeline_id` argument of `StreamingChartManager::add_chart`, and `ChartInstanceConfig::priority`, `animations_enabled` and `memory_limit_bytes`;
- `ManagerMetrics::total_memory_usage`, `SyncState::pending_sync_count` and `SyncState::sync_drift_us`;
- `ErrorRecovery`: see 17.7.

`StreamingConfig::buffer_capacity`, `StreamingConfig::update_interval` and `PipelineConfig::sync_mode` are not read either, although their rustdoc does not say so.

Implementing one adds behaviour and need not break API. Age pruning and anything timed need a clock: `UnifiedStreamingBuffer::push_with_timestamp` takes a time, but `push` and `StreamingDataSource::update` do not.

### 17.4 The ignored update rate and `SyncState::last_sync_time`

`src/data/streaming.rs`:

- `StreamingDataPipeline::with_config` ignores its `update_rate_hz` argument, and so does `StreamingDataPipeline::new`, which calls it.
- `SyncState::last_sync_time` is not a time. `StreamingChartManager::update` writes to it (in `update_sync_state`, only if `enable_sync` is set) the number of `update` calls made before this one. Its `delta_time` argument is ignored.

| Option | Breaks API | Pictures |
|---|---|---|
| Keep both and document them | no | no |
| Rate: remove the argument from `new` and `with_config` | yes | no |
| Rate: use it, for example to limit how often `update` does work | no, but the behaviour changes | no |
| Sync time: add up `delta_time` in `update` | no, but the value changes | no |
| Sync time: rename or remove the accessor | yes | no |

### 17.5 `MonotonicTimeProvider::from_ticks` needs an unrelated type parameter

`src/time.rs`, `MonotonicTimeProvider::from_ticks`: it sits in the generic `impl<F>`, does not use `F`, and `F` cannot be inferred, so a call reads `MonotonicTimeProvider::<fn() -> u64>::from_ticks(..)`. The rustdoc says so and shows it.

| Option | Breaks API | Pictures |
|---|---|---|
| Keep it as documented | no | no |
| Add a constructor or free function that needs no parameter, and deprecate `from_ticks` | no | no |
| Move `from_ticks` to `impl MonotonicTimeProvider<fn() -> Microseconds>`, so that the plain path resolves | yes, for callers that wrote another type for `F`; `::<fn() -> u64>` keeps working | no |

### 17.6 Should `MultiStateAnimator` clamp like `ChartAnimator`?

`src/animation.rs`: `ChartAnimator::value_at` and `value_into` treat a progress above 100 as 100. `MultiStateAnimator::add_keyframe`, `value_at` and `value_into` do not: `Progress` is a `u8`, a keyframe can sit at any value up to 255, and a query between keyframes above 100 interpolates between them. A query past the last keyframe gives the last state.

| Option | Breaks API | Effect |
|---|---|---|
| Keep and document the difference | no | none |
| Clamp the query to 100 | no | keyframes above 100 are never reached |
| Clamp in both `add_keyframe` and the queries | no | a keyframe above 100 is moved to 100 |
| Make `add_keyframe` return an error above 100 | no signature change | calls that succeed today fail |

None changes the pictures of a chart by itself; a program that draws the animator's values sees the new values.

### 17.7 `ErrorRecovery` and `PipelineConfig`

`src/data/streaming.rs`: see [section 15.3](#153-errorrecovery--pipelineconfig-recommendation-only).

### 17.8 A gauge larger than its viewport draws outside it

`src/chart/gauge.rs`, `Chart::draw` for `GaugeChart`: the radius is used as set and nothing is clipped to the viewport. Rule R2 of [ROBUSTNESS.md](ROBUSTNESS.md) forbids this; the two `containment_in_a_viewport_smaller_than_the_radius` tests of the gauge in `tests/chart_metamorphic.rs` are ignored for it and still fail.

The figures below are from the study `gauge-clip-study` (host and QEMU, floating-point, commit `0101e5a`, no board). Its patch is not in the repository and the figures were not measured again here. None of the options breaks API, and A to C gave identical pixels inside the viewport.

| Option | Pictures | Gauge stack (2092 B before) | Code, one gauge on thumbv6m (21,968 B before) | Draw calls of gauges that fit |
|---|---|---|---|---|
| A: always draw through a clipped target | oversized gauges are cut | +204 B | +4,468 B | up to 6 more in 370 of 20,683 cases |
| B: clip only if the gauge does not fit | oversized gauges are cut | +196 B | +13,628 B | up to 6 more in 298 cases |
| C: clip inside the gauge's own drawing code (the study's recommendation) | oversized gauges are cut | -32 B | +676 B | unchanged |
| Document the exception to R2 | unchanged | 0 | 0 | unchanged |

A gauge that is cut can lose its arcs altogether: a radius of 80 on a full circle in a 100 by 100 viewport leaves only the hub and part of the needle. With C the study saw no other change, except that on a target wider than 8192 px with a narrower viewport the arcs would take the other drawing path (not tested).

### 17.9 Custom gauge angles that are not finite or very large

`src/chart/gauge.rs`, `GaugeType::Custom`, `GaugeChartBuilder::build` (and `check_value_range`): `build` checks the value range only and accepts any angle. The rustdoc of `GaugeType::Custom` states no limit. Internally, angles that are not finite or beyond ±36,000 degrees (`MAX_SEGMENT_ANGLE`) switch the arcs to the exact-ring drawing (`GaugeChart::segments_drawable`). The `GaugeChartBuilder::build()` row of the inventory in [ROBUSTNESS.md](ROBUSTNESS.md) lists a NaN or huge start or sweep angle among its inputs and accepts either an error (`InvalidRange`) or a clamp, which the inventory defines as saturating to a valid value. `build` does neither for an angle. For a bad value range it returns `InvalidConfiguration`, not `InvalidRange`.

Seen on the host with a radius of 24 and a 180 degree sweep from the start angle, under `floating-point` and `fixed-point`: `draw` returns `Ok` in every case. With a NaN or infinite start no arc is drawn; `floating-point` shows only the hub, `fixed-point` also a needle pointing at 0 degrees. At 3,600,000 degrees the needle is still right under `floating-point` and wrong under `fixed-point`, whose number type cannot hold that many radians.

| Option | Breaks API | Pictures |
|---|---|---|
| `build` returns `InvalidConfiguration` for an angle that is not finite | no signature change; calls that succeed today fail | those gauges are no longer built |
| The same, and also beyond a fixed limit | as above | gauges with large angles that draw today are refused |
| `build` clamps: a huge angle is saturated to a fixed limit, and NaN or infinity, which have no nearest valid value, becomes a chosen angle | no | gauges with angles beyond the limit or not finite can change |
| Keep accepting them and document the limit (finite, within ±36,000 degrees) | no | unchanged |
| Reduce large finite angles to one turn before use (does not cover NaN or infinity) | no | can move pixels of gauges with large angles; must keep the sweep |
