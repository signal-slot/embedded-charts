# The board examples' charts through their display drivers

`examples/boards/stm32f4-ssd1306` draws through the crate `ssd1306` over I2C and
`examples/boards/rp2040-st7789` through `mipidsi` over SPI. This crate runs the
same drivers and the same chart calls against a simulated bus, decodes the bytes
into the picture that the panel would show, and compares it with the same charts
drawn into a plain frame buffer.

**A simulated bus is not a display, and nothing here ran on a board.** It says
nothing about wiring, pull-ups, bus speed, waiting times, electrical behaviour
or the glass of a particular module.

```sh
tests/no-std-run/drivers/check.sh              # both maths backends
tests/no-std-run/drivers/check.sh --self-test  # the check notices faults
cd tests/no-std-run/drivers && cargo test      # decoders and copied code
```

Needs `qemu-system-arm`, `timeout`, `flock` and
`rustup target add thumbv6m-none-eabi`. `QEMU_TIMEOUT` (seconds, default 60)
limits each host or emulator run. A second `check.sh` started in the same
checkout, with or without `--self-test`, says that it waits and starts when the
first one has ended; the limits do not count that time.

## Lints and tests of this crate

On the host, in this directory:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo clippy --all-targets` and `cargo test --no-run` do not work with
`--target thumbv6m-none-eabi`: the tests in `tests/` and the host program need
`std`. The image and the library are checked and built with

```sh
cargo clippy --target thumbv6m-none-eabi --lib --bin image -- -D warnings
cargo build --release --target thumbv6m-none-eabi --bin image
```

## What runs where

The image is `thumbv6m-none-eabi` code on QEMU's `mps2-an385`: a **Cortex-M3
running Cortex-M0 (ARMv6-M) code**, not a Cortex-M0 core. The host program is
built from the same commit with the same maths backend. The backends are
`floating-point` and `integer-math`; neither enables the library's `std`.

The machine has 4 MiB of RAM at `0x20000000`, so the whole memory of both
controllers fits (1 KiB, and 240x320 pixels of 16 bit), and no window is cropped.

| File | Content |
| --- | --- |
| `src/examples.rs` | driver configuration and chart code of the examples, with the source lines |
| `src/bus.rs` | the embedded-hal 1.0 traits: I2C, SPI device, D/C and reset pins, delay |
| `src/oled.rs` | SSD1306: commands, page, horizontal and vertical mode, picture |
| `src/tft.rs` | ST7789: windows, memory write, memory access control, inversion, picture |
| `src/lib.rs` | draws, compares and prints |
| `tests/datasheet.rs` | the decoders against sequences written from the datasheets |
| `tests/rotations.rs` | the decoders against the drivers in all four rotations |
| `tests/examples.rs` | `src/examples.rs` against the examples, and the driver versions |

## Output

```text
PLAIN st7789 line fnv=248c3f15 lit=492
SETUP st7789 transactions=12 bytes=8 undocumented=none
PANEL st7789 line fnv=248c3f15 lit=492 transactions=2296 bytes=4636 off_glass=0
PROBLEMS st7789 none
```

`PLAIN` is the plain frame, `PANEL` the picture decoded from the bus, `fnv` an
FNV-1a checksum over all pixels and `lit` the number of pixels that are not
black. `off_glass` counts pixels written to controller memory that the 240x240
glass does not show. If the two pictures of one program differ, a `PIXELS` line
gives the number of pixels and the first one.

The check compares the host's `PLAIN` with the image's `PANEL`, and all other
lines of the two programs with each other. It fails on a different, missing or
blank picture (only the cleared screen may be blank), a `PROBLEMS` line that is
not `none`, a panic and a timeout. No checksum is stored.

The decoders report every command and parameter that they do not know, windows
outside the memory, incomplete commands and pixels, more pixels than a window
holds, and a panel that is off, asleep or not reset. Memory starts as noise, so
an area that is never written shows up.

`--self-test` runs one image with a changed pixel, a lost picture, an unknown
command, a panic and an endless loop, and requires the check to fail for that
reason, and to pass without a fault.

## Bus traffic

The same with both backends, except that the ST7789 line takes 4632 bytes with
`integer-math`. The ST7789 rows are what each step adds.

| Picture | Transactions | Bytes |
| --- | ---: | ---: |
| SSD1306 set-up | 17 | 43 |
| SSD1306, each of the three frames | 66 | 1096 |
| ST7789 set-up | 12 | 8 |
| ST7789 clear | 231 | 115211 |
| ST7789 line | 2296 | 4636 |
| ST7789 bar | 57 | 12855 |
| ST7789 pie | 1533 | 15427 |

An I2C transaction runs from start to stop condition; its address byte is not
counted. An SPI transaction is one `SpiDevice` call, for which a real bus selects
the chip once. `mipidsi` also makes one without bytes for each command without
parameters.

The SSD1306 driver has a buffer and sends all of it, because the examples clear
it before each chart. The ST7789 driver has none: the line chart arrives as
single pixels, which `mipidsi` groups into 328 windows for 514 pixels, so most of
its bytes are addresses. The number of transactions matters there more than the
number of bytes.

## Findings

- All pictures match, with both backends, on the host and on the emulated
  processor. Neither driver writes outside the glass or sends an unknown command.
- `ssd1306` sets the VCOMH deselect level to `40h` (`DBh 40h`,
  `VcomhLevel::Auto`). The datasheet lists `00h`, `20h` and `30h` only, and says
  that patterns outside its table can have unexpected results. It is a voltage
  and does not change which pixels are lit, so the check expects exactly this
  value and fails on any other.

## What the decoders assume

The datasheets describe the controllers, not the modules. Two properties of the
glass are taken from common modules, and a module that differs needs other driver
settings than the examples have:

- SSD1306, 128x64: SEG0 at the right and COM0 at the bottom, 64 rows, interleaved
  COM pins, supply from the charge pump. An upright picture with the driver's
  `Rotate0` follows from this.
- ST7789, 240x240 IPS: memory row 0 at the top, no offset, RGB filters, and a
  glass that needs inversion on for true colours. The example's
  `ColorInversion::Inverted` is right for such a glass only.

Not modelled, and reported if sent: scrolling, partial and idle mode, reading,
colour formats other than 16 bit per pixel.

## Sources

- Solomon Systech, *SSD1306 Advance Information*, Rev 1.1, Apr 2008, bound with
  the application note on the charge pump, Rev 0.4, Jan 2009:
  <https://academy.cba.mit.edu/classes/output_devices/OLED/SSD1306.pdf>
- Sitronix, *ST7789V Datasheet*, Version 1.3, 2014/03:
  <https://dl.espressif.com/dl/schematics/LCD_ST7789.pdf>
