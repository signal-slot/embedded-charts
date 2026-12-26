# combined-ref

One 320x240 reference picture of the M5Stack Core Basic's panel with the line,
bar and pie charts together, for calibrating the camera corners with
`../calibrate`. Against a picture of one chart the corner fit is often wrong,
sometimes without a warning, because that chart leaves most of the panel
empty.

The picture is computed on the host. It was not compared with a real board,
and no camera was used to make or test this crate.

## Why the board can show all three

On `hardware/m5stack-core-basic` a chart run clears only its own chart area
and the label strip, the top 16 rows:

- the area: `prepare` in `src/panel.rs` (lines 142-144), called before every
  draw by `src/bench.rs` (lines 134 and 148) and `src/switches.rs` (lines 556
  and 563);
- the strip: `label` in `src/main.rs` (lines 183-184, `STRIP` on line 78).

The whole panel is cleared only at boot (`src/main.rs` line 269). So after a
reset, the runs line, bar and pie leave all three charts on the panel.

The chart areas are the viewports of chart-bench's `M5STACK_CORE_BASIC`
profile: line `8,16 304x96`, bar `8,124 148x108`, pie `164,124 148x108`. They
do not overlap each other or the strip, so the run order only decides which
label the strip shows. A test draws the three charts and checks that no pixel
falls outside its area.

## Make the picture

From the repository root:

```sh
refs="${TMPDIR:-$HOME/.cache}/camera-refs"
(cd hardware/camera-check/render && cargo run --release --locked -- --out "$refs")
(cd hardware/camera-check/combined-ref && cargo run --release --locked -- --in "$refs" --out "$refs/combined.png")
echo "$refs/combined.png"
```

`--in` is a directory with `line.png`, `bar.png` and `pie.png` as `../render`
writes them (320x240, 8-bit RGB). `--order` gives the order of the runs on the
board, default `line,bar,pie`; each of the three appears once. The strip is
the last chart's, and everything outside the strip and the chart areas is
black.

Exit status: 0 done, 1 a picture is missing or unusable (or the output can't
be written), 2 bad arguments.

The result is only as right as render's pictures. A `camera-ref` that builds
its own charts (`chart_line` and `chart_bar` in `../render/src/lib.rs`)
instead of calling chart-bench's `draw_scenario` draws 12 px bars where the
board draws 16 px, and other line data from point 37 on. Check that before
using the picture at the board.

## Calibrate with it

1. Reset the board, then send `std` (or run line, bar and pie one after the
   other, in the order given to `--order`). Opening the serial port may itself
   reset the board, so keep one session open for all three.
2. Take a still (see `../../CAMERA.md` "Access").
3. From `hardware/camera-check/calibrate`, with your still and rough corners:

   ```text
   cargo run --release --locked -- \
       --capture still.jpg --reference <refs>/combined.png \
       --ignore 0,0,320,16 \
       --corners x0,y0,x1,y1,x2,y2,x3,y3 --save-warped warped.png
   ```

   Leave the strip out with `--ignore`: the board's label has a time and the
   board's checksum, render's has its own hash.
4. Read standard error for warnings and look at `warped.png`, whatever the
   exit status.

## How good the fit is

`tests/calibrate.rs` draws the picture into synthetic stills (perspective,
rotation by -5.5, 3 and 178 degrees, 0.5 camera px per panel px, blur, noise,
another label in the strip) and starts 5 to 6 camera px off each corner. The
largest corner error is 1.25 camera px, 2.5 panel px, in the case where the
second-start warning fires. So a fit here is not good to a single panel pixel.
The stills are far cleaner than a real one.

## Tests

```sh
cargo test --locked -- --nocapture
```
