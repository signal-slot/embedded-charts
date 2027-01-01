# camera-ref

Host renderer for the camera check's reference frames, one screen at a time:
the M5Stack Core Basic (default) and the FRDM-MCXA153 shield.

## M5Stack Core Basic

The exact 320x240
Rgb565 pictures that `hardware/m5stack-core-basic/src/main.rs` leaves on the
ILI9342C panel (label strip in the top 16 rows, chart below), written as PNG
for the camera check. Standalone crate (empty `[workspace]`); no window, no SDL.

```sh
cd hardware/camera-check/render
cargo run --release --locked -- --out "$TMPDIR/refs"
# the same, named explicitly:
cargo run --release --locked -- --screen m5stack-core-basic --out "$TMPDIR/refs"
```

Writes `boot.png`, `line.png`, `bar.png`, `pie.png`, `k_sqrt.png`, `k_sin.png`,
`k_cos.png`, `k_line.png`, `k_rect.png` (default options: platform=native,
renderer=none) into the directory, creating it. Prints one line per frame,
`REF scn=<name> fnv=<8 hex> file=<path>`. Colours are the logical Rgb565
values as 8-bit RGB (the panel's BGR order and inversion are not applied).
Kernel frames are black below the label strip, because the kernels draw
nothing on the panel. Each chart frame is what a freshly reset board shows
after one run: on the board a run clears only its own chart area (kernels
none) and the strip, so charts of earlier runs stay until a reset.

The `fnv` is render's own picture hash (FNV-1a over the x, y and Rgb565 value
of every pixel drawn, in draw order; for `k_*` the result bits, hashed with
`GenericPlatform` because the board's `ESP32Platform` is xtensa only). It is
**not** the checksum the board reports, and it is not comparable with it: the
board's `fnv` for `line`, `bar` and `pie` is chart-bench's draw-stream
checksum (the `draw=` of `std` / `run kind=...`), and for `k_*` a hash of the
kernel results on the board's platform. For example (host runs at commit
`12df362c`) render's `line` fnv is `8915f7c0` while the reference example's `draw=` for
`line` is `ebb77cfe`; `bar` and `pie` differ too. Do not compare the two —
see "Two checksums" in [`../README.md`](../README.md#two-checksums). The fnv has one use:
it names render's own reference image, so you can tell that the PNG a camera
compare used is the frame render just wrote, and that render is stable across
runs.

To check a board run against the host, compare checksum lines, not pictures:
chart-bench's reference example prints the expected `RUN board=... draw=...`
lines, and `hardware/run.sh check` matches a board log against them (it runs
the example itself unless you give it a reference file):

```sh
cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --example reference -- m5stack-core-basic
hardware/run.sh check m5stack-core-basic core.log
```

## FRDM-MCXA153 shield

The Waveshare 2.8" ST7789 shield (320x240, landscape) on the FRDM-MCXA153, in
the panel orientation `hardware/frdm-shield` defines: its 128x64 one-bit
chart-bench frame scaled 2x at (32, 64) under a 16-row label strip
`<scn> fnv=<8 hex> lit=<n>`, plus the boot calibration pattern (white border,
corner squares TL red, TR green, BR blue, BL yellow).

```sh
cd hardware/camera-check/render
cargo run --release --locked -- --screen frdm-mcxa153 --out "$TMPDIR/frdm"
```

Writes `boot.png`, `line.png`, `bar.png`, `pie.png` (320x240). The charts are
drawn as `hardware/frdm-mcxa153` draws them for a `RUN` line (a cleared
`FrameBuffer`, `draw_scenario(&FRDM_MCXA153, &FRDM_MCXA153.standard[s], fb)`)
and laid out with `frdm_shield::draw_frame(panel, fb, "<scn>")`; boot is
`frdm_shield::draw_boot`. Prints (at commit `12df362c`; chart code changes often,
so other commits can print other values):

```
REF scn=boot fnv=ecc8a122 file=<dir>/boot.png
REF scn=line fnv=874a2b61 fb=0072c9ca lit=371 file=<dir>/line.png
REF scn=bar fnv=9668ce09 fb=e7dd3be0 lit=2244 file=<dir>/bar.png
REF scn=pie fnv=5aa5e979 fb=0a974213 lit=1522 file=<dir>/pie.png
```

- `fb` and `lit` are chart-bench's `FrameBuffer::fnv` / `lit`: what the
  board's RTT `RUN scn=<scn> ... fnv=<8 hex> lit=<n>` line reports for the
  same scenario (with the default `opt` switches; they act on `k_*` only) and
  what the shield's label strip shows. Match them to tell which frame the
  camera saw.
- `fnv` is the shield frame checksum: chart-bench's `HashTarget` draw-stream
  FNV-1a over every `frdm_shield` call into the panel (tags, areas, RGB565
  colours, in call order). frdm-shield defines no panel checksum of its own;
  firmware could get the same value by wrapping its display target in
  `chart_bench::HashTarget` around the same `frdm_shield` call. The board
  does not print it today: it names render's own shield reference image, and
  the board's `RUN` line and label strip carry `fb=` instead (see "Two checksums"
  in [`../README.md`](../README.md#two-checksums)).

Only `line`, `bar` and `pie` have shield references; the `k_*` scenarios draw
no chart frame worth a picture.

Tests: `cargo test --locked` (the M5Stack output, stdout and PNG bytes, is
pinned in `tests/cli.rs`; the shield references in `tests/frdm.rs`).
