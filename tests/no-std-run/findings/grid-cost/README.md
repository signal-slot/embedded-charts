# A dashed grid costs many times a solid one without an FPU

> **Fixed on `main`**: the improvement landed as commit `369eb8a`, "perf: step
> dashed and dotted grid lines in integers", in another form than the patch kept
> here. Its test is
> [`tests/grid_pattern_cost_identity.rs`](../../../grid_pattern_cost_identity.rs).

How the landed form differs from the patch:

- Horizontal and vertical lines step in `u32`, without the correction for an
  inexact root: their length is exact since `5a7832d`, with every maths backend.
  Distances above 2^24, which an `f32` rounds, are still rounded the same way.
- A dot is still drawn as a `Circle`. Two direct `fill_solid` calls would need
  fewer instructions, but made the `curve16` stack scenario grow by 80 bytes.
- The test is an integration test, not the unit test `pattern_tests.rs`. It
  compares every draw call and the result with a copy of the old calculation,
  and pins the calls of sloping lines per backend.

The commit message gives these instruction counts for 8 lines of 280 pixels,
`floating-point`, before → after: solid 41,280 → 41,240, dashed 342,240 →
109,320, dotted 363,280 → 160,400, dash-dot 395,680 → 135,320.

[`grid-cost.patch`](grid-cost.patch), [`pattern_tests.rs`](pattern_tests.rs) and
`check.sh` are a record for commit `80843298` and apply only there. That commit
does not contain these files, which were added in `7a44f97`: take the patch and
the test from there (see [Patch](#patch)), and run `check.sh` from a current
checkout with `80843298` as its argument (without it, it checks `HEAD` and exits
with 2).

**The rest of this file is the investigation as of `80843298`, 2026-12-27.** Its
numbers, line references and statements about `main` are of that commit.

On a processor without a floating-point unit, 8 dashed horizontal lines of
280 pixels need 9 to 10 times the instructions of solid ones, dotted and dash-dot
ones 11 to 13 times. With `grid-cost.patch` it is 3 to 4 times.
**Every picture, draw call and error stays the same**, and the image gets smaller.

All counts are instructions on an emulator, not times. Nothing ran on a board.

## Cause

`PatternLine::point_at` (`src/grid/traits.rs:345-350`) turns a distance along the
line into a pixel with two `f32` multiplications and two conversions from `f32` to
`i64`. It runs twice per dash and once per dot. The loops around it (lines 384,
425 and 461) convert the position from `i64` to `f32` and compare it at every
step. On thumbv6m each of these is a call into the soft-float library. Dots also
go through the general circle code of embedded-graphics (line 508), which searches
each row for the first pixel inside the circle.

The cost grows linearly with the length of the line, so this is a constant factor.

## Patch

- **Horizontal and vertical lines step in 32-bit integers.** Plain whole steps
  would change pictures: the length comes from the maths backend, whose root is
  not exact, so the unit vector is not exactly 1. The patch keeps the difference
  from 1 as an integer and repeats the rounding of the `f32` product.
- **A dot is drawn with the two `fill_solid` calls** that the 2-pixel circle makes.
- **A line that is not clipped skips two `f64` divisions.**
- **The old calculation stays** for sloping lines, which only a direct call of
  `GridRenderer` can ask for, and for lines whose product does not fit `i32`. That
  starts at about 2,000 pixels where the root is 6 % too long (the worst case of
  `floating-point`), and at 4,194,304 pixels where it is exact.

It uses no `alloc`, changes no public item and touches only `src/grid/traits.rs`.

In a checkout of `80843298`, with the files of `7a44f97`:

```sh
git show 7a44f97:tests/no-std-run/findings/grid-cost/grid-cost.patch | git apply
mkdir -p src/grid/traits
git show 7a44f97:tests/no-std-run/findings/grid-cost/pattern_tests.rs >src/grid/traits/pattern_tests.rs
```

Both steps are needed: the patch declares the test module. It is a unit test and
not a file in `tests/` because it takes the length of a line from the private
`segment_length` of the tree it is in. So it also holds after a change of that
function.

## Instructions

8 horizontal lines, width 1, before → after:

| Pixels | Pattern | `floating-point` | `libm-math` | `fixed-point` | `integer-math` | `cordic-math` |
|---|---|---|---|---|---|---|
| 140 | solid | 20,920 → 21,000 | 21,000 → 20,960 | 20,960 → 21,040 | 20,920 → 20,920 | 20,920 → 20,920 |
| 140 | dashed | 194,720 → 59,600 | 198,600 → 63,680 | 222,440 → 87,800 | 217,920 → 83,320 | 226,280 → 91,400 |
| 140 | dotted | 245,480 → 70,600 | 250,720 → 75,000 | 274,520 → 98,960 | 270,000 → 94,440 | 278,360 → 102,720 |
| 140 | dash-dot | 255,120 → 74,840 | 260,440 → 79,360 | 284,240 → 103,320 | 279,760 → 98,800 | 288,080 → 107,080 |
| 280 | solid | 39,960 → 40,040 | 40,040 → 40,000 | 40,000 → 40,080 | 39,960 → 39,960 | 39,960 → 39,960 |
| 280 | dashed | 365,280 → 110,120 | 371,120 → 114,400 | 397,640 → 141,440 | 393,120 → 136,960 | 401,480 → 144,840 |
| 280 | dotted | 459,360 → 124,840 | 465,400 → 129,240 | 491,960 → 155,920 | 487,440 → 151,400 | 495,800 → 159,680 |
| 280 | dash-dot | 481,120 → 134,320 | 485,960 → 138,360 | 512,480 → 165,040 | 508,000 → 160,520 | 516,320 → 168,800 |

That is 27 to 40 % of the old count. Vertical lines (70 and 200 pixels) and lines
that start 50 pixels outside the target come to 28 to 50 %; `check.sh --counts`
prints them all. What `fixed-point`, `integer-math` and `cordic-math` need more is
mostly the length of each line (`segment_length`), which this patch leaves alone.

The target is `thumbv6m-none-eabi` release code (`opt-level = "s"`, LTO, rustc
1.100.1) on QEMU 8.2.2 `mps2-an385`, a Cortex-M3 running Cortex-M0 code. The
display is 320x240 and has only `draw_iter`. The counts come from SysTick with
`-icount shift=0`, in steps of 40 instructions, so 40 or 80 more or less mean
nothing. Loops of 2,000, 200,000 and 2,000,000 instructions were counted exactly.
The study `insn-data` counted with a plugin and another display, so its numbers
differ (solid 65,800, dashed 386,600 to 423,300).

### What gets more expensive

| Line | Change |
|---|---|
| Sloping, dashed | +7 % at 140 pixels, +11 to 12 % at 280 |
| Sloping, dash-dot | +2 to 5 % |
| Sloping, dotted | -3 to -4 % |

A line along an axis that is too long for the integer steps takes the same path as
a sloping one. No grid of the library draws sloping lines.

## Flash

Code and constants of a small thumbv6m image with one horizontal and one vertical
`LinearGrid`, in bytes:

| Backend | Before | After | Change |
|---|---|---|---|
| `floating-point` | 15,224 | 14,896 | **-328** |
| `libm-math` | 15,780 | 15,396 | **-384** |
| `fixed-point` | 15,864 | 15,508 | **-356** |
| `integer-math` | 15,680 | 15,276 | **-404** |
| `cordic-math` | 15,624 | 15,388 | **-236** |

The image that draws a dashed grid and the one that draws only a solid grid have
the same size, before and after. The pattern is a field of the style, so the code
for all patterns is linked in both.

## Check

```sh
tests/no-std-run/findings/grid-cost/check.sh [--counts] [--period <file>] 80843298
```

It applies the patch to a copy of the committed tree in `$TMPDIR` and runs the
four tests of [`pattern_tests.rs`](pattern_tests.rs) with each maths backend. Each
compares the new code with a copy of the old calculation:

| Test | Cases per backend |
|---|---|
| `random_lines_...` | 40,000 seeded lines: a third each horizontal, vertical and sloping; all four patterns; widths 0 to 40; zero length, reversed ends, ends beside the target, up to the `i32` limits; targets away from the origin; a target that refuses a call |
| `random_grids_...` | 4,000 seeded `LinearGrid`s |
| `every_length_...` | every length from 0 to 1,300 pixels, both directions, all patterns |
| `any_root_...` | up to 60,000 lengths up to 40 % off, 200 distances each: the steps do not rely on how exact a backend is |

The first three require the same calls on the draw target, in the same order, and
the same result. The lengths of dashes and gaps are constants of the library, so
only the patterns vary them.

The script then makes the new code wrong by one pixel in four ways (a dash, a
missed rounding, the end of the line, a dot) and requires that the tests fail each
time, with each backend.

It takes one to one and a half minutes on four cores. `--counts` adds the tables
above, compares the pictures on the emulator too, and takes about two minutes.

| Exit status | Meaning |
|---|---|
| 0 | All calls are the same and every wrong version was noticed. With `--counts`: the pictures are the same and every pattern along an axis is cheaper |
| 1 | One of these does not hold |
| 2 | The check could not run: wrong usage, missing tool, patch that does not apply, build error, timeout or unexpected output |

It exited with 0 at `80843298`. The landed form is not the patch, so on the
current source the script exits with 2.

**Left out of the test:** a dashed line of width 0 on a target at the `i32`
limits. There `Line` of embedded-graphics overflows and panics in a debug build,
with the old code as with the new.

## Together with `grid-pattern-period`

`grid-pattern-period.patch` of the finding `size-and-dash` corrects the length of
a line and with it the dash period. **The same patch and the same test fit both
trees; there is no second variant.** Both orders apply (with an offset). On top of
it, tested with the version of commit `880fc60`:

- All four tests pass with each backend, so the picture is that of
  `grid-pattern-period` alone.
- 280 pixels need 108,760 to 108,800 instructions dashed (before: 365,400 to
  365,440), 123,600 to 123,640 dotted and 132,720 to 132,760 dash-dot, now the
  same with every backend.
- Flash changes by -200 to -372 bytes.

`check.sh` repeats the comparison on top of that patch if `../size-and-dash` is
there. Until then:

```sh
git show 880fc60:tests/no-std-run/findings/size-and-dash/grid-pattern-period.patch >"$TMPDIR/period.patch"
tests/no-std-run/findings/grid-cost/check.sh --counts --period "$TMPDIR/period.patch" 80843298
```

No other patch stored under `tests/no-std-run/findings` at `80843298` touches
`src/grid/traits.rs`.

## Project gates

In a scratch clone with the patch and its test:

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --all-features -- -D warnings` | pass |
| `cargo test` | 2,602 passed, 0 failed, 72 ignored |
| `cargo test --all-features` | 3,815 passed, 0 failed, 120 ignored |
| `cargo +1.88.0 check --all-features` | pass |
| `cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts` | pass |

No baseline changes. The grid and axis tests (`tests/grid*.rs`, `tests/axes*.rs`,
`tests/curve_axes_grid.rs`) also pass with each backend alone, on `main` and on
top of `grid-pattern-period`.

## Proposed commit message

```text
perf: step dashed grid lines in integers

Each dash, dot and gap of a patterned grid line went through f32 products
and conversions, which are slow calls on a processor without an FPU. A
dashed grid needed 9 to 10 times the instructions of a solid one on
thumbv6m.

Horizontal and vertical lines now step in 32-bit integers that give the
same pixel as the f32 product, whatever the maths backend makes of the
length. A dot is drawn with the two fills that the circle made. Sloping
and very long lines keep the f32 calculation.

A unit test compares every draw call with a copy of the old calculation.

Changelog:
- **Dashed, dotted and dash-dot grids need about a third of the instructions on processors without an FPU.** 8 lines of 280 pixels take 110,000 to 169,000 instructions instead of 365,000 to 516,000 (thumbv6m, counted on an emulator), and a small image with a grid is 236 to 404 bytes smaller. The pictures do not change. A sloping dashed line, which only a direct call of `GridRenderer` can draw, takes up to 12 % more.
```
