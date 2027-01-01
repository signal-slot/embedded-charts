# Stack use and draw calls per chart type

## Purpose and background

[ROADMAP.md](../ROADMAP.md) (v0.5.0) and [hardware/README.md](../hardware/README.md)
record two lessons from the first board run: the stack use was too large for
small MCUs, and the pie chart was far slower than line and bar because it
drew pixel by pixel. The board scenarios only cover line, bar and pie. This
document applies the same measurements to the other chart types (gauge,
scatter, stacked, curve, heatmap, box plot, error bars, legend with axes and
grid, and dashboard layouts), and records what was fixed and what changed.

**Nothing in this document was measured on a board.** All numbers come from
the host (draw-call counts, pixel writes), from a simulated display bus and
from QEMU (stack use, instruction counts). Board numbers may be a few dozen
bytes higher for the stack. None of the figures is a time on a device.

## Why the draw-call count matters

On a panel without a frame buffer (for example an ST7789 driven directly), a
driver that does not join pixels sets up one address window per `draw_iter`
pixel, but one per rectangle for `fill_solid` and one per call for
`fill_contiguous`. The **transaction** count used in this document is the draw
calls plus the `draw_iter` pixels. For a driver that opens a window for each
`draw_iter` pixel it is an upper bound on the windows set up. `mipidsi` joins
neighbouring pixels of one `draw_iter` call and then opens fewer (see "Bus
traffic through mipidsi" below). A shape that reaches the target through
`draw_iter` costs time proportional to its pixel count, while the same shape
drawn as rectangles or spans costs time proportional to its height. This is
why per-pixel pie slices were slow and why they were changed to horizontal
spans. The aim is to find charts that still draw large areas, or many 1-px
items, through `draw_iter`.

## Tools

Run from the repository root.

Stack use (QEMU, Cortex-M, one scenario per chart type):

```sh
scripts/stack_usage_charts.sh
scripts/stack_usage_charts.sh --max 4096   # fail if a scenario needs more
scripts/stack_usage_charts.sh --frames 10  # list the largest stack frames
scripts/stack_usage_charts.sh --backend integer-math  # build with one math backend
```

`--backend` picks the library's math backend for the build:
`floating-point` (the default), `fixed-point`, `integer-math`, `cordic-math`
or `libm-math`. The per-backend results are under "Stack use under the other
math backends" below.

It follows [tests/stack-usage/README.md](../tests/stack-usage/README.md): a
standalone `no_std` crate (`tests/stack-usage-charts`) built for
`thumbv8m.main-none-eabi` with the board profile, run on QEMU
`mps2-an505`. That README describes how QEMU is obtained and the stack
painting method. The existing line, bar and pie scenarios stay in
`scripts/stack_usage.sh`.

Draw calls (host):

```sh
cargo test --test chart_draw_call_counts -- --nocapture
cargo test --all-features --test chart_draw_call_counts -- --nocapture
```

The test counts calls on a recording `DrawTarget`, in the style of
`tests/draw_call_counts.rs` and `tests/render_base_draw_calls.rs`.

## What each number means

- **Stack beyond the data**: peak stack touched by one scenario function,
  minus the size of the data series the scenario holds on its own stack.
  This is what the library needs, measured by painting (a path the scenario
  does not take is not covered).
- **Calls**: the number of `DrawTarget` method calls (`draw_iter`,
  `fill_solid`, `fill_contiguous`, `clear`) for one `draw`.
- **draw_iter pixels**: the number of pixels delivered through `draw_iter`
  in that draw. It is the part that can cost a window per pixel on a panel
  without a frame buffer (at most; see "Why the draw-call count matters").

## How pixel identity is guaranteed

Each fix must not change the output. Before a chart is changed, a baseline
test pins its pixels, like `tests/pie_render_baseline.rs`: the chart is drawn
into a fixed-size buffer and an FNV-1a hash (plus the lit-pixel count) is
compared with a constant. Chart types whose geometry goes through the math
backend have one pinned value per backend (`cargo test` with each of the
math features), so a change has to produce the same hash under every
backend. The stack scenarios also print the frame buffer hash, so a change
to the rendering shows up next to the stack numbers.

Every change also has to pass `cargo fmt --check`, clippy with all
features, the tests with default and all features, `cargo +1.88.0 check`
and the `thumbv6m` `no_std` build, and must not add alloc use.

## Results

All numbers were taken on the host with the commands under "Tools", at
commit 6531b89 (QEMU 8.2.2, `qemu-system-arm` from the
machine). That commit includes every fix of this work: gauge arcs, zones
and needle as spans, the gauge integer-math scale fix, error-bar fills, the
heatmap range, dashboard viewports, axis and grid fills, and
`GridBuilder::dashed()`. An earlier edition of this document was measured
at 67e36b0; the ten chart scenarios and every draw-call count are the same
at both commits, and the two values that moved are named where they
appear (the grid parts scenarios and the `LineChart::draw_smoothed`
frame). The grid rows were re-measured at 7ed242d (the dashed-grid fill
commit): the line + axes + grid draw-call rows are unchanged there, and
the grid stack rows are updated below with their before/after and the
cause of their move. "Before" is the commit before the fix of that chart (the stack
column was measured by building that commit's chart source into the same
scenario crate; the call columns come from the fix commit's message where
the test did not exist yet). Charts that are only measured have the same
value in both columns. Nothing here was run on a board.

The two stacked rows and the per-backend section were re-measured at
c3317c5 (the tip these corrections were made on): three stacked
clamp/overflow fixes merged since 6531b89 (086bc36, ddeb398, bcfd372, from
the #709 backend-overflow work) changed the stacked draw output, and the
stacked-lines peak dropped by 17144 B, exactly the shrink of its
`draw_stacked_lines` frame. Every other non-grid row was re-checked at
c3317c5 and stayed at or near the noise band (gauge 2044 against 2036,
curve 7076 against 7108, box plot 496 against 464, error bars 4396 against
4452); those rows are left at their 6531b89 values. The grid parts
scenarios were not re-checked here. The gauge rows were re-measured twice
more at the current tip: first at 86c6b59 (gauge-exact-arcs), then at
cbe359b (gauge-raw-merge), which the gauge figures below come from: the
gauge stack peak (then 2268 B on QEMU `floating-point`) and the two gauge
draw-call rows are from the latter run; every other row keeps the value
noted above. Later, at 7ca8490, all five backends were run again on QEMU
(see "Stack use under the other math backends"); the gauge, scatter, curve,
heatmap and dashboard stack figures are from that tip, and the dashboard
draw-call row is from a `chart_draw_call_counts` run at 0e18fc6; they replace
the values named for those charts here.
Last, fa774ab (gauge stack trim) lowered the gauge and dashboard peaks; the
gauge and dashboard stack figures, on all five backends, and the gauge frame
list below were re-measured at f98d579 and replace the ones named above.
All stack figures (not the draw-call counts) were then re-measured at
016a373, built with rustc 1.100.1 and run on QEMU 8.2.2: the values given
for 016a373 below replace any earlier ones. For the error bar, legend and box
plot rows the commits behind the differences are given under "Current stack
peaks and causes"; for the other rows they were not all broken down.
The section on the other math backends has since been replaced by a run at
45900f2.

The stack figures are the peak stack of one scenario into a 128x64
`BinaryColor` frame buffer, *including* the data the scenario builds on its
own stack. "Beyond data" subtracts that data (series256=2092,
stacked256=17052, gauge=492, scatter=1064, curve=1020, heatmap=112,
boxplot=124, errorbar=48 bytes; the dashboard scenario does not report its
data size). The painted peak jitters by a few tens of bytes when LTO
inlines differently (error bars read 4404, 4444 and 4452 in three builds of
unrelated code), so read differences under about 50 bytes as noise.

### Current stack peaks and causes (2b6b86e)

The later tables are dated by the commits they name. The table below is the
output of `scripts/stack_usage_charts.sh` at 2b6b86e (exit 0; QEMU 8.2.2,
`floating-point`, rustc 1.101.0; emulated, not a board). The run also draws the
`line32`, `line32panel`, `curve16own`, `curve16panel`, `dashboard2x2own` and
`dashboard2x2panel` scenarios; they are not repeated here, and read the same as
the `floating-point` column under "Stack use under the other math backends"
(45900f2). `boxplot5` reads 592 B against 568 B there: 45f3ab5 came later and
its message gives that step.
A run at 545236e (same QEMU, backend and rustc) gave the same value for every
row of the table below.

| Scenario | peak (bytes) |
|---|---:|
| `gauge` | 2596 |
| `scatter32` | 3712 |
| `stackedbar3x6` | 36564 |
| `stackedline3x16` | 36756 |
| `curve16` | 4940 |
| `heatmap8x4` | 480 |
| `boxplot5` | 592 |
| `errorbars8` | 4548 |
| `legendaxesgrid` | 4192 |
| `dashboard2x2` | 4964 |
| `partsplain` | 3748 |
| `legendonly` | 3812 |
| `axesonly` | 3952 |
| `gridonly` | 4992 |
| `griddashed` | 5720 |
| `partsall` | 5048 |
| `linetickgrid` | 3864 |
| `linedatagrid` | 3864 |
| `scattertickgrid` | 3904 |
| `stackedbarinplace` | 17496 |
| `stackedlineinplace` | 18184 |
| `legendbuilder` | 1940 |
| `legendnew` | 2060 |
| `gaugezones8` | 3036 |
| `curvemax` | 6556 |
| `errorbarsonly` | 848 |
| `legendbuilder16` | 22524 |
| `compactbuilder8` | 3088 |
| `panelcustomgrid` | 5620 |

`griddashed` is the parts scenario with a dashed grid only; `gridonly` draws a
solid one. The six rows from `gaugezones8` to `panelcustomgrid` are worst-case
options:

| Added scenario | What it draws |
|---|---|
| `gaugezones8` | gauge with the maximum of 8 threshold zones |
| `curvemax` | curve chart of 128 points with area, markers, axes and grid |
| `errorbarsonly` | error bars in x and y, 8 points, without a chart |
| `legendbuilder16` | 16-entry `StandardLegend` from a builder chain |
| `compactbuilder8` | 8-entry `CompactLegend` from a builder chain, size and symbols |
| `panelcustomgrid` | line chart in a dashboard panel with a custom grid of 64 + 64 lines |

The two `inplace` rows start at the draw call. Filling the data and building
the chart before it peak at 19524 B (bars) and 19908 B (lines). The frame
hashes of curve (`30965fd5`, 230 lit pixels) and stacked lines (`06baf102`,
3837) differ from those named further down. The two `StandardLegend` rows share
one frame, `a619c3cf` (51 lit pixels).

#### Grid temporary and size of chart values

Measured with rustc 1.101.0, `floating-point`, on the b98f854 tree
(`thumbv8m.main-none-eabi`; the sizes report names no commit of its own).

- **Grid temporary.** `GridBuilder::build` builds the 712 B `GridSystem` by
  value; its frame in the parts image is 1064 B. The best shape tried lowers
  `gridonly` by 324 B and `partsall` by 320 B without moving another row on
  1.101.0, but on rustc 1.88.0 it raises `legendaxesgrid` by 624 B and three
  other grid rows by 112 to 360 B, and it raises rows for callers of
  `dashed()` on both. It is **not applied**.
- **Chart values.** `LineChart` is 1008 B, `CurveChart` 1020 B and
  `ScatterChart` 1064 B (`BinaryColor`). `GridSystem` is 712 B of each, set or
  not: two 324 B containers sized by the 64-position custom grid. Every
  `ChartConfig` holds a 72 B title. A `StandardLegend` entry was 88 B (84 B
  since 297ccf2, which made the legend 64 B smaller). The one further
  reduction measured, tick counts stored as `u8`, saves 16 B per line, curve or
  scatter chart and 16 B of stack on most rows (24 B on `axesonly`). It is
  **not applied**.

#### Curve and `StandardLegendBuilder`, before and after

Peak stack in bytes (QEMU, `floating-point`, rustc 1.101.0). The frame
hashes did not change.

| Scenario | before | after | changed by |
|---|---:|---:|---|
| `curve16` (121 interpolated points) | 6212 | 5260 | e846b98 |
| `legendbuilder` (3 entries, no chart) | 11040 | 1852 | b98f854 |
| `legendnew` (`new` + `add_entry`, no chart) | 1988 | 1988 | unchanged |

- **Curve.** `CurveChart::draw` used to reserve a 256-point series for every
  curve. It now takes a 128-point one for curves of up to 128 interpolated
  points. Longer curves (up to 256 points) need 72 B more than before: 6284
  instead of 6212 B at 129 and at 249 points (figures from e846b98's message,
  measured with a temporary edit of the scenario, not a committed one).
- **`StandardLegendBuilder`.** `build()` moves the collected entries into the
  legend instead of pushing them into a new one, and the builder's methods
  carry inline attributes. The "before" values are from b98f854's message,
  measured at 9fae88c, which added the two scenarios. With rustc 1.88.0 the
  same message gives 11032 -> 1876 B (`legendbuilder`) and 1956 -> 1956 B
  (`legendnew`).
- **The builder is not as cheap as `new` in general.** Longer chains and
  loops gain less (b98f854's message, temporary edits of the scenario; rustc
  1.101.0, 1.88.0 in brackets): 8 entries with mixed add methods 23520 ->
  11752 B (27572 -> 14944 B), three entries added in a loop 7816 -> 4928 B
  (6252 -> 4780 B). `new` with `add_entry` needs less stack in both.

#### Error bars, legend and box plot

These three rows rose between 7ca8490 and 016a373. Each step was measured
with rustc 1.100.1; the frame hashes did not change. In each case the frame
that grew is the scenario function, into which LTO inlines the library.

- **Error bars, 4340 -> 4492 B.** 80f2bf1 (clip wide error-bar strokes to the
  viewport) adds 152 B; the other steps cancel out.
- **Line + axes + grid + legend, 4104 -> 4368 B.** 90f1d0c (triangle,
  diamond, star and cross legend symbols) adds 120 B and 217b1bd (legend line
  markers, patterns and borders) adds 160 B; smaller steps make up the rest.
- **Box plot, 496 -> 560 B.** d28e2a8 (+8), ffd9f37 (+40) and cb5a42b (+16),
  the clipping and range handling of three fixes. It is left as it is.

116ff53 then kept the legend's `draw_marker` out of line, with the same
pixels (rustc 1.100.1). Against its parent, `legendaxesgrid` went 4424 ->
4192 B and `legendonly` 4088 -> 3816 B. The same diff applied to 016a373 gave
4368 -> 4128 B and 4032 -> 3804 B. `partsall` stayed at 5048 B in all four
builds. These two rows and error bars have read differently since a60ec70
(table above); the later moves were not attributed to commits.

No code change was made for error bars: `errorbars8` was at 4516 B at
b89f979. Keeping `ErrorBarRenderer::draw_with_bounds` out of line gave 4308 B
instead of 4492 B when a line chart is drawn first in the same function (rustc 1.100.1),
but cost 96 to 112 B more for error bars drawn alone, so it was not adopted.

#### Curve and scatter

Deepest path of each scenario at b89f979, from a QEMU instruction trace
(bytes per frame):

- **`curve16`, 5260 B:** scenario `draw_curve` 3216 (with `CurveChart::draw`
  inlined), `curve::draw_sized::<128>` 1176, `curve::draw_curve` 72,
  `LineView::draw` 208, styled `Line` draw 304, `ThickPoints::new` 192,
  `next_parallel` 92. The scenario's data series is 2092 B and the chart value
  1020 B; `draw_sized` holds the interpolated series. Above 128 interpolated
  points `draw_sized::<256>` (2200 B) takes its place.
- **`scatter32`, 3712 B:** scenario `draw_scatter` 3192, `ScatterChart::draw`
  232, `draw_point` 112, styled `Circle` draw 144, `Scanlines::next` 32. The
  data series (2092 B) and the chart value (1064 B) are most of it.
  `draw_with_collisions`, the largest scatter frame in the image, is not on
  this path.

Curve went from 7060 to 6100 B mainly with cfff549 (`curve::draw_curve`
borrows the line chart instead of copying it; 14d456c added 72 B back), and
all five backends gave 6100 B at a88a8e8 (rustc 1.100.1). It read 6212 B at
a60ec70 and 5260 B since e846b98 (above), and all five backends gave 5260 B
at 9934828. Scatter went from 3624 to 3696 B with cd56fcc,
d0ebbd0, a5ed6ed and cebf07a.

#### Other chart configurations

An early, small set of gauge, heatmap, box plot, error bar, curve and
`DefaultLegend` options (e885a55, rustc 1.100.1, `floating-point`, uncommitted
harness) stayed close to its charts' scenarios. A wider study (next
subsection) shows that this does not hold in general: **long curves, 8-zone
gauges and large heatmaps need over 500 B more than the same chart's existing
scenario**, and so do the legend builders and a large custom grid.
For a large heatmap the extra stack is the caller's own data, not the
library's.

`StandardLegend` built with `StandardLegendBuilder` already stood out in the
early set. These are the figures of e885a55, before b98f854:

| Legend, 3 line entries | with line chart, axes, grid | legend alone |
|---|---:|---:|
| `DefaultLegend` | 4072 | 1080 |
| `StandardLegend`, `new` + `add_entry` | 4080 | 2044 |
| `StandardLegend`, `StandardLegendBuilder` | 7640 | 6568 |

At that commit `legendaxesgrid` was 4368 B. The builder's frame held four
1532 B builder values, and `StandardLegend::new` with `add_entry` drew the
same pixels with much less stack. b98f854 has since cut the builder's stack
(see "Curve and `StandardLegendBuilder`, before and after" above, which has
the "legend alone" figures of committed scenarios; their harness differs from
this one, so compare each only with itself). The "with line chart, axes, grid"
column was not re-measured.

#### Stack of chart options and layouts (0538814)

**Commit** 0538814. **Compiler** rustc 1.101.0, with a cross-check on 1.88.0.
**Method:** QEMU 8.2.2 `mps2-an505`, `thumbv8m.main-none-eabi`,
`floating-point`, the harness's release profile and its paint and scan code,
one image per scene, scene code not committed. These are emulator figures.
Each peak includes the data the scene holds on its stack.

"Δ alone" is the peak minus that of the chart's existing scenario **rebuilt in
an image of its own**. Do not compare an option with the shared harness row:
the shared image adds stack of its own (`gauge` read 2044 B there and 1500 B
alone).

| Existing scenario | shared harness | alone |
|---|---:|---:|
| `gauge` | 2044 | 1500 |
| `heatmap8x4` | 464 | 456 |
| `boxplot5` | 560 | 376 |
| `errorbars8` | 4516 | 4404 |
| `curve16` | 5260 | 5092 |
| `legendnew` | 1960 | 1960 |
| `legendbuilder` | 1796 | 1796 |
| `dashboard2x2` | 4396 | 4428 |
| 3-entry legend without the line chart of `legendonly` | 3832 (with the chart) | 932 |
| grid without the line chart of `gridonly` | 5008 (with the chart) | 1164 |

Later commits changed the drawing or building code behind some of these rows,
and they were not measured again, for example the gauge (569b840), heatmap
(def4365, b0fd31b), curve (42378a3), error bars (51fa7fe), box plot (edd88b9), text
(9f964bd) and `CompactLegendBuilder` (6d44081). In particular, every gauge and
gauge dashboard figure here predates the arc end point table of 569b840.

Gauge (52 B of data). The arc type (including a custom sweep of 2000°), the
needle shape, width and length, the default radius and removing the added
zones all leave the peak at 1500 B (Δ alone 0).

| Scene | peak | Δ alone |
|---|---:|---:|
| default zones + 5 more | 1996 | +496 |
| 8 zones (two builder chains) | 2396 to 2484 | +896 to +984 |
| 8 zones, full circle, wide needle, title | 2996 | +1496 |

Heatmap. A gap, background, margins, fixed range or 8-stop ramp changes the
peak by -8 to +24 B.

| Scene | peak | Δ alone | data |
|---|---:|---:|---:|
| cell border (with or without gap, NaN cell) | 504 to 624 | +48 to +168 | 128 |
| 32-stop ramp | 852 | +396 | 128 |
| border, gap, background, range, margins | 640 | +184 | 128 |
| 32x16 cells | 2376 | +1920 | 2048 |
| 128x64 cells, one per pixel | 33096 | +32640 | 32768 |

Outside the data, both large grids use 328 B.

Box plot (164 B of data; 644 B for 32 categories). Fixed or fractional width,
a cap of 15, no cap, a clipped range, background and margins, and
`from_samples` stay within -24 to +48 B of the 376 B. 32 categories take 856 B
(+480), the data being 480 B larger.

Error bars (452 B of data; 2544 B with the line chart). `errorbars8` mostly
measures the line chart under the bars.

| Scene | peak | Δ alone |
|---|---:|---:|
| bars without a line chart: symmetric, asymmetric, x and y, x only, cap 0 or 11, line width 3, automatic bounds | 776 to 856 | -3628 to -3548 |
| every option, over a line chart | 4420 | +16 |

Curve (2092 B of data). The interpolation type, closing the curve, width 5 and
the four markers leave the peak at 5092 B.

| Scene | peak | Δ alone |
|---|---:|---:|
| area fill | 5244 | +152 |
| grid | 5168 | +76 |
| axes, with or without grid | 5400 | +308 |
| 1 point | 3688 | -1404 |
| 32 points (249 interpolated) or 128 points (255, the maximum) | 6116 | +1024 |
| 128 points, fill, markers | 6268 | +1176 |
| 128 points, fill, markers, axes, grid | 6424 | +1332 |

Legends. The compact and custom legends have no renderer; they were measured
by building them, `calculate_size` and `render_symbol`.

| Scene | peak | Δ alone | against | data |
|---|---:|---:|---|---:|
| `DefaultLegend`, 8 entries (maximum) | 932 | 0 | 3-entry legend | 556 |
| same, mixed symbols | 1384 | +452 | 3-entry legend | 556 |
| `DefaultLegend`, all 10 positions x 2 orientations | 980 | +48 | 3-entry legend | 556 |
| `StandardLegend::new`, 16 entries (maximum) | 2056 | +96 | `legendnew` | 1452 |
| same, every symbol kind | 2328 | +368 | `legendnew` | 1452 |
| `StandardLegendBuilder`, 4 mixed entries, professional style | 3712 | +1916 | `legendbuilder` | 1452 |
| same, 8 entries | 9204 | +7408 | `legendbuilder` | 1452 |
| same, 16 entries, chained | 22388 | +20592 | `legendbuilder` | 1452 |
| same, 16 entries, added in a loop | 4736 | +2940 | `legendbuilder` | 1452 |
| `CompactLegend::new`, 8 mixed entries | 1096 | -864 | `legendnew` | 428 |
| `CustomLegend::new`, 12 entries (maximum) | 1688 | -272 | `legendnew` | 992 |
| `CustomLegendBuilder`, 12 entries added after `build` | 1688 | -108 | `legendbuilder` | 992 |

Dashboards and grids. None of the 8 presets and no panel count up to 16
changes the stack by itself.

| Scene | peak | Δ alone | against | data |
|---|---:|---:|---|---:|
| 8 presets, heatmap panels | 840 | -3588 | `dashboard2x2` | 32 |
| 8 presets, line panels | 3948 | -480 | `dashboard2x2` | 2092 |
| 16 panels, `get_all_viewports` | 3940 | -488 | `dashboard2x2` | 2092 |
| panels with spans | 3716 | -712 | `dashboard2x2` | 2092 |
| one line panel, no grid | 3692 | -736 | `dashboard2x2` | 2092 |
| same with a linear, dashed or tick grid | 3772 | -656 | `dashboard2x2` | 2092 |
| same with a custom grid, 64 + 64 lines (maximum) | 5636 | +1208 | `dashboard2x2` | 2092 |
| grid alone, linear or dashed | 1164 | 0 | grid alone | 0 |
| grid alone, custom, 64 + 64 lines | 2788 | +1624 | grid alone | 0 |

The same outliers appear on rustc 1.88.0:

| Scene, rustc 1.88.0 | peak |
|---|---:|
| `StandardLegendBuilder`, 16 entries | 22412 |
| curve, 128 points, fill, markers, axes, grid | 6520 |
| custom grid panel | 5800 |
| mixed standard legend (4 entries, builder) | 3776 |

Where the stack of the outliers goes (0538814, rustc 1.101.0):

| Outlier | Cause | What lowers it, same pixels |
|---|---|---|
| `StandardLegendBuilder` chain | a 22032 B caller frame: about one 1468 B builder copy per `add_line_entry(..)?` | add the entries in place (below) |
| curve over 128 interpolated points | `draw_sized::<256>` is 2200 B (1176 B for 128) | only streaming the points; not tried |
| custom grid in a panel | the caller's frame holds copies of two 64-line grids | partly: build the chart in its own `#[inline(never)]` function (5636 -> 5000 B) |
| 8-zone gauge | the caller's frame holds copies of the 492 B builder; drawing needs no more | partly: the same (2396 to 2484 -> 2132 B) |
| heatmap 32x16 and 128x64 | the caller's data | not a library cost |

**Long builder chains are avoidable.** Create the legend with
`StandardLegend::new` or `CompactLegend::new` and call `add_entry` on it in
place. For 16 standard entries that took 2056 B instead of 22388 B, and for
the 4 mixed entries 2248 B instead of 3712 B (0538814).

`CompactLegendBuilder` was the other outlier. 6d44081 lowered its stack; these
are the figures of its commit message (QEMU `mps2-an505`,
`thumbv8m.main-none-eabi`, `floating-point`, harness release profile, one
uncommitted scene per image; parent of 6d44081 -> 6d44081). The scene code
differs from the study's, so do not compare them with the table above.

| Compact legend | rustc 1.101.0 | rustc 1.88.0 |
|---|---:|---:|
| builder chain, 3 entries | 3504 -> 872 | 3512 -> 880 |
| builder chain, 8 entries | 7936 -> 3088 | 8912 -> 3976 |
| `new` + `add_entry`, 8 entries | 936 -> 936 | 944 -> 944 |

### Stack (QEMU Cortex-M33, `scripts/stack_usage_charts.sh`)

"Peak after" is the value of a `scripts/stack_usage_charts.sh` run at
016a373 with rustc 1.100.1 (QEMU emulator, not a board), except in the gauge
and dashboard rows, which are from edd88b9 with rustc 1.101.0. The harness scoping
f763699 had earlier lowered the error bars (-112 B), dashboard (-24 B) and
combined legend (-716 B) rows against their 6531b89 values: it scopes the
harness temporaries in inner blocks, a change in
`tests/stack-usage-charts`, not in the library.

| Chart | peak before | peak after | beyond data after | Notes |
|---|---:|---:|---:|---|
| gauge (semicircle, 3 zones) | 1620 | 2596 | 2104 | before = the 0.4.0 Line-segment arcs and `draw_iter` needle (before b1b188a); 2044 with the ring-span arcs and the `SpanTarget` needle (56feee8), which changed the frame. 86c6b59 (gauge-exact-arcs) draws the 0.4.0 segments again, as runs written per band: +216 B over the ring spans and +640 B over 0.4.0 at that commit, traded for 6425 -> 261 window set-ups (the figure of that stage; 188 now). cbe359b (gauge-raw-merge) cuts the raw calls with identical pixels (needle mask rectangles, hub stairs, arc rows merged across bands): +8 B over 86c6b59, transactions 261 -> 188 (see below). fa774ab (gauge stack trim) reshapes the frames without changing pixels, draw calls or transactions: 2268 -> 2100 B, still +480 B over 0.4.0 at that stage; 2092 B at 016a373, 2044 B at 9934828. The 128x64 frame is the 0.4.0 one again: hash `b08b2c61`, 677 lit pixels (the ring-span stage was `d1096b08`, 718). Measured on QEMU `floating-point`; the per-backend table below (45900f2) has all five backends. 2596 B at edd88b9: 569b840 keeps the arc end points in a table on the stack |
| scatter (32 points) | 7532 | 3696 | 2632 | measured only by this plan; `scatter.rs` was changed by another plan, and the peak fell from 7532 B to 3624 B (7ca8490; 3696 B at 016a373). The collision buffer was shrunk earlier by c34eb98 (9,216 to 4,096 B, pixels identical; see CHANGELOG) |
| stacked bars (3x6) | 36420 | 36564 | 19512 | measured only; +136 B at c3317c5 after the stacked clamp fixes; over the 24 KiB RAM model (see below) |
| stacked lines/area (3x16) | 53724 | 36620 | 19568 | measured only; -17144 B at c3317c5 after the stacked clamp fixes; over the 24 KiB RAM model (see below) |
| curve (16 points) | 7108 | 6100 | 5080 | measured only; 7060 B at 7ca8490 |
| heatmap (8x4) | 616 | 584 | 472 | min/max resolved once per draw (52aa059); -40 B then (616 -> 576), 584 at 7ca8490 (+8 B, within noise) |
| box plot (5 categories) | 464 | 560 | 436 | already optimal in draw calls; 496 B at 7ca8490, 560 B at 016a373 (+64 B, more than the ~50 B noise band) |
| error bars (8 points over a line) | 4444 | 4492 | 4444 | before = e052dd3^; 4452 at 6531b89, 4340 B after -112 B from the harness scoping f763699 (not the library), 4492 B at 016a373; the chart's own frames are small (below) |
| line + axes + grid + 3-entry legend | 4820 | 4368 | 2276 | series256 subtracted; before = earlier measurement, before the axis-line and grid-line fills (a98bfe1, 67e36b0); 4104 measured after the scoping and the parts-ELF change (4112 at 7ed242d, same within noise). The -600 B against 4712 is the harness scoping f763699 (the scenario's data, chart and legend temporaries moved into inner blocks; no library code and no scenario draw changed), not the dashed-grid fill 7ed242d, which leaves this scenario's peak and frame hash (cd32200d) unchanged: 4664 B at e15fc90 just before the scoping, 4112 B both at eba775b just before the fill and at 7ed242d, 4104 B in the last run of that edition; 4368 B at 016a373 |
| dashboard 2x2 (line, scatter, gauge, heatmap) | 7780 | 4964 | n/a | `SimpleDashboard` itself is about 184 B; 7756 before the 7ca8490 re-run, which includes the scatter and gauge changes (the drop was not broken down). fa774ab (gauge stack trim) took it from 4604 to 4436 B; it read 4444 B at f98d579 and at 016a373. 4964 B at edd88b9, mainly from the gauge's arc end point table (569b840), with 16 B from def4365 |

The same run also reports the parts scenarios from a second image, so the
cost of each part can be read separately:

| Parts scenario (line chart of 32 points) | peak at 67e36b0 | peak at 6531b89 | peak, scoped harness (016a373) |
|---|---:|---:|---:|
| line chart alone | 3812 | 3812 | 3756 |
| plus legend only | 4428 | 4428 | 4032 |
| plus axes only | 4024 | 4024 | 3960 |
| plus grid only | 5376 | 5704 | 5008 |
| axes, grid and legend together | 5504 | 5760 | 5048 |

The two grid rows rose by 328 B and 256 B between 67e36b0 and 6531b89,
and fell below the 67e36b0 values once the harness scoped its temporaries
(f763699). The rise therefore sits in the scenario harness, which kept the
grid, chart and series values of the grid scenarios live across the draw,
not in the library: the grid change between the two commits, 4793f71
(`GridBuilder::dashed()` is honoured), does not move these peaks. At the
tip the same scenarios measure 5008 B and 5048 B (frame hashes b13a8d9a and
cd32200d, identical before and after the dashed-grid fill 7ed242d, so the
fill changes neither peak nor pixels: they draw solid grid lines). They
measured 5704 B and 5760 B at e15fc90, just before the scoping. When the
harness was scoped, the three non-grid rows read 3764 B, 3812 B and 3976 B
(legend only moved most, -616 B, for the same reason; the line-alone and
axes-only rows stayed within the ~50 B noise band, their peak being inside
the library draw), and the combined scenario of the main image moved
4712 B -> 4104 B. At 016a373 the three non-grid rows read 3756 B, 4032 B and
3960 B (legend only +220 B) and the combined scenario 4368 B.

`scripts/stack_usage_charts.sh --frames` now also lists the largest frames
of the parts ELF, where the grid scenarios live: `draw_line_parts` is
3912 B with axes, grid and legend (`<true, true, true>`), 3872 B with the
grid only, 3200 B with the legend only, 3160 B with the axes only and
3152 B for the plain line chart; `GridBuilder::build` is 1064 B.

Frames of `draw_error_bars` (3848 B at 016a373) and `draw_dashboard`
(3432 B) were broken down by the errbar-dashboard-frames work: `src/chart/error_bar.rs`
and `src/dashboard` hold no stack temporary worth removing. The rest of
those frames is the harness `Series` capacity (2092 B) and the sizes of
`LineChart` and `GridSystem`, which belong to other plans.

The styled `Line` fallback in `draw_error_bars` (lines that are not
axis-aligned) was also checked as a source of that frame and is not the
cause: `errorbars8` did not move (4340 B then, 4492 B at 016a373). A read-only audit of the static stack
frames (`static-frames-audit`) found that heatmap, box plot, legend and
dashboard code need no change (the legend was changed later, 116ff53; see above).

#### Outliers that remain against the 24 KiB RAM model

Two scenarios need more stack than the whole RAM of the 24 KiB
(24576 B) model, and run here only because the QEMU machine has 64 KiB:

| Scenario (b89f979) | peak | draw frame | `stacked_data` frame |
|---|---:|---:|---:|
| `stackedline3x16` (stacked lines/area, 3 layers x 16) | 36756 | 17496 | 19224 |
| `stackedbar3x6` (stacked bars, 3 layers x 6) | 36564 | 17304 | 19224 |

The cause is that the scenario's `stacked_data` returns the 17052 B
`StackedData` by value. The draw function's frame holds the destination
(`draw_stacked_lines`, `draw_stacked_bars`, with the chart draw inlined), and
`stacked_data` builds a second copy in its own frame and copies it over. The
peak is reached while the data is built: the two frames plus 36 B. The draw
code makes no copy of the data set.

So `stacked.rs` needs no change for these two frames. Filling the data set in
place, a change to the harness only, gave 19556 B (lines) and 19508 B (bars)
with the same pixels (f655a5b, rustc 1.100.1); that patch is not committed.
The `inplace` rows measure data filled in place with the chart kept in memory
(table above). What remains is mostly the fixed capacity of
`StackedData<_, 256>`; a change to it in `src/chart/stacked.rs` belongs to
plan #709.

Every other scenario of the b89f979 run stays under 8 KiB apart from the two
`inplace` rows; the next largest are the curve (5260 B) and the line + grid
parts scenarios (up to 5048 B). Of the six added rows (b5916f6),
`legendbuilder16` needs 22436 B, 2140 B less than the whole 24 KiB; the other
five stay under 8 KiB.

Largest frames of the firmware at 016a373 (`--frames 14`, push + `sub sp` of
the prologue; LTO inlines chart draws into the scenario functions): 19224
`stacked_data`, 17360 `draw_stacked_lines` (34472 at 6531b89), 17304
`draw_stacked_bars` (17168), 4296 `ScatterChart::draw_with_collisions`
(10424 before c34eb98), 3848 `draw_error_bars`, 3568
`draw_legend_axes_grid` (3832 before the harness scoping), 3432
`draw_dashboard`, 3216 `draw_curve` (the scenario function), 3192
`draw_scatter`, 2216 `curve::draw_curve`, 1088 `main`, 1080 `draw_gauge`,
472 `GaugeChart::draw_arc_segments` and 464 `GaugeChart::draw_arcs_ring`.
`LineChart::draw_smoothed` was 12464 B and
`CurveInterpolator::linear_interpolation` 4192 B at 67e36b0; after 6531b89
(another plan; the smoothed line is streamed instead of buffered)
`draw_smoothed` was 264 B (328 B at 016a373) and `linear_interpolation` is no
longer a frame of the firmware. No scenario peak changed with it: the
scenarios here do not draw a smoothed `LineChart`.

#### Stack use under the other math backends

`scripts/stack_usage_charts.sh --backend <name>` builds the scenario crate
with one math backend. All five were run at 45900f2 with rustc 1.101.0, and
the default backend also with rustc 1.88.0 (QEMU 8.2.2, `mps2-an505`). These
are emulator measurements, not board measurements. All 35 scenarios drew
(`ok=true`) in every run. Peak stack in bytes:

| Scenario | floating-point | fixed-point | integer-math | cordic-math | libm-math | 1.88.0 (floating-point) |
|---|---:|---:|---:|---:|---:|---:|
| `gauge` | 2596 | 2572 | 2596 | 2564 | 2596 | 3100 |
| `scatter32` | 3712 | 3712 | 3712 | 3712 | 3712 | 3704 |
| `stackedbar3x6` | 36564 | 36564 | 36564 | 36564 | 36564 | 36556 |
| `stackedline3x16` | 36756 | 36756 | 36756 | 36756 | 36756 | 36740 |
| `curve16` | 4940 | 4940 | 4940 | 4940 | 4940 | 4944 |
| `heatmap8x4` | 480 | 480 | 480 | 480 | 480 | 472 |
| `boxplot5` | 568 | 568 | 568 | 568 | 568 | 544 |
| `errorbars8` | 4548 | 4548 | 4548 | 4548 | 4548 | 4584 |
| `legendaxesgrid` | 4192 | 4192 | 4192 | 4192 | 4192 | 4496 |
| `dashboard2x2` | 4964 | 4940 | 4964 | 4932 | 4964 | 7444 |
| `partsplain` | 3748 | 3748 | 3748 | 3748 | 3748 | 3800 |
| `legendonly` | 3812 | 3812 | 3812 | 3812 | 3812 | 3864 |
| `axesonly` | 3952 | 3952 | 3952 | 3952 | 3952 | 3992 |
| `gridonly` | 4992 | 4992 | 4992 | 4992 | 4992 | 5008 |
| `partsall` | 5048 | 5048 | 5048 | 5048 | 5048 | 5024 |
| `linetickgrid` | 3864 | 3864 | 3864 | 3864 | 3864 | 4224 |
| `linedatagrid` | 3864 | 3864 | 3864 | 3864 | 3864 | 4224 |
| `scattertickgrid` | 3904 | 3904 | 3904 | 3904 | 3904 | 4656 |
| `stackedbarinplace` | 17496 | 17496 | 17496 | 17496 | 17496 | 17372 |
| `stackedlineinplace` | 18184 | 18184 | 18184 | 18184 | 18184 | 18128 |
| `legendbuilder` | 1940 | 1940 | 1940 | 1940 | 1940 | 1956 |
| `legendnew` | 2060 | 2060 | 2060 | 2060 | 2060 | 2076 |
| `gaugezones8` | 3036 | 3012 | 3036 | 3004 | 3036 | 3220 |
| `curvemax` | 6556 | 6556 | 6556 | 6556 | 6556 | 6584 |
| `errorbarsonly` | 848 | 848 | 848 | 848 | 848 | 840 |
| `legendbuilder16` | 22524 | 22524 | 22524 | 22524 | 22524 | 22540 |
| `compactbuilder8` | 3088 | 3088 | 3088 | 3088 | 3088 | 3976 |
| `panelcustomgrid` | 5620 | 5620 | 5620 | 5620 | 5620 | 5648 |
| `line32` | 2676 | 2676 | 2676 | 2676 | 2676 | 3768 |
| `line32panel` | 2764 | 2764 | 2764 | 2764 | 2764 | 3848 |
| `curve16own` | 4916 | 4916 | 4916 | 4916 | 4916 | 4928 |
| `curve16panel` | 5020 | 5020 | 5020 | 5020 | 5020 | 5024 |
| `dashboard2x2own` | 4972 | 4948 | 4972 | 4940 | 4972 | 5188 |
| `dashboard2x2panel` | 5060 | 5044 | 5060 | 5036 | 5060 | 5268 |
| `griddashed` | 5720 | 5720 | 5720 | 5720 | 5720 | 5720 |

The two `inplace` rows start at the draw call. Filling the data and building
the chart before it peak at 19524 B (bars) and 19908 B (lines) under all
five backends, and at 19532 B and 19900 B with 1.88.0.

On 1.101.0, 30 of the 35 scenarios give the same peak under all five backends.
The other 5 are the gauge and dashboard ones: `gauge`, `dashboard2x2`,
`gaugezones8`, `dashboard2x2own`, `dashboard2x2panel`. In those rows
`integer-math` and `libm-math` match `floating-point`, `fixed-point` needs 16
to 24 B less and `cordic-math` 24 to 32 B less.

Rust 1.88.0 (`floating-point`) differs from 1.101.0 by more than 60 B on
`dashboard2x2` (+2480 B), `line32` (+1092 B), `line32panel` (+1084 B),
`compactbuilder8` (+888 B), `scattertickgrid` (+752 B), `gauge` (+504 B),
`linetickgrid` (+360 B), `linedatagrid` (+360 B), `legendaxesgrid` (+304 B),
`dashboard2x2own` (+216 B), `dashboard2x2panel` (+208 B), `gaugezones8` (+184
B) and `stackedbarinplace` (-124 B); the other rows are within 56 B.

Frame hashes and lit pixels (hash / lit) agree on all five backends except for
the 5 scenarios below, and 1.88.0 matches the `floating-point` frames in
every scenario:

| Scenario | floating-point | fixed-point | integer-math | cordic-math | libm-math |
|---|---|---|---|---|---|
| `gauge` | `b08b2c61` / 677 | `37969f45` / 657 | `b85952d8` / 674 | `b9a54fdd` / 667 | `b85952d8` / 674 |
| `dashboard2x2` | `918a1b9a` / 1100 | `918a1b9a` / 1100 | `918a1b9a` / 1100 | `5a2a927a` / 1094 | `918a1b9a` / 1100 |
| `gaugezones8` | `1fce5d29` / 338 | `5f6086be` / 336 | `81f073a1` / 336 | `d40f3d50` / 334 | `81f073a1` / 336 |
| `dashboard2x2own` | `918a1b9a` / 1100 | `918a1b9a` / 1100 | `918a1b9a` / 1100 | `5a2a927a` / 1094 | `918a1b9a` / 1100 |
| `dashboard2x2panel` | `918a1b9a` / 1100 | `918a1b9a` / 1100 | `918a1b9a` / 1100 | `5a2a927a` / 1094 | `918a1b9a` / 1100 |

### Draw calls (host, `chart_draw_call_counts`, 320x240 Rgb565 unless noted)

`iter` = calls / pixels through `draw_iter`; `fill` = `fill_solid` calls /
pixels filled. Every `single_px_calls` count is 0. The "after" columns of
every row are the output of `cargo test --all-features --test
chart_draw_call_counts -- --nocapture` at 1a4dab5 (15 tests pass). Three rows
changed since the edition measured at 6531b89: stacked bars (51525 -> 51300
filled pixels), stacked lines (1937 -> 1160 calls, 1922 / 58038 -> 1145 /
58884 filled) and curve (171 -> 165 `draw_iter` pixels); the changes were not
bisected. The legend row and the two line + axes + grid rows are newer:
9f964bd draws their labels as fills (see "Text"), and their "after" columns
come from the same command at 174ca99. The three-stage history of the gauge
rows (0.4.0, the span change, gauge-raw-merge) is in the Gauge bullet below.
The two line + axes + grid rows were re-run with `--all-features` at 7ed242d
after the dashed-grid fill and were unchanged there (47 `draw_iter` calls /
904 pixels, and 60 / 1078, before 9f964bd), because their fixtures draw solid
grid lines. The dashed, dotted and dash-dot grid fixtures are pinned by
`tests/grid_dashed_draw_calls.rs`, which after 7ed242d requires 0 `draw_iter`
calls on every axis-aligned grid (e.g. a dashed horizontal+vertical pair at
width 1 went from 60 `draw_iter` calls / 516 pixels to 0, with 60 `fill_solid`
/ 510 pixels).

| Chart | calls before | calls after | draw_iter px before | draw_iter px after | fill after |
|---|---:|---:|---:|---:|---|
| gauge, default r100 | 133 | 188 | 6292 | 0 | 177 / 2806, contiguous 11 / 131 |
| gauge, 3 threshold zones r100 | 193 | 188 | 9352 | 0 | 177 / 2811, contiguous 11 / 126 |
| scatter, 32 circles | 160 | 160 | 0 | 0 | 160 / 672 (measured only) |
| stacked bars 3x6 | 18 | 18 | 0 | 0 | 18 / 51300 (pinned per backend) |
| stacked lines 3x6 | 1160 | 1160 | 1823 | 1823 | 1145 / 58884, iter 15 calls (pinned per backend) |
| curve, 8 points, 128x64 BinaryColor | 56 | 56 | 165 | 165 | 0 (measured only; 56 `draw_iter` calls) |
| heatmap 8x4 | 32 | 32 | 0 | 0 | 32 / 76800 |
| box plot, 5 categories | 30 | 30 | 0 | 0 | 30 / 9984 |
| error bars, 8 points | 24 | 24 | 0 | 0 | 24 / 491 |
| line + axes + grid (no legend) | 72 | 160 | 6217 | 696 | 129 / 5494, iter 31 calls |
| line + axes + grid + legend | 88 | 223 | 6391 | 696 | 192 / 6077, iter 31 calls |
| legend, 3 entries (standard) | 16 | 63 | 174 | 0 | 63 / 583 |
| dashboard 2x2 (host fixture: gauge r40, heatmap, error bars, bar) | 243 | 196 | 0 | 0 | 189 / 26159, contiguous 7 / 76 |

Sources of the "before" figures:

- **Gauge.** The 133 / 193 calls and 6292 / 9352 `draw_iter` pixels are the
  Line-segment arcs of 0.4.0 (commit 83278e8), measured with this target and
  these gauges in a worktree of that commit (the numbers are hard-coded in
  `gauge_arcs_zones_draw_calls`, which prints them before and after). Three
  steps followed. b1b188a drew arcs and zones as height-1 `fill_solid` row
  spans of a ring; the needle still went through `draw_iter`: 232 / 229
  calls, 172 `draw_iter` pixels (404 / 401 window set-ups). 56feee8 draws
  the needle through the private span accumulator `SpanTarget`: 330 / 327
  calls, 0 `draw_iter` pixels — but the ring spans changed the frame (718
  lit pixels against 0.4.0's 677). 86c6b59 (gauge-exact-arcs) draws the
  arcs and zones as the thick `Line` segments of 0.4.0 again, rasterised
  per band into a row cache and written as runs: the gauge's pixels are now
  identical to 0.4.0, pinned in 967579d before the change
  (`tests/gauge_render_baseline.rs`) and checked by
  `tests/gauge_arc_identity.rs` against a copy of the 0.4.0 drawing on 189
  fixtures. cbe359b (gauge-raw-merge) then cuts the raw calls with the same
  pixels: the needle's strokes (all one colour) are rasterised by
  embedded-graphics' thick-line iterator into a 12-row by 32-column bit
  mask (48 B) per band and its row runs are written as merged `fill_solid`
  rectangles (needles longer than 384 px in either direction keep the
  `SpanTarget` path); the filled hub's scanlines become one overlapping
  rectangle per row width; and the band cache keeps the groups that reach a
  band's last row and grows them into the next band where its rows repeat
  them. The three stages, floating-point, 320x240 r100 (the test prints raw
  calls, `draw_iter` pixels and transactions against the 0.4.0 baselines):

  | Stage | default: calls | default: `draw_iter` px | default: transactions | 3 zones: calls | 3 zones: `draw_iter` px | 3 zones: transactions |
  |---|---:|---:|---:|---:|---:|---:|
  | 0.4.0 (83278e8) | 133 | 6292 | 6425 | 193 | 9352 | 9545 |
  | after the span change (86c6b59) | 261 | 0 | 261 | 261 | 0 | 261 |
  | after gauge-raw-merge (cbe359b) | 188 | 0 | 188 | 188 | 0 | 188 |

  Transactions — raw calls plus `draw_iter` pixels — are the unit
  acceptance check c4 watches, and the right one for a panel without a
  frame buffer whose driver opens a window for each `draw_iter` pixel:
  every call, and every `draw_iter` pixel, is then one window set-up.
  With a driver that joins pixels, such as `mipidsi`, the figure is an
  upper bound. That per-pixel cost is what made the pie chart slow on
  the boards (hardware/README.md and ROADMAP v0.5.0: the pie's frame was
  dominated by per-pixel draws and `atan2`, 11.1 M cycles for the
  radius-28 scenario). Raw calls alone misread this: one 0.4.0
  `draw_iter` call carried a whole arc segment (the 6120-pixel baseline
  delivered about 51 pixels per call on average, up to
  about 65 on the full-circle fixture), so 0.4.0's 133 calls were already
  6425 transactions.

  Raw calls cannot go below 164 for the default gauge without per-pixel
  `draw_iter` (the gauge-span-merge bound: a gauge has more rows than 0.4.0
  had segments and a row takes at least one run; reproducing the final
  pixels as axis-aligned rectangles alone would take at least about 124 to
  129 calls for the default fixture, the rectangle lower bounds of
  gauge-c4-measure). The remaining 188 sit 55 above 0.4.0's 133 and 5
  below the 3-zone 0.4.0 count of 193. Per element at cbe359b: 144 calls
  for the arcs and zones, 41 for the needle, 3 for the hub (against 150 /
  101 / 10 at the span-change stage). What fell is the bus cost:
  transactions by a factor of about 34 (6425 -> 188 for the default gauge,
  9545 -> 188 with 3 zones). The `fill_solid` pixel counts in the table
  above are rectangle areas, which rise where the merged rectangles
  overlap; the band cache's write-combining still fills only 2629 pixels
  for the 6120 the 0.4.0 baseline delivered, because a later zone over an
  earlier one keeps only its last colour per pixel.

  Arcs and zones alone (`gauge_arcs_zones_draw_calls`, the arc and zone
  colours counted apart from the needle's and hub's black), 0.4.0 ->
  cbe359b, raw calls / `draw_iter` pixels / transactions: semicircle with
  the default zones 120 / 6120 / 6240 -> 144 / 0 / 144 (133 `fill_solid` /
  2498 px and 11 `fill_contiguous` / 131 px); semicircle with 3 more zones
  180 / 9180 / 9360 -> 144 / 0 / 144 (133 / 2503 and 11 / 126);
  three-quarter 150 / 8928 / 9078 -> 219 / 0 / 219; full circle 180 /
  11772 / 11952 -> 275 / 0 / 275. The needle and hub add 44 / 44 / 60 / 56
  raw calls and no `draw_iter` pixels in those four cases. Raw calls fall
  only where zones lie over each other (180 -> 144 with 3 more zones);
  elsewhere they rise, because a row of an arc takes at least one run.
  Raw calls per colour (`fill_solid` + `fill_contiguous`; grey is the
  background arc, the other colours are the zones drawn over it):

  | Fixture | grey (background) | green | yellow | red | total |
  |---|---:|---:|---:|---:|---:|
  | semicircle, default zones | 0 | 44 + 4 = 48 | 46 + 2 = 48 | 43 + 5 = 48 | 144 |
  | semicircle, 3 more zones | 0 | 63 + 3 = 66 | 27 + 3 = 30 | 43 + 5 = 48 | 144 |
  | three-quarter, default zones | 7 + 45 = 52 | 22 + 15 = 37 | 45 + 43 = 88 | 30 + 12 = 42 | 219 |
  | full circle, default zones | 1 + 20 = 21 | 60 + 1 = 61 | 103 + 26 = 129 | 60 + 4 = 64 | 275 |

  In the semicircle fixtures the zones cover the whole background arc, so no
  grey call reaches the display. The split is printed by the test; only its
  sum is checked.
  `gauge_arcs_zones_draw_calls` bounds transactions rather than calls: it
  requires transactions at most a thirtieth of the measured 0.4.0 baseline
  (`after * 30 <= before`) — a bound lower than the baseline itself (208
  against 6240 for the default fixture) — and raw calls at most today's
  values (144, 144, 219 and 275); every case passes with room to spare
  (144, 144, 219 and 275 transactions against bounds of 208, 312, 302 and
  398). `check_gauge` bounds the whole gauge at transactions at most a
  tenth of the baseline (642 against 6425, 954 against 9545) and raw calls
  at most 190 (188 measured). The cost moved to CPU and stack (the
  per-chart note below). The gauge panel in the dashboard (radius 40,
  3 zones) draws as 134 calls alone now (127 `fill_solid` / 1208 px and
  7 `fill_contiguous` / 76 px), against 191 at the span-change stage and
  181 `fill_solid` with the ring spans.
- **Error bars.** 24 calls / 491 filled pixels before and after e052dd3.
  The gain is that reversed lines with an even `line_width` used to fall
  back to the styled `Line` (per-pixel `draw_iter`) and are now one
  rectangle; width 0 still draws nothing. The calls before 21148e8 (styled
  Lines for every whisker) were not measured.
- **Heatmap.** 52aa059 resolves the value range once per draw instead of per
  cell. The counts do not change (32 `fill_solid`, 0 `draw_iter`); the gain
  is the 40 B of stack. Pixels are pinned by
  `tests/heatmap_render_baseline.rs`.
- **Box plot.** `fix-boxplot` found it needs no work: whiskers and caps
  already go through `fill_solid` (30 calls, 9984 px, 0 `draw_iter`).
- **Legend.** `audit-legend` found no outlier. Its earlier fixture gave 16
  calls, 191 `draw_iter` pixels and 2 `fill_solid`; the figures above are the
  test's own fixture (16 calls and 174 `draw_iter` pixels before 9f964bd,
  which made the label text fills). Legends of 9 to 16 entries used to fail to
  render; that fix changed no pixels of legends of 8 entries or fewer.
- **Dashboard.** `tests/chart_draw_call_counts.rs` pins that a 2x2 dashboard
  draws exactly the sum of its panels alone (196 calls: 189 `fill_solid` /
  26159 px and 7 `fill_contiguous` / 76 px at f98d579; 243 calls before the
  gauge changes) and
  that a panel adds no draw call (the 1x2 line + bar dashboard adds none:
  29 calls, 23 of them `draw_iter` from the line chart, 6 `fill_solid`). The
  only dashboard change is 70b40c9 (viewports are built without a
  temporary position list, a stack-temporary fix; draw calls are not
  affected). Dashboard panels are not a draw-call outlier.

#### Bordered heatmap and circle legend symbols

`fill_solid` calls, before -> after. These are host counts; nothing was
measured on a board. The "before" figures are from the commit messages; the
"after" figures were re-run with
`cargo test --all-features --test NAME -- --nocapture`.

| Fixture | calls | commit, test |
|---|---:|---|
| heatmap 8x6, gap 0, border 1, 3 or 19 px | 240 -> 64 | bf18db6, `heatmap_border_draw_calls` |
| heatmap 8x6, gap 0, border 20 or 40 px (covers the cell) | 144 -> 48 | the same |
| heatmap 8x6, gap 2, border 1 or 3 px | 240 -> 240 | the same |
| heatmap 8x6, gap 2, border 19, 20 or 40 px (covers the cell) | 144 -> 48 | the same |
| heatmap 8x6, gap 0, one NaN, border 1, 3 or 19 px | 235 -> 235 | the same |
| heatmap 8x6, gap 0, one NaN, border 20 or 40 px | 141 -> 47 | the same |
| legend circle, filled (custom symbol or line marker), 12 px | 12 -> 7 | be283bf, `legend_circle_draw_calls` |
| legend circle, filled (custom symbol or line marker), 20 px | 20 -> 11 | the same |
| legend circle, outlined line marker, 12 px | 22 -> 12 | the same |
| legend circle, outlined line marker, 20 px | 38 -> 24 | the same |

The heatmap fixture is a 320x240 Rgb565 viewport without margins or
background. The legend fixture is a one-entry `DefaultLegend` without
background or border in a 100x40 viewport; only calls in the circle's colour
are counted.

#### Per-backend draw-call and baseline pin tests

The draw-call table above is measured under one backend. The files below
pin the same charts under every math backend (each picks the active backend
by the crate's precedence `floating-point` > `libm-math` > `fixed-point` >
`cordic-math` > `integer-math`, so `--all-features` checks the
floating-point table and each single-backend build checks its own):

- `tests/gauge_backends_draw_calls.rs` — 12 gauge fixtures at two radii,
  with and without threshold zones and a background fill: nothing may reach
  `draw_iter` (arcs, zones and needle all go through `fill_solid` and
  `fill_contiguous` runs), every fill call must cover more than three
  pixels on average, and the per-call/per-pixel counts are pinned per
  backend, so no backend can quietly fall back to per-pixel drawing. The
  tables differ per backend: the `integer-math` one equals the `libm-math`
  one (its arc offsets use the same f32 sine and cosine), while
  `floating-point`, `fixed-point` and `cordic-math` round the arc end
  points differently (e.g. `semi_min_r40`: 195 calls / 1249 px under
  `floating-point`, 196 / 1248 under `libm-math` and `integer-math`, 180 /
  1239 under `fixed-point`, 185 / 1238 under `cordic-math`); without a math
  backend the arcs are the exact ring in `fill_solid` row spans (138 /
  1214).
- `tests/heatmap_backends_draw_calls.rs` — upper bounds equal to the
  measured counts (0 `draw_iter` px; at most 32 and 192 `fill_solid` calls
  for the 8x4 and 16x12 renders); not backend-gated, so the same bounds
  must hold under every backend.
- `tests/scatter_backends_draw_calls.rs` — circles `[0, 0, 80, 0]` and
  squares `[0, 0, 16, 0]` (`draw_iter` calls / px, `fill_solid` calls,
  `fill_contiguous` calls); identical under every backend.
- `tests/boxplot_errorbar_backends_draw_calls.rs` — box plot at most
  `(0, 30, 0)` and error bars at most `(0, 24, 0)` on the same columns,
  with error bars required to keep 0 `draw_iter` px; the same bounds under
  every backend.
- `tests/curve_backends_draw_calls.rs` — cubic spline: 56 `draw_iter`
  calls / 172 px; Catmull-Rom: 56 / 319 px; identical on all five backends.
- `tests/stacked_bar_backends_draw_calls.rs` — 18 `fill_solid` calls /
  51300 px, 0 `draw_iter`; identical on all five backends (fixed-point and
  CORDIC rounding may move a segment edge but must not push segments onto
  the per-pixel path).
- `tests/stacked_line_backends_draw_calls.rs` — 15 `draw_iter` calls /
  1823 px and 1145 `fill_solid` / 58884 px; identical on all five backends
  (the stacked path rounds to integer pixels and does not go through the
  backend trig).
- `tests/dashboard_backends_render_baseline.rs` — pixel baseline (FNV-1a
  over x, y and colour, plus the lit-pixel count) of a 128x96 dashboard
  with line and gauge panels, re-pinned by gauge-exact-arcs: all five
  backends are 11844 lit px, and each pins its own hash — `floating-point`
  `0x53477ece1800319c`, `fixed-point` `0xdf9374f9138f7292`, `cordic-math`
  `0x2867e0683eaa19ff` — with `integer-math` sharing the `libm-math` one
  (`0xf0c4955a6e2ce1f9`).

Where the counts are identical across backends, one table serves all five;
where a backend rounds geometry differently (the gauge under every
non-`floating-point` backend, the dashboard pixels), each backend pins its
own values, so a per-pixel fallback cannot hide in any of them.

### Per-chart notes

- **Gauge.** The arcs and zones are the thick `Line` segments of 0.4.0
  again, pixel for pixel identical to 0.4.0: the floating-point frames hash
  to the values pinned in 967579d before the change,
  `tests/gauge_arc_identity.rs` checks the chart against a copy of the 0.4.0
  drawing on 189 fixtures, and the QEMU gauge scenario's 128x64 frame is
  `b08b2c61` with 677 lit pixels, the 0.4.0 frame again (the ring-span
  stage was `d1096b08`, 718). After the fix there is no `draw_iter` pixel
  left on a target with `fill_solid`: the arcs and zones are 144 fill calls
  / 0 pixels, the needle 41 and the hub 3 calls / 0 pixels (188 raw calls
  for the whole gauge, and 188 transactions: transactions are raw calls
  because no `draw_iter` pixel is left). The cost is CPU and stack: each
  segment is rasterised once per band of 12 rows it touches into a row
  cache of up to four runs per row (plus the carry state of the groups a
  later band repeats, cbe359b), an arc end point's sine and cosine are
  computed about 4.3 times as often as in 0.4.0, and the needle's strokes
  are rasterised into their per-band mask about twice per band; the QEMU gauge scenario peaks at 2092 B on
  `floating-point` at 016a373 (2044 B at 9934828), against 1620 B for the 0.4.0 Line-segment drawing,
  2044 B for the ring-span stage, 2260 B at gauge-exact-arcs and 2268 B
  before fa774ab. fa774ab inlines the arc-stroke walk into the band loop and
  makes the mask-to-cache copy, the segment check, the background fill and
  the needle's span fallback separate calls (`fixed-point` and `cordic-math`:
  2292 -> 2084 B). The 2092 B peak path on `floating-point` (f98d579) was 1080 B `draw_gauge`
  (scenario function, with the chart inlined; it holds the builder and chart
  copies) -> 48 B `GaugeChart::draw` -> 472 B `draw_arc_segments` (456 B
  under `fixed-point`, 440 B under `cordic-math`) -> 208 B `segment_mask` -> 192 B
  `ThickPoints::new` -> 92 B `next_parallel`, 2092 B in all. Other gauge
  frames at f98d579 (`--frames 90`): 464 B `draw_arcs_ring` (the fallback),
  312 B `draw_needle_strokes` (the needle's per-band mask raster), 232 B
  `draw_needle_spans`, 208 B `BandCache::new`, 176 B `draw_center_hub`,
  152 B `BandCache::set`, 136 B `BandCache::write_carried`, 120 B
  `BandCache::flush_band`, 120 B `draw_needle`, 112 B `fill_row_part` (used
  by the fallback) and 80 B `mask_to_cache`. The added state of the span
  paths is the needle's per-band 48-byte mask and run accumulator, the hub's
  stair state, and the arc's band cache; the `SpanTarget` (target reference,
  clip rectangle, one pending run) remains for needles longer than 384 px.
  The needle mask, hub stairs and arc-row merging of cbe359b cost 3.5–7 %
  more host CPU per gauge frame than without them (e.g. default r100 111.7 -> 118.0 µs,
  ratio 1.056; host-only on one shared node with an uncommitted harness, not
  representative of a device).
  Gauges 0.4.0 could not draw (a radius above 16384, a stroke width times
  segment length above 23170, angles beyond 100 turns, more than 1020
  segments, a centre near the i32 limits) and builds without a math backend
  fall back to the exact ring in `fill_solid` row spans (`draw_arcs_ring`);
  a drawing band wider than 8192 columns takes the same path. Under `integer-math` the
  gauge used to compute needle ends in the wrong scale and panic; that is
  fixed (0c09897, CHANGELOG), and the pinned gauge frames match
  `libm-math` pixel for pixel.
- **Scatter.** Measured only by this plan. 160 `fill_solid` calls for 32
  circles, no `draw_iter`. Its stack outlier was the 9216-byte collision
  buffer; c34eb98 (another plan) shrank it to 4096 B and the
  `draw_with_collisions` frame went from 10424 B to 6320 B. At 016a373 it is
  4296 B, of which 4 KiB is the buffer.
- **Stacked bars.** Measured only. 18 `fill_solid` calls / 51300 px, no
  per-pixel work (pinned per backend by
  `tests/stacked_bar_backends_draw_calls.rs`). The stack figure is
  dominated by the 17 KiB data the scenario holds.
- **Stacked lines.** Measured only. 1160 calls: 1145 `fill_solid` (area fills
  per row) and 15 `draw_iter` calls with 1823 pixels (the lines); pinned per
  backend by `tests/stacked_line_backends_draw_calls.rs`, identical on all
  five backends.
- **Curve.** 56 `draw_iter` calls for 165 pixels at 128x64
  (the curve is drawn through `draw_iter`). e846b98 sized the interpolated
  series to the curve (6212 -> 5260 B for `curve16`); the largest library
  frame on that path is now `curve::draw_sized::<128>`, 1176 B (2200 B for
  `draw_sized::<256>`, used above 128 interpolated points).
- **Heatmap, box plot.** One `fill_solid` per rectangle, and per heatmap
  cell without a cell border; no per-pixel path. A bordered cell took five
  fills, or three if the border covered it. Since bf18db6 a covering border
  is one fill, and a grid with gap 0 and every cell drawn is one fill per
  cell plus the border lines (64 calls for 8x6; this also needs every cell
  to fit `i32` and a grid no longer than `i32::MAX`). Otherwise a bordered
  cell still takes five. Where the merged lines cross, pixels are written
  twice in the border colour, which a `MockDisplay` rejects unless overdraw
  is allowed.
- **Legend symbols.** Since be283bf circle symbols and circle line markers
  are filled as merged rectangles, about half the calls, with unchanged
  pixels (table above).
- **Legend value size.** 297ccf2 stores the private labels of
  `StandardLegendEntry` and `CustomLegendEntry` with a `u8` length, with no
  public signature changed. `size_of` on `thumbv8m.main-none-eabi`, rustc
  1.101.0, before -> after (from its commit message):

  | Type | `BinaryColor` | `Rgb565` | `Rgb888` |
  |---|---:|---:|---:|
  | `StandardLegend` | 1516 -> 1452 | 1524 -> 1460 | 1668 -> 1604 |
  | `StandardLegendEntry` | 88 -> 84 | 88 -> 84 | 96 -> 92 |
  | `CustomLegend` | 1040 -> 992 | 1048 -> 1000 | 1160 -> 1112 |
  | `CustomLegendEntry` | 76 -> 72 | 76 -> 72 | 84 -> 80 |

  The stack peaks it moved are under "Current stack peaks and causes".
- **Line + axes + grid.** Was the per-pixel hot spot: 72 calls and 6217
  `draw_iter` pixels, with no `fill_*` call at all. After a98bfe1 (axis lines
  and ticks as fills) and 67e36b0 (solid grid lines as fills) the same draw
  was 72 calls, 25 of them `fill_solid` (5313 px), and 904 `draw_iter` pixels
  in 47 calls; with the legend 88 calls and 1078 pixels. Both commits pin
  pixel-identical output (CHANGELOG). The 1078 `draw_iter` pixels left with
  the legend split into 696 for the line, 208 for the axis labels and 174 for
  the legend text (174 is also what the legend alone delivers), from the
  read-only `axes-legend-breakdown` audit; without the legend, 696 + 208 =
  904. Since 9f964bd the labels and legend text are fills too, and only the
  line's 696 pixels are left (see "Text"). `GridBuilder::dashed()` now draws
  dashed grid lines (4793f71, CHANGELOG); it used to leave the output
  identical to a solid grid. Its axis-aligned dashes and the dash-dot segments
  went through per-pixel `draw_iter` until 7ed242d (CHANGELOG), which draws
  each as one `fill_solid` of the axis-line rectangle covering exactly the
  pixels the styled `Line` covered; diagonal segments and width 0 keep the
  `Line` path, and dots were already fills. The pixels are identical — the
  pinned hashes of `tests/grid_dashed_draw_calls.rs` are unchanged on every
  math backend — and no axis-aligned grid fixture uses `draw_iter` any more
  (dashed h+v width 1: 60 calls / 516 pixels -> 0, with 60 `fill_solid` / 510
  pixels; under `integer-math` the dashed and dash-dot fixtures fell from
  24-57 `draw_iter` calls to 0). Solid and dotted grids render as before, and
  the fill left the solid-grid fixtures of the table above unchanged (then 47
  and 60 `draw_iter` calls, 904 and 1078 pixels).
- **Patterned grid line instructions.** 369eb8a steps horizontal and vertical
  dashed, dotted and dash-dot lines in integers instead of `f32`, with the
  same pictures and draw calls. Instructions for 8 lines of width 1,
  `thumbv6m` release code on QEMU `mps2-an385`, counted with SysTick in steps
  of 40, `floating-point` (the other backends differ by at most 40), before ->
  after (from its commit message; emulator counts, not times):

  | Line style | horizontal 140 px | horizontal 280 px |
  |---|---:|---:|
  | solid | 22,240 -> 22,200 | 41,280 -> 41,240 |
  | dashed | 181,560 -> 56,280 | 342,240 -> 109,320 |
  | dotted | 195,640 -> 83,480 | 363,280 -> 160,400 |
  | dash-dot | 211,240 -> 70,640 | 395,680 -> 135,320 |

  Vertical and clipped lines need 31 to 44 % of the old count. Sloping lines,
  which only a direct call of `GridRenderer` can draw, change by -0.4 to
  +6.5 %. All 22 stack rows are unchanged.

### Dashboard panels with and without `PanelTarget`

`dashboard::PanelTarget` wraps the display and writes each run of same-colour
`draw_iter` pixels, left to right along a row or top to bottom along a column,
with one `fill_solid`. It helps on displays where each `draw_iter` pixel costs
an address window. The image does not change. The transaction figures below
are upper bounds: `mipidsi` already joins most of these runs itself (see "Bus
traffic through mipidsi").

The gain is in **transactions** (calls plus `draw_iter`
pixels), not in method calls, which often rise. Through `PanelTarget` no
`draw_iter` call reaches the display in any case below, so its figure is also
its number of `fill_solid` calls. All figures are host counts at 1a4dab5,
`--all-features`, on a 320x240 Rgb565 2x2 dashboard.

Line chart, upper left panel (`chart_draw_call_counts`,
`dashboard_line_panels_draw_calls`; the flat data is six equal points):

| Case | direct: calls | direct: `draw_iter` px | direct: transactions | `PanelTarget`: transactions |
|---|---:|---:|---:|---:|
| flat line, width 1 | 5 | 140 | 145 | 5 |
| flat line, width 2 | 5 | 280 | 285 | 10 |
| flat line, width 3 | 5 | 420 | 425 | 15 |
| flat data, area fill | 141 | 6668 | 6809 | 141 |
| varying data (24 points), area fill | 159 | 8260 | 8419 | 361 |

Curve, scatter and stacked lines, lower right panel
(`cargo test --all-features --test dashboard_panel_target_charts -- --nocapture
--test-threads=1`). Each cell is transactions, direct -> `PanelTarget`; the two
columns are line width 1 and 2, except for Cross markers, where they are point
size 6 and 12:

| Case | width 1 / size 6 | width 2 / size 12 |
|---|---:|---:|
| curve (spline, area fill), flat | 6863 -> 168 | 7030 -> 200 |
| curve, step | 6316 -> 226 | 6650 -> 353 |
| curve, vertical | 130 -> 112 | 241 -> 208 |
| scatter Cross markers, flat | 150 -> 20 | 270 -> 20 |
| scatter Cross markers, step | 180 -> 24 | 324 -> 24 |
| scatter Cross markers, vertical | 90 -> 12 | 162 -> 12 |
| scatter solid connections, flat | 173 -> 34 | 312 -> 38 |
| scatter solid connections, step | 340 -> 136 | 639 -> 235 |
| scatter solid connections, vertical | 117 -> 115 | 214 -> 211 |
| scatter dashed connections, flat | 120 -> 46 | 206 -> 62 |
| scatter dashed connections, step | 223 -> 114 | 405 -> 191 |
| scatter dashed connections, vertical | 81 -> 79 | 142 -> 139 |
| scatter dotted connections, flat | 104 -> 66 | 174 -> 102 |
| scatter dotted connections, step | 193 -> 137 | 345 -> 237 |
| scatter dotted connections, vertical | 68 -> 66 | 116 -> 114 |
| stacked lines, flat | 775 -> 495 | 1055 -> 505 |
| stacked lines, step | 721 -> 495 | 1042 -> 598 |
| stacked lines, vertical | 18025 -> 17245 | 18901 -> 17849 |

A linear curve gives the same figures as the spline, except one transaction
more when drawn direct in the vertical case.

What does not gain:

- Strokes drawn bottom to top or right to left do not merge, hence the small
  gain in the vertical curve and connection cases.
- Sloped segments take one fill per short run, and 45 degree segments one per
  pixel. So do the two diagonals of an X marker.
- Text drawn with embedded-graphics' `Text`, such as the pie title, stays
  mostly per pixel: its dots merge only where they follow each other along a
  row or column. Axis and legend labels are fills since 9f964bd and do not
  need the wrapper (see "Text").
- Stacked lines with many points are dominated by the chart's own per-row
  area fills (the vertical case has 256 points).

Bar, stacked bars, pie, gauge, heatmap, box plot, error bars, legend, axes and
grid sent no non-text pixels through `draw_iter` in a panel (the
`panel-draw-iter-audit` of this plan).

#### What the wrapper costs

**CPU time (host figures; they say nothing about a device).** Microseconds per
draw, median of 7 interleaved rounds, at b47a98d (`da28336` on its branch),
default bench profile, a 156x116 panel on 320x240 Rgb565. The benchmark is not
committed, and its report records no rustc version (the measurement machines'
stable is 1.101.0).

| Case | counting target: direct | wrapped | RAM frame buffer: direct | wrapped |
|---|---:|---:|---:|---:|
| flat line | 0.696 | 1.052 | 0.799 | 1.072 |
| 45 degree line | 0.386 | 0.721 | 0.440 | 1.643 |
| area-filled line | 30.72 | 51.09 | 33.99 | 63.69 |
| scatter | 1.038 | 1.107 | 2.788 | 2.827 |
| gauge | 62.36 | 63.36 | 63.83 | 65.50 |

**Stack.** Peak bytes at b98f854, rustc 1.101.0, `floating-point` (QEMU,
`mps2-an505`; uncommitted harness), the top-left 63x31 panel of a 2x2
`SimpleDashboard` on a 128x64 one-bit frame buffer. Wrapped includes
`finish()`; the frames are the same as direct.

| Chart | no own `fill_solid`: direct | wrapped | own `fill_solid`: direct | wrapped |
|---|---:|---:|---:|---:|
| plain line, 32 points | 3684 | 3716 | 3676 | 3720 |
| line with area fill, 32 points | 3940 | 3972 | 3932 | 3976 |
| curve, 16 points | 5092 | 5116 | 5092 | 5192 |
| scatter, solid connections, 32 points | 3852 | 3900 | 3852 | 3900 |
| stacked line 3x16, from the draw call | 18184 | 18264 | 18224 | 18304 |
| gauge, radius 12 | 1500 | 1556 | 1500 | 1556 |

The wrapper adds 24 to 100 B. The five backends give the same area-fill row;
on rustc 1.88.0 it reads 3992 -> 4032 B (4000 -> 4032 B with an own fill).

**`.text`.** A plain 32-point line chart at b98f854, rustc 1.101.0, `opt-level`
s, LTO, `codegen-units = 1`, `floating-point`; bytes added by the wrapper:

| Target | no own `fill_solid` | own `fill_solid` |
|---|---:|---:|
| `thumbv6m-none-eabi` | +548 | +540 |
| `thumbv7em-none-eabihf` | +464 | +472 |

The stack and `.text` figures predate b47a98d, which made the wrapper faster.
Its commit message gives the further cost: 0 to 80 B more stack for a line
chart through the wrapper, and 124 to 540 B more `.text` with LTO on
`thumbv6m` (an area-filled line).

**When it does not pay:**

- The display is backed by a frame buffer in RAM: there is no bus
  transaction to save, only CPU time to lose.
- The chart already sends solid fills (gauge, scatter circles, bars, heatmap).
- The line runs near 45 degrees and has hardly any runs to join.
- The driver already joins the pixels of a `draw_iter` call; see
  [DISPLAYS.md](DISPLAYS.md) and measure your chart.

### Bus traffic through mipidsi

Measured at `ff19605` on the host: `mipidsi` 0.10.0 (default `batch` feature)
driving a simulated ST7789 bus, `floating-point`, rustc 1.101.0, 240x240
`Rgb565` (the curve: 128x64), with an uncommitted harness. Nothing here comes
from a board. One window costs 11 bytes, and each pixel 2 bytes. `mipidsi`
joins the pixels of one `draw_iter` call that follow each other left to right
into rows of up to 50, and equal rows below each other into blocks of up to
100 pixels. It does not join right to left or bottom to top, or across calls.

"Transactions" is this document's count (calls plus `draw_iter` pixels) for
the same drawing. The sizes differ from the tables above, so some counts do
too. The legend and line + axes + grid rows predate 9f964bd, which draws
their labels as fills (see "Text").

| Drawing | transactions | windows | bytes | pixels sent |
|---|---:|---:|---:|---:|
| gauge semicircle, 3 zones, r100 | 188 | 188 | 7942 | 2937 |
| gauge full circle, default zones | 331 | 331 | 14819 | 5589 |
| scatter, 32 circles | 160 | 160 | 3104 | 672 |
| stacked bars 3x6 | 18 | 18 | 73158 | 36480 |
| stacked lines 3x6 | 2501 | 1590 | 107068 | 44789 |
| curve, 8 points | 221 | 128 | 1738 | 165 |
| heatmap 8x4 | 32 | 32 | 115552 | 57600 |
| heatmap 8x4, 1 px border (before bf18db6) | 160 | 160 | 116960 | 57600 |
| box plot, 5 categories | 30 | 30 | 14958 | 7314 |
| error bars, 8 points | 24 | 24 | 1246 | 491 |
| legend, 3 entries (before be283bf) | 190 | 98 | 2228 | 575 |
| line + axes + grid | 962 | 607 | 16537 | 4930 |
| line + axes + grid + legend (before be283bf) | 1152 | 705 | 18765 | 5505 |
| dashboard 2x2 | 196 | 196 | 40642 | 19243 |
| line panel, flat, width 1, area fill | 4809 | 101 | 10527 | 4708 |
| line panel, varying, width 2 | 621 | 414 | 5750 | 598 |

The semicircle gauge of 0.4.0 (measured on a copy of `83278e8`), through the
same driver, took 4100 windows and 57844 bytes with default zones (6102 and
85986 with 3 zones), against 188 and 7942 now.

`PanelTarget` still saves windows with this driver where a run continues into
another `draw_iter` call, or is longer than a row or block `mipidsi` builds.
In a 116x116 panel:

- at width 2 only, among the flat, varying and 45 degree cases: varying line
  2 to 3 %, 45 degree line 1 to 2 %, varying curve 8 to 10 %, 45 degree curve
  12 to 17 % of the windows (the varying line: 414 -> 400);
- a step line with area fill, also at widths 1, 3 and 4 (196 -> 165 at
  width 1);
- scatter connections, 7 windows at most; scatter cross markers save none.

On a 240x240 flat line it takes 1 window instead of 5, or 221 instead of 445
with area fill. Among the flat, varying and 45 degree line and curve panels,
no width 1 case and no flat case saves anything. None of the 135 chart cases
cost more; a synthetic 10x10 block sent in one
`draw_iter` call did (1 window direct, 10 through `PanelTarget`). Advice for
users is in [DISPLAYS.md](DISPLAYS.md#drawing-cost-on-a-display-bus).

### Pixels written more than once

Measured at `ff19605` by counting writes per pixel on the host, 320x240
`Rgb565`, with an uncommitted probe; nothing was checked on a display. The
ratio is pixels written divided by distinct pixels. Without a background most
charts stay under 1.15; scatter with borders or connections reaches 1.61. A
background adds one write under everything drawn on it.

| Drawing | background | ratio | main repeated write | avoidable pixels |
|---|---|---:|---|---:|
| heatmap 8x4 | yes | 1.92 to 2.00 | background under cells | 70,500 to 76,800 |
| stacked bars | yes | 1.67 | background under bars | 51,300 |
| scatter, 100 bordered markers | no | 1.40 to 1.47 | border over fill | 2,000 to 2,800 |
| gauge, extra zones, not semicircle | no | 1.04 to 1.14 | arc runs written early | up to 530 |
| legend with border, 120x80 | yes | 1.10 | background under border and content | 396 (border part) |
| stacked areas | no | 1.04 | shared columns and outlines | up to 797 |
| error bars | no | 1.03 to 1.06 | caps over whisker ends | 16 to 32 |

The table is the `ff19605` state. Two of its rows have since been fixed: b0fd31b
no longer paints the heatmap background under the cells, and 09fc7ed no longer
paints the legend background under its border. Both leave the picture
unchanged.

#### After the heatmap and legend background fixes

Host counts, 320x240 `Rgb565`, `--all-features`, on the fixtures of
`tests/chart_overdraw.rs` (the legend: 3 entries in a 120x80 viewport, with
background and 1 px border). "Before" is the parent of the fix (b47a98d for the
heatmap, 2a8b642 for the legend). "After" was measured at the fix (b0fd31b,
09fc7ed) and reads the same at f47eb69. Nothing was verified on a display.

| Drawing, with background | pixels written, before -> after | repeated writes, before -> after | `fill_solid` calls, before -> after |
|---|---:|---:|---:|
| heatmap 8x4, gap 0 | 153600 -> 76800 | 76800 -> 0 | 33 -> 32 |
| heatmap 8x4, gap 2 | 147328 -> 76884 | 70528 -> 84 | 33 -> 44 |
| legend, 3 entries, 1 px border | 10571 -> 10175 | 971 -> 575 | 8 -> 8 |

- The heatmap's 84 repeats are where the gap lines cross. b0fd31b's message has
  more sizes; with gaps, margins or missing cells the background can take
  more calls than the one full fill did.
- The legend's 575 repeats are the entries drawn over the background. Since
  9f964bd they are 583 (10183 pixels written), because the rectangles of one
  glyph may overlap; without a background the legend repeats 8 pixels. The
  `fill_solid` calls in the legend row predate that commit. For a
  legend with only background and border (hidden entry), 09fc7ed's message
  gives 9996 -> 9600 pixels.

Peak stack in bytes, `scripts/stack_usage_charts.sh` (QEMU `mps2-an505`, not a
board), `floating-point`, rustc 1.101.0:

| Scenario | before | after | at f47eb69 |
|---|---:|---:|---:|
| `heatmap8x4` (no background), b47a98d -> b0fd31b | 464 | 464 | 480 |
| `legendonly`, 2a8b642 -> 09fc7ed | 3824 | 3832 | 3832 |

The 16 B that `heatmap8x4` gained by f47eb69 came with def4365 (value range
resolved once per draw; its commit message), not with the background fix. No
committed scenario draws a heatmap with a background. b0fd31b's message gives
these, measured with a temporary edit of the scenario: gap 0 592 -> 560 B, gap 1
600 -> 608 B; its Cortex-M0 stack budget scenario stayed at 404 B.

`tests/chart_overdraw.rs` guards the repeated writes of the gauge, heatmap, box
plot, error bar, curve and legend drawings with upper bounds (tightened to the
figures after both fixes in c0664cf). Print its rows with
`cargo test --all-features --test chart_overdraw -- --nocapture`.

The remaining repeats in scatter, stacked and bar charts are measured only.

A larger gauge run cache (`ROW_RUNS` 4 to 6 in `src/chart/gauge_spans.rs`) was
tried and not adopted. Re-measured at f47eb69 with that one temporary edit: for
a three-quarter gauge with three extra zones it cut repeats from 601 to 141,
but the `gauge` stack scenario rose from 2596 to 2708 B (+112 B), and
`dashboard2x2` from 4964 to 5076 B.

### Text

Since 9f964bd, axis and legend labels (FONT_6X10) reach the display only as
`fill_solid` calls: the crate-private `render::glyph_fill` covers the set
pixels of each glyph with rectangles, one call each, clipped to the target.
Layout and pixels are those of embedded-graphics' `Text`, and no pinned frame
hash changed. The rectangles of one glyph may overlap, so a few pixels are
written twice (8 in the 3-entry legend). The pie title still uses `Text`.

Calls / `draw_iter` pixels, `--all-features`, parent of 9f964bd -> 9f964bd
(from its commit message):

| Fixture | before | after |
|---|---:|---:|
| 3-entry legend, 320x240 | 16 / 174 | 63 / 0 |
| line + axes + grid, 320x240 | 72 / 904 | 160 / 696 |
| line + axes + grid + legend, 320x240 | 88 / 1078 | 223 / 696 |
| line + axes + grid + legend, 128x96 | 69 / 523 | 171 / 260 |

The remaining `draw_iter` pixels are the line's strokes. **Calls go up while
display windows go down:** each rectangle is now its own call, whereas one
`draw_iter` call per glyph hid many address windows.

Peak stack in bytes, `scripts/stack_usage_charts.sh`, `floating-point` (QEMU,
not a board), parent of 9f964bd -> 9f964bd (from its commit message):

| Scenario | before | after |
|---|---:|---:|
| `legendaxesgrid` | 4160 | 4104 |
| `legendonly` | 3832 | 3788 |
| `axesonly` | 3952 | 3936 |
| `partsall` | 5048 | 5048 |
| `linetickgrid` | 3960 | 4008 |
| `linedatagrid` | 3960 | 4008 |
| `scattertickgrid` | 3984 | 4032 |
| `legendbuilder` | 1796 | 1888 |
| `legendnew` | 1960 | 2008 |
| `legendbuilder16` | 22388 | 22472 |
| `curvemax` | 6400 | 6416 |
| `line32panel` | 3748 | 3732 |

The other rows did not change. The stack tables under "Results" come from
other, mostly older runs, so compare these figures only with each other.
a6d866a later shrank the flash cost of the glyph fills, with the same pixels
and draw calls; its commit message gives `legendbuilder` 1888 -> 1860 B and
`legendbuilder16` 22472 -> 22444 B as the rows that moved.

**Glyph rows from a table (81d4f24).** The glyph fills now read the rows of
each character from a static table instead of reading the font pixel by pixel,
and skip the blank; fills and pixels are unchanged. Its commit message gives
these instructions per frame (`scripts/instr_count.sh`, `floating-point`,
emulated), parent -> 81d4f24: `legend3` 8200 -> 4750 and `lineaxesgridlegend`
204750 -> 182400. It also gives these label, legend and axes stack rows
(`scripts/stack_usage_charts.sh`, bytes):

| Scenario | before | after |
|---|---:|---:|
| `legendaxesgrid` | 4160 | 4160 |
| `legendonly` | 3812 | 3812 |
| `axesonly` | 3960 | 3960 |
| `linetickgrid` | 3992 | 3880 |
| `linedatagrid` | 3992 | 3880 |
| `scattertickgrid` | 4032 | 3920 |
| `legendbuilder` | 1860 | 1940 |
| `legendnew` | 2016 | 2060 |
| `legendbuilder16` | 22436 | 22524 |
| `compactbuilder8` | 3088 | 3088 |

A program with labels and a pie chart title carries both the font and the table
and is about 700 bytes larger (same commit message).

**Display windows and costs, from the study.** Before the change landed, a
study measured it as its "variant D" against `ff19605`, with `mipidsi` 0.10 on
a simulated ST7789. These figures are the study's and were not re-measured on
9f964bd or later:

| Drawing | address windows, before -> variant D |
|---|---:|
| ten digits | 82 -> 64 |
| a set of visible axis labels | 156 -> 113 |
| 3-entry legend | 98 -> 63 |
| line + axes + grid + legend, 320x240 | 740 -> 668 |

The 320x240 fixture went from 21658 to 20894 bytes on the bus. Drawing only
through `SpanTarget` saved no `mipidsi` window. Host instructions for drawing
text rose by up to 18 % at opt-level `s` and about 1 % at opt-level 3. Nothing was
measured on a device. The flash cost of the change as landed is under "Flash
(program size)" below.

### Flash (program size)

All figures here are link-time sizes, not measurements on a board.

**Labels as glyph rectangles.** The measured cost of 9f964bd was +472 to
+648 B for a legend of 3 line entries and +200 to +308 B for a line chart with
two labelled axes. a6d866a then shrank `src/render/glyph_fill.rs` and took this
back. Its commit message gives, for its own `legend` and `axes` programs
(`.text` + `.rodata`, rustc 1.101.0, thumbv6m and thumbv8m.main, opt-level `s`
and `z`), 656 to 716 B less for the legend and 632 to 696 B less for the axes.

**Other landed changes.** From a one-time study: the change in `.text` +
`.rodata` bytes, as ranges over `thumbv6m-none-eabi` and
`thumbv8m.main-none-eabi` at opt-level `s` and `z`, rustc 1.101.0.

| Change | Commit | Flash (B) |
|---|---|---:|
| gauge arc end points kept between bands, `floating-point` and `integer-math` | 569b840 | +172 to +248 |
| the same, `fixed-point` | 569b840 | +116 to +192 |
| heatmap value range resolved once per draw | def4365 | +16 to +60 |
| smaller `CompactLegendBuilder` | 6d44081 | -484 to -320 |
| axis label power-of-ten stepping | f4db5fe | +12 to +20 |

**Current sizes.** `scripts/flash_size_check.sh` at 545236e, rustc 1.101.0
(4fe83d837 2026-12-22), `thumbv6m-none-eabi` and `thumbv7em-none-eabihf` at
opt-level `s` and `z` (exit 0). Unlike the figures above, these are whole
programs: `.text` + `.rodata` + `.data` in bytes at link time, with an empty
program (80 B on thumbv6m, 108 B on thumbv7em) subtracted. They are not
measurements on a board. Do not subtract one set from the other. The script's
header describes the programs.

| Program | thumbv6m `s` | thumbv6m `z` | thumbv7em `s` | thumbv7em `z` |
|---|---:|---:|---:|---:|
| `line` | 6740 | 6928 | 4352 | 4784 |
| `line-twice` | 31204 | 29572 | 26540 | 25360 |
| `line-axes` | 16372 | 17096 | 12672 | 13556 |
| `scatter` | 5376 | 32320 | 3408 | 28576 |
| `line-scatter` | 9824 | 37592 | 7144 | 33832 |
| `curve` | 10028 | 11596 | 7296 | 8696 |
| `gauge` | 16216 | 16004 | 12724 | 12700 |
| `legend` | 9260 | 9264 | 8888 | 9792 |
| `compact-legend` | 8972 | 8852 | 8584 | 9596 |

**Curve, gauge, labels and legends, before and after.** Each figure, "before"
included, comes from a run of the script as it is at 545236e on the source of
the commit named, with the same compiler, targets and opt-levels. Commit
messages give somewhat different figures where they were measured on another
base. Each row compares the two ends of one step, so do not expect one row's
"after" to equal the next row's "before": other commits landed in between.

| Program, change (commits), source before -> after | thumbv6m `s` | thumbv6m `z` | thumbv7em `s` | thumbv7em `z` |
|---|---:|---:|---:|---:|
| `curve`: one-point path, settings by value, plain copy (3e8baa3, 846409d, 87092cd), 174ca99 -> 87092cd | 33264 -> 10028 | 30956 -> 11596 | 28624 -> 7296 | 26780 -> 8696 |
| `gauge`: shared trigonometry, run merging, angle formula (da6b091, 4c41247, 20923c4), 294a599 -> 20923c4 | 16480 -> 16108 | 16012 -> 15888 | 12960 -> 12648 | 12724 -> 12596 |
| `gauge`: twice as many arc points (a66938b), 1d43f45 -> a66938b | 16108 -> 16216 | 15888 -> 16004 | 12648 -> 12724 | 12596 -> 12700 |
| `line-axes`: glyph row table (81d4f24), 1a99c2b -> 81d4f24 | 16524 -> 16684 | 17232 -> 17400 | 12880 -> 12956 | 13760 -> 13824 |
| `line-axes`: character count (25e5237; b59bb10 leaves it unchanged), 65affa3 -> 25e5237 | 16732 -> 16372 | 17472 -> 17096 | 13012 -> 12672 | 13852 -> 13556 |
| `legend`: glyph row table (81d4f24), 1a99c2b -> 81d4f24 | 9952 -> 9548 | 10040 -> 10004 | 9616 -> 9332 | 10844 -> 10676 |
| `legend`: one marker row loop, character count (b59bb10, 25e5237), 65affa3 -> 25e5237 | 9548 -> 9260 | 10004 -> 9264 | 9332 -> 8888 | 10676 -> 9792 |

bfbea6f also changed the gauge, under `integer-math` only; the script's
programs use `floating-point`. Its message gives the gauge program with
`integer-math` as 20736 -> 17040 B (thumbv6m `s`), 20532 -> 16768 (thumbv6m
`z`), 17432 -> 13340 (thumbv7em `s`) and 17224 -> 13316 (thumbv7em `z`).

**Programs with several charts.** The figures in these two items are from
commit messages and were not re-measured; the programs are temporary ones, not
those of the script.

- *Curves (87092cd).* A chart without axes, grid, area fill or markers gets its
  own copy of the drawing code. A program that also draws a curve with one of
  these options links both copies. The saving from the three curve commits
  then mostly disappears, and at `z` the program can be larger than before
  them. On thumbv6m, `s` / `z`, parent of 87092cd -> 87092cd:
  a curve with axes, grid and markers plus a default curve 31188 -> 31320 /
  29984 -> 32396 B (before all three: 33776 / 31712). Two default curves
  30884 -> 10392 / 29616 -> 31548 B, and a line chart plus a default curve
  30364 -> 11216 / 37400 -> 38572 B. So at `z` the saving is for a program
  whose only line or curve chart is one plain curve; at `s` it also held for
  the two plain cases measured.
- *Labels and a pie title (81d4f24).* The pie chart draws its title from the
  font itself, so a program that also has legend labels carries both the font
  and the glyph row table. A pie chart with a title and a three-entry legend
  went from 20024 to 20720 B (thumbv6m `s`), 19740 to 20504 (thumbv6m `z`),
  17256 to 17932 (thumbv7em `s`) and 17172 to 17824 (thumbv7em `z`).

### Regression check: each feature alone for thumbv6m (no alloc)

Run from the repository root; every line printed `ok` at 6531b89.
`no_std` selects the micromath backend; there is no `std` or `alloc`.

```sh
for f in line bar pie donut scatter gauge custom stacked-bars stacked-lines \
         stacked-charts heatmap box-plot error-bars interaction; do
  cargo build -q --target thumbv6m-none-eabi --no-default-features \
      --features no_std,$f && echo "ok $f"
done
cargo build -q --target thumbv6m-none-eabi --no-default-features --features no_std
```

The `no_std` chart features were also built for this target with rustc
1.88.0 (`msrv-thumbv6m`): all 17 builds passed at ecabc6f.
`nostd-feature-sweep` reported that every feature builds alone
and that `--all-features` builds on 1.88.0 at commit 65b0cd4.

## Instructions per frame (2027-01-01)

Cortex-M instructions for one draw into a 128x64 `BinaryColor` target that
only counts calls. **All counts are emulated on QEMU; none is a time on a
board.** They leave out flash wait states, the cycles each instruction takes
and the display bus.

```sh
scripts/instr_count.sh                          # floating-point
scripts/instr_count.sh --backend fixed-point
scripts/instr_count.sh --backend integer-math
```

Method: `tests/instr-count` on `mps2-an505` (Cortex-M33 without FPU) with
`-icount shift=0`, `opt-level = "s"`, LTO, one image per scene; SysTick ticks
once per 50 instructions, and two draws of a scene agree within 100. Rustc
1.101.0, QEMU 8.2.2. The scenes are described in
[tests/instr-count/README.md](../tests/instr-count/README.md); the error bar
scene draws the bars without a line chart.

The figures are copied from that README and were not measured again for this
document. "Before" is the library at `4f19db0`; "now" is the library at
`d4ef7525`. Fills are `fill_solid` plus `fill_contiguous` calls, pixels are
`draw_iter` pixels. Code merged after `d4ef7525` is not in these figures.

Floating-point backend:

| Chart | Scene | before (`4f19db0`): instructions | fills | pixels | now (`d4ef7525`): instructions | fills | pixels | change in instructions |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| gauge | `gauge` | 1,976,850 | 71 | 0 | 1,153,950 | 71 | 0 | -42 % |
| gauge with 3 extra zones | `gauge3extra` | 2,998,450 | 77 | 0 | 1,740,650 | 77 | 0 | -42 % |
| scatter | `scatter32` | 53,550 | 96 | 0 | 68,100 | 96 | 0 | +27 % |
| stacked bars | `stackedbar3x6` | 13,450 | 18 | 0 | 13,450 | 18 | 0 | 0 % |
| stacked lines | `stackedline3x16` | 698,800 | 853 | 910 | 818,600 | 853 | 910 | +17 % |
| curve | `curve16` | 650,800 | 0 | 349 | 740,850 | 0 | 349 | +14 % |
| heatmap | `heatmap8x4` | 17,050 | 32 | 0 | 13,400 | 32 | 0 | -21 % |
| box plot | `boxplot5` | 17,050 | 30 | 0 | 14,650 | 30 | 0 | -14 % |
| error bars | `errorbars8` | 28,600 | 24 | 0 | 23,350 | 24 | 0 | -18 % |
| legend | `legend3` | 8,700 | 3 | 41 | 4,650 | 19 | 0 | -47 % |
| line+axes+grid+legend | `lineaxesgridlegend` | 207,550 | 22 | 613 | 186,900 | 142 | 364 | -10 % |
| 2x2 dashboard | `dashboard2x2` | 1,632,750 | 141 | 66 | 1,113,300 | 141 | 66 | -32 % |

The `legend3` and `lineaxesgridlegend` rows changed calls because labels are
now drawn as solid fills. The counting target makes a pixel cost almost
nothing, so these counts do not show what that saves on a display.

Every backend, at `d4ef7525`. The scenes not listed differ between backends by
at most one tick (50 instructions).

| Scene | floating-point | fixed-point | integer-math | cordic-math | libm-math |
|---|---:|---:|---:|---:|---:|
| `gauge` | 1,153,950 | 989,400 | 1,019,200 | 1,130,350 | 1,238,600 |
| `gauge3extra` | 1,740,650 | 1,490,600 | 1,533,450 | 1,699,900 | 1,864,400 |
| `dashboard2x2` | 1,113,300 | 946,750 | 972,600 | 1,099,050 | 1,192,000 |

The integer-math gauge is cheaper than the floating-point one. The gauge's fill
calls also differ: 71 / 77 (floating-point), 72 / 76 (fixed-point), 72 / 78
(integer-math and libm-math) and 64 / 66 (cordic-math) for `gauge` /
`gauge3extra`. The README also has the ARMv6-M counts.

### Commits behind the changes

This table is history: it explains changes up to `edd88b9`, not the "now"
column above. Each commit was measured by running the floating-point count on
it and on its parent.

| Commit | What it does | Instructions, parent -> commit |
|---|---|---|
| 569b840 (2f1bd0b on its item branch) | the gauge keeps its arc end points between bands | `gauge` 1,976,850 -> 1,141,250; `gauge3extra` 2,998,450 -> 2,147,850; `dashboard2x2` 1,632,450 -> 1,075,950 |
| def4365 | the heatmap resolves its value range once per draw | `heatmap8x4` 16,850 -> 13,850; `dashboard2x2` 1,075,950 -> 1,075,250 |
| f4db5fe | axis labels step the power of ten instead of recomputing it | `lineaxesgridlegend` 208,350 -> 193,850 |
| 51fa7fe | error bars compute their axis ranges once per axis | `errorbars8` 28,600 -> 23,500 |
| edd88b9 | the box plot computes its value range once per draw | `boxplot5` 17,050 -> 16,100 |
| 9f964bd | axis and legend text is drawn as solid fills | `legend3` 8,750 -> 10,850; `lineaxesgridlegend` 193,850 -> 197,150 |
| 42378a3 | a fix: line and curve data is cut at the plot area of a fixed range | `curve16` 654,150 -> 718,500; `lineaxesgridlegend` 197,150 -> 219,700; `dashboard2x2` 1,075,250 -> 1,082,950 |

The remaining differences between the `4f19db0` figures and those at `edd88b9`
are at most 3,350 instructions per row and were not traced to commits. The
changes between `edd88b9` and `d4ef7525` are not broken down here. The gauge
has since come to keep up to 256 arc end points (`MAX_ARC_POINTS` in
`src/chart/gauge.rs`) instead of computing them again in every band, unlike
what the gauge note under "Per-chart notes" says.

### Dashboards and the cordic-math and libm-math backends (0538814)

**Commit** 0538814. **Compiler** rustc 1.101.0. **Method:** QEMU 8.2.2,
`mps2-an505`, `thumbv8m.main-none-eabi`, the stack harness's release profile,
one image per scene, instructions counted by a QEMU plugin around the drawing
only (uncommitted harness). A second method (`-icount` with SysTick) agreed
within two ticks, and a second run gave identical counts. **These are QEMU
instruction counts, not times.** They predate the gauge arc end point table
(569b840) and the faster `PanelTarget` (b47a98d), so the gauge, dashboard and
`PanelTarget` figures are higher than today's; later changes to the heatmap,
curve, error bars, box plot and text are not in them either. The scenes and
method differ from those above, so do not compare across the two. The current
counts for every backend are in the table above; the gauge ratios between
backends below no longer hold.

2x2 dashboard (line, scatter, gauge, heatmap), `floating-point`. The gauge has
radius 12 at 128x64 and 46 at 320x240.

| Scene | 128x64 `BinaryColor` | 320x240 `Rgb565` |
|---|---:|---:|
| four panels, viewports computed beforehand | 1,634,031 | 2,401,828 |
| same with `SimpleDashboard::get_viewport` | 1,634,537 (+0.03 %) | 2,402,208 (+0.02 %) |
| dashboard with one `PanelTarget` per panel | 1,643,416 (+0.5 %) | 2,447,412 (+1.9 %) |
| four panels with `PanelTarget`, without the layout | 1,642,866 | 2,446,836 |

The layout itself costs next to nothing, and the gauge is 96 % of the
dashboard at 128x64. Each panel alone, in its own image (the compiler inlines
differently there, so the sums differ from the four-panel figures by up to
0.5 %):

| Panel | 128x64 direct | with `PanelTarget` | 320x240 direct | with `PanelTarget` |
|---|---:|---:|---:|---:|
| line, 16 points | 28,871 | 34,652 (+20.0 %) | 44,622 | 89,784 (+101.2 %) |
| scatter, 16 points | 29,397 | 32,231 (+9.6 %) | 29,399 | 32,396 (+10.2 %) |
| gauge | 1,569,356 | 1,569,910 (+0.04 %) | 2,312,683 | 2,314,097 (+0.06 %) |
| heatmap 4x2 | 4,252 | 4,342 (+2.1 %) | 4,252 | 4,323 (+1.7 %) |

On the 320x240 line panel `PanelTarget` turned 511 `draw_iter` pixels into 335
fills for 45,162 more instructions, about 88 per pixel, mainly the clip test
and run comparison in `src/render/span_target.rs`.

Math backends, 128x64. Only the gauge changes; the other five scenes give the
same count under all three.

| Scene | floating-point | cordic-math | libm-math |
|---|---:|---:|---:|
| default gauge, radius 28 | 1,978,134 | 2,686,875 (x1.36) | 2,286,962 (x1.16) |
| curve, 16 points | 650,213 | 650,213 | 650,213 |
| line + axes + grid + legend | 204,562 | 204,562 | 204,562 |
| error bars, 8 points (bars only) | 28,552 | 28,552 | 28,552 |
| box plot, 5 categories | 16,957 | 16,957 | 16,957 |
| heatmap 8x4 | 16,844 | 16,844 | 16,844 |

Where the gauge's instructions went (each including what it calls):

| Function, `src/chart/gauge.rs` | floating-point | cordic-math | libm-math | dashboard gauge, 128x64 |
|---|---:|---:|---:|---:|
| `ArcStroke::point` | 1,139,749 (58 %) | 1,859,536 (69 %) | 1,441,031 (63 %) | 857,881 (55 %) |
| of which `sin` + `cos` | 892,990 | 1,420,822 | 1,196,755 | 673,397 |
| `segment_mask` | 518,264 | 513,002 | 521,617 | 407,148 |
| calls of `point` | 494 | 868 | 494 | 372 |

cordic-math called `point` more often because `ArcStroke::group` does not skip
segments without accurate trigonometry, and `cordic_f32_trig`
(`src/math/backends.rs`) computes sine and cosine together and discards one.

### Findings in code this plan does not change

Both come from a study at `4f19db0` and were not re-measured.

- **Curve.** For 16 data points it evaluates `spline_slope`
  (`src/math/interpolation.rs`) 210 times, 35 % of its instructions at that
  commit.
- **Stacked lines.** One 128x64 frame makes 2,313 64-bit divisions, mainly in
  `line_intersection_x` (`src/chart/stacked.rs`).

## Follow-ups for other plans

These were found while measuring and are not changed by this plan.

- **Stacked per-row area fills and the scatter collision buffer (#709).**
  Stacked lines/area draw one `fill_solid` per row of each layer (1145 calls
  for a 3x6 chart). `ScatterChart::draw_with_collisions` held a 9216 B
  buffer (frame 10424 B); it is now 4096 B (c34eb98; frame 4296 B at 016a373), so what
  remains is whether 256 entries is the right capacity. Both files belong
  to #709.
- **Stacked data on the stack.** `stackedline3x16` and `stackedbar3x6` are
  over the 24 KiB RAM model because of how the harness returns the data set;
  the capacity of `StackedData` is #709's (see "Outliers that remain" above).
- **Curve and line frames (#709).** The two frames named here before are
  gone: `LineChart::draw_smoothed` went from 12464 B to 264 B (328 B at 016a373) and the
  4192 B `CurveInterpolator::linear_interpolation` frame no longer exists
  (6531b89). The 2216 B `curve::draw_curve` frame left on the curve path at
  016a373 was split by e846b98; see "Curve and scatter" above.
- **Math-backend overflow sites.** The integer-math gauge scale error (a
  x1000 error at the needle and arrow-head ends, which panicked) is fixed
  by `gauge-integer-scale` (0c09897) and has its CHANGELOG line. The
  CHANGELOG also records that tick and axis computation and patterned grid
  lines no longer panic under the fixed-point, cordic and integer backends;
  the scatter and line paths were not re-checked here. Math-backend work
  owns what remains.
- **The `no_std` feature forces the floating-point backend (#713, #715).**
  `no_std` enables `floating-point`, which wins by precedence, so on thumb
  the other backends are never built through that feature. A real thumbv6m
  build of another backend needs `--no-default-features` with no `no_std`
  and a separate `no_std` gate in `src/lib.rs`, which belongs to #713/#715.
- **The `pie5_frame` checksum (#709).** The `pie5_frame` host checksum
  (board scenario, `tests/board_scenarios.rs`) was stale against the pie
  span fill (found by `diagnose-pie5-frame`). It has been re-pinned on
  main (10cfc9f) and the test passes at 6531b89. Any further pie change
  needs another re-pin; `pie.rs` belongs to #709.
- **Stored patches, not applied.** Four findings wait because
  `src/chart/line.rs` and `src/chart/stacked.rs` are held by other work. Each
  directory has the patch, its figures and a check script. The savings are
  those of its README, at the commit named there (emulated counts, not
  measured again). "Applies" is `git apply --check` of the stored patch at
  682e5e0.
  - [Area fill of line charts](../tests/no-std-run/findings/area-fill-order/):
    one pass over a filled line that runs backwards in x takes a closed
    16-point curve from 9,451,750 to 1,098,450 instructions, with the same
    pixels (`a6d866a`). Open; does not apply.
  - [Merged fill runs of stacked lines](../tests/no-std-run/findings/stacked-fill-runs/):
    merging rows into rectangles and dropping the per-row 64-bit division takes
    `stackedline3x16` from 698,800 to 383,450 instructions and 853 to 472 fill
    calls, and 256 points at 320x240 from 47,079,750 to 6,812,950 instructions
    (`8499dac`). Open; applies.
  - [Direct fill of line charts](../tests/no-std-run/findings/line-direct-fill/):
    filling straight segments and area columns with `fill_solid` takes the 160
    flat line and curve charts of its test, drawn into a dashboard panel, from
    48,592 `draw_iter` pixels to none (`a065d00`). Open; does not apply.
  - [Placing each line point once](../tests/no-std-run/findings/line-place-once/):
    mapping each inner point to the screen once takes `curve16` from 733,850 to
    668,650 and `lineaxesgridlegend` from 171,100 to 151,650 instructions
    (`e4406be`). Open; applies.
- **Grid builder (needs `src/grid/builder.rs`).** Moving the fields straight
  into `GridSystem`, with a separate path for `dashed()`, lowers `gridonly` by
  324 B and `partsall` by 320 B on rustc 1.101.0; not recommended, because it
  raises other rows on 1.88.0 and for `dashed()` callers (see "Grid temporary
  and size of chart values").
- **Tick counts as `u8` (needs `src/axes/ticks.rs`).** Saves 16 B per line,
  curve or scatter chart value and 16 B of stack on most rows; run the
  non-float backends before landing it. Larger reductions of chart values
  change the public API (for example borrowed custom-grid positions in
  `src/grid/`, about 496 B per chart), which is for the v1.0.0 API review.
- **Dashboard panel wrapper.** `study-dashboard` found the dashboard panel
  files were not compiled and not used on the measured path. They have
  been removed (2aff5b5, cd28c61). `PanelTarget` (above) is a later,
  different wrapper.
- **Axes and grid (`study-axes-grid`).** The 6217 per-pixel draws (before the
  fixes) came from styled `Line`s for axis lines, ticks and grid lines.
  `axis_line_rect` is the fix helper; sites of the study, in order:
  `grid/traits.rs` (239, 255), `axes/linear.rs` (509, 544, 561), `grid/mod.rs`
  (186, 214). The study held text glyphs (`linear.rs` 584) and dotted circles
  (`grid/traits.rs` 382, 464) not to be replaceable by rectangles; both can
  be, see "Text" above (landed, 9f964bd) and "Grid dots as fills" below. Solid
  axis-aligned lines are fixed (see Line + axes + grid above), and the dashed
  segments (`traits.rs` 325, 452) are drawn as fills too (7ed242d), with the
  truncated endpoints covered by the pinned hashes of
  `tests/grid_dashed_draw_calls.rs`. `GridBuilder::dashed()` used to have no
  visible effect (`study-grid-dashed`); `fix-grid-dashed` is merged (4793f71)
  and it now draws dashed grid lines.
- **Pie title as fills (`src/chart/pie.rs`).** The pie title could use the
  glyph fills of 9f964bd (100 -> 67 windows in the study, see "Text").
- **Grid dots as fills (`src/grid/traits.rs`, needs `src/chart/line.rs`).**
  Writing each dot (`draw_dot`, still a `Circle`) as its two `fill_solid` calls
  takes 134,840 instead of 160,400 instructions for the 280 px dotted lines of
  the table under "Patterned grid line instructions" (369eb8a, QEMU), about
  16 % less, and saves about 100 B of flash. It was not landed because the
  compiler then inlines the circle into the line chart, and the `curve16` stack
  scenario grows by 80 B. `line.rs` would have to keep its marker drawing out
  of line.
- **Repeated writes, not fixed (measured at `ff19605`, see "Pixels written
  more than once").**
  - `src/chart/scatter.rs`: draw a marker's fill and border as one style;
    saves 2000 pixels (circles) to 2800 (squares) in the 100-marker fixtures.
  - `src/chart/stacked.rs` and `src/chart/bar.rs`: do not paint the background
    under the bars; 51300 pixels (stacked), 7056 (the bar panel of the
    dashboard), for roughly 15 fills instead of 1 with 6 stacked bars.
  - `src/chart/stacked.rs`: trim areas that share a column; up to 797 pixels.
  - `src/chart/gauge_spans.rs`: raise `ROW_RUNS` from 4 to 6 (or 8); up to 460
    (530) pixels on gauges with extra zones, for +112 B (+224 B) of gauge and
    dashboard stack and new call-count pins. 6 was tried and not adopted (see
    "After the heatmap and legend background fixes").
  - `src/chart/error_bar.rs`: end whiskers at the caps; 16 pixels, 32 with x
    errors.
  - `src/chart/gauge.rs`: do not overlap the hub rectangles; 64 pixels for two
    more fills, marginal.
- **Clipped y labels (a finding, no change proposed).** With a viewport at x = 0, line + axes sends 33 label
  pixels to negative x (-3 to -1) at `ff19605`; the display drops them, and the
  draw-call counts include them.
- **Out of scope but noted.** The legend's `calculate_layout` still returns
  at most 8 rectangles, and `prelude_api` needed fixes from #713.
