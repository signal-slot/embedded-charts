# no-std-run as Cortex-M3 code

Builds the image of [`../an385`](../an385/README.md) for
`thumbv7m-none-eabi`, runs it on QEMU's `mps2-an385` and compares every line
with the host program of the same source tree and maths backend, through
`../compare.sh`. The crate, the scenarios and the feature choice are those of
`../an385`; there is no second crate. No expected value is stored.

```sh
bash tests/no-std-run/an385-v7m/check.sh                        # all five backends
bash tests/no-std-run/an385-v7m/check.sh fixed-point libm-math  # only these
bash tests/no-std-run/an385-v7m/check.sh --compare-only         # outputs of the last run
bash tests/no-std-run/an385-v7m/selftest.sh [backend]           # does the check fail when it must
```

## What this proves beyond the thumbv6m run

The `../an385` run executes ARMv6-M code on a Cortex-M3. Firmware for a real
Cortex-M3 is built for `thumbv7m-none-eabi`, which is different machine code:

- Thumb-2 instead of Thumb-1, so other register use and instruction selection;
- hardware division (`udiv`, `sdiv`) and long multiplication (`umull`, `smull`,
  `umlal`) where ARMv6-M calls routines such as `__aeabi_uidiv`, `__aeabi_idiv`
  and `__aeabi_lmul`;
- the soft-float and 64-bit division routines that both still call are compiled
  for ARMv7-M.

A match says that this code computes the same results as the host. The script
reads each image's ELF attributes and fails unless they say ARMv7-M
(`Tag_CPU_arch: v7`, profile Microcontroller).

## What a pass does not mean

It is not an on-board result and says nothing about timing. The machine has
4 MiB of code and 4 MiB of data memory, so a pass does not show that a chart
fits a small MCU. It does not cover `thumbv7em` (DSP instructions or an FPU).

## Script

Exit status: 0 everything matches; 1 a difference, panic, timeout, QEMU error,
failed build or an image that is not ARMv7-M; 2 wrong usage or a missing tool.

It needs `readelf` and QEMU: `QEMU_SYSTEM_ARM`, `qemu-system-arm` on `PATH`, or
the copy that `../an385/check.sh` unpacks into `$CONNECTED_DEPS_DIR`.
`QEMU_TIMEOUT` (seconds per run, default 300) and `JOBS` work as in `../an385`.
The script adds the Rust target with `rustup` if it is missing. It deletes the
image and the host program before each build and fails if the build does not
make them again, and it ignores the caller's `CARGO_BUILD_TARGET`, `RUSTFLAGS`
and `CARGO_ENCODED_RUSTFLAGS`. Build trees and
captured outputs are in `target/<backend>/` here. Do not run the script twice at
the same time for the same backend.

`selftest.sh` (default backend: `integer-math`) needs a clean run that passes.
It then requires `check.sh` to fail, with the matching message, on a panic, a
hang (5 s timeout), a changed checksum and a missing scenario, using the faulty
images of `../an385` (`AN385_SELFTEST`, built in `target/selftest-<backend>/`),
and on a host program and an image left from an earlier build. The last two
cases change a copy of the sources under `target/`.
