# All scenarios on QEMU's Cortex-M0 model

`check.sh` runs every scenario of [`tests/no-std-run`](../README.md) on QEMU's
`microbit` machine and compares each line with the host program, built from the
same source tree with the same maths backend, without `std` maths. It does so
for all five backends. No expected value is stored, and the scenarios come from
the library's registry, so a new one needs no change here.

```sh
bash tests/no-std-run/m0-full/check.sh                        # all five backends
bash tests/no-std-run/m0-full/check.sh fixed-point libm-math  # only these
bash tests/no-std-run/m0-full/selftest.sh                     # proves that the check can fail
```

It needs `qemu-system-arm` (tried with 8.2.2) and the Rust target
`thumbv6m-none-eabi`.

## Cortex-M0 instruction set, not microbit memory

The processor is a real Cortex-M0 model, which faults on what a Cortex-M0 faults
on, such as an unaligned load. The other checks for `thumbv6m-none-eabi` that
use `mps2-an385` run the code on a Cortex-M3, which does not.

The memory is **not** that of a micro:bit. The machine has 256 KiB of flash and
16 KiB of RAM; `check.sh` enlarges them, and `memory.x` uses the enlarged sizes:

```text
-global nrf51-soc.flash-size=4194304    4 MiB at 0x00000000
-global nrf51-soc.sram-size=262144      256 KiB at 0x20000000: 192 KiB stack, 64 KiB static data
```

So a pass says **nothing about whether a chart fits a small microcontroller**.
The 16 KiB frame buffer alone would fill the real RAM. For a check with the real
size see [`../microbit`](../microbit/README.md), which draws less.

**An emulator pass is not an on-board result.** It says nothing about timing
(the times printed are how long the check takes) or about display drivers.

## check.sh

For each backend it removes the old image and host program, compiles this
repository's crates again, runs QEMU under a timeout and calls `../compare.sh`,
which prints `MATCH` or `DIFF` per line. It also requires both outputs to name
the requested backend, and the host to have run at least one scenario. The
number of scenarios is the one in the host output. Every backend runs even after
a failure.

| Failure | What it looks like |
|---|---|
| Different or missing scenario, no `END`, no scenario | `DIFF` from `compare.sh` |
| Wrong backend | `... output has no line 'BEGIN backend=...'` |
| Panic | `PANIC at <file>:<line>` |
| HardFault | `PANIC HardFault pc=... lr=...`; look the address up with `addr2line` |
| Stack overflow | `Lockup`; QEMU is stopped as soon as it prints it |
| Hang | `timeout: QEMU did not end within ... s` |
| Build failure | `the build failed` |

Exit status: 0 everything matches; 1 any of the failures above; 2 wrong usage or
no usable QEMU.

| Variable | Meaning |
|---|---|
| `QEMU_SYSTEM_ARM` | the QEMU to use (default: on `PATH`) |
| `QEMU_TIMEOUT` | seconds one QEMU run may take (default 120) |
| `JOBS` | backends at the same time (default: one per core and per 1.5 GB of available memory) |
| `CARGO_TARGET_DIR` | where to build (default: `target/` here) |

Each backend has its own directory, `target/<backend>/`, with the outputs in
`target.txt` and `host.txt`. Do not run the script twice at the same time with
the same target directory.

`Cargo.lock` must hold the same versions of the shared dependencies as
`../Cargo.lock`. Otherwise the two sides are not the same code.

## selftest.sh

Runs a clean image, then images with one fault each, and requires that
`check.sh` exits with 1 and names the fault: a changed checksum, a missing
scenario, a panic, a stack overflow (lockup), a hang, no scenario, no `END`
line, a wrong backend and a failed build. The faults are the `selftest-*` crate
features, off by default. A last case replaces QEMU by a script that prints
`Lockup` and stays, to show that the check does not wait for the timeout.

It uses the `integer-math` backend unless another one is named.
