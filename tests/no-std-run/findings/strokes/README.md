# Finding: five strokes that are drawn in the wrong place

**State:** open on main (`855afb4`). The five patches here are tested but not
applied, because `src/` is held by other work. They are independent: each can be
taken or declined alone.

| Patch | Fault | Source at `855afb4` | Backends |
|---|---|---|---|
| [1](1-scatter-repeated-point.patch) | A repeated scatter point draws a stray bar | `src/chart/scatter.rs:911` | all five |
| [2](2-aa-marker-border.patch) | The border of an anti-aliased circle marker lies inside the marker | `src/chart/scatter.rs:873-879` | `floating-point`, the only one with anti-aliasing |
| [3](3-top-right-ticks.patch) | Ticks of top and right axes are drawn into the plot | `src/axes/linear.rs:377` | all five |
| [4](4-axis-corner.patch) | Two wide axis lines leave a notch where they meet | `src/axes/linear.rs:232` | all five |
| [5](5-line-repeated-point.patch) | Line, curve and stacked line charts draw the bar of fault 1 | `src/chart/line.rs:705`, `src/chart/stacked.rs:1021` | all five |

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
a series share one pixel, the chart draws no line at all. Before, it drew one bar.
A series of a single point never drew a line. Markers are not affected.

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
`stacked.rs`. It also saves draw calls: 13 of 248 in the smoothed line of
`tests/smoothed_line_draw_calls.rs`, whose picture stays the same.

## Check

```sh
tests/no-std-run/findings/strokes/check.sh [<commit>]    # about 90 s on 4 cores
```

`TMPDIR` must be set, and not to `/tmp`. The script copies the commit (default:
`HEAD`) there and

1. runs each regression test without its patch, where it must fail, and with that
   patch alone, where it must pass, on each backend that has the fault;
2. applies all patches together and runs all regression tests on each backend,
   and with every feature also the five test files with changed stored values.
   It also builds the patched library with `integer-math` and no chart feature,
   with warnings denied;
3. if the finding `line-joints` is next to this directory, applies its two patches
   to a copy. There the test of patch 5 must fail without
   [5 on line-joints](5-line-repeated-point.on-line-joints.patch) and pass with it,
   on all five backends, and the tests of that finding must pass too. Without the
   finding, with its first text (`18e174d`), or if one of the two fixes is in
   `src/` already, it prints `SKIPPED` and the reason. It looks at the text of the
   patch, not at a commit; any newer text must work.

**On this commit it ends with status 0**, and prints `SKIPPED` for step 3. With
`line-joints` of `624e6a3` added, step 3 runs and it ends with 0 as well, both on
this commit and on `main` (`bcdae5d`).

| Status | Meaning |
|---|---|
| 0 | every patch cures its fault, or the fault is already fixed in `src/`; all work together |
| 1 | a check failed: a patch is damaged, does not apply, build or help, or a test gives no result |
| 2 | wrong usage, a tool is missing, or a step of the script failed |

If a patch does not apply, the script tries its `.on-*.patch` version. Those three
do not fit `main`, so apart from step 3 the script only compares their SHA-256 sums
there; after a deliberate edit, change the sums in the script.

Also tried on scratch commits: with all five patches already in `src/` it ends with
0. With four damaged patches (a condition, a stored value, a context line, a hunk
header) and one damaged `.on-*` file it ends with 1 and names each of the five.

Step 3 also notices a damaged version when its sum in the script is changed along
with it: cut off, with either of its two conditions made useless, or with the joint
starting at the wrong point, it ends with 1.

## Stored values that change

| Patch | Test file | Change |
|---|---|---|
| 2 | `aa_clipped_targets.rs`, `aa_pie_scatter_variants_baseline.rs`, `aa_scatter_border.rs` | 3, 5 and 4 values: bordered markers are larger |
| 4 | `chart_draw_call_counts.rs` | the bound for line, axes, grid and legend goes from 88 to 89 calls |
| 5 | `smoothed_line_draw_calls.rs` | 248 calls and 653 pixels become 235 and 640 |

## Applying

From the repository root, in any order:

```sh
git apply tests/no-std-run/findings/strokes/1-scatter-repeated-point.patch
```

### Together with other patches

"Works" means: it applies, and the tests named under "Tested" pass.

| Commit or finding | With the patches here |
|---|---|
| `d0fdfd8`, scatter connections on clipped targets | 1 conflicts (same `if`): use [1 on d0fdfd8](1-scatter-repeated-point.on-d0fdfd8.patch), which keeps its condition behind `p1 != p2 &&`. The others work. |
| `line-joints`, both patches, corrected text (`624e6a3`) | 5 conflicts (same loops): use [5 on line-joints](5-line-repeated-point.on-line-joints.patch), see [below](#patch-5-on-line-joints). The others work. |
| `line-joints`, first text (`18e174d`) | **do not use:** it breaks the stack limit. The version of patch 5 for it is no longer here; it is in commit `b497f47`. |
| `place-patches` (`10fb623`), both | works |
| `axis-large` (`7d34ee1`) | works |
| `single-tick` (`cfed992`), both, on a tick-steps patch | works |
| `tick-labels` (`fd3c54d`), all three | works |
| `bc87fa6`, less axis and grid code | 3 conflicts in two comments only: use [3 on bc87fa6](3-top-right-ticks.on-bc87fa6.patch). The others work. |
| `f64-straight` (`284fd6a`, branch `connected/01a2b785-6ff0-7312-97c9-5bb4772e83cd`), `f64-straight.patch` | works. It does the same job as `bc87fa6`; its report prefers that one. |

**Tested:**

- **All named patches at once** (`d0fdfd8`, `line-joints` in its first text,
  `place-patches`, `axis-large`, `single-tick`, `tick-labels`) and then the five here, in the
  versions above: the regression tests of this directory, the baseline files of
  patches 2 and 4, and the two `line-joints` tests pass with all features. The
  other findings' own checks were not run.
- **1 on `d0fdfd8` and 3 on `bc87fa6`:** `check.sh` on a commit with `d0fdfd8` and
  the first text of `line-joints`, and on a merge of `bc87fa6`. Both end with
  status 0, on all five backends.
- **5 on the corrected `line-joints`:** `check.sh` on `bcdae5d` with step 3, and on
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

Each patch also applies, without having been tested, on top of
`size-and-dash/scatter-square-root.patch`, `grid-cost.patch`,
`large-x-fix/line-large-values.patch`, `scatter-collision.patch`, the three
`chart-size` patches and the two `stacked-stack` patches.
`label-colour/axis-label-colour.patch` no longer applies to `main` itself.

### Patch 5 on line-joints

The corrected `line-joints` still has the fault: it draws the segment without
length and only leaves out its joint. On that tree all 4 tests of
`line_repeated_point` fail without patch 5, on every backend. The version here
skips the segment, so the check for repeated points at the joint is no longer
needed and is removed.

**It needs no more stack.** `scripts/stack_usage.sh` (32 points, line width 1,
`floating-point`, Cortex-M33 code on QEMU `mps2-an505`, not a board), on `main`
(`bcdae5d`). The limit for `line32` is 3,700 bytes:

| Tree | `line32` | `smooth_line_bw` | `smooth_line_565` | Script |
|---|---|---|---|---|
| main | 3,684 | 4,140 | 4,436 | passes |
| with `line-joints` and `scatter-joints` | 3,692 | 4,140 | 4,436 | passes |
| with these and patch 5 on line-joints | **3,692** | 4,140 | 4,436 | passes |

8 bytes stay free. If the text of `line-joints.patch` changes again, step 3 of the
check shows whether this version still fits; measure the stack again too.

## Gates

In a scratch copy of `855afb4` with all five patches:

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --all-features -- -D warnings` | pass |
| `cargo test` | 2,603 passed, 0 failed, 72 ignored |
| `cargo test --all-features` | 3,820 passed, 0 failed, 120 ignored |
| `cargo +1.88.0 check --all-features` | pass |
| `cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts` | pass |

The same commands pass in a scratch copy of `main` (`bcdae5d`) with `line-joints`,
`scatter-joints` and patch 5 on line-joints: 2,619 tests passed, and 3,843 with all
features.

No patch adds `alloc` or a public item. Flash and time were not measured, and stack
only for patch 5 on line-joints, see above.

## Proposed commit messages

Patch 1. The study described the bar as one pixel high; it is one pixel wide.

```text
fix: draw nothing for a scatter connection without length

Two points in a row on the same pixel make a segment without a direction.
embedded-graphics draws it as a bar one pixel wide and as high as the stroke.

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

Changelog:
- **Line, curve and stacked line charts: points that share a pixel no longer draw a stray bar.** It was one pixel wide and as high as the line is wide, and stuck out at the ends and peaks of steep lines from width 2. Smoothed lines and curves showed it without a repeated point. A series whose points all share one pixel now draws no line, as a single point does.
```
