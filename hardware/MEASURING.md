# Measuring the optimizations on the boards

Protocol for the person who runs the measurement firmware on the
FRDM-MCXA153 and the M5Stack Core Basic. The goal is the ROADMAP v0.5.0 step
"validate the platform and display-specific optimizations by measurement;
remove the ones that show no benefit".

**This file contains no measurements.** Every table below is empty. Nothing in
it is on-board data; fill the tables in from your own runs.

One flash per board serves all runs: the USB/IP link moves about 21 KiB in
208 s, so never reflash to change a scenario or a switch. Send commands instead.

## 1. Setup

Both boards sit behind USB/IP adapters. Attach, then flash once.

| Board | Adapter | Attach |
|---|---|---|
| FRDM-MCXA153 | `frdm-mcxa153-console` | `sudo usbip attach -r frdm-mcxa153-console -b 1-1` |
| M5Stack Core Basic | `m5stack-core-basic-console` | `sudo usbip attach -r m5stack-core-basic-console -b 1-1` |

**FRDM-MCXA153** (RTT over the on-board MCU-Link, `probe-rs`):

```sh
cd hardware/frdm-mcxa153
cargo build --release --locked          # thumbv8m.main-none-eabi (set in .cargo/config.toml)
cargo run --release                     # flashes once and attaches RTT
```

Commands go to RTT **down channel 0**. Use an RTT terminal that can write to
it (`probe-rs attach --chip MCXA153 <elf>` or `probe-rs run`'s terminal), and
end each line with `\n`. Wait for the line `READY frdm-mcxa153`. At boot the
firmware also prints a banner and runs the three chart scenarios once (RUN
lines with `i=0`); these are not part of the protocol.

**M5Stack Core Basic** (UART0 over the USB serial port, 115200 8N1):

```sh
cd hardware/m5stack-core-basic
. ~/export-esp.sh
cargo run --release                     # espflash, once
```

Then open the serial port with any terminal that sends `\n` line ends
(`\r\n` is accepted), for example `picocom -b 115200 /dev/ttyUSB0`. Wait for
`READY board=m5stack-core-basic backend=floating-point`. **Do not send a command while a `run` is in
progress**: the UART FIFO is 128 bytes and is not read until `END`.

> **Core Basic and chart-bench:** besides the commands of this file, the
> Core Basic firmware still accepts the chart-bench commands described in
> [README.md](README.md#m5stack-core-basic-commands-on-the-serial-port)
> (`std`, `run kind=<line|bar|pie> ...`). `help` also prints chart-bench's
> `INFO` lines and `list` also prints its `SCENARIO` lines. Use them only for
> the chart baselines of that protocol; the tables below use `scn`/`opt`/`run <n>`.
> The FRDM firmware accepts the same chart-bench commands. Both firmwares are
> merged on the tip and this file was matched to their sources
> (`hardware/frdm-mcxa153/src/main.rs`, `hardware/m5stack-core-basic/src/main.rs`
> and `switches.rs`). The M5 firmware has not been built here (no esp
> toolchain). If a firmware changes, rerun `list` and use what it prints.
>
> **FRDM image size:** 27288 bytes text+data at link time (from the build
> report of the firmware item; link-time size, not a flash measurement).

Common commands (both boards): `help`, `list`, `scn <name>`,
`opt <name> <value>`, `run <n>` with n in 1..=1000. Bad input answers `ERR ...`.
`run <n>` prints one `RUN ...` line per run, then `END n=<n>`.

## 2. What is compared with what

The switches act on the **kernel scenarios** (`k_*`) only. The chart scenarios
(`line`, `bar`, `pie`) are baselines: no chart calls the platform module or
`render/optimized.rs`, so removal decisions use kernel numbers, never chart numbers.

Scenarios on the FRDM (128x64 `BinaryColor`): `line` (32 points), `bar`
(6 bars, `Fixed(12)`), `pie` (5 slices, radius 28), `k_sqrt`, `k_sin`, `k_cos`
(256 inputs each), `k_line` (16 segments), `k_rect` (8 rects).

Scenarios on the M5 (320x240 `Rgb565`): `line` (48 points), `bar` (6 bars,
`Fixed(12)`), `pie` (5 slices, radius 50), `k_sqrt`, `k_sin`, `k_cos`
(2048 inputs each), `k_line` (64 lines), `k_rect` (32 rects). The M5 charts
differ in size from the FRDM ones: do not compare absolute numbers across boards,
compare the gain of each switch.

### FRDM-MCXA153 switches (`opt <name> <value>`, values `off` | `on`, default `off`)

| Switch | Scenario | `on` | `off` (reference) | What is checked |
|---|---|---|---|---|
| `sqrt` | `k_sqrt` | `get_platform().fast_sqrt` | `Math::sqrt` (micromath) | cycles; fnv differs legitimately (hashes result bits) |
| `sin` | `k_sin` | `get_platform().fast_sin` | `Math::sin` (micromath) | cycles; fnv differs legitimately; accuracy, see below |
| `cos` | `k_cos` | `get_platform().fast_cos` | `Math::cos` (micromath) | cycles; fnv differs legitimately; accuracy, see below |
| `line` | `k_line` | `draw_line_optimized` | embedded-graphics `Line` | cycles; fnv/`lit` against `off` |
| `rect` | `k_rect` | `fill_rect_optimized` | embedded-graphics `Rectangle` fill | cycles; fnv/`lit` against `off` |

There is no renderer switch on the FRDM firmware, so `OLEDRenderer` and
friends are measured only on the M5 (`renderer=tft`).

### M5Stack Core Basic switches

| Switch | Values (default first) | Applies to | Compared against | What is checked |
|---|---|---|---|---|
| `opt platform` | `native` (default) \| `generic` \| `math` | `k_sqrt`, `k_sin`, `k_cos`, and `k_line`/`k_rect` when `renderer=none` | `native` = `ESP32Platform`; `generic` = `GenericPlatform`; `math` = `Math` (micromath) for the scalar kernels, embedded-graphics primitive for `k_line`/`k_rect` | `us`; fnv (see below) |
| `opt renderer` | `none` (default) \| `tft` | `k_line`, `k_rect` | `tft` = `TFTRenderer` over embedded-graphics; `none` = platform/math path | `us`; fnv against `none` |

In RUN lines `platform=-` / `renderer=-` means the switch did not apply.

### What must match (host-derived findings, not board data)

A host accuracy check of the kernels found:

- `fill_rect` and `draw_line` on `GenericPlatform` and `CortexM4Platform` must
  match the reference **fnv exactly**.
- The other kernels can differ by up to **1 px** from the reference. Check
  them against a pixel-set reference, not fnv. On the board: compare the
  `lit` count (FRDM) and treat a difference of more than 1 px per primitive
  as a failure. A different fnv alone is a finding to note, not yet a failure.
- `CortexM0Platform`'s `sin`/`cos` are off by up to **0.75** (a factor-of-4
  bug). Scalar kernels hash result bits, so fnv cannot show this: if the
  platform is CortexM0, report it as a correctness failure from the host check.
- The OLED/TFT/EPaper renderers just call embedded-graphics outside batch
  mode and **lose pixels in batch mode**. `renderer=tft` outside batch must
  match `renderer=none` in fnv; the M5 firmware does not use `begin_batch`.

**Which platform the FRDM build selects.** In `src/platform/mod.rs`,
`get_platform()` returns `arm::CortexM4Platform` only under
`#[cfg(all(target_arch = "arm", target_feature = "dsp"))]` and
`arm::CortexM0Platform` under
`#[cfg(all(target_arch = "arm", not(target_feature = "dsp")))]`.
`rustc --print cfg --target thumbv8m.main-none-eabi` prints only
`target_arch="arm"` (no `dsp`), and `.cargo/config.toml` adds no
`target-feature`. So on the FRDM-MCXA153 build every `on` run (`sqrt`, `sin`,
`cos`, `line`, `rect`) uses **`CortexM0Platform`**, not a Cortex-M33/M4
implementation. This is a fact of the library, not a firmware fault.

`CortexM0Platform`'s `fast_sin`/`fast_cos` are off by up to **0.75**. So every
FRDM run that depends on sin/cos with `on` (`k_sin`, `k_cos`, and `pie`
if it uses the platform sin/cos) can draw different pixels from `off`. Judge
these runs for correctness, not only by cycles:

- Compare the result against the `off` baseline (`Math::sin`/`Math::cos`,
  micromath) or the host generic reference, and apply the correctness rule in
  section 5 before looking at cycles.
- Do not treat an fnv mismatch on these runs as a firmware fault. The firmware
  hashes what the library returned. A mismatch is the library's wrong output.
- A speed gain on `k_sin`/`k_cos` with `on` does not count for the
  optimization while the output is wrong.

**Core Basic platform comparison.** On the M5 (Xtensa), `get_platform()` picks
`esp32::ESP32Platform` under `#[cfg(target_arch = "xtensa")]`. Its `fast_sqrt`
in `src/platform/esp32.rs` is a Newton-Raphson iteration (3 steps from
`y = x`), not the ESP32 FPU sqrt (the former FPU branch was dead code).
`GenericPlatform::fast_sqrt` is an inverse-square-root approximation. So the
`opt platform native` vs `generic` comparison on `k_sqrt` measures
`ESP32Platform` (Newton) against `GenericPlatform`. A cycles/us win or loss
there says nothing about the hardware sqrt. Record it as such and do not use it
to keep or remove a hardware-sqrt optimization.

## 3. Command sequences

Run counts: use `run 25` for every kernel measurement (the first run `i=0`
is warm-up and is dropped, leaving N=24 >= 20) and `run 5` for the chart
baselines. Copy-paste each block, one line at a time, waiting for `END`
before the next `run`. Save the full terminal log.

### FRDM-MCXA153

```
help
list
scn k_sqrt
opt sqrt off
run 25
opt sqrt on
run 25
scn k_sin
opt sin off
run 25
opt sin on
run 25
scn k_cos
opt cos off
run 25
opt cos on
run 25
scn k_line
opt line off
run 25
opt line on
run 25
scn k_rect
opt rect off
run 25
opt rect on
run 25
scn line
run 5
scn bar
run 5
scn pie
run 5
```

RUN line: `RUN scn=<s> sqrt=<off|on> sin=<off|on> cos=<off|on> line=<off|on> rect=<off|on> i=<k> cycles=<n> stack=<bytes> fnv=<8 hex> lit=<pixels>`,
then `END n=<n>`. For `k_sqrt`, `k_sin`, `k_cos`, fnv hashes the result bits.
`cycles` is core clock cycles; the core clock was not measured, so report cycles.

### M5Stack Core Basic

```
help
list
scn k_sqrt
opt platform native
run 25
opt platform generic
run 25
opt platform math
run 25
scn k_sin
opt platform native
run 25
opt platform generic
run 25
opt platform math
run 25
scn k_cos
opt platform native
run 25
opt platform generic
run 25
opt platform math
run 25
scn k_line
opt renderer none
opt platform native
run 25
opt platform generic
run 25
opt platform math
run 25
opt renderer tft
run 25
scn k_rect
opt renderer none
opt platform native
run 25
opt platform generic
run 25
opt platform math
run 25
opt renderer tft
run 25
scn line
run 5
scn bar
run 5
scn pie
run 5
```

RUN line: `RUN scn=<s> platform=<v> renderer=<v> i=<k> us=<t> fnv=<8 hex>`, then
`END n=<n>`. For `line`, `bar`, `pie`, `fnv` is chart-bench's draw-call
checksum (equal to the `draw=` of `run kind=<k>` and to the host reference),
not a pixel hash; for `k_*` it is the pixel / result-bit hash. The M5 prints no stack or `lit` field. After every run the
firmware draws the label `<scn> <platform> <renderer> fnv=<8 hex>` in the top
16 rows of the panel.

**Camera (tailvision-02, once the Core Basic is plugged in).** After the last
`run` of each block, take one frame of the panel and read the label. It must
equal the scenario, `platform`, `renderer` and `fnv` of the last RUN line.
Record the result in the "camera label confirmed" column.

An `ERR ...` line is a result too: record it and do not retry blindly.

## 4. Tables to fill in

Per row: N is the number of runs kept (after dropping `i=0`). Take median and
min over those runs. Leave nothing prefilled.

### FRDM-MCXA153 (cycles)

| Board | Scenario | Switch | Value | N | Median cycles | Min cycles | Stack | fnv | lit |
|---|---|---|---|---|---|---|---|---|---|
| FRDM-MCXA153 | k_sqrt | sqrt | off | | | | | | |
| FRDM-MCXA153 | k_sqrt | sqrt | on | | | | | | |
| FRDM-MCXA153 | k_sin | sin | off | | | | | | |
| FRDM-MCXA153 | k_sin | sin | on | | | | | | |
| FRDM-MCXA153 | k_cos | cos | off | | | | | | |
| FRDM-MCXA153 | k_cos | cos | on | | | | | | |
| FRDM-MCXA153 | k_line | line | off | | | | | | |
| FRDM-MCXA153 | k_line | line | on | | | | | | |
| FRDM-MCXA153 | k_rect | rect | off | | | | | | |
| FRDM-MCXA153 | k_rect | rect | on | | | | | | |
| FRDM-MCXA153 | line | - | - | | | | | | |
| FRDM-MCXA153 | bar | - | - | | | | | | |
| FRDM-MCXA153 | pie | - | - | | | | | | |

### M5Stack Core Basic (us)

| Board | Scenario | Switch | Value | N | Median us | Min us | fnv | Camera label confirmed |
|---|---|---|---|---|---|---|---|---|
| M5Stack Core Basic | k_sqrt | platform | native | | | | | |
| M5Stack Core Basic | k_sqrt | platform | generic | | | | | |
| M5Stack Core Basic | k_sqrt | platform | math | | | | | |
| M5Stack Core Basic | k_sin | platform | native | | | | | |
| M5Stack Core Basic | k_sin | platform | generic | | | | | |
| M5Stack Core Basic | k_sin | platform | math | | | | | |
| M5Stack Core Basic | k_cos | platform | native | | | | | |
| M5Stack Core Basic | k_cos | platform | generic | | | | | |
| M5Stack Core Basic | k_cos | platform | math | | | | | |
| M5Stack Core Basic | k_line | platform (renderer none) | native | | | | | |
| M5Stack Core Basic | k_line | platform (renderer none) | generic | | | | | |
| M5Stack Core Basic | k_line | platform (renderer none) | math | | | | | |
| M5Stack Core Basic | k_line | renderer | tft | | | | | |
| M5Stack Core Basic | k_rect | platform (renderer none) | native | | | | | |
| M5Stack Core Basic | k_rect | platform (renderer none) | generic | | | | | |
| M5Stack Core Basic | k_rect | platform (renderer none) | math | | | | | |
| M5Stack Core Basic | k_rect | renderer | tft | | | | | |
| M5Stack Core Basic | line | - | - | | | | | |
| M5Stack Core Basic | bar | - | - | | | | | |
| M5Stack Core Basic | pie | - | - | | | | | |

## 5. Rule for removing an optimization

Judge each optimization on kernel scenarios only.

1. **Correctness first.** Remove it (or fix it before it is kept) if it is
   not correct:
   - `k_line`/`k_rect`: fnv differs from the reference (`off` on the FRDM,
     `platform=math` / `renderer=none` on the M5) by more than the host-derived
     tolerance above (exact fnv for Generic and CortexM4 `fill_rect` and
     `draw_line`; up to 1 px otherwise, checked against a pixel-set
     reference);
   - `k_sin`/`k_cos`: the platform in use is `CortexM0Platform` (error up to 0.75);
   - `renderer=tft` outside batch mode differs from `renderer=none` in fnv.
   The renderer batch paths (they lose pixels in batch mode) fail on this
   alone, without timing.
2. **Then speed.** Remove it if its median gain is under **5%** of the
   reference median (cycles on the FRDM, us on the M5), computed from N >= 20
   kept runs per side, or if the gain is not larger than the run-to-run spread
   (max minus min of the kept runs on either side).
   Gain = (reference median - optimized median) / reference median.
3. **Both boards.** Where an optimization applies on both boards, it is
   removed only if it fails on both. If it passes on one board and fails on
   the other, keep it for the board where it pays, and note the board in the
   decision. A correctness failure on either board is enough to remove or fix it.
4. **Known wrong output is not kept for speed alone.** An optimization with
   known wrong output (for example `CortexM0Platform` sin/cos) is fixed or
   removed even when it is faster.
5. A result with an `ERR` line or fewer than 20 kept runs is not a result: rerun.

Record the decision per optimization (keep / remove / fix) with the two tables
as the evidence.
