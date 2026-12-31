# Camera check: tailvision-02

The real-board runs ([README.md](README.md), [MEASURING.md](MEASURING.md))
check timings and a frame checksum over serial. This page is about the camera
that looks at the M5Stack Core Basic's screen, so the picture a person would
see can be checked too. The reference renderer and the compare tool live under
[camera-check/](camera-check/). Real stills are in
[camera-check/fixtures/](camera-check/fixtures/).

## Device

- **tailvision-02** is a LicheeRV Nano W (Sophgo SG2002, riscv64, BusyBox
  Linux 5.10) with a Raspberry Pi Camera Module 3 Wide (Sony IMX708 Wide,
  autofocus, CSI). It runs tailvision's SD image. `/usr/bin/tailvision` is
  started by `/etc/init.d/S96tailvision` and serves the MCP tools and an HTTP
  page. The capture helper it uses is `/usr/bin/cvi-still`.
- It films a desk from above, with a wide field of view. Two screens are in
  the frame, each small:
  - the **M5Stack Core Basic** (ILI9342C, 320x240, about 41x31 mm active
    area), in the upper middle of the frame, rotated about 5.5 deg. Its panel
    is about 0.6 % of the camera picture.
  - the **Waveshare 2.8" TFT shield on the FRDM-MCXA153** (ST7789,
    320x240), below it and tilted more. Its panel is about 1.5 % of the
    picture.
    The firmware can now draw on it (cargo feature `shield` of
    `frdm-mcxa153`, see [frdm-mcxa153/SHIELD.md](frdm-mcxa153/SHIELD.md)),
    but this has not run on a board yet. When the stills were taken the
    shield was not drawing anything.
- Its USB-C goes to a serial adapter, not to either board. The tailvision
  touch and keyboard tools reach **neither** screen. The camera can only
  watch.
- You reach it on the tailnet by its hostname `tailvision-02`: ssh as
  `root`, plus the tailvision MCP server while a lease is held.

## Access

Three ways in. Only (1) gives a file you control with fixed exposure, so the
camera check uses it.

1. **`cvi-still` over ssh (use this).** It writes one JPEG to stdout. Nothing
   on the unit is changed or installed.

   ```sh
   # fixed exposure: the panel's colours survive (see "Observed image")
   ssh root@tailvision-02 -- \
     'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71' \
     > "${TMPDIR:-/tmp}/still.jpg"

   # automatic exposure, focus and white balance (the panel blows out)
   ssh root@tailvision-02 -- 'cvi-still --output - --quality 90' \
     > "${TMPDIR:-/tmp}/still-auto.jpg"
   ```

   - `${TMPDIR:-/tmp}` is `$TMPDIR`, or `/tmp` where it is not set.
   - Add `2>/dev/null` inside the quotes to drop the ISP log on stderr.
   - `--metadata FILE` writes the exposure the frame was taken with as JSON:
     ExposureTime, AnalogueGain, ColourGains, ColourTemperature, LensPosition,
     SensorMode. The file has to be on the unit (`/dev/stdout` came out
     empty), so write it to the unit's `/tmp`, `cat` it, then remove it.
   - Other per-capture options, from `cvi-still`'s usage text:
     `--timeout MS`, `--autofocus-mode manual|auto`, `--lens-position DPT`,
     `--hflip`, `--vflip`, `--af-window X,Y,W,H`. `cvi-still --list-cameras`
     prints the sensor and its mode.
   - The frame is the raw sensor view and **not lens-corrected**. Straight
     lines bow near the edges of the frame. Around the M5Stack, near the
     middle, the bowing is small.
   - Don't run it while a tailvision MCP capture is running: both use the
     same camera.
2. **tailvision MCP tools** (while the lease is held): `take_screenshot`,
   `capture_debug`, `list_formats`. These correct the lens and can return the
   screen already straightened. For the M5Stack, pass
   `region=[860,170,1100,410]` in capture_debug pixels. That finds the
   M5Stack's whole front face, bezel and buttons included, not the panel
   alone (on 2026-12-13, corners TL=(877,202) TR=(1073,186) BR=(1093,381)
   BL=(901,399), lens-corrected frame). They use automatic exposure, which
   blows out the panel's colours here. `calibrate_camera` would lock
   exposure, but it changes the unit's state for everyone, so this session
   did not use it. The image comes back to the MCP client, not as a file you
   choose.
3. **HTTP** `http://tailvision-02/shot.jpg` (raw) and `/debug.jpg`
   (annotated). These need an `Authorization: Bearer <access key>` header and
   answer `unauthorized` without one. No key was used here. The HTTP port is
   not forwarded to connected's task machines anyway.

The unit's hostname is the only address you need. No keys or passwords
belong in this file.

## Resolution and format

- Sensor: IMX708 Wide, 10-bit RGGB Bayer. The only mode offered is
  **2304x1296 at 30 fps**, 2x2 binned from the full 4608x2592 array (ScalerCrop
  `(0, 0)/4608x2592`, so the full field of view is used). Source:
  `cvi-still --list-cameras`, `list_formats` and the `--metadata` output.
- `cvi-still` output: **2304x1296 baseline JPEG, 3 components**, about
  0.98 MB at quality 90 with auto exposure and about 0.58 MB at quality 85
  with the fixed 8 ms exposure (the darker frame compresses better).
- The M5Stack panel's 320x240 pixels cover about **157x118 camera pixels**
  (about 0.49 camera px per panel px), so the camera does not resolve single
  panel pixels. The 6x10 font can be seen as a line of text but not read. A
  compare must be coarse: regions, colours, layout.
- The FRDM shield's 320x240 panel is larger in the frame: about **0.78
  camera px per panel px** (about 240 px along the long edge, 192 px along the
  short one, tilted about 28-30 degrees), roughly 1.6x the M5Stack's scale.
  The camera resolves this panel better; the coarse cell grid is usable once
  the panel is lit and its corners are known. The still was taken with the
  shield dark, so this is read by eye, not measured on content. The
  fixtures README gives the numbers. It sees the glass as dark with a faint
  glow (mean luma about 0.18), not fully black.
- Capture latency, measured from this task machine (a full ssh round trip,
  which itself costs about 0.9 s): **4.4 to 5.8 s per still**. About
  4.4-4.8 s with fixed exposure, 5.3-5.8 s with automatic. Most of it is
  `cvi-still` starting the ISP pipeline and settling.

## Observed image

On 2026-12-13, about 11:05-11:09 UTC, the room was lit by daylight and the
right half of the frame was a bright wall.

- **Panel state:** lit. It showed the original static three-chart frame
  from commit `0fa795b`: label `embedded-charts 0.4.0  line / bar / pie`,
  an orange line chart in the top half, six blue bars at the bottom left and
  a five-slice pie at the bottom right. That is not a frame of the current
  command-driven M5Stack firmware: there is no scenario label strip. See
  [camera-check/fixtures/README.md](camera-check/fixtures/README.md).
- **Automatic exposure** (default `cvi-still`: ExposureTime 32691 us,
  AnalogueGain 4.92, ColourGains [2.43, 1.71], about 6440 K). The exposure
  follows the bright wall and desk, so the panel is **overexposed**. The
  bars and the pie come out white, with only a coloured rim, and the line
  looks yellow. Three stills about 10 s apart:
  - whole-frame mean luma 153.6 / 153.6 / 153.8.
  - mean luma of the M5Stack area (full-res box x 900..1060, y 200..360)
    176.8 / 176.9 / 176.8.
  - frame-to-frame mean absolute luma difference 8.5 over the whole frame
    and 8.0 over the M5Stack area, with visible grain in dark areas.
  - the tailvision MCP screenshot (also automatic) looks the same.
- **Fixed exposure** (`--shutter 8000 --gain 1.0 --awbgains 2.43,1.71`;
  the gain floors at 1.12). The panel's colours are kept: orange line, blue
  bars, all five pie slices, dark background. The rest of the frame is dark.
  Three stills about 8 s apart:
  - whole-frame mean luma 30.6 / 30.5 / 30.6.
  - M5Stack area 58.3 / 58.3 / 58.3.
  - frame-to-frame mean absolute luma difference 5.4 (whole frame) and 5.6
    (M5Stack area), RMS about 8.
  - A shorter 4 ms exposure also kept the colours but was darker (M5Stack
    area luma 42).
- Exposure, gain and white balance can be fixed **per capture** with
  `cvi-still` options, which leaves the unit's configuration alone. Focus
  was auto. LensPosition read 0.980 in every capture, and the panel was
  sharp enough to see the bar edges and pie slices.

## Calibration

Calibrated on **2026-12-13, 16:31 UTC** (camera-session item), from
full-resolution fixed-exposure stills taken with the `cvi-still` command in
"Access" (`--shutter 8000 --gain 1.0 --awbgains 2.43,1.71`, autofocus on,
LensPosition 0.980 as before). Exposure stays as the probe found it: 8 ms,
gain at its 1.12 floor, fixed white balance. The room was dark this time, so
the panel was the only bright thing in the frame; the colours were kept.

**Corners** (file
[camera-check/fixtures/tailvision-02.toml](camera-check/fixtures/tailvision-02.toml),
pixels of a 2304x1296 `cvi-still` frame, not lens-corrected):

| corner       | panel (x, y) | capture (x, y)  |
|--------------|--------------|-----------------|
| top-left     | (0, 0)       | (891.8, 222.0)  |
| top-right    | (320, 0)     | (1045.0, 206.2) |
| bottom-right | (320, 240)   | (1058.8, 321.5) |
| bottom-left  | (0, 240)     | (905.8, 339.0)  |

That is about 154x117 camera px for the panel, rotated about -5.9 deg.
The calibration file holds full-resolution corners: compare full-resolution
stills straight from `cvi-still`, not downscaled copies (the daylight
fixture, downscaled by 2, has its own corners in the same file under a key
the tool does not read).

**Automatic detection does not work on this rig**, so the corners are given.
`camera-compare` without corners says `screen not found: lit area too small`
on the dark-room stills (the panel is about 0.6 % of the 2304x1296 frame,
below the detector's `MIN_AREA_FRACTION` of 2 %) and `lit area is not a
quad (fill 0.49)` on the daylight fixture (the panel's black merges with the
bezel and the lit desk around it). The detection parameters are left at
their defaults (see the compare README); detection is meant for a camera
that fills more of its frame with the panel.

**How the corners were found.** The panel's black edge can't be seen, so
the corners come from the content. The panel showed the old `0fa795b`
frame, rendered as
[camera-check/fixtures/old-frame-0fa795b.png](camera-check/fixtures/old-frame-0fa795b.png).
Starting from the rough corners in the fixtures README, a throwaway program
moved each corner (and the whole quad) in steps of 4, 2, 1, 0.5 and 0.25 px
to maximise the correlation of the straightened, lightly blurred luma with
that reference (0.61 at the rough corners, 0.85 at the end). Two more stills
5 s later gave the same corners within 0.5 px. The straightened view
(`--save-warped`) shows the label row at the top edge, the line chart's last
peak just inside the right edge, the bars' bottoms and the pie's bottom just
inside the bottom edge, as in the reference.

**Redo it when the camera or the board moves** (or after a refocus).

The figures in this section and the next one come from a study with synthetic
pictures (some of them drawn into real stills), not from a run on a lit board.
Errors are in capture pixels, the largest of the four corners.

**A chart frame does not fix the corners well.** The bar chart's bars fill
only part of the panel, so nothing holds the other corners: on the M5Stack
`bar` frame the fit was 8 px wrong at a correlation of about 0.97 (study of
2026-12-24, synthetic picture without added damage). The line and pie charts
of both screens were 2 to 6 px wrong in the same study.
A high correlation does not prove that the corners are right. One below about
0.6 means that something is wrong. The M5Stack Core Basic shows no pattern
with four corner squares, so a chart frame has to be used there, with the
checks below.

1. Focus first. Take a fixed-exposure still as in "Access" (it saves
   `${TMPDIR:-/tmp}/still.jpg`), with the whole panel and a margin around it
   in the picture, and no reflection on a panel corner. Check that the still
   is sharp.
2. Show a known chart frame on the panel: `scn line` or `scn pie`, not `bar`,
   then `run 1` after a reset, so no earlier chart is left on the panel (see
   [camera-check/README.md](camera-check/README.md)). Render its reference,
   from the repository root:

   ```sh
   (cd hardware/camera-check/render &&
     cargo run --release --locked -- --out "${TMPDIR:-/tmp}/refs")
   ```
3. Read rough corners off this still. Do this again whenever the board or the
   camera has moved; do not start from the old corners then. Give them in
   panel order (top-left is the panel's pixel (0,0)).
4. Fit twice with `camera-calibrate` (the program built in
   `hardware/camera-check/calibrate`; `cargo run` below builds and starts it),
   from rough corners offset in opposite directions: every corner about 4 px
   outward for one run and about 4 px inward for the other. Give each run its
   own `--save-warped` file (the command is for `line`, from the repository
   root; use `pie.png` for `pie`, and `warped-b.png` in the second run):

   ```sh
   (cd hardware/camera-check/calibrate &&
     cargo run --release --locked -- --capture "${TMPDIR:-/tmp}/still.jpg" \
       --reference "${TMPDIR:-/tmp}/refs/line.png" \
       --corners x0,y0,x1,y1,x2,y2,x3,y3 --ignore 0,0,320,16 \
       --save-warped "${TMPDIR:-/tmp}/warped-a.png")
   ```

   Accept the result only if neither run prints a warning about its corners
   and the two `corners = [...]` lines agree within 1 px at every corner.
   Otherwise go to step 5. Expect to need it: in a synthetic rehearsal neither
   recommended frame met the 1 px rule (the two runs differed by 10.2 px for
   `line` and 5.0 px for `pie`).

   Each run also makes a second search of its own, from the other side of its
   result, and warns when the two differ by more than 1 px. That does not
   replace the second run, which starts somewhere else. Neither check proves
   the corners: one synthetic `pie` fit was 3.0 px wrong with no warning.
   Warnings are lines on standard error that start with
   `camera-calibrate: warning:` (see
   [camera-check/calibrate/README.md](camera-check/calibrate/README.md)); they
   do not change the exit status. `camera-compare` warns when detection leaves
   it with coarse corners, which must not be saved.
5. If the fit is not accepted, combine it with the by-hand method, which looks
   at all four edges of the straightened picture. Run `camera-compare`, from
   the repository root, with a fitted result as `--corners`:

   ```sh
   cargo build --release --locked --manifest-path hardware/camera-check/compare/Cargo.toml
   hardware/camera-check/compare/target/release/camera-compare \
     --capture "${TMPDIR:-/tmp}/still.jpg" \
     --reference "${TMPDIR:-/tmp}/refs/line.png" \
     --corners x0,y0,x1,y1,x2,y2,x3,y3 --ignore 0,0,320,16 \
     --save-warped "${TMPDIR:-/tmp}/warped.png" \
     --save-diff "${TMPDIR:-/tmp}/diff.png"
   ```

   (With `CARGO_TARGET_DIR` set, the program is in its `release/` directory
   instead.) Look at `warped.png`
   next to the reference on the left, right, top and bottom: content cut off
   at an edge means that edge must move outward, a margin wider than the
   reference's means inward. In `diff.png` red cells are missing (move toward
   them) and blue ones extra. Move the corners a pixel or two at a time until
   all four edges line up. At 0.49 camera px per panel px, 1 camera px is
   about 2 panel px.
6. Check against a second scenario by looking at all four edges of its
   straightened picture, then write the corners to `tailvision-02.toml` with
   the date. **A PASS of `camera-compare` does not confirm a calibration:**
   with corners more than 3 px wrong it still passed in 81 % of the cases.
7. If the camera moved so much that the panel is hard to find, `capture_debug`
   of the tailvision MCP server with `region=[860,170,1100,410]` shows where
   the M5Stack's face was at the 2026-12-13 position (lens-corrected
   coordinates, so only roughly the same as `cvi-still`'s). Widen or move the
   region if the face is not in it.

### Calibration of the FRDM shield (not done yet)

Only rough corners exist, in the `[frdm-mcxa153]` section of
`camera-check/fixtures/tailvision-02.toml` under the key `rough_corners` (full
resolution capture pixels, camera order, good to about +-20 px):
(992, 658), (1162, 748), (1005, 935), (850, 838). Details and the still
(`frdm-mcxa153-shield-2026-12-14.jpg`) are in
[camera-check/fixtures/README.md](camera-check/fixtures/README.md). The key is
named `rough_corners` so that no tool reads it as a calibration. The
shield is not lit in that still, so the exact corners and which corner is the
panel's (0,0) are unknown. Automatic detection does not find it either (dark,
and about 1.5 % of the camera picture, under the 2 % minimum).

**The exact calibration waits for a person to flash the board.** The shield
image shows a boot pattern (white border, corner squares TL red, TR green,
BR blue, BL yellow); a person captures it and runs the tools, as in
[camera-check/README.md](camera-check/README.md) "FRDM-MCXA153 with the
Waveshare 2.8" ST7789 shield" (steps Shield 1 to 6):

- [`camera-check/calibrate`](camera-check/calibrate/README.md) finds the
  corners and the orientation from the squares. Build it (`cargo build
  --release --locked` in `hardware/camera-check/calibrate`) and run
  `hardware/camera-check/calibrate/target/release/camera-calibrate
  --boot-pattern` **without `--reference`** (add `--region`
  around the lit shield if needed): it was within about 0.2 px on normal
  synthetic pictures. Do not refine that result against `boot.png` or a chart
  frame. Refining it against `boot.png` with `--ignore 0,0,320,16` made it
  worse in 139 of 161 runs on synthetic pictures, because the ignored strip
  hides the top squares.
- For the still: focus first, keep the whole panel with a margin in the
  picture and avoid any reflection on a corner square. If the board or the
  camera moved, find the shield in the new still and read the region (and any
  rough corners) again.
- Read standard error. Without `--reference`, the one
  `camera-calibrate: warning:` line to expect is about the panel's shape: the
  panel found does not look like a 4:3 screen seen from the front. No warning
  does not replace the check below.
- Check the result by eye, with `--save-warped`: the four printed square
  centres must lie on the real squares of those colours, and the straightened
  picture must reach all four edges of the panel. A PASS of `camera-compare`
  does not confirm a calibration (see "Redo it" above).
- The result is a `corners = [...]` line under `[frdm-mcxa153]`, in panel
  order, with the date. Then
  `hardware/camera-check/compare/target/release/camera-compare --calibration
  ... --screen frdm-mcxa153` (built like the calibrate tool, in `compare/`) and [`camera-check/check.sh`](camera-check/check.sh) work for
  the shield. `check-selftest.sh` tests the script without hardware.
- The camera moved by about (+50, +175) px between the M5Stack's calibration
  (2026-12-13) and the shield stills (2026-12-14). On the 2026-12-14 still
  the M5Stack's panel is at about x 920..1070, y 390..540. The M5Stack
  `corners` therefore still need a refit, using the procedure above, before
  the next M5Stack check. A refit was tried on 2026-12-22 but could not be
  done because the panel was dark (see "Compare results", 2026-12-22). The
  2026-12-13 corners are kept in the file and are stale.

## Compare results

If a still is dark, or a check fails with `present=0/n`, see
[camera-check/README.md](camera-check/README.md) "Dark picture" for how to
tell a dark panel from a failed check.

### 2026-12-22, 01:44-01:47 UTC: refit not possible, panel dark

This session only watched. No board was flashed, power-cycled or driven,
`calibrate_camera` was not used, and nothing on the unit was changed. Two
fixed-exposure stills were taken with the "Access" command (plus
`--metadata`), about 1 min 40 s apart, and committed as
[`tailvision-02-2026-12-22.jpg` and `-b.jpg`](camera-check/fixtures/README.md).
One `capture_debug` of the tailvision MCP server (automatic exposure, read
only) was also taken.

- **M5Stack panel: dark.** The room was dark. Nothing was lit at the
  2026-12-13 corners or at those corners shifted by (+50, +175). A
  straightened crop of x 800..1300, y 250..625 had a mean luma of 1.8/255
  (sensor noise) in both stills. The old `0fa795b` frame was not on the
  panel, so the refit was not done and the 2026-12-13 `corners` are kept
  (they are stale, see above). The automatic-exposure `capture_debug` frame
  was too noisy and out of focus to show whether the board is still there.
- **FRDM shield: dark.** The crop of x 850..1290, y 780..1110 (the
  `rough_corners` shifted by about (+50, +175)) had a mean luma of 1.7/255.
  It is not lit, and in the dark room you cannot tell whether the board is
  there. No corners were changed or added.
- The only lit things in the frame were other devices, outside this
  project's resources. They showed Slint demo pages at about x 320..830,
  y 900..1290.

Commands, from the repository root (`still1`/`still2` are copies of the two
fixtures; shifted corners = the 2026-12-13 corners + (50, 175); the last
command takes a new still and so needs the camera). The programs are in each
crate's `target/release/`, or in `$CARGO_TARGET_DIR/release/` when that is
set:

```sh
(
  cd hardware/camera-check || exit
  cargo build --release --locked --manifest-path compare/Cargo.toml
  cargo build --release --locked --manifest-path calibrate/Cargo.toml
  calibrate=$PWD/calibrate/target/release/camera-calibrate
  compare=$PWD/compare/target/release/camera-compare
  d="${TMPDIR:-/tmp}/refit-2026-12-22"
  mkdir -p "$d/refs-old"
  cp fixtures/tailvision-02-2026-12-22.jpg "$d/still1.jpg"
  cp fixtures/tailvision-02-2026-12-22-b.jpg "$d/still2.jpg"
  cp fixtures/old-frame-0fa795b.png "$d/refs-old/"
  shifted=941.8,397.0,1095.0,381.2,1108.8,496.5,955.8,514.0
  echo "corners = [$shifted]" > "$d/shifted.toml"
  for still in "$d/still1.jpg" "$d/still2.jpg"; do
    "$calibrate" --capture "$still" --reference fixtures/old-frame-0fa795b.png \
      --corners $shifted
    for calibration in fixtures/tailvision-02.toml "$d/shifted.toml"; do
      "$compare" --capture "$still" --reference fixtures/old-frame-0fa795b.png \
        --calibration "$calibration" --ignore 0,0,320,16
    done
  done
  ./check.sh --no-show --refs "$d/refs-old" old-frame-0fa795b
)
```

Output:

```
still1: start correlation=0.0489  end correlation=0.1998  corners = [923.0, 396.0, 1091.5, 389.7, 1084.8, 476.0, 970.8, 513.2]
still2: start correlation=-0.0352 end correlation=0.0985  corners = [962.0, 398.2, 1082.0, 356.7, 1087.3, 493.8, 968.8, 510.5]
CAMCHECK capture=still1.jpg reference=fixtures/old-frame-0fa795b.png screen=given layout=0.000 colour=0.000 present=0/5 verdict=FAIL   (2026-12-13 corners)
CAMCHECK capture=still1.jpg reference=fixtures/old-frame-0fa795b.png screen=given layout=0.000 colour=0.000 present=0/5 verdict=FAIL   (shifted corners)
CAMCHECK capture=still2.jpg reference=fixtures/old-frame-0fa795b.png screen=given layout=0.000 colour=0.000 present=0/5 verdict=FAIL   (2026-12-13 corners)
CAMCHECK capture=still2.jpg reference=fixtures/old-frame-0fa795b.png screen=given layout=0.000 colour=0.000 present=0/5 verdict=FAIL   (shifted corners)
CAMCHECK capture=$TMPDIR/camera-check.PQjcU3/old-frame-0fa795b.jpg reference=$TMPDIR/refs-old/old-frame-0fa795b.png screen=given layout=0.000 colour=0.000 present=0/5 verdict=FAIL
CAMCHECK-SUMMARY screen=m5stack-core-basic pass=0 fail=1
```

How to read them:

- **camera-calibrate fitted noise.** It ended at a correlation of 0.20 and
  0.10, against 0.85 for the real fit on 2026-12-13, and the two "fits"
  differ by up to about 40 px (TL x 923 vs 962, TR y 390 vs 357). Those
  corners are rejected and were not written anywhere.
- **old frame: FAIL** with every set of corners and on both stills, plus
  check.sh's own still (01:46:5x UTC). That is expected when nothing is
  lit: there are no lit cells (layout 0.000, present 0/5).
- **To do:** when the M5Stack shows a known lit frame again (the old frame,
  or a current scenario after a person flashes it), refit as in
  "Calibration" ("Redo it when the camera or the board moves"): read new
  rough corners off a new still, and do not start from the 2026-12-13
  corners or the shifted ones above. Write the corners to
  `tailvision-02.toml` only after the checks there.

### 2026-12-13

What the panel showed during the whole session: the **old `0fa795b`
three-chart frame** (no scenario strip), not a scenario of the current
firmware, because the board was not attached or flashed. So every current
reference (boot, line, bar, pie) is expected to FAIL, and only
`old-frame-0fa795b.png` can PASS. That is what happened.

The thresholds were retuned on these stills: `--lit-threshold` 0.10 -> 0.15
and `--layout-min` 0.80 -> 0.70, because camera blur and backlight glow light
a ring of extra cells around bright content (the right frame scored only
layout 0.70-0.76 with the old defaults). Details in
[camera-check/compare/README.md](camera-check/compare/README.md).

Commands, from the repository root (still taken 2026-12-13 16:39 UTC with the
"Access" command into `${TMPDIR:-/tmp}/cam/still.jpg`):

```sh
(cd hardware/camera-check/render &&
  cargo run --release --locked -- --out "${TMPDIR:-/tmp}/refs")
(
  cd hardware/camera-check/compare || exit
  for r in boot line bar pie; do
    cargo run --release --locked -q -- --capture "${TMPDIR:-/tmp}/cam/still.jpg" \
      --reference "${TMPDIR:-/tmp}/refs/$r.png" \
      --calibration ../fixtures/tailvision-02.toml --ignore 0,0,320,16
  done
  cargo run --release --locked -q -- --capture "${TMPDIR:-/tmp}/cam/still.jpg" \
    --reference ../fixtures/old-frame-0fa795b.png \
    --calibration ../fixtures/tailvision-02.toml --ignore 0,0,320,16
)
```

Output (paths shortened to `$TMPDIR/...`):

```
CAMCHECK capture=$TMPDIR/cam/still.jpg reference=$TMPDIR/refs/boot.png screen=given layout=0.000 colour=1.000 present=0/0 verdict=FAIL
CAMCHECK capture=$TMPDIR/cam/still.jpg reference=$TMPDIR/refs/line.png screen=given layout=0.193 colour=0.000 present=3/3 verdict=FAIL
CAMCHECK capture=$TMPDIR/cam/still.jpg reference=$TMPDIR/refs/bar.png screen=given layout=0.293 colour=0.991 present=1/1 verdict=FAIL
CAMCHECK capture=$TMPDIR/cam/still.jpg reference=$TMPDIR/refs/pie.png screen=given layout=0.319 colour=0.753 present=1/1 verdict=FAIL
CAMCHECK capture=$TMPDIR/cam/still.jpg reference=../fixtures/old-frame-0fa795b.png screen=given layout=0.835 colour=0.831 present=5/5 verdict=PASS
```

How to read them:

- **boot, line, bar, pie: FAIL, expected** (the board showed an old frame).
  boot is a black panel below its strip, so it has no lit cells to find
  (present 0/0). line, bar and pie each find their own chart's light on the
  panel (present k/k: the old frame has a line, bars and a pie in the same
  places) but the panel shows two more charts than each reference, so the
  layout precision fails (0.19-0.32). The line reference's colour is 0.000
  because its line runs through different cells from the old frame's line.
- **old frame: PASS** — the frame the panel really showed.
- Without corners (automatic detection) every run prints
  `screen not found: lit area too small (47677 px)` and
  `CAMCHECK ... screen=not-found verdict=FAIL`.

Scores of the same frame on other stills (same corners unless noted):
dark-room stills at 16:31-16:36 UTC: layout 0.829-0.840, colour
0.878-0.882, present 5/5, PASS; the daylight fixture with its own corners:
layout 0.799, colour 0.923, present 5/5, PASS. `tests/fixture.rs` in the
compare crate pins the committed stills.

The full run procedure for a person on a node (attach the board, flash once,
show each scenario, capture, compare), for both the M5Stack and the FRDM
shield, is in [camera-check/README.md](camera-check/README.md).
