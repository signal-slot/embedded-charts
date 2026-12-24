# Core Basic firmware in Espressif's QEMU

Builds [`../m5stack-core-basic`](../m5stack-core-basic), boots it on QEMU's
`esp32` machine, sends `std` and compares the `RUN` lines with the host
reference of the same commit (`../run.sh check m5stack-core-basic`, so times
are not compared). It needs no board.

**This is an emulator pass.** It shows that the firmware starts, takes a
command and makes the same draw calls as the host. It shows nothing about the
panel, the wiring or draw times. The `us=` values in the log are emulator times,
not measurements.

## The fault it catches

Built with rustc 1.99 or later (the current `esp` toolchain) and the committed
`Cargo.lock` (esp-hal 1.2.3), the firmware compiles without warnings and never
reaches `main`: a flashed board prints no `READY`. `xtensa-lx-rt` 0.23.0 wrote
`Reset` as three `global_asm!` blocks and relied on them staying in source
order, which rustc no longer does (esp-hal PR #6497). esp-hal 1.3.0 brings
`xtensa-lx-rt` 0.24.0, which fixes it.

Two ways out:

- **[`esp-hal-1.3.patch`](esp-hal-1.3.patch)**: requires esp-hal 1.3 and updates
  the firmware's lock file. From the repository root:
  `git apply hardware/qemu-esp32-m5stack/esp-hal-1.3.patch`.
- **Keep esp-hal 1.2.3 and build with esp toolchain 1.98.1.0.** Install it under
  its own name (this also repoints `~/.espup/esp-clang`):

  ```sh
  espup install -v 1.98.1.0 -a esp-1981 -t esp32 -f ~/export-esp-1981.sh
  ESP_TOOLCHAIN=esp-1981 ESP_EXPORT=~/export-esp-1981.sh \
      QEMU_XTENSA=... hardware/qemu-esp32-m5stack/check.sh
  # for a board:
  . ~/export-esp-1981.sh
  RUSTUP_TOOLCHAIN=esp-1981 hardware/run.sh m5stack-core-basic std
  ```

esp-hal supports ESP32 silicon revision v3.0 or later only. `espflash
board-info` prints a board's revision.

## Needs

- The esp Rust toolchain and `espflash` (see [`../README.md`](../README.md),
  "Building the Core Basic firmware").
- A stable Rust for the host reference, `git`, and `realpath`.
- Espressif's `qemu-system-xtensa`, named by `QEMU_XTENSA`. Tested with release
  [`esp-develop-9.2.2-20261109`](https://github.com/espressif/qemu/releases/tag/esp-develop-9.2.2-20261109),
  asset `qemu-xtensa-softmmu-...-x86_64-linux-gnu.tar.xz`; check it against the
  release's `...-checksum.sha256` file before unpacking. The scripts download no
  tools.

## Running

```sh
export QEMU_XTENSA=/path/to/qemu/bin/qemu-system-xtensa
hardware/qemu-esp32-m5stack/check.sh --patched   # with the patch: passes
hardware/qemu-esp32-m5stack/check.sh             # as committed
hardware/qemu-esp32-m5stack/selftest.sh
```

As committed, `check.sh` fails with `FAIL: READY is missing` while the firmware
has the fault, and passes once the crate or the toolchain is fixed. The patch is
applied to a copy under `target/` (ignored by git); the firmware crate is not
edited. `--patched` also works after the patch has landed.

`check.sh` exits 0 on a pass, 1 when the check fails (no `READY`, a changed
checksum, a missing line, a `PANIC` line, a timeout) and 2 when it cannot run
(missing tool, build failure, patch that no longer applies).
`check.sh --log <file>` judges a saved serial log, and `check.sh --help` lists
the environment variables.

`selftest.sh` edits the host reference to show each failure, drives `check.sh`
with a stand-in for QEMU to show the timeouts, and builds the unpatched firmware
to show the missing `READY` (reported as `SKIP` once the fault is gone).
`selftest.sh --no-build` leaves out that last case and needs neither QEMU nor the
esp toolchain.

The patched image can be flashed without editing the crate, after
`check.sh --patched`:

```sh
RUN_ELF=$PWD/hardware/qemu-esp32-m5stack/target/patched/cargo/xtensa-esp32-none-elf/release/m5stack-core-basic-demo \
    hardware/run.sh m5stack-core-basic std
```

## How the emulator is set up

`espflash save-image --chip esp32 --flash-size 4mb --merge` makes the flash
image. An eFuse file of 124 bytes, all zero except byte 13 = `0x80` and byte 22 =
`0x10`, gives the emulated chip revision v3.0. QEMU runs with `-machine esp32`
and UART0 on stdio; `std` is sent after `READY`.
