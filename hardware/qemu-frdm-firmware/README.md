# qemu-frdm-firmware

Does the FRDM-MCXA153 firmware start, and do its kernel scenarios compute the
expected values? This check runs it on an emulated Cortex-M33 (QEMU
`mps2-an505`) and compares `fnv` and `lit` of every `k_*` run with
[`expected.txt`](expected.txt).

**A pass is not an on-board result.** The `cycles` and `stack` values printed
in the emulator are not measurements.

## Run

```sh
./check.sh            # build, emulate, compare
./check-selftest.sh   # show that check.sh fails when it should
```

Needs `qemu-system-arm` and the Rust target `thumbv8m.main-none-eabi`
(`rustup target add thumbv8m.main-none-eabi`). Exit status: 0 all ten variants
match; 1 a wrong value, a missing or extra run, `ERR`, `PANIC`, `HARDFAULT`, a
timeout, or a build or QEMU failure; 2 a tool is missing.

`LOG=<file> ./check.sh` saves the emulator's output, and
`./check.sh --compare <file>` compares a saved log again without building.
The comparison expects exactly the command list of this check (25 runs per
variant), so it is not a checker for logs from a board.

## What is the real firmware here

Compiled unchanged: [`../frdm-mcxa153/src/main.rs`](../frdm-mcxa153/src/main.rs),
with its command protocol, switches, kernels and `get_platform()` choice, and
the library and `chart-bench` it depends on. The target, release profile,
`-inline-threshold=75`, `build.rs` and locked dependency versions are the
firmware's.

Different:

- `rtt-target` is replaced by [`rtt-target/`](rtt-target/src/lib.rs): output
  goes over semihosting, input is a fixed command list, and the emulation ends
  when the list is used up. It adds `cortex-m-semihosting` to the lock file and
  drops the dependencies of the real `rtt-target`.
- [`memory.x`](memory.x) puts the MCXA153's 128 KiB flash and 24 KiB RAM at the
  AN505's addresses. The image is therefore not the one that gets flashed.
- The machine is not an MCXA153. FPU and DSP are switched off, but it still has
  an MPU and TrustZone, and the boot ROM, clocks, RTT, cycle counter (the
  firmware falls back to SysTick: `clock=systick`) and flashing are not
  covered.
- Only the `k_*` scenarios run; `line`, `bar` and `pie` do not. The `shield`
  feature is declared but not built.

`Cargo.toml`, `Cargo.lock`, `build.rs` and `.cargo/config.toml` are copies.
When the firmware's dependencies, features, profile or flags change, change
them here too; `check.sh` does not compare them. For the lock file, copy
`../frdm-mcxa153/Cargo.lock` here and run `cargo build --release` once.

## Expected values

The values are computed on the host by `../kernel-reference`, from the same
sources as the firmware. They are not board measurements and were not copied
from the emulator. The check does not need that program.

After an intended change to the kernels (or to what they compute from),
regenerate the lines below the comment in `expected.txt` with this command. Run
it from the repository root: in this directory, Cargo would read
`.cargo/config.toml` and build the host program for the Cortex-M33.

```sh
cargo run --release --locked \
    --manifest-path hardware/kernel-reference/Cargo.toml -- frdm-mcxa153 |
    sed -n 's/^RUN scn=k_\([a-z]*\).* \1=\(on\|off\) .*fnv=\([0-9a-f]*\) lit=\([0-9]*\).*/k_\1 \1 \2 \3 \4/p'
```

`kernel-reference` prints each variant with the other switches off, which gives
the same values: only the switch named after the scenario affects a kernel.

A `DIFF` without an intended change is a finding. Do not paste the emulator's
value into `expected.txt`.
