# camera-compare

Coarse camera check for the M5Stack Core Basic's 320x240 ILI9342C panel:
take a photo of the board (from the fixed camera), find the screen in it,
straighten it to 320x240 and compare it with a reference PNG of the frame the
board should show. The check is a coarse one for "does a person see the right
chart?" (a PASS [does not prove it](../README.md#what-a-pass-does-not-prove)),
not for "are the pixels identical": it tolerates camera noise, blur, exposure,
white balance, moiré and a few pixels of misregistration.

Standalone crate (empty `[workspace]`, like `hardware/host-reference`); it is
not part of the embedded-charts package. Dependencies: `image` (PNG and JPEG
only). No OpenCV, Python or SDL.

    cargo run --release --locked -- --help
    cargo test --locked

## Usage

    camera-compare --capture <photo.(jpg|png)> --reference <ref.png>
                   [--corners x0,y0,x1,y1,x2,y2,x3,y3 |
                    --calibration <file.toml> [--screen <name>]]
                   [--save-warped <out.png>] [--save-diff <out.png>]
                   [--ignore x,y,w,h]... [threshold options]

* `--corners`: the top-left, top-right, bottom-right and bottom-left **outer
  corners of the visible panel area** in capture pixels (x right, y down).
  The corner of the panel's pixel (0,0) is TL, the far corner of pixel
  (319,239) is BR.
* `--calibration`: a file holding the same corners (format below).
* `--screen <name>`: with `--calibration`, use the corners of the `[name]`
  section instead of the top-level ones (one file can describe several
  screens). Errors (exit 2): no `--calibration`, no such section, a section
  without `corners`. Without it the top-level corners are used as before. The
  name is reported on stderr (`camera-compare: screen section [name] ...`),
  not on the CAMCHECK line, whose format is unchanged.
* Without either, the screen is detected (below) and the corners are printed
  first, as a `corners = [...]` line ready for a calibration file.
* `--save-warped`: the straightened 320x240 capture (before gain matching).
* `--save-diff`: a picture of the differences: per-pixel absolute difference
  of the gain-matched capture and the reference; cells lit only in the
  reference are tinted red (missing), cells lit only in the capture blue
  (extra), ignored cells grey.
* `--ignore x,y,w,h` (repeatable): a rectangle in reference pixels left out
  of every score. On the board the top 16 rows are the status strip, whose
  text (timings, checksum) changes from run to run, so pass
  `--ignore 0,0,320,16` unless the reference shows the same text.

The reference must be 320x240.

### Output and exit status

The last line of stdout is always one machine-readable line:

    CAMCHECK capture=<file> reference=<file> screen=<found|given> layout=<0..1> colour=<0..1> present=<k>/<n> verdict=<PASS|FAIL>

or, when no plausible screen is found:

    CAMCHECK capture=<file> reference=<file> screen=not-found verdict=FAIL

(the reason goes to stderr). `screen=found` means detected, `screen=given`
means from `--corners` or `--calibration`.

| exit | meaning |
|------|---------|
| 0 | PASS |
| 1 | FAIL, including `screen=not-found` |
| 2 | error: bad arguments, unreadable image, cut-off JPEG (no end-of-image marker), reference not 320x240, corners (`--corners` or calibration file) outside the picture, on one line or crossed (not convex) |

### Warnings

Each warning is one line on stderr. None of them changes a score, the verdict
or the exit status, so keep stderr (`2>&1`) when you save a log.

For detected corners that were refused by the refinement (coarse):

    camera-compare: warning: the corners are coarse (their refinement failed); do not save them as a calibration; --calibration or --corners gives a reliable result

For refined, detected corners that may take in something beside the screen,
such as a lit object or a reflection:

    camera-compare: warning: the corners may reach past the screen (something lit beside it?); do not save them as a calibration; --calibration or --corners gives a reliable result

For a straightened picture that fits the reference mirrored or turned better
than the reference itself, with detected or given corners:

    camera-compare: warning: the picture fits the reference mirrored left to right better than the reference itself; the verdict cannot be trusted for this picture

In its place the line may say `turned by 180 degrees` or `flipped top to
bottom`. Do not trust the verdict of such a picture. No warning does not prove
the direction: the shield's boot frame turned by 180 degrees gives none (check
it by eye or with `camera-calibrate --boot-pattern`). No warning at all does
not show that the corners are right either: the wrong screen, if it is the
larger one, is accepted silently. The evidence for these warnings is mostly
synthetic, and no lit still of today's frames exists.

## Calibration file

TOML syntax; only the `corners` key is read, other keys and `#` comments are
ignored. The array must be on one line, TL TR BR BL as x,y pairs in capture
pixels. Lines before any `[section]` header are the default screen; a
`[name]` header starts screen `name`, selected with `--screen name`:

    # tailvision-02, 2304x1296 stills, camera fixed since <date>
    corners = [891.8, 222.0, 1045.0, 206.2, 1058.8, 321.5, 905.8, 339.0]

    [frdm-mcxa153]
    # the Waveshare ST7789 shield, in panel order (see below)
    corners = [x0, y0, x1, y1, x2, y2, x3, y3]
    # rough_corners = [...] is NOT read: only `corners` is a calibration.

Corners are always in **panel order** (the panel's TL, TR, BR, BL), not
picture order. A screen that appears rotated by 90 or 180 degrees (or
mirrored by the mounting) needs no option: give the corners as they appear in
the picture, starting at the panel's own top-left, and the straightened image
has the reference's orientation (tested with a panel rotated by 180 degrees).

The line printed by a detecting run can be pasted as is, but look at the
`--save-warped` picture first. Do not save it when the tool warns that the
corners are coarse or may reach past the screen ([Warnings](#warnings)). Keep
other lit screens out of the picture: detection takes the largest lit one
without a warning. Prefer
[`camera-calibrate`](../calibrate/README.md) for a calibration. A fixed
camera should run from a calibration file: detection needs a lit panel and
darker surroundings, a calibration does not (and it makes a dark screen show
up as a `present=0/n` FAIL rather than `screen=not-found`).

### Small screens in a wide frame

The detector wants the lit screen to cover `detect::MIN_AREA_FRACTION` = 2 %
of the capture. On tailvision-02 the M5Stack panel is about 0.6 % and the
FRDM-MCXA153 shield about 1.5 %, so give the detector a hint:

    --min-area <fraction>    smallest lit screen, share of the whole capture
                             (default 0.02, unchanged)
    --search x0,y0,x1,y1     only look inside this capture rectangle

    camera-compare --capture still.jpg --reference ref.png \
        --min-area 0.004 --search 340,240,540,420

`--search` is in capture pixels; the corners of the result are too. Keep a
dark margin of a few percent of the rectangle around the screen: the
surroundings level is measured on the rectangle's border. `--min-area` is
always a share of the whole capture, not of the rectangle, so a number
carries over between runs. A bright object elsewhere in the frame is ignored
when it lies outside the rectangle. Both options only matter when the
corners are not given.

A calibration section can carry the rectangle, read with `--screen` like
`corners`:

    [frdm-mcxa153]
    search = [340, 240, 540, 420]   # x0, y0, x1, y1 capture pixels

`--search` on the command line wins. A section with `corners` uses them (and
`search` is not needed); a section with only `search` detects inside it. Use
`--min-area` as well: it has no calibration key.

## How it works

### 1. Find the screen (when no corners are given)

1. Luma of the capture, box-downscaled so the long side is about
   `DETECT_LONG_SIDE` = 320 px.
2. The surroundings' level and noise are the median and MAD of a ring along
   the image border (5 % of the short side). Threshold =
   median + max(`THRESHOLD_K_SIGMA` (6) x noise, `MIN_STEP` (0.02)).
   This relies on the panel's black being backlit, i.e. a bit brighter than
   the surroundings, and on the panel not touching the image border.
3. Close the mask (3x3 dilate then erode), take the largest 4-connected
   component, fill its holes.
4. Coarse quad from the extreme points: min/max of x+y (TL, BR) and of x-y
   (BL, TR).
5. Plausibility: lit area at least `MIN_AREA_FRACTION` (2 %) of the capture,
   quad convex, the component filling at least `MIN_FILL` (85 %) of the quad,
   width/height (mean of opposite sides) between `ASPECT_MIN` (1.0) and
   `ASPECT_MAX` (1.8) (4:3 = 1.33; perspective moves it), panel black at
   least `MIN_STEP` above the surroundings. Otherwise `screen=not-found`.
6. Refinement at full resolution, twice: along each edge (10 % to 90 % of
   its length, 64 samples) scan from outside inwards on a lightly blurred luma
   for the first crossing of the level halfway between surroundings and panel
   black, fit a line (total least squares, then again without points more
   than 1.5 px off) and intersect neighbouring lines. A refinement that fails
   or moves a corner too far is dropped and the coarse quad kept, with a
   warning ([Warnings](#warnings)).
7. Edge check of refined corners: just inside each edge, the brightness is
   compared with a strip deeper in the panel. A step of more than
   `EDGE_STEP_MAX` (0.12) of the step from the surroundings to panel black
   gives a warning. The corners are not changed.

On the synthetic 1280x960 tests the corners come out within about 0.6 px.

### 2. Straighten

A homography maps the 320x240 rectangle onto the four corners (8x8 linear
system, Gauss-Jordan with partial pivoting, in `src/homography.rs`). Each
output pixel is the mean of n x n bilinear samples, n = capture pixels per
panel pixel (1..4), so a large, sharp capture does not alias into moiré.

### 3. Compare

1. **Gain matching**, per channel: the capture's 10th and 99th percentiles
   (`NORM_LO_Q`, `NORM_HI_Q`) are mapped onto the reference's. This removes
   the backlight's black level, exposure and white balance. If a channel's
   spread is under `NORM_MIN_RANGE` (0.04) in either image the luma gain is
   used instead, and if that is flat too the gain stays 1, so a black screen
   stays black instead of having its noise stretched. Gain is clamped to
   1/8..8 (`NORM_MAX_GAIN`).
2. **Cells**: both images are averaged over `--cell` x `--cell` blocks
   (default 8, so a 40x30 grid). A cell is *lit* when its brightest channel
   mean exceeds `--lit-threshold` (0.15); a 1 px line through an 8 px cell
   gives about 0.125, so a cell needs a line crossing or a bend to count.
3. **layout** = min(recall, precision) of the lit masks, where a lit cell
   counts as matched if the other image has a lit cell within one cell
   (3x3 neighbourhood). Recall catches missing content, precision extra
   content (e.g. a pie where the reference has none).
4. **colour** = brightness-weighted share of the reference's lit cells whose
   chromaticity (r,g,b / (r+g+b)) is within `--colour-tolerance` (0.12, half
   the L1 distance, 0..1) of some lit capture cell in its 3x3 neighbourhood.
   Orange line, blue bars and the five pie colours are told apart; white text
   is neutral.
5. **present** = k/n: the reference's lit cells, grown by one cell (so a thin
   polyline stays one piece), split into connected regions; regions with
   fewer than `--min-region-cells` (3) lit cells are dropped. A region is
   present when the capture's summed cell brightness over it is at least
   `--present-ratio` (0.40) of the reference's. A black screen or a missing
   chart fails here.

**PASS** when layout >= `--layout-min` (0.70), colour >= `--colour-min`
(0.75), n > 0 and every region is present (k = n).

### Thresholds

| constant (`src/`) | CLI option | default | meaning |
|---|---|---|---|
| `compare::CELL` | `--cell` | 8 | cell size, reference pixels |
| `compare::LIT_THRESHOLD` | `--lit-threshold` | 0.15 | lit cell, brightest channel mean |
| `compare::LAYOUT_MIN` | `--layout-min` | 0.70 | layout score for PASS |
| `compare::COLOUR_TOLERANCE` | `--colour-tolerance` | 0.12 | chromaticity distance that matches |
| `compare::COLOUR_MIN` | `--colour-min` | 0.75 | colour score for PASS |
| `compare::PRESENT_RATIO` | `--present-ratio` | 0.40 | light ratio for a present region |
| `compare::MIN_REGION_CELLS` | `--min-region-cells` | 3 | smallest region that counts |
| `compare::NORM_LO_Q`, `NORM_HI_Q` | | 0.10, 0.99 | gain matching percentiles |
| `compare::NORM_MIN_RANGE` | | 0.04 | flat channel, no stretching |
| `compare::NORM_MAX_GAIN` | | 8 | gain clamp |
| `detect::DETECT_LONG_SIDE` | | 320 | segmentation resolution |
| `detect::THRESHOLD_K_SIGMA`, `MIN_STEP` | | 6, 0.02 | panel threshold above surroundings |
| `detect::MIN_AREA_FRACTION` | `--min-area` | 0.02 | smallest panel, share of capture |
| `detect::ASPECT_MIN`, `ASPECT_MAX` | | 1.0, 1.8 | accepted quad aspect |
| `detect::MIN_FILL` | | 0.85 | component share of its quad |

The first defaults (lit 0.10, layout 0.80) came from synthetic captures.
On real tailvision-02 stills (2026-12-13, fixed exposure, see
`../../CAMERA.md`) they failed the frame the panel really showed: layout
0.70-0.76. The camera sees about 0.49 camera pixels per panel pixel, so a
1 px line is smeared over 2-3 panel pixels, and the backlight glows around
bright content and toward the bottom of the panel. After gain matching that
lights about one extra ring of cells around the line, the bars and the pie,
which costs precision. Two changes, measured on three dark-room stills and
the daylight fixture (all of the same frame):

* `LIT_THRESHOLD` 0.10 -> 0.15: drops most of the halo cells. Above 0.20 the
  reference's own 1 px line stops counting as lit (present 0/0 for the line
  reference at 0.25), so 0.15 is the usable middle.
* `LAYOUT_MIN` 0.80 -> 0.70: the right frame scores 0.80-0.84 on the real
  stills (0.799 on the daylight fixture); the wrong references score at most
  0.38 on them, and the hardest synthetic wrong case (pie missing from the
  reference) 0.643. 0.70 sits between the two.

With these defaults the synthetic tests score: right reference layout and
colour above 0.9, present 4/4 or more; bars missing from the reference
layout 0.563, pie missing 0.643, bars recoloured orange colour 0.528,
all-black reference present 0/0, a capture showing only the line chart
present 2/4, a dark (backlit black) capture present 0/4. The real-still
scores are in `../../CAMERA.md` ("Compare results"); `tests/fixture.rs`
pins them on the committed stills in `../fixtures/`.

## Tests

`cargo test --locked` builds everything in memory (scratch files for the CLI
test go under the system temp dir, `$TMPDIR`, and are removed): a synthetic
320x240 reference (status strip text, orange polyline in the line viewport,
six deep-sky-blue bars bottom left, five pie sectors bottom right) filmed by
a fake 1280x960 camera: dark grey surroundings with a gradient, the panel
perspective-warped into a skewed quad, backlight black level, per-channel
gain and tint, 15 % desaturation, blur, noise and 8-bit quantisation. The
tests check the detected corners (within 3 px), PASS for the right reference
(detected, given and slightly wrong corners), FAIL for wrong references and
for captures with missing content, `screen=not-found` for an unlit capture,
the homography round trip, argument and calibration parsing, and the CLI's
output and exit codes.

`tests/fixture.rs` runs on real data from `../fixtures/`: the full-resolution
dark-room still straightened with the corners fitted on it on 2026-12-13 (kept
in the test, not read from `tailvision-02.toml`) must come out 320x240
and PASS against `old-frame-0fa795b.png` (the frame the panel showed), and
FAIL against a black reference and against that frame with its pie removed;
the daylight fixture must PASS with its own corners.
