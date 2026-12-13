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

## M5Stack Core Basic: commands on the serial port

One flash serves every measurement. The firmware speaks the protocol of
[chart-bench](chart-bench/src/lib.rs) (profile `m5stack-core-basic`) on UART0,
the USB serial port, 115200 8N1. After boot (opening the port may reset the
board through DTR/RTS) it prints

```text
READY board=m5stack-core-basic backend=floating-point
```

Then send one command per line (`\n`, `\r\n` accepted, at most 80 bytes) and
read until the line `END` before sending the next; bytes sent during a draw
wait in the 128-byte UART FIFO.

| Command | Output |
|---|---|
| `list` | `SCENARIO name=line48 kind=line n=48 radius=0`, `... name=bar6 ...`, `... name=pie5r50 kind=pie n=5 radius=50` |
| `std [reps=<n>]` | one `RUN` line per standard scenario (line48, bar6, pie5r50) |
| `run kind=<line\|bar\|pie> [n=<count>] [radius=<r>] [reps=<n>]` | one `RUN` line; omitted parameters default to that kind's standard scenario; line/bar n 1..256, pie n 1..16, radius 1..54, reps 1..1000 |
| `help` | `INFO` lines |
| anything else | `ERR <reason>` |

```text
RUN board=m5stack-core-basic name=bar6 kind=bar n=6 radius=0 reps=1 ok=1 cycles=- us=<mean> stack=- draw=65148d25 fnv=- lit=-
END
```

`us` is the mean of `reps` draws to the panel (40 MHz SPI), measured with the
esp-hal system timer; the viewport is cleared before each draw, outside the
timing. `draw` is the FNV-1a checksum of the draw calls the chart made
(chart-bench's `HashTarget`: position and colour of every pixel, every
`fill_solid` and `fill_contiguous` area and colour, in call order), taken on
one extra untimed draw. It is the same for the same scenario on the host:
compare it with chart-bench's host run (`NullTarget`), not with a photo.
`stack`, `fnv` and `lit` are `-`: the panel keeps no frame and the stack is
not measured. The top 16 rows show `<name> us=<us> draw=<hex>` of the last
`RUN` line.

The math backend is a build-time choice (the `chart-bench` features in
`m5stack-core-basic/Cargo.toml`, printed in `READY`); only `floating-point`
builds embedded-charts as `no_std`.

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
