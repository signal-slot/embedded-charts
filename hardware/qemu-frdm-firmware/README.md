# qemu-frdm-firmware

Does the FRDM-MCXA153 firmware start, and do its kernel scenarios compute the
expected values? This check runs it on an emulated Cortex-M33 (QEMU
`mps2-an505`) and compares `fnv` and `lit` of every `k_*` run with
[`expected.txt`](expected.txt).

**A pass is not an on-board result.** The `cycles` and `stack` values printed
in the emulator are not measurements.

`k_line` and `k_rect` compute the same checksum with their switch off and on, so
checksums cannot show a switch that has no effect. QEMU therefore runs with
`-icount shift=6`, which makes `cycles` follow executed instructions, and for
such a kernel the lowest off and on counts must be more than 2 % apart. The
counts are not measurements: they say nothing about the speed on a board, or
which of the two is faster there. A difference shows only that the two paths
are not the same, not that the `on` path is the intended one.

## Run

```sh
./check.sh            # build, emulate, compare
./check-selftest.sh   # show that check.sh fails when it should
```

Needs `qemu-system-arm` 6.0 or later and the Rust target `thumbv8m.main-none-eabi`
(`rustup target add thumbv8m.main-none-eabi`), and Python 3.11 or later. Exit status: 0 everything
matches; 1 a wrong value, a missing or extra run or answer, a switch without
effect, a `stack=` value missing or over the limit, an unexpected `ERR`,
`PANIC`, `HARDFAULT`, a timeout, a build setting that differs from the firmware's, or a
build or QEMU failure, or too much output; 2 a tool is missing, QEMU is older
than 6.0, `QEMU_TIMEOUT` is not valid or a Cargo configuration file is refused
(see below); 129, 130 or 143 stopped by `SIGHUP`,
`SIGINT` (Ctrl-C) or `SIGTERM`.

`QEMU_TIMEOUT=<seconds>` limits the emulator run (default 60). It must be a
whole number above 0. The emulator's output is limited to 1 MiB (a good log is
about 30 KiB).

If `CARGO_TARGET_DIR` is set, each checkout builds in its own
`qemu-frdm-<number>` directory below it, so that a checkout cannot run what
another one built; a relative one is relative to the caller. `CARGO_PROFILE_*`
variables are not used, and the rustflags are only those of
[`.cargo/config.toml`](.cargo/config.toml), not the caller's or a parent
directory's.

The release profile is that of [`Cargo.toml`](Cargo.toml). A Cargo
configuration file of a parent directory or in the Cargo home (also one they
`include`) could change it. `check.sh` therefore passes the values of
`Cargo.toml` as `CARGO_PROFILE_RELEASE_*`, which beat every such file. Those
variables cannot undo a `[profile.release]` key that `Cargo.toml` does not set
(for example `overflow-checks`; `incremental` is harmless) or a `package` or
`build-override` table, so for these the check stops with status 2 and names the
file.

`LOG=<file> ./check.sh` saves the emulator's output, and
`./check.sh --compare <file>` compares a saved log again without building the
firmware (it still needs `cargo`, for the host reference of the charts).
The comparison expects exactly the command list of this check (25 runs per
variant), so it is not a checker for logs from a board.

## In CI

The gate (`scripts/ci/gate.sh`, function `frdm_emulator`) runs `shellcheck` on
the scripts here, then `check.sh`, `elf-check.sh` and `real-elf-check.sh`, each
followed by its self-test. On a pull request it does so only when a path the
checks depend on changed.

## ELF check of the real image

`check.sh` runs an emulator build of the firmware source, linked for the
AN505's addresses. `elf-check.sh` instead reads the real firmware image, the ELF
built in `../frdm-mcxa153` that gets flashed. It runs nothing. It checks that:

- `.vector_table` is at address 0 and holds at least two words;
- the initial stack pointer is 8-byte aligned, above `0x20000000` and at most
  `0x20006000` (the top of the 24 KiB RAM);
- the reset vector has its Thumb bit set and points into `.text`.

```sh
./elf-check.sh            # build the firmware and check its ELF
./elf-check.sh <ELF>      # check an ELF that is already built
./elf-check-selftest.sh   # show that elf-check.sh rejects patched copies
```

Needs `readelf` (binutils) and, to build, `cargo` with the target
`thumbv8m.main-none-eabi`; the self-test also needs `objcopy` and `dd`. Exit
status of `elf-check.sh`: 0 pass, 1 a check or the build failed, 2 a tool or
file is missing. The self-test exits 0 when `elf-check.sh` behaves as expected,
1 when it does not and 2 when a tool or file is missing.

The check reads the ELF section headers, not the load segments or a flashed
image. **A pass of either check is not an on-board result**: flashing, the boot
ROM and the start on a board are not covered.

## Running the real ELF

`real-elf-check.sh` runs the real image, built in `../frdm-mcxa153` as it is
flashed, on the same emulated machine (FPU and DSP off). It talks to it over the
firmware's own RTT buffers through QEMU's gdb stub
([`real-elf-client.py`](real-elf-client.py)). It compares `fnv` and `lit` of
the kernel runs with `expected.txt`, and the standard charts with
`../run.sh check`. Unlike `check.sh`, it covers the real `rtt-target` and
`memory.x`.

```sh
./real-elf-check.sh                  # build the firmware, emulate, compare
./real-elf-check.sh <ELF>            # the same with an ELF that is already built
./real-elf-check.sh --compare <log>  # compare a saved log only
./real-elf-check-selftest.sh         # show that real-elf-check.sh fails when it should
```

Needs `cargo`, `qemu-system-arm`, `python3` 3.7 or newer and, to build, the
target `thumbv8m.main-none-eabi`; `--compare` needs only `cargo`. The self-test
needs the same. `LOG=<file>` saves the emulator's output. Exit status: 0
everything matches; 1 a wrong value, a missing or extra run, `ERR`, `PANIC`,
`HARDFAULT`, no answer, or a build or QEMU failure; 2 a tool is missing, or
wrong usage; 130 or 143 if interrupted. The self-test exits 0 when all its cases
behave, 1 when one does not and 2 when a tool is missing; if its first, unchanged
run fails, it exits with that run's status.

**A pass is not an on-board result.** The emulated machine has 32 KiB of RAM
instead of 24, so a stack or an access that leaves the real RAM does not fault;
its flash is writable; and it has no cycle counter. The boot ROM, clocks, a
debug probe and flashing are not covered. The cycle counts are not
measurements.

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
- The `shield` feature is declared but not built.

`Cargo.toml`, `Cargo.lock`, `build.rs` and `.cargo/config.toml` are copies, and
`check.sh` first runs [`settings-check.sh`](settings-check.sh), which names each
difference from the firmware's settings. Change the copy here to follow the
firmware (the allowed differences are listed in the script). For a `Cargo.lock`
difference, for example after a version bump of embedded-charts, run
`cargo build --release` in `../frdm-mcxa153` if its own lock is out of date,
then copy that `Cargo.lock` here and run `cargo build --release` once.

## Charts, stack and over-long line

After the kernels, the command list runs:

| Command | What it covers |
|---|---|
| `std` | the standard line, bar and pie charts |
| `run kind=line n=1`, `n=256` | the smallest and largest line chart |
| `run kind=bar n=256` | the largest bar chart |
| `run kind=pie n=16 radius=1`, `radius=32` | the most slices, at both radius limits |
| `scn line`, `run 2` | the deepest stack path |
| a line of 81 bytes | must answer `ERR line too long`, `END` |
| `run kind=bar n=1` | the firmware still answers after that |

Every `RUN board=` line must equal the host's on `name`, `kind`, `n`, `radius`,
`ok`, `draw`, `fnv` and `lit`. The check computes the host's lines while it runs,
with `chart-bench`'s `reference` example from the same commit, so no chart value
is stored and an intended change to the drawing needs no update here. The runs
of `scn line` must have the `fnv` and `lit` of the standard `line32` chart.

A comparison like this does not see a change that draws the firmware and the
host differently from before, but the same as each other.

Every `RUN` line, the kernel ones included, needs a `stack=` value below 8192
bytes. The exact values depend on the compiler and are not compared. The
firmware does not notice a stack overflow and can still report `ok=1` with a
wrong checksum, so this limit and the comparisons are the only signs of one.

The one `ERR line too long` after the 81-byte line is expected; any other `ERR`
fails. The command list is in [`rtt-target/`](rtt-target/src/lib.rs) and, from
`std` on, again in `check.sh` (`chart_commands`): change both together. The
stand-in prints `# cmd: <line>` before each command so that each answer can be
matched to it.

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
