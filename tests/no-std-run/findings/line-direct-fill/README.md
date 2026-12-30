# Finding: straight line strokes and area fills are sent pixel by pixel

**State:** open, last checked on main at `a065d00`.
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

**Keep the helper `#[inline(never)]`:** inlined, it needs more stack. In an earlier
run, on a tip that needed more stack, that raised the `line32` row of
`scripts/stack_usage.sh` above its reference of 3,700 bytes. At `a065d00` the row
is far below it either way:

| Bytes of stack at `a065d00` | Without | Patch | Patch, helper inlined |
|---|--:|--:|--:|
| `line32` (reference 3,700) | 2,676 | **2,676** | 2,692 |
| `smooth_line_bw` | 4,068 | 4,084 | 4,100 |
| `smooth_line_565` | 4,140 | 4,148 | 4,164 |

**Base.** The patch is made for `a065d00`. The version made at `9f964bd` stopped
applying with `42378a3` (line and curve data are cut at the plot area of a fixed
range), the only commit in between that changed `src/chart/line.rs`: it rewrote the
loop over the points in `draw_polyline`, where a segment is now cut before it is
drawn. The rectangle was put around the styled `Line` of the new loop by hand. The
rest of the source change and the changes of the tests applied as they were, at
other line numbers. A cut segment or a cut fill column that is horizontal or
vertical is filled like any other.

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

### Measured at `a065d00`

`check.sh`, over all frames of `line_fill_frames.rs`: no frame differs.

| Configuration | Frames | `draw_iter` pixels, without | with | `fill_solid` calls, without | with |
|---|--:|--:|--:|--:|--:|
| all features (with anti-aliased frames) | 12,544 | 10,141,176 | 2,298,376 | 59,648 | 469,888 |
| each of the five backends | 8,960 | 7,107,556 | 1,266,788 | 34,560 | 354,464 |

These are totals over the test's cases, and describe no particular chart. Calls
are not windows: a `draw_iter` call needs one window or many, a `fill_solid` call
needs one. The frames include more cases than at `9f964bd` (fixed axes and a
dashboard panel), so the totals do not compare with the earlier ones.

The 160 flat line and curve charts without anti-aliasing drawn into a dashboard
panel sent 48,592 pixels through `draw_iter` without the patch, and none with it,
in every configuration. The panel is the second one of a 2x2 `SimpleDashboard` on
a 96x64 display. Some of these charts, a `LineChart` with default margins:

| `draw_iter` pixels | Width 1 | Width 2 | Width 3 |
|---|--:|--:|--:|
| line, without the patch | 30 | 60 | 90 |
| line and area fill, without the patch | 192 | 222 | 252 |
| either, with the patch | 0 | 0 | 0 |

With the patch:

| Check | Result |
|---|---|
| `cargo test --all-features` | 5,305 passed, 0 failed, 113 ignored |
| `cargo test` | 3,574 passed, 0 failed, 63 ignored |
| the 71 line, curve, dashboard, draw-call and pixel test files, each backend | pass, 468 to 490 tests |
| `cargo fmt --check` | pass |
| clippy with all targets and features, `-D warnings` | pass |
| `cargo +1.88.0 check --all-features` | pass |
| thumbv6m-none-eabi build with `no_std,basic-charts` | passes |
| `scripts/stack_usage.sh --max 4096` | passes, rows above |
| `scripts/stack_usage_charts.sh --max 40448` | passes, rows below; no checksum changes |

Rows of `scripts/stack_usage_charts.sh` that change; `line32` (2,676) and
`line32panel` (2,764) do not:

| Bytes of stack | Without | With |
|---|--:|--:|
| `curve16` | 5,284 | 5,292 |
| `errorbars8` | 4,548 | 4,556 |
| `legendaxesgrid` | 4,160 | 4,168 |
| `partsplain` | 3,748 | 3,756 |
| `legendonly` | 3,812 | 3,820 |
| `axesonly` | 3,960 | 3,968 |
| `curvemax` | 6,604 | 6,592 |
| `panelcustomgrid` | 5,620 | 5,628 |

Stack was measured on QEMU (Cortex-M33). **Nothing ran on a board**, and no time
was measured.

## Applying it

```sh
git apply tests/no-std-run/findings/line-direct-fill/line-direct-fill.patch
```

The commit message is at the top of the patch file. Its changelog entry is:

```
Changelog:
- `LineChart` (and the curve chart) draws area-fill columns, and the horizontal and vertical segments of lines without anti-aliasing, with `fill_solid` instead of pixel by pixel; the output is unchanged.
```

**Order with [`line-stack`](../line-stack/) and [`line-runs`](../line-runs/):**
this patch should land before both. At `a065d00`, `git apply --check` refuses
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
sloped, stepped and unsorted data, and with fixed axes and data that leaves them on
each side; widths 0 to 16, area fill and smoothing on and off, default and no
margins; in a full viewport, two partly clipped ones and a dashboard panel. It needs
`TMPDIR`; it does not run the stack scripts.

| Status | Meaning |
|---|---|
| 0 | the tests pass, no frame changes, `draw_iter` pixels fall and flat charts in a panel send none; or the library contains the change already (`LANDED`) |
| 1 | one of these is not so |
| 2 | wrong usage, or a tool is missing |
| 3 | the patch does not apply, or a build failed |

The self-test widens the filled rectangle by one pixel and puts a wrong count in a
test (status 1 each), and changes a context line (status 3).
