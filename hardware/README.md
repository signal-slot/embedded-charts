# embedded-charts on real boards

Two standalone crates (not part of the main package) that run the library on
hardware, without an allocator.

| Crate | Board | What it does |
|---|---|---|
| `frdm-mcxa153` | NXP FRDM-MCXA153 (Cortex-M33 without FPU, 128 KiB flash, 24 KiB RAM) | Draws a line, a bar and a pie chart into a 128x64 one-bit frame buffer and reports cycles, stack use and a frame checksum over RTT |
| `m5stack-core-basic` | M5Stack Core Basic (ESP32, ILI9342C 320x240 on SPI) | Draws the three charts straight to the panel (no frame buffer) and prints the draw times on the serial port |

## Running

```sh
# FRDM-MCXA153: the on-board MCU-Link, with probe-rs
cd hardware/frdm-mcxa153
cargo run --release

# M5Stack Core Basic: the esp toolchain (espup) and espflash
cd hardware/m5stack-core-basic
. ~/export-esp.sh
cargo run --release
```

Both write to the board's flash. Back up a board whose firmware you want to
keep first (`espflash read-flash 0 0x1000000 backup.bin`).

The probe may also be reached over USB/IP (`usbip attach -r <host> -b 1-1`),
for example through a serial-over-tailnet adapter; flashing is then slow, so
keep the image small.

Measurement protocol for both boards (command sequences, tables, removal rule): [MEASURING.md](MEASURING.md).

## First measurements (2026-12-13, version 0.4.0)

Release build, `opt-level = "s"`, LTO, features `no_std`, `line`, `bar`, `pie`
(floating-point backend through micromath).

FRDM-MCXA153, 128x64 one-bit frame buffer. Each scenario builds a
`StaticDataSeries<Point2D, 256>` (2092 bytes), builds the chart and draws it
once. Cycles are core clock cycles; the core clock was not measured.

| Scenario | Cycles | Stack |
|---|---|---|
| Line chart, 32 points | 207,692 | 17,740 bytes |
| Bar chart, 6 bars | 121,318 | 18,716 bytes |
| Pie chart, 5 slices, radius 28 | 11,122,894 | 11,148 bytes |

Flash: about 21 KiB for the three charts and the harness. Static RAM: about
2.1 KiB (1 KiB frame buffer, 1 KiB RTT buffer).

M5Stack Core Basic, drawn to the panel over 40 MHz SPI:

| Scenario | Time |
|---|---|
| Line chart, 48 points | 45 ms |
| Bar chart, 6 bars | 4 ms |
| Pie chart, 5 slices, radius 50 | 790 ms |

Application image: about 114 KiB.

What these runs showed: the stack use is too large for small MCUs, and the pie
chart is far slower than the other charts on both boards.
