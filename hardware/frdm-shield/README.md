# frdm-shield

Frame layout of the Waveshare 2.8" ST7789 shield (320x240, landscape) on the
FRDM-MCXA153. A 320x240 RGB565 frame (150 KiB) does not fit the board's 24 KiB
of RAM, so the panel shows chart-bench's 128x64 one-bit `FrameBuffer` scaled up.

| Area | Panel pixels |
|---|---|
| Label strip | rows 0..16, white `FONT_6X10` text, baseline at (4, 11): `<name> fnv=<8 hex> lit=<n>` |
| Frame | buffer pixel (x, y) is the 2x2 block at (32+2x, 64+2y); the 256x128 blit sits centred in rows 16..240 |
| Margins | black |
| Colours | on = `CSS_DEEP_SKY_BLUE`, off and background = black |

`draw_frame` streams the blit with one `fill_contiguous`, so a display driver
needs one window write. `draw_boot` draws the calibration pattern: 2-px white
border, 12x12 corner squares (TL red, TR green, BR blue, BL yellow) and the text
`frdm-mcxa153 shield ready` (from x = 16, clear of the red square).

Pure layout over any `DrawTarget<Color = Rgb565>`: no hardware, no alloc, no
`core::fmt`. The FRDM firmware (behind its `shield` feature) and the
camera-check renderer both use it, so they draw identical pixels.

```
cargo test --locked
cargo build --locked --target thumbv8m.main-none-eabi
```
