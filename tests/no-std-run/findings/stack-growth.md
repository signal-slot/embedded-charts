# Stack growth of the line chart with axes, grid and legend

**State:** fixed, by the commit "fix: build grids without a second copy on the
stack". `GridBuilder::build` no longer needs the 672 bytes that brought no benefit,
and the budget of `line_axes_grid_legend` is 2752 bytes instead of 2464, for the
growth that is the [price of wanted changes](#the-rest-of-the-growth).

Before, [`stack/check.sh`](../stack/README.md) failed for this one operation, on
both targets with every maths backend.

**These are emulator results, not on-board results.** thumbv6m code runs on QEMU
`mps2-an385`, a Cortex-M3, and riscv32imac code on QEMU's `virt` machine
(QEMU 8.2.2, rustc 1.101.0).

| `line_axes_grid_legend`, bytes | thumbv6m | riscv32imac |
| --- | --: | --: |
| Near `b89f979`, where the first budget was measured | 2240 | 2076 |
| Before the fix (`7506934`) | 3172 | 2920 |
| With the fix | **2500** | **2248** |
| Before the fix, Rust 1.88.0 | 3236 | 2968 |
| With the fix, Rust 1.88.0 | 2524 | 2264 |
| Budget | 2752 | 2752 |

All five backends give the same figures.

## The cause

Commit `65e2dc8`, "fix: draw grids in the style of their grid system", in
`GridBuilder::build` (`src/grid/builder.rs`): **+672 bytes** on both targets
with every backend, thumbv6m 2460 to 3132, riscv32imac 2184 to 2856.

That commit is right: a style set on the system must reach its grids. But `build`
handed it down by changing `self` and then moved the grids into the result. The
figures fit a second copy of both grids, and a program that set no style paid too,
such as the one measured here.

The commit message accepts about 700 bytes. They are not the price of the fix: a
`build` without any hand-down measures the same 2500 and 2248 bytes as the fix.

## The rest of the growth

This part is the price of wanted changes. Every commit that moved the figure, on
thumbv6m with `floating-point`:

| Commit | Bytes | After | Subject |
| --- | --: | --: | --- |
| `c85efae` | +80 | 2320 | fix: render helpers give right answers for extreme sizes |
| `144bbc7` | -80 | 2240 | fix: keep the line chart's stack use with the extreme-size diamond path |
| `131b77e` | -32 | 2208 | fix: treat a non-finite point of a LineChart as a gap |
| `9f964bd` | -36 | 2172 | perf: draw axis and legend text as solid fills |
| `42378a3` | +64 | 2236 | fix: cut line and curve chart data at the plot area of a fixed range |
| `e02f696` | +8 | 2244 | perf: skip axis labels below the target before formatting them |
| `87092cd` | +24 | 2268 | perf: give plain curve charts their own copy of the drawing code |
| `21fb895` | +24 | 2292 | perf: draw tick-aligned grids without formatting labels |
| `25e5237` | -8 | 2284 | perf: count label characters without core's counter |
| `28c8d2f` | **+160** | 2444 | fix: make ticks and labels of large axis values exact |
| `569a931` | +16 | 2460 | fix: draw a line or curve chart of a single point as a dot |
| `65e2dc8` | **+672** | 3132 | fix: draw grids in the style of their grid system |
| `599f5cd` | +8 | 3140 | fix: clip LineChart to the viewport it is drawn in |
| `8e94011` | +24 | 3164 | fix: clip ScatterChart to the viewport it is drawn in |
| `12df362` | +8 | 3172 | fix: put axis ticks and lines on the right pixel at extreme positions |

`28c8d2f` is the only other large one. It writes labels from the number of the tick
in integers, so that an axis over 1700000000 is labelled correctly.

So the fix alone did not turn the check green: 2500 was 36 bytes over the old
budget. The new one, 2752, is what the rule of the stack README gives for 2500;
`28c8d2f` is the main reason for the increase.

## The fix

`build` makes the `GridSystem` first and hands the style down inside it. Pictures
and the public API are the same; `tests/grid_dashed_order.rs` and
`tests/grid_system_style.rs` cover the order of `dashed()`, `style()` and the grids.

Measured on `7506934` with rustc 1.101.0 and 1.88.0:

- `stack/check.sh` with all five backends: every other figure and every checksum is
  unchanged, with both versions. It passes with 1.101.0. With 1.88.0 the operations
  that the stack README names still exceed their budgets, as before.
- `scripts/stack_usage_charts.sh --check` (Cortex-M33 code on QEMU `mps2-an505`)
  passes with both. Before, it failed with 1.101.0: `legendaxesgrid` used 5176
  bytes, its limit is 5160. All 35 frames are the same.

These scenarios of that script changed; the other 27 did not:

| Bytes | 1.101.0 before | after | 1.88.0 before | after |
| --- | --: | --: | --: | --: |
| `legendaxesgrid` | 5176 | 4496 | 5136 | 4432 |
| `linetickgrid`, `linedatagrid` | 4792 | 4120 | 4848 | 4168 |
| `scattertickgrid` | 4824 | 4136 | 4896 | 4208 |
| `curvemax` | 7468 | 6764 | 7240 | 6536 |
| `panelcustomgrid` | 4824 | 4776 | 5176 | 4800 |
| `gridonly` | 4644 | 4644 | 3932 | **3940** |
| `griddashed` | 4540 | **4644** | 3848 | **3940** |

Costs:

- A chart with only a dashed grid needs about 100 bytes more; the limit of
  `griddashed` is 5848.
- With `dashed()` added to the script's other grids, in a scratch copy,
  `legendaxesgrid`, `linetickgrid` and `scattertickgrid` still save 672 to 704
  bytes, but `curvemax` nothing (7476 before and after with 1.101.0).
  `panelcustomgrid` then needs 304 bytes more with 1.101.0 (4728 to 5032) and 408
  fewer with 1.88.0. Every frame is the same before and after.

The stack check's images are 188 to 224 bytes of flash smaller (1.101.0).

Two other shapes gave no better figures: a clone of the style passed to
`GridSystem::set_style` measures the same, and an early return for a builder without
a style saves 8 bytes in `griddashed` but costs 32 in `panelcustomgrid` with 1.88.0.
