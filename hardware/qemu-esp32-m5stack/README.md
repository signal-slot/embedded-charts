# Core Basic firmware in Espressif's QEMU

Builds [`../m5stack-core-basic`](../m5stack-core-basic), boots it on QEMU's
`esp32` machine, sends `std` and compares the `RUN` lines with the host
reference of the same commit (`../run.sh check m5stack-core-basic`, so times
are not compared). It needs no board.

**This is an emulator pass.** It shows that the firmware starts, takes a
command and makes the same draw calls as the host. It shows nothing about the
panel, the wiring or draw times. The `us=` values in the log are emulator times,
not measurements.

## What it proves now

The committed firmware builds, starts, answers `std` (the line, bar and pie
scenarios) and its `RUN` lines match the host. A firmware that does not start
fails here with `FAIL: READY is missing`.

The start-up fault this directory was made for is fixed. With esp-hal 1.2.3
(xtensa-lx-rt 0.23.0) and rustc 1.99 or later, the image built without warnings
but hung before `main`: the last line was `boot: Loaded app from partition at
offset 0x10000`, with neither `READY` nor `PANIC`. The committed `Cargo.lock`
now has esp-hal 1.3.0.

## Difference from the boot check

[`../m5stack-boot-check.sh`](../m5stack-boot-check.sh) is the check that the
gate (`scripts/ci/gate.sh`) runs. It also boots the firmware in QEMU, and goes
further: it compares the kernel checksums with host values, runs the largest
charts and the TFT renderer and sends an over-long line. This check is the
smaller one and is not part of the gate. It sends `std` only. It can also boot a
ready flash image (`--image`) or judge a saved serial log (`--log`).

For flashing a board, follow
[`../m5stack-core-basic/README.md`](../m5stack-core-basic/README.md#flashing).

## Needs

- The esp Rust toolchain and `espflash`
  ([`../m5stack-core-basic/README.md`](../m5stack-core-basic/README.md#toolchain)).
- A stable Rust for the host reference, `git`, and `realpath`.
- Espressif's `qemu-system-xtensa`, named by `QEMU_XTENSA`. Tested with release
  [`esp-develop-9.2.2-20261109`](https://github.com/espressif/qemu/releases/tag/esp-develop-9.2.2-20261109),
  asset `qemu-xtensa-softmmu-...-x86_64-linux-gnu.tar.xz`; check it against the
  release's `...-checksum.sha256` file before unpacking. The scripts here
  download no tools.

## Running

```sh
export QEMU_XTENSA=/path/to/qemu/bin/qemu-system-xtensa
hardware/qemu-esp32-m5stack/check.sh
hardware/qemu-esp32-m5stack/selftest.sh
```

`check.sh` builds a copy of the sources under `target/` (ignored by git); the
firmware crate is not edited. It exits 0 on a pass, 1 when the check fails (no
`READY`, a changed checksum, a missing line, a `PANIC` line, a timeout) and 2
when it cannot run (usage, missing tool, build failure).
`check.sh --log <file>` judges a saved serial log, and `check.sh --help` lists
the environment variables.

`selftest.sh` edits the host reference to show each failure, drives `check.sh`
with a stand-in for QEMU to show the timeouts and a start that hangs before
`main`, and checks that the committed firmware passes. `selftest.sh --no-build`
leaves out that last case and needs neither QEMU nor the esp toolchain.

## How the emulator is set up

`espflash save-image --chip esp32 --flash-size 4mb --merge` makes the flash
image. An eFuse file of 124 bytes, all zero except byte 13 = `0x80` and byte 22 =
`0x10`, gives the emulated chip revision v3.0. QEMU runs with `-machine esp32`
and UART0 on stdio; `std` is sent after `READY`.
