# Finding: a filled line that runs backwards in x is searched for every column

**State:** open, last checked on main at `a6d866a`.
[`area-fill-order.patch`](area-fill-order.patch) is not applied, because
`src/chart/line.rs` is held by other work.

`draw_area_fill` in `src/chart/line.rs` reads the line once to see whether x ever
decreases. If it does not, a second pass fills the area. If it does, anywhere, the
line is searched from its start for **every pixel column**, and each point read is
mapped to the screen again in software floating point. A closed curve always takes
this path; so do unsorted data and a smoothed line that steps back.

## The patch

A column belongs to the first segment, in line order, that spans it. Consecutive
segments share an end point, so the columns spanned so far are a range without a
gap. A segment adds only columns to the left or the right of that range, limited to
the plot area. One pass is enough for any order of x, and the pass that looked for
backward steps goes away too.

- No public API change, no buffer, no `alloc`. No test changes.
- `draw_area_fill` takes `&mut` of the point iterator instead of a closure that
  makes one. **Keep the reference:** passed by value, the iterator is copied, which
  cost 96 bytes more stack in the curve scenes below.
- `segment_over` stays, for anti-aliased builds only: the anti-aliased line over a
  fill still searches per column. That cost is not changed here.
- The closure `fill_column` still takes an `Option`, although it is now always
  `Some`. This keeps the lines that `line-direct-fill` changes as they are.
- Where x runs backwards, columns are drawn in another order. Pixels, and how often
  each is written, stay the same.

## Results

Measured at `a6d866a`: Cortex-M33 code on QEMU 8.2.2 (`mps2-an505`,
`-icount shift=0`), rustc 1.101.0, `opt-level = "s"`, LTO, floating-point backend,
one image for each scene. **Emulated instruction counts, not time; nothing ran on a
board.** The scenes were added to a scratch copy of `tests/instr-count` and are not
stored. Curves have 16 points, the default spline and 8 subdivisions; lines have 32
points. The target is 128x64 unless noted, and all but one scene is filled.

| Scene | Instructions, without | with | Stack (bytes), without | with |
|---|--:|--:|--:|--:|
| closed curve | 9,451,750 | **1,098,450** | 3,492 | 3,476 |
| closed curve, 320x240 | 26,883,850 | **3,653,550** | 3,492 | 3,476 |
| closed curve, x and y axes | 10,327,500 | **1,204,500** | 3,492 | 3,476 |
| open curve | 1,243,300 | 1,119,200 | 2,468 | 2,452 |
| closed curve, not filled | 671,600 | 671,600 | 3,028 | 3,028 |
| line, unsorted | 936,350 | 343,550 | 1,100 | 1,084 |
| line, sorted | 336,700 | 304,900 | 1,100 | 1,084 |
| smoothed line, sorted | 3,146,150 | 2,265,850 | 1,292 | 1,188 |

**Code size** (`.text` of the image): 940 bytes less for the curves (36,800 →
35,860) and 940 to 944 less for the lines (35,240 → 34,300).

The study that proposed the change counted 10,623,250 → 1,196,250 with axes; its
axis limits are not known, so that row is not the same scene. Its other figures for
the closed curve are the same as here, to within one tick (50 instructions).

With the patch:

| Check | Result |
|---|---|
| `cargo test --all-features` (`check.sh --full`) | 5,313 passed, 0 failed, 113 ignored |
| line and curve tests, each of the five backends | pass (`check.sh every`) |
| 20,000 random charts, all features and each backend | none differs |
| `cargo fmt --check`; clippy, all targets and features, `-D warnings` | pass |
| `cargo +1.88.0 check --all-features` | pass |
| thumbv6m-none-eabi build with `no_std,basic-charts` | passes |

Of the 20,000 charts, about 15,000 are filled and draw something. Among those
(all features): 3,747 closed curves, 11,502 with unsorted x, 3,331 with gaps, 6,795
with axes, 3,902 with a grid, 2,500 smoothed lines and 3,000 anti-aliased.
`check.sh` fails if there are fewer than 10,000 of them, or 1,000 of a kind
(anti-aliased ones, which only all features draw, are not held to that).
7,579 charts are drawn in another order, which shows that the two sides really are
different builds.

## Applying it

```sh
git apply tests/no-std-run/findings/area-fill-order/area-fill-order.patch
```

Run it from the top of the repository: in a subdirectory, `git apply` skips the
patch without a word. The commit message is at the top of the patch file. Its
changelog entry is:

```
Changelog:
- Line and curve charts with an area fill draw with far fewer instructions where the line runs backwards in x, as in closed curves, and with fewer elsewhere; the pixels are unchanged.
```

## Other findings that change the same function

### [`line-direct-fill`](../line-direct-fill/): both apply, in either order

It changes how one column is sent (`fill_solid` instead of a styled `Line`), this
patch which columns are drawn from which segment. **No merged version is needed:**
both orders apply without a conflict and give the same `src/`.

This holds for the version of that patch at `fc2629e`, which was in review when this
was written. The version stored at `a6d866a` does not apply to `a6d866a` at all,
with or without this patch, since `42378a3` rewrote the loop of the polyline.

`check.sh --on <that patch>` passes: with it on both sides, no chart differs. The
two add up:

| Scene | Neither | `line-direct-fill` | This patch | Both |
|---|--:|--:|--:|--:|
| closed curve | 9,451,750 | 9,239,900 | 1,098,450 | **887,300** |
| closed curve, 320x240 | 26,883,850 | 24,303,950 | 3,653,550 | **1,074,800** |
| closed curve, axes | 10,327,500 | 10,122,850 | 1,204,500 | **1,000,550** |
| line, unsorted | 936,350 | 808,350 | 343,550 | **215,900** |
| line, sorted | 336,700 | 195,950 | 304,900 | **164,350** |

Only `line-direct-fill` changes draw calls and the tests that pin them.

### [`fill-cost`](../fill-cost/): replaced by this patch

It found the same fault for smoothed lines and has the same rule. Its patch no longer
applies at `a6d866a`. Its test `tests/line_area_fill_order.rs`, which pins the
rule, is not part of this patch.

### [`smooth-fill-holes`](../smooth-fill-holes/): a different rule, choose one

It fills a column from the **highest** segment, which changes pictures on purpose.
The range used here is only right for the **first** segment: a later segment that
passes higher over a column would have to fill it again. None of its patches applies
at `a6d866a`, with or without this one. If its rule is wanted, decide that first.

## Check

```sh
./check.sh                   # all features, about a minute on four processors
./check.sh every             # and the five backends, one after the other
./check.sh --full            # the whole test suite as well, about four minutes
./check.sh --on <patch>      # with another patch on both sides
./check.sh --tree <dir>      # another checkout of the library
./check.sh --self-test       # damages the patch in five ways, about 1.5 minutes
```

It copies the library twice under `$TMPDIR`, applies the patch to one copy, runs the
unit, line and curve tests there, and draws the random charts with both. It compares
the colour of each pixel, how often it was written, and the result of the draw. It
also fails if fewer than 1,000 charts are drawn in another order: then the same
library was probably built for both sides. The
charts come from fixed seeds, so a run can be repeated. `--target-dir <dir>` keeps
the built dependencies for the next run. It does not measure instructions, stack or
code size.

| Status | Meaning |
|---|---|
| 0 | the tests pass and no chart differs; or the library contains the change already (`LANDED`) |
| 1 | a test fails, a chart differs, or the patch has no effect |
| 2 | wrong usage, or a tool is missing |
| 3 | a patch does not apply, or a build failed |

The self-test forgets the columns to the left, fills every column again, makes the
range one column too short, forgets its left end, and loses the last column of each
segment. The comparison must report each.
