# Line, bar and pie on an emulated Cortex-M4 with FPU

The other emulator checks of this repository run soft-float code. This one
builds for `thumbv7em-none-eabihf` and runs on QEMU's `mps2-an386`
(Cortex-M4 with a single-precision FPU), so the library's `f32` arithmetic is
done by (emulated) FPU instructions.

It uses [`hardware/chart-bench`](../../../hardware/chart-bench) as
[`hardware/qemu-an505`](../../../hardware/qemu-an505) does: the
`frdm-mcxa153` profile, the 128x64 `FrameBuffer` and `NoProbe`. The image
runs `std` and 30 `run` commands (line and bar with `n` from 1 to 256, pies
with several `n` and `radius`), 33 `RUN` lines in all. `check.sh` compares
each whole line with the output of chart-bench's example `reference`, built
from the same commit and maths backend. No expected value is stored. The one
fixed number is `min_runs` in `check.sh`: at least 33 `RUN` lines must be
compared, so that commands lost from the image's list, and with that from both
sides, are noticed. Raise it when adding commands.

**An emulator pass is not an on-board result.** QEMU models the instruction
set, not a chip, and nothing here measures time: the durations `check.sh` and
cargo report are those of the host and are not measurements of a target.

## Run

```sh
rustup target add thumbv7em-none-eabihf
rustup component add llvm-tools      # llvm-objdump
# and qemu-system-arm

tests/no-std-run/an386/check.sh                 # all five backends
tests/no-std-run/an386/check.sh libm-math       # one of them
tests/no-std-run/an386/check.sh selftest        # the check notices failures
```

Each `RUN` line gives `MATCH` or `DIFF`, or `FAIL` when both sides agree on a
line without `ok=1`. Exit 0 means all match, 1 means a difference, a missing
line, too few lines, a failed draw, a panic, a hard fault, a timeout or a
failed build, and 2 means the check could not be set up. The backends run in
parallel, limited by cores and available memory (`JOBS` overrides this). The
header of `check.sh` lists the other environment variables. Build output goes
to `target/` here.

The check can be started from any directory. It ignores `CARGO_BUILD_TARGET`,
`RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS` and `CDPATH`, builds the host reference
for the host's triple by name, and removes the image and the host program
before building them, so that a file left by an earlier build is never run.

`selftest` builds the floating-point image five more times, each broken on
purpose by a `selftest-*` feature (panic, hard fault, endless loop, a changed
`RUN` line, a missing `RUN` line), and expects the check to fail with the
matching message. It then runs `selftest.sh`, which runs `check.sh` on a copy
of the tree (under `target/`): from `/` and from `hardware/frdm-mcxa153`, with
those environment variables set, with the image or host program left over from
an earlier build and the new one elsewhere or silent, with the pie commands
deleted, and with every draw reporting `ok=0`.

## That the FPU is used

- The image prints `CPACR`, `MVFR0`, `CPUID` and `CONTROL.FPCA` before and
  after the commands. `check.sh` requires that CP10 and CP11 are accessible
  (cortex-m-rt enables them for `eabihf` targets), that `MVFR0` reports an FPU
  and that `FPCA` is set at the end, which the CPU does on the first
  floating-point instruction.
- `check.sh` disassembles each image, prints a few of its FPU instructions
  and fails if it has none with `f32` operands.

## Memory map

From QEMU's [`hw/arm/mps2.c`](https://gitlab.com/qemu-project/qemu/-/blob/v8.2.2/hw/arm/mps2.c)
(`FPGA_AN386`): ZBT SSRAM1, 4 MB at `0x00000000`, holds the code and vector
table, and ZBT SSRAM2&3, 4 MB at `0x20000000`, the data.

## What this does not cover

- Only line, bar and pie with chart-bench's finite data. No NaN or infinity
  goes in.
- The images built at the time of writing have no `vsqrt` and no fused
  multiply-add (`vfma`, `vfms`), so hardware square roots and fused
  operations are not compared. (`vmla`, which they do have, rounds twice,
  like a multiply followed by an add.)
- The host side is a debug build, as chart-bench's documented reference
  command is. The image is a release build.
