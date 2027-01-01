# Camera check: board-side steps

The camera check compares what the M5Stack Core Basic's ILI9342C panel shows
with reference images rendered on the host. This file is the part a person
runs **on a node, before a camera capture**: attach the board's serial
adapter, flash the command-driven image once, and put each scenario on the
screen.

The authoritative sources are `hardware/m5stack-core-basic/src/main.rs` and
`switches.rs` (module docs), `hardware/chart-bench` and the `list` command of
the flashed image. Another plan may
change the scenarios; if `list` disagrees with this file, trust `list`.

## Before the first command: set `TMPDIR`

The commands here and in [`../CAMERA.md`](../CAMERA.md) put their scratch files
(references, stills, straightened and difference pictures) in `$TMPDIR`. A
normal shell does not set it. Run this once in **every shell** you use,
including a second one for captures:

```sh
export TMPDIR="${TMPDIR:-$HOME/camcheck}"; mkdir -p "$TMPDIR"
```

A `TMPDIR` that is already set is kept; otherwise it is `~/camcheck`. Do not
commit the files in it.

## 1. Attach the serial adapter over USB/IP

The Core Basic's USB serial port sits behind a serial-over-tailnet host named
`m5stack-core-basic-console` (bus id `1-1`).

```sh
sudo usbip attach -r m5stack-core-basic-console -b 1-1
```

Find the tty it created (usually `/dev/ttyUSB0`, or `/dev/ttyACM0`):

```sh
usbip port
ls -l /dev/ttyUSB* /dev/ttyACM*
sudo dmesg | tail -n 20
```

When you are done, detach (the port number comes from `usbip port`):

```sh
sudo usbip detach -p 0
```

## 2. Build and flash the command-driven image, once

USB/IP moves about 21 KiB in 208 s (see `hardware/MEASURING.md`), so flash
once and select every scenario by command afterwards. Never reflash to change
a scenario.

```sh
. ~/export-esp.sh          # esp toolchain from espup (channel "esp")
# builds xtensa-esp32-none-elf, then `espflash flash --monitor`
(cd hardware/m5stack-core-basic &&
  cargo run --release)
```

The crate's `.cargo/config.toml` sets the target and the runner. `espflash`
backs nothing up: save the old flash first if you need it
(`espflash read-flash 0 0x1000000 backup.bin`). Leave the monitor with
Ctrl-C before opening the console below, so only one program holds the tty.

## 3. Open the console and show each scenario

Open the tty at 115200 8N1; lines end with `\n` (`\r\n` is accepted):

```sh
picocom --omap crlf -b 115200 /dev/ttyUSB0   # replace with the tty from step 1; exit: Ctrl-A Ctrl-X
```

Keep `--omap crlf`: without it picocom sends a bare `\r` on Enter, which the
firmware drops, so no command runs (see
[`../MEASURING.md`](../MEASURING.md) "Setup").

Press the board's reset button if you missed it, and wait for:

```
READY board=m5stack-core-basic backend=<backend>
```

(`<backend>` is the math backend the image was built with, `floating-point` by
default; it is a build-time choice, not a command.) At boot the panel is
black and the top 16 rows (y 0..16, the strip reserved for the camera) are
empty: the firmware draws no label until the first run. (`render` writes a
`boot.png` with the label `line - - fnv=00000000` in the strip; the
board does not draw it, which is why the compare commands ignore the strip.)

Commands are case-sensitive; every command ends with a line starting with
`END`. **Do not send a command while a `run` is in
progress** (the UART FIFO is 128 bytes and is not read until `END`).

| Send | Reply |
|---|---|
| `help` | `INFO commands: scn <name> \| opt <name> <value> \| run <n 1..1000>`, two more `INFO` lines for the switches, then chart-bench's `INFO` lines, then `END` |
| `list` | `SCN <name> <parameters>` per switch scenario, `OPT <name> <values> default=<v> <description>` per switch, then chart-bench's `SCENARIO name=<name> kind=<k> n=<n> radius=<r>` lines, then `END` |
| `scn <name>` | `OK scn=<name>`, `END`; or `ERR unknown scenario` |
| `opt platform <native\|generic\|math>`, `opt renderer <none\|tft>` | `OK opt <name>=<value>`, `END`; or `ERR unknown option` / `ERR bad value for <name>` |
| `run <n>` (a bare number) | `n` lines `RUN scn=<s> platform=<v> renderer=<v> i=<k> us=<t> fnv=<8 hex>`, then `END n=<n>` |
| `std [reps=<n>]` | chart-bench: one `RUN board=... name=... draw=<8 hex> ...` line per standard scenario, then `END` |
| `run kind=<line\|bar\|pie> [n=<n>] [radius=<r>] [reps=<n>]` | chart-bench: one `RUN board=...` line, then `END` |

Bad input answers `ERR <reason>` and `END` (for example `ERR unknown command`,
`ERR bad arguments`, `ERR run count must be 1..1000`, `ERR line too long`);
the firmware never panics on bad input. The `RUN board=...` line is described
in [../chart-bench/README.md](../chart-bench/README.md).

First ask the image which scenarios it has:

```
list
```

As of this writing the image defines `line`, `bar`, `pie` (charts drawn to the
panel, below the strip) and `k_sqrt`, `k_sin`, `k_cos`, `k_line`, `k_rect`
(timing kernels that do not write chart pixels to the panel; not useful for the
camera). The boot frame is the black screen above. For each chart scenario the
list prints, send:

```
scn line
run 1
scn bar
run 1
scn pie
run 1
```

Use `run 1`, not a larger count, so the frame stays on screen for the camera
and nothing redraws it.

**Reset the board before each chart scenario you capture** (reset button, then
wait for `READY`). A chart run clears only its own chart area (and the strip),
so without a reset `bar` leaves the `line` chart on the panel, `pie` leaves
both, and the compare with a single-chart reference fails. The `k_*` runs
redraw only the strip, so earlier charts stay under it too. `check.sh` (see
"Shield 5"; it works for this board as well) calls `run.sh` once per scenario,
which starts the firmware again; its `--no-show` leaves the screen as it is.

Calibrating the corners is the exception: it needs all three charts on the
panel together, so there you do not reset between the runs (see
[`../CAMERA.md`](../CAMERA.md#calibration)).

One scenario produces:

```
OK scn=line
END
RUN scn=line platform=- renderer=- i=0 us=<t> fnv=<8 hex>
END n=1
```

(the first two lines answer `scn line`, the last two `run 1`)

After the run the strip is cleared and redrawn with the banner
`<scn> <platform> <renderer> fnv=<8 hex>`, with `-` for a switch that does not
apply (both, for the charts; for example `line - - fnv=1a2b3c4d`). The `fnv`
in the banner equals the one in the `RUN` line: write it down per scenario, it
identifies which frame the camera saw. For `line`, `bar` and `pie` it is chart-bench's draw-stream checksum, the
`draw=` of `run kind=<k>`, which `hardware/run.sh check` compares with the host
(see "Two checksums" below). After a chart-bench command (`std`,
`run kind=...`) the strip shows `<name> us=<us> draw=<8 hex>` of its last
`RUN` line instead. `us` is a timing, not
needed here. Leave the platform and renderer switches at their defaults
(`native`, `none`) for reference-comparable frames; `opt` is only needed for
the timing measurements in `hardware/MEASURING.md`.

Capture the screen (step below) before sending the next `scn`.

## What a PASS does not prove

`camera-compare` can print `verdict=PASS` for a wrong picture, and `FAIL` for a
good one. The faults and figures below come from **synthetic pictures**, not
from a camera or a board: the reference frames of commit `bf78c87`, edited, and
compared with the corners given, `--ignore 0,0,320,16` and the default
thresholds, once as they are and once blurred and dimmed. Real pictures may
score differently. The evidence on this page is mostly synthetic, and no lit
still of today's frames exists.

**A PASS can miss these.** All are results from synthetic pictures:

- any one bar missing, at half height or in red, green or orange, on both
  boards;
- the 20 %, 15 % or 10 % pie slice missing on the M5Stack;
- a gap in the FRDM shield's line as wide as 4/19 of the line;
- a chart turned or mirrored in place: the bar chart on both boards, and on the
  shield also the line (mirrored left to right, or turned by 180 degrees) and
  the pie (mirrored top to bottom, or turned by 180 degrees);
- a chart shifted by 8 pixels, and several charts shifted by 16 or 24 pixels.

**First, compare the checksum.** Check out the commit you flashed and, from the
repository root, print the host reference for your board:

```sh
cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --example reference -- m5stack-core-basic
cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --example reference -- frdm-mcxa153
```

The board's `READY` line and the reference's must name the same `backend`.
Compare the board's `RUN scn=... fnv=` line for each chart with the reference
line of the same kind. On the M5Stack, `fnv=` must equal the reference's
`draw=`. On the shield, `fnv=` and `lit=` must equal the reference's `fnv=` and
`lit=`. A match shows that the board computed the right drawing. It says nothing
about what the panel shows.

**Then look at the pictures, even after a PASS.** Run `check.sh` with
`--keep <dir>`, so that the straightened pictures are saved:

```sh
. ~/export-esp.sh   # needed to build the M5Stack firmware (the first command)
hardware/camera-check/check.sh --keep "$TMPDIR/keep" line bar pie
hardware/camera-check/check.sh --screen frdm-mcxa153 --keep "$TMPDIR/keep-frdm" line bar pie
```

For each scenario `<s>`, open `<s>-warped.png` (the straightened capture) next
to `<s>-reference.png`. Count the bars, the pie slices and the line's peaks, and
check the colours and the direction of each chart.

**M5Stack line chart: do not rely on the verdict, `PASS` or `FAIL`.** The line
is only one pixel wide, and a correct picture fails at the rig's size (0.49
camera pixels per panel pixel). The reference of commit `2a32d77`, scaled to
that size and not even blurred, gave `layout=0.571`, `colour=1.000`, `present=3/3` and `FAIL`.
Compare the checksum, then look at the straightened picture: one unbroken
orange zigzag that rises to the right, in the upper half.

**Shield line chart: a `PASS` does not prove the direction.** Synthetic
pictures of it, mirrored or turned by 180 degrees, passed. The text strip at
the top of the straightened picture must read normally.

**Shield bar and pie charts:** check that bars are shown and not a line (a
blurred synthetic picture of the line passed as the bar chart). In the pie, the
large wedge is upper right and the small one lower left.

**Shield boot picture: do not rely on `camera-compare`.** With synthetic
pictures it passed the boot picture mirrored, turned by 180 degrees, or with red
and blue swapped. Take the boot still ([Shield 6](#shield-6-first-time-calibration-a-person-once-after-flashing),
step 1) and run, with `x0,y0,x1,y1` replaced by the box around the lit shield
in that still (Shield 6, step 2):

```sh
(cd hardware/camera-check/calibrate &&
  cargo run --release --locked -- --boot-pattern \
    --capture "$TMPDIR/frdm-boot.jpg" --region x0,y0,x1,y1)
```

- Look at the corner squares on the panel or in the still: red top left, green
  top right, blue bottom right, yellow bottom left, with the panel's text
  upright. Do not judge this from a `--save-warped` picture of this tool: it is
  straightened by the colours, so a turned or mirrored panel looks right in it.
- A mirrored panel is reported as `mirrored=yes`.
- With red and blue swapped the tool finds no yellow square and exits with
  status 2.
- A panel turned by 180 degrees still gives exit status 0 and `mirrored=no`.
  The `panel (0,0) is the ... corner` line names the opposite corner of the
  still (the `rotation` and `quarter` values also change by 180). Note which
  corner of the board's screen is red, and compare it each time. Which edge
  should be up is not known yet (see
  [`../frdm-mcxa153/SHIELD.md`](../frdm-mcxa153/SHIELD.md)).

**Do not tighten the thresholds instead.** In synthetic pictures
`--layout-min 0.90` and `--colour-min 0.95` miss fewer faults, but they are no
remedy: they also reject the good real pictures of 2026-12-13 in
[`fixtures/`](fixtures/README.md).

## Capture and compare

These steps run on the node that has `ssh` access to `tailvision-02` and a Rust
toolchain. Scratch files go to `$TMPDIR` (see
["Before the first command"](#before-the-first-command-set-tmpdir)). The camera
method, resolution and calibration are recorded in
[`../CAMERA.md`](../CAMERA.md); if the commands below disagree with it, trust
`CAMERA.md`.

### 1. Render the references (once per checkout)

```sh
(cd hardware/camera-check/render &&
  cargo run --release --locked -- --out "$TMPDIR/refs")
```

This writes `boot.png`, `line.png`, `bar.png`, `pie.png` and the `k_*` frames
into the directory and prints `REF scn=<name> fnv=<8 hex> file=<path>` per
frame. This `fnv` is render's own picture hash (FNV-1a over x, y and the
Rgb565 value of every pixel drawn, in draw order). It is **not** the checksum
the board reports: the board's `fnv` for `line`, `bar` and `pie` is
chart-bench's draw-stream checksum, so the two differ. Do not compare them;
see "Two checksums" below.

### 2. Capture a still with tailvision-02

The access method is recorded in `hardware/CAMERA.md` (section "Access"):
`cvi-still` over ssh with fixed exposure, which keeps the panel's colours.
At the time of writing:

```sh
ssh root@tailvision-02 -- \
  'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 2>/dev/null' \
  > "$TMPDIR/still.jpg"
```

It takes about 5 s and returns a 2304x1296 JPEG. Do not capture while a
tailvision MCP capture is running (same camera).

### 3. Compare the still with the reference of the scenario shown

```sh
(cd hardware/camera-check/compare &&
  cargo run --release --locked -- \
    --capture "$TMPDIR/still.jpg" --reference "$TMPDIR/refs/line.png" \
    --calibration ../fixtures/tailvision-02.toml --ignore 0,0,320,16 \
    --save-warped "$TMPDIR/warped.png" --save-diff "$TMPDIR/diff.png")
```

- `--calibration <file>` holds the panel's four corners in capture pixels
  (a `corners = [x0, y0, ..., y3]` line). The M5Stack corners in
  `../fixtures/tailvision-02.toml` are **stale**: refit them first, as in
  [`../CAMERA.md`](../CAMERA.md#calibration) ("Redo it"), and write the new
  ones to that file. Without `--calibration` or
  `--corners`, the tool looks for the lit screen itself and prints the
  `corners = [...]` line it found, which you can save as a calibration file.
  Before you save it, look at the `--save-warped` picture: it must show the
  whole panel and nothing else. Keep other lit screens out of the camera's
  picture, because detection takes the largest lit screen without a warning.
  Do not save the line when the tool warns that the corners are coarse or may
  reach past the screen
  ([`compare/README.md`](compare/README.md#warnings)). Prefer
  `camera-calibrate` ([`../CAMERA.md`](../CAMERA.md#calibration)).
  On this rig detection with its default options fails even on a lit panel
  (`CAMERA.md` "Calibration"), so give the corners. That file is also
  `check.sh`'s default.
  Re-check the corners (look at `warped.png`) whenever the camera or the board
  has been moved.
- `--ignore 0,0,320,16` leaves out the top 16 rows, the status strip with
  timing and checksum text that changes between runs.
- `--save-warped` is the straightened 320x240 capture, `--save-diff` the
  difference picture (red: in the reference but missing in the capture, blue:
  extra in the capture, grey: ignored). Use them when a check fails.
- Thresholds (`--layout-min`, `--colour-min`, `--lit-threshold`,
  `--colour-tolerance`, `--present-ratio`, ...) are listed by `--help` and in
  `compare/README.md`; the defaults are fine unless `CAMERA.md` says otherwise.

The last line of output is the verdict:

```
CAMCHECK capture=<file> reference=<file> screen=<found|given> layout=<0..1> colour=<0..1> present=<k>/<n> verdict=<PASS|FAIL>
```

| Field | Meaning |
|---|---|
| `screen=found` / `given` | the screen was detected automatically / the corners came from `--corners` or `--calibration` |
| `layout` | how well the lit and dark regions match the reference (needs `--layout-min`, 0.70) |
| `colour` | how many lit cells have the reference's colour within tolerance (needs `--colour-min`, 0.75) |
| `present=k/n` | `k` of the `n` reference regions (the chart areas) are visibly there |
| `verdict` | `PASS` if `layout` and `colour` reach their minimums, the reference has at least one region and all are present (`k` = `n`), else `FAIL` |

What the verdicts mean:

- **`verdict=PASS`** (exit 0): the scores reached their minimums and every
  region has light. It is a coarse check that can miss real faults, so it does
  not prove that the layout, colours or charts are right. Read
  ["What a PASS does not prove"](#what-a-pass-does-not-prove).
- **`screen=not-found verdict=FAIL`** (exit 1): with no corners given, no
  plausible screen was found. On this rig that also happens with a lit panel
  (`lit area too small`), so it does not tell you that the panel is dark.
- **`present=0/n` with `screen=given`**: no region of the reference is found
  at the corners. The panel is dark, the corners miss a lit panel, or the panel
  shows a different scenario (or nothing has been run since the reset). This
  line does not tell these apart: look at the still and `warped.png` (see
  "Dark picture" below).
- **`verdict=FAIL` with the screen found and some regions present**: look at
  `diff.png`. Low `layout` means a wrong or missing chart (or the wrong
  scenario on the screen, or wrong corners); low `colour` with good layout means
  the colours are off (exposure, white balance, or the panel's colour order or
  inversion).
- Exit status 2 is a usage or file error, not a verdict: a bad path, a
  reference that is not 320x240, a JPEG that is cut off (no end-of-image
  marker), or corners that are outside the picture, on one line or crossed
  (not convex).

The `fnv` in the board's banner and `RUN` line tells you which frame the
camera saw, but it is not comparable with the `REF` fnv (see below). The M5Stack
`boot.png` and `k_*` references are black below the ignored strip, so they have
no region (`present=0/0`) and can never PASS.

### Dark picture: dark panel or failed check?

The verdict line cannot tell the two apart, so open the still (and
`warped.png`) and look. At the fixed exposure a dark room is nearly black even
when all is well, but a lit panel stands out clearly, as in
`../fixtures/tailvision-02-2026-12-13-dark.jpg`.

| In the still | Meaning |
|---|---|
| the chart is visible on the M5Stack, `warped.png` is black, cut off or shifted | the check failed: refit the corners |
| the chart is visible and `warped.png` is straight, but it is `FAIL` | the check failed: wrong scenario or reference, leftover charts (no reset), or colours |
| no light at the M5Stack, only other things (other screens, LEDs) or nothing | **dark panel** (or no board there): the check has not tested anything |

The two 2026-12-22 fixtures are the last case: other devices' screens and a few
LEDs show that the camera works, while the M5Stack and the shield are dark. For
a dark panel:

1. Do not record the scenario as confirmed, and do not refit on this still:
   `camera-calibrate` still exits 0 and prints corners, fitted to noise.
2. Remember that the panel is black after a boot or reset until the first run.
   Send `scn <name>` and `run 1` and check that the `RUN` and `END n=1` lines
   come back. No reply means the board or console is the problem (power,
   USB/IP, only one program on the tty).
3. Look at the panel in person. If it is lit, the camera is not seeing it:
   turn on a room light and capture again with the same command, to see
   whether the board is in the frame and where. If it is dark although the
   `RUN` line came back, note that with the `RUN` line and check the board
   (power, backlight) before going on.

### Two checksums

| Where | Name | Definition | Compare with |
|---|---|---|---|
| Board, `std` / `run kind=...` (`RUN board=...`) | `draw=` | chart-bench's FNV-1a over every `DrawTarget` call the chart makes (`HashTarget`, see `../chart-bench/README.md`) | the host reference |
| Board, `run <n>` (`RUN scn=...`) and the strip label | `fnv=` | for `line`, `bar`, `pie` the same value as `draw=`; for `k_*` a hash of the result bits or pixels | the host reference for `line`/`bar`/`pie` only |
| `camera-check/render` (`REF scn=... fnv=`) | `fnv=` | its own hash of each drawn pixel (x, y, Rgb565) | nothing on the board; it only names the reference image |

To check a board log, compare it with the host reference, not with `REF`:

```sh
. ~/export-esp.sh   # run.sh builds the M5Stack firmware
hardware/run.sh m5stack-core-basic std > m5.log
hardware/run.sh check m5stack-core-basic m5.log
# the expected lines themselves:
cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --example reference -- m5stack-core-basic
```

(`check` runs that `reference` example itself unless you give it a reference
file.) The camera compares pictures; `check` compares checksums.

### 4. Loop over all scenarios

Per scenario: reset the board, show the scenario (console from the board-side
steps), capture before the next `scn`, compare against that scenario's
reference. Console:

```
scn line
run 1
```

then, on the node (the board's console must be closed or left idle while a
capture runs; the reference name equals the scenario name):

```sh
ssh root@tailvision-02 -- \
  'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 2>/dev/null' \
  > "$TMPDIR/line.jpg"
(cd hardware/camera-check/compare &&
  cargo run --release --locked -- --capture "$TMPDIR/line.jpg" \
    --reference "$TMPDIR/refs/line.png" \
    --calibration ../fixtures/tailvision-02.toml \
    --ignore 0,0,320,16 --save-diff "$TMPDIR/line-diff.png")
```

The `CAMCHECK` line is the verdict. The command exits 0 on `verdict=PASS`, 1
on `verdict=FAIL` and 2 on a usage or file error, which is not a verdict. A
pipe, for example into `tail`, hides that status unless `set -o pipefail` is
on.

Repeat with `bar` and `pie`. As above, `../fixtures/tailvision-02.toml`
holds stale M5Stack corners until you have refitted them
([`../CAMERA.md`](../CAMERA.md#calibration)).

Do not send the commands from a script that opens the serial port each time
(for example `printf ... > /dev/ttyUSB0`): opening the port may reset the
board, and then a fixed wait may be too short for the boot and the run. Use
one of these instead. Neither the reset nor these two ways have been confirmed
on a board.

- **One open terminal:** leave picocom (step 3) running, type the commands
  there, and capture from a second shell after `END n=1` has come back.
- **`check.sh`** (see "Shield 5"; it serves both boards). Close picocom first.
  From the repository root:

  ```sh
  . ~/export-esp.sh   # check.sh builds the M5Stack firmware through run.sh
  hardware/camera-check/check.sh --keep "$TMPDIR/keep" line bar pie
  ```

Take the scenario names from `list`. Leave the `k_*` scenarios and the boot
frame out: their references can never PASS (see above), and the compare
ignores the strip.

## FRDM-MCXA153 with the Waveshare 2.8" ST7789 shield

The second screen in the camera's frame. Same method as the M5Stack steps
above, with a different board, firmware feature and calibration section. The
shield output is an optional cargo feature (`shield`) of
`hardware/frdm-mcxa153`; the default measurement image has no shield code.
**Nothing here has run on a board yet**: the screen's exact corners are still
unknown, so until a person has done the first-time calibration below, the
shield compare cannot run (`--screen frdm-mcxa153` finds no `corners`).

Pins, jumpers (SB1-SB3 must be bridged), the 5 V check, image sizes and what
the boot pattern should look like are in
[`../frdm-mcxa153/SHIELD.md`](../frdm-mcxa153/SHIELD.md); they are not
repeated here. The panel layout is in [`../frdm-shield`](../frdm-shield/README.md):
a 16-row strip (y 0..16) with `<name> fnv=<hex> lit=<n>`, below it the
128x64 chart-bench frame at 2x, at (32,64).

### Shield 1. Attach the adapter, flash the shield image once

The adapter is `frdm-mcxa153-console` (bus id `1-1`):

```sh
sudo usbip attach -r frdm-mcxa153-console -b 1-1
usbip port                  # note the port number for the detach
```

Flash the image built with the shield feature, once. USB/IP moves about
21 KiB in 208 s, and the shield image is several KiB larger than the default
one (`../frdm-mcxa153/shield-image-check.sh` builds both and prints their
sizes), so expect a full flash to take more than five minutes. From the
repository root:

```sh
RUN_FW_FEATURES=shield hardware/run.sh frdm-mcxa153 'scn line; run 1'
```

`run.sh` attaches the adapter itself if it is not attached, builds
`hardware/frdm-mcxa153` with `--features shield` for `thumbv8m.main-none-eabi`
(use `RUN_FW_FEATURES`, not `RUN_FEATURES`: the latter also goes to
chart-bench, which has no `shield` feature), flashes only what changed,
waits for `READY`, sends the commands and prints the protocol lines. To go
back to the measurement image, run it without `RUN_FW_FEATURES`. By hand:
`cd hardware/frdm-mcxa153 && cargo run --release --locked --features shield`
(see SHIELD.md "Building and flashing").

At boot, after `READY board=frdm-mcxa153 ...`, the panel shows the **boot
pattern**: black, a 2-px white border, 12x12 corner squares (top-left red,
top-right green, bottom-right blue, bottom-left yellow) and the text
`frdm-mcxa153 shield ready` near the top. That is `frdm_shield::draw_boot`,
and it is the frame the first-time calibration needs.

### Shield 2. The RTT console and the scenarios

The firmware takes the same commands as the M5Stack image (`list`, `scn
<name>`, `run <n>`, `std`, `run kind=...`) over RTT down channel 0. The simple
way is `run.sh`, which sends `;`-separated commands in one session and
prints the replies:

```sh
RUN_FW_FEATURES=shield hardware/run.sh frdm-mcxa153 list
RUN_FW_FEATURES=shield hardware/run.sh frdm-mcxa153 'scn line; run 1'
```

(`run.sh` stops probe-rs and detaches at the end; the panel keeps the last
frame while the board has power.) Interactively, `cargo run --release
--locked --features shield` in `hardware/frdm-mcxa153` opens probe-rs's RTT
terminal; type one line at a time and wait for `END` before the next. The
scenarios are chart-bench's; ask `list` and trust it over this file. For each
chart scenario send:

```
scn line
run 1
```

The `RUN scn=line ... fnv=<h> lit=<n>` line answers `run 1`; after it the
firmware draws the frame on the panel (about 0.2 s at 6 MHz SPI). Use
`run 1`, so the frame stays up for the camera; `scn`, `opt`, `help` and
`list` leave the panel as it was. The `k_sqrt`, `k_sin` and `k_cos` kernels
draw nothing, so the panel shows only the strip over black.

### Shield 3. The strip and the checksums

The strip reads `<name> fnv=<hex> lit=<n>`. Its `fnv` and `lit` are the
`fnv=` and `lit=` of the board's `RUN` line for `line`, `bar`, `pie`,
`k_line` and `k_rect` (not for `k_sqrt`, `k_sin`, `k_cos`, whose `RUN` line
prints a result hash). They are also the **`fb=` and `lit=` of the `REF`
line** that `render --screen frdm-mcxa153` prints. Compare the strip with
`fb=`, **not** with the `REF` line's `fnv=`: that one is the hash of the
reference frame's draw stream (strip and chart as the shield draws them), as
in "Two checksums" above, and names the reference image only. Read `REF`
lines as `key=value`: only the shield's chart lines have `fb` and `lit`.
This is how you know which frame the camera saw.

### Shield 4. Render the references, capture, compare

Render the shield's references (320x240 landscape, the same orientation as
the firmware; logical RGB565 colours, so the panel's colour order and
inversion are not applied):

```sh
(cd hardware/camera-check/render &&
  cargo run --release --locked -- --screen frdm-mcxa153 --out "$TMPDIR/refs-frdm")
```

This writes `boot.png`, `line.png`, `bar.png`, `pie.png` (no `k_*` frames for
the shield) and prints `REF scn=<name> fnv=<h> file=<path>`, with `fb=<h> lit=<n>` added for the chart scenarios.

Capture a still with the same fixed-exposure `cvi-still` command as for the
M5Stack ("Capture and compare", step 2), while the scenario is on the panel
and before the next `scn`:

```sh
ssh root@tailvision-02 -- \
  'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 2>/dev/null' \
  > "$TMPDIR/frdm-line.jpg"
```

Compare it with the scenario's reference, taking the corners from the
`[frdm-mcxa153]` section of the calibration file and leaving out the strip:

```sh
(cd hardware/camera-check/compare &&
  cargo run --release --locked -- \
    --capture "$TMPDIR/frdm-line.jpg" --reference "$TMPDIR/refs-frdm/line.png" \
    --calibration ../fixtures/tailvision-02.toml --screen frdm-mcxa153 \
    --ignore 0,0,320,16 \
    --save-warped "$TMPDIR/frdm-warped.png" --save-diff "$TMPDIR/frdm-diff.png")
```

The verdict line and its fields are as for the M5Stack above. Corners in
`[frdm-mcxa153]` are in **panel order** (TL, TR, BR, BL of the panel's
pixel grid), even though the shield appears rotated about 28-30 degrees in the
frame. `rough_corners` in that section is never read as a calibration.

Reading the shield's verdicts: the shield is about 0.78 camera px per panel
px, so the camera resolves the 2x chart's regions better than the M5Stack's.
`present=0/n` with `screen=given` means a dark panel, corners that miss it or a
wrong scenario (look at the still, as in "Dark picture" above);
low `layout` with a good picture in `warped.png` means the corners need
refitting (re-run the calibration below); low `colour` with good layout
points at the panel's colour order or inversion (SHIELD.md has the table),
or at exposure. Remember that the boot pattern is **not** a scenario:
compare `boot.png` only against a still taken before any `run`.

If you want automatic detection instead of corners (for example to get
first corners without the boot-pattern tool), the small screen needs
`--min-area 0.004` and a `search = [x0, y0, x1, y1]` line in the section (or
`--search x0,y0,x1,y1`) around the rough position, plus a lit panel; see
[`compare/README.md`](compare/README.md) "Small screens in a wide frame".
The `search` rectangle is not committed. Before you save a detected `corners`
line, look at the `--save-warped` picture. Keep other lit screens out of the
camera's picture, or at least outside the `search` rectangle: detection takes
the largest lit screen it searches, without a warning. Prefer the
`camera-calibrate` steps below.

### Shield 5. The loop: `check.sh`

[`check.sh`](check.sh) does render, show, capture and compare for every
scenario, for either screen, and prints a `CAMCHECK` line per scenario and a
final `CAMCHECK-SUMMARY screen=<s> pass=<k> fail=<n>`:

```sh
hardware/camera-check/check.sh --screen frdm-mcxa153 --keep "$TMPDIR/keep-frdm" line bar pie
hardware/camera-check/check.sh --screen frdm-mcxa153 --keep "$TMPDIR/keep-frdm" --no-show line   # panel already shows it
hardware/camera-check/check.sh --help
```

For the frdm screen it shows each scenario with `RUN_FW_FEATURES=shield
hardware/run.sh frdm-mcxa153 'scn <s>; run 1'` (so it flashes the shield
image when needed), waits `CHECK_SETTLE` seconds (2), captures over ssh and
compares with `--screen frdm-mcxa153 --ignore 0,0,320,16`. The default
calibration is `fixtures/tailvision-02.toml`. Exit status 0: all pass; 1: a
scenario failed; 2: a usage or tool error, for example no `corners` under
`[frdm-mcxa153]` yet. [`check-selftest.sh`](check-selftest.sh) tests the
script with fake tools and needs no board or camera.

### Shield 6. First-time calibration (a person, once, after flashing)

The committed `[frdm-mcxa153]` section holds only `rough_corners`, from a
still taken while the shield was dark. The exact corners and which camera
corner is the panel's (0,0) need known content on the lit panel, so they wait
for a person to flash the board. Until `corners` is in that section, the
shield compare and `check.sh --screen frdm-mcxa153` cannot run. Do not
copy the M5Stack's corners; the camera also moved by about (+50, +175) px
since the M5Stack calibration, so those need a refit (see
[`../CAMERA.md`](../CAMERA.md) "Calibration").

1. Flash and boot the shield image (Shield 1). Do not send `run` yet, and
   take the still while the boot pattern is on the panel:

   ```sh
   ssh root@tailvision-02 -- \
     'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 2>/dev/null' \
     > "$TMPDIR/frdm-boot.jpg"
   ```

   Use fixed exposure: with automatic exposure the squares blow out to white.

2. Render the references (Shield 4). Open the new still and **find the lit
   shield in it** first. `x0,y0,x1,y1` below is the capture-pixel box around
   it, with a margin; set it from what you see. Do not take it from
   `rough_corners` alone: they are from the 2026-12-14 still, and
   [`../CAMERA.md`](../CAMERA.md#calibration) searched for the shield on
   2026-12-22 at those corners shifted by about (+50, +175) px. Always give
   `--region` when the M5Stack or another lit screen is in view. Keep coloured
   objects, LEDs and cables away from the panel's corners, and dim the room
   rather than the panel. Then find the corners and the orientation from the
   four coloured squares, **without `--reference`**, and use these corners:

   ```sh
   (cd hardware/camera-check/calibrate &&
     cargo run --release --locked -- --boot-pattern \
       --capture "$TMPDIR/frdm-boot.jpg" --region x0,y0,x1,y1 \
       --save-warped "$TMPDIR/frdm-boot-warped.png")
   ```

   It prints the four squares, `orientation rotation=... mirrored=...`,
   which corner is the panel's (0,0) and the `corners = [...]` line. A
   mirrored result means the panel's MADCTL is wrong
   (SHIELD.md has the fix table), not that the calibration is wrong. In a
   study with synthetic pictures drawn into a real still, searching the whole
   still refused 56 of 240 cases and got 1 wrong.

3. Then run the same command once more with `--reference boot.png`, **only as
   a check**. Never copy the corners from this second run: in a study with
   synthetic pictures, refining against `boot.png` with `--ignore 0,0,320,16`
   made them worse in 139 of 161 runs, and even without `--ignore` it can.

   ```sh
   (cd hardware/camera-check/calibrate &&
     cargo run --release --locked -- --boot-pattern \
       --capture "$TMPDIR/frdm-boot.jpg" --region x0,y0,x1,y1 \
       --reference "$TMPDIR/refs-frdm/boot.png" \
       --save-warped "$TMPDIR/frdm-check-warped.png")
   ```

   If it warns, or if one square's `pixels=` is more than twice another's,
   look at `frdm-boot-warped.png` (from step 2) and take the still again if
   the corners do not fit. In synthetic pictures this second run warned in all
   18 cases with wrong corners (the first run alone in 7; search region about
   110 px around the panel), but also on 5 of 960 good cases with no effect,
   JPEG, lens or stripes, 59 of 240 drawn into a real still and 87 of 240 near
   a corner of the frame. The square sizes differed that much in all 18, and
   in 26 of the 960.

   Check the corners by eye in any case. A refit against a chart frame is not
   a check: the shield's `bar` frame gave corners 2 to 4 px wrong from two
   opposite starts (study of 2026-12-24, synthetic frame drawn into a real
   still).

   - In the still, each of the four printed `square ... centre=(x, y)` points
     must lie on the real square of that colour.
   - `frdm-boot-warped.png` must reach all four edges of the panel: compare it
     with `boot.png`. The white border must show on every side, with nothing
     cut off and no dark margin outside it.

   If either fails, do not use the corners: take a new still and check
   `--region`.

4. Paste the `corners = [...]` line of step 2 under `[frdm-mcxa153]` in
   `fixtures/tailvision-02.toml`, with a comment giving the date and the still.
   Keep `rough_corners`. Then look at a second scenario. From the repository
   root, show it and capture it:

   ```sh
   RUN_FW_FEATURES=shield hardware/run.sh frdm-mcxa153 'scn bar; run 1'
   sleep 2
   ssh root@tailvision-02 -- \
     'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 2>/dev/null' \
     > "$TMPDIR/frdm-bar.jpg"
   ```

   Run the compare of Shield 4 on this still (`frdm-bar.jpg` against
   `refs-frdm/bar.png`) and on the boot still (`frdm-boot.jpg` against
   `refs-frdm/boot.png`), and look at each `--save-warped` picture next to its
   reference. A `verdict=PASS` does not prove that the calibration is right
   (see ["What a PASS does not prove"](#what-a-pass-does-not-prove)). Then
   commit the boot still as a fixture. When `corners` appears, the committed
   test that pins the section as not yet calibrated
   (`calibration_screen_has_no_corners_yet` in the compare crate) fails by
   design: replace it with a test on the new fixture.

Redo it when the camera, the shield or the board moves.
