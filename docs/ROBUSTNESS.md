# Robustness inventory

Goal: **no chart type, scale, layout or data structure panics on bad input.**
Bad data or a bad layout must give `Ok(())` with little or nothing drawn, a
clamped value, or an existing `ChartError` / `DataError` variant. It must never
give a panic, an arithmetic overflow, a division by zero or an out-of-bounds
index.

This file lists the public entry points per module and the inputs each must
survive. The tests are described in [Testing organisation](#testing-organisation).
Results go in [Status and findings](#status-and-findings).

## Contract for every entry point

| Rule | Meaning |
|------|---------|
| R1 no panic | No `panic!`, `unwrap`, slice/array index, `/` or `%` by zero, or overflowing `+ - *` (debug builds trap overflow) on any input below. |
| R2 no draw outside the viewport | A `draw*` call writes only pixels inside the `viewport` rectangle it was given. A chart that clips to the viewport must also hold at extreme `i32` origins. |
| R3 errors are existing variants | Use `ChartError::{InsufficientData, InvalidRange, InvalidData, MemoryFull, InvalidConfiguration, DataError(..)}` or `DataError::{InvalidDataPoint, BufferFull, InsufficientData}`. A fix that needs a new variant uses the nearest existing one and records `Needs error variant:` in its commit body. |
| R4 no new alloc | Nothing outside the `alloc`/`std` feature allocates. Capacities stay `heapless`. |
| R5 backend independent | Behaviour (not exact pixels) is the same under every math backend. |

Expected-behaviour vocabulary used in the tables:

* **skip**: draw nothing for the item (point, slice, bar, cell), keep drawing the rest, return `Ok`.
* **nothing**: draw nothing at all, return `Ok`.
* **clamp**: saturate to a valid value (range, index, size, angle, zoom).
* **Err(X)**: return `ChartError::X` (or `DataError::X` inside `DataResult`). Which one is the choice of the module item. The tables list the preferred one.

## Adversarial inputs

| ID | Input | Notes |
|----|-------|-------|
| I1 | `NaN` values | in x, y, value, error, weight, zoom factor, offsets |
| I2 | `+inf`, `-inf` | same places as I1 |
| I3 | `f32::MAX`, `f32::MIN` (and `MIN_POSITIVE`, `-0.0`) | `max - min` overflows to `inf`; `x * scale` overflows |
| I4 | All-equal values (zero range) | `max == min` on x, y, a series, a scale, a gauge range, a heatmap |
| I5 | Empty series | 0 points |
| I6 | Single-point series | 1 point; also 2 points for smoothing/aggregation windows |
| I7 | Full heapless capacity | exactly `N` points, then `N + 1` (push must return `BufferFull`/`MemoryFull`) |
| I8 | Zero-size viewport | `Size::zero()`, width 0 or height 0 |
| I9 | One-pixel viewport | `Size::new(1, 1)`, `1 x N`, `N x 1` |
| I10 | "Negative" viewport | `Size` is unsigned: a viewport smaller than the margins, insets, axis widths, legend size or title height, so `width - margins` would be negative |
| I11 | Extreme `i32` coordinates | viewport top-left at `i32::MIN`, `i32::MAX`, or `MAX - size` (so `x + w` overflows); pointers and pan deltas at `i32::MIN/MAX` |
| I12 | Zero or negative pie values | `0.0`, `-1.0`, all zero, sum zero, one huge value plus tiny ones |
| I13 | Gauge value outside range | below min, above max, `NaN`, `inf`, `min > max`, `min == max` |
| I14 | Zoom factor `0`, negative, huge | `0.0`, `-1.0`, `1e30`, `inf`, `NaN`, min/max zoom limits swapped or `0` |

Also use where they apply: oversized sizes (`u32::MAX` radius, width, spacing,
line width, font size), huge counts (`u8::MAX` grid span or index, `usize::MAX`
window or factor, `u32::MAX` subdivisions), a `0` count (ticks, bars,
subdivisions, bins) and a log scale with `<= 0` values.

## Feature gates and math backends

Entry points compile under the features listed. Math backend is chosen by
precedence `floating-point` (default, via `std`/`no_std`) > `libm-math` >
`fixed-point` > `cordic-math` > `integer-math`. Under `fixed-point`,
`integer-math` and `cordic-math` the `f32` operations that matter (`sqrt`,
`sin`, `cos`, `atan2`, `ln`, `log10`, `pow`) go through `src/math` and have
their own overflow and domain limits, so the same inputs must be run on each.

| Gate | Entry points | Backends |
|------|--------------|----------|
| `line` | `LineChart`, `LineChartBuilder`, `AnimatedLineChart` (also `animations`) | all |
| `bar` | `BarChart`, `BarChartBuilder`, `AnimatedBarChart` | all |
| `pie` / `donut` | `PieChart`, `PieChartBuilder` (donut methods) | all; trig-heavy |
| `scatter` | `ScatterChart`, builder | all |
| `gauge` | `GaugeChart`, builder, `gauge_spans` (Rgb565 only) | all; trig-heavy |
| `stacked-bars` / `stacked-lines` | `StackedBarChart`, `StackedLineChart`, animated variants | all |
| `curve` (always with `line`) | `CurveChart`, `CurveInterpolator`, `InterpolationIter` | all |
| `heatmap` | `HeatmapChart`, `ColorRamp` | all |
| `box-plot` | `BoxPlotChart`, `BoxPlotStats` | all |
| `error-bars` | `ErrorBarRenderer`, `ErrorSeries` | all |
| `interaction` | `DataViewport`, `find_nearest_point`, `draw_highlight` | all |
| none (always built) | axes, scales, grid, legend, dashboard, layout, data | all |
| `alloc`/`std` | `AxisScale::Custom(Box<..>)`, `CustomScale` | all |
| `animations` | animated charts, `StreamingDataPipeline` timing | all |

Under the fixed-point, integer and CORDIC backends float inputs (NaN, inf,
`f32::MAX`) are still legal at the API, so tests that need real float values are
gated on a float backend (`floating-point` or `libm-math`) and the others run
the integer-safe subset.

## Per-module tables

"Inputs" refers to the IDs above. All `draw*` rows also carry R1 and R2 for I8
to I11; those are not repeated unless the row has more to say.

### Line chart (`src/chart/line.rs`, feature `line`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `LineChart::builder()` ... `LineChartBuilder::build()` | `line_width(u32::MAX)`, `smooth_subdivisions(0 / u32::MAX)`, `margins` larger than any viewport | Ok; clamp subdivisions. No work proportional to a huge value without a bound. |
| `Chart::draw` (`LineChart`) | I1, I2 in points | skip the point (and break the line at it) |
| | I3, I4, I5, I6 | I3: clamp the transform, no `inf` to `i32` surprises. I4: draw a flat line at mid-height. I5: `Err(InsufficientData)` or nothing, same as today. I6: marker only or nothing |
| | I7 | draws all `N` points |
| | I8, I9, I10 | nothing; no `width - margins` underflow |
| | I11 | no overflow, clipped to the viewport |
| `draw_smoothed`, `draw_area_fill`, `draw_markers`, `draw_polyline` (private; reached via `draw`) | `smooth(true)` with I5, I6, 2 points, NaN | no index past subdivision buffer; fill baseline outside the viewport is clamped |
| `AnimatedLineChart::draw`, `draw_animated`, `interpolate_with_animator` (`animations`) | progress `NaN`, `< 0`, `> 1`; two series of different length; empty | clamp progress; fall back to the shorter length |
| `LineChart::set_config/set_grid/set_style` | none risky | no panic |

### Bar chart (`src/chart/bar.rs`, feature `bar`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `BarChartBuilder::build()`, `bar_width(..)`, `spacing(u32::MAX)`, `colors(&[])` | zero width, `Fixed(0)`, `Proportional(NaN/neg)`, spacing larger than the viewport, empty colours | Ok, or `Err(InvalidConfiguration)`; draw clamps |
| `Chart::draw` (vertical and horizontal) | I1, I2 in y | skip the bar |
| | I3 | clamp bar height; no `i32` overflow |
| | I4 | zero-height bars (all equal and positive: full height or baseline, never divide by zero) |
| | I5 | nothing / `Err(InsufficientData)` as today |
| | I6 | one bar |
| | I7 | `N` bars; bar width `0` when `N` greater than viewport width: skip, no division by zero |
| | negative values, all negative, mixed sign | baseline at zero, bars grow down |
| | I8, I9, I10, I11 | nothing; clip to viewport |
| `stacked(true)` on `BarChart` | negative and NaN stacks | skip |
| `AnimatedBarChart::draw_animated` | progress `NaN`, `< 0`, `> 1` | clamp |

### Pie and donut (`src/chart/pie.rs`, features `pie`, `donut`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `PieChartBuilder::build()`, `radius(u32::MAX)`, `donut(r)` with `r >= radius`, `donut_percentage(> 100)`, `start_angle(NaN/inf/huge)` | | Ok; clamp inner radius `< radius`, percentage `<= 100`, normalise angle |
| `Chart::draw` (`PieChart`) | I12: zero, negative, NaN, inf | skip the slice. Sum `<= 0` (all zero, all negative): nothing, `Ok` (or `Err(InvalidData)`) |
| | I3: values summing past `f32::MAX` | sum becomes `inf`: nothing or normalise safely, never `NaN` angles in loops |
| | I5 | nothing / `Err(InsufficientData)` |
| | I6 | full circle, no zero-sweep `atan2` loop |
| | I7 | `N` slices |
| | I8, I9, I10 | nothing; radius clamps to half of the smaller side |
| | I11 | centre `i32::MAX`: no overflow when computing arc points |
| `calculate_slices` (private) | many tiny slices, sweep rounds to 0 | no infinite loop, no division by zero |
| Anti-aliased fill (`draw_slices_anti_aliased`, `draw_aa_row`) | radius 0 / 1, negative row spans | no `i32` overflow in `r * r` |
| Donut centre text (`draw_donut_center`) | inner radius 0, label longer than hole | clipped |
| Labels (`LabelStyle`) | label overflowing `heapless::String` | truncate or `Err(InvalidConfiguration)` |

### Scatter and bubble (`src/chart/scatter.rs`, feature `scatter`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `ScatterChartBuilder::build()` | point size `0`, `u32::MAX`, size range `min > max`, collision settings | Ok; clamp |
| `Chart::draw`, `draw_streaming` | I1, I2 in x or y | skip the point |
| | I3, I4 | clamp; zero range puts points at the centre |
| | I5, I6 | nothing / marker |
| | I7 | `N` points, collision pass is bounded (`draw_with_collisions`) |
| | I8, I9, I10, I11 | nothing; clip |
| `calculate_point_size` (bubble) | size values NaN, inf, negative, all equal, `min == max` | size within the configured range, never negative |
| `calculate_point_color` (colour mapping) | value NaN, outside range, range zero | clamp to the ends of the colour scale |
| `draw_connection_segment` | segments with NaN or huge endpoints | skip |
| `draw_circle_anti_aliased` | radius 0, huge radius, centre at `i32::MAX` | no overflow |

### Gauge (`src/chart/gauge.rs`, `src/chart/gauge_spans.rs`, feature `gauge`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `GaugeChartBuilder::build()` | range `min == max`, `min > max` (a reversed range is allowed), NaN, inf, a span that overflows `f32`, `radius(0 / u32::MAX)`, start/sweep angle NaN or huge, thresholds outside range, more thresholds than capacity | `Err(InvalidConfiguration)` for an empty or non-finite range or span, or clamp; `Err(MemoryFull)` for capacity |
| `Chart::draw` (`GaugeChart`) with `draw_arcs`, `draw_needle`, `draw_center_hub` | I13: value below min, above max, NaN, inf | clamp value into the range; NaN: draw at min or skip needle |
| | I4: `min == max` | no division by zero in the fraction; needle at min |
| | I3: range `[f32::MIN, f32::MAX]` | `max - min` is `inf`: clamp, no `NaN` angle |
| | I8, I9, I10 | nothing; radius clamps |
| | I11 | centre near `i32::MAX`: no overflow |
| Needle animation (`animations`) | progress NaN / out of `[0, 1]` | clamp |
| `gauge_spans` (crate-private `SpanTarget`, reached through `draw` for Rgb565) | zero radius, spans at `i32::MIN/MAX` | no panic; ranges clamp to the target |

### Stacked bars and lines (`src/chart/stacked.rs`, features `stacked-bars`, `stacked-lines`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `StackedBarChartBuilder::build()`, `StackedLineChartBuilder::build()`, animated builders | colours empty, bar spacing huge | Ok / `Err(InvalidConfiguration)` |
| `calculate_cumulative()` (public) | I1, I2 in layers; I3 (sum overflows to `inf`); different layer lengths; negative values; I5; more layers than the fixed `8` | `Err(DataError::InvalidDataPoint)` for non-finite, `Err(MemoryFull)` over capacity, never index past the shortest layer |
| `Chart::draw` for bars (`draw_stacked_bars`) | I3, I4, negative stacks, `N` stacks wider than the viewport (`calculate_bar_width` returns 0) | skip; no division by zero |
| `Chart::draw` for lines/areas (`draw_stacked_areas`, `draw_filled_quad`, `draw_filled_triangle`) | I1, I2, degenerate triangle, quad with equal x, points at `i32::MAX` | skip; no area/edge division by zero |
| `draw_animated` | progress NaN, `< 0`, `> 1` | clamp |
| I8, I9, I10, I11 | | nothing; clip |

### Curve (`src/chart/curve.rs`, `src/math/interpolation.rs`, feature `curve`/`line`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `CurveChartBuilder::build()` | subdivisions `0`, `u32::MAX`, tension NaN, `< 0`, `> 1` | clamp |
| `Chart::draw` (`CurveChart`, `draw_curve`) | I1, I2 in points | skip or `Err(InvalidData)` |
| | I3, I4 (zero y-range, equal x) | no division by zero in the transform |
| | I5, I6, 2 and 3 points | draw nothing or a segment; no `i - 1` or `i + 2` index out of range |
| | I7 | `N` points times subdivisions fits the output buffer; else truncate, never overrun |
| | I8, I9, I10, I11 | nothing; clip |
| `CurveInterpolator::interpolate(points, config)` | all of the above plus duplicate x (zero `dx`), unsorted x | `Err(InsufficientData)` or `Err(InvalidData)`; output length bounded (`MemoryFull` when over capacity) |
| `smooth_point`, `smooth_series` | `t` NaN, `< 0`, `> 1`, window 0 | clamp `t` |
| `InterpolationIter::catmull_rom`, `::linear` | `subdivisions == 0`, 0, 1, 2 points, `u32::MAX` subdivisions | `Err(InsufficientData)` / `Err(InvalidConfiguration)` / clamp; iterator finite |

### Heatmap (`src/chart/heatmap.rs`, feature `heatmap`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `ColorRamp::from_colors(&[C])` | empty slice, one colour, more than capacity | `Err(InsufficientData)` / `Err(MemoryFull)`, or one-colour ramp |
| ramp lookup (`t -> colour`) | `t` NaN, `< 0`, `> 1`, inf | clamp (NaN to `0`) |
| `HeatmapGrid::from_rows` (`const fn`) and `draw::<COLS, ROWS>` | `COLS == 0` or `ROWS == 0`, I1, I2, I3 values | skip the cell; empty grid draws nothing |
| | I4: all values equal | one colour, no division by zero (`max - min == 0`) |
| | explicit value range `min > max`, `min == max` | clamp or `Err(InvalidRange)` |
| | I8, I9, I10: viewport smaller than the grid (cell width 0) | nothing, no `width / COLS` zero-size cells drawn outside |
| | I11 | no overflow |
| `HeatmapChartBuilder::build()` | cell gap or border larger than the cell | Ok; clamp |

### Box plot (`src/chart/boxplot.rs`, feature `box-plot`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `BoxPlotStats::from_sorted(&[f32])` | I5 `Err(InsufficientData)`; I6; NaN/inf; not sorted; all equal | `Err` with the existing variant; all equal gives a flat box |
| `BoxPlotStats::from_samples(&mut [f32])` | NaN inside (the sort comparator must not panic), inf, I3, I5, I6 | `Err(InvalidData)` for non-finite; no `partial_cmp().unwrap()` |
| `BoxPlotChart::push(stats)` | stats with `min > q1 > ...` out of order, NaN, `N + 1` pushes | `Err(InvalidData)` / `Err(MemoryFull)` |
| `BoxPlotChart::draw::<N, D>` | I1, I2, I3, I4 (all equal), outliers beyond range, I5, I6, `N` boxes narrower than 1 px | skip; no division by zero |
| | I8, I9, I10, I11 | nothing; clip |
| `BoxPlotChartBuilder::build()` | box width `0`/huge | Ok; clamp |

### Error bars (`src/chart/error_bar.rs`, feature `error-bars`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `ErrorValue::symmetric/asymmetric/with_x/with_x_asymmetric` | NaN, inf, negative, `lo > hi` | stored; sanitised at draw time |
| `ErrorSeries::push(ErrorPoint)` | `N + 1` pushes, NaN | `Err(MemoryFull)`; non-finite point may be accepted but must be skipped at draw |
| `ErrorSeries::bounds()` | I5, I1, I2, I3 (value +/- error overflows to inf), I4 | `Err(InsufficientData)` / `Err(InvalidData)`; finite bounds with min `<=` max |
| `ErrorBarRenderer::draw`, `draw_with_bounds::<D, N>` | bounds with zero range, `min > max`, NaN; caps wider than the viewport; I5, I6 | skip; no division by zero; clip |
| | I8, I9, I10, I11 | nothing; clip |
| `ErrorBarRendererBuilder::build()` | cap width / line width `u32::MAX` | Ok; clamp |

### Interaction (`src/interaction.rs`, feature `interaction`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `DataViewport::new(bounds)` | bounds with zero width or height (I4), NaN, inf, I3, `min > max` | finite sanitised bounds; no later division by zero |
| `with_zoom_limits`, `set_zoom_limits`, `zoom_limits` | I14: `0`, negative, NaN, inf, `min > max` | sanitised: `0 < min <= max`, finite |
| `zoom(factor, anchor)` | I14: `0`, negative, `1e30`, NaN, inf; anchor NaN, inf, outside bounds | factor clamped; visible window stays inside full bounds and non-degenerate |
| `zoom_at_screen(factor, at, screen)` | as `zoom`, plus screen width or height 0 or 1 (I8, I9), screen at `i32::MIN/MAX` (I11), `at` anywhere | no division by zero; no overflow; leaves the viewport unchanged when it cannot compute |
| `pan(dx, dy)`, `pan_screen(dx_px, dy_px, screen)` | NaN, inf, `f32::MAX`, `i32::MIN/MAX` deltas, zero-size screen | clamp inside full bounds; no `i32::MIN` negation |
| `zoom_level`, `visible`, `contains`, `reset` | after any of the above | finite, `zoom_level >= 1`-style invariant holds |
| `data_to_screen`, `screen_to_data` | I1, I2, I3, zero-size screen, I11 | saturating `Point`; finite result, no `i32` cast overflow |
| `find_nearest_point(set, at, viewport, radius)` and `PointSeriesSet` impls | I5, I6, NaN points, `at` far away, radius 0 / `u32::MAX` / `i32::MAX`, distance squared overflow | `None` or a valid `HitResult`; distance in `u64`/saturating |
| `ChartInteraction::hit_test` (`Chart` trait, in `src/chart/traits.rs`; per-chart impls) | any point, zero-size viewport | `None` |
| `draw_highlight`, `highlight_bounds`, `HighlightStyle::crosshair/square` | size `0`, `u32::MAX`, centre at `i32::MIN/MAX` | clip to viewport; no overflow |

### Axes and scales (`src/axes/**`, `src/grid/**`)

Always built; `AxisScale::Custom` needs `alloc`.

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `LinearAxisBuilder::build()` (`src/axes/builder.rs`) | range `min >= max`, NaN, inf, no range, tick count 0 / `usize::MAX`, `min == max` | `Err(InvalidRange)` / `Err(InvalidConfiguration)` |
| `LinearAxis::draw`, `draw_axis_only`, `draw_grid_lines`, `draw_ticks_and_labels` | I8, I9, I10 (viewport shorter than tick length or label offset), I11, I3 range | nothing; no `size - offset` underflow; clip |
| `calculate_tick_position`, `calculate_axis_line`, `calculate_grid_line`, `calculate_label_position` | range `0`, NaN value, value outside range, I11 | clamp to the viewport edge; saturating arithmetic |
| `AxisTicks::generate_ticks(min, max, max_ticks)` (linear, custom, f32; `src/axes/ticks.rs`, `calculate_nice_step`) | I1, I2, I3 (`max - min` is `inf`), I4, `min > max`, `max_ticks` 0, 1, `usize::MAX`, tiny range (`1e-30`) | `heapless::Vec<Tick, 32>`: empty or at most 32 ticks, **bounded loop** (no non-terminating step `+=` that rounds to no change), no `f32 -> i32` UB |
| `calculate_nice_range`, `calculate_nice_ranges_from_bounds`, `calculate_nice_ranges_separate_config` (`src/axes/range.rs`) | I1, I2, I3, I4, `min > max`, padding NaN or negative | finite range with `min < max`; for I4 widen by a small epsilon |
| `LinearScale` / `ScaleConfig` (`src/axes/scale.rs`) | `min == max`, NaN, inf; `transform`, `inverse` with value NaN / out of range / normalised outside `[0, 1]` | `Err(InvalidRange)` at build, clamp or `Err` at use |
| `LogarithmicScale::base10`, `::natural` and log `transform`/`inverse`/`get_ticks` | min or max `<= 0`, `0`, negative, NaN, inf, `min == max`, huge decades span (`1e-38 .. 3e38`), `inverse` of large normalised value (`pow` overflow) | `Err(InvalidRange)` at build; for value `<= 0` clamp to min or `Err(InvalidData)`; tick count bounded (`Vec<f32, 16>`, `Err(MemoryFull)` never panics) |
| `AxisScale::transform/inverse/get_ticks/format_value` | `count` 0, huge; value NaN, inf | bounded; `format_value` truncates into `String<16>` |
| `CustomScale<F, I>`, `AxisScale::Custom` (`alloc`) | user closure returning NaN or inf | result passes through, no panic in the callers |
| Grids: `GridBuilder::build`, `LinearGrid`, `TickBasedGrid`, `CustomGrid`, `GridSystem::draw`, `draw_with_axes`, `calculate_positions`, `calculate_tick_positions`, dashed/dotted/dash-dot (`src/grid/**`) | spacing 0, spacing `u32::MAX`, line width 0, dash length 0 (infinite loop), I8, I9, I10, I11, more than 64 positions, ticks I1 and I2 | `calculate_positions` returns at most 64 values (`heapless::Vec<i32, 64>`); no `% 0`, no loop that does not advance; clip |

### Legends (`src/legend/**`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `LegendBuilder::build()` (`src/legend/builder.rs`; standard, compact, custom builders) | zero entries, more entries than capacity, labels longer than the buffer, marker size 0 / `u32::MAX`, spacing `u32::MAX` | `Err(InvalidConfiguration)` for overflow; truncate labels |
| `calculate_size()` (`StandardLegend`, `CompactLegend`, `CustomLegend`, entries) | 0 entries, huge entry counts times huge spacing | saturating `Size`, no `u32` overflow |
| `Legend::draw`, `draw_symbol_line` | I8, I9, I10 (viewport smaller than the legend), I11, symbol width 0 | nothing / clipped; no underflow |
| `calculate_legend_rect`, `calculate_adjusted_plot_area`, `calculate_{top,bottom,left,right,corner}_position` (`src/legend/position.rs`) | legend size larger than the viewport, margin larger than the viewport, `u32::MAX` legend, viewport at `i32::MIN/MAX` | `Err(InsufficientSpace`-style existing variant, e.g. `InvalidConfiguration`) or a clamped rectangle; never `i32` overflow |
| `calculate_layout` (`src/legend/traits.rs`) | 0 entries, 1 entry, orientation/position combos | entries stay within the rectangle or are dropped |
| `generate_from_series` | empty series list, too many series | `Err(InsufficientData)` / `Err(MemoryFull)` |
| `hit_test(point, viewport)` | any point, zero-size viewport | `None` |

### Dashboard and layout (`src/dashboard/**`, `src/layout.rs`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `ChartLayout::with_margins/with_title/with_legend/with_x_axis/with_y_axis` | sizes larger than the container, `u32::MAX` | `Err` (`LayoutResult`; existing variant) on overflow, never wrap |
| `ChartLayout::chart_area()`, `validate()` | I10 (insets above container), I8, I11 | zero-size rectangle (clamped); `validate` returns `Err` |
| `Viewport::with_zoom`, `with_offset`, `transform_point`, `is_point_visible`, `visible_data_bounds` (`src/layout.rs`) | zoom 0, negative, NaN, inf, huge (I14); data bounds with zero width/height (I4); offset at `i32::MIN/MAX` | no division by zero; saturating `Point` |
| `ComponentPositioning::center_in_container`, `align_*`, `distribute_horizontal`, `distribute_vertical` | component larger than container, count 0, `u32::MAX` margin, I11 | no underflow; count 0 returns empty |
| `GridLayout::calculate_cell_viewport`, `calculate_viewports::<N>`, `calculate_auto_viewports`; `GridPosition::with_span` (`src/dashboard/grid.rs`) | rows or columns 0, span 0, span past the grid, row or col `u8::MAX`, spacing larger than the viewport, I8, I9, I10, I11, more panels than `N` | zero-size cells for impossible fits, `Err` on `N` overflow; no `/ 0`, no `-` underflow |
| `DashboardLayout::calculate_viewports`, `LayoutPreset::to_layout` (`src/dashboard/layout.rs`) | each preset on I8, I9, I10, I11 | cells fully inside the given viewport; `Err(MemoryFull)` over capacity |
| `SimpleDashboard::get_viewport`, `get_all_viewports::<N>` | grid position out of range, rows/cols 0 | zero-size rectangle |

### Aggregation (`src/data/aggregation.rs`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `DataAggregation::aggregate::<N>(series, config)` | I1, I2, I3 (sum overflow), I5, I6, group size 0, `usize::MAX`, `max_points` 0, `N` smaller than the result, every `AggregationStrategy` | `Err(InsufficientData)` / `Err(InvalidConfiguration)` / `Err(MemoryFull)`; no `/ 0` on group count |
| `downsample_lttb::<N>(series, target)` | `target` 0, 1, 2, `>= len`, I5, I6, equal x (zero-area triangles), NaN | returns the series unchanged for `target >= len`; `Err` for `target < 2`; no index out of range at the last bucket |
| `downsample_uniform::<N>(series, target)` | `target` 0, 1, `> len`, `N` smaller than `target` | same as above |
| `calculate_group_stats`, `aggregate_group`, `calculate_average_point`, `calculate_triangle_area` | empty slice, one point, NaN, I3 | `Err(InsufficientData)`; average of an empty slice must not divide by zero; area finite or skipped |

### Streaming and ring buffer (`src/data/streaming.rs`, `src/data/ring_buffer.rs`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `RingBuffer::<T, N>::new`, `with_config` | `N == 0`, `N == 1` | no `% N` with `N == 0` at push/pop |
| `RingBuffer::push`, `extend` | I7 (exactly `N`, `N + 1`, `N * 3` pushes), each `OverflowMode`, NaN points | `Err(BufferFull)` or overwrite per mode; `extend` returns the count; head/tail never out of range |
| `pop`, `peek`, `peek_newest`, `iter`, `iter_chronological`, `recent(n)` | empty, `n == 0`, `n > len`, `n == usize::MAX`, after wrap-around | `None` / short iterator |
| `bounds()`, `moving_average(window)`, `rate_of_change()` | empty, one point, window 0, `> len`, `usize::MAX`, I1, I2, I3, identical timestamps | `None` or finite; no `/ 0`; no `window` overflow |
| `downsample(factor)` | factor 0, 1, `> len`, `usize::MAX` | factor 0 returns a copy; no `step_by(0)` panic |
| `for_each`, `find`, `stats`, `reset_stats`, `set_event_handler` | empty and full buffer | no panic |
| `UnifiedStreamingBuffer::push`, `push_with_timestamp`, `data`, `bounds`, `update_config` | I7, NaN, timestamps going backwards, `u32::MAX`, config with capacity or rate 0 | `Err(BufferFull)` / `Err(InvalidData)`; time deltas use wrapping or saturating maths |
| `StreamingDataPipeline::add_source`, `update(delta)`, `current_data`, `source_count` | more sources than capacity, `delta == 0`, `u32::MAX`, update rate 0, no sources | `Err(MemoryFull)`; no `/ 0` rate |
| `StreamingDataSource::update`, `set_state` | I7, NaN, state `Paused` / `Error` | `Err` or drop; counters saturate |
| `StreamingChartManager::add_chart`, `update` | more charts than `MAX_CHARTS`, `MAX_CHARTS == 0`, delta extremes | `Err(MemoryFull)` |

### Data series, bounds and points (`src/data/series.rs`, `bounds.rs`, `point.rs`)

| Entry point | Inputs | Expected |
|-------------|--------|----------|
| `Point2D::new`, `IntPoint`, `DataPoint` impls, `interpolate`, `distance`-style helpers | I1, I2, I3 (`dx * dx` overflow) | no panic; result may be `inf`/`NaN` but never feeds an unchecked cast |
| `StaticDataSeries::push` / `extend` / `from_tuples` / `with_*` | I7: `N` then `N + 1` points; `extend` over capacity (partial or all-or-nothing, documented); NaN, inf | `Err(DataError::BufferFull)`; `Err(DataError::InvalidDataPoint)` for non-finite, or accepted and skipped by bounds |
| `calculate_bounds` (series, private), `bounds()`, sorting (`insertion_sort_by_x`, `_by_y`) | I5, I6, I1, I2, I4, NaN in a comparator | `Err(DataError::InsufficientData)` for empty; sort treats NaN as largest, no `unwrap` |
| `calculate_bounds(iter)`, `calculate_multi_series_bounds(series)` | I5 (and all series empty), I1, I2, I3, I4, mix of empty and non-empty | `Err(DataError::InsufficientData)` / `Err(InvalidDataPoint)`; min `<=` max |
| `DataBounds` ops (`merge`, `with_margins`/`with_padding`, `width`/`height`, `contains`, `expand`) | zero range, inverted bounds, NaN, I3 | no `/ 0`; padding saturates; margin ratio NaN is ignored |
| `MultiSeries::push` (`series.rs`) | more series than capacity | `Err(MemoryFull)` (or the existing equivalent); no overflow of series count |
| `SlidingWindowSeries` and similar window types | window 0, `> N` | clamp to `1..=N` |

## Testing organisation

All tests use `proptest` as a **dev-dependency only**. It never appears in
`[dependencies]` or the public API, and must satisfy `deny.toml` and MSRV 1.88.
They draw into an in-memory `DrawTarget` and never open an SDL window.

| Item | Path | Role |
|------|------|------|
| Shared support | `tests/robustness_support/mod.rs` | Bounds-checking in-memory `DrawTarget` (records any pixel written outside the declared viewport, counts pixels); proptest strategies for adversarial `f32` (NaN, +-inf, `MAX`, `MIN`, `MIN_POSITIVE`, `-0.0`, small, ordinary), adversarial `Rectangle` and `Size` (zero, one, smaller than margins, extreme `i32` origins); helpers `assert_inside(viewport)` |
| Per-module tests | `tests/robustness_<module>.rs` | One file per module of this inventory: `line`, `bar`, `pie`, `scatter`, `gauge`, `stacked`, `curve`, `heatmap`, `boxplot`, `error_bar`, `interaction`, `axes`, `legend`, `dashboard`, `aggregation`, `streaming`, `series`, plus a `smoke` test of the support module. Each declares `mod robustness_support;`, uses one `proptest!` block per entry point row, asserts **no panic** and, where it makes sense, **no pixel outside the viewport** (R2). Files for optional features start with `#![cfg(feature = "...")]`. |
| Backend gate | in each file | Tests that need real floating-point values (NaN, inf, `f32::MAX`) use `#[cfg(any(feature = "floating-point", feature = "libm-math"))]`. Tests for fixed-point, integer and CORDIC run the integer-safe strategies only. |
| Matrix runner | `scripts/robustness_matrix.sh` | Runs `cargo test --test 'robustness_*'` for: default features, `--all-features`, and each math backend (`--no-default-features --features "<chart features>,fixed-point"`, `integer-math`, `cordic-math`, `libm-math`). |
| Case count | `PROPTEST_CASES` | Default is the proptest default (256). Raise for deeper runs, for example `PROPTEST_CASES=10000 scripts/robustness_matrix.sh`. A failing case is stored in `tests/<name>.proptest-regressions` next to the test and replayed first. |
| Regression tests | the same `robustness_<module>.rs` | Every fix adds a plain `#[test]` with the minimal failing input, in addition to the property. Each fix is a `fix:` commit. Its changelog entry goes in the commit message under `Changelog:`; `docs/CHANGELOG.md` is written at release time (the earlier fixes added their lines to it directly). |

Run one module quickly:

```sh
cargo test --test robustness_line
PROPTEST_CASES=5000 cargo test --test robustness_pie --all-features
scripts/robustness_matrix.sh
```

Out of scope of this inventory: `src/prelude.rs` and the error enums (a needed
new variant is recorded, not added), the draw-path rewrites for stack use and
draw-call counts and `hardware/`. CI runs the tests in `.github/workflows/robustness.yml`.

## Status and findings

Status at commit `6b3acb8` (2026-12-27). All robustness tests pass in every
variant. Panics remain in public APIs that no chart was found to call (see
[Panics still open](#panics-still-open)), so "no entry point panics" is not yet
true.

### Fixes per module

Test files are `tests/robustness_<name>.rs`. "Float-gated" means some
properties run only under `floating-point` or `libm-math`. Hashes are the
commits that fixed panics, overflows or hangs on bad input.

| Module | Test file | Feature gate; backend gate | Fixed | Commits |
|--------|-----------|----------------------------|-------|---------|
| Line | `line` | `line`; float-gated | margin arithmetic at `i32` limits; unbounded screen points, stroke widths, markers and area fill; fixed-point range overflow | `5ed23f0`, `c9af1b7`, `21964a0` |
| Bar | `bar` | `bar` (animated cases also `animations`) | bars clipped to the draw area; non-finite values skipped | `b158abd` |
| Pie / donut | `pie` | `pie`; float-gated, anti-aliased cases need `anti-aliasing` | centre and title overflow; donut hole embedded-graphics cannot draw; anti-aliased reach for huge radius | `22082b3`, `c920655`, `c123e71` |
| Scatter / bubble | `scatter` | `scatter` (anti-aliased cases also `anti-aliasing`) | connection segment length; collision offset and bubble size ratio | `a855b00`, `f3f3261` |
| Gauge | `gauge` | `gauge` | centre overflow; needle and hub near `i32` limits; needle width and length; background fill. Invalid and overflowing value ranges are now rejected | `e0a0e13`, `11599a8`, `2ad421b`, `e351b3d`, `eb90636`, `9974d50` |
| Stacked | `stacked` | `stacked-charts`; float-gated | bar, line and area overflow; area scan-line rounding; non-finite values and sums in `calculate_cumulative` | `086bc36`, `ddeb398`, `bcfd372`, `e58b9c4` |
| Curve | `curve` | `line`; float-gated, with a separate non-float case | marker overflow; tension limit; fixed-point normalisation | `d249be1`, `757d16c`, `5a159c0`, `0bb92a4` |
| Heatmap | `heatmap` | `heatmap` | degenerate grids and non-finite values; huge cell gap, margins and cells | `31c7571`, `5f42114`, `ca955bc` |
| Box plot | `boxplot` | `box-plot` | position overflow, fill clipping, quartile order; whisker caps cut at the plot edges | `d7c6dea`, `ffd9f37` |
| Error bars | `error_bar` | `error-bars` | non-finite, empty and extreme input (also `axis_line_rect`); unbounded `line_width` | `f8837e1`, `bed600e` |
| Interaction (zoom, pan, hit test) | `interaction` | `interaction` (some cases `line`) | `screen_to_data`, `zoom_at_screen`, `draw_highlight`, `highlight_bounds` overflow | `b5b06fc` (no `fix:` prefix) |
| Axes and scales incl. log, grids | `axes` | always built; float-gated | pixel, grid and `required_space` overflow; unbounded `LogTickGenerator`, `evenly_spaced` and patterned-line loops; far labels and lines clipped; empty viewport draws nothing | `f46631f`, `2d96a5d`, `f12fff8`, `9253eec`, `e9d0912`, `99c3463`, `2a09617`, `4fe7a5f`, `14d6a6b`, `fa770f7`, `aebb275`, `8e7271b` |
| Legend | `legend` | `line` | symbol, position, size and layout overflow; custom symbols capped at 256 px | `8d4dc1c` (no `fix:` prefix) |
| Dashboard / layout | `dashboard` | none (one case needs `line` and `bar`) | grid cell, margin, transform and positioning overflow; zero rows or columns | `088c740`, `2354f84`, `4467ccb`, `6ab37be` |
| Aggregation | `aggregation` | none | zero target points; huge group size; NaN in the median sort | `2289ede`, `233aebc`, `6cdd88c` |
| Streaming / ring buffer | `streaming` | none (pipeline cases `animations`) | ring buffer and streaming buffer panics | `42d08d3` |
| Series / bounds | `series` | `line` (some cases `animations`) | NaN points in bounds; push into a zero-capacity sliding window | `8e8dd4a`, `496a3d3` |

Shared code was also fixed by work outside this plan: anti-aliased shapes with
far-away coordinates (`7449ad8`), `PatternFill` (`5b53605`), `FallbackBackend`
maths (`dbd04a5`) and animation interpolation and timing (`2a45f16`, `6ef8442`,
`48635df`).

`Margins::horizontal`, `vertical` and `apply_to` (`src/chart/traits.rs`) now
saturate; several of the fixes above rely on it.

The `gauge_extreme_inputs` cases (viewports at the `i32` limits, radius and
needle width up to `u32::MAX`) pass under every backend; none is ignored.

### Panics still open

None of these has a robustness test. They come from a read-only probe of the
shared code and from the module items, and were not re-run for this report. All
are public, and no chart `draw` was found to reach them.

| Where | Input | Effect |
|-------|-------|--------|
| `ChartRenderer::draw_grid` (`render/base.rs`) | grid spacing width or height `0` | loops forever; huge areas overflow |
| `ChartRenderer::draw_circle` | centre near `i32::MIN`, radius `>= 2^31` | overflow |
| Gradient fills in `render/base.rs` | diagonal gradient on a 0x0 rectangle; radial gradient at extreme coordinates | `u32` underflow, `i32` overflow |
| Gradient, pattern and clear loops in `render/base.rs` | rectangle billions of rows tall | hang (not clipped to the target) |
| `PrimitiveRenderer::draw_triangle`, `draw_diamond` | extreme centre or size | overflow |
| `ClippingRenderer` | bounds or lines near the `i32` limits | overflow |
| `TextRenderer::draw_centered_text` | container near the `i32` limits | overflow |
| `AnimationFrameRenderer::update` | deltas that add up past `u32::MAX` | overflow |
| `EPaperRenderer`, batch mode (`render/optimized.rs`) | lines or rectangles near the `i32` limits | overflow of the update region |
| `StackedData::calculate_cumulative` with integer `T::Y` | sums past `i32::MAX` | overflow in debug builds (the generic bound has no checked add) |
| `DataBounds::width`, `height` (incl. `IntBounds`) | `max - min` past `i32::MAX` | overflow in debug builds |

### embedded-graphics coordinate limits

embedded-graphics itself overflows on large geometry, so the crate has to skip
or clamp before calling it. Any new draw path needs the same care:

* a `Rectangle` whose size exceeds `i32::MAX`, or whose corner plus size does,
  panics when offset or intersected;
* `Circle` and `Line` double coordinates in `i32`, so they fail from about
  `2^29` to `2^30`;
* a thick `Line` squares a product of width and length, and panics once
  `2 * (width + 1) * length` exceeds about 46340;
* sizes around `2^15` can already overflow when squared inside a primitive.

Calling these primitives directly, or through the renderers above, with such
values can still panic.

### Missing error variant

No fix added or required a variant. One would be clearer:
`calculate_cumulative` returns `DataError::BufferFull` for layers of different
lengths. A `LengthMismatch` variant belongs with the error-type work, not here.

### Behaviour that differs from the tables above (no panic)

* Line charts clamp non-finite points to the plot edge instead of skipping them.
* A NaN gauge value draws a zero-length needle.
* Legend labels that are too long return `Err`; they are not truncated.
* A heatmap with only NaN cells and no fixed range returns
  `InvalidConfiguration`.
* `Viewport::with_zoom(NaN)` stores NaN.
* Grid cells can be positioned outside the viewport, with zero size, when the
  spacing is wider than the viewport.
* Grids have no empty-viewport guard, so a viewport with one side `0` may still
  get pixels (not tested).
* `InterpolationIter` with `u32::MAX` subdivisions is finite but very long; the
  caller must bound it. Filling a huge area costs time in proportion to it.
* Patterned lines have slightly uneven dashes (8 or 9 px).

### Not covered by the property tests

`AnimatedLineChart`, gauge needle animation, the `MultiSeries` hit test and
legend `hit_test` (no type implements it). The streaming clock-overflow test is
weak: with `N == 1` it never reaches the overflow. The backend variants of the
matrix leave out `anti-aliasing` and `animations`.

### Ignored tests

No `tests/robustness_*.rs` test is ignored, and
`tests/axes_linear_comprehensive.rs` and `tests/gauge_extreme_inputs.rs` have
none left. Elsewhere, `cargo test` ignores 72 tests and
`cargo test --all-features` ignores 120. Running the latter with `--ignored`
gave 113 failures and 7 passes, with no overflow or out-of-bounds message.

| File | Still failing / passing | Recorded reason |
|------|------------------------|-----------------|
| `chart_viewport_containment` | 41 / 6 | **R2 is not met**: markers, wide strokes, anti-aliased strokes, axis labels and pie or gauge radius can reach outside the viewport |
| `builder_setter_equivalence` | 24 / 0 | builder options that are dropped, or clamped by the builder but not the setter |
| `one_bit_display` | 14 / 0 | default colours invisible on 1-bit displays; curve shape defects; gauge arc holes |
| `chart_metamorphic` | 11 / 1 | integer-math precision, rounding, containment (R2) |
| `theme_palettes` | 11 / 0 | theme contrast thresholds |
| `chart_series_capacity` | 7 / 0 | single-point series draw nothing |
| `chart_target_adapters` | 3 / 0 | anti-aliased pixels depend on position; a crossing connection segment is skipped |
| `legend_builder_options` | 2 / 0 | custom legend options with no effect |

The 7 that pass can be un-ignored. `tests/backend_agreement.rs` also ignores
some cases only under `fixed-point` or `integer-math` (large offsets and tiny
spans lose precision).

### Measured results

4-core x86_64 Linux worker, stable toolchain, 18 test files. All passed with no
failure and no ignored test.

`scripts/robustness_matrix.sh` exited 0 in 433 s from a build directory holding
no test artifacts. The wall times below are for each variant run separately
afterwards with its build already cached.

| Variant | Result | Tests passed | Wall time (s) |
|---------|--------|--------------|---------------|
| default features | pass | 156 | 35 |
| `--all-features` | pass | 257 | 59 |
| `libm-math` | pass | 244 | 54 |
| `fixed-point` | pass | 233 | 51 |
| `integer-math` | pass | 233 | 51 |
| `cordic-math` | pass | 233 | 94 |
| `PROPTEST_CASES=2048`, `--release --all-features` | pass | 257 | 110 (includes the release build) |

CI (`.github/workflows/robustness.yml`) runs the same six variants in release
mode with `PROPTEST_CASES=1024`. The workflow itself was not run for this
report.
