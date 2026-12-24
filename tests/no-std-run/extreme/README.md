# Extreme inputs

Feeds NaN, infinities, the largest and the smallest numbers and unusable
viewports to the library, on the host and on two emulated processors, and
compares the results. No expected value is stored: all programs are built from
this tree in the same run, with the same maths backend and without the `std`
feature. Overflow checks are off on all sides, as in a released firmware.

```sh
./check.sh                          # all five backends
./check.sh fixed-point libm-math    # only these
./check.sh --self-test              # proves that the check can fail
./check.sh --findings               # the cases that are left out, see below
```

| Target | Machine |
|---|---|
| `thumbv6m-none-eabi` | QEMU `mps2-an385`: a Cortex-M3 that runs Cortex-M0 code |
| `riscv32imac-unknown-none-elf` | QEMU riscv32 `virt` with `-bios none` |

An emulator pass is not an on-board result, emulator times are not measurements,
and the images use far more memory than a small processor has.

The check says that a processor does the same as the host and that every case
ends. It does not say what a chart should draw for bad input.

## Cases

About 9,000 per backend, on each target.

- **Charts** (`src/charts.rs`): line, smoothed line, line with axes and grid,
  curve (four kinds, open and closed), bar, stacked bars and lines, pie, donut,
  scatter (plain and with size, colour and collision settings), gauge, heatmap,
  box plot, error bars. Each gets 83 series, then 18 viewports with five series
  each. Gauge, heatmap, box plot and error bars also get every pair of numbers as
  their value range.
- **Axes** (`src/ranges.rs`): nice ranges and bounds, linear, logarithmic and
  custom ticks, scales, `LinearAxis`, with every pair of numbers and, where the
  type is generic, every pair of `i32` extremes.
- **Data** (`src/data.rs`): every aggregation strategy, both downsamplings, group
  statistics and bounds (`f32` and `i32`) with every series.

The numbers (`src/inputs.rs`) are NaN, both infinities, `f32::MAX`, `f32::MIN`,
the smallest and largest subnormals of both signs, both zeros and 5. The series
are empty, one point, all equal, one of the numbers in one place or everywhere,
and mixtures. The viewports are empty, one pixel, partly or wholly outside the
frame, or at the ends of `i32`. No chart takes integer data, so `i32` extremes
reach the charts through the viewport.

Only `floating-point` has the anti-aliased charts (`.../aa`): the library's
`anti-aliasing` feature forces that backend, as its `no_std` feature does.

A line is `<name> <result> sum=<frame> lit=<pixels> val=<values>`: `ok` or the
library's error, the checksum of the 128x64 Rgb565 frame, its lit pixels and the
checksum of the computed values. The name is printed before the case runs, so a
hang or a crash names its case.

**Every NaN counts as one value and both zeros as one value** in `val`. The sign
of a computed NaN or zero is a known difference between processors with findings
of its own.

## Left out

| Cases | Backends | Why |
|---|---|---|
| `ChartRenderer::draw_grid` | all | Known fault: it never returns for a zero spacing. Nothing here calls it; `line_axes` draws its grid with `GridSystem`. |
| `nice_range/...` with `min < max` (or, for `nice_range/bounds`, two different ends) | `fixed-point`, `integer-math`, `cordic-math` | Known fault: the upper limit can lie below the data. 240 of the 270 single ranges meet it; the rule is simple rather than exact. |
| `ticks/log.../nan..inf` | `floating-point`, `libm-math`, `cordic-math` | Never ends in practice, see [findings/extreme.md](../findings/extreme.md). |
| `axis/...` at five viewports at the ends of `i32` | all | Draws billions of pixels, same file. |

The last two are the list `HANGING` in `src/lib.rs`. `check.sh --findings` runs
them and nothing else; a hang hides the cases after it. When that passes, the
faults are fixed and the list can go.

## check.sh

Exit status: 0 all lines match; 1 a difference, missing case, panic, timeout or
failed build; 2 wrong usage or an emulator is missing. It also fails if a kind of
case is gone on all sides or if there are too few cases. The outputs stay in
`target/check/<backend>/` (`host.txt`, `arm.txt`, `riscv.txt`). `RUN_TIMEOUT` is
the limit in seconds for each run, of the host program too.

Requirements: both Rust targets, `qemu-system-arm` and `qemu-system-riscv32`.
Without root on Ubuntu, unpack the second where the script looks for it:

```sh
mkdir -p "$CONNECTED_DEPS_DIR/qemu-riscv" && cd "$CONNECTED_DEPS_DIR/qemu-riscv"
apt-get download qemu-system-misc
dpkg-deb -x qemu-system-misc_*.deb root
```

or name it in `QEMU_SYSTEM_RISCV32`.

A difference is a finding: reduce it to the smallest call, and do not store or
tolerate it.
