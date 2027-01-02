# stack-usage-charts

Measures, without a board, how much stack embedded-charts needs to draw the
chart types that `tests/stack-usage` (the line/bar/pie replica of the
FRDM-MCXA153 board harness) does not cover. It is a sibling crate with the
same method, so the numbers compare with the board table in
`tests/stack-usage/README.md`.

```sh
scripts/stack_usage_charts.sh              # build, run, print the table
scripts/stack_usage_charts.sh --max 8192   # also fail if a scenario needs > 8192 B
scripts/stack_usage_charts.sh --check      # also fail if a scenario is over its own limit
scripts/stack_usage_charts.sh --frames 15  # also list the 15 largest stack frames
scripts/stack_usage_charts.sh --backend integer-math  # another math backend
scripts/stack_usage_charts.sh --target thumbv6m-none-eabi  # ARMv6-M code
```

The stack values recorded for this crate and the reference values of
`scripts/stack_usage.sh` are for stable Rust. With 1.88.0 the scenarios run
but use different amounts of stack; `stack_usage.sh` then exits 1, because
bar6 (2560 bytes measured, reference 2352) is above its reference (commit
`18bdcf4c`).

`--backend` takes `floating-point` (the default), `fixed-point`, `integer-math`,
`cordic-math` or `libm-math`; it builds the crate with the matching crate
feature, which forwards to the library feature of the same name.

`--target` takes `thumbv8m.main-none-eabi` (the default) or
`thumbv6m-none-eabi`. The latter builds ARMv6-M code, as for a Cortex-M0 or
M0+, and runs it on the **Cortex-M3 model** of QEMU `mps2-an385` (that board
refuses a `cortex-m0` CPU) with 64 KiB RAM (`memory-an385.x`). The figures are
emulated, not measurements of a Cortex-M0 or of any board. The stored limits,
the recorded numbers below and the method section are for ARMv8-M.

QEMU discovery (`$QEMU_SYSTEM_ARM`, `PATH`, or `.deb`s unpacked into
`$STACK_USAGE_DEPS_DIR`/`$CONNECTED_DEPS_DIR`/`target/stack-usage-deps`) and
the `--frames` tooling are the same as for `scripts/stack_usage.sh`.

## Stack limits

`--check` compares the peak of every row with its limit in
[`limits.txt`](limits.txt): one `<scenario> <bytes>` per line, `#` starts a
comment. After the table it prints every mismatch to stderr and exits non-zero
when

- a scenario uses more than its limit (both numbers are printed),
- a scenario has no limit,
- a limit names no scenario, a scenario has two limits, or a line cannot be
  read.

A peak equal to the limit passes. The setup peaks printed below the table are
not checked, as with `--max`. The limits were measured for ARMv8-M with the
default floating-point backend, so `--check` with another `--backend` or with
`--target thumbv6m-none-eabi` is an error.

Each limit is the larger of the peaks on stable and on 1.88.0, plus 128 bytes.
Because one limit serves both toolchains, a row whose two peaks are far apart
(the comment behind each limit gives both) can grow by that distance, plus the
margin, on the toolchain with the smaller peak before the check fails.

To update the limits, when a scenario is added, renamed or removed, or a rise
in stack is intended, run the script on both toolchains:

```sh
scripts/stack_usage_charts.sh
RUSTUP_TOOLCHAIN=1.88.0 scripts/stack_usage_charts.sh
```

Set the limit of each affected scenario to the larger of its two peaks plus 128,
and note both peaks in its comment. Lower a limit the same way after a stack
fix, so that the gain is kept. Say in the commit message why a limit went up.

## Scenarios

Each scenario builds its data on its own stack, builds the chart with its
builder and draws once into a 128x64 one-bit frame buffer with `BinaryColor`.
The data-building, chart-building and legend parts of the scenarios are
scoped in inner blocks, so values whose use is over (builder temporaries, the
data series, the legend) are dropped before the next part runs and do not all
share one stack frame. Output per scenario:
`<name> ok=<bool> stack=<bytes> fnv=<hex> lit=<pixels>`; the script fails if
any scenario has `ok=false`. Peak stack includes the data built on the stack.

| Scenario | Chart |
|---|---|
| `gauge` | `GaugeChart`, `GaugeType::Semicircle`, range 0..100, default style plus 3 threshold zones, `radius(28)`, value 65 |
| `scatter32` | `ScatterChart`, circle markers of size 3, 32 points (`StaticDataSeries<Point2D, 256>`) |
| `stackedbar3x6` | `AnimatedStackedBarChart`, `StackedBarWidth::Fixed(12)`, 3 layers x 6 |
| `stackedline3x16` | `AnimatedStackedLineChart` (default style), 3 layers x 16 |
| `curve16` | `CurveChart` with the default interpolation, 16 points |
| `heatmap8x4` | `HeatmapChart` with a 2-stop `ColorRamp`, `HeatmapData<8, 4>` |
| `boxplot5` | `BoxPlotChart`, `BoxPlotData<8>` with 5 categories |
| `errorbars8` | `ErrorBarRenderer` (symmetric errors, 8 points) over a `LineChart` of the same points |
| `legendaxesgrid` | `LineChart` (32 points) with two `LinearAxis`, a `GridSystem` (16 px lines) and a 3-entry `DefaultLegend` drawn by `DefaultLegendRenderer` |
| `legendonly`, `axesonly`, `gridonly` | The `legendaxesgrid` chart (same 32 points, axes, grid and legend parameters) with only the legend, only the two axes or only the grid, to split the combined stack use by part |
| `partsplain`, `legendonly`, `axesonly`, `gridonly`, `partsall` | Run from a second image (`--features parts`): the `legendaxesgrid` chart (same 32 points, axes, grid and legend parameters) with no part, only the legend, only the two axes, only the grid, and all three. They are a separate image because sharing one `LineChart::draw` with `legendaxesgrid` changes how LTO inlines it and moves that row; compare the five rows with each other, not with `legendaxesgrid` |
| `linetickgrid`, `linedatagrid` | The `legendaxesgrid` chart without its legend and with a tick-based grid, or a grid with a line every 10 (y) and 8 (x) data units, instead of the 16 px one |
| `scattertickgrid` | The `scatter32` chart with the same axes and a tick-based grid |
| `stackedbarinplace`, `stackedlineinplace` | The `stackedbar3x6` and `stackedline3x16` charts, with the data filled in place and the chart kept in memory. The row starts at the draw call, see the notes |
| `legendbuilder`, `legendnew` | A 3-entry `StandardLegend` (line entries, top right) rendered by `StandardLegendRenderer` without a chart, made with `StandardLegendBuilder` or with `StandardLegend::new` and `add_entry`. Both give the same frame |
| `gaugezones8` | The `gauge` chart with the maximum of 8 threshold zones, the three default zones removed |
| `curvemax` | `CurveChart`, 128 points (255 interpolated, the maximum), area fill, circle markers of size 5, line width 3, two axes and a 16 px grid |
| `errorbarsonly` | `ErrorBarRenderer`, errors in x and y, 8 points, without a chart beneath, whose stack would hide theirs |
| `legendbuilder16` | The `legendbuilder` legend with the maximum of 16 entries, added in one builder chain. Only the entries that fit the 64 px height are drawn, so the frame is that of `legendbuilder` |
| `compactbuilder8` | A `CompactLegend` with the maximum of 8 entries from one `CompactLegendBuilder` chain; its size is computed and its symbols are drawn one by one, as it has no renderer |
| `panelcustomgrid` | A 16-point `LineChart` in one panel of a 2x2 `SimpleDashboard`, with a custom grid of 64 lines each way |
| `dashboard2x2` | `SimpleDashboard::new(2, 2, 2)`: line, scatter, gauge (radius 12) and heatmap, one per quadrant |
| `line32`, `line32panel` | The `partsplain` chart (32-point `LineChart`, no axes, legend or grid), drawn directly and through a `PanelTarget` |
| `curve16own`, `curve16panel` | The `curve16` chart, drawn directly and through a `PanelTarget` |
| `dashboard2x2own`, `dashboard2x2panel` | The `dashboard2x2` panels, drawn directly and through one `PanelTarget` around the display |
| `griddashed` | `gridonly` with `dashed()` called on the grid builder. It is the parts image built with the `griddashed` feature, of which only this row is reported, so compare it with `gridonly` |

Notes:

- The gauge's default radius is 80, which does not fit a 128x64 target (the
  arcs would be clipped away and nothing drawn), so the scenario sets
  `radius(28)`. `add_threshold_zone` appends to the three default zones, so
  six zones are drawn.
- The stacked charts take a `StackedData<Point2D, 256>` (17052 bytes, up to
  8 layers of 256 points) whatever the number of layers used, so the data
  alone is far above the board's 24 KiB RAM. `stackedbar3x6` and
  `stackedline3x16` do not fit on the board; they are measured on the
  model's 64 KiB.
- `stackedbar3x6` and `stackedline3x16` take their data from `stacked_data`,
  which returns it by value, and their peak is well above that of the draw
  call: 1 KB more in a non-inlined function called by the bar chart's draw
  does not move `stackedbar3x6`. The two `inplace` rows paint the stack again
  before the draw call, so they cover the data, the chart and the drawing
  code. Filling the data and building the chart need more than that; the
  script prints this peak below the table, and `--max` does not check it. A
  whole program needs the larger of the two.
- `legendbuilder16` and `compactbuilder8` show the cost of long builder
  chains: each `add_*_entry(..)?` can leave another copy of the builder in the
  caller's frame. Adding the entries in place to `StandardLegend::new` or
  `CompactLegend::new` avoids it.
- The rows from `linetickgrid` to `stackedlineinplace`, `legendbuilder`,
  `legendnew` and the rows from `gaugezones8` to `dashboard2x2panel` run in an
  image of their own (a cargo feature with the scenario's name), and `--frames` does
  not list the frames of these images. With the three grid scenarios in one
  image (commit `18bdcf4c`) their rows are 44 to 120 bytes higher with rustc
  1.101.0, and from 684 bytes lower to 96 higher with 1.88.0, than in their own
  images, because LTO inlines the chart code differently.
- The dashboard scenario uses `SimpleDashboard`, which only computes
  viewports and needs no allocator. The `DrawTargetWrapper`/panel types in
  `src/dashboard/panel.rs` and `panel_simple.rs` use `Box` and are not
  compiled into the library (they are not declared in
  `src/dashboard/mod.rs`), so they are not measured.
- Chart colors for `BinaryColor` come from the `From<Rgb565>` conversion of
  the library defaults, so some default-colored elements (e.g. the gauge's
  black needle, hub and ticks) are `Off` and not visible in `lit`.

## Method

As in `tests/stack-usage/README.md`: standalone `no_std` crate (own
`[workspace]`, own `Cargo.lock`), embedded-charts by path with
`default-features = false` and features `no_std`, `line`, `gauge`,
`scatter`, `stacked-charts`, `heatmap`, `box-plot`, `error-bars`; no global
allocator. Built for `thumbv8m.main-none-eabi` with the board's profile
(release, `opt-level = "s"`, LTO, `codegen-units = 1`, `panic = "abort"`),
run on QEMU `mps2-an505` (Cortex-M33) with 64 KiB RAM. The free stack is
painted with `0xA5A5A5A5` before each scenario and scanned afterwards;
SysTick is off. Painting measures the stack the run used, not a static bound.

## Grid and in-place stacked rows

Measured with `scripts/stack_usage_charts.sh` on main at `18bdcf4c`,
floating-point backend, QEMU 8.2.2 (`mps2-an505`); the three grid rows with the
later commit "fix: draw minor ticks over the whole axis". These are figures from
QEMU, not from a board.

| Scenario | rustc 1.101.0 | rustc 1.88.0 | Frame FNV-1a | Lit pixels |
|---|---:|---:|---|---:|
| `linetickgrid` | 4864 | 4896 | dca69d28 | 1362 |
| `linedatagrid` | 4864 | 4896 | 0b725ff0 | 1606 |
| `scattertickgrid` | 4896 | 4936 | b5a3758c | 1242 |
| `stackedbarinplace` | 17496 | 17372 | 09515dbc | 2412 |
| `stackedlineinplace` | 18200 | 18200 | 06baf102 | 3837 |
| *Setup before the draw call, bars* | 19524 | 19532 | | |
| *Setup before the draw call, lines* | 19948 | 19948 | | |

## Drawing through `PanelTarget`

Each `panel` row draws what the row above it draws, into the same frame buffer,
so the difference between the two is what the wrapper adds in stack. Both run
in an image of their own. Compare `curve16panel` with `curve16own` and
`dashboard2x2panel` with `dashboard2x2own`, not with `curve16` and
`dashboard2x2`: those share the main image, where LTO inlines the chart code
differently (`curve16` is 16 bytes below `curve16own`, and `dashboard2x2` 88
below `dashboard2x2own`).

Measured with `scripts/stack_usage_charts.sh` on main at `18bdcf4c`, rustc
1.101.0, QEMU 8.2.2 (`mps2-an505`). These are figures from QEMU, not from a
board. Peak stack in bytes:

| Scenario | floating-point | libm-math | fixed-point | integer-math | cordic-math | Frame FNV-1a |
|---|---:|---:|---:|---:|---:|---|
| `line32` | 2708 | 2708 | 2708 | 2708 | 2708 | 0072c9ca |
| `line32panel` | 2812 | 2812 | 2812 | 2812 | 2812 | 0072c9ca |
| `curve16own` | 5060 | 5060 | 5060 | 5060 | 5060 | 30965fd5 |
| `curve16panel` | 5180 | 5180 | 5180 | 5180 | 5180 | 30965fd5 |
| `dashboard2x2own` | 4996 | 4996 | 4972 | 4996 | 4964 | 918a1b9a, cordic-math 5a2a927a |
| `dashboard2x2panel` | 5076 | 5076 | 5060 | 5076 | 5052 | 918a1b9a, cordic-math 5a2a927a |

The wrapper adds 104 bytes to the line chart, 120 to the curve and 80 to 88 to
the dashboard. The frame buffer has no `fill_solid` of its own, so the joined
runs reach it through the default of `DrawTarget`; a display driver with its
own `fill_solid` puts other code, and another amount of stack, below the
wrapper.

## Baseline

The scenarios of the main image, measured on main at `18bdcf4c`, rustc
1.101.0, embedded-graphics 0.8.2, QEMU 8.2.2; `legendaxesgrid` with the later
commit "fix: draw minor ticks over the whole axis":

| Scenario | Peak stack (bytes) | Frame FNV-1a | Lit pixels |
|---|---:|---|---:|
| gauge | 2596 | b08b2c61 | 677 |
| scatter32 | 3840 | b612c3a6 | 160 |
| stackedbar3x6 | 36564 | 09515dbc | 2412 |
| stackedline3x16 | 36788 | 06baf102 | 3837 |
| curve16 | 5044 | 30965fd5 | 230 |
| heatmap8x4 | 552 | b6116325 | 256 |
| boxplot5 | 592 | 88214740 | 712 |
| errorbars8 | 4772 | 94d7cbc6 | 249 |
| legendaxesgrid | 5248 | cd32200d | 771 |
| dashboard2x2 | 4908 | 918a1b9a | 1100 |

Two pictures differ from those of the commit that added this crate (`abb5b93f`):

- `curve16`: `fefcf473` changed the cubic spline, the default interpolation
  (9f2f929b, 266 lit pixels before).
- `stackedline3x16`: `d570e76e` ended the area fill on the last row of the
  plot, and `b097d6cc` then filled it up to the last column (af272d05, 3916 lit
  pixels before).

`size_of`: `StaticDataSeries<Point2D, 256>` 2092, `StackedData<Point2D, 256>`
17052, `GaugeChart` 492, `ScatterChart` 1064, `CurveChart` 1020,
`HeatmapChart` 112, `BoxPlotChart` 124, `ErrorBarRenderer` 48.

Reading the table: gauge, heatmap and box plot are small in stack (their cost
is draw calls, see the draw-call tests). Legend+axes+grid (5.1 KiB, of which
the plain line chart, `partsplain`, takes 3.7 KiB), curve (4.9 KiB), error bars
(4.7 KiB, with the line chart underneath) and scatter (3.8 KiB) follow. The
stacked charts are dominated by the `StackedData` value itself
(`--frames`: `stacked_data` 19224, `draw_stacked_lines` 17528,
`draw_stacked_bars` 17304). The largest library frames in the main image are
`ScatterChart::draw_with_collisions` (4304) and `curve::draw_sized` (2144).
