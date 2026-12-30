# instr-count

Counts, without a board, the Cortex-M instructions embedded-charts needs to
draw one frame of each chart type. **These are emulated instruction counts,
not time on a board:** they say nothing about flash wait states, the cycles
each instruction takes or the display bus.

```sh
scripts/instr_count.sh                          # build, run, print the table
scripts/instr_count.sh --check                  # also compare with limits.txt
scripts/instr_count.sh --backend integer-math   # another math backend
scripts/instr_count.sh --target thumbv6m-none-eabi  # ARMv6-M code
scripts/instr_count.sh --calibration-expect 1   # shows that a wrong count fails
scripts/instr_count.sh --help
```

It needs the `thumbv8m.main-none-eabi` target and `qemu-system-arm` with the
`mps2-an505` machine (`$QEMU_SYSTEM_ARM`, else from `PATH`); with
`--target thumbv6m-none-eabi` it needs that target and the `mps2-an385` machine
instead. It installs nothing. `--backend` takes `floating-point` (the default),
`fixed-point`, `integer-math`, `cordic-math` or `libm-math`.

`--target` takes `thumbv8m.main-none-eabi` (the default) or
`thumbv6m-none-eabi`. The latter builds ARMv6-M code, as for a Cortex-M0 or
M0+, and runs it on the **Cortex-M3 model** of QEMU `mps2-an385` (that board
refuses a `cortex-m0` CPU). The counts are emulated instruction counts of
ARMv6-M code, not measurements of a Cortex-M0 or of any board.

## Limits

`--check` prints the same table and then compares each scene's instruction count
with its limit in [`limits.txt`](limits.txt) (a scene name and a limit per
line, `#` starts a comment). It prints every scene over its limit with both
numbers and exits non-zero. A scene without a limit, a limit without a scene, a
second limit for a scene and a line it cannot read also fail. The limits are for
ARMv8-M code with the floating-point backend: `--check` with another
`--backend` or with `--target thumbv6m-none-eabi` is refused.

To update the limits, run `scripts/instr_count.sh`, and for each scene that
changed on purpose set its limit to the count plus 25 %, rounded up to a
multiple of 100. Do this when a chart gets faster too, or the old limit lets a
later slowdown through. `limits.txt` explains the margin and names the compiler
the limits were measured with; change that line when all of them are measured
again. A new scene needs a line, and a removed scene's line must go.

## Method

- A standalone `no_std` crate (own `[workspace]`, own `Cargo.lock`) with
  embedded-charts by path, `default-features = false` and no allocator, built
  for `thumbv8m.main-none-eabi` (release, `opt-level = "s"`, LTO,
  `codegen-units = 1`, `panic = "abort"`) and run on QEMU `mps2-an505`
  (Cortex-M33). For ARMv6-M: `thumbv6m-none-eabi`, the same profile, on
  `mps2-an385` (Cortex-M3), with the memory map in `memory-an385.x`.
- QEMU runs with `-icount shift=0`, so each instruction advances the emulated
  clock by 1 ns. SysTick runs from the 20 MHz core clock and ticks once per 50
  instructions; it is read just before and after the draw call. Counts are
  therefore multiples of 50. On `mps2-an385` the core clock is 25 MHz, a tick
  is 40 instructions and counts are multiples of 40.
- Every run of every image first counts a `subs`/`bne` loop of 2,000,000
  instructions and fails unless the result is within two ticks (100
  instructions; 80 for ARMv6-M) of that.
- A measurement in which the 24-bit counter reached zero (about 838 million
  instructions) fails the run.
- Each scene is drawn twice and the two counts must agree within two ticks.
  The table shows the first.
- Only the draw or render calls are inside the window. Data, charts, legends
  and viewports are built before it and passed through `black_box`.
- The draw target is 128x64 `BinaryColor` and only counts calls, in sinks that
  are not inlined. It reads every colour of a `fill_contiguous`. "Fill calls"
  is `fill_solid` plus `fill_contiguous`.
- Every scene is an image of its own, built with the cargo feature of its name.
  In one shared image LTO inlines the common chart code differently: at
  `4f19db0` that moved the box plot row by 15 %, the heatmap row by 9 % and the
  line, curve and stacked line rows by 3 to 4 %.
- Stack is not measured here (see `tests/stack-usage-charts`), so
  `memory-an505.x` and `memory-an385.x` give 256 KiB of RAM instead of the
  24 KiB of the board model.

## Scenes

The data and builders are those of `tests/stack-usage-charts/src/main.rs`.

| Scene | Drawn inside the window |
|---|---|
| `gauge` | Semicircle gauge, range 0..100, `radius(28)`, value 65, the three default zones |
| `gauge3extra` | The same with three more zones (the stack harness's `gauge`) |
| `scatter32` | `ScatterChart`, point size 3, 32 points |
| `stackedbar3x6`, `stackedline3x16` | The stacked bar and line charts, 3 layers |
| `curve16` | `CurveChart`, default interpolation, 16 points |
| `heatmap8x4` | `HeatmapChart`, 2-stop ramp, 8x4 cells |
| `boxplot5` | `BoxPlotChart`, 5 categories |
| `errorbars8` | `ErrorBarRenderer::draw_with_bounds`, 8 points, without the line chart of `errorbars8` there; the bounds are computed before the window |
| `legend3` | A `StandardLegend` with 3 line entries (`legendnew` there) |
| `lineaxesgridlegend` | `LineChart` (32 points) with axes and a 16 px grid, then a 3-entry `DefaultLegend` (`legendaxesgrid` there) |
| `dashboard2x2` | The line, scatter, gauge and heatmap draws of the 2x2 dashboard |

## Numbers

Floating-point backend, rustc 1.101.0 (4fe83d837 2026-12-22), QEMU 8.2.2
(Debian 1:8.2.2+ds-0ubuntu1.20). "Before" is the library at `4f19db0`, with
this crate copied into it; "now" is the library at `9f964bd`. A second run gave
the same figures for every row.

| Scene | Before: instructions | fills | pixels | Now: instructions | fills | pixels |
|---|---:|---:|---:|---:|---:|---:|
| `gauge` | 1,976,850 | 71 | 0 | 1,141,250 | 71 | 0 |
| `gauge3extra` | 2,998,450 | 77 | 0 | 2,147,850 | 77 | 0 |
| `scatter32` | 53,550 | 96 | 0 | 53,500 | 96 | 0 |
| `stackedbar3x6` | 13,450 | 18 | 0 | 13,450 | 18 | 0 |
| `stackedline3x16` | 698,800 | 853 | 910 | 698,800 | 853 | 910 |
| `curve16` | 650,800 | 0 | 349 | 654,150 | 0 | 349 |
| `heatmap8x4` | 17,050 | 32 | 0 | 13,850 | 32 | 0 |
| `boxplot5` | 17,050 | 30 | 0 | 17,050 | 30 | 0 |
| `errorbars8` | 28,600 | 24 | 0 | 28,600 | 24 | 0 |
| `legend3` | 8,700 | 3 | 41 | 10,850 | 19 | 0 |
| `lineaxesgridlegend` | 207,550 | 22 | 613 | 197,150 | 142 | 364 |
| `dashboard2x2` | 1,632,750 | 141 | 66 | 1,075,250 | 141 | 66 |

The `legend3` and `lineaxesgridlegend` rows changed calls because labels are now
drawn as solid fills. For `legend3` that means more instructions in this target,
where a pixel costs almost nothing; on a display it is the transfers that count.

### Every backend, now

Instructions at `9f964bd`. The rows not listed differ between backends by at
most one tick.

| Scene | floating-point | fixed-point | integer-math | cordic-math | libm-math |
|---|---:|---:|---:|---:|---:|
| `gauge` | 1,141,250 | 981,550 | 1,549,700 | 1,119,200 | 1,225,800 |
| `gauge3extra` | 2,147,850 | 1,803,950 | 3,343,600 | 2,437,650 | 2,373,700 |
| `dashboard2x2` | 1,075,250 | 913,650 | 1,477,800 | 1,062,400 | 1,153,900 |

The gauge's fill calls also differ: 71 / 77 (floating-point), 72 / 76
(fixed-point), 72 / 78 (integer-math and libm-math) and 64 / 66 (cordic-math)
for `gauge` / `gauge3extra`.

### ARMv6-M

`scripts/instr_count.sh --target thumbv6m-none-eabi`, floating-point backend,
library at `ed76f99`, rustc 1.101.0, QEMU 8.2.2 (`mps2-an385`, Cortex-M3
model). Emulated instruction counts, not time on a board. The ARMv8-M column is
a run of the default target on the same commit; fill calls and `draw_iter`
pixels are the same for both targets in every row. No limits are stored for
ARMv6-M.

| Scene | ARMv6-M instructions | ARMv8-M instructions | Ratio |
|---|---:|---:|---:|
| `gauge` | 1,627,760 | 1,141,250 | 1.43 |
| `gauge3extra` | 3,184,880 | 2,147,850 | 1.48 |
| `scatter32` | 75,240 | 53,500 | 1.41 |
| `stackedbar3x6` | 18,440 | 13,450 | 1.37 |
| `stackedline3x16` | 1,201,160 | 698,800 | 1.72 |
| `curve16` | 1,147,720 | 718,500 | 1.60 |
| `heatmap8x4` | 20,680 | 13,850 | 1.49 |
| `boxplot5` | 21,960 | 16,100 | 1.36 |
| `errorbars8` | 32,640 | 23,500 | 1.39 |
| `legend3` | 9,640 | 8,200 | 1.18 |
| `lineaxesgridlegend` | 290,040 | 204,750 | 1.42 |
| `dashboard2x2` | 1,565,600 | 1,082,950 | 1.45 |

### Against the earlier studies

The studies counted at `4f19db0` with a harness that was not committed (an
exact instruction-counting plugin, checked against SysTick). The "before" run
above differs from them by less than 2 % in every row they give.

| Scene | Studies | Here | Difference |
|---|---:|---:|---:|
| `gauge` | 1,978,134 | 1,976,850 | -0.1 % |
| `gauge3extra` | 2,999,596 | 2,998,450 | -0.0 % |
| `stackedline3x16` | 695,300 | 698,800 | +0.5 % |
| `curve16` | 650,450 | 650,800 | +0.1 % |
| `lineaxesgridlegend` | 204,695 | 207,550 | +1.4 % |
| `scatter32` | 52,999 | 53,550 | +1.0 % |
| `errorbars8` | 28,552 | 28,600 | +0.2 % |
| `boxplot5` | 16,957 | 17,050 | +0.5 % |
| `heatmap8x4` | 16,867 | 17,050 | +1.1 % |
| `stackedbar3x6` | 13,438 | 13,450 | +0.1 % |
| `legend3` | 8,830 | 8,700 | -1.5 % |
