# embedded-charts on real boards

Standalone crates (not part of the published package) that run the library on
hardware, without an allocator. One flash serves many measurements: the
firmware takes commands at run time, prints one parseable line per run, and the
lines can be checked against a host render, without a camera.

## Overview

| Crate | Board | What it does |
|---|---|---|
| `chart-bench` | none (`no_std` library, with a host example) | Shared command protocol, scenarios, board profiles, draw-stream checksum, 128x64 one-bit frame buffer and the host reference (`--example reference`). See [chart-bench/README.md](chart-bench/README.md) |
| `frdm-mcxa153` | NXP FRDM-MCXA153 (Cortex-M33 without FPU, 128 KiB flash, 24 KiB RAM) | Draws into a 128x64 one-bit frame buffer; reports cycles, stack use, the draw checksum, and the frame checksum and lit pixels over RTT. Commands arrive on RTT down channel 0 |
| `m5stack-core-basic` | M5Stack Core Basic (ESP32, ILI9342C 320x240 on SPI) | Draws straight to the panel (no frame buffer); reports microseconds and the draw checksum on the serial port. Commands arrive on UART0 at 115200 |

Also here: `run.sh` (host runner), `run-selftest.sh` (tests the runner without
a board), `measure-tables.sh` (makes the MEASURING.md tables and results from
saved logs), [MEASURING.md](MEASURING.md) (the protocol for measuring the
optimizations on both boards), [CAMERA.md](CAMERA.md),
[../docs/STACK_DATA_PATHS.md](../docs/STACK_DATA_PATHS.md) (stack use and code size of the data, animation, interaction and memory paths, measured in QEMU).
Other directories include
[kernel-reference](kernel-reference/README.md) (host reference for the
`RUN scn=` lines of MEASURING.md), [camera-check](camera-check/README.md),
[frdm-shield](frdm-shield/README.md) (frame layout of the FRDM shield),
`qemu-an505` (runs the MCXA153 commands on an emulated Cortex-M33),
[host-reference](host-reference/README.md) (superseded), `tests` (a mock test
of `run.sh`)
and `runner-tests` (logs that `run-selftest.sh` reads).

Both firmwares write to the board's flash. Back up a board whose firmware you
want to keep first (for the Core Basic: `espflash read-flash 0 0x1000000
backup.bin`).

## Commands

Send one command per line (`\n`; `\r` is dropped; at most 80 bytes; commands
and keys are lowercase). The firmware prints `READY board=<board>
backend=<backend>` at boot (the MCXA153 prints a second line `READY
frdm-mcxa153` after it), and **every non-empty command ends with a line that
starts with `END`**: `END`, or `END n=<n>` after `run <n>`. An empty line
gives no output. A bad command gives `ERR <reason>` and then `END`. If a draw
fails during `run <n>`, the MCXA153 prints `ERR draw failed`, stops the runs
and ends with `END` (no `n=`); the Core Basic prints `ERR draw failed i=<k>`,
goes on with the next run and ends with `END n=<runs printed>`. After a panic
(a line starting with `PANIC`) or, on the MCXA153, a hard fault
(`HARDFAULT ...`), no `END` follows and the firmware answers nothing more
until it is reset. Under `probe-rs` the `HARDFAULT` line does not appear: see
"Running over USB/IP with hardware/run.sh".

| Command | Output |
|---|---|
| `list` | one `SCENARIO name=<name> kind=<k> n=<n> radius=<r>` line per standard scenario |
| `std [reps=<n>]` | one `RUN` line per standard scenario |
| `run kind=<line\|bar\|pie> [n=<count>] [radius=<r>] [reps=<n>]` | one `RUN` line |
| `help` | `INFO` lines |

Keys may come in any order, each at most once. Defaults and limits:

| Parameter | Default | Limits |
|---|---|---|
| `kind` | required for `run` | `line`, `bar`, `pie` |
| `n` | that kind's standard scenario | line, bar: 1..256; pie: 1..16 |
| `radius` (pie only; line and bar print `radius=0`) | that kind's standard scenario | 1..32 on the MCXA153, 1..54 on the Core Basic (half the smaller side of the pie viewport) |
| `reps` | 1 | 1..1000 |

Standard scenarios: MCXA153 `line32`, `bar6`, `pie5r28`; Core Basic `line48`,
`bar6`, `pie5r50`. The scenario data is fixed (see chart-bench's README), and
each timed draw includes building the series and the chart.

Both firmwares also keep the MEASURING.md commands (`scn <name>`, `opt <name>
<value>`, `run <n>`); `help` and `list` print those lines first.
A line the Core Basic receives while it draws waits in the 128-byte UART FIFO,
so send the next command after `END`.

Example session on the MCXA153 (RTT; `<n>` is a measured number):

```text
> run kind=line n=32
RUN board=frdm-mcxa153 name=line32 kind=line n=32 radius=0 reps=1 ok=1 cycles=<n> us=- stack=<n> draw=144dd561 fnv=0072c9ca lit=371
END
> run kind=pie radius=40
ERR radius out of range
END
```

Example session on the Core Basic (serial port, 115200):

```text
READY board=m5stack-core-basic backend=floating-point
> run kind=bar
RUN board=m5stack-core-basic name=bar6 kind=bar n=6 radius=0 reps=1 ok=1 cycles=- us=<n> stack=- draw=b94cbaa5 fnv=- lit=-
END
```

The `draw=` (and `fnv=`, `lit=`) values above are what the host reference
printed for the given scenario and backend `floating-point` at commit afc33d3a;
cycles, `us` and `stack` are left for a person to fill in from a run. These
values change with the drawing code, so compare a board with `run.sh check`
(below), not with this text. The Core Basic shows the
top 16 panel rows as `<name> us=<us> draw=<hex>` of the last `RUN` line, and
after each run of `run <n>` as `<scn> <platform> <renderer> fnv=<hex>`.

## Line format

```text
RUN board=<b> name=<name> kind=<k> n=<n> radius=<r> reps=<reps> ok=<0|1> cycles=<n|-> us=<n|-> stack=<n|-> draw=<8 hex> fnv=<8 hex|-> lit=<n|->
```

Every field is always present, in this order. A field that is not measured is
`-`.

| Field | Meaning | MCXA153 | Core Basic |
|---|---|---|---|
| `board` | profile name | yes | yes |
| `name`, `kind`, `n`, `radius`, `reps` | the scenario as run (`radius=0` for line and bar); the line can be sent back as a command | yes | yes |
| `ok` | 1 if every draw built its chart and drew without error | yes | yes |
| `cycles` | mean core clock cycles of `reps` timed draws (DWT cycle counter; SysTick if the core has no DWT) | measured, `us=-` | `-` |
| `us` | mean microseconds of `reps` timed draws (esp-hal system timer, 40 MHz SPI) | `-` | measured |
| `stack` | largest stack use in bytes over the reps, from painting the free stack | measured | `-` |
| `draw` | draw-stream checksum, see below | yes | yes |
| `fnv` | FNV-1a of the 1024 frame bytes | yes | `-` (no frame) |
| `lit` | number of set pixels in the frame | yes | `-` |

Before each timed draw the target is prepared (frame buffer cleared, or the
panel viewport filled black) outside the timing. `draw`, `fnv` and `lit` come
from one extra untimed draw. Other lines: `SCENARIO`, `INFO`, `ERR`, `END`, and
those of the MEASURING.md commands (`SCN`, `OPT`, `OK`, `RUN scn=...`; see
[MEASURING.md](MEASURING.md)). The formatting is done by hand, without
`core::fmt`.

## Checksums

**`draw`: the draw-stream checksum**, defined by chart-bench's `HashTarget` and
the same on both boards. It is FNV-1a (32 bit, offset basis `0x811C9DC5`,
prime `0x01000193`, per byte `h = (h ^ byte) * prime`) over a record for each
call the chart makes on its draw target, in call order. Integers are little
endian; positions are `i32`, sizes `u32`, colours `u32`:

| Call | Record |
|---|---|
| `draw_iter` | per pixel: `P`, x, y, colour |
| `fill_contiguous` | `C`, x, y, width, height, then each colour |
| `fill_solid` | `S`, x, y, width, height, colour |
| `clear` | `K`, colour |

The colour is the raw storage zero-extended: 0 or 1 for `BinaryColor`, the
16-bit RGB565 value for `Rgb565`. Nothing is clipped or expanded, so `draw`
depends only on the profile, the scenario and the math backend, not on what
the target does with the calls. On the Core Basic the hash is taken by a
wrapper around the panel that also clips and consumes whole iterators, so it
equals the host's value for the same scenario.

**`fnv` and `lit`: the frame** (MCXA153 only). The frame is 128x64, one bit
per pixel, row-major in the SSD1306 layout (pixel `i = y*128 + x` is bit
`i % 8` of byte `i / 8`). `fnv` is FNV-1a over the 1024 bytes and `lit` the
count of set bits.

## Math backend

The math backend of embedded-charts is a **build-time choice**; no command
changes it. The `READY board=... backend=<backend>` line says which was built.
Both firmwares default to `floating-point` (through micromath). The other
backends are `libm-math`, `fixed-point`, `cordic-math` and `integer-math`. The
firmwares build with `libm-math` and `cordic-math` after editing their
`Cargo.toml`:

- **Core Basic:** change `features = ["floating-point"]` of the `chart-bench`
  dependency to the backend.
- **MCXA153:** remove `"no_std"` from the features of the `embedded-charts`
  dependency (it enables `floating-point`, which wins over every other
  backend, while the `READY` line would still name the other one), add a
  feature such as `libm-math = ["chart-bench/libm-math"]`, and make it the
  `default` in place of `floating-point`.

Build such an image without `--locked`: the committed `Cargo.lock` of the
firmware crates does not have the crates of the other backends, so cargo has to
update it.

Neither firmware compiles with `fixed-point` or `integer-math` (their kernel
scenarios need `f32` maths); those two work in the host reference only.

`hardware/run.sh` passes `RUN_FEATURES` as `--features` to the firmware build,
so for a run it may name only features the firmware crate has (as committed,
`floating-point` and `shield` for `frdm-mcxa153` and none for
`m5stack-core-basic`). `check` passes it to the reference, where it may name
math backends only (see "Checking a run without a camera"); put `shield` in
`RUN_FW_FEATURES`. With a reference file (see "Checking a run without a
camera") `check` does not use `RUN_FEATURES`. Backends can give different
`draw=` values, so compare a run only with a reference of the same backend.
Build the reference and the firmware from the same commit.

## Running over USB/IP with hardware/run.sh

The boards are reached through serial-over-tailnet adapters over USB/IP:

| Board | Adapter | Attach |
|---|---|---|
| `frdm-mcxa153` | `frdm-mcxa153-console` | `sudo usbip attach -r frdm-mcxa153-console -b 1-1` |
| `m5stack-core-basic` | `m5stack-core-basic-console` | `sudo usbip attach -r m5stack-core-basic-console -b 1-1` |

`hardware/run.sh <board> <command>[; <command>...]` does the whole session:
attach (an adapter that is already attached is reused and left attached),
build the release image, flash only what changed, wait for `READY`, send the
commands, print the protocol lines (`READY`, `SCENARIO`, `RUN`, `INFO`,
`ERR`, `OK`, `SCN`, `OPT`) up to each `END` or `END n=<n>` on stdout (a `PANIC`
or `HARDFAULT` line, also one right after an `END`, is printed and ends the
session with exit code 2), stop `probe-rs run`
(it never exits on its own) or close the serial port, and detach, also on errors and Ctrl-C.
Progress goes to stderr. A restart of the firmware between or during the
commands also ends the session with exit code 2. A failed draw or a wrong number
of runs prints `BAD:` on stderr and gives exit code 1 at the end. On the
MCXA153, `probe-rs` itself halts the chip on a hard fault or a core reset, so
no `HARDFAULT` line appears: the script then shows
`Firmware exited unexpectedly: ...` with a stack trace, or, for a locked up
core, `Run loop exited due to a locked up core`, and exits 2. Record it and
start a new log. This was read from the `probe-rs` 0.32.0 source and tried with
a fake `probe-rs`, not on a board.

- **MCXA153:** `probe-rs run --chip MCXA153 --preverify <elf>` (needs
  probe-rs-tools >= 0.32.0). `--preverify` skips the flash when the image
  already on the chip matches. The first flash over the link is slow (about
  208 s for 21 KiB; for the 23980-byte image of "Image sizes" that rate gives
  about 232 s, an estimate, not measured); later runs with an unchanged image only verify. probe-rs sends input
  to RTT down channel 0 only from its interactive prompt, so the runner runs it
  under util-linux `script` (a pseudo-terminal) and types each command into
  it, followed by Enter (CR). The firmware must create down channel 0 before
  `READY`.
- **Core Basic:** `espflash flash --chip esp32 --port <tty> <elf>` skips
  unchanged regions; the runner then opens the port raw at 115200 8N1, waits
  for `READY` (up to 15 s, then sends anyway) and sends `<cmd>\n`. The esp
  toolchain must be set up (`. ~/export-esp.sh`).

```sh
hardware/run.sh --help
hardware/run.sh frdm-mcxa153 std > mcxa.log
hardware/run.sh frdm-mcxa153 'list; run kind=pie n=5 radius=30 reps=3'
. ~/export-esp.sh; hardware/run.sh m5stack-core-basic std reps=2 > core.log
hardware/run-selftest.sh          # tests the runner; needs no board
```

Environment: `RUN_READY_TIMEOUT` (MCXA153: seconds until `READY`, flash
included, 900), `RUN_CMD_TIMEOUT` (per command until `END`, 300),
`RUN_BOOT_WAIT` (Core Basic, 15), `RUN_FEATURES` (see "Math backend"),
`RUN_FW_FEATURES` (features for the firmware build only, for example `shield`),
`RUN_ADAPTER`, `RUN_BUSID`, `RUN_PORT`, `RUN_NO_ATTACH=1`
(probe or port is local), `RUN_KEEP_ATTACHED=1`, `RUN_ELF`, `RUN_RAWLOG`. Without
the script, in the crate directory: `cargo run --release` (MCXA153, via the
`probe-rs run` runner, opens RTT) or `. ~/export-esp.sh; cargo run --release`
(Core Basic).

## Checking a run without a camera

```sh
hardware/run.sh check frdm-mcxa153 mcxa.log
hardware/run.sh check m5stack-core-basic core.log
```

Run these and the `cargo run --manifest-path hardware/...` commands below in the
repository root.

`check <board> <log> [<reference-file>]` takes every `RUN board=` line of the log and
compares it with the host reference line of the same name on `name kind n
radius ok draw fnv lit`. It prints `MATCH <name>`, `DIFF <name>
<field>=<board>/<ref>`, `MISSING <name>` or `NOREF <name>` per line and a
summary, and exits 0 only if all match. It also prints an `ERROR` line and exits
1 for a failed or cut-off run, a line of another board, an impossible time, or a
reference that is cut off, holds measured times or has no `RUN` line
(`hardware/run.sh --help` lists them; the two `probe-rs` messages above are
among them). A command that the firmware refused before it ran anything and a
`READY` line with another `backend=` than the reference's only give a `WARN`
line. `cycles`, `us` and `stack` are not compared. The `RUN scn=` lines of the MEASURING.md commands are
not compared either; use [kernel-reference](kernel-reference/README.md) for
them. The reference of `check` is made by

```sh
cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --example reference -- <board>
```

which prints the READY line, the standard `RUN` lines (`cycles=- us=- stack=-`;
`fnv`/`lit` for the MCXA153, `-` for the Core Basic) and `END`. It needs no
board. No golden values are committed for these lines: build the reference from the same
commit and backend as the firmware image. If a `draw` or `fnv` differs,
suspect the backend first (the MCXA153 uses soft-float, the ESP32 a
single-precision FPU; both are IEEE-754 for `+ - * /`), then the commit. A
`run kind=...` command with other parameters can be checked too: write the
reference for the same command (`... -- <board> <command>`) to a file and pass
it as `<reference-file>`.

For another backend, name it in `RUN_FEATURES`; `check` then builds the
reference with that backend (adding `--no-default-features`, because
`floating-point` is a default feature of `chart-bench` and would win):

```sh
RUN_FEATURES=libm-math hardware/run.sh check frdm-mcxa153 mcxa.log
```

Or make the reference file yourself; it needs the same switches:

```sh
cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --no-default-features --features libm-math \
    --example reference -- frdm-mcxa153 > ref.log
hardware/run.sh check frdm-mcxa153 mcxa.log ref.log
```

## Image sizes

**For the size of the commit you flash, build it**, from the repository root:

```sh
hardware/frdm-mcxa153/shield-image-check.sh   # MCXA153: read flash= in "IMAGE default"
(cd hardware/m5stack-core-basic && . ~/export-esp.sh && cargo build --release --locked &&
    espflash save-image --chip esp32 target/xtensa-esp32-none-elf/release/m5stack-core-basic-demo target/app.bin &&
    wc -c target/app.bin)                     # Core Basic: the app image
```

The tables below record link-time figures from release builds. The rows marked
4cb9c04b were measured at that commit on 2027-01-01; the others are older, and
those marked ef98978 came out the same at 83e524c. They are not on-board
measurements, and they move with the compiler version and the locked crates: a
build of a later commit can differ in size. Both firmwares were built;
**neither was flashed or run on a board**.

MCXA153 (`cargo build --release --locked` in `hardware/frdm-mcxa153`,
`thumbv8m.main-none-eabi`, `opt-level = "z"`, LTO; `size` text/data/bss in
bytes):

| Image | rustc | text | data | bss |
|---|---|---|---|---|
| before the command port (commit ca5e5e9) | stable, version not recorded | 21516 | 0 | 2124 |
| first command firmware, before the shrink | stable, version not recorded | 56388 | 0 | 2196 |
| after the shrink (earlier tip) | 1.100.1 | 30144 | 0 | 2196 |
| ef98978, `cargo build --release` | 1.100.1 (20ddd0171 2026-11-25) | 24612 | 0 | 2256 |
| ef98978, `cargo +1.88.0 build --release` | 1.88.0 (6b00bc388 2025-06-23) | 36812 | 0 | 2256 |
| 4cb9c04b, `cargo build --release --locked` | 1.101.0 (4fe83d837 2026-12-22) | 23980 | 0 | 2256 |
| 4cb9c04b, `cargo +1.88.0 build --release --locked` | 1.88.0 (6b00bc388 2025-06-23) | 45536 | 0 | 2256 |

A 1.88.0 build needs the target for that toolchain first:
`rustup target add --toolchain 1.88.0 thumbv8m.main-none-eabi`.

At 4cb9c04b with stable Rust the image is 2464 bytes of text larger than the one
before the command port. Its 23980 bytes of text+data leave 4692 bytes under
the 28672-byte (28 KiB) budget. `scripts/hardware_check.sh` fails a default
image over that budget (with rustc 1.100 or newer).

**The 1.88.0 rows are not a shippable size.** With the linker-script fix the
1.88.0 build links, but at 45536 bytes of text it exceeds the 28 KiB budget.
Build the firmware to flash with the stable toolchain.

Core Basic (`cargo +esp build --release --locked` in
`hardware/m5stack-core-basic`, `xtensa-esp32-none-elf`, build-std,
`opt-level = "s"`, fat LTO). The
app image is the file written by `espflash save-image --chip esp32 <elf>
app.bin` (espflash 4.7.0):

| Image | rustc | app image | text | data | bss |
|---|---|---|---|---|---|
| before the commands (2026-12-13) | esp | about 114 KiB | | | |
| command firmware, before the shrink (task image 20261214-1445) | esp | 137904 | | | |
| after the shrink (task image 20261214-1445) | esp | 129152 | 80945 | 1748 | 194860 |
| ef98978 (esp-hal 1.2.3) | esp 1.100.0-nightly (860c29730 2026-11-16, 1.100.0.0) | 144080 | 96221 | 1748 | 194860 |
| 4cb9c04b (esp-hal 1.3.0) | esp 1.100.0-nightly (860c29730 2026-11-16, 1.100.0.0) | 128160 | 80985 | 1488 | 195376 |

Most of `bss` is the `.stack` region (194496 bytes at 4cb9c04b, where real
`.bss` is 880 bytes). The differences between the rows were not traced here.

## Building the Core Basic firmware

**Where it was built, and where it was not built.** It was built on this
project's task machines, which have espup's `esp` toolchain. The build
(esp-hal 1.3.0, esp-bootloader-esp-idf 0.7.0, mipidsi 0.10 and esp-println 0.18
as pinned in `hardware/m5stack-core-basic/Cargo.lock`) needs esp toolchain
1.100 or newer; a clean build takes about 1.5 minutes. It was never flashed or
run on a board in this work, so no board result exists.

**Start-up, an emulator result, not an on-board one.** With the earlier lock file
(esp-hal 1.2.3 with xtensa-lx-rt 0.23.0), built with the esp 1.100 toolchain,
the image did not start in an emulated ESP32: output ended at
`boot: Loaded app from partition at offset 0x10000`, with no `READY`. The
committed lock file has the update that made it start there (esp-hal 1.3.0,
xtensa-lx-rt 0.24.0). [m5stack-boot-check.sh](m5stack-boot-check.sh) boots the
firmware in Espressif's QEMU. For what to do if `READY` does not come on a
board, see [MEASURING.md](MEASURING.md), section 1.

Build checks done at commit 4cb9c04b (`cargo +esp build --release --locked`, esp
1.100.0-nightly, espflash 4.7.0): item 1's build succeeds, and item 2's
`espflash save-image` gives 128160 bytes, equal to the table. The other items
need the board.
The math backend is chosen at build time with a cargo feature (see "Math
backend"), not by a run-time command. The person with the board checks:

1. Install the esp toolchain with espup (`espup install`, channel `esp`, target
   `xtensa-esp32-none-elf`, build-std), then
   `(. ~/export-esp.sh && cd hardware/m5stack-core-basic && cargo build --release)`
   builds it. Run this and the commands of the other steps in the repository
   root; the parentheses keep the shell there. Flash and monitor it through
   `hardware/run.sh` with adapter
   `m5stack-core-basic-console` (it runs `espflash flash --chip esp32 --port
   <tty> <elf>`), or run `espflash` by hand.
2. The image size espflash prints (`App/part. size`) against the 128160 bytes
   of the table above (144080 at ef98978, 129152 after the shrink, 137904 before it, about
   114 KiB before the commands). Without a board, this gives the same number:

   ```sh
   (cd hardware/m5stack-core-basic &&
       espflash save-image --chip esp32 target/xtensa-esp32-none-elf/release/m5stack-core-basic-demo target/app.bin)
   ```

   Report it if it differs.
3. The boot banner and the `READY board=m5stack-core-basic backend=<backend>`
   line appear on the serial port at 115200.
4. Run the standard set and compare the `RUN` lines with the host reference
   (`cargo run --manifest-path hardware/chart-bench/Cargo.toml --example
   reference -- m5stack-core-basic`):
   `hardware/run.sh m5stack-core-basic std > core.log`, then `hardware/run.sh
   check m5stack-core-basic core.log`. Its `draw=` values must equal the
   host's. No board results exist yet.
5. The firmware needs the esp-hal `unstable` feature, which its `Cargo.toml`
   enables, for `esp_hal::delay::Delay` (the delay passed to the display
   set-up). It reads the port with `Uart::read_ready` and `Uart::read`.
6. If reading the port blocks or the board does not answer: `read` blocks on
   an empty FIFO, so it must stay behind the `read_ready` check; nothing may
   call `apply_config`; `Uart::new` (whose set-up resets the TX FIFO that
   esp-println writes to) must stay before the first print, otherwise `READY`
   is missing or garbled; no `with_tx` may claim GPIO1.

## First measurements (2026-12-13, version 0.4.0)

Release build, `opt-level = "s"`, LTO, features `no_std`, `line`, `bar`, `pie`
(floating-point backend through micromath).

FRDM-MCXA153, 128x64 one-bit frame buffer. Each scenario builds a
`StaticDataSeries<Point2D, 256>` (2092 bytes), builds the chart and draws it
once. Cycles are core clock cycles; the core clock was not measured.

| Scenario | Cycles | Stack |
|---|---|---|
| Line chart, 32 points | 207,692 | 17,740 bytes |
| Bar chart, 6 bars | 121,318 | 18,716 bytes |
| Pie chart, 5 slices, radius 28 | 11,122,894 | 11,148 bytes |

Flash: about 21 KiB for the three charts and the harness. Static RAM: about
2.1 KiB (1 KiB frame buffer, 1 KiB RTT buffer).

M5Stack Core Basic, drawn to the panel over 40 MHz SPI:

| Scenario | Time |
|---|---|
| Line chart, 48 points | 45 ms |
| Bar chart, 6 bars | 4 ms |
| Pie chart, 5 slices, radius 50 | 790 ms |

Application image: about 114 KiB.

What these runs showed: the stack use is too large for small MCUs, and the pie
chart is far slower than the other charts on both boards.
