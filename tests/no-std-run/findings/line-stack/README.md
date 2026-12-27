# Finding: a one-pixel line pays for the stack of a wide one

**State:** open on main (`0eebc79`). [`line-stack.patch`](line-stack.patch) is not
applied, because `src/` is held by other work.

`scripts/stack_usage.sh` fails when `line32` (a line chart of 32 points, line width
1) needs more than 3,700 bytes. Main needs 3,684. The patch lowers that by 300
bytes and changes no picture:

| `line32`, bytes | Without | With the patch | Script |
|---|--:|--:|---|
| main | 3,684 | **3,384** | passes, passes |
| main with the grid, smoothed-line and line-joints patches | 3,740 | **3,400** | **fails**, passes |

The three patches are `grid-inside-area.patch` and `smoothed-line-inside.patch` of
`small-display` (`eb9f67e`) and `line-joints.patch` of `line-joints` (`624e6a3`),
both in review.

**Two costs, see [below](#costs):** lines of width 2 and more need 48 to 56 bytes
more stack, and the FRDM image grows by 472 bytes, over its budget unless another
patch lands first.

**These are emulator results, not on-board results.** Stack is measured on QEMU
`mps2-an505` (Cortex-M33). "thumbv6m" below is Cortex-M0 code on `mps2-an385`, which
is a Cortex-M3, and "riscv32imac" is QEMU's `virt` machine.

## Cause

The scenario's own frame, `draw_line`, holds the data series (2,092 bytes) and the
chart (1,008), and `LineChart::draw` is inlined into it with about 180 bytes of its
own. Below it, `draw_polyline` (`src/chart/line.rs:644`) draws each segment as a
styled `Line` of embedded-graphics. That type draws a stroke of any width as a bundle
of parallel lines, and its iterator has the state of all of them. During
construction it exists twice, because `ParallelsIterator::new` builds it and copies it.
A line of one pixel is one Bresenham line and needs none of that.

The deepest path, frame sizes in bytes. `thumbv8m.main-none-eabi`, as the script
builds it:

| Function | main | main, patch | + 3 patches | + 3 patches, patch |
|---|--:|--:|--:|--:|
| `draw_line`, with `LineChart::draw` inlined | 3,280 | 3,280 | 3,288 | 3,296 |
| `Styled<Line>::draw` | 312 | - | 168 | - |
| `ThickPoints::new` | inlined | - | 192 | - |
| `ParallelsIterator::next_parallel` | 92 | - | 92 | - |
| `LineView::place` and the soft-float code below it | - | 104 | - | 104 |
| **Sum = measured peak** | **3,684** | **3,384** | **3,740** | **3,400** |
| for comparison: the new `draw_thin_segment` | - | 72 | - | 72 |

With the patch, the deepest call is no longer the drawing of a segment but the mapping
of a point to the screen.

**Why the clipping patches cost stack although `line32` neither clips nor smooths:**
they draw lines into a second type of target, `Clipped<D>`. `ThickPoints::new` then has
two callers, and the compiler makes it a function with a frame of its own. A cheaper
clip would not avoid that; not using the styled `Line` does.

The other processors, `floating-point`. The first rows are frames in an image with one
line chart and nothing else, where the compiler inlines `Styled<Line>::draw` too:

| | thumbv6m | with the patch | riscv32imac | with the patch |
|---|--:|--:|--:|--:|
| `main`, with the series, the chart and `draw` | 3,400 | 3,288 | 3,344 | 3,232 |
| `next_parallel` | 116 | (wide lines) | 48 | (wide lines) |
| `transform_point`, without the soft-float code below it | 104 | 104 | 64 | 64 |
| `draw_thin_segment` | - | 80 | - | 32 |
| `draw_wide_segment` | - | (176) | - | (160) |

Measured peaks, in an image with more charts (program `measure` of the finding
`stack-frames`, `4c2fd2a`):

| | thumbv6m | with the patch | riscv32imac | with the patch |
|---|--:|--:|--:|--:|
| `line_32` | 3,892 | 3,620 | 3,768 | 3,456 |
| `line_32_smoothed` | 4,364 | 3,988 | 4,184 | 3,760 |
| `curve_16` | 6,220 | 5,924 | 6,088 | 5,748 |
| `error_bars_8`, over a line | 4,500 | 4,228 | 4,328 | 4,016 |

The frames for thumbv6m and riscv32imac come from `-Z emit-stack-sizes` and
`llvm-readobj --stack-sizes`, those for thumbv8m from the disassembly, as in
`scripts/stack_usage.sh --frames`.

## The patch

`draw_polyline` calls `draw_segment`, which picks one of two functions:

- `draw_thin_segment`, width 1: a Bresenham line in one `draw_iter` call, the same
  pixels in the same order as the styled `Line`;
- `draw_wide_segment`, any other width: the styled `Line`, as before.

Both are `#[inline(never)]`. No public API change, no `alloc`, no unsafe code.

Curve charts and smoothed lines use the same function and gain as well. The regression
test `tests/line_thin_segments.rs` compares pixels, order and number of calls with the
styled `Line` for every slope up to 40x40 pixels in all directions. It passes without
the patch too: it guards the picture, not the stack.

Variants, `line32` on main (without the patch 3,684), in bytes:

| Variant | Width 1 | Width 6 | Why not |
|---|--:|--:|---|
| **the patch** | 3,384 | 3,732 | |
| wide branch not in a function of its own | 3,400 | 3,700 | **saves nothing in an image with one chart:** 3,400 to 3,416 for the frame of `main` on thumbv6m |
| the same, thin line with `Line::points()` of embedded-graphics | 3,408 | 3,724 | shares code with the styled `Line`, which then has a larger frame |
| the same, thin line inlined | 3,432 | - | less saved |

## Costs

**Stack of wide lines**, the script's scenario with another width:

| Line width 6, bytes | Without | With the patch |
|---|--:|--:|
| main | 3,684 | 3,732 (+48) |
| main with the three patches | 3,740 | 3,796 (+56) |

They still go through the styled `Line`, one call deeper. The script measures width 1
only, so its limit does not notice.

**Flash**, text + data of `hardware/frdm-mcxa153`, budget 28,672 bytes
(`hardware/README.md`; no script enforces it):

| Tree | Without | With the patch |
|---|--:|--:|
| main | 28,660 | **29,132, 460 over the budget** |
| main with the three patches | **31,892** | **32,396** |
| main with `pie-title-size.patch` (`ce63a9e`) | not measured | 22,908 |
| main with the smaller chart-bench (`656a9fb`) | not measured | 24,260 |

So land one of the last two first; both are in review. The bytes are a second copy of
the display's pixel code, which `draw_iter` inlines.

**Instructions** go down: 127,440 to 105,720 (-17 %) for `line_32` on thumbv6m.

**Other scenarios.** In `scripts/stack_usage.sh`, `smooth_line_bw` falls from
4,140 to 3,792, `smooth_line_565` from 4,436 to 4,080, and the bar, pie and anti-aliased rows do not change. In
`scripts/stack_usage_charts.sh`, `curve16` falls from 6,100 to 5,744, `errorbars8` from
4,492 to 4,152 and `partsplain` from 3,756 to 3,456; `legendaxesgrid` and `axesonly`
rise by 8. No checksum changes in either.

## Applying it

| Order | Command |
|---|---|
| after line-joints, or without it | `git apply line-stack.patch` |
| line-joints after this patch | `git apply -C1 line-joints.patch`: one of its context lines has changed |

The clipping patches apply before or after. Both orders give the same `line.rs`.

**It does not apply** to `6fda0b9`, `f3f0081` and `d7f8717` (line fixes in review),
which rewrite `draw_polyline`. There, put the three new functions in by hand and
replace the statement `Line::new(p1, p2).into_styled(line_style).draw(target)` by
`Self::draw_segment(Line::new(p1, p2), style.line_color, w, target)`. That was not
measured.

## Check

```sh
./check.sh               # floating-point, about a minute on four cores
./check.sh all           # all five backends, about three and a half minutes
./check.sh --self-test   # damages the patch in three ways, about two minutes
./check.sh --with grid-inside-area.patch --with smoothed-line-inside.patch \
           --with line-joints.patch all    # the second row of the first table
```

It copies the library, runs `scripts/stack_usage.sh` and the 90 scenarios of
[`../../an385`](../../an385/) without and with the patch, and compares peaks and
checksums. It needs `TMPDIR`, `qemu-system-arm` and the Rust targets
`thumbv8m.main-none-eabi` and `thumbv6m-none-eabi`.

| Status | Meaning |
|---|---|
| 0 | `line32` needs at least 100 bytes less, the script passes with the patch, no picture changes |
| 1 | one of these is not so |
| 2 | wrong usage, or a tool is missing |
| 3 | a patch does not apply, or a build or a run failed |

The self-test sends thin lines through the wide function (status 1), shifts pixels
(status 1) and changes a context line (status 3).

## Tests with the patch

rustc 1.100.1. "Three" is main with the three patches named above.

| Check | main, patch | three, patch |
|---|---|---|
| `cargo test` | 2,611 passed | 2,623 passed |
| `cargo test --all-features` | 3,829 passed | 3,842 passed |
| fmt, clippy with `-D warnings`, `cargo +1.88.0 check --all-features` | pass | pass |
| thumbv6m-none-eabi build with `no_std,basic-charts` | pass | pass |
| tests with `basic-charts` and `floating-point` / `libm-math` alone | 2,206 / 2,176 passed | 2,218 / 2,188 passed |
| the same with `fixed-point` / `integer-math` / `cordic-math` | 2,173 / 2,174 / 2,182 passed | 2,184 / 2,185 / 2,193 passed, **1 failed** each |
| the 90 emulator scenarios, all five backends | the same lines without and with | the same lines without and with |
| `cargo test` in `hardware/chart-bench` | 102 passed | not run |

**The one failure is not from this patch.** `grid_queries_never_panic` in
`tests/robustness_axes.rs`, a test with random input, found an input that overflows
with `grid-inside-area.patch`. With `fixed-point`, main with only that patch fails on
it too, and main without it passes. The input: `Horizontal`, `GridSpacing::Pixels(0)`,
custom positions `[2147483647]`, viewport at (0, 0) of size 0 x 4294967295.

## Proposed commit message

```
perf: draw one-pixel lines without the state of wide ones

Each segment of a line was drawn as a styled Line of embedded-graphics, which
keeps the state for a stroke of any width on the stack. For a width of one
pixel, step along the segment directly: the same pixels, in the same order and
with one call per segment.

Emulated on a Cortex-M33, a line chart of 32 points needs 3684 -> 3384 bytes
of stack. Wider lines need about 50 bytes more. The FRDM image grows by 472
bytes.

Changelog:
- **Line and curve charts with a line width of 1 need about 300 bytes less stack** and fewer instructions. The pictures are unchanged. Wider lines need about 50 bytes more.
```
