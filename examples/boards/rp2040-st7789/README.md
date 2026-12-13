# RP2040 + ST7789 example

Firmware example: draws a line, bar and pie chart with `embedded-charts` on a
240x240 ST7789 TFT driven by a Raspberry Pi Pico (RP2040) through `mipidsi`.

**Status: build-verified only.** This project has never flashed or run this
example on hardware. Pins, SPI speed, display offsets and colour inversion are
assumptions taken from common Pico + ST7789 breakouts and may need adjusting.

No global allocator: `embedded-charts` is used with `default-features = false`
and features `no_std`, `line`, `bar`, `pie` (no `std`, no `alloc`). Linking
guards issue #50.

## Assumptions

- Board: Raspberry Pi Pico, 12 MHz crystal, W25Q080-compatible flash
  (`rp2040-boot2` `BOOT_LOADER_W25Q080`).
- Display: 240x240 ST7789, Rgb565, colours inverted, SPI mode 0 at 32 MHz.

| Signal | Pico pin |
|--------|----------|
| SCK    | GP18 (SPI0) |
| MOSI   | GP19 (SPI0 TX) |
| CS     | GP17 |
| DC     | GP16 |
| RST    | GP20 |

Backlight and power are wired by the user (e.g. BL to 3V3).

Layout: line chart on the top 100 rows, bar chart bottom-left, pie chart
bottom-right.

## Build

```sh
cd examples/boards/rp2040-st7789
rustup target add thumbv6m-none-eabi
cargo build --release --locked
```

The ELF is `target/thumbv6m-none-eabi/release/rp2040-st7789`. This crate is a
standalone workspace and is not built by the root package.
