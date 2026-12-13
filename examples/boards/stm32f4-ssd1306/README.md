# stm32f4-ssd1306

Board example: `embedded-charts` on an STM32F411 ("Black Pill") driving a
128x64 SSD1306 OLED over I2C. It draws a line, bar and pie chart one after
another (2 s each), calling `flush()` after each.

**Status: build-verified only.** This project has never run this example on
hardware. Nothing here is a measurement taken on a board.

## Assumptions

- Board: STM32F411CE Black Pill, 25 MHz HSE crystal, SYSCLK 84 MHz.
- Display: SSD1306 128x64, I2C address `0x3C` (the `ssd1306` crate default).
- Pins: I2C1, PB8 = SCL, PB9 = SDA, 400 kHz, internal pull-ups not enabled
  (use the module's external pull-ups).
- Memory: 512K flash at `0x08000000`, 128K RAM at `0x20000000` (`memory.x`).

## No allocator

`embedded-charts` is used with `default-features = false` and features
`no_std`, `line`, `bar`, `pie`. No `alloc`, no `std`, no `#[global_allocator]`;
linking this crate guards issue #50.

## Build

```sh
cd examples/boards/stm32f4-ssd1306
cargo build --release --locked
```

The target (`thumbv7em-none-eabihf`) and the `-Tlink.x` link argument come from
`.cargo/config.toml`. This crate has its own `[workspace]` and `Cargo.lock` and
is not part of the root package.
