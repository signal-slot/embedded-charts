# M5Stack Core Basic measurement firmware

Standalone crate that draws embedded-charts on an M5Stack Core Basic (ESP32,
ILI9342C 320x240 on SPI) and reports draw times and checksums on the serial
port. [../README.md](../README.md) has the commands and the line format,
[../MEASURING.md](../MEASURING.md) the measurement session.

## Toolchain

You need the `esp` Rust toolchain, **1.100 or newer**, installed with espup,
and espflash. The commands below install 1.100.0.0 (newer releases have not
been tried):

```sh
cargo install espup --locked
cargo install espflash --version 4.7.0 --locked
espup install --targets esp32 --toolchain-version 1.100.0.0
```

If you have an older `esp` toolchain, run that `espup install` command again.
Then build in this directory:

```sh
. ~/export-esp.sh
cargo build --release --locked
```

With an older toolchain cargo stops with `rustc ... is not supported by the
following packages`. Update the toolchain with the `espup install` command
above. Do not downgrade packages, although cargo suggests it. The earlier
package set (esp-hal 1.2.3) gave an image that hung before `main` with esp 1.99
and 1.100 (see [A failed start](#a-failed-start)). `--ignore-rust-version` does
not help either: the build still fails.

If you install a second toolchain with `espup install --name`, note that this
also moves the shared link `~/.espup/esp-clang` to it.

[Flashing](#flashing) has the commands for the board.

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

It also runs the standard line, bar and pie scenarios and compares them with
the host reference. When it builds the firmware itself, it also runs all 17
kernel variants and compares their checksums with the host values in
[../m5stack-kernels](../m5stack-kernels/README.md). The header of the script
says what it checks and lists its environment variables. The script downloads
QEMU on x86_64 Linux only; elsewhere, set `QEMU_XTENSA` to Espressif's
`qemu-system-xtensa`.

A pass is not an on-board result, and the times printed in the emulator are not
measurements.

## Lock and toolchain updates

A successful build does not show that the firmware starts. Run the boot check
after every change of `Cargo.lock` or of the toolchain.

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

The image requires **ESP32 v3.0** or later; `espflash board-info` shows the
revision of a board ([Flashing](#flashing)). On an older chip espflash stops
with `Minimum supported revision is 3.0` and writes nothing. Do not add
`--force`: in the emulator the image was then written, but the bootloader
printed `chip revision check failed. Required >= v3.0, found ...` and restarted
again and again (seen with an emulated v0.0 chip). Building as follows lowers
the required revision:

| Chip | Build with |
|---|---|
| v1.x | `ESP_HAL_CONFIG_MIN_CHIP_REVISION=100 cargo build --release --locked` |
| v0.x | `ESP_HAL_CONFIG_MIN_CHIP_REVISION=0 cargo build --release --locked` |

Give the same variable to the `cargo run` in [Flashing](#flashing), or it
builds the v3.0 image again.

This removes the bootloader's refusal, but esp-hal says that revisions below
v3.0 are not supported. Note the revision and the setting next to any
measurement from such a board.

## Flashing

**None of these commands has been tried on a board.** `<tty>` is the board's
serial port. You need espflash 4.7.0 ([Toolchain](#toolchain) has the install
line).

1. Check the chip before writing anything. The revision must be v3.0 or later
   (see [Chip revision](#chip-revision)):

   ```sh
   espflash board-info --port <tty>
   ```

2. Optional: back up the flash, because flashing overwrites what is on the
   board. `<size>` is the flash size that `board-info` prints (`0x1000000` for
   16MB, `0x400000` for 4MB):

   ```sh
   espflash read-flash 0 <size> backup.bin --port <tty>
   ```

   To restore it:

   ```sh
   espflash write-bin 0x0 backup.bin --port <tty>
   ```

   `read-flash` could not be completed in the emulator. Only a 256 KiB file was
   restored there with `write-bin`, not a full backup. Do not rely on a backup
   as your only copy of something you need.

3. Build and flash, in this directory:

   ```sh
   . ~/export-esp.sh
   cargo run --release --locked -- --port <tty>
   ```

   It stays in espflash's monitor. Ctrl+C leaves it and frees the port.

## First look at the screen

After `READY`, expect a **black screen with the backlight on**. The firmware
only clears to black and draws nothing until it gets a command. In a dim room
the black screen should still glow faintly.

The first visible test is this command:

```text
run kind=bar
```

It should draw light blue bars (the profile's deep sky blue,
[../chart-bench/src/profile.rs](../chart-bench/src/profile.rs)) at the bottom
left, on black, with a white label along the top.

**This table is derived from the code and data sheets. It has not been
confirmed on a board.**

| What you see | Likely meaning |
|---|---|
| Light blue bars on black, white label along the top | Panel set-up is right |
| Orange-red bars on **white** | Inversion is wrong, probably an older TN panel (M5Stack's documentation says the panel changed from TN to IPS in July 2019) |
| Orange or gold bars on black | Red and blue are swapped |
| Label mirrored, upside down or sideways | The MADCTL setting (rotation and mirroring) is wrong |
| Backlight on, still black, but `RUN` and `END` lines arrive | The panel does not take commands or pixels: check reset, CS, DC and SPI, then try a lower SPI clock |
| Noise, stripes or partial drawing | Possibly the 40 MHz SPI clock or the wiring: try 10 MHz |
| White and unchanging | The panel was probably never initialised |
| No glow at all in a dim room | The backlight is off: check GPIO32 and power |

## Traps in a serial session

[../MEASURING.md](../MEASURING.md) has the session itself. **None of this has
been tried on a real board.** It comes from trials with the emulated firmware
and from the scripts and sources.

- **Enter in the espflash monitor gets no answer.** `cargo run --release` ends in
  that monitor. By the espflash 4.7.0 source, Enter sends only CR there. The
  firmware ignores CR and acts on LF. Ctrl+J should send LF, but nobody has
  tried it. Close the monitor (Ctrl+C), because it holds the port. Then use
  [../run.sh](../run.sh), or a terminal that sends LF, such as
  `picocom --omap crlf` (tried against the emulator).
- **`READY` is printed once per boot.** A terminal opened later may not show it.
  The firmware still answers `list`.
- **Several commands for `run.sh`** go in one argument, joined with `;`, such as
  `'list; std'`. An argument with several lines runs only its first line.
- **Sending by hand:** send one line and wait for `END` before the next. In the
  emulator, input beyond 128 bytes sent during a draw was lost, usually without
  any `ERR`. `ERR uart rx error` means that input was lost or damaged and that
  line was not run: send the command again.
- **A failed start through `run.sh`** prints `no READY within 15s`, then
  `no END within 300s (RUN_CMD_TIMEOUT)`, and exits with 2 about 315 seconds
  after flashing. The boot loader's last lines are not on the terminal. They are
  only in the file named by `RUN_RAWLOG`, so set it for the first run. For a
  board on a local port, from the repository root:

  ```sh
  RUN_NO_ATTACH=1 RUN_PORT=<tty> RUN_RAWLOG=m5-raw.log hardware/run.sh m5stack-core-basic list
  ```

- **Another math backend:** the `READY` line names it, and the pie checksum
  depends on it. Give `RUN_FEATURES=<backend>` to `hardware/run.sh check` only.
  In a flashing run the firmware build would refuse it. To build another
  backend, see [Math backend](../README.md#math-backend).
- **`PANIC` means reset.** In the emulator, a forced stack overflow printed only
  `PANIC .../esp-hal-1.3.0/src/exception_handler/mod.rs:31`. The line number is
  specific to esp-hal 1.3.0. After a `PANIC` the firmware answers nothing until
  a reset.
