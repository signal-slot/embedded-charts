# sweep-view

Compares generated axes, grids, legends, dashboards and interaction sequences
between the host and two emulated processors, for all five maths backends. The
scenarios of `tests/no-std-run` have fixed inputs; this crate looks for
differences with many generated ones. It is standalone and uses none of the
files next to it.

| Machine | Code | Output and exit |
|---|---|---|
| host | this machine's target, library built without `std` | stdout |
| QEMU `mps2-an385` | `thumbv6m-none-eabi`; the emulated processor is a **Cortex-M3 running Cortex-M0 code** | semihosting |
| QEMU riscv32 `virt`, `-bios none` | `riscv32imac-unknown-none-elf` | UART and test device |

**An emulator pass is not an on-board result**, and its run time is not a
measurement of the library.

## Running

```sh
./check.sh                             # all five backends, both machines
./check.sh fixed-point libm-math       # only these backends
./check.sh --self-test                 # prove that the check finds faults
./check.sh --help                      # options and exit status
cargo test --no-default-features --features fixed-point    # the generator itself
```

`check.sh` builds the host program and both images from the same sources and
compares every line. Nothing is stored or tolerated: a difference keeps the
check red until its cause is fixed. It exits with 1 on

- a different line (`DIFF`), or one that only one side has (`MISSING`, `EXTRA`),
- a panic, a fault or any other failed run (`FAILED`, with the case it was in),
- a run of host or emulator that takes longer than 60 s (`TIMEOUT`, `--timeout`),
- fewer than 200 cases, or an incomplete or wrongly counted output.

`--self-test` builds images with the features `fault-sum`, `fault-missing`,
`fault-panic` and `fault-hang`, which are off by default, and expects the check
to fail with the message of that fault on both machines.

On 4 cores a first check took under 4 minutes and one after a source change under
2, nearly all of it compiling; the runs take 1 to 3 s per backend. All backends share `target/`, so the
dependencies are compiled once. Do not point
`CARGO_TARGET_DIR` at a directory that another checkout uses: cargo may take the
other one's programs for these. The outputs of the last check are in
`target/results/<backend>/`.

Needed are the Rust targets `thumbv6m-none-eabi` and
`riscv32imac-unknown-none-elf`, `qemu-system-arm` and `qemu-system-riscv32`
(tried: 8.2.2).

`qemu-system-riscv32` is taken from `$QEMU_RISCV32` (or `$QEMU_SYSTEM_RISCV32`),
then `PATH`, then a copy unpacked in `$CONNECTED_DEPS_DIR/qemu-riscv32/root`
(without that variable: in `$CARGO_TARGET_DIR` or `target/`). One counts only
if it runs and has the `virt` machine; a variable that names one that does not
is an error. If none is there, the script unpacks the package into that directory, which needs no root
(about 60 MB to download).
Ubuntu 26.04 has the program in the package `qemu-system-riscv`, older
releases such as 24.04 in `qemu-system-misc`.
It asks for the first and then for the second.

## Output

```text
BACKEND FixedPointBackend
axis_f32 000 ok sum=0123abcd lit=482
...
END cases=688
```

A line has the family, the case number, the result, a checksum and the number of
lit pixels (`-` if the family does not draw). `err` means that the library
returned an error, which must be the same on both sides too. The checksum is
FNV-1a over the bits of the returned values, the tick label texts and the
128x64 Rgb565 frame. The frame starts in a colour that no case draws with, and a
pixel of any other colour counts as lit, so black labels show.

| Family | Cases | Content |
|---|---|---|
| `axis_f32`, `axis_i32` | 96, 48 | `LinearAxis`: range, tick count, minor ticks, style, side; ticks, labels, mapping both ways, drawing |
| `ticks_log` | 32 | `LogTickGenerator`: range, base, limit |
| `nice_range` | 48 | `calculate_nice_range` and the ticks over the result |
| `grid` | 80 | `GridSystem` with linear, custom and tick-based grids, `ChartRenderer::draw_grid` |
| `grid_axes` | 48 | grid lines at the ticks of two axes |
| `legend` | 96 | standard and default legend: entries, markers, labels, styles, position, layout |
| `dashboard` | 80 | `SimpleDashboard` with a line chart, often with axes, in each cell |
| `cells` | 48 | cell rectangles: spans, positions outside, spacing that does not fit, presets |
| `interact` | 112 | 4 to 16 zoom, pan, reset and nearest-point calls on one `DataViewport`, with highlights |

The inputs come from an integer generator (`src/rng.rs`) with the fixed seed
`SEED`. They depend only on the seed, the family and the case number. To look
into a case, call its function in a host test with `Rng::new(family, number)`.

## Limits of the generated inputs

Two known faults of the library behave the same on host and target and are left
out, because one of them would only stop the sweep:

- `ChartRenderer::draw_grid` never returns for a spacing of 0. The spacing is 1
  to 40 pixels in both directions here, in areas of at most 128x64.
- `calculate_nice_range` can return an upper limit below the data under
  `fixed-point`, `integer-math` and `cordic-math`. `nice_range` therefore uses
  - 4 to 12 ticks and a rough step (range divided by ticks) between 1 and 10,
  - data that ends 0.6 to 0.9 of a step after a tick,
  - a minimum that is 0 to 0.25 times the maximum, or -20 to -0.1.

  With these every backend returns a range around the data; a host test checks
  5000 inputs.

Other limits:

- No NaN and no infinity, and no `-0.0` as an input: a zero is always `0.0`. The
  sign of a zero result and the bits of a NaN are known to differ elsewhere.
- Axis limits lie within ±4,000,000 with a width of at least 1/1000 of the larger
  magnitude (`axis_i32`: at least 1). Logarithmic ranges start at 0.01 to 10.
- Data points of `interact` lie inside the full range.
