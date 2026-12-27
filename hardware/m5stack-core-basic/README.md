# M5Stack Core Basic measurement firmware

Standalone crate that draws embedded-charts on an M5Stack Core Basic (ESP32,
ILI9342C 320x240 on SPI) and reports draw times and checksums on the serial
port. [../README.md](../README.md) has the commands and the line format,
[../MEASURING.md](../MEASURING.md) the measurement session.

## Toolchain

You need the `esp` Rust toolchain, **1.100 or newer**, installed with espup,
and espflash:

```sh
cargo install espup --locked
cargo install espflash --version 4.7.0 --locked
espup install --targets esp32
```

If you have an older `esp` toolchain, run `espup install` again. Then build in
this directory:

```sh
. ~/export-esp.sh
cargo build --release --locked
```

To flash, see [../README.md](../README.md). Flashing overwrites what is on the
board; that file also says how to back it up first.

## Boot check

[../m5stack-boot-check.sh](../m5stack-boot-check.sh) builds the firmware, boots
it in Espressif's QEMU (an emulated ESP32, chip v3.0) and waits for `READY` on
the emulated serial port. It then sends `list`, `scn k_sqrt` and `run 2`, and
checks that each answer is complete and has no `ERR`. No board is used. From
this directory:

```sh
../m5stack-boot-check.sh
```

| Exit code | Meaning |
|---|---|
| 0 | the firmware started and answered |
| 1 | failed: did not build, did not start or gave a wrong answer |
| 2 | a tool is missing, or the arguments are wrong |

If its header says so, the script also compares the standard line, bar and pie
scenarios with the host reference. The header has the exact list of commands and
the environment variables. The script downloads QEMU on x86_64 Linux only;
elsewhere, set `QEMU_XTENSA` to Espressif's `qemu-system-xtensa`.

A pass is not an on-board result, and the times printed in the emulator are not
measurements.

## A failed start

A good start prints this on the serial port, after the bootloader's lines:

```text
READY board=m5stack-core-basic backend=floating-point
```

(`backend=` names the math backend that was built in.) In a failed start the
last line is

```text
boot: Loaded app from partition at offset 0x10000
```

with neither `READY` nor `PANIC` after it. In the emulator, an older
`Cargo.lock` (esp-hal 1.2.3 with xtensa-lx-rt 0.23.0) built with the esp 1.100
toolchain did this.

## Chip revision

The image requires **ESP32 v3.0** or later. This shows the revision of a board:

```sh
espflash board-info --chip esp32 --port <tty>
```

On an older chip the bootloader prints `chip revision check failed. Required >=
v3.0, found ...` and restarts again and again (seen with an emulated v0.0
chip). Building as follows lowers the required revision:

| Chip | Build with |
|---|---|
| v1.x | `ESP_HAL_CONFIG_MIN_CHIP_REVISION=100 cargo build --release --locked` |
| v0.x | `ESP_HAL_CONFIG_MIN_CHIP_REVISION=0 cargo build --release --locked` |

This removes the bootloader's refusal, but esp-hal says that revisions below
v3.0 are not supported. Note the revision and the setting next to any
measurement from such a board.
