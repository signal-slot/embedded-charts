# camera-calibrate

Refines a screen's four corners in a tailvision-02 still. With
`--boot-pattern` it first finds the FRDM shield's corners and orientation
from the coloured squares of its boot pattern (see "Boot pattern" below). `camera-compare`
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
| 2 | error: bad arguments, unreadable image, cut-off JPEG (no end-of-image marker), `--corners` outside the picture, on one line or crossed (not convex), reference flat or fully ignored, boot squares not found |

### What the numbers mean

On the dark-room M5Stack still (`../fixtures/tailvision-02-2026-12-13-dark.jpg`
against `old-frame-0fa795b.png`) the correlation rises from 0.57 at the
README's rough corners to 0.835. The result is within 0.5 px of the
committed calibration (with `--ignore 0,0,320,16` it goes from 0.61 to 0.854
and is within 0.5 px too). That calibration is stale for the live camera,
which has moved since.

**A high end correlation does not prove that the corners are right**, and
neither does a PASS of `camera-compare`. In single synthetic examples (one
rendered frame each, not a camera), a `line` fit that ended at 0.85 was 7.9 px
wrong, and in the study of 2026-12-24 M5Stack `bar` corners 8 px wrong still
passed. The `line` and `bar`
figures here and below were taken before `43e16b6` changed those two
reference frames, so expect other values with today's. A low end value (below about 0.6)
means one of these: the panel did not show the reference, the rough corners
were too far off (the search only climbs uphill, so it can stop at a local
maximum), or the reference has too little structure. The tested starts
are 3 to 5 px off (synthetic) and up to 7 px off (the real still), at about
0.5 capture px per panel px, the scale of both screens on tailvision-02.

## Warnings

The tool can return wrong corners with exit status 0, and a later
`camera-compare` seldom notices. It therefore warns on standard error, in
lines that start with `camera-calibrate: warning:`. Standard output, the
corners and the exit status are the same with or without a warning, so a
script must read standard error to see them. No warning does not prove that
the corners are right: still look at the warped picture.

| mode | warns when | what to do |
|------|------------|------------|
| `--corners` | a second search ends more than 1 capture px from the first at any corner | do not trust either result without looking at `warped.png`; use a reference with content up to all edges, or better rough corners |
| `--boot-pattern` with `--reference` | refinement moves a corner more than 2 capture px | take the corners on the `boot corners=` line, which are then normally the better ones |
| `--boot-pattern` | the found panel's width / height is outside 1.0 to 1.8, or two opposite sides differ by more than a factor of 1.45 | look at the warped picture; a good still taken at a tilt of 45 degrees or more warns too |
| with `--reference` | the final correlation is below 0.6 | treat the corners as wrong |

**The second search** starts on the other side of each fitted corner: the
corner's movement from its start is applied once more (start `s`, result
`f`, second start `f + (f - s)`). A movement shorter than 4 px is lengthened
to 4 px in the same direction, and a corner that did not move starts 4 px
further from the middle of the quad, so a start that was already right is
tested too. A corner that the reference's content does not hold stays where
its search started, so the two results differ there. The second result is
printed in the warning. It only serves as a check: the `corners = [...]` line
is always the first search's, even if the second correlates better. It makes
a `--corners` run take two searches instead of one: on the committed M5Stack
stills about 1 to 3 s instead of 0.2 to 1 s.

Shape is judged on the corners found from the squares, in panel order (the
width is the panel's x direction, however the panel is turned), before any
refinement.

## Boot pattern: find the FRDM shield without rough corners

    camera-calibrate --boot-pattern --capture <still.(jpg|png)>
                     [--region x0,y0,x1,y1] [--reference <boot.png>
                     [--ignore x,y,w,h]...] [--save-warped <out.png>]

The FRDM-MCXA153 shield firmware shows a boot calibration pattern
(`../../frdm-shield`, `draw_boot`): a black 320x240 panel, a 2-px white
border and filled 12x12 squares in the panel corners, top-left red,
top-right green, bottom-right blue and bottom-left yellow (Rgb565
primaries), plus the strip text `frdm-mcxa153 shield ready`. The
shield's orientation in the camera frame is not known in advance, and
`--boot-pattern` finds it from the colours:

1. Every pixel (inside `--region x0,y0,x1,y1`, capture pixels, end
   exclusive, if given) is classified by hue: red below 40 or from 320
   degrees, yellow 40..90, green 90..170, blue 170..290. The bins are wide
   so a white-balance error (red towards orange, yellow towards orange or
   lime, blue towards cyan) keeps the class. A pixel needs saturation of at
   least 0.35, which drops the white border and text, the black panel and
   grey surroundings. To seed a blob it also needs a chroma (max - min) of
   at least 0.10, 40 % of that colour's strongest chroma and 25 % of the
   strongest chroma of any colour. These floors keep a warm desk (weakly
   red), white text under a white-balance error (weakly blue) and sensor
   noise from seeding blobs.
2. The four strongest 8-connected blobs per colour are candidates. Each
   one's centre is a soft half-maximum chroma centroid: weight 0 below 30 %
   of the blob's peak chroma, 1 above 70 %. This puts the edge where the
   chroma is half the peak whether the square fades into black (blur) or
   into white (blur against the border, overexposure blooming).
3. Of all combinations of candidates, the tool keeps the one whose centres
   form a convex quadrilateral (either turning direction, so mirrored views
   work) and whose blob areas are closest to what the homography of the
   centres predicts for a 12x12 square (at most 4x off). A large or stray
   coloured object outside the panel is therefore not picked.
4. The homography that takes the square centres, panel (6, 6), (314, 6),
   (314, 234) and (6, 234), to the blob centres gives the panel's outer
   corners in panel order (TL is panel pixel (0,0)).

Output (stdout), for example:

    square red centre=(264.6, 65.3) pixels=52 peak=0.67
    square green centre=(269.7, 251.0) pixels=58 peak=0.77
    square blue centre=(135.7, 253.4) pixels=51 peak=0.60
    square yellow centre=(131.3, 71.4) pixels=49 peak=0.74
    orientation rotation=88.5 quarter=90 mirrored=no
    panel (0,0) is the top-right corner
    corners = [268.1, 61.6, 273.4, 254.5, 132.4, 257.0, 127.7, 68.0]

(the synthetic 88-degree still of `tests/boot_pattern.rs`; with
`--reference` the refinement then goes from correlation 0.900 to 0.909 and
moves the corners by under 0.6 px.)

* `rotation`: the direction of the panel's +x axis in the still, degrees
  clockwise from the still's +x axis (image y points down), 0..360.
  `quarter` is that rounded to 0, 90, 180 or 270.
* `mirrored=yes`: the panel's +y axis is 90 degrees counter-clockwise from
  its +x axis instead of clockwise. The colours then run red, green, blue,
  yellow counter-clockwise in the still.
* `panel (0,0) is the ... corner`: where the panel's TL corner (the red
  square) is in the still, relative to the quad's centre.
* With `--reference boot.png` (the boot pattern rendered at 320x240), the
  located corners are refined as in the main mode. The tool then also
  prints `boot corners=[...]`, then the `start` and `end` lines. The last
  line is always the `corners = [...]` line. `--ignore` works as in the
  main mode. **Do not add `--reference` to calibrate:** the corners from the
  squares are normally the better ones. In one synthetic example they were
  0.1 px wrong without it, 0.7 px with it, and 16.8 px with it and
  `--ignore 0,0,320,16`, which hides both top squares.
* `--save-warped` writes the straightened view at the reference's size,
  or at 320x240 without `--reference`.
* `--corners` and `--boot-pattern` exclude each other. `--region` needs
  `--boot-pattern`.

If fewer than four squares are found, the tool exits with status 2 and
names the colours, for example `boot pattern: found 2 of the 4 corner
squares; missing green, yellow (found: red, blue; searched x 0..2304,
y 0..1296)`. If all four colours are found but no combination fits the
pattern, the error lists the strongest blob of each colour and suggests
`--region`.

Run it on a still of the shield showing the boot pattern (right after
reset, before an RTT command selects a scenario):

    cargo run --release --locked -- --boot-pattern \
        --capture still.jpg --region x0,y0,x1,y1 \
        --save-warped warped.png

Find the lit shield in this still and set the region around it, with a
margin. Do not take the region from the `rough_corners` in
`tailvision-02.toml` alone: they are only an eyeballed estimate (about
±20 px) from a dark still of 2026-12-14, and the camera or board may have
moved since.
Without a region the whole still is searched, which works unless other
saturated objects of square size are in view. Check that the four printed
square centres lie on the real squares of those colours in the still, and
that `warped.png` reaches all four edges of the panel.

The pattern's geometry (12-px squares, a 320x240 panel) is in `src/boot.rs`
(`SQUARE_SIDE`, `PANEL_WIDTH`, `PANEL_HEIGHT`, `Colour::panel_centre`). It
must match `frdm-shield`'s `SIDE`, `WIDTH` and `HEIGHT` and the colours in
`draw_boot`.

## Procedure: calibrate a screen

1. **Show known content.** (For the FRDM shield, use the boot pattern as in
   "Boot pattern" above; the steps below are for a chart frame, as the
   M5Stack needs.) Flash the board and select a scenario whose frame you can
   render exactly (on the M5Stack, reset the board before the run, so no
   earlier chart stays on the panel). Use `line` or `pie`, not `bar`: the
   bars leave part of the panel empty, so nothing holds some corners (the
   M5Stack `bar` fit was 8 px wrong at a correlation of about 0.97 in the
   study of 2026-12-24, synthetic picture without added damage). `line` and
   `pie` leave large areas empty too and
   can be several px wrong, hence the checks below. A blank or one-colour
   panel cannot be calibrated this way. Render the matching 320x240
   reference with `../render`.
2. **Take a still.** Use the fixed-exposure `cvi-still` command from
   `../../CAMERA.md` "Access". Work at full resolution (2304x1296),
   because the calibration file holds full-resolution corners.
3. **Rough corners.** Read the panel's four corners off this still, within a
   few pixels. Do not start from the committed values in
   `tailvision-02.toml`: the M5Stack's `corners` are stale, and the shield's
   `rough_corners` are only an eyeballed estimate (about ±20 px) from a dark
   still of 2026-12-14, with the camera order of the corners, not the panel
   order. If the panel edge is invisible, estimate the corners from content
   at known panel positions. Remember the panel order: TL is panel pixel
   (0,0).
4. **Refine, twice.** Run the command once from rough corners with every
   corner about 4 px outward and once with every corner about 4 px inward,
   each run with its own `--save-warped` file. For the M5Stack keep
   `--ignore 0,0,320,16`: the text in the top strip differs from the
   reference.

       cargo run --release --locked -- \
           --capture still.jpg --reference ref.png \
           --corners x0,y0,x1,y1,x2,y2,x3,y3 \
           --ignore 0,0,320,16 \
           --save-warped warped.png

   Accept the result only if neither run prints a warning about its corners
   (see "Warnings") and the two `corners = [...]` lines agree within 1 px at
   every corner. The tool's own second search does not replace the second run,
   which starts somewhere else. Then look at
   `warped.png` next to `ref.png`: content must reach the same place at all
   four edges. A higher end correlation than the start does not show that it
   does. If the result is not accepted or an edge is off, read better rough
   corners and run again, or adjust them by hand as in `../../CAMERA.md`
   "Calibration".
5. **Check a second scenario.** Show a different frame, take another still,
   straighten it with the fitted corners (`camera-compare --corners <refined>
   --ignore 0,0,320,16 --save-warped warped2.png`, with `--capture` and
   `--reference`) and look at all four edges of `warped2.png`. Do not take
   the verdict as proof either way: a PASS can come with wrong corners, and in
   single synthetic examples the `line` frame FAILed with exact corners
   (layout 0.61 to 0.69).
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
* `tests/boot_pattern.rs`: the boot pattern filmed by a fake camera at
  about 0.6 camera px per panel px with a little perspective. The cases are
  rotated about 0, 90, 180 and 270 degrees plus a few degrees of tilt,
  mirrored (upright, about 90 and about 180), and a sweep every 20 degrees
  in both handednesses. Blur, black level, white-balance tint, per-channel
  noise and 8-bit quantisation are applied, and three cases add an
  overexposed camera with channel crosstalk, a warm white balance, and a
  cool and dim one. The located corners must be within 1.5 px of the truth
  (they come out within about 0.2 px), with the right rotation quarter,
  mirroring and origin corner. The file also covers coloured objects
  outside the panel, the error naming missing colours, `--region` and the
  binary's output with and without `--reference`.
* `tests/fit_warnings.rs`: each warning's decision on plain numbers, and the
  binary on synthetic stills with it and without it.
* `tests/fixture.rs`: reproduces the M5Stack calibration of 2026-12-13 (kept
  in the test, not read from `../fixtures/tailvision-02.toml`) within 1.5 px
  on that day's still. It starts from the rough corners in
  `../fixtures/README.md`, and the correlation must end above 0.8. The
  fixture files are only read.
