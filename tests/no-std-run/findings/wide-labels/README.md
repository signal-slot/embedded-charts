# Axis labels that run over the axis line

A label of a vertical axis is centred `label_offset` pixels from the axis,
however wide it is. A wide label therefore covers the axis line and the plot
area: "100" does so in the default style, "10" in `AxisStyle::minimal()`.

Reproduced on `main` at `e5e7efc` on the host, through the public API, with the
same result on all five maths backends. No emulator run or board shows the
fault itself; stack was measured on QEMU. `src/**` is not edited here.

```sh
tests/no-std-run/findings/wide-labels/check.sh             # exit 1: overlap
tests/no-std-run/findings/wide-labels/check.sh --patched   # exit 0: gone
```

`--tick-labels` and `--label-colour` apply those stored patches first.
`check.sh --help` lists the exit codes. Every measured case is in
`target/check/<backend>.txt`.

**The patch does not clear the tick marks.** It keeps labels off the axis line
and out of the plot area. On a left axis they still touch the tick marks, as
one- and two-character labels do today. Clearing those needs a
[setting](#settings), or a [decision](#decision-for-the-owner) about the
default style.

## Fault or setting?

A fault, in `calculate_label_position`, `src/axes/linear.rs:597`:

- `AxisStyle::label_offset` is documented as "Spacing between the axis and
  labels" (`src/axes/style.rs:20`). For "100" in the default style that spacing
  is negative. No document or test says that the value is measured to the
  label's centre.
- The library's own `presets::percentage_axis()` (0 to 100) shows it.
- The caller sets one offset per axis, but the labels differ in width and may
  come from data. `LabelStyle::alignment` could help, but nothing reads it.

Existing tests check only that the offset is stored and does not overflow.
`docs/DISPLAYS.md` uses offset 10 with ticks of 2, for two-character labels;
they are clear and do not move.

## Label width against overlap

The range is the label's nearest and farthest pixel column, counted outwards
from the axis (column 0). The farthest column is also the margin the label
needs: with a smaller one it is cut at the display's edge. **L** = on the axis
line or in the plot area, **t** = in the columns of a tick mark.

| Left axis | Default (offset 8, ticks 10, line 3) | | `minimal()` (4, 3, 1) | | `professional()` (10, 8, 1) | |
|---|---|---|---|---|---|---|
| Characters | before | after | before | after | before | after |
| 1 | 6..10 t | same | 2..6 t | same | 8..12 t | same |
| 2 | 3..13 t | same | -1..9 **L** t | 2..12 t | 5..15 t | same |
| 3 | 0..16 **L** t | 3..19 t | -4..12 **L** t | 2..18 t | 2..18 t | same |
| 4 | -3..19 **L** t | 3..25 t | -7..15 **L** t | 2..24 t | -1..21 **L** t | 2..24 t |
| 5 | -6..22 **L** t | 3..31 t | -10..18 **L** t | 2..30 t | -4..24 **L** t | 2..30 t |
| 6 | -9..25 **L** t | 3..37 t | -13..21 **L** t | 2..36 t | -7..27 **L** t | 2..36 t |

On a **right axis** the columns are the same, but tick marks point into the plot
area, away from the labels:

| Right axis | Default | | `minimal()` | | `professional()` | |
|---|---|---|---|---|---|---|
| Characters | before | after | before | after | before | after |
| 1 | clear | same | clear | same | clear | same |
| 2 | clear | same | **L** t | clear | clear | same |
| 3 | **L** t | clear | **L** t | clear | clear | same |
| 4 to 6 | **L** t | clear | **L** t | clear | **L** t | clear |

- **User offsets.** Unpatched, a label of n characters is clear of the line if
  `label_offset > half line + 3n - 1` (half line: 1 for the default width of 3).
  Offsets 0 to 30 were measured. With the patch every offset is clear.
- **Edge of the display.** In the three presets, labels of up to six characters
  that move need 3 to 15 pixels more margin. With the default chart margin of 10, a two-character label
  in the default style already loses 3 columns today.
- **With the tick-labels patches** the widths and columns are the same; there
  are more wide labels. `minimal_y_axis(0.0, 1.0)` then shows "0.5" across the
  line. "0.5" and "100" need the same room.

## The patch

[wide-labels.patch](wide-labels.patch) moves a label outwards only if it would
reach the axis line (or the plot area, if no line is drawn), and leaves one free
pixel. Labels that were clear of the line do not move; `check.sh` tests this.
Moved labels end in one column: for the default style the column where "10" ends
today. The patch also corrects the comment of `label_offset`. No `alloc`, no
public API change, integer arithmetic only. Horizontal axes are not touched.

### Why it does not clear the tick marks

The default style puts label centres at 8 and draws ticks to 10, so on a left
axis every label is among the tick marks, even "5". Clearing them was tried:

- "5" moves from columns 6..10 to 12..16. With the default chart margin of 10 it
  disappears from the display. "100" would need a margin of 28 instead of 16;
  with 20 it would lose its first digit, which is worse than touching a tick.
- Four existing tests fail: `line_chart_axes_grid_legend` (pinned picture, one-
  and two-character labels), `test_linear_axis_drawing_all_positions`,
  `test_linear_axis_orientation_specific_drawing` and `line_styled::translated`.
- Stopping at the display's edge is no way out: the picture would then depend on
  the draw target, which `tests/chart_target_adapters.rs` forbids for clipped
  and translated targets.

### Decision for the owner

Should the default style keep labels clear of its tick marks? Then its ticks
have to become shorter or its offset larger, and all pictures with a default
left axis change. With the patch, ticks of length 2 are enough for every label
width in the default style. Nothing is changed here.

## Settings

These keep labels of up to n characters clear of ticks, line and plot area, with
or without the patch. `check.sh` tests all of them, also for shorter labels.

- Left axis: `label_offset = t + 3n + 1`, left margin at least `t + 6n`, where t
  is the length of the major ticks.
- Right axis: the same with t = half the line width, rounded down.

| `label_offset` / margin | n = 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|
| Left, default | 17 / 22 | 20 / 28 | 23 / 34 | 26 / 40 | 29 / 46 |
| Left, `minimal()` | 10 / 15 | 13 / 21 | 16 / 27 | 19 / 33 | 22 / 39 |
| Left, `professional()` | 15 / 20 | 18 / 26 | 21 / 32 | 24 / 38 | 27 / 44 |
| Right, default | 8 / 13 | 11 / 19 | 14 / 25 | 17 / 31 | 20 / 37 |
| Right, `minimal()`, `professional()` | 7 / 12 | 10 / 18 | 13 / 24 | 16 / 30 | 19 / 36 |

## Cost

| Flash, thumbv6m release images of `tests/no-alloc-link` | Before | After |
|---|---|---|
| `axes_grid` | 55,540 | 55,832 (+292) |
| `no-alloc-link` | 99,532 | 99,788 (+256) |
| `custom_dashboard` | 38,660 | 38,792 (+132) |
| `axis_scales`, `series_time` | 26,516, 20,948 | unchanged |

**Stack: 0 bytes.** Every row of `scripts/stack_usage.sh` (which draws no axis)
and `scripts/stack_usage_charts.sh` (Cortex-M33 code on QEMU `mps2-an505`) is the
same, for example line chart with axes 3,960 and with axes, grid and legend
5,048. Their picture checksums are the same too.

## Existing tests whose picture changes

None fails and no pinned checksum changes. The library was instrumented to log
each moved label during `cargo test` and `cargo test --all-features`. Outside
the random tests, only labels of three or more characters move:

| Test file | Tests |
|---|---|
| `axes_linear_comprehensive` | `test_multiple_axes_rendering` |
| `axes_linear_edge_cases` | `test_linear_axis_drawing_all_positions`, `test_linear_axis_orientation_specific_drawing` |
| `chart_redraw` | the four tests of `line::with_axes_and_grid` and of `scatter::stars_with_axes_and_grid` |
| `draw_error_propagation` | `axes::linear_axes`; `line::` `line_chart`, `smoothed_line_chart`, `anti_aliased_line_chart`, `curve_chart` |
| `line_chart_comprehensive` | `test_complex_multi_feature_scenario` |
| `line_plot_area` | `anti_aliased_line_follows_the_plain_line_over_a_wide_range` |
| `line_value_precision` | `axis_ranges_keep_their_precision` |
| `render_error_propagation` | `axes::linear_axes` |
| `stream_to_chart` | `bounds_ranged_charts_follow_an_extreme_leaving_the_window` |
| `robustness_axes` (mostly random styles and ranges) | `axis_builders_never_panic`, `f32_axis_moderate_range_never_panics`, `f32_axis_adversarial_never_panics`, `presets_and_separate_ranges_never_panic`, `i32_axis_draw_never_panics`, `regression_labels_near_i32_limits`, `zero_range_axes_never_panic` |

New: `tests/axis_label_axis_line.rs`, 3 tests. All fail without the change.

## Applying, and conflicts

```sh
git apply tests/no-std-run/findings/wide-labels/wide-labels.patch
```

| Stored patch | Result |
|---|---|
| `tick-labels`, `scale-labels`, `tick-steps-rebased` | apply together with it, before or after `tick-labels` and `scale-labels` |
| `patch-order/tick-steps.on-axes-branch`, `grid-ticks` | apply together with it |
| **`patch-order/axis-label-colour.on-axes-branch`** | **conflicts**, in either order: neighbouring lines. After it, use [wide-labels.on-label-colour.patch](wide-labels.on-label-colour.patch) |
| `label-colour/axis-label-colour`, `tick-steps/tick-steps` | do not apply to `main` themselves; their merged versions are above |

All other patches under `findings/` that apply to `main` by themselves apply
with it, one at a time.

**Stored order.** `patch-order/check.sh` could not run: its `render` branch is
not in this clone. The library patches of steps 3 to 10, 16 and 17, then
`tick-labels`, `scale-labels`, `grid-ticks` and
`wide-labels.on-label-colour.patch` were applied by hand in that order. They
apply, and `cargo test` passes (2,720). Steps 1, 2, 11 to 15, 18 and 19 were not
part of that run.

**Branches in review.** 26 of the 27 branches in this clone that change
`src/axes/linear.rs` conflict with both patches. They are mostly later versions
of one series: fractional ticks, label colour, "link less axis and grid code"
and later fixes. On the newest of its fixes, `connected/01a2b862-…`, only the
hunk at the call is rejected. This was tried there and `cargo test` passes
(2,624):

1. Pass the label: `self.calculate_label_position(tick_pos, label.as_str())`.
2. In the vertical arms of `calculate_label_position`, use
   `self.clear_label_offset(label)` in place of `self.style.label_offset`.

## Checks

In a scratch clone of `e5e7efc` with `wide-labels.patch`: `cargo fmt --check`,
clippy with all targets and features and `-D warnings`, `cargo +1.88.0 check
--all-features`, the thumbv6m-none-eabi build with `no_std,basic-charts` and
`cargo doc` pass. `cargo test`: 2,688 passed, 0 failed. `cargo test
--all-features`: 4,015, 0. `cargo test --no-default-features --features
<backend>,line --lib --tests` passes with each of the five backends.

## Not covered

- **Horizontal axes.** In the default style the tick marks of a bottom axis (10
  pixels) run down through the labels (offset 8). Not measured here.
- `required_space()` counts the offset and the font size, not the label width.
  It is unchanged.

## Draft changelog entry

```text
Changelog:
- **Labels of vertical axes no longer cover the axis line or the plot area.** A label that would reach them, such as "100" in the default style or "10" in `AxisStyle::minimal()`, is drawn further out. Such labels need more margin: 19 pixels instead of 16 for "100" in the default style. Labels that were clear of the line do not move. `AxisStyle::label_offset` is the distance to the label's centre, as before.
```
