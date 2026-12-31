# no-std-run

Chart and data scenarios that run the same way on the host and on an emulated
`no_std` processor, so that the two outputs can be compared line by line. This
shows that the library computes and draws the same picture on such a processor,
not only that it compiles and links for it (`tests/no-alloc-link` does that).

This is a standalone package. The root crate's `cargo test` does not build it.

## Layout

| Path | Content |
| --- | --- |
| `src/lib.rs` | the registry of scenario families, the name of the maths backend |
| `src/run.rs` | `Scenario` and the runner that prints the lines |
| `src/frame.rs` | the 128x64 Rgb565 frame buffer |
| `src/hash.rs` | the checksums: FNV-1a over the frame or over data values |
| `src/out.rs` | `Sink`, number output without `core::fmt` |
| `src/scenarios/*.rs` | one file per scenario family |
| `src/bin/host.rs` | the host program |
| `scenarios.txt` | the name of every scenario, required by the full emulator checks |
| `compare.sh` | compares two outputs |
| `compare-selftest.sh` | proves that `compare.sh` finds each kind of difference |

The library is `no_std`, does not allocate, and builds embedded-charts without
its `std`, `alloc` and `no_std` features, on the host too: with `std` the host
would use other maths code than the target.

## Running

```sh
cd tests/no-std-run
cargo run --release --bin host                                             # floating-point
cargo run --release --bin host --no-default-features --features libm-math  # or another backend
bash compare.sh <target-output> <host-output> [<required>]
bash compare-selftest.sh
```

The backends are `floating-point` (default), `libm-math`, `fixed-point`,
`integer-math` and `cordic-math`. Enable one. The crate does not compile if the
library selects another backend than the enabled feature names.
`floating-point` also enables the library's `anti-aliasing` and `smooth-curves`,
which force that backend, so the `aa` family exists only there.

The host program needs `std`, so build only the library for a target:

```sh
cargo build --release --lib --target thumbv6m-none-eabi
```

An emulated image depends on this package by path, implements `Sink` for its
output and calls `run_all`. Cargo does not build the host program of a
dependency.

## Output

```text
BEGIN backend=<name>
RUN name=<name> ok=<0|1> sum=<8 hex> lit=<n or ->
END count=<n>
```

There is one `RUN` line per scenario, written after the scenario returned: if a
target panics, the scenario after the last `RUN` line is the one to look at.

- `ok` is 1 if every library call the scenario made succeeded.
- `sum` is an FNV-1a checksum: of the frame for a scenario that draws, of the
  computed values for a data scenario. An `f32` goes in by its bits, except that
  every NaN counts as the same value, because Rust does not specify the bits of
  a computed NaN.
- `lit` is the number of pixels that are not black, or `-` for a data scenario.

A target reports a panic with a line that contains `PANIC`.

`compare.sh` prints `MATCH` or `DIFF` per line. It exits with 1 on a changed
field, a missing, extra or duplicate scenario, a missing or repeated `BEGIN` or
`END`, a wrong count, `ok=0`, a panic, a malformed line and an output without
scenarios, even if both files have the same fault. It ignores other lines, such
as emulator messages.

A scenario that is lost on both sides leaves two outputs that match. The optional
third argument is a file of required scenarios that catches this, one per line:

```text
line_a
aa_b floating-point
```

A second word, one of the five backend names, limits the line to outputs of that
backend. `compare.sh` also prints `DIFF` for a required name that the host output
does not have, for an unknown second word and for a file that names nothing.
Without the third argument no name is required.

## Expected values

Expected values are never stored. They come from the host program, built from
the same commit with the same backend as the target. A drawing fix therefore
changes both sides and does not break the comparison. A difference is a finding
about the library or a toolchain, to be explained and not to be hidden by
accepting two values.

## What a pass means

A match says that the emulated processor computed the same results as the host.
**It is not an on-board result**: it says nothing about timing, about a real
board's memory limits, or about display drivers.

## Adding a scenario

Add an entry to `SCENARIOS` in the family's file under `src/scenarios/`:
`Scenario::draw("name", f)` with `fn f(fb: &mut FrameBuffer) -> bool`, or
`Scenario::data("name", f)` with `fn f(sum: &mut DataSum) -> bool`. `lib.rs`
does not change.

- Names use `a-z`, `0-9` and `_`, and are unique over all families.
- Pass the fixed inputs through `core::hint::black_box`. Otherwise the compiler
  may compute the result while building, and the target only prints it.
- Do not use `std` or `alloc`. The frame is black when a scenario starts.
- `cargo test` fails if a scenario returns `false`, draws nothing or adds no
  value.
- Add the name to `scenarios.txt`, on its own line. If the scenario exists with
  one backend only, write the backend after it, as for the `aa_` lines.

`scenarios.txt` catches a scenario that disappears from the library, and so from
both outputs. `an385/check.sh`, `an385-v7m/check.sh`, `riscv-virt/check.sh` and
`riscv-virt-imc/check.sh` hand it to `compare.sh` for every backend, and also
fail if the host drew a frame with `lit=0`. After removing or renaming a
scenario, change its line too. `cargo test` fails if the list and the registry
differ; it checks the backend it is built with, so run it with another backend
after adding a scenario that exists only there. The list has no comments:
`compare.sh` would read one as a name.
