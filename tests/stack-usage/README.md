# stack-usage

Measures, without a board, how much stack embedded-charts needs to draw the
three scenarios that were measured on an NXP FRDM-MCXA153 (Cortex-M33 without
FPU, 24 KiB RAM). It is a replica of the board harness
`hardware/frdm-mcxa153/src/main.rs`: the same scenarios, frame buffer and
stack painting, built the same way, but run on QEMU.

```sh
scripts/stack_usage.sh                # build, run, print the table
scripts/stack_usage.sh --max 4096     # also fail if line32/bar6/pie5 need > 4096 B beyond the series
scripts/stack_usage.sh --max-paths 4096  # the same for the anti-aliased and smoothed paths
scripts/stack_usage.sh --frames 10    # also list the 10 largest stack frames
```

The table lists every scenario with its status (`ok=true`/`ok=false`), peak
stack, stack beyond the series, frame FNV-1a, lit pixels and, for line32,
bar6 and pie5, the 0.4.0 reference `stack/FNV` (the "before" numbers
below); the other rows show `-`. The script fails when one of those three
rows has a different FNV or a higher peak stack than its reference. The bar
picture changed when bars began to start at zero, so the bar6 reference FNV
is newer than 0.4.0; `20baa026` and 1788 lit below are earlier measurements
of the old picture.

The reference stack values are for stable Rust. With 1.88.0 the scenarios
run, but `scripts/stack_usage.sh` exits 1: line32 (3736 bytes measured,
reference 3700) and pie5 (3616 measured, reference 3424) are above their
references.

Output on the tip (abbreviated):

```text
| Scenario | OK | Peak stack (bytes) | ... | Frame FNV-1a | Lit pixels | Reference (0.4.0) stack/FNV |
| line32: line chart, 32 points | ok=true | 3684 | 1592 | 0072c9ca | 371 | 3700/0072c9ca |
| bar6: bar chart, 6 bars, BarWidth::Fixed(12) | ok=true | 2256 | 164 | e7dd3be0 | 2244 | 2352/e7dd3be0 |
| pie5: pie chart, 5 slices, radius 28 | ok=true | 3360 | 1268 | 1d158da2 | 1521 | 3424/1d158da2 |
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

The bar6 row is an earlier measurement: the bar picture changed when bars
began to start at zero.

### After

Measured with `scripts/stack_usage.sh` on commit `7171b38` (main with the
stack and span changes), rustc 1.100.1 (20ddd0171 2026-11-25), QEMU 8.2.2 (Ubuntu
1:8.2.2+ds-0ubuntu1.20), on 2026-12-20:

| Scenario | Peak stack, before (bytes) | Peak stack, after (bytes) | Beyond the series, before | Beyond the series, after | Frame FNV-1a (after) | Lit pixels (after) |
|---|---:|---:|---:|---:|---|---:|
| line32: line chart, 32 points | 17740 | 3684 | 15648 | 1592 | 0072c9ca | 371 |
| bar6: bar chart, 6 bars, BarWidth::Fixed(12) | 18716 | 2232 | 16624 | 140 | 20baa026 | 1788 |
| pie5: pie chart, 5 slices, radius 28 | 11148 | 3360 | 9056 | 1268 | 1d158da2 | 1521 |

All three are under 4096 bytes beyond the series. The pie hash and lit
count changed from the baseline (`56d98751`, 1498) because the pie is now
filled as spans and the disc is exactly the pixels within radius + 0.5
(see the changelog); line and bar are pixel-identical. The "Board" column
of the baseline table holds the numbers measured on the board at 0.4.0;
no board was measured after the changes. The bar6 numbers in this section
are earlier measurements too: the bar picture changed when bars began to
start at zero.

Note on the rows of this table against the first "After" run
(commit `e529bba`, which measured line32/bar6/pie5 at 3700/2352/3424
bytes): the frame hashes are unchanged (`0072c9ca`, `20baa026`,
`1d158da2`), line32 is 16 bytes and pie5 64 bytes lower, and bar6 is
120 bytes lower than that run (2232 vs 2352), re-measured with
`scripts/stack_usage.sh` on QEMU 8.2.2. In between, `b158abd` ("fix(bar):
clip bars to the draw area and skip non-finite values") had rewritten the
position arithmetic of `BarChart::draw_bars` (i64 positions, per-bar
clipping, saturating sums), which `BarChart` inlines into the scenario
function, and raised bar6 by 32 bytes to 2384; the notes below say how
it came down. Bar output is pixel-identical throughout.

bar6 then came down to 2232 bytes (fnv `20baa026`, 1788 lit), from 2384 on the
tip before the change below, re-measured with
`scripts/stack_usage.sh` on QEMU 8.2.2 on 2026-12-20; the row in the
table above has the new number. `BarChart::draw_bar` now fills each bar
with `target.fill_solid(&bar_rect, color)` instead of drawing a fill-only
`Styled<Rectangle, PrimitiveStyle>`. For that style embedded-graphics
makes exactly the same single `fill_solid` call, on the same rectangle
(the fill area of a style with no stroke is the rectangle itself), so the
draw calls and pixels do not change. The 144-byte `Styled::draw` frame
is gone from the call chain under `draw_bars` (callee chain 176 → 32
bytes), and so is the `Styled` value in the inlined frame. That frame
went from 2208 to 2200 bytes, so the peak went from 2208 + 176 = 2384
to 2200 + 32 = 2232. The `b158abd` clipping and NaN handling are
unchanged. Bordered bars still draw their stroke through `Styled`, which
none of these scenarios uses. Marking `normalize` `#[inline(never)]`
(2368 bytes) or moving the per-bar rectangle and clipping into an
out-of-line helper (also 2368) saved less, so neither is kept.

### Where it goes (tip)

`scripts/stack_usage.sh --frames 6` on the tip (QEMU 8.2.2), main build.
The series is no longer inside these frames; the bar frame is the one
that moved with the cold-path split and the `fill_solid` change:

| Frame (bytes) | Function |
|---:|---|
| 3280 | `stack_usage::draw_line` |
| 3272 | `stack_usage::draw_pie` |
| 2200 | `stack_usage::draw_bars` |
| 1080 | `stack_usage::__cortex_m_rt_main` |

bar6 (2256 B): `draw_bars` 2200 + 56 for the call chain below it. The
listing under "(baseline)" is the 0.4.0 state, kept for comparison.

### Where it goes (baseline, 0.4.0)

This section describes the 0.4.0 build, not the tip: the temporaries named
below (`Vec<Point, 512>`, the 2088-byte series `iter` copy and similar) are
gone from the tip; see "Where it goes (tip)" above and the after sections.
Frames from `--frames 6`, and the call chain that sets each peak. The frames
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
the 0.4.0 temporaries in `src/chart/line.rs` (`Vec<Point, 512>`,
`data.clone()`, the anti-aliasing `Vec<(f32, f32), 256>`), `src/chart/bar.rs`
(`Vec<Rectangle, 256>`) and `src/chart/pie.rs` (`self.clone()` of the chart,
`iter()` copies of the series). On the tip the smoothed line draws while
iterating (no `Vec<Point, 512>`), the pie seams no longer use
`Vec<Seam, 16>` and the series `iter` copy is gone; see the after sections.

## Anti-aliased and smoothed paths (before)

Scenarios for the draw paths the three board scenarios do not take: the
anti-aliased renderers in `src/render/aa.rs` (line, pie, donut, scatter
markers through `anti_alias(background)`) and `LineChart::draw_smoothed`.
Each runs in two frames: `_bw` is the 128x64 `BinaryColor` frame of the
base scenarios, `_565` a 320x240 `Rgb565` frame (one `u16` per pixel;
`fnv` hashes each pixel as two little-endian bytes, `lit` counts the
pixels that are not black). Each builds its own
`StaticDataSeries<Point2D, 256>`, as the base scenarios do.

| Scenario | Chart |
|---|---|
| `aa_line` | line32 data, `line_width(2)`, `.anti_alias(background)`, not smoothed |
| `aa_pie` | pie5 data, `radius(28)` (`_bw`) / `radius(100)` (`_565`), `.anti_alias(background)` |
| `aa_donut` | the same with `.donut(14)` / `.donut(50)` |
| `aa_scatter` | line32 points, `PointShape::Circle`, `point_size(6)`, a 1-pixel `point_border`, `.anti_alias(background)` |
| `smooth_line` | line32 data, `.smooth(true)`, default 8 subdivisions, not anti-aliased |

The background is black: `BinaryColor::Off` and `Rgb565::BLACK`, the
cleared frame. `BinaryColor` satisfies `AntiAlias::over`'s bounds in
embedded-graphics 0.8 (`From<BinaryColor> for Rgb888` maps Off/On to
black/white, `From<Rgb888> for BinaryColor` thresholds luma at 128), so
the `_bw` scenarios use `BinaryColor` itself. The `_bw` pie uses the
pie5 colors (On/Off alternating); no `background_color` is set, as in
pie5, so the donut hole is the library's default white fill, which is why
`aa_pie_565` and `aa_donut_565` light the same number of pixels.

How they are built and run:

- They live in `src/paths.rs`, compiled only with the crate's `paths`
  feature, which turns on embedded-charts' `anti-aliasing`, `scatter` and
  `donut`. That build runs only these ten. `anti-aliasing` adds a field
  to `LineChart` and `PieChart` (1008 → 1020 and 160 → 172 bytes) and a
  branch to their draw, which moved line32 from 3628 to 3924 bytes and
  pie5 from 3672 to 4248 when tried in one build; line32/bar6/pie5 are
  therefore still measured by the build without the feature, unchanged.
  `scripts/stack_usage.sh` builds both (the `paths` one into
  `target/paths`), runs both and prints one table of 13 rows. `--max`
  still limits line32/bar6/pie5 only (CI runs `--max 4096`, which
  all the paths rows now meet); `--max-paths <bytes>`
  limits the ten new rows. `--frames` lists the frames of each build.
- The 150 KiB `Rgb565` frame does not fit in the 64 KiB RAM region. It is
  a `.framebuffer` NOLOAD section in a `FBRAM` region at 0x38200000 (the
  next SSRAM of the mps2-an505, QEMU's `ssram-2`; see `memory.x`), zeroed
  by the firmware. RAM, the stack at its top and the painted region from
  `__sheap` up are as before.

Measured with `scripts/stack_usage.sh --frames 10` on commit `735cdf9` (main)
plus these scenarios, with the toolchain and QEMU of the baseline (rustc
1.100.1, cortex-m-rt 0.7.7, heapless 0.9.4, embedded-graphics 0.8.2, QEMU
8.2.2), on 2026-12-15:

| Scenario | Peak stack (bytes) | Beyond the 2092-byte series (bytes) | Frame FNV-1a | Lit pixels |
|---|---:|---:|---|---:|
| aa_line_bw | 3560 | 1468 | 278fc259 | 764 |
| aa_pie_bw | 4232 | 2140 | 81ade125 | 1481 |
| aa_donut_bw | 4232 | 2140 | e131f11a | 1718 |
| aa_scatter_bw | 7492 | 5400 | 86b455ad | 1024 |
| smooth_line_bw | 17124 | 15032 | bc2e3c8d | 403 |
| aa_line_565 | 3640 | 1548 | 634f33ac | 5681 |
| aa_pie_565 | 4256 | 2164 | 1ef6a096 | 31707 |
| aa_donut_565 | 4256 | 2164 | 439c716f | 31707 |
| aa_scatter_565 | 7572 | 5480 | faa2f9c5 | 1024 |
| smooth_line_565 | 17212 | 15120 | 50f4b05d | 2000 |

In the same run line32/bar6/pie5 measured 3628/2360/3672 bytes with
fnv 0072c9ca/20baa026/1d158da2 and lit 371/1788/1521, as on `735cdf9`
without these changes. The bar picture has since changed, when bars began to
start at zero. (The "After" table above has 3684/2232/3360, measured after the later
library changes; the hashes and lit counts are the same. Against 3628/2360/3672 line32 is 56 bytes higher, which is a
handful of temporaries more in the inlined draw path; bar6 is 128 bytes
lower (the bars are filled with `fill_solid`, see the note under "After")
and pie5 312 bytes lower.)

### Where it goes (before)

Frames from `--frames` of the `paths` build (`_bw`; the `_565` frames are
within 80 bytes) and the call chain that sets each peak. A scenario
function's frame holds the series (2092), the chart and whatever of
`draw` LTO inlined into it.

| Function | Frame (bytes) |
|---|---:|
| `LineChart::draw_smoothed` | 8368 |
| `draw_aa_scatter` (series + `ScatterChart` (1076) + inlined `ScatterChart::draw`) | 5368 |
| `CurveInterpolator::interpolate` | 5248 |
| `CurveInterpolator::linear_interpolation` (not on these chains) | 4192 |
| `draw_aa_pie` (series + `PieChart` + inlined `PieChart::draw` and `draw_slices_anti_aliased`) | 4056 |
| `draw_aa_line`, `draw_smooth_line` (series + `LineChart` (1020)) | 3168 |
| `<StaticDataSeries<Point2D, 256> as DataSeries>::iter` | 2088 |
| `<LineChart as Chart>::draw` (with `draw_aa_polyline_iter` inlined) | 304 |

- `smooth_line`: `draw_smooth_line` 3168 → `Chart::draw` 304 →
  `draw_smoothed` 8368 → `CurveInterpolator::interpolate` 5248 → copy
  36 = 17124. Almost all of it is the smoothing: `interpolate` builds a
  `heapless::Vec<Point2D, MAX_INTERPOLATED_POINTS>` (512 points, 4 KiB)
  in its own frame and returns it, and `draw_smoothed`'s frame holds the
  returned `ChartResult<Vec<..>>` and, apparently, the vector taken out of it while it
  draws (about 4 KiB each); together about 13.6 KiB of the 15 KiB beyond
  the series. Drawing while iterating the Catmull-Rom
  points would remove both.
- `aa_scatter`: `draw_aa_scatter` 5368 → `DataSeries::iter` 2088 → copy
  36 = 7492. The marker loop in `ScatterChart::draw_streaming` is generic
  over `S: DataSeries` and calls the trait's `iter()`, which for
  `StaticDataSeries` clones the whole 2 KiB point vector
  (`src/data/series.rs`), the copy line and pie no longer make. The rest
  is about 2.2 KiB of inlined draw temporaries in the scenario frame.
- `aa_pie` / `aa_donut`: `draw_aa_pie` 4056 → the span closure of
  `draw_slices_anti_aliased` 128 → the target's `fill_solid` 32 and a
  leaf = 4232. The scenario frame holds about 1.8 KiB beyond the series
  and the 172-byte chart: the inlined draw's temporaries, among them the
  `Vec<Wedge<C>, 16>` and the slice list. The donut costs nothing extra. pie5 (not anti-aliased) is 3672.
- `aa_line`: `draw_aa_line` 3168 → `Chart::draw` 304 → the per-pixel
  `coverage`/`blend` helpers and float routines 88 = 3560, less than
  line32 (3628). The anti-aliased polyline is streamed from the series
  and needs no buffer; its cost is draw calls, not stack.

## Anti-aliased and smoothed paths: before and after

Before is commit `6cb671b` (the parent of `6531b89`, the first fix), after
is the tip after the three fixes below; both measured with
`scripts/stack_usage.sh` on the same toolchain and QEMU 8.2.2, on 2026-12-20. The fixes: the smoothed line
streams its Catmull-Rom points instead of buffering them (`6531b89`), the
anti-aliased polyline is drawn as row spans (`3fec978`) through whichever
emitter needs fewer calls per row, the anti-aliased pie and donut draw
each row run with one `fill_contiguous` (`fbf3c31`) and find slice seams
with an integer pre-test instead of a `Vec<Seam, 16>`, anti-aliased
circles and scatter markers fill rectangles instead of single pixels
(`d032a35`), and the scatter and smoothed paths no longer clone the series
through `StaticDataSeries::iter`. The frame FNV-1a and lit pixels are the
same before and after in every row.

| Scenario | Stack before (bytes) | Stack after (bytes) | Frame FNV-1a | Lit pixels |
|---|---:|---:|---|---:|
| aa_line_bw | 3560 | 3584 | 278fc259 | 764 |
| aa_pie_bw | 4232 | 3800 | 81ade125 | 1481 |
| aa_donut_bw | 4232 | 3800 | e131f11a | 1718 |
| aa_scatter_bw | 7492 | 3848 | 86b455ad | 1024 |
| smooth_line_bw | 17124 | 4220 | bc2e3c8d | 403 |
| aa_line_565 | 3640 | 3664 | 634f33ac | 5681 |
| aa_pie_565 | 4256 | 3840 | 1ef6a096 | 31707 |
| aa_donut_565 | 4256 | 3840 | 439c716f | 31707 |
| aa_scatter_565 | 7572 | 3936 | faa2f9c5 | 1024 |
| smooth_line_565 | 17212 | 4316 | 50f4b05d | 2000 |

The base rows: line32 3628 → 3684, bar6 2360 → 2232, pie5 3672 → 3360
bytes; their hashes and lit pixels are unchanged (0072c9ca/371,
20baa026/1788, 1d158da2/1521). (These are the numbers of the "After"
table above; the bar picture has since changed, when bars began to start at
zero.) `draw_smoothed`'s frame went from 8368 to 264 bytes, and
`interpolate` (5248) and `linear_interpolation` (4192) are no longer
linked into the build. What is left on the smoothed path is the harness
frame of `draw_smooth_line` (series 2092 plus `LineChart` 1020) and about
1 KiB of draw calls below it (`draw_smoothed` about 272 bytes and the line
draw); the 2088-byte `StaticDataSeries::iter` copy is gone from both the
smoothed line and `aa_scatter` (7492/7572 → 3848/3936 B). The anti-aliased
line is 16/32 bytes above its first span version (3568/3632 B) because
merging rows into fewer calls added a few temporaries; the smoothed line
inherits them (4204/4284 → 4220/4316 B).

Draw calls on the host, counted by `tests/smoothed_line_draw_calls.rs`,
`tests/aa_line_draw_calls.rs`, `tests/aa_pie_scatter_draw_calls.rs`,
`tests/aa_coverage_rows_draw_calls.rs` and
`tests/smoothed_fill_draw_calls.rs` (calls / pixels; `di` = `draw_iter`,
`fc` = `fill_contiguous`, `fs` = `fill_solid`):

| Case | Before | After |
|---|---|---|
| smooth_line_bw (128x64) | 248 di / 653 px | 248 di / 653 px |
| smooth_line_565 (320x240) | 248 di / 2247 px | 248 di / 2247 px |
| aa_line_bw | 1114 di / 1114 px | 1 di / 2 px + 423 fc / 1111 px + 1 fs / 1 px (425 calls) |
| aa_line_565, width 2 | 5736 di / 5736 px | 5 di / 10 px + 1990 fc / 5721 px + 5 fs / 5 px (2000 calls) |
| aa_line_565, width 1 | 3881 di / 3881 px | 1981 fc / 3881 px |
| aa_pie_bw | 186 di / 320 px + 129 fs / 2241 px | 57 fc / 2561 px |
| aa_pie_565 | 679 di / 1145 px + 478 fs / 30580 px | 201 fc / 31725 px |
| aa_donut_bw | 200 di / 341 px + 143 fs / 2220 px | 57 fc / 2561 px |
| aa_donut_565 | 734 di / 1226 px + 533 fs / 30499 px | 201 fc / 31725 px |
| aa_scatter_bw (border) | 512 di / 896 px + 192 fs / 640 px | 128 fc / 1536 px |
| aa_scatter_565 (border) | 512 di / 896 px + 192 fs / 640 px | 128 fc / 1536 px |
| aa_scatter_565 (no border) | 320 di / 512 px + 128 fs / 512 px | 96 fc / 1024 px |

The smoothed line's counts did not change: it only stopped buffering, it
draws the same segments in the same order. The anti-aliased line goes
1114 → 425, 5736 → 2000 and 3881 → 1981 calls (bw, 565 width 2, 565
width 1), with no per-pixel `draw_iter` left in the width-1 line, and the
pie, donut and scatter markers 315 → 57, 1157 → 201, 343 → 57, 1267 →
201, 704 → 128 and 448 → 96. The smoothed area fill with an anti-aliased
line is one call lower in the two anti-aliased cases of
`tests/smoothed_fill_draw_calls.rs`.

Host timings (`benches/aa_smooth_draw.rs`) showed no measurable speed
change, so no speed-up is claimed: the gains are stack and draw calls.
