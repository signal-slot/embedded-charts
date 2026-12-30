# Finding: straight line strokes and area fills are sent pixel by pixel

**State:** open, last checked on main at `9f964bd`.
[`line-direct-fill.patch`](line-direct-fill.patch) is not applied, because
`src/chart/line.rs` is held by other work.

`LineChart` draws every segment, and every column of its area fill, as a styled
`Line` of embedded-graphics, which sends the pixels through
`DrawTarget::draw_iter`. A display without a frame buffer sets an address window
before pixels are sent, and some drivers open one for every pixel of `draw_iter`.
A horizontal or vertical segment, and a column of the fill, cover exactly one
rectangle, which one `fill_solid` call can send. `CurveChart` draws with the same
code.

[`PanelTarget`](../../../../src/dashboard/panel_target.rs) removes these pixels for
the user who wraps the display. The patch removes them when a chart is drawn
straight into the display.

Criterion c5 of plan 466 (error bars and charts in dashboard panels send no
axis-aligned line or fill pixel by pixel) needs this patch: the plan's acceptance
check found a `LineChart` in a panel still doing so, for flat data and for the
area fill.

## The patch

A private function `fill_axis_line` in `src/chart/line.rs` asks `axis_line_rect`
(`src/chart/axis_line.rs`) for the rectangle of a segment and fills it. It is used
for the segments of the polyline and the columns of the area fill. A sloped segment
is drawn as a styled `Line`, as before. No public API change, no `alloc`, no frame
buffer.

**Keep the helper `#[inline(never)]`.** In an earlier run, on a tip that needed
more stack, inlining it raised the `line32` row of `scripts/stack_usage.sh` above
its reference of 3,700 bytes, which the commit message records. At `9f964bd`,
`#[inline(always)]` stays below it, but needs more than the patch:

| Bytes of stack at `9f964bd` | Without | Patch | Patch, helper inlined |
|---|--:|--:|--:|
| `line32` (reference 3,700) | 3,644 | **3,652** | 3,668 |
| `smooth_line_bw` | 4,196 | 4,204 | 4,228 |
| `smooth_line_565` | 4,268 | 4,268 | 4,284 |

**Base.** The patch is made for `9f964bd`. The version made at `49c482c` stopped
applying with `7b66814`, which rewrote the area fill. The change of the area fill
was carried over by hand to the closure `fill_column`; the rest of the source
change is the same.

The patch also changes six tests. Five of them pin draw calls:

| Test | Change |
|---|---|
| `curve_backends_draw_calls` | new counts for all five backends |
| `dashboard_backends_draw_calls` | new counts; no single-pixel `draw_iter` call is left |
| `dashboard_panel_target_charts` | straight curves must send no run through `draw_iter`; a sloped shape is added so the wrapper is still used |
| `smoothed_fill_draw_calls` | new counts |
| `smoothed_line_draw_calls` | new counts |

The sixth, `line_gaps`, records into a target whose `fill_solid` drops huge
backgrounds. It dropped an area with *either* side above 4,096, and so also the
8,192 pixel line of `the_longest_line_that_fits_is_drawn`, which then failed with
the patch. It now drops an area only when *both* sides are above 4,096.

One comment becomes out of date: `dashboard_line_panels_draw_calls` in
`tests/chart_draw_call_counts.rs` says that `LineChart` draws its line and area
fill through `draw_iter`. With the patch that holds only for what is sloped.
Correct it when the patch lands, and measure again the line, curve and dashboard
figures of `docs/STACK_AND_DRAW_CALLS.md`.

## Results

### From the report that proposed the patch, at `b98f854`

These were not measured again. Frames were compared for 9,000 cases with all
features and 6,984 with each backend, none differed. A dashboard panel drawn
straight into a 320x240 display sent, on axis-aligned strokes and fills, 0 to 6,806
`draw_iter` pixels for a line chart and 0 to 7,072 for a curve chart without the
patch, and none with it. With the patch, the tests passed under each backend and
with all features, and `errorbars8` and `legendaxesgrid` of
`scripts/stack_usage_charts.sh` each needed 8 bytes more.

### Measured at `9f964bd`

`check.sh`, over all frames of `line_fill_frames.rs`: no frame differs.

| Configuration | Frames | `draw_iter` pixels, without | with | `fill_solid` calls, without | with |
|---|--:|--:|--:|--:|--:|
| all features (with anti-aliased frames) | 4,032 | 4,268,600 | 1,293,644 | 6,352 | 172,576 |
| each of the five backends | 2,880 | 3,034,932 | 801,384 | 0 | 129,648 |

These are totals over the test's cases, and describe no particular chart. Calls
are not windows: a `draw_iter` call needs one window or many, a `fill_solid` call
needs one.

With the patch:

| Check | Result |
|---|---|
| `cargo test --all-features` | 5,244 passed, 0 failed, 113 ignored |
| `cargo test` | 3,528 passed, 0 failed, 63 ignored |
| the six changed tests, each backend | pass (`check.sh`) |
| `cargo fmt --check` | pass |
| clippy with all targets and features, `-D warnings` | pass |
| `cargo +1.88.0 check --all-features` | pass |
| thumbv6m-none-eabi build with `no_std,basic-charts` | passes |
| `scripts/stack_usage.sh --max 4096` | passes, rows above |
| `scripts/stack_usage_charts.sh --max 40448` | passes; 8 bytes more for `errorbars8` (4,484 → 4,492), `legendaxesgrid` (4,104 → 4,112), `panelcustomgrid` (5,596 → 5,604), `line32` (3,644 → 3,652) and `line32panel` (3,732 → 3,740); no other row and no checksum changes |

Stack was measured on QEMU (Cortex-M33). **Nothing ran on a board**, and no time
was measured.

## Applying it

```sh
git apply tests/no-std-run/findings/line-direct-fill/line-direct-fill.patch
```

The commit message is at the top of the patch file. Its changelog entry is:

```
Changelog:
- `LineChart` (and the curve chart) draws horizontal and vertical segments and area-fill columns with `fill_solid` instead of pixel by pixel; the output is unchanged.
```

**Order with [`line-stack`](../line-stack/) and [`line-runs`](../line-runs/):**
this patch should land before both. At `9f964bd`, `git apply --check` refuses
`line-stack.patch` and `line-runs.patch` with or without this patch, so they have
to be brought up to date anyway. All three rewrite the drawing of a segment.
Whoever brings `line-stack` up to date has to merge the two by hand: this patch's
rectangle goes first, and `draw_segment` handles what is left. That was not tried.
`line-runs.patch` covers the straight runs of sloped lines one pixel wide, which
this patch does not.

## Not covered

- Sloped segments, and anti-aliased lines, still use `draw_iter`.
- The connection lines of scatter charts and the line strokes of stacked line
  charts: they are drawn in their own files.

## Check

```sh
./check.sh                  # all features and the five backends, about a minute
./check.sh floating-point   # one configuration
./check.sh --self-test      # damages the patch in three ways
./check.sh --tree <dir>     # another checkout of the library
```

It copies the library, draws the frames of [`line_fill_frames.rs`](line_fill_frames.rs),
applies the patch, runs the six changed tests and draws the frames again. The frames
are `LineChart` and `CurveChart` (linear, spline, Catmull-Rom) with flat, vertical,
sloped, stepped and unsorted data, widths 0 to 16, area fill and smoothing on and
off, default and no margins, in a full viewport and two partly clipped ones. It needs
`TMPDIR`; it does not run the stack scripts.

| Status | Meaning |
|---|---|
| 0 | the tests pass, no frame changes and `draw_iter` pixels fall; or the library contains the change already (`LANDED`) |
| 1 | one of these is not so |
| 2 | wrong usage, or a tool is missing |
| 3 | the patch does not apply, or a build failed |

The self-test widens the filled rectangle by one pixel and puts a wrong count in a
test (status 1 each), and changes a context line (status 3).
