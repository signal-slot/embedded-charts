# Finding: holes under a smoothed, filled line that turns back in x

**State:** open on main (`7f208c1`). [`fill-from-the-top.patch`](fill-from-the-top.patch)
closes the holes and brings a regression test. It is not applied, because `src/`
is held by other work.

Nothing here ran on a board. "Target" is thumbv6m-none-eabi (Cortex-M0) code on
QEMU `mps2-an385`, which is a Cortex-M3. That is not an on-board result.

## The fault

The smallest known call:

```rust
// data: (0, 0), (10, 0), (10, 10), (20, 10)
LineChart::builder().smooth(true).line_color(RED).fill_area(BLUE).build()?
    .draw(&data, &config, viewport, &mut display)?;
```

In an 80x54 frame, 116 pixels under the curve keep the background colour. The
data (0,10), (5,20), (5.5,90), (10,95) shows it too (9 pixels).

- **Source:** `draw_area_fill`, `src/chart/line.rs:946-959`. When x steps back
  anywhere, each column is filled from the *first* segment that spans it. If the
  line passes the column again higher up, the part between stays bare.
- **When:** the data can be sorted. The smoothed curve turns back where two
  points are less than about a fifth as far apart as their neighbours on both
  sides. A straight line through unsorted data shows the same fault.
- **Where:** all five maths backends, the same on host and target.

### CurveChart

**Yes, `CurveChart` has the fault, and the patch cures it**, because it draws
through the same function. It depends on the interpolation. Hole pixels without
the patch, with 8 subdivisions (with it: 0 everywhere):

| Data | `CubicSpline` (default) | `CatmullRom` | `Bezier` |
|---|---|---|---|
| step: (0,0), (10,0), (10,10), (20,10) | 0 | 36 | 1 |
| close points: (0,10), (5,20), (5.5,90), (10,95) | 0 | 6 | 367 |
| even: (0,10), (3,90), (6,30), (9,60) | 0 | 0 | **466** |
| unsorted: (0,5), (10,5), (2,0), (8,10) | 129 | 108 | 90 (`integer-math` 86) |

The default cubic spline never turns back for sorted data. A Bezier curve does so
even between evenly spaced points.

## The fix

Where the line turns back, a column is filled from the **topmost** pass. Lines
whose x never decreases take the same path as before, and their pictures do not
change. No `alloc`, no buffer, no public API change.

**Chosen meaning:** "the area under the line" is everything below its highest pass
in each column. Where the curve overhangs, up to about 4 columns beside its lower
part are therefore filled as well (step data, 80x54 frame). A strict polygon would
leave those bare.

## Which text to use

The regression test is only in the main patch. Take it from there for a variant:
`git apply --include='tests/*' fill-from-the-top.patch`.

| Tree | Use | Checked |
|---|---|---|
| main (`7f208c1`), or main with `51bf91e` | `fill-from-the-top.patch` | `check.sh` on both |
| with the patch of `fill-cost` (`84662aa`) | [`on-fill-cost.patch`](on-fill-cost.patch) | `check.sh` |
| `93acec7`, or `d7f8717` after it | [`on-93acec7.patch`](on-93acec7.patch) | `check.sh` on `93acec7`; `cargo test --all-features` on both |
| `a5eedf2` with the patch of `fill-cost` | `on-fill-cost.patch`, whose first hunk (the comment) is rejected: `git apply --reject`, then edit the comment by hand | `check.sh`, on the tree with the code hunk only |
| `a5eedf2` alone | none applies: two of four hunks of the main patch are rejected | no |

- **`fill-cost` has a test that pins the cause.** Its
  `a_line_that_steps_back_fills_each_column_from_its_first_segment`
  (`tests/line_area_fill_order.rs`) fails with either text of this fix. Whoever
  lands both must rewrite it. Only two rows of its pattern change, by one pixel
  each: row 1 from `"GG       "` to `"GGR      "` and row 3 from `"GRRGG    "` to
  `"GRRGGR   "`. Its name and comments have to change as well.
- **`on-93acec7.patch` picks the highest segment only if the line turns back.**
  There, `segment_over` also tells the anti-aliased line which pixels lie on the
  fill. A first version that always took the highest segment disagreed with the
  fill in steep columns of sorted lines, and `steep_segments` and
  `many_segments` in `tests/aa_line_over_fill.rs` failed.
- **`on-fill-cost.patch`** skips the column where the segment before ended. A
  vertical segment can reach higher in that column, but the line itself covers it.

## Cost

Emulated target, `opt-level = "s"`, LTO.

**Flash** of an image that draws one smoothed, filled line (text + data, bytes):

| Backend | Before | After | Difference |
|---|---|---|---|
| `floating-point` | 28,932 | 29,288 | +356 |
| `libm-math` | 29,728 | 30,084 | +356 |
| `fixed-point` | 32,280 | 32,636 | +356 |
| `integer-math` | 30,788 | 31,144 | +356 |
| `cordic-math` | 29,008 | 29,364 | +356 |

`on-fill-cost.patch` saves about 100 bytes against `fill-cost` alone.
`on-93acec7.patch` adds 340 bytes with every backend.

**Runs of the point iterator by the fill:** unchanged. But each run now reads the
line to its end instead of stopping at the first segment that spans the column.
Every point read of a smoothed line is an evaluation of the curve. Step data,
80x54 frame, 68 columns:

| Line | Runs | Points read, before → after |
|---|---|---|
| smoothed, turning back, 8 subdivisions | 69 → 69 | 928 → 1,725 |
| smoothed, turning back, 16 subdivisions | 69 → 69 | 1,752 → 3,381 |
| smoothed, x never decreases (even data), 8 subdivisions | 2 → 2 | 50 → 50 |
| turning back, with `fill-cost` and its variant, 8 subdivisions | 1 → 1 | 25 → 25 |

So the main patch about doubles the reading for lines that turn back.
`fill-cost` with its variant avoids that. Instructions and stack were not measured.

## Running it

```sh
./check.sh                                         # this tree, about 90 s on four cores
./check.sh --patch on-93acec7.patch /path/to/tree  # a variant, on the tree it is for
./check.sh --self-test                             # damages the patch in four ways; 0 if each is refused
```

For each of the five backends, the script:

1. runs the regression test: without the patch the two tests with a turning curve
   must fail and the even one pass, with it all three must pass;
2. draws 24 pictures (6 kinds of line and curve, 4 data sets) on the host and on
   the target, without and with the patch. The checksums must be equal; the
   expected ones come from the host build of the same copy, none is stored;
3. requires that no picture has a hole with the patch, and that pictures without
   a hole did not change.

It then prints the holes, reads and image sizes used above. The reads are counted
by lines that the script adds to a host-only copy of the library.

**On this commit it ends with status 0**: the fault is there and the patch cures it.

| Status | Meaning |
|---|---|
| 0 | as above; or the fix is already in `src/`: the script says so and checks that tree as it is |
| 1 | the patch is damaged, does not apply or does not help, or host and target differ |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 4 | a program timed out (`RUN_TIMEOUT`, default 120 s) |
| 5 | a program or a step of the script failed |

It builds in a new directory under `$TMPDIR` (which must be set) and removes it, so
two runs do not share anything. It needs the Rust target `thumbv6m-none-eabi`,
`qemu-system-arm` and `size` (binutils).

## Library tests with the patch

In a copy of `7f208c1` with the main patch, all pass: `cargo test` (2,601 passed),
`cargo test --all-features` (3,810 passed), `cargo clippy --all-targets
--all-features -- -D warnings`, `cargo fmt --check`, `cargo +1.88.0 check
--all-features` and the thumbv6m-none-eabi build with `no_std,basic-charts`.
**No existing test or baseline changes.**

`cargo test --all-features` also passes on `93acec7` with its variant (3,819). On
`84662aa` with `fill-cost` and its variant, only the pinned test above fails.

## Proposed commit message

```
fix: fill the area under a smoothed line from its topmost pass

A smoothed line between unevenly spaced points can turn back in x and
pass over a pixel column more than once. The area fill took the first
segment that spans the column, so the background showed between that
segment and a later, higher one. Take the highest segment instead.

Lines whose x never decreases are drawn as before.

Changelog:
- **No more holes under smoothed, filled lines.** Where a smoothed `LineChart` line or a `CurveChart` curve turns back in x, for example at a step between close points, the area below it is now filled up to the highest part of the line. Before, background pixels showed through.
```
