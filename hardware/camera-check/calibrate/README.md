# camera-calibrate

Refines a screen's four corners in a tailvision-02 still. `camera-compare`
needs these corners (`--corners` or a calibration file such as
`../fixtures/tailvision-02.toml`). On this rig the panel's black edge can't
be told apart from the bezel, so the corners come from the content. Put a
known frame on the panel and take a still. Start from rough corners and
straighten the still to the reference's size with a homography. The tool then
moves each corner, and then the whole quad, by ±step in x and y, and keeps
the move that most raises the correlation between the straightened luma and
the reference luma (both box-blurred, radius 1). It repeats with steps of 4,
2, 1, 0.5 and 0.25 capture px. This is the procedure that produced the
M5Stack calibration of 2026-12-13, made into a tool.

Standalone crate (empty `[workspace]`, own `Cargo.lock`). It is not part of
the embedded-charts package. Its only dependency is `../compare`
(`camera-compare`) as a path library, which provides image loading, the
homography and the colour warp. No window, SDL or OpenCV.

    cargo run --release --locked -- --help
    cargo test --locked

## Usage

    camera-calibrate --capture <still.(jpg|png)> --reference <ref.png>
                     --corners x0,y0,x1,y1,x2,y2,x3,y3
                     [--ignore x,y,w,h]... [--save-warped <out.png>]

* `--corners`: rough top-left, top-right, bottom-right and bottom-left
  **outer corners of the visible panel area**, in capture pixels, in *panel*
  order. TL is the corner of the panel's pixel (0,0), even when the panel
  appears rotated or upside down in the still. This is the same convention
  as `camera-compare`.
* `--reference`: a PNG of exactly what the panel shows (320x240 for both
  screens). The view is straightened to the reference's size.
* `--ignore x,y,w,h` (repeatable): a reference-pixel rectangle left out of
  the correlation. Use it for anything that differs from the reference, for
  example `--ignore 0,0,320,16` for a status strip whose text changes from
  run to run.
* `--save-warped`: the capture straightened with the refined corners, for a
  side-by-side look with the reference.

Output (stdout):

    start correlation=0.5709 corners=[896.0, 226.0, 1052.0, 210.0, 1063.0, 328.0, 907.0, 343.0]
    end correlation=0.8350 moves=19 evaluations=481
    corners = [892.0, 222.2, 1045.5, 206.0, 1058.8, 321.8, 906.0, 338.8]

The last line is rounded to 0.1 px and can be pasted as it is under the
screen's section of `fixtures/tailvision-02.toml`. The search is
deterministic: the same inputs always give the same corners.

| exit | meaning |
|------|---------|
| 0 | done (whatever the correlation; read it) |
| 2 | error: bad arguments, unreadable image, degenerate corners, reference flat or fully ignored |

### What the numbers mean

On the dark-room M5Stack still (`../fixtures/tailvision-02-2026-12-13-dark.jpg`
against `old-frame-0fa795b.png`) the correlation rises from 0.57 at the
README's rough corners to 0.835. The result is within 0.5 px of the
committed calibration. Treat an end correlation above about 0.8 as a good
fit for a frame with plenty of content. A low end value (below about 0.6)
means one of these: the panel did not show the reference, the rough corners
were too far off (the search only climbs uphill, so it can stop at a local
maximum), or the reference has too little structure. The tested starts
are 3 to 5 px off (synthetic) and up to 7 px off (the real still), at about
0.5 capture px per panel px, the scale of both screens on tailvision-02.

## Procedure: calibrate a screen

1. **Show known content.** Flash the board and select a scenario whose
   frame you can render exactly. Choose a bright frame with structure all the
   way to the edges (bars, a pie, a line chart). A blank or one-colour panel
   cannot be calibrated this way. Render the matching 320x240 reference with
   `../render`.
2. **Take a still.** Use the fixed-exposure `cvi-still` command from
   `../../CAMERA.md` "Access". Work at full resolution (2304x1296),
   because the calibration file holds full-resolution corners.
3. **Rough corners.** Read the panel's four corners off the still, within a
   few pixels. Use the screen's `rough_corners` in `tailvision-02.toml` if
   they are there, or the old `corners` if the camera or board moved only a
   little. If the panel edge is invisible, estimate the corners from content
   at known panel positions. Remember the panel order: TL is panel pixel
   (0,0).
4. **Refine.**

       cargo run --release --locked -- \
           --capture still.jpg --reference ref.png \
           --corners x0,y0,x1,y1,x2,y2,x3,y3 \
           --save-warped warped.png

   Check that the end correlation is well above the start and above about
   0.8. Look at `warped.png` next to `ref.png`: content must reach the same
   edges. If the correlation stays low, improve the rough corners and run
   again.
5. **Check a second scenario.** Show a different frame, take another still
   and run `camera-compare --corners <refined>` (or refine again, starting
   from the refined corners). It must PASS, and a second refinement should
   move the corners by no more than about 0.5 px.
6. **Write the corners with the date.** Paste the `corners = [...]` line
   under the screen's section of `../fixtures/tailvision-02.toml`. Add a
   comment giving the date and time (UTC), the still, the reference and the
   start and end correlation.
   Update the corner table in `../../CAMERA.md` "Calibration".

## Tests

* `tests/synthetic.rs`: a reference filmed by a fake camera with known
  corners: perspective, rotated -5.5, +3 and 178 degrees (upside down in the
  frame), about 0.5 camera px per panel px, blur, black level, tint, noise
  and 8-bit quantisation. The search starts 3 to 5 px off every corner and
  must end within 0.5 px. The file also covers `--ignore`, determinism,
  degenerate corners and the binary's output and exit codes.
* `tests/fixture.rs`: reproduces the committed M5Stack calibration in
  `../fixtures/tailvision-02.toml` within 1.5 px. It starts from the rough
  corners in `../fixtures/README.md`, and the correlation must end above
  0.8. The fixture files are only read.
