# Samples arrive in an interrupt while a chart is drawn

A typical program takes samples in a timer interrupt and draws in its main
loop. This crate does that on two emulated processors and compares every
picture with the host.

```sh
tests/no-std-run/interrupts/check.sh              # all backends, both machines
tests/no-std-run/interrupts/check.sh --self-test  # the check notices injected faults
```

Needs `qemu-system-arm`, `flock` and
`rustup target add thumbv6m-none-eabi thumbv7em-none-eabihf`. The script works
from any directory. `INTERRUPTS_TIMEOUT` is the time limit of each host or
emulator run in seconds (default 60). Exit 0: all equal; 1: a failure; 2: the
check could not be set up. A second `check.sh` started in the same checkout,
with or without `--self-test`, says that it waits and starts when the first one
has ended; the limits do not count that time.

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and
`cargo test` work in this directory, for the host and with `--target` for both
targets (`cargo test --no-run` there). The crate has no tests, so `cargo test`
compiles neither the library nor the program; clippy and the check do.

| QEMU machine | Code | Meaning |
| --- | --- | --- |
| `mps2-an385` | `thumbv6m-none-eabi` | A **Cortex-M3 that runs Cortex-M0 code**: the instructions are those of a Cortex-M0, the processor model is not |
| `mps2-an386` | `thumbv7em-none-eabihf` | A Cortex-M4 with its FPU on |

Both run with all five maths backends.

**A pass is not an on-board result.** QEMU models the instruction set, not a
chip, and nothing here measures time or interrupt latency.

## What runs

- The SysTick handler computes the next sample from a fixed integer and `f32`
  formula and pushes it into a `RingBuffer` and a `UnifiedStreamingBuffer`. Both
  are in a `critical_section::Mutex`. The formula keeps an `f32` state, so one
  wrong or lost sample changes all later ones.
- The main loop waits for a new sample, copies both buffers inside a critical
  section, and outside it draws a `LineChart` of the ring buffer and a `BarChart`
  of the streaming buffer into one 128x96 frame. It does this 100 times.
- `src/lib.rs` has everything that both sides share, and compile-time assertions
  that the buffers, the series, the charts and their configuration are `Send`. A
  type that loses `Send` stops the build with its name.

## Lines

| Line | Meaning |
| --- | --- |
| `START` | Maths backend, number of frames, capacity of the buffers |
| `FRAME` | `samples` taken when the data was copied, checksum of the copied `data`, checksum of the picture (`sum`), pixels that are not black (`lit`) |
| `DURING` | Target only: `interrupts` that arrived while this frame was drawn, and in how many of them the FPU saved the registers of the drawing code (`fpu`) |
| `END` | The run is complete |

If `data` is equal and `sum` is not, the drawing went wrong. If `data` differs,
the samples or the buffers did.

## Why the host replays the sample counts

How many samples a frame contains depends on how many instructions the drawing
takes, and so on the target, the maths backend, the compiler and the commit. It
also differs a little between two runs of the same image. The host cannot know it
in advance. So the host program reads the `samples` values,
and nothing else, from the target's output. It takes exactly as many samples
with the same code, in one thread and without interrupts, and prints the lines
that the target should have printed. No checksum is stored.

The check trusts these counts only as far as it must: they have to rise with
every frame, and by at least the interrupts counted during the drawing before.
Both buffers also count their pushes, and a difference is a panic.

## When the check fails

A differing or missing line, a panic, a hard fault, an output that ends early, a
timeout, a failed build, an empty picture, and fewer than 50 different pictures.
Also if fewer than 90 of 100 frames had an interrupt while they were drawn,
because then the run proves nothing. On the `mps2-an386`, the FPU must also have
saved registers in as many frames.

`--self-test` builds one faulty image after the other and expects the matching
message for each: a changed checksum, a lost frame, no interrupts during drawing (on both
machines), a panic, a hard fault, an early end, an endless loop, and an FPU that
does not save its registers (next section).

## The FPU

On the `mps2-an386` the handler uses the FPU while the drawing code does. The
processor reserves space for the drawing code's FP registers when the interrupt
starts and saves them at the handler's first FP instruction. The handler looks at
that state (`FPCCR.LSPACT`) before and after it takes the sample; `fpu` counts
the interrupts in which the save happened.

The self-test's `fpu` fault turns this saving off (`FPCCR.ASPEN` and `LSPEN`).
Pictures then differ, although the samples are still right. So the interrupts do
hit code with live FP registers, and the comparison would show a lost FPU state.

## The emulated clock

QEMU runs with `-icount shift=4`: its clock advances 16 ns per instruction.
Without that option it follows the host's clock, and the emulator draws a whole
frame between two interrupts: in a trial only the first frame had any. The number
of interrupts per frame then also hardly depends on how fast or busy the machine
is that runs the check.

Two runs are still not identical: 40 runs of one image gave 16 different lists of
counts, a few interrupts apart. Every run is a new sample of the places where an
interrupt can stop the drawing code.

## Not covered

- Drawing inside an interrupt handler, nested interrupts and priorities.
- Reading the buffers without a critical section, which the types do not allow.
- Line and bar charts only, without axes, grid or smoothing. They make little use
  of the functions in which the maths backends differ.
