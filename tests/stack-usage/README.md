# stack-usage

Measures, without a board, how much stack embedded-charts needs to draw the
three scenarios that were measured on an NXP FRDM-MCXA153 (Cortex-M33 without
FPU, 24 KiB RAM). It is a replica of the board harness
`hardware/frdm-mcxa153/src/main.rs`: the same scenarios, frame buffer and
stack painting, built the same way, but run on QEMU.

```sh
scripts/stack_usage.sh                # build, run, print the table
scripts/stack_usage.sh --max 4096     # also fail if a scenario needs > 4096 B beyond its series
scripts/stack_usage.sh --frames 10    # also list the 10 largest stack frames
```

## What is measured

Each scenario builds a `StaticDataSeries<Point2D, 256>` (2092 bytes) on its
own stack, builds the chart with its builder and calls `draw` once into a
128x64 one-bit frame buffer (an SSD1306-sized `DrawTarget`):

| Scenario | Chart |
|---|---|
| `line32` | `LineChart::builder().line_color(BinaryColor::On)`, 32 points |
| `bar6` | `BarChart::builder().bar_width(BarWidth::Fixed(12))`, 6 bars |
| `pie5` | `PieChart::builder().radius(28)`, 5 slices |

The script prints, for each scenario, the peak stack (bytes below the
caller's stack pointer that the call to the scenario function touched) and
that value minus the 2092-byte series, i.e. what the library itself needs.
It also prints an FNV-1a hash of the frame buffer and the number of lit
pixels, the same values the board harness prints, so a change that alters
the rendering shows up next to the stack numbers.

## Method

Stack painting on an emulated Cortex-M33:

- `tests/stack-usage` is a standalone `no_std` binary crate (own
  `[workspace]`, own `Cargo.lock`, like `tests/no-alloc-link`). It depends on
  embedded-charts by path with `default-features = false` and
  `features = ["no_std", "line", "bar", "pie"]` and has no global allocator.
- Built for `thumbv8m.main-none-eabi` with the board's profile: release,
  `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`.
- Run on QEMU `qemu-system-arm -machine mps2-an505 -cpu cortex-m33`, code
  at 0x10000000 and RAM at 0x38000000 (secure aliases; see `memory.x`).
  RAM is 64 KiB rather than the board's 24 KiB so that a regression is
  measured instead of crashing.
- Before each scenario the firmware fills the free stack (from `__sheap` up
  to just below the stack pointer) with `0xA5A5A5A5`, with interrupts off;
  after the scenario it scans upward from `__sheap` for the first word that
  changed. Results go out over semihosting; `debug::exit` ends QEMU.
- Unlike the board, SysTick is not enabled (QEMU cycle counts mean nothing).
  On the board a SysTick exception frame can land in the measured region,
  so board numbers can be a few dozen bytes higher. At the baseline commit
  QEMU and the board agree to the byte.

Painting measures the stack the run actually used, which is what the board
reports. It is not a static worst-case bound: a path the scenario does not
take (another chart option, an error path) is not covered.

`--frames N` adds a static view: the size of each function's stack frame,
read from the `push`/`sub sp` instructions of its prologue in the
disassembly (`llvm-objdump` from `rustup component add llvm-tools`). With
LTO the chart's `draw` is inlined into the scenario functions, so their
frames contain the series, the chart and every temporary of the draw path.

### Tools

`scripts/stack_usage.sh` installs the `thumbv8m.main-none-eabi` target with
rustup if it is missing and looks for QEMU in this order:

1. `$QEMU_SYSTEM_ARM`;
2. `qemu-system-arm` on `PATH` (it must have the `mps2-an505` machine);
3. a copy unpacked into `<deps>/qemu-debs/root`, where `<deps>` is
   `$STACK_USAGE_DEPS_DIR`, else `$CONNECTED_DEPS_DIR`, else
   `target/stack-usage-deps` in the repository. If no copy is there, the
   script fetches `qemu-system-arm` and the libraries it needs that are not
   installed with `apt-get download` and unpacks them with `dpkg -x`. This
   needs no root but only works on Debian/Ubuntu. Elsewhere, install QEMU
   6 or newer and put it on `PATH` or in `$QEMU_SYSTEM_ARM`.

## Baseline

Measured on commit `0fa795b` (main, embedded-charts 0.4.0 plus the board
crates) with rustc 1.100.1 (20ddd0171 2026-11-25), cortex-m-rt 0.7.7,
heapless 0.9.4, embedded-graphics 0.8.2, QEMU 8.2.2 (Ubuntu
1:8.2.2+ds-0ubuntu1.20), on 2026-12-13:

| Scenario | Peak stack (bytes) | Beyond the 2092-byte series (bytes) | Frame FNV-1a | Lit pixels | Board (bytes) |
|---|---:|---:|---|---:|---:|
| line32: line chart, 32 points | 17740 | 15648 | 0072c9ca | 371 | 17,740 |
| bar6: bar chart, 6 bars, BarWidth::Fixed(12) | 18716 | 16624 | 20baa026 | 1788 | 18,716 |
| pie5: pie chart, 5 slices, radius 28 | 11148 | 9056 | 56d98751 | 1498 | 11,148 |

`size_of` on the target: `StaticDataSeries<Point2D, 256>` 2092,
`LineChart<BinaryColor>` 1008, `BarChart<BinaryColor>` 148,
`PieChart<BinaryColor>` 160.

### After

Measured with `scripts/stack_usage.sh` on commit `e529bba` (main with the
stack and span changes), rustc 1.100.1 (20ddd0171 2026-11-25), QEMU 8.2.2 (Ubuntu
1:8.2.2+ds-0ubuntu1.20), on 2026-12-15:

| Scenario | Peak stack, before (bytes) | Peak stack, after (bytes) | Beyond the series, before | Beyond the series, after | Frame FNV-1a (after) | Lit pixels (after) |
|---|---:|---:|---:|---:|---|---:|
| line32: line chart, 32 points | 17740 | 3628 | 15648 | 1536 | 0072c9ca | 371 |
| bar6: bar chart, 6 bars, BarWidth::Fixed(12) | 18716 | 2360 | 16624 | 268 | 20baa026 | 1788 |
| pie5: pie chart, 5 slices, radius 28 | 11148 | 3672 | 9056 | 1580 | 1d158da2 | 1521 |

All three are under 4096 bytes beyond the series. The pie hash and lit
count changed from the baseline (`56d98751`, 1498) because the pie is now
filled as spans and the disc is exactly the pixels within radius + 0.5
(see the changelog); line and bar are pixel-identical. The "Board" column
of the baseline table holds the numbers measured on the board at 0.4.0;
no board was measured after the changes.

### Where it goes (baseline)

Frames from `--frames`, and the call chain that sets each peak. The frames
on the chain add up to the painted peak but for 36 bytes, which go to the
copy routine `Vec::clone` calls (`__aeabi_memcpy4`):

| Function | Frame (bytes) |
|---|---:|
| `draw_bars` (series + `BarChart` build + inlined `BarChart::draw`) | 12424 |
| `draw_line` (series + `LineChart` build + inlined `LineChart::draw`) | 11448 |
| `draw_pie` (series + `PieChart` build + inlined `PieChart::draw`) | 9032 |
| `StaticDataSeries<Point2D, 256>::bounds` | 4176 |
| `heapless::Vec<Point2D, 256>::clone` | 2080 |

- `line32`: `draw_line` 11448 → `StaticDataSeries::bounds` 4176 →
  `Vec::clone` 2080 → copy 36 = 17740.
- `bar6`: `draw_bars` 12424 → `bounds` 4176 → `Vec::clone` 2080 →
  copy 36 = 18716.
- `pie5`: `draw_pie` 9032 → `Vec::clone` 2080 → copy 36 = 11148 (the pie
  draw calls `iter()` on the series, which clones it, without `bounds`).

`StaticDataSeries::bounds` calls `calculate_bounds(self.iter())`, and
`DataSeries::iter()` for `StaticDataSeries` clones the whole 2 KiB point
vector into the iterator (`src/data/series.rs`); the clone is built in
`Vec::clone`'s own frame and then copied out, so one `bounds()` call costs
about 6.3 KiB of stack. Without that, the draw frames alone (frame minus
the series) are still 9356 bytes (line), 10332 (bar) and 6940 (pie); see
the known temporaries in `src/chart/line.rs` (`Vec<Point, 512>`,
`data.clone()`, the anti-aliasing `Vec<(f32, f32), 256>`), `src/chart/bar.rs`
(`Vec<Rectangle, 256>`) and `src/chart/pie.rs` (`self.clone()` of the chart,
`iter()` copies of the series).
