# riscv32 virt: every scenario against the host

**No differences.** With all five maths backends, every scenario printed the
same line on the emulated target as on the host. There was no `DIFF` line, no
panic, no trap and no timeout. So there is no entry below, no proposed patch,
and no directory `findings/riscv-virt/` with failing examples.

- Commit: `256125ab`, `src/` and `tests/no-std-run/` unchanged
- Target: `riscv32imac-unknown-none-elf` code (no FPU) on QEMU's riscv32 `virt`
  machine. It is an emulator result, not an on-board one.
- QEMU 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)
- Host: x86_64-unknown-linux-gnu; rustc 1.101.0 for both sides, release builds

This file is a record. No check reads it, and nothing is tolerated here.

## Run

```sh
bash tests/no-std-run/riscv-virt/check.sh
```

Exit status 0. Its summary lines:

```text
== all 129 scenarios match     (floating-point)
== all 119 scenarios match     (libm-math)
== all 119 scenarios match     (fixed-point)
== all 119 scenarios match     (integer-math)
== all 119 scenarios match     (cordic-math)
Summary:
  floating-point  PASS
  libm-math       PASS
  fixed-point     PASS
  integer-math    PASS
  cordic-math     PASS
Wall time: 222.191 s
```

| Backend | Scenarios | Differences | QEMU run (emulator time) |
|---|---|---|---|
| `floating-point` | 129 | 0 | 0.507 s |
| `libm-math` | 119 | 0 | 0.263 s |
| `fixed-point` | 119 | 0 | 0.152 s |
| `integer-math` | 119 | 0 | 0.333 s |
| `cordic-math` | 119 | 0 | 0.801 s |

Emulator times say nothing about a processor. The wall time includes ten builds
from empty target directories, four backends at a time on four cores, and the
download of QEMU.

`floating-point` has ten scenarios more: the anti-aliased ones (`aa_*`), which
exist only with that backend.

## Why the pass is not an empty one

- `riscv-virt/selftest.sh` passed with `floating-point`: an image with a panic, a
  trap, a hang, a changed checksum or a missing scenario fails the check, and an
  old image or host program is not run.
- The host program does not use `std` maths. `cargo tree` shows `embedded-charts`
  on the host with the one named backend and without its `std` feature, for each
  of the five.
- Two more QEMU runs of each image gave the same bytes as the first, so no
  result depended on the run.
- No drawing scenario left an empty frame, and every scenario reports `ok=1`. In
  each backend only `agg_max` and `agg_minmax` share a checksum, and the library
  defines `MinMax` as `Max`.
- `riscv-virt/Cargo.lock` holds every package of `../Cargo.lock` in the same
  version.

## What this run cannot show

- **NaN bits.** RISC-V returns the canonical NaN `7fc00000` where x86_64 makes
  `ffc00000`. `DataSum::f32` in `tests/no-std-run/src/hash.rs` adds every NaN as
  one value, because Rust does not specify the bits of a computed NaN, so this
  check does not report it. Known calls: [sweep-data.md](sweep-data.md), which
  was run on this target, and [nan-bits.md](nan-bits.md).
- **Sign of zero.** The checksum does tell `0.0` from `-0.0`, but no scenario
  showed a difference. The known calls that do on thumbv6m are in
  [zero-sign.md](zero-sign.md); they were not run on this target, here or there.
- **Other inputs.** The scenarios use fixed inputs. The seeded sweeps and
  [extreme.md](extreme.md) cover others.
- **Small memory.** The image has 8 MiB for data and stack, so a stack that is
  too small for an MCU would not show.
