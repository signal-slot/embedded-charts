# Data sweep

Passes generated series through the data code of embedded-charts and compares
every result, bit for bit, between the host and two emulated processors.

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
stored and no difference is tolerated. Exit status: 0 all cases are equal, 1 a
difference, a missing case, a panic, a timeout or a failed build, 2 the check
cannot run.

**At present the check fails**, because of the two faults described in
[`../findings/sweep-data.md`](../findings/sweep-data.md).

## Cases

```text
CASE lttb 7 ok 0123456789abcdef
```

A line has the family, the case number, the result (`ok` or the error that ended
the case) and the FNV-1a checksum over the bits of all returned values. 1320
cases run per backend and machine; fewer than 500 fail the check.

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
- `qemu-system-riscv32`, from `$QEMU_RISCV32` or `PATH`. Otherwise the check
  unpacks Ubuntu's `qemu-system-misc` (57 MB, no root needed) into
  `$CONNECTED_DEPS_DIR/qemu-system-misc`, or into `target/` without that
  variable, and uses it again later.

`QEMU_TIMEOUT` sets the seconds per run (default 60; a run takes about one).
