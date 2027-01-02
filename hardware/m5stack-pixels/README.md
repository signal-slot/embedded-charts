# Pixel comparison for the M5Stack Core Basic firmware

The draw checksums of hardware/m5stack-core-basic cover the calls a chart
makes, not the bytes that go to the panel. This tool reads those bytes from a
trace of Espressif's QEMU, rebuilds the picture on the panel and compares it
with the same charts drawn on the host by chart-bench's `draw_scenario`, from
the same commit. Nothing is pinned: there are no stored pictures or checksums.

## What is compared

- For each standard chart (`line`, `bar`, `pie`), the pixels of its viewport,
  when the firmware reports it on the serial port and again at the end of the
  trace. The worst of these counts is printed.
- `background`: every other pixel below the label strip (black on the host). A
  pixel that was never written counts as different.
- Pixels written outside the 320x240 panel, pixels beyond the end of an address
  window, half pixels and SPI transfers with CS high. Each of them must be 0.
- The backlight pin (GPIO32) is high at the end of the trace.
- Before `std`, the boot script draws the largest line, bar and pie charts, so
  that `std` shows whether it clears each viewport.

The label strip (rows 0 to 15) is **not** compared: its text holds a time that
changes from run to run. The label's wording is therefore not checked either.

The decoder follows GPIO27 (data/command), GPIO14 (CS) and SPI2 transfers from
the data registers, and the panel commands for the address window, memory
access control (MADCTL), pixel format, inversion, sleep, display on and memory
write. The firmware turns colour inversion on and selects BGR order, as the
M5Stack Core Basic expects; with either setting different, the colours count as
inverted or swapped. DMA, other SPI modes, other pixel formats and unknown
panel commands are rejected.

## What is not compared

Signal timing, the clock rate, the pin routing of SCK and MOSI, the backlight
itself, the reset pin, the wiring and the real panel. A pass says what an emulated
ESP32 sent, not what a board shows. Drawing that a later clear overwrites is
not looked at.

## Check the firmware

```sh
bash hardware/m5stack-pixels/check.sh        # builds the firmware first
bash hardware/m5stack-pixels/check.sh <ELF>  # an already built one
```

`check.sh` builds this tool, runs hardware/m5stack-boot-check.sh with the trace
switched on (that script fetches QEMU and describes the other tools and its
environment variables), which sends `std` and stops, and runs `compare` on the
trace. It prints the differing pixels of `line`, `bar`, `pie` and `background`
and the five error counters.

| Exit code | Meaning |
|-----------|---------|
| 0 | the three charts are there and no pixel differs |
| 1 | a difference, a missing chart, an unreadable trace, or the firmware or this tool does not build or the firmware does not start |
| 2 | a tool is missing or the arguments are wrong |
| 129, 130, 143 | stopped by SIGHUP, SIGINT or SIGTERM; the boot is stopped too |

The trace goes below `TMPDIR` (without it, below the cargo target directory) and
is removed at the end, also after a failure or a signal. To keep it, name a file
(without `%`, which QEMU would not take literally):

```sh
PIXEL_TRACE="$PWD/m5.trace" bash hardware/m5stack-pixels/check.sh
```

A `CARGO_TARGET_DIR` or `CARGO_BUILD_TARGET_DIR` counts from where `check.sh`
is called, and each checkout gets its own subdirectory there, so that another
checkout cannot replace the tool during the boot.

## Use the tool alone

```sh
cd hardware/m5stack-pixels
cargo run --release --locked -- compare <trace>
cargo run --release --locked -- decode <trace> <out-dir>   # pictures as PPM
```

`compare` exits with 0 if all three charts are there and nothing differs, with
1 for a difference or a missing chart, and with 2 for wrong arguments or a
trace that cannot be read (cut, or not a trace of this kind). `decode` writes
`host.ppm`, one picture per reported chart (`01-line.ppm`, ...) and
`final.ppm`; grey is never written.

## Recording a trace

Run the firmware in QEMU as hardware/m5stack-boot-check.sh does (same flash and
eFuse images and the same options) and add:

```text
-trace memory_region_ops_write -D <trace>
```

Wait for `READY`, then send `std` and wait for `END`. Or send `scn line`,
`run 1`, `scn bar`, `run 1`, `scn pie`, `run 1`, waiting for the `END` of each.
After the last `END` wait about 2 s before stopping QEMU, so that the label is
complete. The trace of such a session is about 75 MB with the three charts.
`check.sh` does this with `std`, but draws the largest charts first, so its trace
is about 120 MB. Delete a trace after use.

The trace also holds the serial output (writes to the UART0 FIFO), which is how
it is split per chart: a `RUN scn=line|bar|pie` line, or a `RUN` line of
`std` with the name of a standard scenario, marks that chart as drawn. Other
`RUN` lines are ignored. A `run kind=...` with other parameters draws over a
viewport and shows up as a difference.

A trace is taken as cut if a line is unfinished, if the serial output does not
stop after `END` or `READY`, if it stops inside a memory write, or if a chart
area was drawn after the last `END`.

## Self-test

```sh
hardware/m5stack-pixels/check-selftest.sh
```

It needs cargo only. It runs `check.sh` with stand-ins for cargo and the boot
script (target directories, `PIXEL_TRACE`, signals). It also makes synthetic traces from the host picture
(`m5stack-pixels synth`) and checks the results for an equal picture, one
changed pixel, a missing chart, cut traces, a pixel outside the panel, the
largest address window, an unknown file and wrong arguments. The synthetic traces do not show that the
decoder understands QEMU or the firmware; only a real trace does.
