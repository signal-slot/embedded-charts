# riscv-virt

Runs the scenarios of [`tests/no-std-run`](../README.md) as
`riscv32imac-unknown-none-elf` code on QEMU's riscv32 `virt` machine and compares
every line with the host program of the same sources and maths backend.

A pass means that emulated RV32IMAC code without `std`, an allocator or a
floating-point unit computed the same results as the host. **It is not an
on-board result**, and the run times are not measurements of the library.

## Running

```sh
bash tests/no-std-run/riscv-virt/check.sh                          # all five backends
bash tests/no-std-run/riscv-virt/check.sh fixed-point libm-math    # only these
bash tests/no-std-run/riscv-virt/check.sh --help                   # options, exit status
bash tests/no-std-run/riscv-virt/selftest.sh                       # does the check find faults?
```

`check.sh` prints a `MATCH` or `DIFF` line per scenario (from `../compare.sh`),
the build and run time per backend and a summary. It exits with 1 on any
difference, panic, trap, timeout, build failure or QEMU error, after it has run
the other backends too. Nothing is stored or tolerated: a difference keeps the
check red until its cause is fixed.

Backends are built and run in parallel, as many as cores and available memory
(1 GiB each) allow. Everything goes to `target/<backend>/`: `target.out` and
`host.out` are the two outputs of the last run.

QEMU (tried: 8.2.2) is taken from `$QEMU_SYSTEM_RISCV32`, then `PATH`. If neither
works, the script unpacks the package without root into
`$CONNECTED_DEPS_DIR/qemu-riscv32`, or into `target/qemu-riscv32`: first
`qemu-system-riscv` (Ubuntu 26.04), else `qemu-system-misc` (older releases such
as 24.04).

## The image

| Path | Content |
| --- | --- |
| `src/main.rs` | entry point, panic and trap handlers |
| `src/virt.rs` | UART and test device |
| `src/fault.rs` | the deliberate faults of `selftest.sh` |
| `memory.x`, `build.rs` | memory layout, linker arguments |

The image calls the library's `run_all`, so a new scenario needs no change here.
The device addresses come from `virt_memmap` in QEMU's `hw/riscv/virt.c` and agree
with the machine's device tree:

| Device | Address | Use |
| --- | --- | --- |
| RAM | `0x80000000` | code and data; `-bios none` starts here |
| 16550 UART | `0x10000000` | output |
| test device | `0x100000` | ends QEMU: `0x5555` passes, `0x3333` fails with the status in the upper 16 bits |

| QEMU exit status | Meaning |
| --- | --- |
| 0 | all scenarios ran (`compare.sh` judges the results) |
| 3 | panic; the output has a `PANIC` line with place and message |
| 4 | trap; the output has a `PANIC trap` line with `mcause`, `mepc` and `mtval` |
| 5 | trap before the trap handler was installed; no output |

To build it by hand, name the target (there is no `.cargo/config.toml`):

```sh
cargo build --release --target riscv32imac-unknown-none-elf --no-default-features --features libm-math
```

`Cargo.lock` started as a copy of `../Cargo.lock`. Keep the versions of the shared
packages equal, above all the maths crates: otherwise the two sides run different
code.

## Self-test

`selftest.sh` builds images with the features `fault-panic`, `fault-trap`,
`fault-hang`, `fault-sum` and `fault-missing`, which are off by default, and
expects `check.sh --fault <kind>` to fail with exactly the `DIFF` lines of that
fault. It compares with a run without a fault, so it also works while the library
has a real difference.
