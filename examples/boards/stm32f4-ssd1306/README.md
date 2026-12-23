# stm32f4-ssd1306

Board example: `embedded-charts` on an STM32F411 ("Black Pill") driving a
128x64 SSD1306 OLED over I2C. It draws a line, bar and pie chart one after
another (2 s each), calling `flush()` after each. The pie alternates lit and
unlit slices, with a 1 px circle around it so that the unlit ones can be seen.

**Status: build-verified only.** This project has never run this example on
hardware. Nothing here is a measurement taken on a board.

## Assumptions

- Board: STM32F411CE Black Pill, 25 MHz HSE crystal, SYSCLK 84 MHz.
- Display: SSD1306 128x64, I2C address `0x3C` (the `ssd1306` crate default).
- Pins: I2C1, PB8 = SCL, PB9 = SDA, 400 kHz, internal pull-ups not enabled
  (use the module's external pull-ups).
- Memory: 512K flash at `0x08000000`, 128K RAM at `0x20000000` (`memory.x`).

| SSD1306 module | Black Pill |
|----------------|------------|
| VCC            | 3V3        |
| GND            | GND        |
| SCL            | PB8        |
| SDA            | PB9        |

## No allocator

`embedded-charts` is used with `default-features = false` and features
`no_std`, `line`, `bar`, `pie`. No `alloc`, no `std`, no `#[global_allocator]`;
linking this crate guards issue #50.

## Build

```sh
cd examples/boards/stm32f4-ssd1306
rustup target add thumbv7em-none-eabihf
cargo build --release --locked
```

The target (`thumbv7em-none-eabihf`) and the `-Tlink.x` link argument come from
`.cargo/config.toml`. This crate has its own `[workspace]` and `Cargo.lock` and
is not part of the root package.

The ELF is `target/thumbv7em-none-eabihf/release/stm32f4-ssd1306`.

## Flash

Not run on a board by this project. Connect a debug probe (for example an
ST-Link) to the SWDIO, SWCLK and GND pins, install
[probe-rs](https://probe.rs/), then run from the crate directory:

```sh
probe-rs run --chip STM32F411CE target/thumbv7em-none-eabihf/release/stm32f4-ssd1306
```

`probe-rs run` stays attached after flashing; press Ctrl+C to leave it.

## Errors

The program unwraps the results of display set-up, chart building and drawing.
Any error halts it without a message (`panic-halt`); the display is not
updated after that.

Not every failure becomes an error: the HAL waits for the clock (HSE crystal
ready, PLL ready) and for the I2C status bits without a timeout. A crystal that
never starts therefore hangs the program before anything is drawn. A stuck I2C
bus, for example one without pull-ups, would probably hang it too (inferred from
the code, not tested).

## Using a copy of this crate

`Cargo.toml` points at this repository with `path = "../../.."`, which breaks
if you copy the crate elsewhere. In a copy, replace `path` with a registry
dependency (`version = "0.4"`) or a git dependency
(`git = "https://github.com/signal-slot/embedded-charts"`), keeping
`default-features = false` and the `features` list. Then run the first build
without `--locked`, so that Cargo can update `Cargo.lock`.
