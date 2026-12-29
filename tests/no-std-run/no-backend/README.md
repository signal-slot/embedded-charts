# Charts without a maths backend

embedded-charts also builds with none of `floating-point`, `libm-math`,
`fixed-point`, `integer-math` and `cordic-math`, and then uses a built-in
fallback. This check draws 20 charts that way on the host and on an emulated
processor, and compares the two.

```bash
tests/no-std-run/no-backend/check.sh      # the comparison
tests/no-std-run/no-backend/selftest.sh   # proves that check.sh can fail
```

The image is thumbv6m-none-eabi (Cortex-M0) code, run on QEMU's mps2-an385,
which is a **Cortex-M3 running Cortex-M0 code**, not a Cortex-M0. Nothing here
runs on hardware, and no time or memory use is measured. The image has no
global allocator.

Needs `qemu-system-arm` (or `QEMU=<path>`) and the Rust target
thumbv6m-none-eabi.

## What is compared

Each scenario draws into a 160x120 RGB565 frame (38400 bytes; the board has
room for all of it, so there are no bands) and prints one line:

```text
RUN name=<name> ok=<0|1> sum=<FNV-1a of the pixels> lit=<pixels not black>
```

The host program is built and run in the same `check.sh` run; no checksum is
stored. A scenario must also succeed and light at least one pixel.

Scenarios: line (filled), smoothed line, curve, vertical and horizontal bars,
stacked bars, stacked lines, pie, donut, scatter (sized by square root), the
three gauge types each with the default zones and with
`clear_threshold_zones()` (white needle), heatmap, box plot, error bars, and a
line chart with axes, grid and legend (black text is turned white to show).

`check.sh` first reads `cargo tree -f '{lib} {f}'` for the host and the target
and fails if embedded-charts has a backend, `std` or `no_std` enabled. `src/lib.rs`
does not compile with a backend either. It deletes the two programs before
building them, so that one left by an earlier build is never run.

Exit status: 0 all lines match, 1 a difference or a failure (`DIFF` lines), 2 a
tool is missing or the build failed.

## Changing it

- A new scenario goes into the list in `src/scenarios.rs` and into `required`
  in `check.sh`.
- The builds use `--locked`: after a change of the root crate's version or
  dependencies, update `Cargo.lock` here (`cargo generate-lockfile`).

Known differences from the builds with a backend, which this check does not
compare, are in [`../findings/no-backend.md`](../findings/no-backend.md).
