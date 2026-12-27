# Finding: grids and smoothed lines leave their area on small displays

**State:** all three faults are present on `main` (`0eebc79`). The patches are
not applied: `src/` is held by results in review.

> **Before landing:** each of the two drawing patches, alone or together, raises
> the emulated peak stack of `line32` from 3684 to 3732 bytes. The reference in
> `scripts/stack_usage.sh` is 3700, so that script exits 1, and `ci.yml` runs
> it. See [Cost](#cost).

A study of charts at 128x64 down to 96x16 (at `ab1ae22`) found the faults.

| Patch | Fault | Regression test |
|---|---|---|
| [`grid-inside-area.patch`](grid-inside-area.patch) | Grid lines end one pixel past their area; a grid with an empty area still draws | `tests/grid_inside_area.rs`, `tests/grid_clip_limits.rs` |
| [`smoothed-line-inside.patch`](smoothed-line-inside.patch) | A smoothed line leaves its viewport when the margins are narrower than its swing | `tests/smoothed_line_inside_viewport.rs` |
| [`docs.patch`](docs.patch) | Wrong comments on `BarChart::new` and the compact legend | none, comments only |

The patches touch different files, so each applies alone and in any order.
None adds public API or alloc use. From the repository root:

```sh
cd "$(git rev-parse --show-toplevel)"
git apply tests/no-std-run/findings/small-display/grid-inside-area.patch
git apply tests/no-std-run/findings/small-display/smoothed-line-inside.patch
git apply tests/no-std-run/findings/small-display/docs.patch
```

**After `93acec7`** (line and curve data cut at the plot area, in review) use
[`smoothed-line-inside.after-93acec7.patch`](smoothed-line-inside.after-93acec7.patch)
instead of `smoothed-line-inside.patch`. The other two apply there unchanged.
The variant clips in `draw`, because `93acec7` no longer passes the viewport to
`draw_smoothed`, and because the anti-aliased line follows the smoothed curve
there; its test has a second case for that line. It was tested on `93acec7`
itself. `93acec7` conflicts with `main` in `src/chart/line.rs`, so the variant
was not tried on a merge of the two.

## The faults

Both drawing faults break rule R2 of `docs/ROBUSTNESS.md`. Line numbers are
those of `0eebc79`.

### 1. Grid

```rust
GridSystem::builder()
    .horizontal_linear(GridSpacing::Auto)
    .vertical_linear(GridSpacing::Auto)
    .build()
    .draw(area, &mut target)
```

The draw functions of the linear, tick-based and custom grids in
`src/grid/types.rs`, and `draw_with_axes` in `src/grid/mod.rs`, run their lines
to `linear::end`, the pixel after the area. The patch clips the target at the
start of each, to the part of the area that lies on the target. The new
`clip_area` (`pub(super)`) computes that part in `i64`, keeps the last pixel
below `i32::MAX` and returns `Rectangle::zero()` when nothing is left.

Clipping was chosen over shorter lines because shortening changed the pins of
dashed lines (from the study).

The picture changes, so four `CHART` pins in
`tests/axes_grid_render_baseline.rs` change: 1396 to 1390 lit pixels, six lines
each one pixel shorter. The study's version had another old value for
fixed-point; since `dabf2bb` all backends give the same picture.

The regression test has one case more than the study's: it also draws the
tick-based and the custom grid.

#### The overflow of the first version

As first stored (`339eea8`), `clip_area` only cut the size of the area at
`i32::MAX`. That was wrong in two ways, on all five backends:

| Viewport | What happened |
|---|---|
| `(0, 0)`, size 0 x `u32::MAX`, custom horizontal line at `i32::MAX` | panic, `attempt to add with overflow` |
| the same area with a dashed or dotted style | the drawing did not come to an end (stopped after minutes) |
| starts at `i32::MIN`, size `u32::MAX` each way | nothing drawn, although the area covers the target |

embedded-graphics keeps a clip area with one empty side as it is when it lies on
the target, so this one stayed `i32::MAX` pixels tall. A line at `i32::MAX` then
passed `clip_segment`, which pads the area, and the clipped target's `fill_solid`
overflowed while intersecting that 1 x 1 rectangle (`Point + Size` in
`embedded-graphics-core` 0.4.0, `geometry/point.rs:263`, reached from the
`target.fill_solid` call in `draw_grid_line`, `src/grid/traits.rs:257`, and in
this case from the `draw_major_line` call of `CustomGrid::draw`).
`grid_queries_never_panic` of `tests/robustness_axes.rs` found the first row. Its
inputs are random, so it does not hit this in every run.

`tests/grid_clip_limits.rs` has the first and the third row. The library passes
it without the patch, so it is a file of its own, which `check.sh` runs with the
patch only. The dashed case has no test: it would not end.

For a viewport on the target the picture is that of the first version. A
comparison of the grid types with both versions and without the patch
(`integer-math`, a 128x64 target, six styles, positions and sizes up to the
limits of `i32` and `u32`, 57,024 cases) gave no panic with this version, and no
difference from the first one except for viewports that start below -10^9.

Not covered: a target whose own bounding box reaches `i32::MAX`. A custom line
at `i32::MAX` can still overflow there; embedded-graphics cannot represent that
pixel.

### 2. Smoothed line

```rust
LineChart::builder().smooth(true).margins(Margins::all(1))
```

with values that jump between 10 and 90. The spline swings past the data by up
to an eighth of the distance between two points, and `draw_smoothed` in
`src/chart/line.rs` (from line 683) draws it wherever it goes. The patch clips
to the viewport, after the `MemoryFull` check. The swing is cut off at the edge;
wider margins show it whole. With the default margins (10) nothing left the
viewport at the sizes of the study.

### 3. Documentation

- `BarChart::new` (`src/chart/bar.rs:359, 361`) promises single blue bars with
  5 pixels between them. The defaults are four colours in turn and 2 pixels.
- `CompactLegendBuilder` and `presets::minimal_legend` (`src/legend/builder.rs`)
  do not say that nothing in the crate draws a `CompactLegend`.

## Check

```sh
tests/no-std-run/findings/small-display/check.sh            # HEAD
tests/no-std-run/findings/small-display/check.sh <commit>   # for example 93acec7
```

It applies the patches to copies of the committed tree and runs the regression
tests and the grid pins without and with them, with each of the five maths
backends alone. It takes about 40 seconds on four cores once the dependencies
are downloaded.

| Status | Meaning |
|---|---|
| 0 | every fault is there and its patch cures it, or its patch is already in the library |
| 1 | a patch is damaged, does not apply or does not cure its fault, or its test does not fail without it |
| 2 | wrong usage, a tool is missing, or a step of the script failed |

**On `0eebc79` and on `93acec7` the status is 0.** The script also compares the
patches with stored SHA-256 sums, because damage in a comment breaks no test.
After an intended edit of a patch, update the sum in `check.sh`.

Tried on scratch copies:

| Case | Status |
|---|---|
| One letter changed in a comment of `docs.patch` | 1 |
| `smoothed-line-inside.patch` cut after 39 lines | 1 |
| The custom grid's source change removed from `grid-inside-area.patch`, sum updated | 1 |
| All three patches committed to the library | 0 |
| `grid-inside-area.patch` with the source of its first version and the current tests, sum updated | 1: `grid_clip_limits` fails on all five backends |

## Tests with the patches

rustc 1.101.0. All three patches, with the corrected grid patch, on a copy of
`339eea8`, whose `src/` is that of `0eebc79`:

| Check | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --all-features -- -D warnings` | pass |
| `cargo test` | 2618 passed, 0 failed, 72 ignored |
| `cargo test --all-features` | 3836 passed, 0 failed, 120 ignored |
| `cargo +1.88.0 check --all-features` | pass |
| `cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts` | pass |
| `cargo doc --no-deps --all-features` with `-D warnings` | pass |
| `robustness_axes`, each backend alone | pass |
| `cargo test` in `hardware/chart-bench` (board reference checksums) | 102 passed, as without |

| Regression test, on each of the five backends | Without | With |
|---|---|---|
| `grid_inside_area` | 5 of 5 fail | 5 pass |
| `smoothed_line_inside_viewport` | 1 of 1 fails | 1 passes |
| `grid_clip_limits` | 2 pass | 2 pass |

On `93acec7` with its variant, `cargo test --all-features` gave 3823 passed, 0
failed, 131 ignored with the first version of the grid patch. With this version
only `check.sh` was run there.

## Cost

rustc 1.100.1, `0eebc79`. These are link-time and emulator figures; nothing ran
on a board. `docs.patch` changes comments only and was not measured alone. These
figures are those of the first version of the grid patch.

The corrected grid patch was measured on `eb9f67e` (the patches as first
stored, whose `src/` is that of `821ecec`), alone, beside the first version.
`scripts/stack_usage.sh --max 3700` gives the same rows for both: `line32` 3684 without and 3732 with either, so it still exits 1.
`scripts/stack_usage_charts.sh` gives the same table for both. The FRDM default
image is 28664 bytes without and with either; the shield image goes from 33496
to 33500 with either.

**Flash of `hardware/frdm-mcxa153`: the patches change the size of neither
image.** The sizes move by a few bytes with the build directory, so each row
below was measured in one directory, with `target` removed before every build.
Text + data in bytes:

| Image | Build directory | Before | Grid | Smoothed line | All three |
|---|---|---:|---:|---:|---:|
| default | short path | 28664 | 28664 | 28664 | 28664 |
| default | long path | 28660 | 28660 | 28660 | 28660 |
| default | below `target/` of the repository | 28664 | 28664 | 28664 | 28664 |
| shield | short path | 33496 | 33496 | 33496 | 33496 |
| shield | long path | 33500 | 33500 | 33500 | 33500 |
| shield | below `target/` of the repository | 33496 | 33496 | 33496 | 33496 |

The budget of the default image is 28672, so 8 to 12 bytes are left, with and
without the patches; the shield image has no budget. The patch in
[`../pie-title-size`](../pie-title-size/README.md) frees about 6 KB.

**Peak stack**, `scripts/stack_usage.sh` (QEMU `mps2-an505`, Cortex-M33,
opt-level `s`), bytes including the 2092-byte series. Only the rows that change:

| Scenario | Before | Grid | Smoothed line | All three | Reference |
|---|---:|---:|---:|---:|---:|
| `line32` | 3684 | **3732** | **3732** | **3732** | 3700 |
| `smooth_line_bw` | 4140 | 4140 | 4300 | 4300 | - |
| `smooth_line_565` | 4436 | 4436 | 4596 | 4596 | - |
| exit status | 0 | **1** | **1** | **1** | |

All frame checksums of that script stay the same. `line32` has neither a grid
nor smoothing, so its 48 bytes come from how the compiler arranges the code; the
exact cause was not found. Three small changes to `src/chart/line.rs`, tried on
top of all three patches, did not help. The flash columns were measured in the
"short path" directory of the table above; in the other two the growth
against the first row is the same to within 4 bytes.

| Change | `line32` | FRDM default image | Shield image |
|---|---:|---:|---:|
| none (all three patches) | 3732 | 28664 | 33496 |
| `#[inline(never)]` on `draw_polyline` | 3820 | 48704 | 53096 |
| the `if let` of `draw_polyline`, which draws one segment, in an `#[inline(never)]` function of its own | 3796 | 28712 | 33544 |
| `#[cold]` on `draw_smoothed` | 3732 | 28664 | 33496 |

So whoever lands patch 1 or 2 has to land a patch that lowers the stack of
`line32` first, or raise its reference with the reason.

`scripts/stack_usage_charts.sh` passes before and after. There `partsplain`
grows from 3756 to 3796 bytes with either patch, and the grid patch changes
three pictures without changing their stack:

| Scenario | Stack | Checksum, lit pixels before | With the grid patch |
|---|---:|---|---|
| `legendaxesgrid` | 4368 | `cd32200d`, 771 | `81b6150d`, 769 |
| `gridonly` | 5008 | `b13a8d9a`, 802 | `47613a3a`, 794 |
| `partsall` | 5048 | `cd32200d`, 771 | `81b6150d`, 769 |

`docs/STACK_AND_DRAW_CALLS.md` and `tests/stack-usage-charts/README.md` quote
these checksums; correct them when the grid patch lands.

## Proposed commit messages

### `grid-inside-area.patch`

```text
fix: keep grid lines inside the area they are drawn into

Grid lines ended one pixel past the area, and a grid with an empty area still
drew. Clip every grid to the part of its area that is on the target.

Changelog:
- **Grid lines stay inside their area.** They ended one pixel past its right and bottom edge, and a grid with an empty area still drew.
```

### `smoothed-line-inside.patch`, also for the variant

```text
fix: keep a smoothed line inside its viewport

The spline swings past the data by up to an eighth of the distance between two
points. With narrower margins it left the viewport. Clip it.

Changelog:
- **A smoothed line stays inside its viewport.** With margins narrower than the swing of its curve, it drew outside.
```

### `docs.patch`

```text
docs: correct the bar chart defaults and say that no compact legend is drawn

Changelog:
- **Docs:** `BarChart::new` names its real default colors and spacing, and the compact legend says that the crate has no renderer for it.
```
