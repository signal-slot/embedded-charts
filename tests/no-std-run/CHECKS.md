# Emulator checks: what each proves and how to run it

Observed on `main` at `7ee0967a` (2027-01-01). Statuses and times go out of date;
the scripts and the linked READMEs are the reference.

**An emulator pass is not an on-board result, and no time on this page is a
measurement of the library.** Unless a row says otherwise, a pass means that the
emulated program and a host program, built from the same tree with the same maths
backend, printed the same results. No expected value is stored, except where a
check names a file (`expected.txt`, `budgets.txt`) or a list of known faults.

## Where to start

| Exit status | Meaning |
|---|---|
| 0 | pass |
| 1 | a difference or failure (also a timeout or failed build in most checks) |
| 2 | wrong usage, missing tool or input that does not apply: nothing was proved |
| 3 | every value matches, only NaN bits differ (`maths`, `sweep-data`, `esp32-sweeps`) |

**Not green on this tree.** These are the statuses to expect until someone changes
the cause; anything else is news.

| Check | Status | What the output said |
|---|---|---|
| `maths` | 3 | NaN bits differ, every value matches |
| `platform` | 1 | two `line` groups fail on `CortexM0Platform`: a library finding ([README](platform/README.md)) |
| `sweep-place` | 1 (self-test 1) | `floating-point` only: `moved smoothed_line 16` has 27 wrong pixels where 25 are stored, and `moved smoothed_line 18` fails a property it was not listed for. Other backends pass. |
| `stack` | 1 (self-test 1) | 22 `FAIL` lines, operations over their budget; the self-test stops because the unchanged check fails |
| `sweep-ops` model test | 101 | `ring_buffer_follows_the_model` and `streaming_buffer_follows_the_model` fail on `moving_average` |
| `guide-blocks` | 1 | the two `README.md` blocks that call `println!` do not link |
| `guide-blocks --patched` | 2 | `README.md.patch` no longer applies |
| `qemu-esp32-m5stack --patched` | 2 | `esp-hal-1.3.patch` no longer applies; the unpatched check passes |

## I changed X, run Y

Run the quick ones first. Paths are check names from the tables.

| Changed | Run |
|---|---|
| anything in `src/` | `host`, `an385`, `riscv-virt`, then the rows below that fit |
| a chart type's drawing | `an385`, `sweep-charts`, `sweep-place`, `colours`, `extreme` |
| anti-aliasing, gradient or pattern fills | `sweep-aa`, `an385`, `esp32-sweeps` |
| maths backends (`src/math`) | `maths`, `an385`, `sweep-data`, `no-backend`, and `an505-fpu`, `sweep-fpu` for hard float |
| data structures, aggregation, streaming, scales | `sweep-data`, `sweep-ops` (both commands), `an505-fpu`, `soak` |
| axes, grid, legend, dashboard, interaction | `sweep-view`, `sweep-style`, `an385` |
| themes, colours, time, presets, text | `sweep-style`, `colours` |
| `src/platform` | `platform` |
| error handling of draw calls | `draw-fail` |
| code that could use more stack | `stack`, `m0-real`, `microbit` |
| animation, interrupts, long running | `soak`, `interrupts` |
| a dependency, a feature or `Cargo.toml` | `an385`, `riscv-virt-imc`, `guide-blocks`, `drivers` |
| `README.md`, `docs/DISPLAYS.md`, `docs/MIGRATION.md`, crate docs | `guide-blocks` |
| the scenarios of this directory | `host` (update `scenarios.txt`), `an385`, `riscv-virt`, `m0-full`, `m0-real` |
| `hardware/chart-bench` | `qemu-an505`, `qemu-an505-m5stack`, `qemu-an505-shield`, `qemu-frdm-firmware`, `microbit`, `an386` |
| FRDM firmware or shield | the four `qemu-frdm-firmware` rows, `qemu-an505-shield` |
| M5Stack Core Basic firmware | `qemu-esp32-m5stack` |

## What each check proves

The check name links to its README. Paths without `hardware/` are directories
here; `qemu-*` are in `hardware/`. `host` and `compare.sh` are in this directory.
"an385" means QEMU `mps2-an385`: a **Cortex-M3 running Cortex-M0 code**
(`thumbv6m-none-eabi`), not a Cortex-M0. "5" backends: `floating-point`,
`libm-math`, `fixed-point`, `integer-math`, `cordic-math`. "2":
`floating-point`, `integer-math`. "float": `floating-point` only. Where a script
takes backend names as arguments, fewer can be run; see its README.

| Check | Emulated processor and code | Compared | Backends |
|---|---|---|---|
| [host tests (this directory)](README.md) | none: the host | scenario registry, names against `scenarios.txt` | 5 (one run each) |
| [an385](an385/README.md) | an385: Cortex-M3 running Cortex-M0 code | every scenario line (result, checksum, lit pixels) against the host | 5 |
| [an385-v7m](an385-v7m/README.md) | an385: Cortex-M3 running its own ARMv7-M code | the same scenarios | 5 |
| [riscv-virt](riscv-virt/README.md) | riscv32 virt: RV32IMAC | the same scenarios | 5 |
| [riscv-virt-imc](riscv-virt-imc/README.md) | riscv32 virt: RV32IMC (no atomics) | the same scenarios; no atomic instruction in the image | 5 |
| [m0-full](m0-full/README.md) | microbit: Cortex-M0, memory enlarged | the same scenarios | 5 |
| [m0-real](m0-real/README.md) | microbit: Cortex-M0 with its 16 KiB of RAM | the scenarios of its own `scenarios.txt`; stack use | 5 |
| [microbit](microbit/README.md) | microbit: Cortex-M0 | `chart-bench` drawing commands against the host | 5 |
| [an386](an386/README.md) | an386: Cortex-M4 with FPU, hard-float code | `chart-bench` `RUN` lines against the host | 5 |
| [an505-fpu](an505-fpu/README.md) | an505: Cortex-M33 with FPU, hard-float code | data, scale and maths results against the host | 5 |
| [esp32](esp32/README.md) | esp32: Xtensa LX6 with FPU | every scenario against the host | 5 |
| [no-backend](no-backend/README.md) | an385: Cortex-M3 running Cortex-M0 code | 20 charts drawn with no maths backend enabled | none (fallback) |
| [colours](colours/README.md) | an385: Cortex-M3 running Cortex-M0 code | all charts in five colour types | 2 |
| [drivers](drivers/README.md) | an385: Cortex-M3 running Cortex-M0 code | pictures decoded from simulated SSD1306 and ST7789 bus bytes | 2 |
| [draw-fail](draw-fail/README.md) | an385: Cortex-M3 running Cortex-M0 code | a failing display is returned as an error | 2 |
| [soak](soak/README.md) | an385: Cortex-M3 running Cortex-M0 code | 40 000 samples of streaming and animation, about 105 days of clock | 2 |
| [interrupts](interrupts/README.md) | an385 (as above) and an386: Cortex-M4 (`thumbv7em`) | charts drawn while an interrupt delivers samples | 5 |
| [platform](platform/README.md) | an385 (M0 code), an386 (M4F), riscv32 virt | `src/platform` routines judged on the target itself, not against the host | `no_std` feature |
| [stack](stack/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | peak stack against `budgets.txt`, and results against the host | float, integer, fixed by default |
| [maths](maths/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | every maths function, bit for bit | 5 |
| [sweep-charts](sweep-charts/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | generated charts, frame by frame | 5 |
| [sweep-aa](sweep-aa/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | generated fills and anti-aliased drawing | 5 |
| [sweep-data](sweep-data/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | generated series through the data code, bit for bit | 5 |
| [sweep-view](sweep-view/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | generated axes, legends, dashboards, interaction | 5 |
| [sweep-style](sweep-style/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | colours, themes, time, presets, text | 5 |
| [sweep-ops](sweep-ops/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | random operation sequences, whole state after each | 5 |
| [sweep-place](sweep-place/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | charts over the edge, off screen, tiny, clipped; two picture properties on the host | 5 |
| [extreme](extreme/README.md) | an385: Cortex-M3 running Cortex-M0 code; riscv32 virt: RV32IMAC | NaN, infinities, huge and tiny numbers, unusable viewports | 5 |
| [sweep-fpu](sweep-fpu/README.md) | an386: Cortex-M4 with FPU | the chart sweep with hard-float code | 5 |
| [esp32-sweeps](esp32-sweeps/README.md) | esp32: Xtensa LX6 with FPU | the charts, aa, data and view sweeps | 5 |
| [sweep-ops model test](sweep-ops/README.md) | none: the host | ring and streaming buffers against a model | libm (as CI runs it) |
| [guide-blocks](guide-blocks/README.md) | none: links only, `thumbv6m` | every Rust block of the guides links without an allocator | per block |
| [qemu-an505](../../hardware/README.md) | an505: Cortex-M33, soft-float code | `chart-bench` FRDM commands against the host | float |
| [qemu-an505-m5stack](../../hardware/README.md) | an505: Cortex-M33, soft-float code | `chart-bench` Core Basic commands against the host | float |
| [qemu-an505-shield](../../hardware/README.md) | an505: Cortex-M33, soft-float code | FRDM shield pictures against the host; command list against `qemu-an505` | float |
| [qemu-esp32-m5stack](../../hardware/qemu-esp32-m5stack/README.md) | esp32: Xtensa LX6 | the Core Basic firmware boots; its `std` `RUN` lines against the host | float |
| [qemu-esp32-m5stack `--patched`](../../hardware/qemu-esp32-m5stack/README.md) | esp32 | the same, with `esp-hal-1.3.patch` | float |
| [qemu-frdm-firmware](../../hardware/qemu-frdm-firmware/README.md) | an505: Cortex-M33, FPU and DSP off | the unchanged FRDM firmware: kernel values against `expected.txt`, charts against the host, stack limit | float |
| […frdm-firmware ELF](../../hardware/qemu-frdm-firmware/README.md) | none: reads the file | vector table, stack pointer and reset vector of the image to flash | n/a |
| […frdm-firmware real ELF](../../hardware/qemu-frdm-firmware/README.md) | an505: Cortex-M33 (32 KiB RAM, not 24) | the flashed ELF, driven over RTT | float |
| […frdm-firmware settings](../../hardware/qemu-frdm-firmware/README.md) | none | build settings of the check equal the firmware's | n/a |

## How to run

`cd` into the check's directory first (`tests/no-std-run/<name>/` or
`hardware/qemu-*/`), then give the command. Every check needs `cargo`.

- **Q**: `qemu-system-arm` (8.2.2 used). **R**: `qemu-system-riscv32`; if it is
  not installed, run `riscv-virt` once: it unpacks the distribution package into
  `$CONNECTED_DEPS_DIR` or its own `target/`.
- **X**: esp Rust toolchain and `xtensa-esp32-elf-gcc` (`. ~/export-esp.sh`),
  `espflash`, and Espressif's `qemu-system-xtensa` (9.2.2 used); see
  [esp32/README.md](esp32/README.md#getting-the-tools).
- Rust targets for `rustup target add`: **v6** `thumbv6m-none-eabi`, **v7m**
  `thumbv7m-none-eabi`, **v7em** `thumbv7em-none-eabihf`, **v8m**
  `thumbv8m.main-none-eabi`, **v8mhf** `thumbv8m.main-none-eabihf`, **rv**
  `riscv32imac-unknown-none-elf`, **rvc** `riscv32imc-unknown-none-elf`.
  **llvm-tools**: `rustup component add llvm-tools`.
- `platform` does not look where `riscv-virt` unpacks the emulator. Without
  `qemu-system-riscv32` on `PATH` or in `QEMU_SYSTEM_RISCV32`, its check exits 2
  and its self-test 1. Both were run that way and with the variable set.

CI column: **gate** is [gate.yml](../../.github/workflows/gate.yml) through
[gate.sh](../../scripts/ci/gate.sh); **nightly** (daily) and **weekly** are
[nightly.yml](../../.github/workflows/nightly.yml) through
[nightly.sh](../../scripts/ci/nightly.sh). The weekly rows run the self-test too.
The gate runs `qemu-an505` on a pull request only when `hardware/` changed, and
`qemu-frdm-firmware` only when its paths or `src/` changed; a push to `main` runs
both. [msrv-images.yml](../../.github/workflows/msrv-images.yml) builds emulator
images with Rust 1.88.0 but runs none of them. No GitHub run was inspected for
this page. See [docs/CI.md](../../docs/CI.md).

| Check | Check command | Self-test command | Exit | Needs | CI |
|---|---|---|---|---|---|
| host tests (this directory) | `cargo test --locked` (other backends: add `--no-default-features --features <backend>`) | `bash compare-selftest.sh` (set `TMPDIR`) | 0 / 101 | cargo | nightly, floating-point only |
| an385 | `bash check.sh` | `bash selftest.sh` | 0, 1, 2 | Q, v6 | nightly |
| an385-v7m | `bash check.sh` | `bash selftest.sh` | 0, 1, 2 | Q, v7m, `readelf` | none |
| riscv-virt | `bash check.sh` | `bash selftest.sh` | 0, 1, 2 | R, rv | none |
| riscv-virt-imc | `bash check.sh` | `bash selftest.sh` | 0, 1, 2 | R, rvc, llvm-tools | none |
| m0-full | `bash check.sh` | `bash selftest.sh` | 0, 1, 2 | Q, v6 | weekly |
| m0-real | `bash check.sh` | `bash selftest.sh` | 0, 1, 2 | Q, v6 | none |
| microbit | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, v6 | weekly |
| an386 | `bash check.sh` | `bash check.sh selftest` | 0, 1, 2 | Q, v7em, llvm-tools | weekly |
| an505-fpu | `bash check.sh` | `bash check.sh selftest` | 0, 1, 2 | Q, v8mhf, llvm-tools | weekly |
| esp32 | `bash check.sh` | `bash selftest.sh` | 0, 1, 2 | X | none |
| no-backend | `bash check.sh` | `bash selftest.sh` | 0, 1, 2 | Q, v6 | weekly |
| colours | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, v6 | weekly |
| drivers | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, v6 | none |
| draw-fail | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, v6 | weekly |
| soak | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, v6 | weekly |
| interrupts | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, v6, v7em | none |
| platform | `QEMU_SYSTEM_RISCV32=<path> bash check.sh` (see below) | `QEMU_SYSTEM_RISCV32=<path> bash selftest.sh` | 0, 1, 2 | Q, R, v6, v7em, rv | none |
| stack | `bash check.sh` | `bash selftest.sh` | 0, 1, 2 | Q, R, v6, rv | none |
| maths | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2, 3 | Q, R, v6, rv | none |
| sweep-charts | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, R, v6, rv | weekly |
| sweep-aa | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, R, v6, rv | weekly |
| sweep-data | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2, 3 | Q, R, v6, rv | none |
| sweep-view | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, R, v6, rv | weekly |
| sweep-style | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, R, v6, rv | weekly |
| sweep-ops | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, R, v6, rv | weekly |
| sweep-place | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, R, v6, rv | weekly |
| extreme | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, R, v6, rv | weekly |
| sweep-fpu | `bash check.sh` | `bash check.sh --self-test` | 0, 1, 2 | Q, v7em, llvm-tools | none |
| esp32-sweeps | `bash check.sh` | `bash selftest.sh` | 0, 1, 2, 3 | X | none |
| sweep-ops model test | `cargo test --locked --features libm-math` (in `sweep-ops/`) | none | 0 / 101 | cargo | weekly |
| guide-blocks | `bash check.sh` (`--patched`: with its patch) | none | 0, 1, 2 | v6, `python3` | none |
| qemu-an505 | `bash check.sh` | `bash check.sh --selftest` | 0, 1, 2 | Q, v8m | gate: `check.sh` |
| qemu-an505-m5stack | `bash check.sh` | `bash check.sh --selftest` | 0, 1, 2 | Q, v8m | weekly |
| qemu-an505-shield | `bash check.sh` | `bash check.sh --selftest` | 0, 1, 2 | Q, v8m | weekly: `--selftest` |
| qemu-esp32-m5stack | `bash check.sh` | `bash selftest.sh` (needs `QEMU_XTENSA`, which `check.sh` also needs) | 0, 1, 2 | X, `QEMU_XTENSA` | none |
| qemu-esp32-m5stack `--patched` | `bash check.sh --patched` | none | 0, 1, 2 | X, `QEMU_XTENSA` | none |
| qemu-frdm-firmware | `bash check.sh` | `bash check-selftest.sh` | 0, 1, 2 | Q, v8m, `python3` 3.11 | gate |
| …frdm-firmware ELF | `bash elf-check.sh` | `bash elf-check-selftest.sh` | 0, 1, 2 | v8m | gate |
| …frdm-firmware real ELF | `bash real-elf-check.sh` | `bash real-elf-check-selftest.sh` | 0, 1, 2 | Q, v8m, `python3` | gate |
| …frdm-firmware settings | `bash settings-check.sh` | run by `check-selftest.sh` | 0, 1, 2 | `python3` 3.11 | through `check.sh` |

## Status, time and disk

How these were measured: a 4-core virtual machine with 7.7 GiB of RAM, rustc
1.101.0 (the esp toolchain is 1.100.0-nightly), a filled cargo registry, and
**two checks running at the same time**, so a check alone may be faster. "Check
time" starts from a clean tree and includes the build. The self-test ran right
after it, reusing that build. "Disk" is the peak growth of a clean copy of the
repository plus its `TMPDIR` during both, sampled every few seconds. Not
counted: the cargo registry (about 0.8 GiB), the esp toolchain (1.7 GiB), the
RISC-V QEMU (270 MiB) and the esp QEMU (70 MiB).

| Check | Status | Check time | Self-test status | Self-test time | Disk (MiB) |
|---|---|---|---|---|---|
| host tests (this directory) | 0 | 1 m 18 s | 0 | 0 s | 699 |
| an385 | 0 | 3 m 26 s | 0 | 1 m 36 s | 2023 |
| an385-v7m | 0 | 2 m 44 s | 0 | 1 m 29 s | 2026 |
| riscv-virt | 0 | 2 m 39 s | 0 | 1 m 11 s | 955 |
| riscv-virt-imc | 0 | 2 m 40 s | 0 | 1 m 02 s | 946 |
| m0-full | 0 | 1 m 49 s | 0 | 3 m 20 s | 1452 |
| m0-real | 0 | 3 m 23 s | 0 | 2 m 20 s | 1812 |
| microbit | 0 | 32 s | 0 | 14 s | 620 |
| an386 | 0 | 1 m 16 s | 0 | 1 m 10 s | 2272 |
| an505-fpu | 0 | 2 m 02 s | 0 | 40 s | 1032 |
| esp32 | 0 | 9 m 22 s | 0 | 2 m 27 s | 2194 |
| no-backend | 0 | 21 s | 0 | 20 s | 118 |
| colours | 0 | 53 s | 0 | 53 s | 200 |
| drivers | 0 | 55 s | 0 | 19 s | 214 |
| draw-fail | 0 | 57 s | 0 | 1 m 22 s | 279 |
| soak | 0 | 34 s | 0 | 49 s | 452 |
| interrupts | 0 | 1 m 55 s | 0 | 48 s | 2180 |
| platform | 1 | 48 s | 0 | 57 s | 506 |
| stack | 1 | 1 m 14 s | 1 | 2 s | 615 |
| maths | 3 | 2 m 12 s | 0 | 2 m 34 s | 1255 |
| sweep-charts | 0 | 2 m 18 s | 0 | 53 s | 527 |
| sweep-aa | 0 | 1 m 18 s | 0 | 15 s | 434 |
| sweep-data | 0 | 1 m 15 s | 0 | 58 s | 461 |
| sweep-view | 0 | 1 m 20 s | 0 | 33 s | 437 |
| sweep-style | 0 | 1 m 33 s | 0 | 3 m 45 s | 443 |
| sweep-ops | 0 | 1 m 35 s | 0 | 59 s | 481 |
| sweep-place | 1 | 5 m 03 s | 1 | 4 m 05 s | 557 |
| extreme | 0 | 2 m 14 s | 0 | 54 s | 554 |
| sweep-fpu | 0 | 48 s | 0 | 29 s | 393 |
| esp32-sweeps | 0 | 5 m 03 s | 0 | 1 m 22 s | 1135 |
| sweep-ops model test | 101 | 13 s | – | – | 264 |
| guide-blocks | 1 | 24 s | – | – | 316 |
| qemu-an505 | 0 | 17 s | 0 | 40 s | 558 |
| qemu-an505-m5stack | 0 | 15 s | 0 | 3 s | 173 |
| qemu-an505-shield | 0 | 35 s | 0 | 42 s | 567 |
| qemu-esp32-m5stack | 0 | 2 m 01 s | 0 | 31 s | 420 |
| qemu-esp32-m5stack `--patched` | 2 | 3 s | – | – | 17 |
| qemu-frdm-firmware | 0 | 21 s | 0 | 1 m 32 s | 750 |
| …frdm-firmware ELF | 0 | 10 s | 0 | 2 s | 170 |
| …frdm-firmware real ELF | 0 | 33 s | 0 | 15 s | 274 |
| …frdm-firmware settings | 0 | 4 s | – | – | 0 |

Call scripts with `bash`: `riscv-virt/selftest.sh`, `riscv-virt-imc/*.sh` and `stack/*.sh`
are not executable.

## Left out of the tables

- `findings/*/check.sh` (and `findings/nice-range-float/run.sh`): each reproduces
  one finding or tests a stored patch. They are not pass/fail checks of `main`,
  their expected status depends on the finding's state, and they were **not run**
  for this page. Their READMEs are linked below.
- [compare.sh](compare.sh) is the line comparison that checks call, not a check.
  `compare-selftest.sh` is in the `host` row.
- Emulator checks outside `hardware/qemu-*`
  (`hardware/m5stack-boot-check.sh`, `hardware/m5stack-pixels/`, the
  `tests/stack-usage*` images) and the link checks in
  [tests/no-alloc-link](../no-alloc-link/README.md) are not indexed here and were
  not run.

## What no check covers

- **Real boards.** Nothing is flashed: no panel, wiring, bus timing, clocks, boot
  ROM, debug probe, RAM limits of a particular part (apart from `m0-real`'s
  16 KiB), or errata.
- **Timing.** No check measures speed. Timeouts only catch hangs.
- **Faults that host and target share.** A comparison passes when both draw the
  same wrong picture. Only host tests, properties (`sweep-place`,
  `maths-accuracy` in the findings) and a person looking can find those.
- **Inputs not generated.** Fixed scenarios and seeded cases are samples.
- **Processors without an emulator here**, for example Cortex-M0+ and M23 as real
  cores, Cortex-M7, Xtensa ESP32-S2/S3, RISC-V with a hardware FPU, AVR,
  MSP430. The same instruction set on another model is
  not the same core.
- **Other compilers and settings** than the ones the scripts choose: optimisation
  levels, overflow checks, other feature combinations.

## Findings

State and reproduction are in the linked file.

- [aa-short-segments](findings/aa-short-segments/README.md): dimmed pixels in anti-aliased lines
- [aa-sqrt](findings/aa-sqrt/README.md): inexact square root in anti-aliased drawing
- [an385.md](findings/an385.md): scenario comparison result on an385
- [area-fill-order](findings/area-fill-order/README.md): filled line running backwards in x is searched per column
- [axis-large](findings/axis-large/README.md): axis ticks and labels of large ranges
- [axis-overflow](findings/axis-overflow/README.md): `i32` overflows of `LinearAxis`
- [chart-size](findings/chart-size/README.md): flash size of plain line and scatter charts
- [data-cost](findings/data-cost/README.md): median, LTTB and streaming pushes rescan data
- [display-size](findings/display-size/README.md): largest display size each chart draws right
- [distance-colours](findings/distance-colours/README.md): scatter distance colours with negative data
- [extreme.md](findings/extreme.md): extreme inputs that did not end
- [f64-straight](findings/f64-straight/README.md): 64-bit float routines linked without need
- [fill-cost](findings/fill-cost/README.md): filling the area under a line in one pass
- [fill-edge](findings/fill-edge/README.md): area fill edge depends on chart position
- [frame-timer](findings/frame-timer/README.md): unchecked addition in the frame timer
- [gauge-edges](findings/gauge-edges/README.md): gauge arcs and needles miss their place
- [grid-cost](findings/grid-cost/README.md): cost of dashed grids without an FPU
- [grid-ticks](findings/grid-ticks/README.md): grids draw fewer lines than axis ticks
- [label-colour](findings/label-colour/README.md): text colour the user cannot set
- [large-x](findings/large-x/README.md): long-running stream and the line chart
- [large-x-charts](findings/large-x-charts/README.md): large x limits of charts, axes, viewports
- [large-x-fix](findings/large-x-fix/README.md): patch for large x and y in `LineChart`
- [large-y](findings/large-y/README.md): large y limits per chart
- [late-cost](findings/late-cost/README.md): cheaper versions of four costly patches
- [legend-stack](findings/legend-stack/README.md): stack needed to build a legend
- [library-faults.md](findings/library-faults.md): `draw_grid` hang and nice-range fault
- [library-patches](findings/library-patches/README.md): stored patches for `src/`
- [line-direct-fill](findings/line-direct-fill/README.md): strokes and fills sent pixel by pixel
- [line-joints](findings/line-joints/README.md): open corners in wide lines
- [line-place-once](findings/line-place-once/README.md): inner points mapped to the screen twice
- [line-runs](findings/line-runs/README.md): display windows of one-pixel lines
- [line-stack](findings/line-stack/README.md): one-pixel lines pay the stack of wide ones
- [log-ticks](findings/log-ticks/README.md): logarithmic scales lose upper decades
- [maths-accuracy](findings/maths-accuracy/README.md): five backends against exact values
- [nan-bits.md](findings/nan-bits.md): NaN sign bit differs on Cortex-M0 code
- [nice-range-float](findings/nice-range-float/README.md): unusable `calculate_nice_range` limits
- [no-backend.md](findings/no-backend.md): faults of the build without a maths backend
- [package-deps](findings/package-deps/README.md): package and dependency version corrections
- [patch-order](findings/patch-order/README.md): landing order of library patches
- [patch-order-late](findings/patch-order-late/README.md): landing order from step 49
- [pie-cost](findings/pie-cost/README.md): plain pie searches all slices per pixel
- [pie-title-size](findings/pie-title-size/README.md): untitled pie links text code
- [place-patches](findings/place-patches/README.md): charts far from the origin or at a target edge
- [radial-halfway](findings/radial-halfway/README.md): radial gradient colour depends on `color-support`
- [ring-push](findings/ring-push/README.md): push into a full ring buffer rescans
- [riscv-virt.md](findings/riscv-virt.md): scenario comparison result on riscv32 virt
- [scatter-collision](findings/scatter-collision/README.md): scatter collision detection under `integer-math`
- [scatter-cost](findings/scatter-cost/README.md): scatter work that changes no pixel
- [single-tick](findings/single-tick/README.md): axes with one tick or a lost end tick
- [size-and-dash](findings/size-and-dash/README.md): bubble sizes, error bar ends, dash period
- [small-display](findings/small-display/README.md): grids and smoothed lines leave small areas
- [small-range](findings/small-range/README.md): smallest data range each chart draws right
- [smooth-fill-holes](findings/smooth-fill-holes/README.md): holes under smoothed filled lines
- [stack-frames](findings/stack-frames/README.md): stack taken by series sorting
- [stacked-edges](findings/stacked-edges/README.md): stacked line edges computed in 64 bits
- [stacked-fill-runs](findings/stacked-fill-runs/README.md): row-by-row stacked fill with 64-bit division
- [stacked-outline](findings/stacked-outline/README.md): cost of stacked line outlines
- [stacked-stack](findings/stacked-stack/README.md): animated and stacked charts in 16 KiB of RAM
- [strokes](findings/strokes/README.md): five strokes drawn in the wrong place
- [sweep-data.md](findings/sweep-data.md): scales returning NaN
- [sweep-ops.md](findings/sweep-ops.md): streaming metrics that never count
- [sweep-place.md](findings/sweep-place.md): four faults in partial and moved pictures
- [thin-slices](findings/thin-slices/README.md): thin pie slices and gauge zones on the far side
- [tick-labels](findings/tick-labels/README.md): tick labels that misstate the value
- [tick-steps](findings/tick-steps/README.md): missing ticks for steps below 1
- [wide-labels](findings/wide-labels/README.md): axis labels over the axis line
- [zero-sign.md](findings/zero-sign.md): sign of zero differs between host and target
