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
  the frame, each small (about 1-2 % of the frame):
  - the **M5Stack Core Basic** (ILI9342C, 320x240, about 41x31 mm active
    area), in the upper middle of the frame, rotated about 5.5 deg.
  - the **Waveshare 2.8" TFT shield on the FRDM-MCXA153** (ST7789,
    320x240), below it and tilted more.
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
     > still.jpg

   # automatic exposure, focus and white balance (the panel blows out)
   ssh root@tailvision-02 -- 'cvi-still --output - --quality 90' > still-auto.jpg
   ```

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

To be filled in by the calibration session (plan item camera-session):
- fixed corners of the M5Stack panel in the capture frame.
- the exposure settings it settles on.
- how corners are re-checked when the camera moves.

Until then, the only corner estimate is the rough one in
[camera-check/fixtures/README.md](camera-check/fixtures/README.md).

## Compare results

To be filled in by the calibration session (plan item camera-session):
- verdicts of the compare tool on real stills against the rendered
  references.
- the thresholds tuned on that data.
