# Finding: the smallest data range each chart draws correctly

A voltage between 0.001 and 0.003 V or a temperature between 21.0 and 21.4 is
an ordinary series. **With `fixed-point` and `integer-math`, the line, smoothed
line and curve charts draw such data at the wrong places**, although the chart
data stays `f32`. The other charts have no limit of this kind.

| backend | line, smoothed line and curve are wrong from a range of |
|---|---|
| `fixed-point` | 0.001 |
| `integer-math` | 0.1 around 0, 0.2 around 20 |
| `floating-point`, `libm-math`, `cordic-math` | no such limit |

```sh
./check.sh                          # all five backends, compares with the table below
./check.sh --backend integer-math   # one backend
target/integer-math/release/small-range line y 0 0.1   # one drawing: expected and drawn places
```

`check.sh` reads the expected limits from the table itself, so a limit changed
there (or in a copy given with `--readme`) makes it fail. It also changes a
limit in a copy itself and fails if that goes unnoticed. Everything runs on the
host, with embedded-charts built without `std`, `no_std` and `alloc`.

## Method

- The range R of the data is shrunk from 100 to 1e-6 in steps of 1, 2, 5, with
  the data centred on 0 and then on 20. The x sweep keeps y at a range of 100.
- "Right": every data point is within 1 pixel (0.01 pixel of slack for places
  on a whole pixel) of the place computed in `f64`, without the library, from
  the values as `f32`, which is what the library receives.
  - line, scatter: marker positions; smoothed line, curve: markers and the line
    itself. A curve chart is scaled to the bounds of its spline.
  - bar, stacked bars: the end of each bar or segment; stacked lines: the rows
    of each area at each point; box plot: the five statistics; error bars: the
    centres of the caps.
  - scatter size mapping: marker widths for sizes 1 to 41.
  - gauge: the needle angle, as arc length at the tip (radius 100).
  - pie: the slice found 1.5 pixels before and after each slice boundary at
    radius 90. Around 0 the pie values are shares of R from 0 to R, because a
    pie leaves out negative values.
  - heatmap: the colour step of 16.
- Plots are about 200 x 200 pixels (stacked lines: 801 x 101). A larger plot
  has smaller pixels, so its limits lie at larger ranges.

## Limits

A cell reads `last right / first wrong`; `none` means right down to 1e-6. `*`:
some smaller range is right again, usually because the values collapse to one
`f32` value and a flat drawing is then correct. The column **f32 data** is the
first range at which the values, once stored as `f32`, are themselves more than
1 pixel from the values meant. It is the same for every backend and no library
change can help below it.

<!-- limits -->
| chart | axis | centre | floating-point | libm-math | fixed-point | cordic-math | integer-math | f32 data | source line | kind |
|---|---|---|---|---|---|---|---|---|---|---|
| line | y | 0 | none | none | 2e-3 / 1e-3 | none | 2e-1 / 1e-1 | none | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| line | y | 20 | none | none | 2e-3 / 1e-3\* | none | 5e-1 / 2e-1\* | 2e-4 | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| line | x | 0 | none | none | 2e-3 / 1e-3 | none | 2e-1 / 1e-1 | none | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| line | x | 20 | none | none | 2e-3 / 1e-3\* | none | 5e-1 / 2e-1\* | 2e-4 | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| smoothed-line | y | 0 | none | none | 2e-3 / 1e-3 | none | 2e-1 / 1e-1 | none | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| smoothed-line | y | 20 | none | none | 2e-3 / 1e-3\* | none | 5e-1 / 2e-1\* | 2e-4 | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| smoothed-line | x | 0 | none | none | 2e-3 / 1e-3 | none | 2e-1 / 1e-1 | none | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| smoothed-line | x | 20 | none | none | 2e-3 / 1e-3\* | none | 5e-1 / 2e-1\* | 2e-4 | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| curve | y | 0 | none | none | 2e-3 / 1e-3 | none | 2e-1 / 1e-1 | none | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| curve | y | 20 | 1e-5 / 5e-6\* | 1e-5 / 5e-6\* | 2e-3 / 1e-3\* | 1e-5 / 5e-6\* | 5e-1 / 2e-1\* | 2e-4 | `chart/line.rs:519-541`; `math/interpolation.rs:374` | fixed, integer: **fault** (A); others: f32 precision (B) |
| curve | x | 0 | none | none | 2e-3 / 1e-3 | none | 2e-1 / 1e-1 | none | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| curve | x | 20 | none | none | 2e-3 / 1e-3\* | none | 5e-1 / 2e-1\* | 2e-4 | `chart/line.rs:519-541` | fixed, integer: **fault** (A) |
| bar | y | 0 | none | none | none | none | none | none | - | no limit |
| bar | y | 20 | none | none | none | none | none | none | - | no limit |
| stacked-bar | y | 0 | none | none | none | none | none | none | - | no limit |
| stacked-bar | y | 20 | none | none | none | none | none | none | - | no limit |
| stacked-line | y | 0 | none | none | none | none | none | none | - | no limit |
| stacked-line | y | 20 | none | none | none | none | none | none | - | no limit |
| scatter | y | 0 | none | none | none | none | none | none | - | no limit |
| scatter | y | 20 | none | none | none | none | none | 2e-4 | - | no limit |
| scatter | x | 0 | none | none | none | none | none | none | - | no limit |
| scatter | x | 20 | none | none | none | none | none | 2e-4 | - | no limit |
| scatter-size-linear | y | 0 | none | none | none | none | none | none | - | no limit |
| scatter-size-linear | y | 20 | none | none | none | none | none | 2e-5 | - | no limit |
| scatter-size-sqrt | y | 0 | - / 100 | none | none | none | none | none | `math/backends.rs:13`, `chart/scatter.rs:524` | floating: **fault** (C), not a range limit |
| scatter-size-sqrt | y | 20 | - / 100\* | none | none | none | none | 2e-5 | `math/backends.rs:13`, `chart/scatter.rs:524` | floating: **fault** (C), not a range limit |
| scatter-size-log | y | 0 | none | none | none | none | none | none | - | no limit |
| scatter-size-log | y | 20 | none | none | none | none | none | 2e-5 | - | no limit |
| gauge | y | 0 | none | none | none | none | none | none | - | no limit |
| gauge | y | 20 | 1e-4 / 5e-5\* | 2e-6 / 1e-6 | 2e-6 / 1e-6 | 2e-6 / 1e-6 | 2e-6 / 1e-6 | 2e-4 | `chart/gauge.rs:837-838`, `chart/gauge.rs:1404` | 1e-6: documented, after f32 precision (D); floating 5e-5: **fault** (E), not a range limit |
| heatmap | y | 0 | none | none | none | none | none | none | - | no limit |
| heatmap | y | 20 | none | none | none | none | none | 2e-5 | - | no limit |
| box-plot | y | 0 | none | none | none | none | none | none | - | no limit |
| box-plot | y | 20 | none | none | none | none | none | 1e-4 | - | no limit |
| error-bar | y | 0 | none | none | none | none | none | none | - | no limit |
| error-bar | y | 20 | 5e-4 / 2e-4 | 5e-4 / 2e-4 | 5e-4 / 2e-4 | 5e-4 / 2e-4 | 5e-4 / 2e-4 | 1e-4 | `chart/error_bar.rs:207-208`, `447-448` | f32 precision (F) |
| error-bar | x | 0 | none | none | none | none | none | none | - | no limit |
| error-bar | x | 20 | 2e-3 / 1e-3 | 2e-3 / 1e-3 | 2e-3 / 1e-3 | 2e-3 / 1e-3 | 2e-3 / 1e-3 | 1e-4 | `chart/error_bar.rs:205-206`, `460-461` | f32 precision (F) |
| pie | y | 0 | none | none | none | none | none | none | - | no limit |
| pie | y | 20 | none | none | none | none | none | none | - | no limit |
<!-- end of limits -->

## Kinds and causes

**(A) Fault: line, smoothed line and curve quantise the data.**
`LineView::transform_point` (`src/chart/line.rs:519-541`) converts every value
and bound to the backend's `Number` and back before it subtracts in `f32`.
`Number` has steps of 1/65536 under `fixed-point` and of 0.001 (cut towards
zero) under `integer-math`, so a range of R keeps only R / step levels. The
steps are documented for the backend types (`src/math/backends.rs`), but no
chart documents that it rounds data to them, the root `Cargo.toml` says that
chart data stays `f32`, and scatter, which computes the same positions in
`f32` only (`src/chart/scatter.rs:436-495`), has no limit.
Idea for a fix: in `transform_point`, use `point.x().into()`,
`point.y().into()` and the axis limits directly as `f32`, without
`to_number`/`from_number`. `transform_point_f32` (line 608, anti-aliasing, not measured here) has
the same round trip and even subtracts in `Number`. Pixels may change under the
two backends, so their pinned frames need a look.

**(B) f32 precision: curve around 20 at 5e-6.** The spline points are computed
in `f32`; a range of 5e-6 is under three `f32` steps at 20.

**(C) Fault, independent of the range: square-root bubble sizes under
`floating-point`.** micromath's `sqrt` is an approximation, and one marker is
32 pixels wide where 30.7 is exact, at every range, 100 included. The crate documents
the approximation for `Point2D::distance_to` only, not for size mapping. Idea:
compute this root with an exact `f32` square root.

**(D) Documented, caused by f32: the gauge refuses a range of 1e-6 around
20.** Both ends round to 20, and `value_range` documents that equal ends are
`InvalidConfiguration` (`src/chart/gauge.rs:1404`).

**(E) Fault, marginal and not a range limit: gauge under `floating-point`,
5e-5 around 20.** One needle angle is 1.02 pixels off: the tip is cut to whole
pixels (`src/chart/gauge.rs:837-838`) after micromath's approximate `cos` and
`sin`. Smaller ranges, down to 2e-6, are right again. Idea: round the tip.

**(F) f32 precision: error bars around 20.** `value - error` and
`value + error` are rounded to `f32` before they are scaled
(`src/chart/error_bar.rs:205-208` for the bounds, `447-448` and `460-461` for
the whiskers), so the ends move by up to half an `f32` step, more than a pixel
once the whole plot spans a few hundred steps. Computing the positions in
`f64` or from the value and the error separately would move the limit.

No other chart has a limit, and neither has the size of a scatter marker under
linear or logarithmic scaling: bar, stacked bars, stacked lines, scatter,
heatmap, box plot and pie are right down to 1e-6, or to where `f32` itself no
longer holds the data (column **f32 data**).

## Not covered

- Axis ticks and labels (another finding, `tick-steps`) and explicit
  `LinearAxis` ranges; a range given by an axis goes through the same code (A).
- Anti-aliased drawing, the animated charts apart from the two stacked ones
  (which are drawn without animation), horizontal bars, donuts.
- Gauge types other than the semicircle, explicit heatmap or box plot ranges,
  curve types other than the default cubic spline.
- Centres other than 0 and 20, and target processors: this runs on the host.
