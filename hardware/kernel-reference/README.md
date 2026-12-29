# kernel-reference

Which checksum should a kernel scenario print? This host program answers that
for the `k_sqrt`, `k_sin`, `k_cos`, `k_line` and `k_rect` scenarios of
[`../MEASURING.md`](../MEASURING.md), for both board firmwares. The chart
scenarios `line`, `bar` and `pie` are computed by `../chart-bench`, the code
its `examples/reference.rs` uses; `check` compares them too.

**Everything here is computed on the host.** Nothing it prints is a board
result or a measurement.

## Use

Run it in this directory:

```sh
cargo run --release -- frdm-mcxa153            # or m5stack-core-basic
cargo run --release -- frdm-mcxa153 check board.log
cargo run --release -- frdm-mcxa153 check --partial board.log
cargo run --release -- --help
```

Without `check` it prints one line for each kernel scenario and switch value in
the firmware's `RUN` format, with `-` for cycles, time and stack:

```text
RUN scn=k_sqrt sqrt=off sin=off cos=off line=off rect=off i=0 cycles=- stack=- fnv=<8 hex> lit=<pixels>
RUN scn=k_sqrt platform=native renderer=- i=0 us=- fnv=<8 hex>
```

`check` reads a saved terminal log and prints for every `RUN scn=` line,
kernel or chart:

- `MATCH`: `fnv` (on the FRDM also `lit`) is the expected one. For a chart line
  of the M5Stack, `fnv` is compared with chart-bench's `draw=`;
- `DIFF`: it is not; both values are shown. Where
  [`../MEASURING.md`](../MEASURING.md) ("What must match") does not ask for
  equality, the line says so: a finding to investigate (`k_sqrt`, `k_sin`,
  `k_cos` with the platform's kernel), or 1 px allowed (`k_line`, `k_rect` on
  the M5Stack with `platform=native`; that log has no `lit` to show it). It
  fails the check all the same;
- `NOREF`: there is nothing to compare with (unknown scenario or switch value,
  a line of the other board, or a damaged line). A line is damaged unless it has
  exactly the fields the board prints, in this order, separated by white space:
  - FRDM: `scn sqrt sin cos line rect i cycles stack fnv lit`;
  - M5Stack: `scn platform renderer i us fnv`, with `platform=-` and
    `renderer=-` on a chart line.

  A switch is `on` or `off`, `platform` is `native`, `generic`, `math` or `-`,
  `renderer` is `none`, `tft` or `-`, `fnv` is 8 lowercase hex digits, and a
  number has digits only, without a leading zero. The `-` that this program
  prints for cycles, time and stack is not a number: its own output is not a
  log.

It also reports what else shows that the log must not pass:

- `FAULT`: an `ERR`, `PANIC` or `HARDFAULT` line. This includes the `ERR` that
  answered a mistyped command; you decide what it means. `ERR` followed by a
  space counts wherever it stands in a line;
- `FAULT` too: a NUL byte after the first `READY` line (noise of the boot before
  it is allowed; in a log without a `READY` line every NUL byte counts), and a
  `READY` line with a `backend=` other than `floating-point`;
- `BADRUN`: a `RUN` line with neither `scn=` nor `board=`;
- `BLOCK`: the `RUN` lines of one `run <n>` that have no `END n=` after them, or
  an `END n=` with another number of lines. The line number is that of the first
  `RUN` line of the block. Also:
  - a `RUN` line whose `i=` is not the number of `RUN` lines before it in its
    block (reported once for a block, at that line);
  - `END n=0`;
  - a bare `END` right after an `END` line, only blank lines and comments
    between: the board prints a bare `END` only after the lines of a reply. A
    stray one after an echoed command or other text cannot be told apart and
    passes;
  - an `END` line that is not exactly `END` or `END n=<n>`, `<n>` a number
    without sign or leading zero;
- `MISSING`: a scenario or switch value of the board (as listed in
  [`../MEASURING.md`](../MEASURING.md), section 3) without a `MATCH` or `DIFF`.

A summary of the kernel lines and one of the chart lines follow. The `RUN
board=` lines of chart-bench's own protocol are not compared (use
`../run.sh check` for them). Lines starting with `#` are comments. Lines may end
in LF, CRLF or CR, and a prompt or timestamp before `RUN` or `END` does not
matter. On the FRDM only the switch named after the scenario counts (`sqrt=` for
`k_sqrt`): the other four do not affect it, and none affects a chart.

`--partial` is for a log that holds only part of the session: `MISSING` lines
are still printed but do not fail the check. Everything else still does,
a wrong `END n=` count included.

| Exit status | Meaning |
|---|---|
| 0 | at least one line matches and nothing is wrong |
| 1 | a `DIFF`, `NOREF`, `FAULT`, `BADRUN` or `BLOCK`, a `MISSING` without `--partial`, or no line matches |
| 2 | wrong usage, or the log cannot be read |

A status of 0 does not say that each block has enough runs for a measurement:
`../measure-tables.sh` decides that.

## Reading a result

- **Log and program must come from the same commit.** The expected values
  change with the library, its dependencies and the firmware's kernel code. The
  firmware must also be built with the default `floating-point` backend.
- A matching `fnv` means all results are bit-identical to the host's. A `DIFF`
  does not say how far off they are.
- A match with the `off` or `math` variant of `k_sqrt`, `k_sin` and `k_cos` says
  nothing about accuracy, only that the board computed what the host computed.
- **The M5Stack kernel values have run only in an emulator, not on a real
  chip.** On 2026-12-22 all 17 kernel variants of library commit `c129bb7`
  matched in `qemu-system-xtensa` 9.2.2, run from a scratch program with newer
  ESP crates, not from the committed firmware; the chart scenarios were not
  run. QEMU models the FPU in software, so rounding and subnormals on the real
  chip are untested: a mismatch on a board is a reason to investigate, not
  proof of a wrong kernel.

## How it gets the code

Nothing is copied by hand. The build script takes the kernel code from the
firmware sources:

- `../frdm-mcxa153/src/main.rs`, from `const SCNS` up to the comment
  `` `1..=1000`, digits only. ``;
- all of `../m5stack-core-basic/src/switches.rs`, with its import of
  `ESP32Platform` redirected.

`../../src/platform/arm.rs` and `esp32.rs` are included with `#[path]`, because
the library compiles them only for their own targets. The FRDM scenarios use
`CortexM4Platform`, as that firmware does. Stand-ins replace `cortex_m`,
`esp-hal`, the panel, the cycle counter and the stack measurement. If one of the
text markers disappears, the build stops and names the file and the marker.

## Tests

```sh
cargo test
```

The logs in the tests are synthetic: host output of this program and of
chart-bench, labelled as such and partly damaged on purpose. They are not board
logs.
