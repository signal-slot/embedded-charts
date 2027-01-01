# qemu-frdm-shield-pixels

Does the display driver of the FRDM-MCXA153 firmware
([`../frdm-mcxa153/src/shield/`](../frdm-mcxa153/src/shield/)) send the right
pixels? This check builds the firmware with its `shield` feature, runs it on an
emulated Cortex-M33 (QEMU `mps2-an505`, FPU and DSP off), records what the
driver writes to the SPI and GPIO registers, rebuilds the picture on the
320x240 panel and compares it with the host picture of the same commit.

**A pass is not an on-board result.** It says what the driver sends, not what a
panel shows.

## Run

```sh
./check.sh            # build, emulate, compare
./check-selftest.sh   # show that check.sh fails when it should
```

Needs `qemu-system-arm` 6.0 or later, Python 3.11 or later and the Rust target
`thumbv8m.main-none-eabi` (`rustup target add thumbv8m.main-none-eabi`).

| Exit status | Meaning |
|---|---|
| 0 | no differing pixel in boot, line, bar and pie |
| 1 | a differing pixel; a fault in what the driver sends; `ERR`, `PANIC` or `HARDFAULT`; a timeout; too much output; a build or QEMU failure |
| 2 | a tool is missing, QEMU is older than 6.0, or wrong usage |
| 129, 130, 143 | stopped by `SIGHUP`, `SIGINT` (Ctrl-C) or `SIGTERM` |

- `QEMU=<program>` replaces `qemu-system-arm`.
- `QEMU_TIMEOUT=<seconds>` limits the emulator run (default 60). It must be a
  whole number above 0. Each file the emulator writes is limited to 32 MiB (a
  good trace is about 7 MB).
- If `CARGO_TARGET_DIR` is set, each checkout builds in its own subdirectory of
  it.
- `CARGO_PROFILE_*` variables are not used, and the rustflags are only those of
  [`.cargo/config.toml`](.cargo/config.toml). A `[profile.release]` in a parent
  or user Cargo configuration still applies.
- Temporary files go below `TMPDIR`, or below the target directory without it.

## What is compared

The firmware gets `scn <name>` and `run 1` for `line`, `bar` and `pie`. The
panel after the start and after each run must equal `boot.png`, `line.png`,
`bar.png` and `pie.png` of `camera-ref --screen frdm-mcxa153`
([`../camera-check/render`](../camera-check/render)), label strip included.
`camera-ref` is built and run each time, so no picture or checksum is stored,
and an intended change to the drawing needs no update here.

[`panel.py`](panel.py) also fails on:

- a pixel or an address window outside the panel, more pixels than the window
  holds, or half a pixel;
- a panel command that the driver does not use today, or a wrong number of
  parameters;
- a pixel format other than 16 bits per pixel;
- a byte sent with chip select high, to a full transmit FIFO or with the SPI
  unit not set up for 8-bit frames, MSB first;
- chip select or D/CX changing while a byte is still being sent;
- a display that is not switched on, or was not all black when it was.

The model's display memory starts as noise, so a pixel that is never written
counts as different.

## What is replaced, and therefore not tested

The firmware's source is compiled as it is, with these replacements:

- **Register access.** [`build.rs`](build.rs) copies the firmware source to the
  build's output directory and replaces the bodies of `wr` and `rd` in the copy
  of `shield/mcu.rs` with calls to a
  [recorder](rtt-target/src/recorder.rs). The firmware itself is not changed.
  The build stops with a message if one of the two texts is not there exactly
  once, or if `mcu.rs` has other `unsafe` code.
- **The chip behind the registers.** Clocks and resets are ready at once; the
  transmit FIFO and the shifter drain as they are polled.
- **The panel.** `panel.py` is a model of the ST7789V's 240x320 memory,
  written for this check. It takes `MADCTL` `A0`, the landscape setting of
  Waveshare's demo, as upright.
- **`rtt-target`**, by [`rtt-target/`](rtt-target/src/lib.rs): output over
  semihosting, input from a fixed command list.
- **[`memory.x`](memory.x)**: the MCXA153's sizes at the AN505's addresses, and
  extra memory for the recorder.

So these are **not** tested: the pin routing, clocks, resets and the backlight;
SPI mode, speed and timing, and the length of the driver's delays; the values of
the panel tuning (porch, power, gamma); the wiring; a real panel, including its
colour order, inversion and which edge is up; real RTT; and flashing.

The layout ([`../frdm-shield`](../frdm-shield)) and the charts are the same code
on both sides, so a fault in them changes both pictures and is not seen here.

## The copied settings

`Cargo.toml`, `Cargo.lock`, `.cargo/config.toml` and the last part of `build.rs`
follow [`../frdm-mcxa153`](../frdm-mcxa153). Nothing compares them; a drift can
change the code the compiler makes, not which source is tested. After a version
bump of embedded-charts, run `cargo build --release` here once to update
`Cargo.lock`.

## Self-test

`check-selftest.sh` plants faults in the driver in scratch copies, for example a
chart moved by 1 pixel, swapped colour bytes, a wrong `MADCTL`, inversion on and
a label strip that is not cleared, and expects `check.sh` to fail with the right
message for each. It also covers a changed register access, a missing or old
QEMU, a hanging or endless emulator, a cut trace, the caller's Cargo settings
and signals. It changes nothing in the repository.
