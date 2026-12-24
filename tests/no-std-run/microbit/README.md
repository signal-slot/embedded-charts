# Line, bar and pie on QEMU's Cortex-M0 model

`check.sh` runs the drawing commands of `hardware/chart-bench` on QEMU's
`microbit` machine and compares every result line with a host build of the same
commit and maths backend, for all five backends.

**This is an emulator pass, not an on-board result. No time taken here is a
measurement:** QEMU does not model the processor's timing, and the lines carry
`cycles=- us=-`.

## Why this machine

The other emulator checks for `thumbv6m-none-eabi` use `mps2-an385`, a
Cortex-M3. It accepts what a Cortex-M0 faults on, such as an unaligned load.
`microbit` is an nRF51822 with a Cortex-M0 model, and it is small:

| Memory | Address | Size |
|---|---|---|
| Flash | `0x00000000` | 256 KiB |
| RAM | `0x20000000` | 16 KiB |

These are the sizes QEMU gives the machine (`info mtree -f` in its monitor,
read with QEMU 8.2.2). `memory.x` uses exactly them; do not enlarge them there.
If a backend stops fitting, that is a finding.

`memory.x` puts 14 KiB of stack at the bottom of RAM and 2 KiB for static data
above it. Nothing is mapped below the RAM, so a stack overflow faults instead of
overwriting the frame buffer unnoticed. If the linker reports that `RAM`
overflowed, the static data needs more than its 2 KiB: move the split, and keep
the sum at 16 KiB.

## Running it

```sh
tests/no-std-run/microbit/check.sh                 # all five backends
tests/no-std-run/microbit/check.sh integer-math    # one or more of them
tests/no-std-run/microbit/check.sh --self-test     # proves that the check fails
```

It needs `qemu-system-arm` and the Rust target `thumbv6m-none-eabi`.
`QEMU_TIMEOUT` is the limit for one run in seconds (default 60). `JOBS` limits
how many compilers or runs work at a time; the default follows from the cores
and the free memory.

The commands are the lines of `commands.txt`. The image contains that file and
`check.sh` reads it for the host, so both always run the same list. The board
profile is `frdm-mcxa153`, with its 128x64 one-bit frame buffer (1 KiB). The
host lines come from chart-bench's example `reference`. No expected value is
stored. `check.sh` wants at least as many `RUN` lines as these commands print
today (`min_runs`), so that a lost command fails: raise it when you add one.

The image and the host program of the last build are removed before each build,
so a build that puts its result elsewhere fails instead of testing old files.
The script unsets `CARGO_BUILD_TARGET`, `RUSTFLAGS`,
`CARGO_ENCODED_RUSTFLAGS` and `CDPATH`.

## Output

- `MATCH <backend> <fields>` or `DIFF ...` for each `RUN` line. Compared are
  `name kind n radius ok draw fnv lit`; `draw` is the checksum of the draw
  calls, `fnv` the one of the frame and `lit` the number of set pixels.
- `SIZE <backend> flash= static= stack= stack_free=`, in bytes, from the image
  itself: used flash, static RAM (with the frame buffer), the deepest stack
  over all commands, and the stack that was never written. It is the stack of
  this image, not of a board firmware.

The exit code is 1 on a difference, a missing line, a draw that failed on both
sides, a panic, a fault, a timeout or a failed build, and 2 when the check could
not run.

| Failure | What it looks like |
|---|---|
| Panic | `PANIC <message>` with file and line |
| Fault | `HARDFAULT pc=... lr=...`; look the address up with `addr2line` |
| Stack overflow | QEMU aborts with `Lockup`, because the fault handler has no stack either |
| Does not fit | the linker names the region and the number of bytes |

`--self-test` builds images with a panic, an unaligned load, an endless
recursion and an endless loop (the `inject-*` features), and edits the output of
a good run: each compared field, a missing `RUN` line, a missing `END`, another
backend and no output. It also deletes a command from both sides, cuts the log
inside its `SIZE` line, and lets a build that writes nothing find the files of
an earlier one. Each must fail, for the expected reason.
