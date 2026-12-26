# Large y values: where each chart stops being right

Sensors give large y values: air pressure in pascal is about 101325, a counter
passes a million. This crate searches, for each chart, two shapes of data and
each of the five maths backends, for the last magnitude `Y` that is drawn right
and the first that is drawn wrong. It runs on the host, with the library's
`std` and `no_std` features off (either would select `floating-point`). No
emulator or board was used.

```sh
./check.sh            # search again (about 70 s on 5 cores) and compare with the table below
./check.sh --print    # print the table that is found now
cargo run --release --no-default-features --features fixed-point   # one backend, with the reason for each first wrong value
```

## What to expect

- **`fixed-point`: line, smoothed line and curve clip at ±32768.** Air pressure
  in pascal (101325) is over it. 101325 ± 50 Pa is drawn as a flat line through
  the middle of the plot; 0 to 101325 Pa is stretched so that 32768 is the top
  and everything above it lies on the top edge. `draw` returns `Ok`. The source
  is the saturating conversion to `I16F16` (`src/math/mod.rs:307`), which
  `LineChart::transform_point` applies to the data and the axis limits
  (`src/chart/line.rs`, `to_number` calls in `transform_point`).
- **`integer-math`: the same three charts clip at ±2147483.** An energy meter
  in Wh passes it at 2.1 MWh. The source is `(self * 1000.0) as i32`
  (`src/math/mod.rs:319`).
- **All backends: a small change on a large value is lost above 2^24 =
  16777216.** An odometer in metres gets there at 16777 km, a Unix time in
  seconds is a hundred times past it. Data is `f32` (`src/data/point.rs:28`),
  whose step there is 2: no backend can avoid this. Subtract an offset before
  you store the values.
- **The y axis labels stop at 2147483647** with the three backends whose number
  type is `f32`: a radio frequency of 2.4 GHz in Hz is labelled `2147483647`.
  The label is made with `*self as i32` (`src/axes/traits.rs:250`, and line 273
  for values with a fraction). This is the library's limit, not `f32`'s.
- **The y axis of `fixed-point` and `integer-math` gets too many ticks** on an
  axis from 0: the tick step stops growing, because its power of ten is taken
  from a saturated `Number` (`src/axes/traits.rs:207`, called from
  `src/axes/ticks.rs:67`). The labels overlap from 2.19 million
  (`fixed-point`: free memory of a 4 MB part in bytes) and from 219 million
  (`integer-math`: a 433 MHz frequency in Hz). Before that the axis already has
  more than the five or so ticks asked for.
- **Bar, stacked bars, stacked lines and pie have no limit** up to 1e37, in any
  backend. Scatter, gauge, heatmap, box plot and error bars have only `f32`'s,
  in the `Y±50` shape. These compute y in `f32` and do not depend on the
  backend.

## The limits

`last right / first wrong`, in the unit of the data. `none`: every value the
search tried up to 1e37 was right. `f32` alone: the same search for a drawer
with no error of its own that is given the values as `f32` holds them; no
library code is involved. A backend that matches that column cannot do better
with `f32` data.

<!-- limits: begin -->
| chart | y values | floating-point | libm-math | fixed-point | cordic-math | integer-math | `f32` alone | source of the limit |
|---|---|---|---|---|---|---|---|---|
| line | 0..Y | none | none | 33131 / 33132 | none | 2172026 / 2172027 | none | fixed-point: `src/math/mod.rs:307`; integer-math: `src/math/mod.rs:319` |
| line | Y±50 | 16777216 / 16777217 | 16777216 / 16777217 | 32719 / 32720 | 16777216 / 16777217 | 2147434 / 2147435 | 16777216 / 16777217 | floating-point, libm-math, cordic-math: `src/data/point.rs:28`; fixed-point: `src/math/mod.rs:307`; integer-math: `src/math/mod.rs:319` |
| smoothed line | 0..Y | none | none | 33131 / 33132 | none | 2172026 / 2172027 | none | fixed-point: `src/math/mod.rs:307`; integer-math: `src/math/mod.rs:319` |
| smoothed line | Y±50 | 16777216 / 16777217 | 16777216 / 16777217 | 32719 / 32720 | 16777216 / 16777217 | 2147434 / 2147435 | 16777216 / 16777217 | floating-point, libm-math, cordic-math: `src/data/point.rs:28`; fixed-point: `src/math/mod.rs:307`; integer-math: `src/math/mod.rs:319` |
| curve | 0..Y | none | none | 33131 / 33132 | none | 2172026 / 2172027 | none | fixed-point: `src/math/mod.rs:307`; integer-math: `src/math/mod.rs:319` |
| curve | Y±50 | 16777216 / 16777217 | 16777216 / 16777217 | 32719 / 32720 | 16777216 / 16777217 | 2147434 / 2147435 | 16777216 / 16777217 | floating-point, libm-math, cordic-math: `src/data/point.rs:28`; fixed-point: `src/math/mod.rs:307`; integer-math: `src/math/mod.rs:319` |
| bar | 0..Y | none | none | none | none | none | none | - |
| bar | Y±50 | none | none | none | none | none | none | - |
| stacked bars | 0..Y | none | none | none | none | none | none | - |
| stacked bars | Y±50 | none | none | none | none | none | none | - |
| stacked lines | 0..Y | none | none | none | none | none | none | - |
| stacked lines | Y±50 | none | none | none | none | none | none | - |
| scatter | 0..Y | none | none | none | none | none | none | - |
| scatter | Y±50 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | `src/data/point.rs:28` |
| gauge | 0..Y | none | none | none | none | none | none | - |
| gauge | Y±50 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | `src/data/point.rs:28` |
| heatmap | 0..Y | none | none | none | none | none | none | - |
| heatmap | Y±50 | 18870072 / 18870073 | 18870072 / 18870073 | 18870072 / 18870073 | 18870072 / 18870073 | 18870072 / 18870073 | 18870072 / 18870073 | `src/data/point.rs:28` |
| box plot | 0..Y | none | none | none | none | none | none | - |
| box plot | Y±50 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | 16777216 / 16777217 | `src/data/point.rs:28` |
| error bars | 0..Y | none | none | none | none | none | none | - |
| error bars | Y±50 | 16777163 / 16777164 | 16777163 / 16777164 | 16777163 / 16777164 | 16777163 / 16777164 | 16777163 / 16777164 | 16777161 / 16777162 | `src/chart/error_bar.rs:447` |
| pie | 0..Y | none | none | none | none | none | none | - |
| pie | Y±50 | none | none | none | none | none | none | - |
| y axis ticks and labels | 0..Y | 2999999871 / 2999999872 | 2999999871 / 2999999872 | 2190000 / 2190001 | 2999999871 / 2999999872 | 219000008 / 219000009 | none | floating-point, libm-math, cordic-math: `src/axes/traits.rs:250`; fixed-point, integer-math: `src/axes/traits.rs:207` |
| y axis ticks and labels | Y±50 | 18588180 / 18588181 | 18588180 / 18588181 | 18588180 / 18588181 | 18588180 / 18588181 | 18588180 / 18588181 | 18588180 / 18588181 | `src/data/point.rs:28` |
<!-- limits: end -->

The line numbers are those of the commit that added this directory; `check.sh`
does not check them.

Three cells need a word:

- `fixed-point`, line charts, 0..Y: the values are clipped from 32768 on, but
  the error reaches 1 pixel on a plot 220 rows high only at 33132. On a taller
  plot the visible limit is closer to 32768. `Y±50` fails as soon as `Y + 50`
  is over 32768, at 32720. `integer-math` behaves the same way at 2147483.
- Error bars, `Y±50`: the ends `y + error` are `f32` sums
  (`src/chart/error_bar.rs:447`), so they pass 2^24 before the values do. The
  library lasts two units longer than the reference, by pixel rounding.
- Heatmap, `Y±50`: there are only 64 colour steps to tell apart, so it lasts a
  little past 2^24.

## Method

**Data.** Five points at x = 0 to 4, at the fractions 0, 0.15, 0.45, 0.70 and 1
of the range: from 0 to `Y`, or from `Y - 50` to `Y + 50`. They rise, so that
the smoothed line and the curve have no overshoot, and are unevenly spaced.
Stacked charts have two layers of half each. The box plot has one box with the
five values as min, quartiles, median and max. The error bars are 5 % of the
range long on each side. The gauge gets one value per draw, with the range of
the five.

**Display.** 320x240, margins 10, so the plot is 220 rows high. The positions
are read back from the drawn pixels only.

**Right.** The exact position is computed in `f64` from the values before they
are rounded to `f32`.

| Chart | What is compared |
|---|---|
| line, smoothed line, curve, scatter | centre row of each point's marker: within 1 pixel of the nearest row |
| bar, stacked bars, stacked lines | top row of each bar or layer (value axis from zero): the same |
| box plot, error bars | rows of whisker ends, box ends and median; of both bar ends: the same |
| gauge | needle angle: within 1.5 pixels at its tip (0.95°); the needle's end is cut to whole pixels in x and y, up to 1.4 pixels |
| pie | each pixel between radius 80 and 98 that is more than 1 pixel from every exact slice boundary has its slice's colour |
| heatmap | step of a 64 colour ramp: within 1 step |
| y axis | each labelled tick is within 1 pixel of the place of the value the label reads; neighbouring ticks are 10 rows (the label font) or more apart; the ticks reach both ends of the axis to within one tick distance |

A panic or an error from `draw` counts as wrong; the program is built with
overflow checks.

**Search.** `Y` grows from 10 (0..Y) or 100 (`Y±50`) over whole numbers, each
0.2 % above the one before up to 1e7 and 5 % above that, until the first wrong
one; the two are then bisected to neighbouring integers. So a single wrong
value between two steps can be missed, and `first wrong` is where the search
found it. Wrong is not forever: with `f32` rounding, some larger values are
right again by luck.

**Self-test.** Before searching, each judge must accept its chart at `Y` = 1000
(0..Y) or 100 (`Y±50`) and refuse it when one value given to the chart is moved
by 5 % of the range.

## A possible fix (not tried)

For the three line charts, do in `transform_point` what bar, scatter and the
others already do: compute `(y - min_y) / (max_y - min_y)` in `f32` from the
`f32` values, without the round trip through `to_number`. The function already
subtracts in `f32`; only its inputs are narrowed first. For the labels, format
through `i64` or in exponent form. For the tick step, take the decade of the
`f32` range without `Number`.

## Not covered

Negative values (the number types saturate at the negative end as well); large
x values (examined separately); non-integer `Y`; other display
sizes; horizontal bars; donut; the animated line and bar charts; area fill;
grid lines; a line chart with an explicit y axis (it narrows the axis limits
with the same calls); custom scales, `AxisRange` and nice ranges; scatter size
and colour mapping; other gauge types; anti-aliased drawing; dashboard,
legend and interaction.
