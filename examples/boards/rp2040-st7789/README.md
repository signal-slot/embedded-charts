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
- Display: 240x240 ST7789, Rgb565, colours inverted, SPI mode 0. SPI clock: 32 MHz
  requested, 31.25 MHz actual (divided from the 125 MHz peripheral clock).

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

## Flash

Not run on a board by this project. Use one of these, from the crate directory.

With a debug probe on the SWD pins and [probe-rs](https://probe.rs/):

```sh
probe-rs run --chip RP2040 target/thumbv6m-none-eabi/release/rp2040-st7789
```

`probe-rs run` stays attached after flashing; press Ctrl+C to leave it.

Without a probe, over USB: hold BOOTSEL while plugging in the Pico, wait for
its drive to be mounted, then run:

```sh
cargo install elf2uf2-rs
elf2uf2-rs -d target/thumbv6m-none-eabi/release/rp2040-st7789
```

`-d` is the deploy option of `elf2uf2-rs` 2.2.0; check `elf2uf2-rs --help` if
you have a different version.

## Errors

The program unwraps the results of display set-up, chart building and drawing.
Any error halts it without a message (the panic handler only waits in a loop).

## Using a copy of this crate

`Cargo.toml` points at this repository with `path = "../../.."`, which breaks
if you copy the crate elsewhere. In a copy, replace `path` with a registry
dependency (`version = "0.4"`) or a git dependency
(`git = "https://github.com/signal-slot/embedded-charts"`), keeping
`default-features = false` and the `features` list. Then run the first build
without `--locked`, so that Cargo can update `Cargo.lock`.
