# Placement: four faults in partial and moved pictures

Found with [`sweep-place/`](../sweep-place/) on `b0995fb`, rustc 1.100.1. The host
(x86_64 Linux) shows them without an emulator. `thumbv6m-none-eabi` on QEMU
`mps2-an385` (a Cortex-M3 that runs Cortex-M0 code) and
`riscv32imac-unknown-none-elf` on QEMU's riscv32 `virt` draw the same frames as the
host in all 600 cases of every backend, so none of these is a difference between
host and target. These are emulator results, not on-board ones. `src/**` is not
edited here: results in review hold it.

| Fault | Source | Backends | Existing fix, not on `main` |
|---|---|---|---|
| 1. A connection line that crosses a small target is left out | `src/chart/scatter.rs:911` | all five | commit `60a0f9d` |
| 2. The border or stroke of a marker is cut off at the target's edge | `src/chart/scatter.rs:684` | all five | commit `814908a` for borders; one line more for `Cross` and `X`, below |
| 3. The area fill starts a pixel lower at negative y | `src/chart/line.rs:902` | all five | commit `d078da0` |
| 4. An anti-aliased line changes with its distance from the origin | `src/chart/line.rs:1074` | `floating-point` | none found; patch below |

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

In `check.sh`: `clipped scatter 12`.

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

In `check.sh`: `moved curve 9` and `moved curve 28`.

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

**Patch:** compute the positions relative to the viewport and let the target move
them. No public API changes.

```diff
diff --git a/src/chart/line.rs b/src/chart/line.rs
--- a/src/chart/line.rs
+++ b/src/chart/line.rs
@@ -1068,14 +1072,18 @@ where
         // Anti-aliased lines always follow the raw data points.
         #[cfg(feature = "anti-aliasing")]
         if let Some(aa) = anti_alias {
+            // Relative to the viewport: f32 has too few bits for the fraction
+            // of a pixel far from the origin.
+            let origin = viewport.top_left;
+            let local = Rectangle::new(Point::zero(), viewport.size);
             crate::render::aa::draw_aa_polyline_iter(
                 points
                     .iter()
-                    .map(|p| self.transform_point_f32(p, &data_bounds, viewport)),
+                    .map(|p| self.transform_point_f32(p, &data_bounds, local)),
                 self.style.line_width as f32,
                 self.style.line_color,
                 aa,
-                target,
+                &mut target.translated(origin),
             )
             .map_err(|_| ChartError::RenderingError)?;
         }
```

Checked in a scratch copy of `b0995fb` together with the three fixes above, on the
host:

- `sweep-place properties`: no failure with any backend, with 5000 cases per chart
  type and the seeds 595 and 7;
- `cargo clippy --all-targets --all-features -- -D warnings` passes;
- `cargo test --all-features --no-fail-fast`: one test fails, `aa_line_rgb565` in
  `tests/aa_clipped_targets.rs`. This patch changes its three stored hashes, because
  its chart is not at (0, 0). Whoever applies the patch has to look at the difference
  and store them again.

In `check.sh`: `moved line 8` and `16`, `moved smoothed_line 0`, `2` and `16`.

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
