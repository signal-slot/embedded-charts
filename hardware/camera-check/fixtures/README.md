# Camera fixtures

Real stills from the tailvision-02 camera, kept so the compare tool can be
tried on a real capture without the camera. See [../../CAMERA.md](../../CAMERA.md)
for the camera and how to capture.

## tailvision-02-2026-12-13.jpg

- **Taken:** 2026-12-13 11:08:28 UTC, by the camera-probe session.
- **What the panel showed:** lit. The M5Stack Core Basic was not attached to
  any machine but was powered. It still showed the frame of the original
  static image from commit `0fa795b` (`feat: add real-board crates ...`),
  not a scenario of the current command-driven firmware:
  - a white text label at the top, `embedded-charts 0.4.0  line / bar / pie`.
    You can see it is a label line, but the text can't be read at this
    resolution.
  - an orange zig-zag line chart across the top half, rising to the right.
  - six deep-sky-blue bars at the bottom left.
  - a five-slice pie (tomato, gold, lime green, deep sky blue, orchid) at the
    bottom right.
  - no `<scenario> <platform> <renderer> fnv=...` strip, which the current
    firmware draws.
- **Original:** 2304x1296 JPEG (the IMX708 Wide's binned mode, full field of
  view), 582,779 bytes, straight from `cvi-still`. This frame is **not**
  lens-corrected: the tailvision MCP tools correct the lens, `cvi-still`
  does not.
- **Downscale:** factor 2 in both directions, to 1152x648. Lanczos3, then
  re-encoded as JPEG quality 92 (218,903 bytes).
- **Capture command** (run from a machine that can ssh to the unit; fixed
  exposure, see CAMERA.md for why):

  ```sh
  ssh root@tailvision-02 -- 'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71' > still.jpg
  ```

  The metadata reported for this setting: ExposureTime 7992 us,
  AnalogueGain 1.1221 (the floor; 1.0 was asked for), ColourGains
  [2.4297, 1.7100], LensPosition 0.980. The fixture is the second of three
  such stills, taken about 8 s apart.

### Rough panel corners (pixels of the committed 1152x648 image)

The panel's black background can't be told apart from the black bezel, so
these corners were not read off visible edges. They come from the content
the firmware draws at known places: the label starts at panel (8, 10), the
pie is centred at (238, 178) with radius 50, plus the slope of the three
buttons. That gives a scale of about 0.245 image px per panel px in this
downscaled image (0.49 at full resolution) and a rotation of about -5.5 deg
(the panel's x axis rises to the right). Expect them to be off by up to
about 3 px here, more near the edges because of the uncorrected lens.

| corner       | panel (x, y) | committed image (x, y) | full 2304x1296 (x, y) |
|--------------|--------------|------------------------|-----------------------|
| top-left     | (0, 0)       | (448, 113)             | (896, 226)            |
| top-right    | (320, 0)     | (526, 105)             | (1052, 210)           |
| bottom-right | (320, 240)   | (532, 164)             | (1063, 328)           |
| bottom-left  | (0, 240)     | (454, 172)             | (907, 343)            |

The M5Stack's whole front face (bezel and buttons) covers about x 440..545,
y 85..200 in the committed image. The FRDM-MCXA153's TFT shield (backlit glass with nothing drawn, mean
luma about 0.18) is the tilted rectangle below it, around x 410..570,
y 225..390.

## tailvision-02-2026-12-13-dark.jpg

- **Taken:** 2026-12-13 16:31 UTC, by the camera-session item, with the same
  fixed-exposure command as above. Full resolution 2304x1296, straight from
  `cvi-still` (81,944 bytes; not downscaled, not lens-corrected).
- **What the panel showed:** the same old `0fa795b` three-chart frame as the
  daylight fixture. What changed is the room: it was dark, so the panel is
  the only bright thing in the frame (the FRDM shield is off or dark). Kept
  because it is in the calibration's own coordinates (full resolution) and is
  the dark-room case.
- **Calibration:** `tailvision-02.toml` (`corners`) was fitted on this still.
  Two more stills 5 s apart gave the same corners within 0.5 px.
- Automatic detection fails on it (`screen not found: lit area too small`):
  the panel is about 0.6 % of the frame, below the detector's 2 % minimum.
  On the daylight fixture it fails too (`lit area is not a quad`), because the
  panel's black can't be told from the bezel.

## tailvision-02-2026-12-22.jpg and tailvision-02-2026-12-22-b.jpg

- **Taken:** 2026-12-22 about 01:44:50 and 01:46:37 UTC (about 1 min 40 s
  apart), by the camera-refit item. Full resolution 2304x1296, straight from
  `cvi-still` (not downscaled, not lens-corrected). The files are 79,779 and
  84,518 bytes.
- **Command:** `ssh root@tailvision-02 -- 'cvi-still --output - --quality 85
  --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 --metadata /tmp/m.json
  2>/dev/null' > still.jpg`. The metadata file was read and then removed.
- **Metadata (same for both):** ExposureTime 7992, AnalogueGain 1.1221,
  DigitalGain 1.0, ColourGains [2.4297, 1.7100], ColourTemperature 6435,
  LensPosition 0.980, ScalerCrop (0, 0)/4608x2592, SensorMode 2304x1296
  binned, imx708_wide.
- **What the screens showed:** the room was dark. **The M5Stack panel was
  dark:** nothing was lit at the old corners or at the old corners shifted by
  (+50, +175). Straightened crops of x 800..1300, y 250..625 had a mean
  luma of 1.8/255, which is sensor noise. The only light there was one
  small green point near (1042, 255). **The FRDM shield area was dark too**
  (shifted rough corners, crop x 850..1290, y 780..1110, mean luma 1.7/255).
  At this exposure, with no room light, you cannot tell whether either board
  is still on the desk.
  The only lit things in the frame are other devices outside this project's
  resources. Two or three screens show Slint demo pages ("Slint", "Shader
  Effects") at about x 320..830, y 900..1290, and there are a few status
  LEDs at the left edge.
- **Why kept:** they record that the 2026-12-13 corners could not be
  refitted on 2026-12-22 (see `tailvision-02.toml` and CAMERA.md "Compare
  results").

## old-frame-0fa795b.png

A 320x240 reference of the frame the panel showed in both 2026-12-13 stills: the
drawing code of `hardware/m5stack-core-basic/src/main.rs` at commit `0fa795b`
(label `embedded-charts 0.4.0  line / bar / pie` at (8,10), 48-point orange
line chart in (8,16)-(312,112), six deep-sky-blue bars in (8,124)-(156,232),
five-slice pie radius 50 in (164,124)-(312,232)), drawn with the current
library into `camera-ref`'s in-memory `Frame` and written with its
`write_png` (logical colours). It was rendered once by a throwaway program
outside the repository; the reference renderer itself only renders the
current firmware's scenarios. It is the only reference the lit M5Stack stills
can PASS against until the current firmware is flashed.

## Corners in the daylight fixture

The rough corners above were refined the same way as the calibration (fit
against `old-frame-0fa795b.png`): TL (448.0, 113.0), TR (524.8, 105.5),
BR (530.8, 163.0), BL (454.5, 171.2) in the 1152x648 image. Doubled, they
sit about 4 full-resolution px right of and below the dark still's corners:
the camera or the board moved slightly between 11:08 and 16:31.

## frdm-mcxa153-shield-2026-12-14.jpg

The Waveshare 2.8" ST7789 shield on the FRDM-MCXA153, filmed by
tailvision-02. **The shield was dark in every still, so the geometry below is
a rough estimate read by eye, not a calibration.**

- **Taken:** 2026-12-14 about 13:56 UTC (three stills 10 s apart), full
  resolution 2304x1296 straight from `cvi-still`, not downscaled. The second
  still is committed: 607,873 bytes, under the 700 KB guideline.
- **Command:** `ssh root@tailvision-02 -- 'cvi-still --output - --quality 85
  --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 --metadata /tmp/m.json
  2>/dev/null' > still.jpg`; the metadata file was read and then removed.
- **Metadata (same for all three):** ExposureTime 7992, AnalogueGain 1.1221,
  DigitalGain 1.0, ColourGains [2.4297, 1.7100], ColourTemperature 6435,
  LensPosition 0.980, ScalerCrop (0, 0)/4608x2592, SensorMode 2304x1296
  binned, imx708_wide.
- **What the screens showed:** the M5Stack showed the three-chart frame (line,
  bars, pie). The shield showed a uniformly dark glass area inside its white
  bezel line (backlight off or nothing drawn). Nothing is blown out, so
  shorter shutters (4 ms, 2 ms) were not tried: they would only darken the
  M5Stack.
- **Camera position:** the shield sits below the M5Stack, tilted, with the
  glass edge at about x 850..1165, y 655..940.

Rough corners of the dark active area (full-resolution capture px, camera
order, eyeballed, +-20 px):

| corner (camera order) | capture (x, y) |
|-----------------------|----------------|
| 1 top                 | (992, 658)     |
| 2 right               | (1162, 748)    |
| 3 bottom              | (1005, 935)    |
| 4 left                | (850, 838)     |

- **Size:** about 192 px along edge 1-2 and about 240 px along edge 2-3 (and
  230 px along 1-4).
- **Rotation:** edge 1-2 runs about 28 degrees below horizontal; the long
  edge about 30 degrees off vertical. The panel is portrait-ish in the frame,
  turned about 28-30 degrees.
- **Camera px per panel px:** assuming the 320x240 area, the long edge
  (~240 px / 320) gives about 0.75 and the short (~192 px / 240) about 0.80:
  roughly 0.78, about 1.6x the M5Stack's 0.49.
- **Resolution verdict:** the camera resolves this panel better than the
  M5Stack, so the coarse cell grid is resolvable once the panel is lit and
  its corners are known.
- **Automatic detection:** `cargo run --release --locked -- --capture
  frdm-mcxa153-shield-2026-12-14.jpg --reference old-frame-0fa795b.png`
  (no corners) printed `screen not found: lit area is not a quad (fill 0.51)`
  and `CAMCHECK ... screen=not-found verdict=FAIL`. The shield is not lit, and
  its panel (about 1.5 % of the camera picture) is under the 2 % lit-area
  threshold anyway, so pass corners.
  (To repeat it, run from `../compare` with `../fixtures/` before both file
  names.)
- **Pending:** which camera corner is panel (0,0) and the exact corners are
  unknown until known content is on the panel. The shield firmware (cargo
  feature `shield`, not yet run on a board) shows a boot pattern with a white
  border and corner squares TL red, TR green, BR blue, BL yellow; a person must flash the board and capture the
  panel, then find the corners from that boot pattern with `camera-calibrate
  --boot-pattern` without `--reference`, as in CAMERA.md "Calibration of the
  FRDM shield" (not with the chart fit).
  `tailvision-02.toml` `[frdm-mcxa153]` holds only `rough_corners`.
