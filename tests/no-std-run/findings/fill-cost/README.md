# Finding: the area under a line can be filled in one pass over its points

**State:** open on main (`9ee6673`).
[`line-area-fill-one-pass.patch`](line-area-fill-one-pass.patch) repairs it and
changes no picture. It is not applied, because `src/` is held by other work.

Nothing here ran on a board. "Target" is thumbv6m-none-eabi code on QEMU
`mps2-an385`, a Cortex-M3 running Cortex-M0 code. Instruction counts are
**emulator counts**, not cycles, times or measurements.

## The fault

`draw_area_fill` in `src/chart/line.rs` first reads the whole line to see
whether its screen x values ever decrease. If they do not, one more pass fills
the area. If they do, it reads the line again from its start **for every
column**, up to the first segment that spans the column. For a smoothed line,
every point read is a Catmull-Rom evaluation, and every point is also mapped to
the screen.

A smoothed line takes this path although its data is sorted, because the curve
can step back in x.

## When the slow path is taken

Calls of the curve iterator (points read, for the straight line) by the fill
alone, in a chart 128 pixels wide without margins, with every maths backend:

| Smallest input | Before | After |
|---|---|---|
| Straight line: **two points**, the second further left: x = 1, 0 | 258 | 2 |
| Smoothed, sorted: **three points**, x = 0, 1, 11 (8 subdivisions) | 1678 (`integer-math` 1679) | 18 |
| For comparison, x = 0, 1, 10: still the fast path | 36 | 18 |

Two points are never smoothed, so three is the minimum for a smoothed line.

**Why the curve steps back.** For x = 0, 1 and 1 + r, the first segment of the
curve is x(t) with

    x'(t) = (1.5 r - 3) t² + (3 - r) t + 0.5

It becomes negative when (3 - r)² > 2 (1.5 r - 3), that is for
r > (9 + √21) / 2 = 6.79: when one gap is about seven times the gap before it.
The slow path needs a step back of a whole pixel; at 128 pixels that starts at
r = 10, with 8 and with 16 subdivisions. The number depends on the width.

## The patch

The line is connected, so the columns spanned by its segments so far are a range
without gaps. A segment can add columns only at the left or the right end of that
range, and it is then the first segment to span them. This is exactly the rule
of the present code: *a column belongs to the first segment, in line order, that
spans it*. So one pass with two integers is enough, for any order of x and any
width. The pass that looked for decreasing x is not needed either, so sorted
lines are read once instead of twice.

The two ideas in the task, a block of columns per pass and a slow search only
where the curve steps back, were not needed: both read the line more often, and
a block needs a buffer.

- No `alloc`, no public API change, no buffer.
- The same columns are drawn with the same calls, each once. Only their order
  changes: columns left of the first point are drawn when the line gets there.
  A display that fails in the middle of a frame can therefore be left with
  another part of the area filled.
- `CurveChart` and `AnimatedLineChart` draw through the same function.
- The inner closure `fill_column` is left as it is, although it no longer
  needs its `Option` and its range test, so that the patch also applies to
  branches in review (below).
- The patch adds `tests/line_area_fill_order.rs`, which pins the rule for a line
  that steps back. It passes without the patch too.

## Cost

thumbv6m-none-eabi, `opt-level = "s"`, LTO, 128x64 Rgb565 frame, 8 subdivisions,
one frame including the drawing into memory. SysTick under `-icount shift=0`
resolves 40 instructions.

| Chart | Curve iterator calls of the fill | `floating-point` instructions | `integer-math` instructions |
|---|---|---|---|
| 9 unevenly spaced points, smoothed, filled | 4765 → 66 | 28,952,280 → 1,225,320 | 44,814,680 → 1,652,720 |
| the same without the fill | – | 454,680 → 454,600 | 668,600 → 668,520 |
| the same, filled, 320 pixels wide | not counted | 70,665,000 → 1,808,000 | 109,666,520 → 2,234,640 |
| 3 points, x = 0, 1, 12, smoothed, filled | 1684 → 18 | 9,050,120 → 618,560 | 14,516,840 → 728,600 |
| 12 evenly spaced points, smoothed, filled | 180 → 90 | 2,049,880 → 1,519,080 | 2,996,080 → 2,149,880 |
| 12 evenly spaced points, straight, filled | none | 446,280 → 425,320 | 572,480 → 509,560 |

`libm-math` and `cordic-math` count as `floating-point`; `fixed-point` is
between the two columns (36,085,200 → 1,417,520 in the first row). The nine
points are not those of the study that found the fault (22.7 and 36.3 million
instructions, 3,592 calls), so its numbers differ.

| | Change |
|---|---|
| Extra stack | **none**: the peak falls by 32 bytes for smoothed charts and 24 for straight ones (1172 → 1140 and 1020 → 996 bytes with `floating-point`) |
| Image with one filled, smoothed line | **608 bytes smaller** with every backend (27,276 → 26,668 with `floating-point`) |

## Pictures

873 pictures are the same before and after, with each of the five backends, on
the host and on the target: 13 lines (sorted, uneven, unsorted, falling, repeated
x, one x, two points and others) straight and with 3 and 8 subdivisions in seven
places (whole frame, cut by the axis ranges, beside the chart area, partly
outside the frame, one column, one row, 1024 pixels wide), and 600 seeded random
lines. 583 of them show the fill, and 388 took the slow path. The number of
pixels written is compared as well. Host and target also draw the same pictures
as each other.

## Library tests with the patch

In a copy of `9ee6673` with the patch, all pass:

- `cargo test` (2,591 passed) and `cargo test --all-features` (3,800 passed);
- `smoothed_fill_baseline` and the new test with each of the five backends alone;
- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo +1.88.0 check --all-features`, `cargo doc`, and the thumbv6m-none-eabi
  build with `no_std,basic-charts`.

No existing test or baseline changes.

## Together with other patches

"Pictures" is `check.sh --host-only` on a tree that has the other patch.

| Patch | Applies with this one | Pictures |
|---|---|---|
| [`large-x-fix`](../large-x-fix/) | yes, in either order | same |
| [`chart-size`](../chart-size/) 1 (`line.rs`) | yes, in either order | same (with all three) |
| [`patch-order`](../patch-order/) | yes, after all its steps; none of them changes `line.rs` | same |

No merged text is needed. Two things that are not caused by this patch:

- `large-x-fix` and `chart-size` 1 clash with **each other** in `transform_point`.
- `patch-order/check.sh` stops on `9ee6673`: its render branch `ec3fc7c` conflicts
  in `tests/backend_agreement.rs`. For the row above, a scratch copy of the script
  kept main's side of that conflict.

Branches in review, seen on 2026-12-27. None of them fixes this fault.

| Commit | This patch |
|---|---|
| `50fce80`, `7e889bc`, `6fda0b9` (gaps in a line), `a5eedf2` | applies; pictures checked on `a5eedf2`. A line with gaps is filled by one call for each connected part, so the argument above holds. |
| `f3f0081` (blends an anti-aliased line with its fill), `1e71cfa` (older) | does not apply: the function was rewritten. On `f3f0081` the same edit works, with `area.left` and `area.right` for `area_left` and `area_right`; the pictures were checked. |

## Running it

```sh
./check.sh                          # this tree, about a minute on four cores
./check.sh --host-only              # no images, no QEMU
./check.sh --backend fixed-point    # one backend
./check.sh --self-test              # damages the patch in four ways, 10 seconds
./check.sh /path/to/other/checkout
```

The script builds two private copies of the library under `$TMPDIR` (which must
be set), one with the patch. All expected values come from the other one; none is
stored. Its host builds count the calls through a line that the script adds to
both copies. It needs the Rust target `thumbv6m-none-eabi`, `qemu-system-arm`
and `size` (binutils).

| Status | Meaning |
|---|---|
| 0 | same pictures, and every filled picture reads fewer points |
| 1 | the patch does not apply, changes a picture or does not lower the calls |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 4 | a program timed out (`RUN_TIMEOUT`, default 300 s) |
| 5 | a program or a step of the script failed |

On a tree that has the patch already, it is compared with the tree without it.

`--self-test` cuts the patch off, lets it fill columns again, lets it lose
columns, and lets it read the line twice. Each must end with status 1.

## When it is applied

Commit subject: `perf: fill the area under a line in one pass over its points`

For the end of that commit's message (not for `docs/CHANGELOG.md`):

```
Changelog:
- **Filled line charts draw faster.** The area under a line is filled in one pass over its points. Before, a line that steps back in x was evaluated again for every pixel column; this includes smoothed lines through unevenly spaced points. The pictures are unchanged.
```
