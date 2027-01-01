# stack

Fails when a chart or data path of embedded-charts needs more stack than its
budget on an emulated Cortex-M0 build or on emulated RISC-V.

The `tests/stack-usage*` images measure on a Cortex-M33 (`mps2-an505`), include
the caller's data in their figures and compare only three charts with stored
values. This check adds the two instruction sets without an FPU that they do not
cover, a budget for every operation, figures without the caller's data, and a
comparison of every result with the host.

```sh
bash tests/no-std-run/stack/check.sh                          # floating-point, integer-math, fixed-point
bash tests/no-std-run/stack/check.sh libm-math cordic-math    # only these
bash tests/no-std-run/stack/check.sh --help                   # options, exit status, where QEMU comes from
bash tests/no-std-run/stack/selftest.sh                       # does the check find faults?
```

**These are emulator results, not on-board measurements.** The targets are:

| Target | Machine |
| --- | --- |
| `thumbv6m-none-eabi` | `qemu-system-arm`, `mps2-an385`: a Cortex-M3 that runs Cortex-M0 code |
| `riscv32imac-unknown-none-elf` | `qemu-system-riscv32`, `virt` |

QEMU 8.2.2 was used. The script ends with status 2 if it finds no emulator and
cannot fetch one.

## What is measured

`src/ops.rs` lists the operations: every chart type, a line chart with axes, grid
and legend, a 2x2 dashboard, and five data paths. The charts and inputs are those
of the `tests/stack-usage*` images, except that `error_bars` draws no line chart
under the bars, which would hide their own use.

The caller owns the data, the outputs and the 128x64 one-bit frame. A figure
therefore shows what the library uses, including the chart that the operation
builds, but not a series that an application keeps on its stack:
`StaticDataSeries<Point2D, 256>` alone is 2092 bytes.

A picture's checksum covers the frame, that of a data path all output points
(and the bounds, for the ring and streaming buffers). The same program built for
the host prints the expected values in the same run; none is stored. A drawing
fix therefore does not break the check unless it costs stack.

## Method

`stack_peak`, an assembly routine per architecture (`src/an385.rs`,
`src/virt.rs`), fills 512 KiB below the stack pointer with a pattern, calls the
operation, and searches upwards from the bottom for the lowest changed word. The
image panics if less than 1 KiB of the region is left. No interrupt is enabled.

- Every figure includes the call itself (`empty` below).
- Space that is reserved but never written is not seen.
- The profile in `Cargo.toml` is part of the measurement: with
  `codegen-units = 16`, cargo's default, some figures are up to 1.6 KB higher. The
  script clears `RUSTFLAGS` and the `CARGO_PROFILE_*` variables.

Each image first measures functions of known depth, and the script checks them:

| Probe | thumbv6m | riscv32imac | Required |
| --- | --: | --: | --- |
| `write_N`: one word N bytes down, N = 4 to 400000 | N | N | N |
| `write_523776`: inside the last 1 KiB | overflow | overflow | overflow |
| `array_1024`: a function with a 1024-byte array | 1084 | 1052 | 1024 to 1152 |
| `empty`: a function that does nothing | 24 | 8 | |

Every image runs twice, and the two outputs must be identical.

For the host program and for each image, the script asks `cargo tree` for the
library's features and fails unless the named backend is the only maths
backend among them and `std` is off: a second backend of lower precedence would
change no result, but the image would not be the one the check claims to measure.

## Budgets

`budgets.txt` has one budget per operation, valid for both targets and all five
backends: the largest value plus 10 percent or 128 bytes, whichever is more,
rounded up to a multiple of 8. An unrelated change to the code can move a figure
by up to 100 bytes, and so can another compiler; the margin is for that.

To change a budget, run the check with all five backends, take the `largest`
column and apply the same rule:

```sh
bash tests/no-std-run/stack/check.sh floating-point integer-math fixed-point libm-math cordic-math
```

- **Lower** it when a change has reduced the use, so that the gain cannot be lost
  unnoticed. With all five backends the script prints a `note:` line for every
  budget that is above what the rule gives; with fewer, the largest value is not
  known, and only a budget far above it (more than 1.25 times plus 256 bytes) is
  named. Neither changes the exit status, so that an improvement in `src/` does
  not fail the check.
- **Raise** it only when the extra stack is wanted, and say why in the commit.
- A new operation needs an entry in `OPS` and a line in `budgets.txt`; the check
  fails while one of them is missing.

The budgets follow from figures measured with rustc 1.101.0 on main commit
`b89f979`; 1.100.1 gives the same results of the rule there. Those of `gauge`,
`dashboard` and `aggregate_into` were measured again on `1e0c9fd`, with 1.101.0
only. `line_axes_grid_legend` exceeds its budget there, and the check fails for it:
[stack-growth](../findings/stack-growth.md) has the cause and a patch.

The other budgets hold for current stable Rust. With 1.88.0 (`1e0c9fd`, the three default
backends) the checksums also match, but the line chart (2004 bytes), the gauge
(3180), the heatmap (716), the dashboard (3924) and the line chart with axes, grid
and legend (3236) need more than their budgets.

## Self-test

`selftest.sh` shows that `check.sh` fails, with the expected lines and no others,
for a budget one byte too low, an operation missing from the output or the budget
file, a budget without an operation, a changed checksum, a panic, a timeout, a
failed build with an old image in place, a second maths backend linked in (in a
scratch copy of the crate under `target/`), and a missing emulator. The faulty
images are built through the features `fault-*`, which are off by default.

It also runs all five backends to show that budgets exactly by the rule give no
note, that a budget 8 bytes above it and one far above it are named while the
check passes, and that with one backend only the second is named.

## Run time

On 4 cores: 40 to 70 seconds for the three default backends after a clean, 80 to
165 seconds for all five, about 2 seconds or less when nothing has to be built,
and 30 to 55 seconds for the self-test with the programs of all five backends and
of its scratch copy already built. The emulator needs less than 1 second per
target and backend.
