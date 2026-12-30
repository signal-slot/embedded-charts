# Finding: a one-pixel line opens more display windows than it needs

**State:** open on main (`d2af754`). [`line-runs.patch`](line-runs.patch) is not
applied, because `src/` is held by other work. It needs
[`line-stack.patch`](../line-stack/) first.

A display without a frame buffer sets an address window before pixels are sent.
With `line-stack.patch`, a line chart of width 1 sends each segment as one
`draw_iter` call. `mipidsi` joins neighbouring pixels of such a call only from left
to right and from row to row downwards. Other drivers, for example the one in
`hardware/frdm-mcxa153/src/shield/st7789.rs`, open a window for every pixel. This
patch sends each horizontal or vertical run of a segment with one `fill_solid` call.

Address windows on a simulated ST7789, line area 240x100, `floating-point`:

| Data, line width 1 | `mipidsi` 0.10 | With the patch | One window per pixel | With the patch |
|---|--:|--:|--:|--:|
| flat, 32 points, one outlier | 193 | **104** | 450 | **104** |
| steep, 16 points of a pulse | 459 | **127** | 835 | **127** |
| noisy, 64 random points | 1,255 | **292** | 2,215 | **292** |
| wave, 48 points | 448 | **264** | 656 | **264** |
| random walk, 120 points | 523 | **334** | 745 | **334** |
| close to 45 degrees, 6 points (worst case) | 236 | **214** | 266 | **214** |

One window costs 7 bus transactions and 11 bytes, plus 2 bytes for each pixel. The
picture is the same in every row, with all five maths backends.

## Limits

- **These figures come from a simulated bus, and the stack and instruction figures
  below from QEMU. Nothing ran on a board.** They are not times.
- **Lines of width 2 and more do not change**, and neither do anti-aliased lines. The
  example `examples/boards/rp2040-st7789` draws its line with width 2, so it gains
  nothing.
- **A chart drawn into a frame buffer pays more instructions** than with
  `line-stack.patch` alone, see [Costs](#costs). Its bus traffic does not change. The
  FRDM shield draws this way.
- **The `draw=` checksum of `hardware/chart-bench` changes**, because it covers the
  drawing calls. The picture checksum `fnv=` does not:

  | Command | `draw=` before | `draw=` after | `fnv=` |
  |---|---|---|---|
  | `line32`, `frdm-mcxa153` | `144dd561` | `7980d4f2` | `0072c9ca`, unchanged |
  | `line48`, `m5stack-core-basic` | `ebb77cfe` | `60faf88e` | none |

  So the firmware and the host reference must come from the same commit, and **the
  patch must not land between flashing a board and comparing its output**.
  `hardware/README.md` and `hardware/camera-check/render/README.md` quote the old
  values; correct them when the patch lands.
- **Not tested with `line-joints.patch`** or with the full set of library patches.
  It was tested on main plus `line-stack.patch` only. A patch that rewrites
  `draw_polyline` needs the manual step that the README of `line-stack` describes.

- **One comment becomes out of date.** `dashboard_line_panels_draw_calls` in
  `tests/chart_draw_call_counts.rs` says that `LineChart` draws its line through
  `draw_iter`. With the patch that holds only for lines of width 2 and more. The test
  itself passes; correct the comment when the patch lands.

## The patch

`draw_thin_segment` in `src/chart/line.rs` steps along the segment as before. It
remembers where the run began, and fills it when the line moves to the next row or
column. A segment needs one call per row or column of its shorter side. No public
API change, no `alloc`, no frame buffer.

It also changes tests that describe the drawing calls:

| Test | Change |
|---|---|
| `everyday_data.rs` | its helper joins runs to segments; the number and place of the vertices are checked as before |
| `line_thin_segments.rs` (from `line-stack.patch`) | compares the sorted pixels, and expects one `fill_solid` per row or column of the shorter side |
| six files with draw-call counts | new counts, below |

Measured calls / `draw_iter` pixels. "Limit" is the new value in the test:

| Test | Without | With | Limit |
|---|--:|--:|--:|
| `board_draw_calls`: `line_32_points_128x64_binary` | 31 / 214 | 121 / 0 | 133 / 0 |
| `board_draw_calls`: `line_48_points_320x240_rgb565` | 47 / 1,367 | 326 / 0 | 359 / 0 |
| `chart_draw_call_counts`: `curve_draw_calls` | 56 / 165 | 126 / 0 | 126 / 0 |
| `chart_draw_call_counts`: `line_axes_grid_legend_draw_calls` | 88 / 1,078 | 350 / 382 | 350 / 390 |
| `chart_draw_call_counts`: `dashboard_two_panels_draw_calls` | 29 / 659 | 158 / 0 | 158 / 0 |
| `axes_grid_draw_calls`: `line_axes_grid_legend_draw_calls` | 69 / 523 | 162 / 263 | 175 / 330 |

Exact counts, in the order in which each test writes them:

| Test | Without | With |
|---|---|---|
| `curve_backends_draw_calls`: `CUBIC_PINS`, all backends | (56, 172, 0, 0, 0, 0) | (0, 0, 0, 0, 133, 172) |
| `smoothed_fill_draw_calls`: `EXPECT_BIN` | (196, 2724, 0, 0) | (108, 2437, 181, 0) |
| `smoothed_fill_draw_calls`: `EXPECT_RGB` | (388, 34926, 0, 0) | (300, 33882, 364, 0) |
| `smoothed_line_draw_calls`: 128x64 | [248, 653, 0, 0, 0, 0] | [0, 0, 0, 0, 342, 653] |
| `smoothed_line_draw_calls`: 320x240 | [248, 2247, 0, 0, 0, 0] | [0, 0, 0, 0, 542, 2247] |

More calls are not more windows: a `draw_iter` call needs one window or many, a
`fill_solid` call needs one.

## Costs

**Stack**, `scripts/stack_usage.sh`, QEMU `mps2-an505` (Cortex-M33), in bytes. The
script passes; the other twelve scenarios and all checksums stay the same.

| Scenario | `line-stack.patch` | With this patch |
|---|--:|--:|
| `line32` (limit 3,700) | 3,384 | **3,392** |
| `smooth_line_bw` | 4,032 | 4,032 |
| `smooth_line_565` | 4,104 | 4,104 |

**Instructions and flash** were measured by the study that proposed this change, on
`c2be35f` with other data sets than the table at the top. They were not measured
again, and `check.sh` does not cover them. Instructions of Cortex-M0 code on QEMU's
Cortex-M3:

| Target | Data | main | `line-stack.patch` | With this patch |
|---|---|--:|--:|--:|
| ST7789 through `mipidsi` | flat | 506,800 | 477,200 | 217,680 |
| | steep | 1,985,640 | 1,954,000 | 528,600 |
| | noisy | 2,568,080 | 2,495,560 | 741,320 |
| plain frame buffer | flat | 116,000 | 88,960 | 99,000 |
| | steep | 129,800 | 87,040 | **142,080** |
| | noisy | 289,240 | 212,160 | 274,560 |
| | close to 45 degrees | 27,720 | 18,280 | **55,360** |

In a frame buffer, steep lines and lines close to 45 degrees need more than on main.
The FRDM image has 24,260 bytes of text and data with `line-stack.patch` and 24,176
with this patch too.

## Applying it

```sh
git apply tests/no-std-run/findings/line-stack/line-stack.patch
git apply tests/no-std-run/findings/line-runs/line-runs.patch
```

Commit the first patch before the second: each has its own commit message. The one
for this patch is at the top of the patch file and ends in its changelog entry.

The self-test of `line-stack/check.sh` damages lines that this patch changes, so do
not merge the two patches into one file.

## Check

```sh
./check.sh               # floating-point, about 20 seconds on four cores
./check.sh all           # all five backends, about a minute
./check.sh --self-test   # damages the patch in five ways, about a minute
./check.sh --tree <dir>  # another checkout of the library
```

It applies both patches to a scratch copy and runs the eight changed test files. It
also draws the six data sets at widths 1 and 2 without and with this patch, through
`mipidsi` and through a driver that opens a window for every pixel, and compares the
windows and the pictures that arrive in the panel's memory. It needs `TMPDIR` and,
the first time, the network for `mipidsi`.

| Status | Meaning |
|---|---|
| 0 | the tests pass, the windows fall, no picture changes; or the library contains the change already (`LANDED`) |
| 1 | one of these is not so |
| 2 | wrong usage, or a tool is missing |
| 3 | a patch does not apply, or a build failed |

`LANDED` is also printed if the patch no longer applies but lines one pixel wide are
drawn as runs, so a landing with other text is recognised. In a library without
`tests/everyday_data.rs`, which is newer than `line-stack`, the check says `SKIP` and
leaves that part of the patch out.

The self-test loses pixels, sends single pixels again, puts back an old limit (status
1 each), changes a context line and removes the part for `src/` (status 3 each).

## Tests with both patches

main at `d2af754`, rustc 1.101.0:

| Check | Result |
|---|---|
| `cargo test` | 3,358 passed |
| `cargo test --all-features` | 4,976 passed |
| fmt, clippy with `-D warnings`, `cargo +1.88.0 check --all-features` | pass |
| thumbv6m-none-eabi build with `no_std,basic-charts` | passes |
| tests with `basic-charts` and `floating-point` / `libm-math` alone | 2,886 / 2,874 passed |
| the same with `fixed-point` / `integer-math` / `cordic-math` | 2,900 / 2,884 / 2,917 passed |
| `scripts/stack_usage.sh` | passes |
| the emulator scenarios of `../../an385`, 129 with `floating-point` and 119 with `integer-math` | the same lines as with `line-stack.patch` alone |
| `cargo test` in `hardware/chart-bench` | 104 passed |
