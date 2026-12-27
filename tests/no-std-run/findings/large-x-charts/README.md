# Large x: where each chart, axis and viewport function stops being right

A device that streams data often uses a running sample number, or a time made
from it, as x. This measures how far x can grow before a chart draws a
different picture, for every chart and function of the public API that reads x.

```sh
tests/no-std-run/findings/large-x-charts/check.sh   # all five backends, 4.5 to 6 minutes on 4 cores
```

The time was measured from a clean build on a 4-core virtual machine (AMD Ryzen
9 9955HX host), whose speed varies; a slow or busy machine takes several times
as long. The script needs `setsid` and `timeout`. It runs one process per
backend, case and kind of x, at most one per core, and most of the time goes
into `hit_test`, which tries 512 touches in every window. Each backend's time
limit, `LARGE_X_TIMEOUT` (default 1800 seconds), starts with its first process.

It runs on the host only, with the library's `std`, `alloc` and `no_std`
features off, and uses only the public API. Nothing was run on an emulator or a
board. The full output of each backend is in `target/<backend>.out`.

## Method

- A window is 64 samples; `k` is the sample number of the newest one. y is a
  triangle wave with period 16. The frame is 128x64 pixels.
- x is `k as f32` (row "k") or `k as f32 * 0.1` (row "0.1 k", as in the root
  README's streaming example).
- The **right** picture of a window is the same window at small x: the same x
  spacing and y values, with the first sample number below 80 (80 keeps the
  phase of both the y shape and the axis ticks). A window is **wrong** if any
  pixel differs in colour from it, or, for functions without a picture, if any
  value of the result differs.
- "First wrong" is the first window that differs; some later windows can be
  right again, above all with fractional x. Every window from the first one up
  to sample 200 000 is tried. A limit beyond that is found by testing 80
  consecutive windows at powers of two, bisecting, and then trying every window
  from 100 000 samples below the bisection result. An isolated wrong window
  further below would be missed. `search=` in the output says which applies.

## Limits

Each cell is **last right x / first wrong x** (the x of the newest sample).

| Chart or function | x | `floating-point`, `libm-math`, `cordic-math` | `fixed-point` | `integer-math` | Source |
|---|---|---|---|---|---|
| `LineChart` | k | 16 777 216 / 16 777 217 | 32 768 / 32 769 | 134 218 / 134 219 | S, F, I |
| `LineChart` | 0.1 k | 16 389.4 / 16 389.5 | 16 389.4 / 16 389.5 | 16 390.4 / 16 390.5 | S |
| `LineChart` with linear axes and grid | k | 16 777 216 / 16 777 217 | 32 768 / 32 769 | 134 218 / 134 219 | S, F, I |
| `LineChart` with linear axes and grid | 0.1 k | 16 389.4 / 16 389.5 | 16 389.4 / 16 389.5 | 16 390.4 / 16 390.5 | S |
| axis tick values and labels | k | 16 777 218 / 16 777 219 | 16 777 218 / 16 777 219 | 16 777 218 / 16 777 219 | S |
| axis tick values and labels | 0.1 k | 1 677 721.8 / 1 677 721.9 | 1 677 721.8 / 1 677 721.9 | 1 677 721.8 / 1 677 721.9 | S |
| smoothed `LineChart` | k | 3 355 445 / 3 355 446 | 32 768 / 32 769 | 33 586 / 33 587 | C, F, I |
| smoothed `LineChart` | 0.1 k | 2 050.0 / 2 050.1 | 2 050.0 / 2 050.1 | 14.3 / 14.4 (a) | C, F, I |
| `CurveChart`, cubic spline (default) | k | 4 194 304 / 4 194 305 | 32 768 / 32 769 | 33 586 / 33 587 | H, F, I |
| `CurveChart`, cubic spline (default) | 0.1 k | 8 192.2 / 8 192.3 | 8 192.2 / 8 192.3 | 16.8 / 16.9 (a) | H, F, I |
| `CurveChart`, Catmull-Rom | k | 3 355 445 / 3 355 446 | 32 768 / 32 769 | 33 586 / 33 587 | C, F, I |
| `CurveChart`, Catmull-Rom | 0.1 k | 2 050.0 / 2 050.1 | 2 050.0 / 2 050.1 | 14.3 / 14.4 (a) | C, F, I |
| `CurveChart`, Bezier | k | 131 101 / 131 102 | 32 768 / 32 769 | 146 / 147 (a) | B, F, I |
| `CurveChart`, Bezier | 0.1 k | 2 052.4 / 2 052.5 | 2 052.4 / 2 052.5 | 17.5 / 17.6 (a) | B, F, I |
| `CurveChart`, linear | k | 4 194 304 / 4 194 305 | 32 768 / 32 769 | 33 586 / 33 587 | L, F, I |
| `CurveChart`, linear | 0.1 k | 8 192.2 / 8 192.3 | 8 192.2 / 8 192.3 | 16.8 / 16.9 (a) | L, F, I |
| `ScatterChart` | k | 16 777 216 / 16 777 217 | 16 777 216 / 16 777 217 | 16 777 216 / 16 777 217 | S |
| `ScatterChart` | 0.1 k | 16 389.4 / 16 389.5 | 16 389.4 / 16 389.5 | 16 389.4 / 16 389.5 | S |
| `ScatterChart` with linear axes | k | 16 777 216 / 16 777 217 | 16 777 216 / 16 777 217 | 16 777 216 / 16 777 217 | S |
| `ScatterChart` with linear axes | 0.1 k | 16 389.4 / 16 389.5 | 16 389.4 / 16 389.5 | 16 389.4 / 16 389.5 | S |
| error bars, y error only | k | 16 777 216 / 16 777 217 | 16 777 216 / 16 777 217 | 16 777 216 / 16 777 217 | S |
| error bars, y error only | 0.1 k | 16 389.4 / 16 389.5 | 16 389.4 / 16 389.5 | 16 389.4 / 16 389.5 | S |
| error bars, x and y error | k | 8 388 607 / 8 388 608 | 8 388 607 / 8 388 608 | 8 388 607 / 8 388 608 | E |
| error bars, x and y error | 0.1 k | 8 192.2 / 8 192.3 | 8 192.2 / 8 192.3 | 8 192.2 / 8 192.3 | E |
| `find_nearest_point` | k | 16 777 216 / 16 777 217 | 16 777 216 / 16 777 217 | 16 777 216 / 16 777 217 | S |
| `find_nearest_point` | 0.1 k | 32 768.1 / 32 768.2 | 32 768.1 / 32 768.2 | 32 768.1 / 32 768.2 | S |
| zoom 4x, pan, hit test | k | 131 098 / 131 099 | 131 098 / 131 099 | 131 098 / 131 099 | P |
| zoom 4x, pan, hit test | 0.1 k | 8 193.0 / 8 193.1 | 8 193.0 / 8 193.1 | 8 193.0 / 8 193.1 | P |
| `DataViewport::screen_to_data` | k | 4 194 304 / 4 194 305 | 4 194 304 / 4 194 305 | 4 194 304 / 4 194 305 | D |
| `DataViewport::screen_to_data` | 0.1 k | 262 144.1 / 262 144.2 | 262 144.1 / 262 144.2 | 262 144.1 / 262 144.2 | D |

(a) Not a large-x limit: see "`integer-math` with fractional x" below.

### Where the precision is lost

| Key | Source line | What happens |
|---|---|---|
| S | `src/data/point.rs:26`, `pub x: f32` | x is already rounded when it is stored. The arithmetic on it is as exact as `f32` allows. |
| F | `src/math/mod.rs:307`, `I16F16::saturating_from_num` | `fixed-point` only: x saturates just below 32 768 on its way into `Number`. |
| I | `src/math/mod.rs:319`, `(self * 1000.0) as i32` (and back at line 350) | `integer-math` only: x goes through thousandths, and comes back changed. It saturates at 2 147 483. |
| C | `src/math/interpolation.rs:398`, `2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x` | Catmull-Rom sums multiples of x: `5 * x` passes 2^24 at x = 3 355 444. |
| H | `src/math/interpolation.rs:374`, `p0.x + t * h` | The points between two samples need steps of 0.25, which `f32` loses at 2^22. |
| L | `src/math/interpolation.rs:425`, `p0.x + t * (p1.x - p0.x)` | As H. |
| B | `src/math/interpolation.rs:410-418` | The control point is `mid_x + offset_x`, with an offset of 0.1 or so taken from the y values; it is rounded with x. |
| E | `src/chart/error_bar.rs:460-461`, `p.point.x - xl`, `p.point.x + xh` | The ends of an x whisker are rounded once half a sample no longer fits, at 2^23. |
| P | `src/interaction.rs:886`, `window.0 + d` (pan), and `:869`, `anchor - at * size` (zoom) | The zoomed and panned window edges are rounded to `f32`; here 8 pixels are one sample, so a small rounding moves a pixel. |
| D | `src/interaction.rs:695`, `min + offset / span * (max - min)` | The returned x is rounded to `f32`; it is wrong here once it is more than half a pixel off. |

The source keys of a row name every place that limits one of its cells: S or the
chart's own key for the `f32` backends, F for `fixed-point`, I for
`integer-math`. Curve and smoothed charts with fractional x are limited by their
own line (C, H, L, B) well before the storage of x is.

The conversions F and I are reached from `LineView::transform_point`
(`src/chart/line.rs:519-554`), which `LineChart` and `CurveChart` use.
`ScatterChart`, error bars and `src/interaction.rs` do not convert x to
`Number`, so their limits are the same for all five backends.

### Fractional x

Most of the "0.1 k" onsets sit just above a power of two of x (2^11, 2^13, 2^14,
2^15, 2^18), where the spacing of `f32` doubles. The first wrong pictures differ
in a few pixels, and many windows after the onset are still right
(`wrong_of_next_1000` in the output). With `fixed-point` every `LineChart` and
`CurveChart` still saturates at x = 32 768, whatever the onset in the table, and
with `integer-math` at 2 147 483.

### `integer-math` with fractional x

The rows marked (a) differ by 1 to 6 pixels within the first 200 windows. The
interpolated points are cut to thousandths (key I), which moves a pixel now and
then at any x, so there is no range that is exactly right. The same happens to
the Bezier curve with whole x, whose control points are fractions. These cells
are what was measured, not a limit to document.

### Axis labels

`tick_labels` compares the major tick values of a `LinearAxis<f32, _>` and their
label text with the exact values. Pictures of charts with axes are drawn with
the labels off, because the text of a label must change with x. With fractional
x the library prints the value cut to a whole number at any size
(`src/axes/traits.rs`, `AxisValue::format` for `f32`), so the expected label is
that whole number.

## No limit

These ignore x. For 16 windows, x was moved as far as 1e38, spread far apart,
made equal and made to fall; every picture equals that of x = 0, 1, 2, ...
(`NO_X` lines, 464 comparisons each):

`BarChart` (vertical and horizontal, which place bars by index), the stacked bar
and stacked line charts, `PieChart` and `GaugeChart`.

## Not covered

- Box plot and heatmap: their data has no x.
- Anti-aliased lines (`LineView::transform_point_f32`, `src/chart/line.rs:608`;
  the feature forces `floating-point`).
- Animated transitions between two data sets (`draw_animated`), and
  `StreamingAnimator`.
- `ScatterChart` colour mapping by distance, which uses the absolute x by design;
  size mapping; connection lines; collision detection.
- Markers and area fill of `LineChart` on their own; `CurveChart` with axes.
- Logarithmic and custom axis scales; error bars with explicit bounds; an axis
  range that differs from the data's.
- Data functions that read x (downsampling, aggregation, the streaming buffer's
  `bounds`).
- Other window sizes, frame sizes and subdivision counts. The smoothed line and
  the curves use 4 subdivisions, because 64 samples at the default 8 need more
  than the 256 points the chart holds. The onsets depend on these sizes.
