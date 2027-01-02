# Data sweep

Passes generated series through the data code of embedded-charts and compares
every result, bit for bit, between the host and two emulated processors. The
bits of NaN results are reported apart from the values.

| Machine | Code | Output and exit |
|---|---|---|
| host | this machine's target, library built without `std` | stdout |
| QEMU `mps2-an385` | `thumbv6m-none-eabi`; the emulated core is a Cortex-M3 running Cortex-M0 code | semihosting |
| QEMU riscv32 `virt`, `-bios none` | `riscv32imac-unknown-none-elf` | UART and test device |

An emulator pass is not a result from a board, and its run time is not a
measurement.

## Running

```sh
./check.sh                                  # all five maths backends, both machines
./check.sh fixed-point                      # one backend
./check.sh --trace "log-scale 3" libm-math  # every value of one case, three columns
./check.sh --self-test                      # prove that the check can fail
```

Host and target use the same backend, and neither the `std` nor the `no_std`
feature. Expected values come from the host program of the same run; none is
stored and no difference is tolerated.

| Status | Meaning |
|---|---|
| 0 | every bit matches |
| 1 | a value differs, a case is missing, or a run panicked, timed out or failed to build |
| 2 | the check cannot run (a program is missing, wrong arguments) |
| 3 | every value matches, but NaN results differ in their sign or payload bits |

Rust does not define the sign and payload bits of a NaN that arithmetic
produces, so status 3 is not a wrong value. It is still not a pass. Each such
case is listed in a `NANBITS` line, a case with another value in a `DIFF` line.
NaN against a number, zeros of different sign and `ok` against an error are
differences in value.

For every backend and target an `OKNAN` line counts the cases in which the
library returned a NaN as a value instead of an error, whether or not host and
target agree. It does not change the exit status.

**At present the check exits 0.** It exited 3 while the scales returned NaN for
some finite ranges
([`../findings/sweep-data.md`](../findings/sweep-data.md), fixed by `efd7eef`).

## Cases

```text
CASE lttb 7 ok 0123456789abcdef 0123456789abcdef 0
```

A line has the family, the case number, the result (`ok` or the error that ended
the case), two FNV-1a checksums over all returned values and a flag. The first
checksum is over their bits; the second counts every NaN as `f32::NAN` and
decides whether the values match. The flag is 1 if a returned value was NaN.
1320 cases run per backend and machine; fewer than 500 fail the check.

| Family | Library code |
|---|---|
| `ring` | `RingBuffer`: push, pop, extend, bounds, events, statistics, moving average, rate, downsampling |
| `mean`, `median`, `min-max`, `first`, `last`, `max`, `min` | `aggregate` with each strategy |
| `group-stats` | `calculate_group_stats` |
| `lttb`, `uniform` | `downsample_lttb`, `downsample_uniform` |
| `stream-buffer`, `pipeline` | `UnifiedStreamingBuffer`; `StreamingDataPipeline` with its sources |
| `bounds` | bounds of one and of several series, `nice_bounds`, padding |
| `log-scale`, `linear-scale` | `AxisScale`: transform, inverse, ticks, number format |

To add one, write its function in `src/families/` and list it in
`src/families/mod.rs`.

## Inputs

A fixed integer seed, the family and the case number select everything, so a case
does not depend on the others. Series have 0 to 64 points. The case number
selects the range of the values in turn: ordinary numbers, subnormals, very large
ones up to `f32::MAX`, one number and its nearest neighbours, any finite bit
pattern, and few whole numbers with many repeats.

No input is -0.0, infinite or NaN. Two differences with such inputs are known and
handled elsewhere, so they are kept out here:

- the sign of zero that `f32::min` and `f32::max` return for mixed zeros, in the
  bounds of the ring buffer and in `nice_bounds`;
- the sign bit of the NaN that the moving average computes from infinities.

A NaN that the library computes from the finite inputs does count.

## Requirements

- Rust targets `thumbv6m-none-eabi` and `riscv32imac-unknown-none-elf`
- `qemu-system-arm`
- `qemu-system-riscv32`

The last one is taken from `$QEMU_RISCV32` (or `$QEMU_SYSTEM_RISCV32`),
then `PATH`, then a copy unpacked in `$CONNECTED_DEPS_DIR/qemu-riscv32/root`
(without that variable: in `target/`). One counts only if it runs and has the
`virt` machine; a variable that names one that does not is an error. If none is
there, the script unpacks the package into that directory, which needs no root
(about 60 MB to download).
Ubuntu 26.04 has the program in the package `qemu-system-riscv`, older
releases such as 24.04 in `qemu-system-misc`.
It asks for the first and then for the second.

`QEMU_TIMEOUT` sets the seconds per run (default 60; a run takes about one).
