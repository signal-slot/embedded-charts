# Placement: four faults in partial and moved pictures

Found with [`sweep-place/`](../sweep-place/) on `b0995fb`, rustc 1.100.1. The host
(x86_64 Linux) shows them without an emulator. `thumbv6m-none-eabi` on QEMU
`mps2-an385` (a Cortex-M3 that runs Cortex-M0 code) and
`riscv32imac-unknown-none-elf` on QEMU's riscv32 `virt` draw the same frames as the
host in all 600 cases of every backend, so none of these is a difference between
host and target. These are emulator results, not on-board ones. `src/**` is not
edited here: results in review hold it.

**State on `main` at `18bdcf4c`:** faults 1 and 3 are fixed, by `e4c1bc01` and
`aa2ffd0f`. Of fault 2, `6e079e56` fixed the border. Fault 4 is open and the only
one in the list of `check.sh`; `9cf2f314` changed which cases show it, see
[below](#the-cases-that-9cf2f314-changed). The table, the failure counts and the
line numbers that follow are those of `b0995fb`.

| Fault | Source | Backends | Existing fix, not on `main` |
|---|---|---|---|
| 1. A connection line that crosses a small target is left out | `src/chart/scatter.rs:911` | all five | commit `60a0f9d` |
| 2. The border or stroke of a marker is cut off at the target's edge | `src/chart/scatter.rs:684` | all five | commit `814908a` for borders; one line more for `Cross` and `X`, below. Or [`marker-edges.patch`](place-patches/marker-edges.patch), which does both |
| 3. The area fill starts a pixel lower at negative y | `src/chart/line.rs:902` | all five | commit `d078da0` |
| 4. An anti-aliased line changes with its distance from the origin | `src/chart/line.rs:1074` | `floating-point` | none found; [`aa-line-far-from-origin.patch`](place-patches/aa-line-far-from-origin.patch) |

Property (a) of the sweep, `translated(d)` moves the picture by `d`, failed in no
case. Faults 1 and 2 break `clipped(area)`. Faults 3 and 4 break the stricter form
of (a): a viewport moved by `d` must give the same picture.

Failed cases with `SWEEP_CASES=5000`, of those that draw something. Faults 1 and 2
are the scatter row, faults 3 and 4 the other three:

| Property | `floating-point` | `libm-math` | `fixed-point` | `integer-math` | `cordic-math` |
|---|---|---|---|---|---|
| `clipped scatter` | 215 of 3318 | 224 of 3318 | 224 of 3318 | 227 of 3323 | 224 of 3318 |
| `moved line` | 378 of 3906 | 48 of 3906 | 48 of 3906 | 47 of 3906 | 48 of 3906 |
| `moved smoothed_line` | 402 of 3827 | 41 of 3827 | 41 of 3827 | 40 of 3827 | 41 of 3827 |
| `moved curve` | 98 of 2857 | 98 of 2857 | 98 of 2857 | 98 of 2857 | 98 of 2857 |

The calls below use a viewport at (0, 0), no margins and the data
`[(0, 0), (1, 1)]` unless they say otherwise. The pixel counts were measured on the
host with a target that records every pixel.

## 1. Scatter connections vanish in a partial repaint

**Smallest call**

```rust
let chart = ScatterChart::builder()
    .margins(Margins::new(0, 0, 0, 0))
    .point_size(1)
    .with_connections(ConnectionStyle { color, width: 1, pattern: LinePattern::Solid })
    .build()?;
let viewport = Rectangle::new(Point::zero(), Size::new(41, 21));
let area = Rectangle::new(Point::new(15, 5), Size::new(10, 10));
chart.draw(&data, chart.config(), viewport, &mut display.clipped(&area))?;
```

**Expected:** the 10 pixels of the line inside `area`. **Actual:** none.

**Source:** `draw_connection_segment`, lines 899-911: a segment is drawn only if one
of its ends is within 10 pixels of the target's bounding box. The line here ends 15
and 16 pixels away from it and crosses it.

**Effect:** a program that repaints only the changed part of a display, or draws a
chart larger than the display, loses pieces of the line.

**Fix:** commit `60a0f9d`, which tests the bounding box of the segment instead. It is
on `refs/connected/origin/remotes/origin/connected/01a2ad7c-c2ed-7446-a7ad-546940ac8a63`
(tip `9cf1846`). Its change of `src/` applies to `b0995fb`. **Prefer it** to a new
patch.

**Landed** as `e4c1bc01`. `clipped scatter 12` passes since then and is no longer in
`check.sh`.

## 2. Marker borders and strokes are cut off at the edge

**Smallest calls**, with the viewport of fault 1. The marker of (0, 0) has its
centre at pixel (0, 20).

```rust
// Border of width 3 around a marker of size 5; area (3, 10), 20x11
ScatterChart::builder().margins(none).point_size(5)
    .point_border(BorderStyle { color, width: 3 })
// Marker of size 1; area (0, 0), 20x20
ScatterChart::builder().margins(none).point_size(1).point_shape(PointShape::Cross) // or X
```

| Marker | Pixels expected in `area` | Drawn |
|---|---|---|
| circle with border | 2 | 0 |
| `Cross` | 1 | 0 |
| `X` | 1 | 0 |

**Source:** `draw_point`, lines 684-697: the marker is skipped if its centre is more
than `size / 2` outside the target. Half of the border is drawn outside that radius,
and so is one side of the stroke of width 2 that `Cross` and `X` are drawn with
(lines 757 and 779).

**Fix:** commit `814908a`, on the same branch as `60a0f9d`, adds half of the border
to the radius. It does not help `Cross` and `X`: with both commits 6 of 3318 cases
still failed (`fixed-point`, 5000 cases). With this line on top of `814908a` none
does:

```diff
-        let r = radius as i64 + border_width / 2;
+        let r = radius as i64 + (border_width / 2).max(1);
```

**Stored patch:** [`marker-edges.patch`](place-patches/marker-edges.patch), with its
test, is written for `main` alone. Land either it or `814908a` with that line; see
[place-patches/README.md](place-patches/README.md).

No default case shows this fault, so `check.sh` lists none.

## 3. The area fill depends on the position

**Smallest call**

```rust
let chart = LineChart::builder().margins(none).line_color(c).fill_area(c).build()?;
chart.draw(&data, chart.config(), Rectangle::new(Point::zero(), Size::new(11, 4)), &mut a)?;
chart.draw(&data, chart.config(), Rectangle::new(Point::new(0, -100), Size::new(11, 4)), &mut b)?;
```

**Expected:** `b` is `a` moved by 100 rows. **Actual:** 5 of its 32 pixels are
missing. At (1000, 0) and (100, 100) the picture is the same.

**Source:** `draw_area_fill`, line 902: `as i32` rounds towards zero. An edge between
two rows therefore goes to the upper row where y is positive and to the lower one
where it is negative. The sum is also computed in
`f32` with the absolute position, which can lose a pixel far from the origin at
positive coordinates.

**Effect:** the filled edge of a chart moves by a pixel when the chart scrolls over
the top of the display, or is drawn through `translated`.

**Fix:** commit `d078da0`, on
`refs/connected/origin/remotes/origin/connected/01a2b19b-0701-72c6-ad1c-2497e20eefc2`
(tip `997bfe5`). It interpolates in integers. **Prefer it.** With its change of
`src/` no case fails any more with the four backends that have no fault 4.

**Landed** as `aa2ffd0f`. `moved curve 9` and `28` pass since then and are no longer
in `check.sh`.

## 4. An anti-aliased line changes far from the origin

**Smallest call** (`floating-point` with `anti-aliasing`), data
`[(0, 0), (3, 1), (7, 0)]`:

```rust
let chart = LineChart::builder().margins(none)
    .line_color(Rgb565::WHITE).anti_alias(Rgb565::BLACK).build()?;
chart.draw(&data, chart.config(), Rectangle::new(Point::new(x, 0), Size::new(100, 30)), &mut a)?;
```

**Expected:** the picture for `x = 0`, moved by `x`. **Actual:**

| `x` | Pixels with another colour, of 231 |
|---|---|
| 100, 300, 1000 | 0 |
| 3000, 10,000 | 1 |
| 100,000 | 19 |

In each default case the first pixel that differs is off by one step in one or two
channels. The case nearest to the origin differs at (991, 533)
(`moved smoothed_line 2`).

**Source:** `src/chart/line.rs:1074` passes absolute screen positions in `f32` to
`draw_aa_polyline_iter`. At 100,000 an `f32` has steps of 1/128 pixel, so the
fraction that gives the coverage is rounded (`transform_point_f32`, lines 656-658).

**Effect:** low. On a normal display the picture does not change visibly. It matters
to programs that compare frames, and to a chart at a far position in a scrolled
plane.

**Patch:** [`aa-line-far-from-origin.patch`](place-patches/aa-line-far-from-origin.patch),
with its test, in [`place-patches/`](place-patches/README.md). It computes the
positions relative to the viewport and lets the target move them. No public API
changes. It also changes the three stored hashes of `aa_line_rgb565` in
`tests/aa_clipped_targets.rs`.

An earlier patch text stood here. It was removed, because with overflow checks on it
made `translated` panic for a target whose first pixel is at the end of the `i32`
range. Do not take it from the history.

That earlier text, checked in a scratch copy of `b0995fb` together with the three
fixes above, on the host, showed no failure of `sweep-place properties` with any
backend, with 5000 cases per chart type and the seeds 595 and 7. The checks of the
stored patch are in [place-patches/README.md](place-patches/README.md).

In `check.sh`: `moved line 8` and `16`, `moved smoothed_line 0`, `16` and `18`.

### The cases that `9cf2f314` changed

After the list was made, the sweep reported 27 wrong pixels instead of 25 for
`moved smoothed_line 16`, and a failure of `moved smoothed_line 18`. Both are this
fault, not a new one. The sweep of `18bdcf4c` was run on the host against the library
before and after each commit that changed line charts:

| Commit | `line 16` | `smoothed_line 2` | `smoothed_line 16` | `smoothed_line 18` |
|---|---|---|---|---|
| parent of `9cf2f314` | 25 | 1 | 25 | passes |
| `9cf2f314` fix: smooth the anti-aliased line of a smoothed LineChart | 25 | passes | **27** | **1** |
| `7b668148` fix: blend an anti-aliased line with its area fill where it lies on it | 16 | passes | 27 | 1 |
| `42378a30`, `569a9316`, `599f5cd5`, `bc1d931d`, `c684ffaf`, `18bdcf4c` | 16 | passes | 27 | 1 |

`line 8` (13) and `smoothed_line 0` (17) are the same in all of them.

**Cause.** Until `9cf2f314` the anti-aliased line of a smoothed chart joined the data
points with straight segments. Since then it follows the curve. It is another line with
other edge pixels, so the rounding hits other ones. The positions are still absolute
`f32` values: `Mapping::place_f32` in `src/chart/line.rs` (line 555 at `18bdcf4c`),
now also used by `draw_smoothed_aa`.

**The pictures are better than before.** Line without markers, compared with the same
curve computed in `f64`; "colour steps" is the largest difference in one channel:

| Case | Viewport | Pixels of the curve | Wrong before `9cf2f314` | Wrong at `18bdcf4c` |
|---|---|---|---|---|
| 16 | (266, -288) | 737 | 327, up to 63 steps | 14, all by 1 step |
| 16, moved | (-82258, -86869) | 737 | 334, up to 63 steps | 73: 71 by 1 step, 2 faint ones drawn on one side only |
| 18 | (3, -55) | 316 | 402, up to 56 steps | 4, all by 1 step |
| 18, moved | (490, 129) | 316 | 402, up to 56 steps | 5, all by 1 step |

"Wrong" includes pixels drawn beside the curve, so it can exceed the pixels of the
curve.

**The position dependence is of equal quality.** All 27 pixels of case 16 and the one
of case 18 are off by a single colour step, as were the 25 before. In every one, the
picture near the origin has the colour of the chart drawn at (0, 0), and the one moved
away has not. For case 18 that pixel is (510, 152): `ef60` instead of `ef80`, one step
of green.

**Proof of the cause.** In a scratch copy of `18bdcf4c`, all anti-aliased lines were
computed relative to the viewport and drawn through `translated`, as the stored patch
does. Host, `floating-point`, failed cases:

| Property | 40 cases: `main` | relative | 1000 cases: `main` | relative |
|---|---|---|---|---|
| `moved line` | 2 | 0 | 61 | 0 |
| `moved smoothed_line` | 3 | 0 | 67 | 0 |

The stored `aa-line-far-from-origin.patch` is older than `draw_smoothed_aa`: it no
longer applies and does not cover smoothed lines. A fix today has to shift the mapping
once in the line chart's `draw`, before its three anti-aliased calls.

## Not a failure: drawing outside the viewport

`docs/ROBUSTNESS.md` (R2) asks charts to draw only inside their viewport. The sweep
counts how often they do not. `fixed-point`, 40 cases each; the pixels are the most
that one case wrote outside:

| Family | Cases | Pixels |
|---|---|---|
| `axes_grid` | 40 | 10,900 |
| `gauge` | 32 | 2107 |
| `legend` | 32 | 820 |
| `pie` | 26 | 5142 |
| `donut` | 26 | 4149 |
| `scatter` | 17 | 420 |
| `smoothed_line` | 14 | 85 |
| `line` | 13 | 127 |
| `stacked_lines` | 10 | 39 |
| `curve`, `bar`, `stacked_bars`, `heatmap`, `box_plot`, `error_bars` | 0 | 0 |

The large number for `axes_grid` comes from line charts whose data is outside the
range of their axes: the line goes on outside the plot, in one case of 5000 more than
30,000 pixels away. A second chart on the same display is painted over. Commit
`4574db0` ("test: check that every chart draws only inside its viewport"), not on
`main`, already names this and other causes in its ignored tests.
