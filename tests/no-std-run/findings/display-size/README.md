# display-size: up to which display size is each chart drawn right?

Nearly all checks of embedded-charts draw into 128x64. This crate draws every
chart type at display sizes from 128x64 to 4096x4096 with each maths backend
and compares the picture with places computed independently in `f64`.

**320x240 is not right for every chart and backend:**

<!-- faults320 -->
- curve, integer-math
- line, integer-math
- smooth_line, integer-math
- gauge, cordic-math
- gauge, fixed-point
- gauge, integer-math
- gauge, libm-math
<!-- /faults320 -->

Every other chart and backend is right at 320x240, and with `floating-point`
all of them are. The faults are small: 1.26 to 1.29 px for the three line
charts (limit 1 px), 1.516 px for the gauge's rim (limit 1.5 px).

```sh
./check.sh                          # all backends, host and QEMU
./check.sh --backend integer-math   # one backend
./check.sh --no-qemu                # host only; says that QEMU was not run
```

`check.sh` needs cargo, the `thumbv6m-none-eabi` target and `qemu-system-arm`.
It fails if a measured limit or a verdict at 320x240 differs from this file, or
if the image on QEMU does not give the host's lines. This crate takes the
library from `../../../..`, without its `std`, `alloc` and `no_std` features
(these select the `floating-point` backend).

## What "right" means

Data values are from -100 to 1000. Every margin is 10 px.

| Chart | Right if |
| --- | --- |
| line, smooth_line, curve, scatter | each data point's marker is within 1 px of its place, on each axis; lines and curves are one 8-connected piece |
| stacked_line | the ends of every segment of every layer's outline are within 1 px |
| bar, stacked_bar | each end that comes from a value is within 1 px; the other edges equal the whole-pixel slot layout |
| heatmap | every cell has the library's whole-pixel layout and the ramp colour of its value |
| box_plot, error_bar | box, median, whiskers and caps are within 1 px of their values |
| gauge | no pixel of a wrong colour is farther than 1.5 px from an ideal edge (radius `r ± 4`, arc ends, zone ends) |
| gauge_needle | the needle's tip is within 1 px on each axis (the value is the gauge's data point) |
| pie, donut | no pixel of a wrong colour is farther than 1.5 px from an ideal edge |
| axes_grid | grid lines and ticks of a `LineChart` with two axes are within 1 px; dashed grid lines are within 1 px and have no gap over 5 px |
| legend | each of the 8 fixed positions is where `f64` puts it, and the picture there equals the one at the origin |

A limit of 1 px or 1.5 px has an allowance of 0.01 px for the rounding of the
`f32` input values. It does not grow with the display.

## Limits

Sizes: 128x64, 320x240, 480x320, 800x480, 1024x1024, 1280x1280, 1600x1600,
2048x2048, 2560x2560, 3200x3200, 4096x4096. A cell is
**last right size / first wrong size**; `-` means right at every size.
`none` means there is no right size below the first wrong one.

- † 128x64 is wrong too, for a reason of its own; the pair is for the larger sizes.
- ‡ some size above the first wrong one is right again (see the notes), so
  only the sizes up to "last right" can be relied on.

<!-- limits -->
| chart | floating-point | libm-math | fixed-point | integer-math | cordic-math | source line of the limit |
| --- | --- | --- | --- | --- | --- | --- |
| line | 4096x4096 / - | 4096x4096 / - | 2048x2048 / 2560x2560 ‡ | none / 128x64 | 4096x4096 / - | L |
| smooth_line | 4096x4096 / - | 4096x4096 / - | 2048x2048 / 2560x2560 ‡ | none / 128x64 | 4096x4096 / - | L |
| curve | 4096x4096 / - | 4096x4096 / - | 2560x2560 / 3200x3200 ‡ | none / 128x64 | 4096x4096 / - | L |
| bar | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | |
| stacked_bar | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | |
| stacked_line | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | |
| scatter | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | |
| gauge | 800x480 / 1024x1024 † | none / 128x64 ‡ | none / 128x64 ‡ | none / 128x64 ‡ | none / 128x64 ‡ | G1, G2 |
| gauge_needle | 320x240 / 480x320 ‡ | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 1024x1024 / 1280x1280 ‡ | N |
| heatmap | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | |
| box_plot | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | |
| error_bar | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | |
| pie | 2560x2560 / 3200x3200 | 4096x4096 / - | 4096x4096 / - | 2048x2048 / 2560x2560 | 4096x4096 / - | P |
| donut | 2560x2560 / 3200x3200 | 4096x4096 / - | 4096x4096 / - | 2048x2048 / 2560x2560 | 4096x4096 / - | P |
| axes_grid | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | |
| legend | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | 4096x4096 / - | |
<!-- /limits -->

`check.sh` compares the first six columns. Line numbers are those of
`src/` when this was measured (commit `b0995fb`).

### Notes on ‡

- line, smooth_line, `fixed-point`: 3200x3200 is right again. curve: 4096x4096.
  The excess is at most 0.023 px, so it depends on the data which size shows it.
- gauge, `libm-math`, `fixed-point`, `integer-math`, `cordic-math`: wrong at
  128x64 and 320x240, right at 480x320 and 800x480, wrong from 1024x1024 up.
- gauge_needle, `floating-point`: wrong at 480x320 and 800x480, right at
  1024x1024, wrong from 1280x1280 up. `cordic-math`: wrong at 1280x1280 and
  2560x2560 only.

## Source lines, evidence and ideas

Each cause was confirmed by changing that line in a temporary copy of the
library and measuring again at some of the sizes that were wrong (and, for the
ring, at others). No change is part of this crate, and `src/` is as
it was. The ideas are not tested further (stack, flash, draw calls, the
library's baselines).

### L: line, smooth_line, curve

`src/chart/line.rs:554` and `:564`, `(offset / range).to_number()`: the
position, a fraction from 0 to 1, takes a round trip through `Number` before it
is multiplied by the plot's size.

- `integer-math`: `src/math/mod.rs:319` cuts it to 1/1000, so the error is up
  to `1 + (size - 1) / 1000` px: 1.08 px at 128x64, 1.29 px at 320x240, 4.96 px
  at 4096x4096.
- `fixed-point`: `src/math/mod.rs:307` cuts it to 1/65536: 1.02 px at 4096x4096.

Without the round trip both backends are right (0.999 px or less; probed at
128x64 and 4096x4096 with `integer-math`, 2560x2560 and 4096x4096 with
`fixed-point`).

Idea: keep the fraction in `f32`, as `ScatterChart` does.

### G1: gauge arc ends (320x240)

`src/chart/gauge.rs:1641` and `:1646`, `as i32` in `arc_offset`: the ends of the
arcs' line segments are cut towards the centre, so the inner rim lies 1.516 px
inside. With rounded ends 320x240 is right (1.32 px) with `libm-math`.

Idea: round.

### G2: gauge arcs drawn as line segments (128x64 and large displays)

`src/chart/gauge.rs:435`, `draw_arc_segments` (60 segments for the background,
line 341):

- At 128x64 (radius 20) the segments are under 2 px long and 8 px wide, and the
  ring has wrong pixels 3 px from any edge: background over a zone, holes.
- On large displays the chords leave the circle, up to 3.9 px at 4096x4096.

With the library's own `draw_arcs_ring` in its place the error is 0.000 px with
`libm-math` at 128x64, 320x240, 480x320, 800x480, 1024x1024, 2048x2048 and
4096x4096. More segments alone (360) do
not reach 2048x2048.

Idea: draw the ring whenever the arcs do not match it, or always.

The error of the gauge saturates at about 3 to 4 px: its arcs are 8 px wide, so
no pixel of them is farther from an edge.

### N: gauge needle

`src/chart/gauge.rs:1933`, `polar`, and `:837`, `needle_dx as i32`: an
approximate sine and cosine (micromath with `floating-point`, `I16F16` with
`cordic-math`) times the length, then cut. With rounding instead of cutting
both backends are within 0.49 px.

Idea: round, and use an accurate sine and cosine as `octant_cos_sin` does.

### P: pie and donut

`src/chart/pie.rs:862` and `:863`, `Math::cos` and `Math::sin` in `direction`:
`floating-point` (`src/math/backends.rs:70` and `:75`, micromath) and
`integer-math` (angles and results in thousandths) are not accurate enough for
a large radius: 2.19 px and 2.84 px at 4096x4096. With an accurate sine and
cosine both are within 0.50 px.

Idea: compute the slice edges in `f32` with a polynomial, as `octant_cos_sin`
does for the gauge.

## Seen, but not part of a verdict

- Dashed grid lines with `floating-point` have a period of about 11.7 px
  instead of 12: `segment_length` (`src/grid/traits.rs:504`) takes micromath's
  approximate square root. The lines are in the right place.
- `LinearGrid` with a pixel spacing draws at most 64 lines
  (`src/grid/types.rs:455`), so a fine grid stops partway across a large
  display. This is independent of the backend and was found by reading, not by
  this check.

## Not covered

- Anti-aliased drawing (`anti-aliasing` forces `floating-point`).
- Text: axis labels, pie labels, titles; legend label layout against `f64`.
- Other options: area fill, other marker shapes, scatter size and colour
  mapping, connections and collision detection, smooth stacked lines, bar
  widths other than a percentage, custom gauge angles and needle shapes,
  `StandardLegend`, compact and custom legends, logarithmic axes,
  `LinearGrid`, custom and tick grids.
- Dashboard, interaction, animations, charts placed off the origin.
- Displays that are not square above 800x480, and sizes between those listed.
- Very large or very small values (other findings cover them).
- Drawing speed, stack use, and any real board.

The data is pseudo-random with fixed seeds. A "right" cell says that these
data sets are right, not that every data set is.
