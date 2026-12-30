# Finding: five strokes that are drawn in the wrong place

**State:** open on `main` at `b98f854`. The five patches here are tested but not
applied, because `src/` is held by other work. They are independent: each can be
taken or declined alone.

A result here holds for the commit named with it. `b98f854` is the `main` that this
text was last checked on.

| Patch | Fault | Source at `855afb4` | Backends |
|---|---|---|---|
| [1](1-scatter-repeated-point.patch) | A repeated scatter point draws a stray bar | `src/chart/scatter.rs:911` | all five |
| [2](2-aa-marker-border.patch) | The border of an anti-aliased circle marker lies inside the marker | `src/chart/scatter.rs:873-879` | `floating-point`, the only one with anti-aliasing |
| [3](3-top-right-ticks.patch) | Ticks of top and right axes are drawn into the plot | `src/axes/linear.rs:377` | all five |
| [4](4-axis-corner.patch) | Two wide axis lines leave a notch where they meet | `src/axes/linear.rs:232` | all five |
| [5](5-line-repeated-point.patch) | Line, curve and stacked line charts draw the bar of fault 1 | `src/chart/line.rs:705`, `src/chart/stacked.rs:1021` (`:1028` since `55da57f`) | all five |

Faults 1 to 4 and their patches come from a study (agent
`01a2b764-e873-7540-9324-ea8682665841`), which also saw them on an emulated
Cortex-M3 (QEMU `mps2-an385`, thumbv6m-none-eabi code). Fault 5 was found here
and seen on the host only. Nothing ran on a board.

## Decide first: patches 2, 3 and 4 change pictures

Users may rely on the old pictures. No example in `examples/` uses anti-aliased
markers or a top or right axis, but several draw both axes (patch 4).

| Patch | Old picture | New picture |
|---|---|---|
| 2 | An anti-aliased marker keeps its size whatever its border, and the border covers the outer part of the fill. | The marker grows by half the border width on each side, as it does without anti-aliasing. |
| 3 | The ticks of a top or right axis point into the plot, over the data. | They point outward, towards the labels, as those of bottom and left axes do. |
| 4 | The outer corner between two axis lines is open: 1 pixel at the default width 3, 3 by 3 at width 7. | The corner is filled, in the color of the vertical axis. |

- **2 may have been intended.** A private comment says "border drawn inside", but
  also that the marker matches the embedded-graphics circle, whose border is
  centred.
- **3:** the source comment says "upward for top axis"; the code draws downward.
- **4:** no document promises a closed corner.

Patches 1 and 5 only remove stray pixels, with one exception: if **all** points of
a series share one pixel, a line or curve chart draws no line at all, and a scatter
chart no connection wider than 1. Before, they drew one bar. A series of a single
point never drew a line. Markers are not affected.

A **stacked** line on one pixel is still drawn, at every width: it happens
whenever the plot is one pixel wide and the values are equal, and
`lines_outline_without_length` in `tests/robustness_stacked.rs` requires it since
`55da57f`. See [below](#a-line-one-pixel-wide-that-is-clipped-to-one-pixel).

Patch 4 builds its `draw_corner` only with the `line` or `scatter` feature: only
`LineChart` and `ScatterChart` call it. Without the condition every build
without both warns that the method is never used.

## Do line charts draw a stray bar for a repeated point?

**Yes**, with every backend, from width 2. Smallest call, on the default margins:

```rust
// data: (5, 0), (5, 10), (5, 10)
LineChart::builder().line_width(2).build()?.draw(&data, chart.config(), viewport, &mut display)?;
```

embedded-graphics draws a line without length as a bar one pixel wide and as high
as the stroke. At the end of the vertical line above it sticks out by half the
width: 1 pixel at widths 2 and 3, 2 at 4 and 5, 3 at 6 and 7, 4 at 8 and 9. Where
the line goes on in a flat direction the bar is hidden.

| Chart | Stray bar | Smallest known case |
|---|---|---|
| `LineChart` | yes | above |
| `LineChart`, dashed | cannot happen | a line chart has no dash pattern; only scatter connections do, and patch 1 covers those |
| `LineChart::smooth(true)` | yes, **without** a repeated point | (5, 0), (5, 1) .. (5, 10), 16 subdivisions, width 3: neighbouring points of the curve share a pixel |
| `CurveChart` | yes, **without** a repeated point | the same data, width 3 |
| `AnimatedStackedLineChart` | yes, where there are more points than columns | values 0, 0, 10, 10, 0 in a plot 3 pixels wide, width 2 |
| `LineChart`, anti-aliased | not tested | another code path, `draw_aa_polyline_iter` |

In a stacked chart x follows the index, so two points share a pixel only if the
series is longer than the plot is wide, for example 200 points on 128 columns.

Patch 5 skips such a segment in `draw_polyline` and in the outline loop of
`stacked.rs`, there unless the whole line is on one pixel. It also saves draw calls:
13 of 248 in the smoothed line of `tests/smoothed_line_draw_calls.rs`, whose picture
stays the same.

## A line one pixel wide that is clipped to one pixel

Such a line has two equal ends as well, but its pixel belongs to the picture. The
first text of patches 1 and 5 lost it; the text here keeps it.

| Patch | Was the pixel lost? | Case |
|---|---|---|
| 1 | **yes** | A scatter chart clips connections to the axis ranges. On axes of 0 to 64, the line from (-8, 8) to (8, -8) touches the plot only in its corner pixel. |
| 5, `AnimatedStackedLineChart` | **yes**, in a plot one pixel wide | Negative stacks are clamped to the baseline: values -5 and -3 leave one pixel there. In a wider plot the ends of the series are in different columns, so the line has other segments, which cover the pixel. |
| 5, `LineChart` and `CurveChart` | **no** | They do not clip a line to the plot. A point outside the axis ranges keeps its place outside, up to 65,536 pixels away, and only the display or, for a curve, the viewport cuts the pixels. The segment keeps its length. |

So the patches now keep the pixel:

- **Patch 1** skips a segment without length only if it is wider than one pixel. At
  width 1 there is no bar to remove: embedded-graphics draws just that pixel.
- **Patch 5, `stacked.rs`,** skips a segment without length if another segment of
  the line has one, which then covers the pixel. If none has, the last segment is
  drawn, once and at its width. The rule of patch 1 is not enough here: it would
  drop the outline that `lines_outline_without_length` requires at width 20 and more.
- **Patch 5, `draw_polyline` of `line.rs`,** skips every such segment, as before.

[`clipped_pixel.rs`](clipped_pixel.rs) shows all three rows. It is not part of a
patch, so that it also judges a patch whose own test is old. The stacked case is in
the test of patch 5 too; the scatter case is on `main` in `tests/scatter_mutants.rs`
since `e885a55`.

**Patch 2 changes `tests/scatter_mutants.rs`** as well. A test there wants no fill
inside a border of width 6 or 7 on a marker of size 12. That holds only while the
whole border is inside. With half of it inside, the fill is gone from width 12, so
the test now takes 12 and 13. On a commit without that file, apply patch 2 with
`--exclude=tests/scatter_mutants.rs`, as `check.sh` does.

## Check

```sh
tests/no-std-run/findings/strokes/check.sh [<commit>]    # 1 to 4 minutes on 4 cores
```

`TMPDIR` must be set, and not to `/tmp`. The script copies the commit (default:
`HEAD`) there and

1. runs each regression test without its patch, where it must fail, and with that
   patch alone, where it must pass, on each backend that has the fault;
2. applies all patches together and runs all regression tests on each backend,
   and with every feature also the five test files with changed stored values,
   `robustness_stacked.rs`, which patch 5 must not break, and, if the commit has
   it, `scatter_mutants.rs`.
   It also builds the patched library with `integer-math` and no chart feature,
   with warnings denied;
3. runs `clipped_pixel.rs` without a patch, with patch 1 or 5 alone and with all
   patches, on each backend. It must always pass;
4. if the finding `line-joints` is next to this directory, applies its two patches
   to a copy. There the test of patch 5 must fail without
   [5 on line-joints](5-line-repeated-point.on-line-joints.patch) and pass with it,
   on all five backends, and `clipped_pixel.rs` and the tests of that finding must
   pass too. Without the
   finding, with its first text (`18e174d`), or if one of the two fixes is in
   `src/` already, it prints `SKIPPED` and the reason. It looks at the text of the
   patch, not at a commit; any newer text must work.

**On `b98f854` it ends with status 0**, and prints `SKIPPED` for step 4, because
`line-joints` is there in its first text. With the corrected text ported to
`b98f854`, see [below](#patch-5-on-line-joints), step 4 runs and it ends with 0 as
well. With the corrected text as it is in `624e6a3` it ends with 1: those patches do
not apply to `b98f854`.

With a wrong text of one patch it ends with 1 (tried on `b98f854`):

| Wrong text | What fails |
|---|---|
| 1, both files, first text | `clipped_pixel` with patch 1 and with all, on all five backends; `scatter_mutants` |
| 2, first text | `scatter_mutants` |
| 5, that skips every stacked segment without length | `clipped_pixel` and `line_repeated_point` with patch 5 and with all, on all five backends; `robustness_stacked` |
| 5, that skips them from width 2, as patch 1 does | `line_repeated_point` with patch 5 and with all, on all five backends; `robustness_stacked` |
| 5 on line-joints, that skips every one, with that finding ported | `clipped_pixel` and `line_repeated_point` in step 4, on all five backends; `robustness_stacked` there |

| Status | Meaning |
|---|---|
| 0 | every patch cures its fault, or the fault is already fixed in `src/`; all work together |
| 1 | a check failed: a patch is damaged, does not apply, build or help, or a test gives no result |
| 2 | wrong usage, a tool is missing, or a step of the script failed |

If a patch does not apply, the script tries its `.on-*.patch` version. Those three
were made for other trees, so apart from step 4 the script only compares the SHA-256
sums of those that it does not need; after a deliberate edit, change the sums in the script.

Also tried on a scratch commit: with all five patches already in `src/` it ends with
0. The trials that follow were made with earlier texts of the patches. With four
damaged patches (a condition, a stored value, a context line, a hunk header) and one
damaged `.on-*` file it ended with 1 and named each of the five.

Step 4 also noticed a damaged version when its sum in the script was changed along
with it: cut off, with either of its two conditions made useless, or with the joint
starting at the wrong point, it ended with 1.

## Stored values that change

| Patch | Test file | Change |
|---|---|---|
| 2 | `scatter_mutants.rs` | the border widths 6 and 7 become 12 and 13, see [above](#a-line-one-pixel-wide-that-is-clipped-to-one-pixel) |
| 2 | `aa_clipped_targets.rs`, `aa_pie_scatter_variants_baseline.rs`, `aa_scatter_border.rs` | 3, 5 and 4 values: bordered markers are larger |
| 4 | `chart_draw_call_counts.rs` | the bound for line, axes, grid and legend goes from 88 to 89 calls |
| 5 | `smoothed_line_draw_calls.rs` | 248 calls and 653 pixels become 235 and 640 |

## Applying

From the repository root, in any order:

```sh
git apply tests/no-std-run/findings/strokes/1-scatter-repeated-point.patch
```

### Together with other patches

"Works" means: it applied, and the tests named under "Tested" passed, on the commit
named there. Most of those are older than `b98f854`, to which many of these patches
no longer apply, see the end of this section.

| Commit or finding | With the patches here |
|---|---|
| `d0fdfd8`, scatter connections on clipped targets | 1 conflicts (same `if`): use [1 on d0fdfd8](1-scatter-repeated-point.on-d0fdfd8.patch), which puts `has_length &&` before its condition. This is the one for `main` since `e4c1bc0`. The others work. |
| `line-joints`, both patches, corrected text (`624e6a3`) | Neither patch applies to `b98f854`: both conflict in `src/chart/mod.rs`, and `line-joints.patch` in `stacked.rs` too. Port them first, see [below](#patch-5-on-line-joints). Then 5 conflicts (same loops): use [5 on line-joints](5-line-repeated-point.on-line-joints.patch). The other four were tested with it only on `bcdae5d`. |
| `55da57f`, an outline width for each segment | works; patch 5 is made for it and does not apply to older commits |
| `line-joints`, first text (`18e174d`) | **do not use:** it breaks the stack limit. The version of patch 5 for it is no longer here; it is in commit `b497f47`. |
| `place-patches` (`10fb623`), both | works |
| `axis-large` (`7d34ee1`) | works |
| `single-tick` (`cfed992`), both, on a tick-steps patch | works |
| `tick-labels` (`fd3c54d`), all three | works |
| `bc87fa6`, less axis and grid code | 3 conflicts in two comments only: use [3 on bc87fa6](3-top-right-ticks.on-bc87fa6.patch), also on `main` at `b98f854`. The others work. |
| `f64-straight` (`284fd6a`, branch `connected/01a2b785-6ff0-7312-97c9-5bb4772e83cd`), `f64-straight.patch` | works. It does the same job as `bc87fa6`; its report prefers that one. |

**Tested** with the first text of patches 1, 2 and 5, unless a line says otherwise:

- **The text here:** `check.sh` on `b98f854`, which has `d0fdfd8` as `e4c1bc0` and
  contains `55da57f`, and there also with step 4 on the ported `line-joints`, see
  [Check](#check). The items below were not repeated with it.
- **All named patches at once** (`d0fdfd8`, `line-joints` in its first text,
  `place-patches`, `axis-large`, `single-tick`, `tick-labels`) and then the five here, in the
  versions above: the regression tests of this directory, the baseline files of
  patches 2 and 4, and the two `line-joints` tests pass with all features. The
  other findings' own checks were not run.
- **1 on `d0fdfd8` and 3 on `bc87fa6`:** `check.sh` on a commit with `d0fdfd8` and
  the first text of `line-joints`, and on a merge of `bc87fa6`. Both end with
  status 0, on all five backends.
- **5 on the corrected `line-joints`:** `check.sh` on `bcdae5d` with step 4, and on
  a commit of `bcdae5d` with both `line-joints` patches in `src/`, where the five
  here also work together. Both end with status 0.
- **`f64-straight.patch`:** `check.sh` on a commit of `bcdae5d` with it ends with
  status 0.

**Warnings:** `cargo check --lib` with `RUSTFLAGS="-D warnings"` is clean on
`e30ff35` with each of the five patches alone and with all of them, in 25 feature
sets: each of the five maths backends alone, and `integer-math` with each other
feature of `Cargo.toml` except `std`, `no_std`, `alloc`, `capture`,
`static-only` and `minimal-memory`. So are the `.on-*` versions on their trees,
patch 4 on `d0fdfd8` and on `bc87fa6`, and all five with both `line-joints`
patches. `check.sh` repeats only one of these builds, `integer-math` alone.

**On `b98f854`**, tried with `git apply` only, no test run:

- These apply, each alone, and all five patches here apply on top:
  `size-and-dash/scatter-square-root.patch`, `scatter-collision.patch`,
  `chart-size/01-line-point-map.patch`, `place-patches/aa-line-far-from-origin.patch`
  and each of the two `stacked-stack` patches.
- These do not apply themselves: `grid-cost.patch`, `f64-straight.patch`,
  `large-x-fix/line-large-values.patch`, `chart-size/02-scatter-unused-code.patch`,
  `place-patches/marker-edges.patch`, both `single-tick` patches (nor the two they
  need), both `line-joints` patches, and the patches of `axis-large` and
  `tick-labels`.

### Patch 5 on line-joints

The corrected `line-joints` (`624e6a3`) still has the fault: it draws the segment
without length and only leaves out its joint. On that tree 5 of the 6 tests of
`line_repeated_point` fail without patch 5, on every backend. The version here
skips the segment. In `line.rs` the check for repeated points at the joint is then
no longer needed and is removed; in `stacked.rs` it stays, for a line on one pixel.

**Both patches of `624e6a3` must be ported first.** On `b98f854` two places
conflict; all other hunks apply:

- **`src/chart/mod.rs`, both patches:** `mod clip;` now stands between `mod bar;` and
  `mod line;`. Put `mod joint;` and its `#[cfg(..)]` after `mod clip;`.
  `scatter-joints.patch` then adds `feature = "scatter"` to that condition.
- **`src/chart/stacked.rs`, `line-joints.patch`:** `55da57f` rewrote the outline loop.
  `let mut before = start;` stays before the loop. The block `if start != end { .. }`
  with the joint goes after the closing brace of
  `if let Some(width) = outline_width(..)`, before `start = end;`.

The port only moves the added lines. It was made in a scratch copy of `b98f854` and is
not in this repository. There step 4 passes on all five backends: 5 of the 6 tests of
`line_repeated_point` fail without the version here, and all pass with it. If the
finding is ported in another way, step 4 shows whether this version fits.

**It needs no more stack.** `scripts/stack_usage.sh` (32 points, line width 1,
`floating-point`, Cortex-M33 code on QEMU `mps2-an505`, not a board), on `main`
(`bcdae5d`). The limit for `line32` is 3,700 bytes:

| Tree | `line32` | `smooth_line_bw` | `smooth_line_565` | Script |
|---|---|---|---|---|
| main | 3,684 | 4,140 | 4,436 | passes |
| with `line-joints` and `scatter-joints` | 3,692 | 4,140 | 4,436 | passes |
| with these and patch 5 on line-joints | **3,692** | 4,140 | 4,436 | passes |

Measured with the first text of patch 5 on `bcdae5d`, not on `b98f854`; the part
for `line.rs` is the same in the new one. The stack of a stacked chart was not measured.
8 bytes stay free. If the text of `line-joints.patch` changes again, step 4 of the
check shows whether this version still fits; measure the stack again too.

## Gates

In a scratch copy of `b98f854` with all five patches, patches 1 and 3 as
[1 on d0fdfd8](1-scatter-repeated-point.on-d0fdfd8.patch) and
[3 on bc87fa6](3-top-right-ticks.on-bc87fa6.patch):

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --all-features -- -D warnings` | pass |
| `cargo test` | 3,382 passed, 0 failed, 65 ignored |
| `cargo test --all-features` | 5,007 passed, 0 failed, 115 ignored |
| `cargo +1.88.0 check --all-features` | pass |
| `cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts` | pass |

On `b98f854` with patches 1 and 2 alone, `cargo test --test scatter_mutants` passes 12
tests with `--all-features` and 11 with `--features scatter`. With the default features it
passes too, but the file is then empty: `scatter` is not a default feature.

Earlier, the same commands passed in a scratch copy of `main` (`bcdae5d`) with the first text
of patch 5 on line-joints and with `line-joints` and `scatter-joints`: 2,619 tests passed, and 3,843 with all
features.

No patch adds `alloc` or a public item. Flash and time were not measured, and stack
only for patch 5 on line-joints, see above.

## Proposed commit messages

Patch 1. The study described the bar as one pixel high; it is one pixel wide.

```text
fix: draw nothing for a scatter connection without length

Two points in a row on the same pixel make a segment without a direction.
embedded-graphics draws it as a bar one pixel wide and as high as the stroke.
At width 1 that is one pixel, which stays: a line clipped to a corner of the
plot has no more.

Changelog:
- **Scatter connection lines: a repeated point no longer draws a stray bar.** Two points in a row on the same pixel drew a bar one pixel wide and as high as the line is wide, which stuck out of steep lines from width 2.
```

Patch 2:

```text
fix: centre the border of anti-aliased scatter markers on the edge

The border was drawn wholly inside the marker, while without anti-aliasing
half of it lies outside.

Changelog:
- **Anti-aliased scatter markers: the border now lies where it does without anti-aliasing.** It was drawn wholly inside the marker, so from width 2 a bordered marker and its fill were too small, by half the border width on each side.
```

Patch 3:

```text
fix: draw the ticks of top and right axes outside the plot

The renderer draws every tick down or to the left. On a top or right axis the
tick now starts its own length outside and ends on the axis.

Changelog:
- **Axes at the top or right: the ticks now point outward, towards the labels.** They were drawn into the plot, over the data.
```

Patch 4:

```text
fix: close the corner between two wide axis lines

Both lines end at the edge of the plot, so wide ones left a notch outside it.
A crate-private `draw_corner` fills it before the axes are drawn.

Changelog:
- **Line, curve and scatter charts: two wide axis lines now close the corner where they meet.** With the default width of 3 one pixel was missing, with width 7 a square of 3 by 3. A chart with both axes makes one more `fill_solid` call.
```

Patch 5:

```text
fix: draw nothing for a line segment without length

Two points in a row on the same pixel make a segment without a direction,
which embedded-graphics draws as a bar one pixel wide and as high as the
stroke. Points interpolated for a smoothed line or a curve often share a
pixel, so these showed the bar without a repeated data point.

A stacked line that is on one pixel as a whole is still drawn, at every width:
in a plot of one column there may be nothing else.

Changelog:
- **Line, curve and stacked line charts: points that share a pixel no longer draw a stray bar.** It was one pixel wide and as high as the line is wide, and stuck out at the ends and peaks of steep lines from width 2. Smoothed lines and curves showed it without a repeated point. A line or curve whose points all share one pixel now draws nothing, as a single point does; a stacked line on one pixel is still drawn.
```
