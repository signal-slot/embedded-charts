# Colour types on an emulated Cortex-M0 build

Draws every chart type, the axes, the grid and the legend with the
embedded-graphics colour types `BinaryColor`, `Gray4`, `Gray8`, `Rgb565` and
`Rgb888` into a 128x64 frame, once on the host and once as
`thumbv6m-none-eabi` code on QEMU's `mps2-an385`, and compares the two.

`mps2-an385` is a **Cortex-M3 running Cortex-M0 (ARMv6-M) code**. This is not a
Cortex-M0 core, and not a board.

```sh
tests/no-std-run/colours/check.sh              # both maths backends
tests/no-std-run/colours/check.sh --self-test  # the check notices faults
```

Needs `qemu-system-arm`, `timeout` and
`rustup target add thumbv6m-none-eabi`. `QEMU_TIMEOUT` (seconds, default 120)
limits each emulator run.

## What is compared

For each case the image and the host print the name, colour type, result,
FNV-1a checksum over the raw colour value of every pixel, and the number of
pixels that differ from the cleared colour:

```text
CASE bar gray4 ok fnv=6fc6edb5 lit=3258
```

Both are built from the same commit in the same run; no expected value is
stored. The two maths backends are `floating-point` (the library's `no_std`
feature) and `integer-math`; neither enables the library's `std` feature, which
the `BACKEND` line of both sides shows. The check fails on a different line, a
missing case, a case that does not return `Ok` or draws nothing, a panic and a
timeout.

`--self-test` builds images with one deliberate fault each (a changed pixel, a
skipped case, a panic, an endless loop; features `inject-*`) and requires the
comparison to fail for that reason.

## Chart type against colour type

"works" means: compiles, returns `Ok`, draws something, and the emulated picture
equals the host's with both backends. Every chart type compiles with all five
colour types. The "bound" column is what a colour type other than these has to
satisfy.

| Chart type | BinaryColor | Gray4 | Gray8 | Rgb565 | Rgb888 | Bound on the colour type `C` |
|---|---|---|---|---|---|---|
| line | works | works | works | works | works | `From<Rgb565> + 'static` |
| smoothed line | works | works | works | works | works | `From<Rgb565> + 'static` |
| curve | works | works | works | works | works | `From<Rgb565> + 'static` |
| bar | works | works | works | works | works | `From<Rgb565>` |
| pie | works | works | works | works | works | `From<Rgb565>` |
| donut | works | works | works | works | works | `From<Rgb565>` |
| scatter | works | works | works | works | works | `From<Rgb565> + 'static` |
| gauge | works | works | works | works | works | `From<Rgb565>` |
| stacked bar | works | works | works | works | works | `From<Rgb565>` |
| stacked line | works | works | works | works | works | `From<Rgb565>` |
| heatmap | works | works | works | works | works | `PixelColor` |
| box plot | works | works | works | works | works | `From<Rgb565>` |
| error bars | works | works | works | works | works | `From<Rgb565>` |
| custom chart | no draw method | no draw method | no draw method | no draw method | no draw method | (draws nothing) |
| axes | works | works | works | works | works | `From<Rgb565>` |
| grid | works | works | works | works | works | `From<Rgb565> + 'static` |
| legend | works | works | works | works | works | `From<Rgb565>` |

The five types also satisfy `Into<Rgb888> + From<Rgb888>`, which
`ColorRamp::color_at_blended` and the `anti_alias` options need. Anti-aliased
drawing is not run here.

## Limits of the cases

- Colours that carry data are set explicitly where the API allows it. The
  default colours are not tried; `tests/one_bit_display.rs` records which of
  them disappear on a one-bit display.
- The layer colours of the stacked charts are `Rgb565` in the public API and are
  converted while drawing.
- Axis labels and legend text are drawn in `Rgb565::BLACK` whatever the label
  and text styles say, so they are invisible on a black (`Off`) background. The
  `axes` and `legend` cases therefore draw dark on light paper.
- A match shows that host and emulator agree, not that the picture is right.
