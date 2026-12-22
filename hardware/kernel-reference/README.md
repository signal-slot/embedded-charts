# kernel-reference

Which checksum should a kernel scenario print? This host program answers that
for the `k_sqrt`, `k_sin`, `k_cos`, `k_line` and `k_rect` scenarios of
[`../MEASURING.md`](../MEASURING.md), for both board firmwares. The chart
scenarios are covered by `../chart-bench/examples/reference.rs`.

**Everything here is computed on the host.** Nothing it prints is a board
result or a measurement.

## Use

Run it in this directory:

```sh
cargo run --release -- frdm-mcxa153            # or m5stack-core-basic
cargo run --release -- frdm-mcxa153 check board.log
```

Without `check` it prints one line for each kernel scenario and switch value in
the firmware's `RUN` format, with `-` for cycles, time and stack:

```text
RUN scn=k_sqrt sqrt=off sin=off cos=off line=off rect=off i=0 cycles=- stack=- fnv=<8 hex> lit=<pixels>
RUN scn=k_sqrt platform=native renderer=- i=0 us=- fnv=<8 hex>
```

`check` reads a saved terminal log and prints for every kernel `RUN` line:

- `MATCH`: `fnv` (on the FRDM also `lit`) is the expected one;
- `DIFF`: it is not; both values are shown;
- `NOREF`: there is nothing to compare with (unknown scenario or switch value,
  a line of the other board, or a damaged line).

A summary follows. Chart scenarios and all other lines are ignored. Lines may
end in LF, CRLF or CR, and a prompt or timestamp before `RUN` does not matter.
On the FRDM only the switch named after the scenario counts (`sqrt=` for
`k_sqrt`): the other four do not affect it.

| Exit status | Meaning |
|---|---|
| 0 | at least one kernel line, and all match |
| 1 | a `DIFF` or `NOREF`, or no kernel line in the log |
| 2 | wrong usage, or the log cannot be read |

A status of 0 says that the lines present match, not that the log is complete.

## Reading a result

- **Log and program must come from the same commit.** The expected values
  change with the library, its dependencies and the firmware's kernel code. The
  firmware must also be built with the default `floating-point` backend.
- A matching `fnv` means all results are bit-identical to the host's. A `DIFF`
  does not say how far off they are.
- A match with the `off` or `math` variant of `k_sqrt`, `k_sin` and `k_cos` says
  nothing about accuracy, only that the board computed what the host computed.
- **The M5Stack values have never run on an Xtensa chip**, neither a real one
  nor an emulated one. Investigate a difference there before calling a kernel
  wrong.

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

The logs in the tests are output of this program, labelled as host output and
partly changed on purpose. They are not board logs.
