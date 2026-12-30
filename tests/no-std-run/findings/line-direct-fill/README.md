# Finding: straight line strokes and area fills are sent pixel by pixel

**State:** open, last checked on main at `b47a98d`.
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

## The patch

A private function `fill_axis_line` in `src/chart/line.rs` asks `axis_line_rect`
(`src/chart/axis_line.rs`) for the rectangle of a segment and fills it. It is used
for the segments of the polyline and the columns of the area fill. A sloped segment
is drawn as a styled `Line`, as before. No public API change, no `alloc`, no frame
buffer.

**Keep the helper `#[inline(never)]`.** In an earlier run, on a tip that needed
more stack, inlining it raised the `line32` row of `scripts/stack_usage.sh` above
its reference of 3,700 bytes. Measured again at `b47a98d`, `#[inline(always)]`
stays below it, but needs more than the patch:

| Bytes of stack at `b47a98d` | Without | Patch | Patch, helper inlined |
|---|--:|--:|--:|
| `line32` (reference 3,700) | 3,644 | **3,652** | 3,668 |
| `smooth_line_bw` | 4,188 | 4,196 | 4,220 |
| `smooth_line_565` | 4,260 | 4,260 | 4,276 |

The patch also changes five tests, which pin draw calls:

| Test | Change |
|---|---|
| `curve_backends_draw_calls` | new counts for all five backends |
| `dashboard_backends_draw_calls` | new counts; no single-pixel `draw_iter` call is left |
| `dashboard_panel_target_charts` | straight curves must send no run through `draw_iter`; a sloped shape is added so the wrapper is still used |
| `smoothed_fill_draw_calls` | new counts |
| `smoothed_line_draw_calls` | new counts |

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

### Measured at `b47a98d`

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
| `cargo test --all-features` | 5,152 passed, 0 failed |
| `cargo test` | 3,478 passed, 0 failed |
| the five changed tests, each backend | pass (`check.sh`) |
| clippy with all targets and features, `-D warnings` | pass |
| `cargo +1.88.0 check --all-features` | pass |
| thumbv6m-none-eabi build with `no_std,basic-charts` | passes |
| `scripts/stack_usage.sh --max 4096` | passes, rows above |
| `scripts/stack_usage_charts.sh --max 40448` | passes; `errorbars8` 4,484 → 4,492, `legendaxesgrid` 4,160 → 4,168, no checksum changes |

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
at `b47a98d`, `git apply --check` refuses `line-stack.patch` and `line-runs.patch`
with or without this patch, so no order of the three works as the files are. This
patch applies to the tip as it is. It does not apply after `line-stack.patch` was
applied to the tree it was made for either, because all of them rewrite the drawing
of a segment. Whoever brings `line-stack` up to date has to merge the two by hand:
this patch's rectangle goes first, and `draw_segment` handles what is left. That was
not tried. `line-runs.patch` covers the straight runs of sloped lines one pixel
wide, which this patch does not.

## Not covered

- Sloped segments, and anti-aliased lines, still use `draw_iter`.
- Scatter and stacked line charts draw their strokes in their own files.

## Check

```sh
./check.sh                  # all features and the five backends, about a minute
./check.sh floating-point   # one configuration
./check.sh --self-test      # damages the patch in three ways
./check.sh --tree <dir>     # another checkout of the library
```

It copies the library, draws the frames of [`line_fill_frames.rs`](line_fill_frames.rs),
applies the patch, runs the five changed tests and draws the frames again. The frames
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
