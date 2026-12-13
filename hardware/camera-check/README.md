# Camera check: board-side steps

The camera check compares what the M5Stack Core Basic's ILI9342C panel shows
with reference images rendered on the host. This file is the part a person
runs **on a node, before a camera capture**: attach the board's serial
adapter, flash the command-driven image once, and put each scenario on the
screen.

The authoritative sources are `hardware/m5stack-core-basic/src/main.rs` (module
doc and `handle`) and the `list` command of the flashed image. Another plan may
change the scenarios; if `list` disagrees with this file, trust `list`.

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
dmesg | tail -n 20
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
cd hardware/m5stack-core-basic
. ~/export-esp.sh          # esp toolchain from espup (channel "esp")
cargo run --release        # builds xtensa-esp32-none-elf, then `espflash flash --monitor`
```

The crate's `.cargo/config.toml` sets the target and the runner. `espflash`
backs nothing up: save the old flash first if you need it
(`espflash read-flash 0 0x1000000 backup.bin`). Leave the monitor with
Ctrl-C (or Ctrl-R in espflash's monitor, then reset) before opening the
console below, so only one program holds the tty.

## 3. Open the console and show each scenario

Open the tty at 115200 8N1; lines end with `\n` (`\r\n` is accepted):

```sh
picocom -b 115200 /dev/ttyUSB0      # replace with the tty from step 1; exit: Ctrl-A Ctrl-X
```

Press the board's reset button if you missed it, and wait for:

```
READY m5stack-core-basic
```

At boot the panel is black with the banner `line native none fnv=00000000` in
the top 16 rows (y 0..16, the strip reserved for the camera).

Commands are case-sensitive. **Do not send a command while a `run` is in
progress** (the UART FIFO is 128 bytes and is not read until `END`).

| Send | Reply |
|---|---|
| `help` | `CMD help \| list \| scn <name> \| opt <name> <value> \| run <n 1..=1000>` |
| `list` | `SCN <name> <parameters>` per scenario, then `OPT <name> <values> default=<v> <description>` per switch |
| `scn <name>` | `OK scn=<name>`, or `ERR unknown scenario` |
| `opt <name> <value>` | `OK opt <name>=<value>`, or `ERR unknown option` / `ERR bad value for <name>` |
| `run <n>` | `n` lines `RUN scn=<s> platform=<v> renderer=<v> i=<k> us=<t> fnv=<8 hex>`, then `END n=<n>` |

Any other input answers `ERR unknown command`, `ERR bad arguments` or
`ERR run count must be 1..=1000`; the firmware never panics on bad input.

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
and nothing redraws it; the next `scn`/`run` is what replaces it. One scenario
produces:

```
OK scn=line
RUN scn=line platform=native renderer=none i=0 us=<t> fnv=<8 hex>
END n=1
```

After the run the strip is cleared and redrawn with the banner
`<scn> <platform> <renderer> fnv=<8 hex>` (for example
`line native none fnv=1a2b3c4d`). The `fnv` in the banner equals the one in the
`RUN` line: write it down per scenario, it is the frame checksum from the
real board and identifies which frame the camera saw. `us` is a timing, not
needed here. Leave the platform and renderer switches at their defaults
(`native`, `none`) for reference-comparable frames; `opt` is only needed for
the timing measurements in `hardware/MEASURING.md`.

Capture the screen (step below) before sending the next `scn`.

## Capture and compare

These steps run on the node that has `ssh` access to `tailvision-02` and a Rust
toolchain. Scratch files go to `$TMPDIR` (any directory works; do not commit
them). The camera method, resolution and calibration are recorded in
[`../CAMERA.md`](../CAMERA.md); if the commands below disagree with it, trust
`CAMERA.md`.

### 1. Render the references (once per checkout)

```sh
cd hardware/camera-check/render
cargo run --release --locked -- --out "$TMPDIR/refs"
```

This writes `boot.png`, `line.png`, `bar.png`, `pie.png` and the `k_*` frames
into the directory and prints `REF scn=<name> fnv=<8 hex> file=<path>` per
frame. For `line`, `bar` and `pie` the `fnv` must equal the one the board
printed in its `RUN` line (and shows in its banner); a mismatch means the
firmware and the renderer have diverged. See `render/README.md`.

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
cd hardware/camera-check/compare
cargo run --release --locked -- \
  --capture "$TMPDIR/still.jpg" --reference "$TMPDIR/refs/line.png" \
  --calibration <calibration-file> --ignore 0,0,320,16 \
  --save-warped "$TMPDIR/warped.png" --save-diff "$TMPDIR/diff.png"
```

- `--calibration <file>` holds the panel's four corners in capture pixels
  (a `corners = [x0, y0, ..., y3]` line); `CAMERA.md` ("Calibration") says
  where the current one is and how it was made. Without `--calibration` or
  `--corners`, the tool looks for the lit screen itself and prints the
  `corners = [...]` line it found, which you can save as a calibration file.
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
| `layout` | how well the lit and dark regions match the reference (needs `--layout-min`, 0.80) |
| `colour` | how many lit cells have the reference's colour within tolerance (needs `--colour-min`, 0.75) |
| `present=k/n` | `k` of the `n` reference regions (the chart areas) are visibly there |
| `verdict` | `PASS` if all scores are above their minimums, else `FAIL` |

What the verdicts mean:

- **`verdict=PASS`** (exit 0): the right layout, colours and charts are on the
  screen. It is a coarse check, not pixel-exact.
- **`screen=not-found verdict=FAIL`** (exit 1): with no corners given, no lit
  screen was found: the panel is dark, the board is off, or the camera does not
  see it. Look at the still itself first.
- **`present=0/n` with `screen=given`**: the corners are fixed, so a dark screen
  shows up as no region present instead of `not-found`. Same causes as above.
- **`verdict=FAIL` with the screen found and some regions present**: look at
  `diff.png`. Low `layout` means a wrong or missing chart (or the wrong
  scenario on the screen, or wrong corners); low `colour` with good layout means
  the colours are off (exposure, white balance, or the panel's colour order or
  inversion).
- Exit status 2 is a usage or file error (bad path, not a 320x240 reference),
  not a verdict.

The `fnv` in the board's banner and `RUN` line tells you which frame the
camera saw: it must equal the `REF` fnv for `line`, `bar` and `pie`. For `k_*`
a difference is expected (the renderer uses `GenericPlatform`), and those
frames draw nothing below the strip, so there is little to compare.

### 4. Loop over all scenarios

Per scenario: show it on the board (console from the board-side steps), capture
before the next `scn`, compare against that scenario's reference. Console:

```
scn line
run 1
```

then, on the node (the board's console must be closed or left idle while a
capture runs; the reference name equals the scenario name):

```sh
cd hardware/camera-check/compare
ssh root@tailvision-02 -- \
  'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 2>/dev/null' \
  > "$TMPDIR/line.jpg"
cargo run --release --locked -- --capture "$TMPDIR/line.jpg" \
  --reference "$TMPDIR/refs/line.png" --calibration <calibration-file> \
  --ignore 0,0,320,16 --save-diff "$TMPDIR/line-diff.png" | tail -n 1
```

Repeat with `bar` and `pie`. As a script, once the board shows the scenario:

```sh
for s in line bar pie; do
  printf 'scn %s\nrun 1\n' "$s" > /dev/ttyUSB0   # or type them in picocom
  sleep 2                                         # let the run finish and the banner draw
  ssh root@tailvision-02 -- \
    'cvi-still --output - --quality 85 --shutter 8000 --gain 1.0 --awbgains 2.43,1.71 2>/dev/null' \
    > "$TMPDIR/$s.jpg"
  (cd hardware/camera-check/compare && cargo run -q --release --locked -- \
    --capture "$TMPDIR/$s.jpg" --reference "$TMPDIR/refs/$s.png" \
    --calibration <calibration-file> --ignore 0,0,320,16 | tail -n 1)
done
```

(Set the tty once with `stty -F /dev/ttyUSB0 115200 raw` and keep no other
program holding it; run the loop from the repository root.) Take the scenario
names from `list`. The `k_*` scenarios and the boot frame (`boot.png`: black
panel with the banner) can be added to the loop the same way, but `k_*` only
confirm that the panel shows the strip and stays dark below it.
