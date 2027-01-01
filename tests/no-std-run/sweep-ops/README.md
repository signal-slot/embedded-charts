# Operation sweep

Runs generated sequences of operations on the stateful types of embedded-charts
and looks at the whole state after each operation. Two comparisons:

- **`check.sh`**: every sequence gives the same result on the host and on two
  emulated processors, for all five maths backends.
- **`cargo test`**: on the host, the ring buffer and the streaming buffer do what
  a simple model built on std collections does, after every operation.

| Machine | Code | Output and exit |
|---|---|---|
| host | this machine's target, library built without `std` | stdout |
| QEMU `mps2-an385` | `thumbv6m-none-eabi`; the emulated core is a Cortex-M3 running Cortex-M0 code | semihosting |
| QEMU riscv32 `virt`, `-bios none` | `riscv32imac-unknown-none-elf` | UART and test device |

An emulator pass is not a result from a board, and its run time is not a
measurement.

## Running

```sh
./check.sh                              # all five maths backends, both machines
./check.sh fixed-point                  # one backend
./check.sh --self-test                  # prove that the check can fail
./check.sh --trace "ring 7" libm-math   # the operations of one sequence
cargo test --features libm-math         # the models; --nocapture shows findings
```

Host and target use the same backend, and neither the `std` nor the `no_std`
feature. Expected values come from the host program of the same run; none is
stored. Exit status of `check.sh`: 0 all sequences are equal, 1 a difference or
a failed run, 2 the check cannot run.

## Sequences

```text
CASE ring 7 seed=28782c9a9d19f956 ops=87 sum=2990415aecc2f2df
```

A line has the type, the number of the sequence, its seed, the number of
operations (50 to 200) and a checksum over everything that the operations
returned and the state showed after each of them. 120 sequences run per type;
fewer than 100 fail the check.

| Type | Library type | Operations |
|---|---|---|
| `ring` | `RingBuffer`, capacity 0 to 16, all overflow modes | push, push_point, extend, pop, clear, reset_stats, moving average, recent, downsample, find; peek, order, bounds, rate, counters and events after each |
| `stream-buffer` | `UnifiedStreamingBuffer`, capacity 0 to 24 | push with and without time, clear, new config, reset |
| `source` | `StreamingDataSource` | update, set state, reset |
| `pipeline` | `StreamingDataPipeline` | add a source in both ways, operate a source, update, reset |
| `manager` | `StreamingChartManager` | add a chart, update, restart |
| `value-animator` | `ChartAnimator` of `f32`, `Point2D`, `IntPoint` and a `Vec` | new target, new states, easing, progress |
| `multi-state` | `MultiStateAnimator` | add a keyframe, clear, progress |
| `stream-animator` | `StreamingAnimator` | push one or many, progress, smoothing, update, clear |
| `time-based` | `TimeBasedProgress` | clock forward, backward and across its wrap, new duration, loop, reset |
| `viewport` | `DataViewport` | zoom, zoom at a pixel, pan, pan by pixels, zoom limits, reset, another plot area |

The number selects the values in turn: quarters, very few different ones, one
number and its neighbours, any bit pattern, and the limits of `f32`. Infinities
and NaN are included.

**Every NaN counts as one value, and both zeros count as one value.** Their bits
are known to differ between processors, see
[`nan-bits.md`](../findings/nan-bits.md) and
[`zero-sign.md`](../findings/zero-sign.md).

The neighbouring checks do something else: `sweep-data` mostly fills objects in a fixed
order and only with finite numbers, `sweep-view` makes 4 to 16 viewport calls
within ordinary bounds, and `soak` runs one fixed loop for a long time.

## When a sequence differs

The type and the number give the seed, and the seed gives the whole sequence, so
it is the same in every run and does not depend on other sequences.

- **Between host and target**: `check.sh --trace "TYPE NUMBER" BACKEND` prints
  the operations up to the first value that differs, and that value on both
  sides. Shorten the list by hand from there. All values are in
  `target/results/trace/`.
- **Between library and model**: the test prints the seed and a list of
  operations that a shrink loop has already shortened.

## The models

`tests/model/` has them, written from the documentation of the two types.
`cargo test` runs 1200 sequences of each, the first 120 of which are those of
`check.sh`. To prove that the comparison works, each operation and rule of the
models is also changed once (`CHANGES`), and every such change must be noticed.

Two rules changed in the library on purpose, and the models follow them without
a tolerance:

- `RingBuffer::moving_average` adds the values in units of 1/128 of the last bit
  of the largest one, cuts off what is below the unit, and rounds the mean to
  the nearest `f32`. So the mean of `-f32::MAX`, `f32::MAX` and 100 is 0.
- `UnifiedStreamingBuffer::update_config` drops the bounds when it switches
  `auto_scale` off and calculates them at once when it switches it on.

Where the documentation is silent, the models follow the library: `clear` keeps
the peak of the memory statistics, and a removed NaN counts as lying on a NaN
bound.
The latency and the update rate are not compared, because the library has no
clock for them.

Known contradictions with the documentation do not fail the test. It accepts the
documented behaviour as well, so a fix does not break it. `--nocapture` lists
how often each was seen:

- `no BoundsChanged when ...` (three cases): the `known:` tests in
  `tests/ring_buffer_bounds_events.rs` of the main package;
- `dropped_points stays 0`: [`../findings/sweep-ops.md`](../findings/sweep-ops.md).

## What fails the check

A changed value, a missing or extra sequence, a type that got lost (on both
sides too: `check.sh` has its own list), a sequence of the wrong length, another
maths backend than asked for, a second one or `std` beside it, a panic, a timeout
and a failed build. A sequence also panics if none of its operations changed the
object: operations that do nothing on both sides would give equal checksums.
Programs of earlier builds are deleted before each build. `--self-test` proves
each of them except the extra sequence, the wrong length, the second backend and
the operations without effect.

To add a type, implement `Subject` for it in `src/types/`, list it in
`src/types/mod.rs` and add its name to `types` in `check.sh`.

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

`QEMU_TIMEOUT` sets the seconds per run (default 120; a run takes a few).
