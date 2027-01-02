# Seeded sweeps on an emulated ESP32

Runs the four seeded sweeps, [`sweep-charts`](../sweep-charts/README.md),
[`sweep-aa`](../sweep-aa/README.md), [`sweep-data`](../sweep-data/README.md) and
[`sweep-view`](../sweep-view/README.md), on an ESP32 (Xtensa LX6 with a
single-precision FPU) emulated by Espressif's QEMU. Every line is compared with
the sweep's own host program, built from the same source tree with the same
maths backend and without the library's `std` and `no_std` features. No expected
value and no number of differences is stored.

**An emulator pass is not an on-board result.** Nothing is flashed.

```sh
. ~/export-esp.sh
tests/no-std-run/esp32-sweeps/check.sh                        # all five backends
tests/no-std-run/esp32-sweeps/check.sh fixed-point libm-math  # only these
tests/no-std-run/esp32-sweeps/selftest.sh                     # prove that the check can fail
```

This is a local check; no CI job runs it. On 4 cores all backends took
under four minutes from an empty `target/`, and the self-test two to four minutes
for one backend.

## Result

| Exit status | Meaning |
|---|---|
| 0 | every line is equal |
| 1 | a value differs, a case is missing or extra, a sweep or a family of cases is missing or mostly useless, the backend is wrong or not the only one, the lock files differ, or a run panicked, timed out or failed to build |
| 2 | the check cannot run: wrong arguments, or a missing tool, which the message names |
| 3 | the only differences are values that are NaN on both sides |

**At present the check exits 0.** It exited 3 while `LogarithmicScale` and
`LinearScale` returned NaN for some finite ranges
([`../findings/sweep-data.md`](../findings/sweep-data.md), fixed by `efd7eef`):
Rust does not define the sign bit of a computed NaN, and the ESP32 build gave
another one than the host.

Status 3 is never assumed. When only checksums of the data sweep differ,
`check.sh` builds both programs again with the sweep's `trace` feature, which
prints every returned value, and requires that

- the traced programs give the same `CASE` lines as the plain ones;
- in each differing case, every differing value is a NaN on both sides, under the
  same label;
- each differing checksum belongs to a case with such a value.

Each such case gets a `NAN` line, and a `NAN-ONLY` line counts them per family.
Anything else, for example a number against NaN or a zero of another sign, is a
`DIFF` line and status 1. The other three sweeps have no trace: there every
difference is status 1.

## Getting the tools

The check installs nothing. These versions were used:

| Tool | Version | How to get it |
|---|---|---|
| esp Rust toolchain with `xtensa-esp32-elf-gcc` | rustc 1.100.0-nightly (1.100.0.0), gcc `esp-16.1.0_20260609` | `cargo install espup` (0.19.0), `espup install`, then `. ~/export-esp.sh` in each shell |
| espflash | 4.7.0 | `cargo install espflash` |
| Espressif's QEMU | 9.2.2, `esp-develop-9.2.2-20261109` | below |
| host Rust | 1.100.1 | the default toolchain |
| esp-hal, xtensa-lx-rt | 1.3.0, 0.24.0 | `Cargo.lock` |

Upstream QEMU has no `esp32` machine. Take `qemu-xtensa-softmmu-…` for your host
from the
[release](https://github.com/espressif/qemu/releases/tag/esp-develop-9.2.2-20261109):

```sh
url=https://github.com/espressif/qemu/releases/download/esp-develop-9.2.2-20261109
file=qemu-xtensa-softmmu-esp_develop_9.2.2_20261109-x86_64-linux-gnu.tar.xz
mkdir -p "$CONNECTED_DEPS_DIR/qemu-esp/x"
cd "$CONNECTED_DEPS_DIR/qemu-esp"
curl -fLO "$url/$file"
curl -fLO "$url/qemu-esp_develop_9.2.2_20261109-checksum.sha256"
sha256sum --ignore-missing -c qemu-esp_develop_9.2.2_20261109-checksum.sha256
tar -xJf "$file" -C x
```

It needs the usual libraries of QEMU (glib, pixman, libslirp, libgcrypt, SDL2).
`check.sh` finds it there. In any other place, set `QEMU_XTENSA` to
`qemu/bin/qemu-system-xtensa` or put it on `PATH`.

| Variable | Meaning |
|---|---|
| `QEMU_XTENSA` | the QEMU to use |
| `QEMU_TIMEOUT` | seconds one QEMU run may take (default 120; a run takes a few) |
| `JOBS` | QEMU runs at the same time (default: one per core) |
| `SWEEP_SEED`, `SWEEP_CASES` | read by `sweep-charts` and `sweep-aa` when they are built; `check.sh` requires `SWEEP_CASES` cases (default 40) of each of their families |

## How it works

`src/main.rs` calls the `run` function of the sweep that a feature selects and
writes to UART0. It prints `IMAGE` after the start-up, which ends the boot
output, and `DONE` after the sweep. The image never ends, so the script stops
QEMU after `DONE` or a `PANIC` line.

`check.sh` first compares the lock files: embedded-charts and everything it
depends on must have the same versions in `Cargo.lock` here and in that of each
sweep. After an update of a sweep's lock file, update this one too.

It then deletes the programs, flash images and serial logs of the run before,
builds all programs, makes 4 MB flash images with `espflash save-image`, runs
them and compares. The outputs stay in `target/results/<backend>/<sweep>/`:
`serial.txt` is the raw log, `target.txt` and `host.txt` are what was compared.

A sweep with fewer than 200 cases fails. So does one that lost a chart type or
another family of cases, even in the image and on the host alike: `families` and
`marks` in `check.sh` list the least cases of each. At least half of a family's
cases must be `ok` and, if the line has a lit count, light a pixel. A sweep that
gets a new family needs an entry there, otherwise nothing notices its loss.

The features that cargo resolves for the library must contain the wanted maths
backend and neither another one nor `std`, for the image and for the host
program. A second backend of lower precedence would not change any value.

The features `fault-sum`, `fault-missing`, `fault-panic` and `fault-hang` turn on
the sweeps' own deliberate faults, for `selftest.sh`. It also edits the serial
log of a good run (an extra or lost case, a missing sweep, a wrong backend, a
number in place of a NaN), offers old logs and programs, and hides each tool.

## Limits

- QEMU computes the FPU in software. The rounding, subnormal and NaN behaviour of
  the real chip is not verified.
- The images link some `f64` routines from the ESP32's mask ROM, so QEMU's ROM
  image is part of what is tested.
- Only one of the two cores runs the sweeps, with `opt-level = "s"` as in the
  sweeps' own profile.
- Neither speed nor stack use is measured. The times that the script prints say
  how long the check takes, nothing about a processor.
