# Data and scale code on an emulated Cortex-M33 with FPU

Builds the library for `thumbv8m.main-none-eabihf` and runs it on QEMU's
`mps2-an505`, a Cortex-M33 with a single-precision FPU, so that `f32`
arithmetic, comparison and conversion are done by (emulated) FPU instructions
instead of the software floating-point library.

One program is built twice, for the image and for the host, from the same
source and with the same maths backend, never with the `std` feature. It prints
one `CASE` line per case: name, result, number of values and their checksum
(NaNs count as equal, `0.0` and `-0.0` do not). `check.sh` compares the lines.
No expected value is stored.

The cases (`src/cases.rs`): ring buffer statistics, bounds, averages and
downsampling, every aggregation strategy, LTTB and uniform downsampling, the
streaming buffer and pipeline, nice bounds, linear and logarithmic scales, axis
transforms and ticks, and one frame each of scatter, gauge, heatmap, box plot
and curve.

**An emulator pass is not an on-board result**, and the time `check.sh` reports
is that of the host.

## Run

```sh
rustup target add thumbv8m.main-none-eabihf
rustup component add llvm-tools      # llvm-objdump
# and qemu-system-arm

tests/no-std-run/an505-fpu/check.sh                 # all five backends
tests/no-std-run/an505-fpu/check.sh libm-math       # one of them
tests/no-std-run/an505-fpu/check.sh selftest        # the check notices failures
```

Exit 0 means all lines match, 1 a difference or failure, 2 that the check could
not be set up. The header of `check.sh` lists the environment variables.

`selftest` breaks the image on purpose (a changed checksum, a missing line, a
panic, an endless loop) and expects the check to fail with the matching message.

## That the FPU is used

- For `eabihf` targets cortex-m-rt's `Reset` sets CP10 and CP11 in `CPACR`
  just before it branches to `main`. The image prints `MVFR0` (is there an
  FPU), `CPACR` (is it enabled) and `CONTROL.FPCA` (has it been used) before
  and after the cases, and `check.sh` checks them. `FPCA` can already be 1 in
  the first line: the compiler may save FPU registers on entry to a function.
- `check.sh` counts the FPU instructions in the disassembly and fails if there
  are none.
- By hand: with `-global iotkit.CPU0_FPU=off` added to the QEMU command the
  image ends in a hard fault.

## Known differences

Two are printed as `INFO` lines, for host and image, and not compared:

- `zero_sign`: `f32::min` and `f32::max` may return either zero. This affects
  the bounds of a ring buffer and `nice_bounds`.
- `nan_sign`: the sign bit of the NaN that `inf + -inf` gives in
  `moving_average`. `Median` orders by `total_cmp`, so the sign can change its
  result.

Both depend on the processor and on the compiler's choice of instructions.

## Memory map

As in [`hardware/qemu-an505`](../../../hardware/qemu-an505): code in SSRAM1 at
`0x10000000`, data in SSRAM2/3 at `0x38000000` (secure aliases).
