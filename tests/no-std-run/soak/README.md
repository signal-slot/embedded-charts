# Long streaming and animation run

embedded-charts is meant for devices that run for weeks. This crate runs one
long-lived set of its streaming and animation objects for 40 000 samples and
about 105 days of clock time, on the host and on an emulated processor, and
compares the two.

```sh
tests/no-std-run/soak/check.sh              # both maths backends, about a minute
tests/no-std-run/soak/check.sh --self-test  # the check notices injected faults
```

Needs `qemu-system-arm` and `rustup target add thumbv6m-none-eabi`.
`SOAK_TIMEOUT` is the time limit of each host or emulator run in seconds
(default 90). The script works from any directory. The backends, and the faulty
images of the self-test, run at the same time. Every run uses only binaries that
it has just built itself.

## What runs

`src/lib.rs` is the no_std library that both programs call. QEMU's mps2-an385
is a **Cortex-M3 that runs Cortex-M0 code** (`thumbv6m-none-eabi`): the
instructions are those of a Cortex-M0, the processor model is not. A pass is
not an on-board result, and the run times are not measurements.

- Every step feeds one sample of a seeded integer generator to
  `UnifiedStreamingBuffer`, `SlidingWindowSeries`, `StreamingDataPipeline` and
  its source, `StreamingChartManager` and `StreamingAnimator`.
- Every 50 steps a `LineChart` of the streamed window and an
  `AnimatedLineChart` of a `ChartAnimator` morph are drawn into a 128x96 frame.
- `TimeBasedProgress` (looping and one-shot) and `MultiStateAnimator` run over
  hundreds of cycles.
- The clock is a `ManualTimeProvider` and a tick-based `MonotonicTimeProvider`.
  It crosses the `u32` millisecond wrap in ordinary steps of 20 to 83 ms, in the
  third interval. From the fifth checkpoint on the device sleeps about three
  days after each checkpoint, so the clock wraps twice more, and a finished
  animation rests longer than half the clock's range.

Backends: floating-point (through the `no_std` feature) and integer-math
(without it). The library's `std` feature is never on, on the host either.
Integer overflow checks are on in both programs.

## Lines

| Line | Meaning |
|------|---------|
| `SOAK` | Parameters of the run |
| `CHECK` | Every 1000 steps: `frame` is the last picture, `frames` all pictures so far, `state` every step and the content of the objects, `lit` the pixels that are not black. `frames` and `state` keep a difference once it has happened, so the first differing line tells the interval in which it began |
| `FAULT` | An object differs from a simple model with a 64-bit clock. The comparison of the two sides cannot see a fault that both share, such as a wrong clock wrap; this can |
| `STACK` | Target only: the free stack, painted at the start, and the deepest use so far at each checkpoint |
| `END` | Totals |

The check fails on a failed build, a differing or missing line, a host
checkpoint that drew nothing (`lit=0`), a `FAULT`, a panic, a hard fault, a
timeout, and if the stack use at the last checkpoint is above that at the first.
The build stops if a backend feature does not select the maths backend of its
name. Expected lines come from the host build of the same commit; none are
stored.

`used` counts from the call of `soak::run`, so it includes this crate's own
locals, among them one 256-point series of about 2 KiB.

## Not covered

The soak run takes 40 000 steps and uses the step number as x, so it reaches
neither of the points below. The
[large-x finding](../findings/large-x/README.md) covers both, on the host only,
not on an emulator or a board.

- **Counter wrap:** the buffer's internal microsecond counter wraps at push
  4 294 968 (about 4.3 million samples). With each of the five maths backends,
  the finding pushed 4 394 968 samples and the wrap changed no result.
- **Large x:** for a `LineChart` without axes showing the last 64 samples, all
  five backends now draw the first wrong picture at x = 16 777 217. The earlier
  limits in the finding, 32 769 with `fixed-point` and 134 219 with
  `integer-math`, date from before `LineChart` mapped its data in `f32`, so the
  saturation of `integer-math`'s `Number` above 2 147 483
  (`src/math/mod.rs`) no longer limits this x.
