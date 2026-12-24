# no-std-run on an emulated ESP32

Runs every scenario of [`tests/no-std-run`](../README.md) on an ESP32 (Xtensa
LX6 with a single-precision FPU) emulated by Espressif's QEMU, and compares each
line with the host program, built from the same source tree with the same maths
backend. No expected value is stored, and no difference is tolerated. The
scenarios come from the library's registry, so a new one needs no change here.

```sh
. ~/export-esp.sh
bash tests/no-std-run/esp32/check.sh                        # all five backends
bash tests/no-std-run/esp32/check.sh fixed-point libm-math  # only these
bash tests/no-std-run/esp32/selftest.sh                     # proves that the check can fail
```

This is a local check. No CI job runs it.

## Getting the tools

The check installs nothing.

- **esp Rust toolchain and `xtensa-esp32-elf-gcc`:**
  `cargo install espup`, then `espup install`, then `. ~/export-esp.sh` in each
  shell.
- **espflash:** `cargo install espflash` (4.7.0 was used).
- **Espressif's QEMU** (upstream QEMU has no `esp32` machine): from
  [the releases of espressif/qemu](https://github.com/espressif/qemu/releases),
  the `qemu-xtensa-softmmu-…` archive for your host. `esp-develop-9.2.2-20261109`
  was used. Compare the archive with the release's `…-checksum.sha256` file
  before unpacking it. It needs the usual libraries of QEMU (glib, pixman,
  libslirp, libgcrypt). Then set `QEMU_XTENSA` to `qemu/bin/qemu-system-xtensa`
  of the unpacked archive. Without that variable the check looks in
  `$CONNECTED_DEPS_DIR/qemu-esp/x/qemu/bin/` and then on `PATH`.

The host program is built with the default toolchain, the image with `esp`
(`rust-toolchain.toml`).

## check.sh

For each backend it deletes the ELF, the flash image, the host program and the
logs of earlier runs, builds the image and the host program in release with
`--locked`, makes a 4 MB flash image with `espflash save-image`, runs QEMU and
calls `../compare.sh`, which prints `MATCH` or `DIFF` per line. It adds a `DIFF`
line for a failed build, a missing product, an empty frame (`lit=0`), a host
program that used another backend, a panic, a timeout and a QEMU error. Every
backend runs even after a failure, and its report is printed in one piece. The
last lines give one `PASS` or `FAIL` and the run time per backend.

| Exit status | Meaning |
| --- | --- |
| 0 | everything matches |
| 1 | a difference, empty frame, panic, timeout, QEMU error or failed build |
| 2 | wrong usage, or a missing tool (toolchain, `xtensa-esp32-elf-gcc`, espflash, QEMU): nothing was checked |

| Variable | Meaning |
| --- | --- |
| `QEMU_XTENSA` | the QEMU to use |
| `QEMU_TIMEOUT` | seconds one QEMU run may take (default 120) |
| `JOBS` | backends at the same time (default: one per core and per 1.5 GB of available memory) |

Each backend has its own directory, `target/<backend>/`, with the two outputs in
`target.txt` and `host.txt`. Do not run the script twice at the same time for the
same backend.

The image never ends, so the script stops QEMU once the `END` line or a `PANIC`
line is out. A scenario that the host program does not have either is not
noticed here: `compare.sh` gets no list of required scenarios.

## selftest.sh

Runs `check.sh` on images with a fault and requires that it exits with 1 and
names the fault. The faults are crate features that are off by default:

| Feature | Fault |
| --- | --- |
| `selftest-panic` | the second scenario panics |
| `selftest-hang` | the second scenario never returns (run with a 15 s timeout) |
| `selftest-checksum` | the first checksum has a changed digit |
| `selftest-missing` | the first scenario is left out |
| `selftest-empty` | a scenario that draws nothing is added |
| `selftest-build` | the image does not compile |

It also runs `check.sh` with a `cargo` and an `espflash` that succeed without
writing anything (old products must not be used), and with `QEMU_XTENSA` pointing
to a missing file (exit status 2). It uses the `integer-math` backend unless
another one is named.

## The image

- `src/main.rs` calls `run_all` with a `FrameBuffer` on the main stack and a sink
  that writes to UART0.
- Release profile: opt-level 3, fat LTO, one codegen unit, `panic = "abort"`.
  `core` is built from source (`build-std`).
- QEMU writes UART0 with `-serial file:`. With `-serial stdio` and no terminal it
  printed nothing.
- The eFuse file is 124 zero bytes except `0x80` at offset 13 and `0x10` at
  offset 22 (chip revision v3.0).
- `Cargo.lock` must hold the same versions of the shared dependencies as
  `../Cargo.lock`. Otherwise the two sides are not the same code.

## Limits

- **It is not an on-board result.** Nothing is flashed.
- QEMU models the FPU in software, so rounding and subnormal behaviour of the
  real chip is not verified.
- Only one of the two cores runs the scenarios.
- Neither timing nor stack use is measured. The times that `check.sh` prints say
  how long the check takes, nothing about a processor.
