# Public API review for v1.0.0

ROADMAP.md v1.0.0 asks to "review and narrow the public API (prelude, error types)". This document is the review: an inventory of the prelude, the crate root and the error types, who uses each item, and a proposal that three follow-up items carry out (section 5). It changes no code. The rules it applies are in [POLICY.md](POLICY.md#public-api-policy).

It replaces the earlier proposal that was in this file (plan #713, taken at commit `0bc54ab`).

**Snapshot.** Everything below is for commit `32d879d` (tip of `main`, version 0.4.0 plus Unreleased). File and line numbers refer to that commit.

**Summary of the proposal.**

- The prelude has 262 top-level names, a glob of `embedded_graphics::prelude`, and three submodules with 40 more names. 95 names move out of the prelude (each stays reachable by its module path), 2 type aliases are removed, 1 more removal is deferred. 167 top-level names stay.
- The five error enums, `DataErrorKind`, `ErrorContext` and `ErrorRecovery` become `#[non_exhaustive]`. `ChartError::ConfigurationError` merges into `ChartError::InvalidConfiguration`. `From<LayoutError>` and `From<RenderError>` stop discarding the source error.
- Everything that needs an edit in a file reserved for plans #707, #709, #710 or #711 is tagged DEFERRED.
- The NOW part was tried on a scratch copy (section 4.6). It needs explicit imports in 6 example files and edits at four places in `tests/error_comprehensive.rs`. No hardware crate, board example, bench or other test needs a change.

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

The groups and their order are those of the file. "From" is the module the name is re-exported from, relative to the crate root. "Proposal" is explained in section 4.

### 1.1 Top-level re-exports

#### Math abstraction layer

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `Math` | `math` | – | · | · | · | · | · | · | 1 | · | 7 | **move out** (NOW) |
| `Number` | `math` | – | · | · | · | · | · | · | · | · | 18 | **move out** (NOW) |
| `NumericConversion` | `math` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |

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
| `BackgroundStyle` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `CompactLegend` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `CompactLegendBuilder` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `CustomLegend` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `CustomLegendBuilder` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `DefaultLegend` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `DefaultLegendEntry` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `DefaultLegendRenderer` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `Legend` | `legend` | – | · | · | · | · | · | · | · | · | 10 | keep |
| `LegendAlignment` | `legend` | – | 2 | · | · | · | · | · | · | · | · | keep |
| `LegendBuilder` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `LegendEntry` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `LegendEntryType` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `LegendMargins` | `legend` | – | 2 | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `LegendOrientation` | `legend` | – | 15 | · | · | · | · | · | · | · | 1 | keep |
| `LegendRenderer` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `LegendStyle` | `legend` | – | · | · | · | · | · | · | · | · | · | keep |
| `PositionCalculator` | `legend` | – | 7 | · | · | · | · | · | · | · | · | keep |
| `SpacingStyle` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `StandardLegend` | `legend` | – | 2 | · | · | · | · | · | · | · | · | keep |
| `StandardLegendBuilder` | `legend` | – | 15 | · | · | · | · | · | · | · | 1 | keep |
| `StandardLegendRenderer` | `legend` | – | 16 | · | · | · | · | · | · | · | · | keep |
| `SymbolStyle` | `legend` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `TextStyle` | `legend` | – | · | · | · | · | · | · | · | · | 1 | **move out** (NOW) |
| `CompactLegendEntry` | `legend::types` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `CustomLayoutParams` | `legend::types` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `CustomLegendEntry` | `legend::types` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `LegendMarkerShape` | `legend::types` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `LegendMarkerStyle` | `legend::types` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `StandardLegendEntry` | `legend::types` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `SymbolShape` | `legend::types` | – | 2 | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `LegendPos` | `legend::position` | – | 15 | · | · | · | · | · | · | · | 1 | keep |

#### Axes types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `AxisConfig` | `axes` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `AxisOrientation` | `axes` | – | · | · | 8 | · | · | · | · | · | · | keep |
| `AxisPosition` | `axes` | – | · | · | 7 | · | · | · | · | · | · | keep |
| `AxisStyle` | `axes` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `AxisValue` | `axes` | – | · | · | 2 | · | · | · | · | · | · | **move out** (NOW) |
| `CustomAxisBuilder` | `axes` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `CustomTickGenerator` | `axes` | – | · | · | 3 | · | · | · | · | · | · | **move out** (NOW) |
| `LinearAxis` | `axes` | – | · | · | 7 | · | · | · | · | · | 3 | keep |
| `LinearAxisBuilder` | `axes` | – | · | · | 1 | · | · | · | · | · | · | keep |
| `LinearTickGenerator` | `axes` | – | · | · | 8 | · | · | · | · | · | 1 | **move out** (NOW) |
| `TickStyle` | `axes` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `presets` | `axes::builder` | – | 3 | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `Axis` | `axes::traits` | – | · | · | 3 | · | · | · | · | · | 7 | keep |
| `AxisRenderer` | `axes::traits` | – | · | · | 2 | · | · | · | · | · | · | **move out** (NOW) |
| `Tick` | `axes::traits` | – | · | · | 3 | · | · | · | · | · | 4 | **move out** (NOW) |
| `TickGenerator` | `axes::traits` | – | · | · | 5 | · | · | · | · | · | · | **move out** (NOW) |

#### Axis range calculation

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `calculate_nice_range` | `axes::range` | – | · | · | · | · | · | · | · | · | 1 | **move out** (NOW) |
| `calculate_nice_ranges_from_bounds` | `axes::range` | – | 1 | · | · | · | · | · | · | · | 1 | **move out** (NOW) |
| `calculate_nice_ranges_separate_config` | `axes::range` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `RangeCalculationConfig` | `axes::range` | – | 1 | · | · | · | · | · | · | · | 1 | **move out** (NOW) |

#### Grid types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `CustomGrid` | `grid` | – | · | · | 2 | · | · | · | · | · | · | **move out** (NOW) |
| `CustomGridBuilder` | `grid` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `GridBuilder` | `grid` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `GridContainer` | `grid` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `GridLineStyle` | `grid` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `GridSpacing` | `grid` | – | 1 | · | 3 | · | · | · | · | · | 2 | keep |
| `GridStyle` | `grid` | – | · | · | 3 | · | · | · | · | · | 1 | keep |
| `GridSystem` | `grid` | – | 1 | · | 3 | · | · | · | · | · | 1 | keep |
| `GridType` | `grid` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `GridVisibility` | `grid` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `LinearGrid` | `grid` | – | · | · | 3 | · | · | · | · | · | 2 | keep |
| `LinearGridBuilder` | `grid` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `MajorGridStyle` | `grid` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `MinorGridStyle` | `grid` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `TickBasedGrid` | `grid` | – | · | · | 2 | · | · | · | · | · | 1 | **move out** (NOW) |
| `TickBasedGridBuilder` | `grid` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `DefaultGridRenderer` | `grid::traits` | – | · | · | 2 | · | · | · | · | · | · | **move out** (NOW) |
| `Grid` | `grid::traits` | – | · | · | 3 | · | · | · | · | · | 15 | keep |
| `GridConfiguration` | `grid::traits` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `GridOrientation` | `grid::traits` | – | · | · | 3 | · | · | · | · | · | 1 | move out, DEFERRED (#709) |
| `GridRenderer` | `grid::traits` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `TickAlignedGrid` | `grid::traits` | – | · | · | 2 | · | · | · | · | · | · | **move out** (NOW) |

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

#### Streaming types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `ChartInstance` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `ChartInstanceConfig` | `data::streaming` | `animations` | 1 | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `ChartType` | `data::streaming` | `animations` | 1 | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `ErrorRecovery` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `ManagerConfig` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `ManagerMetrics` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `MemoryStrategy` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `MonitoringLevel` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `PipelineConfig` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `PipelineMetrics` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `SourceConfig` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `SourceState` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `StreamingChartManager` | `data::streaming` | `animations` | 1 | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `StreamingConfig` | `data::streaming` | `animations` | 1 | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `StreamingDataPipeline` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `StreamingDataSource` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `StreamingMetrics` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `SyncMode` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `SyncState` | `data::streaming` | `animations` | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `UnifiedStreamingBuffer` | `data::streaming` | `animations` | 1 | · | · | · | · | · | · | · | · | **move out** (NOW) |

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

#### Rendering types

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `ChartRenderer` | `render` | – | 1 | · | 3 | · | · | · | · | · | · | **move out** (NOW) |
| `ClippingRenderer` | `render` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `EnhancedChartRenderer` | `render` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `PrimitiveRenderer` | `render` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `AnimationFrameRenderer` | `render` | `animations` | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `TextRenderer` | `render::text` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |

#### Memory management

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `ChartMemoryManager` | `memory` | – | · | · | 1 | · | · | · | · | · | 1 | **move out** (NOW) |
| `FixedCapacityCollections` | `memory` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `LabelStorage` | `memory` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `ManagedSlidingWindow` | `memory` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |
| `MemoryStats` | `memory` | – | · | · | 1 | · | · | · | · | · | · | **move out** (NOW) |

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
| `fluent_quick` | `fluent` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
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

#### heapless

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `String` | `heapless` | – | 9 | · | 8 | · | · | · | 1 | 2 | 1 | **move out** (NOW) |
| `Vec` | `heapless` | – | 10 | · | 26 | · | 4 | · | · | 2 | 8 | **move out** (NOW) |

#### heapless utilities

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `sizes` | `heapless_utils` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `string` | `heapless_utils` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `vec` | `heapless_utils` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `CircularBuffer` | `heapless_utils` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `HeaplessConfig` | `heapless_utils` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |
| `HeaplessPool` | `heapless_utils` | – | · | · | · | · | · | · | · | · | · | **move out** (NOW) |

#### Macros

| Name | From | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | DOC | Proposal |
|---|---|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `heapless_string!` | crate root (`#[macro_export]`) | – | · | · | · | · | · | · | · | · | 1 | **move out** (NOW) |
| `heapless_vec!` | crate root (`#[macro_export]`) | – | · | · | · | · | · | · | · | · | 1 | **move out** (NOW) |
| `data_points!` | crate root (`#[macro_export]`) | – | · | · | 1 | · | · | · | · | · | 7 | keep |
| `chart_config!` | crate root (`#[macro_export]`) | – | · | · | · | · | · | · | · | · | 4 | keep |

### 1.2 `embedded_graphics::prelude::*`

`src/prelude.rs:323` also re-exports the whole embedded-graphics prelude as a glob. These are the names from it that some consumer uses; the others (`GrayColor`, `IntoStorage`, `PointsIter`, `ContainsPoint`, `Angle`, `AngleUnit`, `OffsetOutline`, `ImageDrawable`, `DrawTargetExt`, `StyledDrawable` and so on) are not named anywhere. Proposal: keep the glob (section 4.1).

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

`prelude::types`, `prelude::constants` and `prelude::quick` are public modules defined in `src/prelude.rs` (lines 339, 396, 426). No consumer names `prelude::types::` or `types::` from the prelude. `constants::` and `quick::` are used through the glob as shown.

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
| `StandardMemoryManager` | `prelude::types` | – | · | · | · | · | · | · | · | · | · | **remove** (NOW) |
| `StandardLabelStorage` | `prelude::types` | – | · | · | · | · | · | · | · | · | · | **remove** (NOW) |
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

`data_points!`, `chart_config!` (defined in `src/prelude.rs:577` and `:606`), `heapless_string!` and `heapless_vec!` (defined in `src/heapless_utils.rs`) are `#[macro_export]`, so they live at the crate root (`embedded_charts::data_points!`) whether or not the prelude re-exports them. Their rows are in the "Macros" table of 1.1. `data_points!` unwraps on a full series (256 points); that is a behaviour question, not a naming one, and is left as it is.

### 1.5 What the numbers show

- 131 of the 262 top-level names are not named by any consumer (EX to HW). Most are builders and style structs that are reached through `X::builder()` and never spelled out, so "not named" is not "not needed"; it is a reason to look, not a verdict.
- Whole groups with no consumer outside one test file or one example: the streaming manager types (20 names, 1 example), `memory` (5 names, 1 test file), `render` (6 names, 1 example and 3 test files), `heapless_utils` (6 names, none), the compact, custom and default legend variants (none), `prelude::types` (none).
- `String` and `Vec` are `heapless::String` and `heapless::Vec`. A glob import replaces the standard `String` and `Vec` with them in the importing file. Only `examples/basic/stacked_bar_chart.rs` relies on this (section 4.6); every other file that uses heapless collections imports them by path.
- `TextStyle` (legend) has the same name as `embedded_graphics::text::TextStyle`. `LegendMarkerShape`, `LegendMarkerStyle`, `LegendPos` and `GaugeTickStyle` exist only as prelude aliases, because their real names (`MarkerShape`, `MarkerStyle`, `LegendPosition`, `TickStyle`) collide with other prelude names.
- `fluent_quick` (an alias of `fluent::quick`) and `prelude::quick` are two different "quick start" modules. Nothing uses `fluent_quick`.

## 2. Inventory of the crate root (`src/lib.rs`)

The cells count files that name the item through `embedded_charts::<item>` (in a `use` or a path).

| Item | Line | cfg | EX | BD | TS | NS | BN | FR | M5 | HW | Verdict |
|---|--:|---|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `pub mod math` | 368 | – | 1 | · | 3 | · | 2 | · | · | · | Keep. `math::backends::*` is re-exported as a glob; trimming it waits for plan #716 (math backends), no change here. |
| `pub mod chart` | 371 | children per chart feature | 13 | · | 19 | 1 | 6 | · | · | · | Keep. Every chart file is re-exported with `pub use x::*`, so each `pub` item in them is API. Reserved for #709 and #707: DEFERRED. |
| `pub mod data` | 372 | `streaming` needs `animations` | 6 | · | 27 | 1 | 6 | · | · | · | Keep. `data::streaming::*` is also re-exported at `data::`; the documented path after the prelude change is `data::streaming::`. |
| `pub mod fluent` | 373 | – | · | · | · | · | · | · | · | · | Keep. No consumer uses it; only its own doc-tests do. `FluentChart` and `ChartPreset` stay in the prelude, `fluent_quick` leaves it. |
| `pub mod layout` | 374 | – | · | · | 1 | · | · | · | · | · | Keep. |
| `pub mod render` | 375 | `aa` needs `anti-aliasing` | 1 | · | 4 | · | 2 | · | 1 | · | Keep `render::base` items by path, out of the prelude. `render::optimized` and its re-exports (`DisplayType`, `EPaperRenderer`, `OLEDRenderer`, `OptimizedRenderer`, `TFTRenderer`): pending plan #711's measurements, no decision here. |
| `pub mod style` | 376 | – | 1 | · | 10 | · | · | · | · | · | Keep. |
| `pub mod grid` | 379 | – | · | · | 5 | · | · | · | · | · | Keep. Only the core names stay in the prelude. |
| `pub mod animation` | 383 | `animations` | 2 | · | 2 | · | · | · | · | · | Keep. |
| `pub mod time` | 386 | – | · | · | 1 | · | · | · | · | · | Keep. |
| `pub mod axes` | 388 | – | 1 | · | 13 | · | · | · | · | · | Keep. Only the core names stay in the prelude. |
| `pub mod legend` | 390 | – | · | · | · | · | · | · | · | · | Keep. Only the standard legend stays in the prelude. |
| `pub mod memory` | 393 | – | · | · | 1 | · | · | · | · | · | Keep by path, out of the prelude. One test file is its only consumer. |
| `pub mod platform` | 396 | children per target | 1 | · | 1 | · | 1 | · | 1 | · | Pending plan #711's measurements, no decision here. |
| `pub mod heapless_utils` | 399 | – | · | · | · | · | · | · | · | · | Keep by path, out of the prelude. No consumer. |
| `pub mod dashboard` | 402 | – | 1 | · | 1 | · | · | · | · | · | Keep. Not in the prelude, which is right. `src/dashboard/panel.rs` is not in the module tree (section 3.10). |
| `pub mod prelude` | 405 | – | 42 | 2 | 34 | 2 | 8 | 1 | 1 | 2 | Narrow (section 4.1). The counts are the files with `prelude::*`. |
| `pub mod error` | 408 | – | 1 | · | 21 | · | · | · | · | · | Keep, narrow (section 4.2). |
| `pub mod interaction` | 412 | `interaction` | 1 | · | · | 1 | · | · | · | · | Reserved for #707, no decision here. |
| `pub use embedded_graphics` | 415 | – | · | · | · | · | · | · | · | · | Keep. POLICY.md tells users to prefer it. |
| `pub use heapless` | 416 | – | · | · | · | · | · | · | 1 | · | Keep. POLICY.md tells users to prefer it. `hardware/m5stack-core-basic` uses `embedded_charts::heapless::String`. |
| `pub use math::{Math, Number}` | 419 | – | · | · | · | · | · | · | 1 | · | Keep. `hardware/m5stack-core-basic` uses `embedded_charts::Math`. |
| `pub const VERSION` | 422 | – | · | · | · | · | · | · | · | · | Keep. |
| `pub mod config` | 425 | – | · | · | · | · | · | · | · | · | Keep. `has_std`, `has_floating_point`, `has_fixed_point`, `has_integer_math`, `has_animations`, `math_backend`, `system_category`, all `const fn`. No consumer, but the crate docs point to `config::math_backend`. |

Private items: `extern crate std` (line 360) and `extern crate alloc` (line 365). The crate-level attributes `#![deny(missing_docs)]` and `#![deny(unsafe_code)]` stay.

`src/lib.rs` needs no change for the proposal. The module list in its docs (lines 336 to 350) does not mention `dashboard`, `heapless_utils`, `platform` or `interaction`; that is a documentation gap for the prelude item to close if it touches the file.

## 3. Error types

`src/error.rs` defines `ErrorContext`, `ChartError`, `DataError`, `DataErrorKind`, `AnimationError` (feature `animations`), `LayoutError`, `RenderError`, five `*Result` aliases, five `From` impls, `Display` for the five enums and, with `std`, `std::error::Error` for them. `ErrorRecovery` is in `src/data/streaming.rs:274`. None of them is `#[non_exhaustive]`; nothing in the crate is.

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
| `std::error::Error for ChartError` | 604 | `source()` returns the wrapped `DataError`, `RenderError`, `LayoutError`, `AnimationError`. |
| `ErrorContext` | 82 | `Copy` struct with three public fields (`operation`, `hint`, `numeric_context`) and two `const fn` constructors: `new` (called at `src/error.rs:325`) and `with_numeric` (`:284`, `:299`, `:314`). Read by `Display for DataError`. No struct literal outside `src/error.rs`; `tests/error_comprehensive.rs` calls the constructors. Not in the prelude. |
| `DataErrorKind` | 368 | Not in the prelude. |

### 3.9 `ErrorRecovery`

`pub enum ErrorRecovery { StopOnError, ContinueOnError, RetryOnError }` (`src/data/streaming.rs:274`, feature `animations`) is the type of the public field `PipelineConfig::error_recovery` (`:256`). The field is set once, in `PipelineConfig::default()` (`:303`), and **never read**: the pipeline behaves the same for every value. `StopOnError` and `RetryOnError` are never constructed. No example, test, bench or hardware crate names the type or the field. It is in the prelude today.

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

**NOW** means a follow-up item of this plan can do it without touching a reserved file. **DEFERRED** means it needs an edit in `src/chart/**` (plan #709), `src/platform/**` or `src/render/optimized.rs` (#711), `hardware/**` (#710), or `src/chart/heatmap.rs`, `src/chart/boxplot.rs`, `src/chart/error_bar.rs`, `src/interaction.rs` (#707); it waits for that plan to finish and is not part of the follow-up items. Per-name proposals for the prelude are in the last column of the tables in section 1; the tables here give them per area with the reason.

Hard constraint, applied throughout: a name that `hardware/frdm-mcxa153`, `hardware/m5stack-core-basic` or `examples/boards/*` takes from `prelude::*` stays in the prelude (section 4.5).

### 4.1 Prelude

| Area | Proposal | Tag | Names | Reason |
|---|---|---|---|---|
| Math | move out | NOW | `Math`, `Number`, `NumericConversion` | Backend plumbing. `Math` and `Number` are also at the crate root. |
| Core traits | keep | – | all 10 | Needed for `.draw()`, `.build()`, `.config()`. |
| Legend, standard | keep | – | `Legend`, `LegendBuilder`, `LegendEntry`, `LegendEntryType`, `LegendRenderer`, `LegendStyle`, `LegendOrientation`, `LegendAlignment`, `LegendPos`, `PositionCalculator`, `StandardLegend`, `StandardLegendBuilder`, `StandardLegendRenderer` | The legend the examples build. `PositionCalculator` is how 7 examples place it. |
| Legend, other | move out | NOW | `BackgroundStyle`, `CompactLegend`, `CompactLegendBuilder`, `CustomLegend`, `CustomLegendBuilder`, `DefaultLegend`, `DefaultLegendEntry`, `DefaultLegendRenderer`, `LegendMargins`, `SpacingStyle`, `SymbolStyle`, `TextStyle`, `CompactLegendEntry`, `CustomLayoutParams`, `CustomLegendEntry`, `LegendMarkerShape`, `LegendMarkerStyle`, `StandardLegendEntry`, `SymbolShape` | Variants and style parts no consumer names, except `LegendMargins` and `SymbolShape` (3 examples). `TextStyle` collides with embedded-graphics. |
| Axes, core | keep | – | `Axis`, `AxisOrientation`, `AxisPosition`, `LinearAxis`, `LinearAxisBuilder` | What a chart with axes needs. |
| Axes, internals | move out | NOW | `AxisConfig`, `AxisStyle`, `AxisValue`, `CustomAxisBuilder`, `CustomTickGenerator`, `LinearTickGenerator`, `TickStyle`, `presets`, `AxisRenderer`, `Tick`, `TickGenerator` | Tick generation and rendering internals. `presets` is a lowercase module name in a glob. |
| Axis range helpers | move out | NOW | `calculate_nice_range`, `calculate_nice_ranges_from_bounds`, `calculate_nice_ranges_separate_config`, `RangeCalculationConfig` | Helpers; one example uses them. |
| Grid, core | keep | – | `Grid`, `GridSystem`, `GridStyle`, `GridSpacing`, `LinearGrid` | What a chart with a grid needs. |
| Grid, internals | move out | NOW | `CustomGrid`, `CustomGridBuilder`, `GridBuilder`, `GridContainer`, `GridLineStyle`, `GridType`, `GridVisibility`, `LinearGridBuilder`, `MajorGridStyle`, `MinorGridStyle`, `TickBasedGrid`, `TickBasedGridBuilder`, `DefaultGridRenderer`, `GridConfiguration`, `GridRenderer`, `TickAlignedGrid` | Grid internals. The grid tests already import them by path. |
| Grid | move out | DEFERRED (#709) | `GridOrientation` | The doc-test of `LineChart::set_grid` (`src/chart/line.rs:403`) takes it from the prelude. Move it out when that doc-test can be edited. |
| Chart types: line, curve, bar, pie, scatter, gauge, stacked, animated | keep | – | all | Chart types, builders and their styles are what the prelude is for. A second pass over the scatter and gauge style structs waits for #709. |
| Chart types: heatmap, box plot, error bars; interaction | keep | DEFERRED (#707) | 22 names | Plan #707 owns these modules and decides what of them belongs in the prelude. No change here. |
| Data | keep | – | all 13 | Series, points and bounds. |
| Streaming | move out | NOW | all 20, including `ErrorRecovery` | Streaming manager and pipeline internals. `ChartType`, `SyncMode`, `SourceState` are generic names. One example uses 5 of them. |
| Style, theme, palettes | keep | – | all 13 | Styles. |
| Layout | keep | – | `ChartLayout`, `ComponentPositioning`, `Viewport` | Small, and layout is part of placing a chart. |
| Rendering | move out | NOW | `ChartRenderer`, `ClippingRenderer`, `EnhancedChartRenderer`, `PrimitiveRenderer`, `AnimationFrameRenderer`, `TextRenderer` | Renderers. |
| Memory | move out | NOW | `ChartMemoryManager`, `FixedCapacityCollections`, `LabelStorage`, `ManagedSlidingWindow`, `MemoryStats` | Memory managers. |
| Errors and results | keep | – | all 10 | Error and result types. `ErrorContext` and `DataErrorKind` stay out of the prelude, reached as `error::`. |
| Animation | keep | – | all 7 | The `animations` feature's user-facing types. |
| Time | keep | – | all 6 | Needed to drive animations. |
| Fluent | keep `FluentChart`, `ChartPreset`; move out `fluent_quick` | NOW | `fluent_quick` | An alias nobody uses, next to `prelude::quick`. |
| embedded-graphics | keep | – | `BinaryColor`, `Rgb565`, `Circle`, `Line`, `Rectangle`, the prelude glob | The board crates take `Point`, `Size`, `DrawTarget`, `RgbColor` and `PixelColor` from it (section 4.5). |
| heapless | move out | NOW | `String`, `Vec` | They replace the standard `String` and `Vec` in every file that imports the glob. |
| heapless utilities | move out | NOW | `sizes`, `string`, `vec`, `CircularBuffer`, `HeaplessConfig`, `HeaplessPool`, `heapless_string!`, `heapless_vec!` | Heapless pools and helpers; no consumer. The macros stay at the crate root. |
| Macros | keep | – | `data_points!`, `chart_config!` | Used by the docs. |
| `prelude::types` | remove two aliases | NOW | `StandardMemoryManager`, `StandardLabelStorage` | Aliases of memory types that leave the prelude. They exist only here, so they are removed, not moved. No user. |
| `prelude::types` (rest), `prelude::constants`, `prelude::quick` | keep | – | 38 names | No change. |

Nothing is merged or renamed in the prelude, and nothing is added.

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

No change to `src/lib.rs` items (section 2). `platform` and `render::optimized`: pending plan #711's measurements, no decision here.

### 4.4 Not covered, left open

- **Other public enums and structs.** `src/` has 61 public enums; none is `#[non_exhaustive]`. POLICY.md asks for it on configuration enums and on public-field structs that may grow. This review covers only the error types and `ErrorRecovery`, as the plan asks. A second pass (styles, `ChartConfig`, `Margins`, the streaming config structs) is needed before 1.0 and overlaps #707 and #709.
- **`ErrorRecovery`: remove or implement.** See 4.2.
- **`fluent`, `memory`, `heapless_utils`.** No consumer in this repository uses them (one test file for `memory`). They stay public by path here. Whether they stay in 1.0 at all is a larger decision than narrowing the prelude.
- **Glob re-exports** (`chart::*`, `axes::*`, `data::*`, `style::*`, `math::backends::*`) make every `pub` item of the underlying files API. Listing them needs `cargo public-api` or rustdoc JSON on the tip that #707, #709 and #711 leave behind.

### 4.5 Names the hardware and board crates need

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

The NOW rows were applied to a scratch copy of commit `32d879d` and built. The scratch copy is not part of this change.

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

Each item adds its entries under `## [Unreleased]` in `docs/CHANGELOG.md`, in a `### Breaking changes` section placed first (as in `[0.4.0]`); the section does not exist under Unreleased yet, so the first item to land creates it. Each runs the project checks: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, `cargo test --all-features`, `cargo +1.88.0 check --all-features`, and the `thumbv6m-none-eabi` build without `alloc`. No item changes the imports of `hardware/frdm-mcxa153`, so its `thumbv8m.main-none-eabi` build is only needed as a safety check for (b).

### (a) errors-narrow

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

### (b) prelude-narrow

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

CHANGELOG, under `### Breaking changes`:

> - **The prelude is narrower.** `use embedded_charts::prelude::*` no longer brings in specialised items; import them by module path. Moved out: the math layer (`Math`, `Number`, `NumericConversion`; `Math` and `Number` are also at the crate root), the compact, custom and default legend types and the legend style parts (`embedded_charts::legend`, `legend::types`), axis internals, `presets` and the range helpers (`embedded_charts::axes`), grid builders, renderers and the custom and tick-based grids (`embedded_charts::grid`), all streaming types (`embedded_charts::data::streaming`), the renderers (`embedded_charts::render`), the memory managers (`embedded_charts::memory`), `fluent_quick` (`embedded_charts::fluent::quick`) and the heapless utilities with `heapless_string!` and `heapless_vec!` (`embedded_charts::heapless_utils`, crate root). docs/API_REVIEW.md section 5 lists every name with its new path.
> - **The prelude no longer re-exports `heapless::String` and `heapless::Vec`.** A glob import of the prelude used to replace the standard `String` and `Vec`. Use `embedded_charts::heapless::{String, Vec}`.
> - **`prelude::types::StandardMemoryManager` and `prelude::types::StandardLabelStorage` are removed.** Use `memory::ChartMemoryManager<4096>` and `memory::LabelStorage<16, 32>`.

### (c) prelude-pin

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
