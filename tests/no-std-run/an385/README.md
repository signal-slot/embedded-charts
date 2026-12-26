# no-std-run on QEMU mps2-an385

Runs every scenario of [`tests/no-std-run`](../README.md) as
`thumbv6m-none-eabi` (Cortex-M0/M0+) code on QEMU's `mps2-an385` machine and
compares each line with the host program, built from the same source tree with
the same maths backend. No expected value is stored, and no difference is
tolerated. The scenarios come from the library's registry, so a new one needs no
change here.

```sh
bash tests/no-std-run/an385/check.sh                        # all five backends
bash tests/no-std-run/an385/check.sh fixed-point libm-math  # only these
bash tests/no-std-run/an385/selftest.sh                     # proves that the check can fail
```

## What a pass does not mean

- **The processor is a Cortex-M3 that executes Cortex-M0 code.** The image is
  built for ARMv6-M, so it runs the instructions and the soft-float and division
  routines that a Cortex-M0 would run. It does not prove Cortex-M0 fault
  behaviour: a Cortex-M3 accepts, for example, unaligned word accesses, which
  fault on a Cortex-M0.
- **The machine has 4 MiB for code and 4 MiB for data and stack**, and the image
  may use all of it. A pass does not prove that a chart fits a small MCU. For
  stack use see `tests/stack-usage*`.
- **Emulator times are not measurements.** The run times that `check.sh` prints
  say how long the check takes, nothing about a processor.
- It is not an on-board result.

## check.sh

For each backend it builds the image and the host program in release, runs QEMU
under a timeout and calls `../compare.sh`, which prints `MATCH` or `DIFF` per
line. A build failure, a timeout and a QEMU error are `DIFF` lines too. Every
backend runs even after a failure, and its report is printed in one piece.

Exit status: 0 everything matches; 1 a difference, panic, timeout, QEMU error or
failed build; 2 wrong usage or no usable QEMU.

| Variable | Meaning |
| --- | --- |
| `QEMU_SYSTEM_ARM` | the QEMU to use |
| `QEMU_TIMEOUT` | seconds one QEMU run may take (default 300) |
| `JOBS` | backends at the same time (default: one per core and per 1.5 GB of available memory) |

Without `QEMU_SYSTEM_ARM` it takes `qemu-system-arm` from `PATH`, or else unpacks
the distribution's packages into `$CONNECTED_DEPS_DIR` (`target/deps` if unset;
Debian and Ubuntu, no root needed).

Each backend has its own directory, `target/<backend>/`, with the two outputs in
`target.txt` and `host.txt`. Do not run the script twice at the same time for the
same backend.

## selftest.sh

Builds images with a fault and requires that `check.sh` exits with 1 and names
the fault. The faults are crate features that are off by default:

| Feature | Fault |
| --- | --- |
| `selftest-panic` | the second scenario panics |
| `selftest-hang` | the second scenario never returns (run with a 5 s timeout) |
| `selftest-checksum` | the first checksum has a changed digit |
| `selftest-missing` | the first scenario is left out |

It uses the `integer-math` backend unless another one is named. It still works
if that backend has a real difference: it looks for lines that a clean run did
not print.

## The image

- `memory.x`: code at `0x00000000` (ZBT SSRAM1), data and stack at `0x20000000`
  (ZBT SSRAM 2&3), from the memory map in QEMU's `hw/arm/mps2.c`.
- `build.rs` passes the linker script, so the crate needs no `.cargo/config.toml`,
  but it must be built with `--target thumbv6m-none-eabi`.
- A panic prints `PANIC at <file>:<line>`, a HardFault `PANIC HardFault pc=...
  lr=...`. Both end QEMU with exit status 1.
- `Cargo.lock` must hold the same versions of the shared dependencies as
  `../Cargo.lock`. Otherwise the two sides are not the same code.
