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

Placeholder: the render, capture (tailvision-02, see `hardware/CAMERA.md`) and
compare commands are added by a later change.
