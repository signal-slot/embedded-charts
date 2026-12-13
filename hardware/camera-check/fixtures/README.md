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
y 85..200 in the committed image. The FRDM-MCXA153's TFT shield (lit, blank,
light grey) is the tilted rectangle below it, around x 410..570,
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

## old-frame-0fa795b.png

A 320x240 reference of the frame the panel showed in both stills: the
drawing code of `hardware/m5stack-core-basic/src/main.rs` at commit `0fa795b`
(label `embedded-charts 0.4.0  line / bar / pie` at (8,10), 48-point orange
line chart in (8,16)-(312,112), six deep-sky-blue bars in (8,124)-(156,232),
five-slice pie radius 50 in (164,124)-(312,232)), drawn with the current
library into `camera-ref`'s in-memory `Frame` and written with its
`write_png` (logical colours). It was rendered once by a throwaway program
outside the repository; the reference renderer itself only renders the
current firmware's scenarios. It is the only reference the stills can PASS
against until the current firmware is flashed.

## Corners in the daylight fixture

The rough corners above were refined the same way as the calibration (fit
against `old-frame-0fa795b.png`): TL (448.0, 113.0), TR (524.8, 105.5),
BR (530.8, 163.0), BL (454.5, 171.2) in the 1152x648 image. Doubled, they
sit about 4 full-resolution px right of and below the dark still's corners:
the camera or the board moved slightly between 11:08 and 16:31.
