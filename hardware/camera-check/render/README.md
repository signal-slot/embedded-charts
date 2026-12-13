# camera-ref

Host renderer for the M5Stack Core Basic reference frames: the exact 320x240
Rgb565 pictures that `hardware/m5stack-core-basic/src/main.rs` leaves on the
ILI9342C panel (label strip in the top 16 rows, chart below), written as PNG
for the camera check. Standalone crate (empty `[workspace]`); no window, no SDL.

## Render

```sh
cd hardware/camera-check/render
cargo run --release --locked -- --out "$TMPDIR/refs"
```

Writes `boot.png`, `line.png`, `bar.png`, `pie.png`, `k_sqrt.png`, `k_sin.png`,
`k_cos.png`, `k_line.png`, `k_rect.png` (default options: platform=native,
renderer=none) into the directory, creating it. Prints one line per frame,
`REF scn=<name> fnv=<8 hex> file=<path>`; the fnv is the one the firmware
shows in its label. Colours are the logical Rgb565 values as 8-bit RGB (the
panel's BGR order and inversion are not applied). Kernel frames are black
below the label strip, because the kernels draw nothing on the panel. Their
fnv is computed with `GenericPlatform` (the board's `ESP32Platform` is xtensa
only), so for `k_*` the hex in the label may differ from the board's; the
chart fnvs (`line`, `bar`, `pie`) are exact.

Tests: `cargo test --locked`.
