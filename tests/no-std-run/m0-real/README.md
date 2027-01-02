# Scenarios in the Cortex-M0's real 16 KiB of RAM

`check.sh` runs the scenarios of [`scenarios.txt`](scenarios.txt) on QEMU's
unmodified `microbit` machine, a Cortex-M0 model with **256 KiB of flash and
16 KiB of RAM**, and compares each line with the host program of
[`tests/no-std-run`](../README.md), built from the same source tree with the
same maths backend. It does so for all five backends. No expected value is
stored.

```sh
bash tests/no-std-run/m0-real/check.sh                        # all five backends
bash tests/no-std-run/m0-real/check.sh fixed-point libm-math  # only these
bash tests/no-std-run/m0-real/selftest.sh                     # proves that the check can fail
```

It needs `qemu-system-arm` (tried with 8.2.2) and the Rust target
`thumbv6m-none-eabi`, the only target of this crate:

```sh
cargo clippy --target thumbv6m-none-eabi --all-targets -- -D warnings
cargo test --target thumbv6m-none-eabi     # builds the image; there are no unit tests
```

**A pass covers the listed scenarios only, and it is not an on-board result.**
It says nothing about timing (the times printed are how long the check takes),
display drivers, or the RAM an application needs besides the chart.
[`../m0-full`](../m0-full/README.md) runs every scenario on the same processor
model, but with enlarged memory.

## Memory

| Region | Size | Use |
|---|---|---|
| Flash | 256 KiB | 170 to 184 KB used, depending on the backend |
| Stack | 15,840 bytes, at the bottom of RAM | at most about 8,000 bytes used |
| Static data | 544 bytes, above the stack | 516 bytes used: two rows of the frame |

The library's whole frame would fill the RAM. With its `band` feature the frame
stores two of the 64 rows and a drawing scenario is called once for each pair of
rows; the printed line is the one of the whole frame. Nothing is mapped below
the RAM, so a stack overflow locks the processor up and cannot pass unnoticed.

## The list

`scenarios.txt` is the only selection. `build.rs` puts it into the image, and
`check.sh` requires exactly these names from the target and the host. Each line
is a name and, optionally, the only backend that has the scenario, as in the
third argument of `../compare.sh`:

```text
line_plain
aa_pie floating-point
```

To add a scenario or a family, add its names. An unknown or repeated name is a
build error. The names are looked up while compiling, so only the listed
scenarios take flash. If the linker reports that `FLASH` overflowed, drop
variants of a path that is already covered, or build a second image.

### Covered

| Family | Paths |
|---|---|
| lines | line, markers and filled area, smoothed line, the four curve interpolations |
| bars | vertical and horizontal bars, negative values, box plot, error bars, heatmap |
| round | pie, donut, gauge (semicircle, quarters, circle, custom), scatter with every point shape and size scaling |
| data | ring buffer, every aggregation strategy, LTTB and uniform downsampling, streaming, logarithmic and custom scales, gradient and pattern fills, fluent builders, error text |
| interact | zoom, pan, limits, mapping, nearest point, animated values, keyframes, streaming animation, timing |

### Left out, with the reason

These paths have no scenario that passes here. Bytes are the deepest stack in a
run on the same machine with enlarged RAM, runner included; 15,840 are available.
It was measured with Rust 1.100.1 and is the same for all backends, except where
a range is given.

| Path | Scenarios | Reason |
|---|---|---|
| Stacked lines | `stacked_lines` | needs 23,900 bytes of stack: `Lockup` |
| Stacked bars | `stacked_bar_auto`, `stacked_bar_percent` | need 19,868 bytes of stack: `Lockup` |
| Animated line chart | `anim_line_frame` | needs 18,196 to 18,204 bytes of stack: `Lockup` |
| Animator over whole series | `anim_series` | needs 17,156 bytes of stack: `Lockup` |
| Animated bar chart | `anim_bar_frame` | fits, with 15,196 bytes, but prints `ok=0` |

- The first five scenarios hold several series or stacked layers of 256 points
  by value. This is the need of these scenarios, not the least the library needs.
- `anim_bar_frame` returns false if no pixel is lit after its call. With `band`
  it sees only two rows, and some pairs of rows are black in this picture. Its
  checksum and lit pixels match the host's. Once the scenario leaves that test to
  the caller, add its name to the list; only about 640 bytes of stack are then
  free.

`line_negative_uneven`, `bar_horizontal_auto`, `bar_vertical_percent`,
`bar_horizontal_negative`, `pie_3`, `pie_start_225`, `gauge_semi_low`,
`gauge_semi_full`, `gauge_quarters_low` and `gauge_quarters_mid` fit too. They
repeat a listed path with other inputs and are left out to keep flash free.

### Families not covered yet

The library has scenarios for **axes, grid and legend**
(`src/scenarios/axes.rs`), **anti-aliased drawing** (`aa.rs`, floating-point
only) and **dashboard** (`dashboard.rs`), but `scenarios.txt` lists none of them:
whether they fit has not been tried.

## check.sh

For each backend it removes the old image and host program, compiles this
repository's crates again and runs QEMU under a timeout. It fails on:

| Failure | What it looks like |
|---|---|
| Different, missing or additional scenario, no `END` | `DIFF` from `../compare.sh` |
| Listed scenario that the host does not have either | `required, but not in the host output` |
| Failed library call | `ok=0` in a `DIFF` line |
| Empty picture, on either side | `drew an empty picture` |
| Wrong backend | `... output has no line 'BEGIN backend=...'` |
| Panic or HardFault | `PANIC at <file>:<line>`, `PANIC HardFault pc=... lr=...` |
| Stack overflow | `Lockup`; QEMU is stopped as soon as it prints it |
| Hang | `timeout: QEMU did not end within ... s` |
| Build failure, also an image that does not fit | `the build failed` |

After a panic, a lockup or a hang, the scenario after the last `RUN` line is the
one to look at. Every backend runs even after a failure. Exit status: 0
everything matches; 1 any of these failures; 2 wrong usage or no usable QEMU.

| Variable | Meaning |
|---|---|
| `QEMU_SYSTEM_ARM` | the QEMU to use (default: on `PATH`) |
| `QEMU_TIMEOUT` | seconds one QEMU run may take (default 120) |
| `JOBS` | backends at the same time (default: one per core and per 1.5 GB of available memory) |
| `CARGO_TARGET_DIR` | where to build (default: `target/` here) |

Images are built in `target/image/<backend>`, host programs in
`target/host/<backend>`, and the outputs are in `target/out/<backend>`. A second
check in the same target directory waits for the first one.

`Cargo.lock` must hold the same versions of the shared dependencies as
`../Cargo.lock`. Otherwise the two sides are not the same code.

## selftest.sh

It requires that the unchanged image passes and that `check.sh` exits with 1 and
names the fault for each of these:

- images with a changed checksum, a missing scenario, a panic, a stack overflow
  and a hang (the `selftest-*` crate features, off by default), and a failed
  build next to old programs;
- a stand-in for QEMU that prints `Lockup` and stays;
- edited outputs, through `check.sh --judge`: an empty picture, a failed draw,
  another backend or a lost scenario on both sides, an additional scenario, and
  a missing `END` line on either side.

It uses the `integer-math` backend unless another one is named, and builds in
`target/selftest`.
