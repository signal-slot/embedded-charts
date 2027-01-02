# Measuring the optimizations on the boards

Protocol for the person who runs the measurement firmware on the
FRDM-MCXA153 and the M5Stack Core Basic. The goal is the ROADMAP v0.5.0 step
"validate the platform and display-specific optimizations by measurement;
remove the ones that show no benefit".

**This file contains no measurements.** Every table below is empty. Nothing in
it is on-board data; fill the tables in from your own runs.

One flash per board serves all runs: the USB/IP link moves about 21 KiB in
208 s, so never reflash to change a scenario or a switch. Send commands instead.
At that rate the FRDM image of section 1 takes about 232 s (an estimate from its
size, not measured).

## 1. Setup

Both boards sit behind USB/IP adapters. Attach, then flash once. A command
block in this file that changes directory starts in the repository root; go
back there afterwards, because the `hardware/...` commands expect it.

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

Link-time size of the release image (`cargo build --release --locked`, then
`size`): text 23980, data 0, bss 2256 bytes (commit 4cb9c04b, stable rustc
1.101.0; text+data 23980 bytes, 4692 bytes under the 28672-byte limit). This is
a link-time figure, not an on-board measurement, and it moves with the compiler
version. **Build with stable Rust**: 1.88.0 makes a much larger image (text
45536 at the same commit), over the limit. `scripts/hardware_check.sh` fails a
default FRDM image over the limit (rustc 1.100 or newer).

Commands go to RTT **down channel 0**. Use an RTT terminal that can write to
it (`probe-rs attach --chip MCXA153 <elf>` or `probe-rs run`'s terminal), and
end each line with `\n`. At boot the firmware prints a clock line, then the
banner `READY board=frdm-mcxa153 backend=<backend>` and then `READY
frdm-mcxa153`; wait for the second. No scenario runs before `READY`, so every
`RUN` line comes from a command.

**M5Stack Core Basic** (UART0 over the USB serial port, 115200 8N1):

Before flashing, check the chip revision (`<tty>` is the board's serial port).
The image requires **ESP32 v3.0** or later. For an older chip, see
[m5stack-core-basic/README.md](m5stack-core-basic/README.md#chip-revision), and
do not add `--force`.

```sh
espflash board-info --port <tty>
```

Then build and flash:

```sh
cd hardware/m5stack-core-basic
. ~/export-esp.sh
cargo run --release --locked -- --port <tty>   # espflash, once
```

**After flashing, wait for the `READY` line before sending any command.** It
shows in the monitor that `cargo run` stays in; close the monitor (Ctrl+C) to
free the port. `READY` is printed once per boot, so a terminal opened later may
not show it: a running firmware still answers `list`.

If `READY` does not come and the last line is `boot: Loaded app from partition
at offset 0x10000`, with no `PANIC`, the firmware did not reach `main`. The
known cause is an older `Cargo.lock` (esp-hal 1.2.3 with xtensa-lx-rt 0.23.0)
built with the esp 1.100 toolchain. The committed lockfile has since been
updated (esp-hal 1.3.0, xtensa-lx-rt 0.24.0), so no crate update is needed:
use a checkout that has it, and build with `--locked`. With that lockfile, no
cause for a missing `READY` is known: keep the serial output. **This finding
comes from an emulator (Espressif's QEMU) and was not confirmed on a board.**

With every M5 measurement, record the lockfile state and the toolchain version.
From `hardware/m5stack-core-basic`, these print the commit, any local change to
the lockfile (no output means none), the two crate versions and the compiler:

```sh
git log -1 --format=%h
git status --short Cargo.lock
grep -A1 -E '^name = "(esp-hal|xtensa-lx-rt)"$' Cargo.lock
rustc +esp --version
```

Then open the serial port with any terminal that sends `\n` line ends
(`\r\n` is accepted), for example
`picocom --omap crlf -b 115200 /dev/ttyUSB0`. Without `--omap crlf` picocom
sends a bare `\r` on Enter, which the firmware drops, so no command runs. Wait for
`READY board=m5stack-core-basic backend=<backend>` (`<backend>` is the math
backend built in, `floating-point` by default; it is a build-time choice). **Do not send a command while a `run` is in
progress**: the UART FIFO is 128 bytes and is not read until `END`.

> **Both protocols.** Both firmwares also speak chart-bench's protocol
> (`list`, `std [reps=<n>]`, `run kind=<line|bar|pie> [n=<n>] [radius=<r>]
> [reps=<n>]`, `help`; one `RUN board=...` line per run, with `draw=`, then
> `END`; see [chart-bench/README.md](chart-bench/README.md)). The commands in
> this file are the switch protocol described below. On the M5 it lives in
> `hardware/m5stack-core-basic/src/switches.rs`, on the FRDM in
> `hardware/frdm-mcxa153/src/main.rs`; `help` and `list` print the lines of
> both. If a firmware changes, rerun `list` and use what it prints.
>
> **Which `END`.** `scn` and `opt` answer with `OK ...` and then a bare `END`;
> `run <n>` ends with `END n=<n>` (n = runs that printed a line). Every
> non-empty command ends with a line starting with `END`, so wait for that,
> not for a bare `END`. `hardware/run.sh` does so (it accepts `END` and
> `END n=<n>`), so it can send every command here, `run <n>` included. Each
> call of the script restarts the firmware, so give `scn`, `opt` and their
> `run` in one call, separated by `;`, for example
> `hardware/run.sh frdm-mcxa153 'scn k_sqrt; opt sqrt off; run 25'`.
>
> **Checksums.** `fnv=` in the `RUN scn=...` lines is described below. The
> `fnv=` printed by `hardware/camera-check/render` (`REF scn=... fnv=`) is a
> different hash and is not comparable with any board value. To check a board
> log against the host, use chart-bench's `draw=` (and, on the FRDM, `fnv=`
> and `lit=`) with `hardware/run.sh check <board> <log>`, which compares it
> with `cargo run -q --manifest-path hardware/chart-bench/Cargo.toml
> --example reference -- <board>`. For the `RUN scn=...` lines of this
> protocol, see "Checking the log against the host" in section 3.

Common commands (both boards): `help`, `list`, `scn <name>`,
`opt <name> <value>`, `run <n>` with n in 1..=1000 (a bare number; `run kind=...`
is chart-bench's). Bad input answers `ERR <reason>` and `END`. `run <n>`
prints one `RUN scn=...` line per run, then `END n=<n>`.

A draw can fail only in the chart scenarios. On the FRDM the block then stops
at the failed run with `ERR draw failed` and a bare `END`, without `n=`. On the
M5 the failed run prints `ERR draw failed i=<k>` instead of its `RUN` line, the
later runs go on, and `END n=<n>` counts the `RUN` lines printed (it can be
`END n=0`).

## 2. What is compared with what

The switches act on the **kernel scenarios** (`k_*`) only. The chart scenarios
(`line`, `bar`, `pie`) are baselines: no chart calls the platform module or
`render/optimized.rs`, so removal decisions use kernel numbers, never chart numbers.

Scenarios on the FRDM (128x64 `BinaryColor`): `line` (32 points), `bar`
(6 bars, `Fixed(12)`), `pie` (5 slices, radius 28), `k_sqrt`, `k_sin`, `k_cos`
(256 inputs each), `k_line` (16 segments), `k_rect` (8 rects).

Scenarios on the M5 (320x240 `Rgb565`): `line` (48 points), `bar` (6 bars,
`Fixed(16)`), `pie` (5 slices, radius 50), `k_sqrt`, `k_sin`, `k_cos`
(2048 inputs each), `k_line` (64 lines), `k_rect` (32 rects). The M5 charts
differ in size from the FRDM ones: do not compare absolute numbers across boards,
compare the gain of each switch.

The timer includes the result hashing of the scalar kernels on both boards, and
also the pixel hashing of `k_line`/`k_rect` on the M5 (the FRDM hashes its frame
after timing). This work is in both the reference and the optimized time, so it
lowers the gain that section 5 compares with 5%.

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
| `opt renderer` | `none` (default) \| `tft` | `k_line`, `k_rect` | `tft` = `TFTRenderer` over embedded-graphics; `none` = platform/math path | `us` and fnv against `renderer=none` at `platform=math` (`opt platform` does not act on `tft`) |

In RUN lines `platform=-` / `renderer=-` means the switch did not apply.

**A matching checksum does not show that a switch took effect.** For `k_line`
and `k_rect` the host expects the same `fnv` (and, on the FRDM, `lit`) from
every variant: `off` and `on` on the FRDM; `native`, `generic`, `math` and
`renderer=tft` on the M5. A match therefore says that the output is the expected
one, not which code drew it. The `line=`, `rect=`, `platform=` and `renderer=`
fields of the `RUN` line only repeat the settings. Check that the `OK opt` reply
and these fields show what you meant to measure.

### What must match (host-derived findings, not board data)

A host accuracy check of the kernels found:

- `fill_rect` and `draw_line` on `GenericPlatform` and `CortexM4Platform` must
  match the reference **fnv exactly**.
- The other kernels can differ by up to **1 px** from the reference. Check
  them against a pixel-set reference, not fnv. On the board: compare the
  `lit` count (FRDM) and treat a difference of more than 1 px per primitive
  as a failure. A different fnv alone is a finding to note, not yet a failure.
  A log cannot show the difference per primitive: the FRDM prints one `lit`
  total for the whole frame (equal totals do not prove equal pixels), and the
  M5 prints only the fnv. This check needs the pixels themselves.
- `CortexM0Platform`'s `sin`/`cos` were off by up to 0.75 (a factor-of-4
  bug). **Fixed** (Bhaskara numerator 16; error now about 0.002, host-tested).
  Scalar kernels hash result bits, so fnv cannot show such a bug; the host
  tests cover it.
- The OLED/TFT/EPaper renderers **lost pixels in batch mode**. **Fixed**: batch
  mode now draws straight through, as outside batch (host-tested).
  `renderer=tft` must match `renderer=none` in fnv; the M5 firmware does not
  use `begin_batch`.

**Which platform the FRDM build selects.** Fixed. Before, `get_platform()`
picked `CortexM4Platform` only under `target_feature = "dsp"`, which rustc never
sets for these targets, so the FRDM-MCXA153 build ran `CortexM0Platform`. Now
`src/platform/mod.rs` picks `arm::CortexM4Platform` under
`#[cfg(all(target_arch = "arm", target_has_atomic = "32"))]` (thumbv7m,
thumbv7em, thumbv8m.base/main) and `arm::CortexM0Platform` only on thumbv6m.
So on the FRDM-MCXA153 build every `on` run (`sqrt`, `sin`, `cos`, `line`,
`rect`) uses **`CortexM4Platform`**. `CortexM4Platform::fast_sqrt` delegates to
the M0 kernel.

With the M0 sin/cos fix (above), `k_sin`/`k_cos` with `on` should now give the
correct result. Still judge these runs for correctness, not only by cycles:

- The fnv values of `on` and `off` differ legitimately, so comparing them shows
  nothing. `hardware/kernel-reference` (section 3) tells whether the board
  computed what the host computed, which is no proof of accuracy. For accuracy,
  run the host tests `cargo test --lib kernel_tests` in the repository root.
  Apply the correctness rule in section 5 before looking at cycles.
- Do not treat an fnv that differs between `on` and `off` as a firmware fault.
  A `DIFF` of the reference check is a finding to investigate.
- A speed gain on `k_sin`/`k_cos` with `on` does not count for the
  optimization while the output is wrong.

**Core Basic platform comparison.** On the M5 (Xtensa), `get_platform()` picks
`esp32::ESP32Platform` under `#[cfg(target_arch = "xtensa")]`. Its `fast_sqrt`
in `src/platform/esp32.rs` is a Newton-Raphson iteration (3 steps from a
bit-trick estimate; the former `y = x` start was fixed, as were its `fast_sin`
and line kernels), not the ESP32 FPU sqrt (the former FPU branch was dead code).
`GenericPlatform::fast_sqrt` is an inverse-square-root approximation. So the
`opt platform native` vs `generic` comparison on `k_sqrt` measures
`ESP32Platform` (Newton) against `GenericPlatform`. A cycles/us win or loss
there says nothing about the hardware sqrt. Record it as such and do not use it
to keep or remove a hardware-sqrt optimization.

## 3. Command sequences

Run counts: use `run 25` for every kernel measurement (the first run `i=0`
is warm-up and is dropped, leaving N=24 >= 20) and `run 5` for the chart
baselines. Copy-paste each block, one line at a time, waiting for `END`
before the next line: each board buffers 128 bytes of input, and input beyond
that can be lost without any `ERR`. Save the full terminal log. A log made by
`hardware/run.sh` has both of the FRDM's `READY` lines, so it names the math
backend; set `RUN_RAWLOG=<file>` to keep the raw output as well.

The `std` line near the top of each block draws the standard charts and prints
one `RUN board=...` line for each. `hardware/run.sh check` compares these lines,
and no `RUN scn=...` line, with the host, so run it on every saved log, from the
repository root:

```sh
hardware/run.sh check frdm-mcxa153 frdm.log
hardware/run.sh check m5stack-core-basic m5.log
```

It exits 1 on a log without these lines, and on a run that stopped or was cut
off. `measure-tables.sh` (section 5) compares no checksum with the host. The
`RUN scn=...` lines have their own check, see "Checking the log against the
host" below.

Keep the whole terminal log, with the commands and the replies; do not cut out
the `RUN` lines. `hardware/run.sh` writes the replies to stdout and echoes the
commands (`> run 25`) to stderr, so keep stderr too, for example with
`2>> frdm-session.txt`.

### FRDM-MCXA153

```
help
list
std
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
then `END n=<n>`. For `k_sqrt`, `k_sin`, `k_cos`, fnv hashes the result bits;
for every other scenario it is FNV-1a over the 1024 bytes of the 128x64 frame
(the same `fnv=` and `lit=` chart-bench prints for the standard scenarios).
`cycles` is core clock cycles; the core clock was not measured, so report cycles.

### M5Stack Core Basic

```
help
list
std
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
`END n=<n>`. For `line`, `bar` and `pie`, `fnv` is chart-bench's draw-stream
checksum of the chart's `DrawTarget` calls (the `draw=` of `run kind=<k>`); for
the kernels it hashes result bits or pixels. The M5 prints no stack or `lit` field. After every run the
firmware draws the label `<scn> <platform> <renderer> fnv=<8 hex>` in the top
16 rows of the panel.

**Panel label (Core Basic).** After the last `run` of each block (one
`run <n>`), read the label on the panel yourself. It must equal the scenario,
`platform`, `renderer` and `fnv` of the last RUN line. Record the result in the
"Label read on the panel" column. The camera (tailvision-02) cannot do this: it
shows the label as a line of text that cannot be read (see
[CAMERA.md](CAMERA.md), "Resolution and format").

An `ERR ...` line is a result too: record it and do not retry blindly.
`PANIC` (on the FRDM also `HARDFAULT pc=...`) is followed by no `END`: the
firmware has stopped. `hardware/run.sh` prints the `PANIC` or `HARDFAULT` line
and exits non-zero without waiting for `END`. It does the same, with exit code
2, for such a line that comes right after an `END`, or after `READY` before the
first command.

**On the FRDM, do not wait for a `HARDFAULT` line.** `probe-rs` stops the chip
itself on a hard fault or a core reset. `run.sh` then shows
`Firmware exited unexpectedly: ...` with a stack trace, or, for a locked up
core, `Run loop exited due to a locked up core`, and exits 2. This was read from
the `probe-rs` 0.32.0 source and tried with a fake `probe-rs`, not on a board.

**After a fault, a reset or a restart you did not ask for, start a new log.**
Keep the old log as a finding, record what was shown, reset the board and
repeat the whole command block of the board into a new file (the switches are
back at their defaults). (The restart that each `run.sh` call makes is
expected.)

**Saved logs.** `hardware/run.sh check` and `hardware/measure-tables.sh` exit 1
on a log with a `PANIC` or `HARDFAULT` line or with one of the two `probe-rs`
messages, whatever follows. The `hardware/kernel-reference` check does not
recognise the `probe-rs` messages: with all blocks complete, such a log can pass
it with exit code 0. So run `run.sh check` on every log, and note the exit
status of the run itself.

**Save a rerun after an error in a separate log** (for example `m5-rerun.log`),
with the whole block, `scn` and `opt` included. `hardware/kernel-reference`
`check` fails a whole file that contains an `ERR` line, even if a later block in
it is good.

### Checking the log against the host

`hardware/kernel-reference` is a host program that compares the `RUN scn=...`
lines of a saved log (kernels and charts) with what the host computes. Without
`check` it prints the expected line of each kernel scenario (`k_sqrt`, `k_sin`,
`k_cos`, `k_line`, `k_rect`) and switch value. Run `check` on
each board's log after the session, before you use the numbers, and again after
any rerun. It needs no board. Use a checkout of the same commit as the flashed
firmware, built with the default `floating-point` backend. It takes one board
and one log at a time. Run it from the repository root, like `run.sh check`, so
that the log paths stay the same:

```sh
kref=hardware/kernel-reference/Cargo.toml
cargo run --release --manifest-path $kref -- frdm-mcxa153             # expected lines
cargo run --release --manifest-path $kref -- m5stack-core-basic
cargo run --release --manifest-path $kref -- frdm-mcxa153 check frdm.log
cargo run --release --manifest-path $kref -- m5stack-core-basic check m5.log
cargo run --release --manifest-path $kref -- --help
```

(`frdm.log` and `m5.log` stand for the paths of your logs.)

It fails on `ERR`, `PANIC` and `HARDFAULT` lines, on a block with lost runs (no
`END n=<n>`, another number of `RUN` lines or a gap in `i=`), and on a scenario
or switch value of section 3 that the log does not contain. An `ERR` that
answered a mistyped command fails it too: you decide what that means. It also
fails on a NUL byte after the first `READY` line (in a log without one, on any
NUL byte) and on a `READY` line with another backend than `floating-point`.
Check the log as saved, not a copy with the NUL bytes removed. For a log
of only part of the session, add `--partial`:

```sh
cargo run --release --manifest-path $kref -- frdm-mcxa153 check --partial frdm.log
```

`--partial` still lists the `MISSING` scenarios, but they no longer fail the
check. Everything else still does.

Check a rerun log on its own, with `--partial`. The first log keeps failing
because of its `ERR` line; its other `MATCH` and `DIFF` lines still apply.

| Exit code | Meaning |
|---|---|
| 0 | at least one line matches and nothing is wrong |
| 1 | a `DIFF`, `NOREF`, `FAULT`, `BADRUN` or `BLOCK`, a `MISSING` without `--partial`, or no line matches |
| 2 | wrong usage, or the log cannot be read |

A `DIFF` gives exit code 1 even where "What must match" (section 2) does not ask
for equality; the line then says so. The exit code does not say that a block has
enough runs (`hardware/measure-tables.sh` decides that), or that a result is
accurate. See [kernel-reference/README.md](kernel-reference/README.md) for each
line it prints.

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

| Board | Scenario | Switch | Value | N | Median us | Min us | fnv | Label read on the panel |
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
   - `k_sin`/`k_cos`: the result is wrong (the former `CortexM0Platform` error up
     to 0.75 is fixed);
   - `renderer=tft` outside batch mode differs from `renderer=none` in fnv.
   The renderer batch paths (they lost pixels in batch mode; fixed) fail on this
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

### Making the tables from a saved log

`hardware/measure-tables.sh` reads saved logs and prints the section 4 tables
and a result for each optimization. It needs only bash and awk, no board.

To save a log, use your terminal's log function (picocom: add
`--logfile m5.log`), or append the output of `hardware/run.sh` calls to one
file with `>> frdm.log`. Then pass the log of one board, or one log of each:

```sh
hardware/measure-tables.sh m5.log
hardware/measure-tables.sh frdm.log m5.log
```

With a rerun log, pass the first log and then the rerun log of the same board:
`hardware/measure-tables.sh m5.log m5-rerun.log`. The script takes at most two
logs, so for both boards join each board's logs first, the rerun last:
`cat m5.log m5-rerun.log > m5-all.log`.

The printed tables have a "Spread" column (max minus min) that the tables in
section 4 do not have. `hardware/measure-tables.sh --help` gives the details.

**It does not compare checksums with the host.** A chart that draws the same
wrong frame in every run still gets its table row. You still need
`hardware/run.sh check <board> <log>` (section 3).

**It refuses a block** (the `RUN` lines of one `run <n>`) that has an `ERR`
line, a panic, `HARDFAULT` or `probe-rs` stop line, no `END n=<n>` or one that does not match
the number of `RUN` lines, a checksum that changes within it, a damaged `RUN`
line, run numbers other than 0..n-1, or, for a kernel (`k_*`), fewer than 20
kept runs. A `RUN` line counts as damaged also when it is not
`RUN key=value ...` with single spaces. It also refuses a block whose `lit`
value changes between runs (the warm-up included), that has more than 1000
`RUN` lines or a time that is not from 1 to 4294967295, or that follows a
`READY` line of another board.

A later valid block of the same configuration replaces an earlier one. If the
later block is refused, the script uses the older valid one and exits 1, until
a still later valid rerun. A chart rerun that fails in every run prints no `RUN` line: if the log has
the `OK scn=<s>` reply for it (since the last `READY`), the earlier row of `<s>`
is no longer valid and the scenario is refused until a later valid block;
otherwise "Log notes" warns that a chart row may be out of date.

| Exit code of `measure-tables.sh` | Meaning |
|---|---|
| 0 | every table row of the boards in the logs has a valid block, every result is keep or remove, no refused rerun was passed over and nothing else in the next row applies |
| 1 | a result is not enough data, a table row has no valid block (refused or missing), a later rerun block was refused so that an older valid block is used (until a later valid rerun), a chart run failed without a `RUN` line and no later valid block replaces it, a `PANIC`, `HARDFAULT` or `probe-rs` stop line stands outside a block, a `READY` line names a board that has no `RUN scn=` line in the logs, the `READY` lines of one board name different math backends, or a log has no `RUN scn=` line |
| 2 | wrong usage, a log cannot be read or a log has NUL bytes |

**Read "Log notes" in the output even when the exit code is 0.** It says, for
example, which block was used where a scenario was run again.

**Look at the "Spread" column before you believe a surprising `remove`.** "Log
notes" warns about a time under half or over twice the median of its block and
about a chart block with fewer than 4 kept runs; neither changes the exit code.
A smaller error from one changed digit passes: the line still looks valid. An
outlier often shows as a large spread, but a small change can alter a result
near the 5% limit without showing. Check the row's `RUN` lines in the
log, and rerun the block if in doubt. The loss of a whole rerun block, with its
`END n=`, leaves no trace either: the script then uses the older block. Compare
"Log notes" with the reruns you made.

**The three results:**

- `keep`: the gain reaches 5% and exceeds the spread on both sides, and the
  script found no correctness failure. It can still carry a note that asks you
  to check correctness; the result is not final until you have.
- `remove`: the gain is too small or within the spread, or a checksum that must
  match exactly differs (then: fix before keeping).
- `not enough data`: a block it needs is missing or refused. Rerun it.

**A `keep` with a note is no proof of correct output.** This holds for the
per-board lines and for the "Both boards" lines, which repeat the notes:

- `fnv hashes result bits, correctness is not decided by the log` (`sqrt`,
  `sin`, `cos`): the result rests on timing alone. Run the kernel reference check
  (section 3): a `MATCH` says that the board computed what the host computed. It
  says nothing about accuracy, for which run the host tests of the platform
  kernels, `cargo test --lib kernel_tests` in the repository root. They run on
  the host, not on the board. For `k_sqrt` on the M5, see also "Core Basic
  platform comparison" (section 2).
- `M5 fnv differs, not a failure by itself: check the pixels (1 px allowed)`
  (`line`, `rect`; the per-board line says `fnv differs` and gives both
  values): compare the pixels of `platform=native` with those of
  `platform=math`, at most 1 px apart per primitive. The log does not hold the
  pixels, the M5 does not draw these kernels on the panel with `renderer=none`,
  and no script here compares them (`hardware/m5stack-pixels` compares the
  charts only). A comparison made on the host, not on a board, at commit
  `8e94011` found that every M5 variant of `k_line` and `k_rect` draws the same
  pixels in the same order. A board checksum equal to the one
  `hardware/kernel-reference` prints shows the same drawing; a different one
  still needs investigation, and until you have compared the board's pixels by
  some other means, record the correctness as unproven.

**How the script reads this guide:**

- The 20 kept runs of rule 5 apply to kernel blocks only. Chart blocks
  (`run 5`, N=4) are baselines and are not judged.
- `renderer=tft` is compared with `renderer=none` at `platform=math`.
- A differing `k_line`/`k_rect` fnv is a failure for `CortexM4Platform`,
  `GenericPlatform` and `TFTRenderer`. For `ESP32Platform` it only adds a note,
  and the result follows the timing.
- Rule 3 pairs `CortexM4Platform` (FRDM) with `ESP32Platform` (M5). A board
  without a result gives `not enough data`, unless the other board has a
  correctness failure, which gives `remove`. `GenericPlatform` and
  `TFTRenderer` have results for the M5 only.

**What you still check yourself,** because the log cannot show it:

- `k_sqrt`, `k_sin`, `k_cos`: whether the results are correct. Their fnv hashes
  result bits, so these are judged on speed only.
- The 1 px tolerance, wherever a note reports a differing fnv (section 2).
- The chart checksums against the host (`hardware/run.sh check`, section 3).
- The "Label read on the panel" column, which the script leaves empty.
