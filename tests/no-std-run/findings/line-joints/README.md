# Finding: open corners where a wide line turns

**State:** open on main (`0538814`), where everything below was measured unless
another commit is named. [`line-joints.patch`](line-joints.patch) closes the corners
of line, curve and stacked line charts, and
[`scatter-joints.patch`](scatter-joints.patch) those of scatter connection lines.
Neither is applied, because `src/` is held by other work.

The first text of the patch (commit `18e174d`) broke the limit of
`scripts/stack_usage.sh` and must not land; see [the cost](#2-what-does-it-cost).
The text here draws the same pictures and stays within the limit.

Nothing here ran on a board. "Target" is thumbv6m-none-eabi (Cortex-M0) code on
QEMU `mps2-an385`, which is a Cortex-M3. The stack limit is measured on QEMU
`mps2-an505`, a Cortex-M33. Neither is an on-board result.

## The fault

The smallest known call:

```rust
// data: (0, 0), (50, 50), (100, 0) on a plot with 1 px per unit
LineChart::builder().line_width(6).build()?.draw(&data, &config, viewport, &mut display)?;
```

One background pixel shows on the outer side of the corner. In the pictures below
it is 1 to 9 pixels, from a line width of 6.

- **Cause:** each segment is an embedded-graphics `Line` of its own with square
  ends, so two of them leave a wedge open where the line turns.
- **Source:** `draw_polyline`, `src/chart/line.rs:659` (`LineChart`, `CurveChart`);
  the outline loop, `src/chart/stacked.rs:1023`; `draw_connection_segment`,
  `src/chart/scatter.rs:923`.
- **Where:** all five maths backends, the same on host and target.

"Open" means: background inside the wedge, more than 1 px inside the straight edge
between the outer corners of the two strokes. One pixel is allowed because end
points are cut to whole pixels.

## The fix

A new private module `src/chart/joint.rs` with
`draw_joint([before, at, after], width, color, target)`. For widths of 3 and more it
fills the triangle between the joint and the two outer corners, in integer
arithmetic. It draws nothing where the corners are at most a pixel apart or the
line does not turn. No `alloc`, no public API change.

It fills the triangle itself, in one `draw_iter` call, **and not with
embedded-graphics' `Triangle`**. That one shares code with `Line`; once both use
it, the compiler no longer inlines it, and then every line needs more stack, also
one of a single pixel.

- **A corner is closed to a straight edge (a bevel joint), not to a round or
  pointed one.**
- A repeated point has no direction, so the joint waits for the next point.
- In a stacked chart only peaks get a joint, because the layers underneath are
  drawn over a valley. The first layer has none underneath: its valleys get one too.
- Neighbouring segments can have different widths, because a stroke that is too
  long for its width is drawn thinner. The joint takes the smaller one, and there
  is none next to a segment that is not drawn.
- Widths 1 and 2 are unchanged. From width 3 most pictures with a corner change by
  a few pixels, also where the corner was not open by more than 1 px.
- **The pixels are exactly those of `Triangle`:** the ones inside, and the ones that
  a line of one pixel along an edge would have. A unit test in `joint.rs` compares
  them.
- **Coordinates far outside do not overflow.** Pixels are tried only within the
  target. Nothing is drawn for a segment longer than 2^26 pixels or a corner within
  256 of the limits of `i32`; the charts draw no stroke that long. The first text
  overflowed there. Unit tests cover it, with overflow checks.

## Answers to the three open questions

### 1. Do scatter connection lines have open corners?

**Yes, with every backend.** `scatter-joints.patch` closes them. Pictures with an
open corner, of 40 per row (4 data sets, widths 1 to 10), and the most open pixels
in one picture:

| Lines | `floating-point` | `libm-math` | `fixed-point` | `integer-math` | `cordic-math` | with the patches |
|---|---|---|---|---|---|---|
| scatter, markers of size 0 | 14, 9 px | 14, 9 px | 14, 9 px | 14, 9 px | 14, 9 px | 0 |
| scatter, default markers (6 px) | 2, 2 px | 2, 2 px | 2, 2 px | 2, 2 px | 2, 2 px | 0 |
| for comparison: `LineChart` | 14, 9 px | 14, 9 px | 14, 9 px | 14, 9 px | 14, 9 px | 0 |
| for comparison: stacked, 2 layers | 13, 5 px | 13, 5 px | 13, 5 px | 13, 5 px | 13, 5 px | 0 |

A marker hides most of the wedge; with the default size it shows at width 10 only.
In a dashed or dotted line, a joint that lies on a dash is closed, and one in a gap
stays open. There is no joint where the line is cut at an axis limit.

### 2. What does it cost?

"`Triangle`" is the patch with embedded-graphics' `Triangle` put back into
`draw_joint`, as the first text had it.

**The stack limit.** `line32` of `scripts/stack_usage.sh` (32 points, line width 1,
`floating-point`, Cortex-M33 code on `mps2-an505`), in bytes. The limit is 3,700:

| Tree | Without | `Triangle` | Patch |
|---|---|---|---|
| main (`0538814`) | 3,676 | 3,804 (**fails**) | **3,692** |
| `941920c`, with `on-941920c.patch` | not measured | not measured | 2,676 |

**Only 8 bytes are left with the patch** (24 without), so another change to the line
chart can break the limit.
[`line-stack.patch`](../line-stack/line-stack.patch) lowers it to 3,456 with this
patch.

**One line chart** (`src/bin/cost.rs`, thumbv6m-none-eabi, `opt-level = "s"`, LTO), in
bytes. Stack is the peak of the draw call at line width 1 / 6:

| Backend | Flash without | `Triangle` | Patch | Stack without | `Triangle` | Patch |
|---|---|---|---|---|---|---|
| `floating-point` | 31,968 | 38,304 (+6,336) | 35,132 (**+3,164**) | 716 / 716 | 812 / 1,564 | 716 / 716 |
| `libm-math` | 32,444 | 38,776 (+6,332) | 35,608 (**+3,164**) | 716 / 716 | 812 / 1,564 | 716 / 716 |
| `fixed-point` | 32,580 | 38,848 (+6,268) | 35,680 (**+3,100**) | 716 / 716 | 812 / 1,564 | 716 / 716 |
| `integer-math` | 32,296 | 38,572 (+6,276) | 35,404 (**+3,108**) | 716 / 716 | 812 / 1,564 | 716 / 716 |
| `cordic-math` | 32,372 | 38,644 (+6,272) | 35,472 (**+3,100**) | 716 / 716 | 812 / 1,564 | 716 / 716 |

Flash can differ by 4 bytes between runs.

**Calls of the display** for the same chart, two segments and one corner:

| Line width | Without | `Triangle` | Patch |
|---|---|---|---|
| 1 | 2 calls, 202 px | 2 calls, 202 px | 2 calls, 202 px |
| 6 | 2 calls, 1,411 px | 4 calls, 1,421 px | 3 calls, 1,421 px |

`Triangle` makes one `fill_solid` call per row of the wedge; the patch makes one
`draw_iter` call per joint. A driver that sends each pixel of `draw_iter` with its
own address may still send more bytes for the wedge than with `Triangle`. Lines are
drawn that way already.

**Still possible:** a shift-and-subtract root, as `scatter.rs` has, instead of
`u64::isqrt`. In a trial on `b0f978e` it saved about 870 bytes of flash; that trial
was not repeated here, and its pictures were not compared. The cost of
`scatter-joints.patch` in a scatter image was not measured.

### 3. Does it work together with `5407150` and `smooth-fill-holes`?

**With `smooth-fill-holes`, on `9934828`, yes:** there `fill-from-the-top.patch`
applied on top of both patches here (their text for that commit), and
`cargo test --all-features` passed. On main (`0538814`) none of the patches of
`smooth-fill-holes` applies, with or without the ones here, because `aa2ffd0` changed
the area fill; so it cannot be checked there. Commit `5407150` could not be checked
again: it is not on main and not among the branches that were available.

**With `line-stack`, yes, in either order:** `line-stack.patch` applies after
`line-joints.patch`, and its `check.sh --with line-joints.patch` passes. The other
way round needs `git apply -C1 line-joints.patch`, which was only tried for applying.

**With patch 5 of [`strokes`](../strokes/), yes:** after both patches here, use
[`5-line-repeated-point.on-line-joints.patch`](../strokes/5-line-repeated-point.on-line-joints.patch).
`strokes/check.sh` tests that on all five backends and ends with status 0. It needs
the outline loop of `stacked.rs` as the patch here leaves it: run that check again
after a change to this text.

## Which text to use

| Tree | Use | Checked |
|---|---|---|
| main (`0538814`) | `line-joints.patch`, then `scatter-joints.patch` | `check.sh` on main |
| `941920c`: line fixes that are not on main and cut the line at the plot area (branch `connected/01a2b9cd-87f3-7554-853f-f59299d9c25a`) | [`on-941920c.patch`](on-941920c.patch), the test from `line-joints.patch` (`git apply --include='tests/*'`), then `scatter-joints.patch` | `check.sh`; not the library tests |

`scatter-joints.patch` needs `joint.rs`, so it always goes second.

`on-941920c.patch` was called `on-d7f8717.patch`. That commit was not
available any more; the text applies to `941920c` as it was. It shows how the joint goes into
a loop that cuts the line: there is none at a cut. Its `stacked.rs` part is for the
old outline loop. If those fixes are moved to a newer main, take that part from
`line-joints.patch`.

## Running it

```sh
./check.sh                                          # this tree, about 2 min on four cores
./check.sh --backend integer-math                   # one backend, without the stack limit
./check.sh --patch on-941920c.patch /path/to/tree   # the variant, on the tree it is for
./check.sh --self-test                              # damages the patches in ten ways, about 3 to 4 min; 0 if each is refused
```

It builds three copies of the library: as it is, with the patch, and with the
extension. For each backend it

1. runs the regression tests `line_joints` and `scatter_joints`: 3 of 4 tests must
   fail without the patch for them, and all 4 pass with it. The unit tests of
   `joint.rs` must pass too, once, because it has no maths backend in it;
2. draws 280 pictures (7 kinds of line, 4 data sets, 10 widths) on the host and on
   the target. The checksums must be equal; the expected ones come from the host
   build of the same copy, none is stored;
3. requires that no picture has an open corner with the patches, and that widths 1
   and 2 did not change.

With both patches, `scripts/stack_usage.sh` of the library tree must exit 0. It
measures `floating-point` only, so it is left out for another `--backend`. The
self-test puts `Triangle` back and requires that this step refuses it. Before it
damages anything, it requires that the patches as they are pass: a patch that does
not apply would otherwise make every damaged one look caught.

It then prints the tables used above. Smoothed lines, curves and dashed lines are
compared by checksum only: a curve does not turn at the data points, and a dashed
line has gaps.

**On main (`0538814`) it ends with status 0**: the fault is there and the patches cure it.

| Status | Meaning |
|---|---|
| 0 | as above; or a fix is already in `src/`: the script says which one and checks that tree as it is |
| 1 | a patch is damaged, does not apply, build or help, or needs too much stack, or host and target differ |
| 2 | wrong usage, or a tool is missing |
| 3 | the library tree itself does not build |
| 4 | a program timed out (`RUN_TIMEOUT`, default 120 s) |
| 5 | a program or a step of the script failed |

It builds in a new directory under `$TMPDIR` (which must be set) and removes it, so
two runs do not share anything. It needs the Rust targets `thumbv6m-none-eabi` and
`thumbv8m.main-none-eabi`, `qemu-system-arm` and `size` (binutils).

## Library tests with the patches

In copies of `0538814`, all pass:

| Check | `line-joints.patch` | with `scatter-joints.patch` |
|---|---|---|
| `cargo test` | 3,464 passed | 3,464 passed |
| `cargo test --all-features` | 5,131 passed | 5,135 passed |
| `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --check` | pass | pass |
| `cargo +1.88.0 check --all-features` | pass | pass |
| thumbv6m-none-eabi build with `no_std,basic-charts` | pass | pass |

`line_joints`, `scatter_joints`, `stacked_line_edges`, `robustness_stacked` and
`robustness_scatter` also pass with both patches on each of the five backends alone.

**No existing test or baseline changes.**

## Proposed commit message

For both patches together. Without `scatter-joints.patch`, leave out what is said
about `ScatterChart`.

```
fix: close the corners of wide lines

Each segment of a line is drawn as a stroke of its own with square ends, so
the outer side of a turn stayed open: up to 9 background pixels, from a line
width of about 6. Fill the wedge to the straight edge between the outer
corners of the two strokes.

Line, curve and stacked line charts and the connection lines of scatter
charts share the new private function draw_joint. Widths 1 and 2 are drawn
as before.

draw_joint fills the wedge itself. The Triangle of embedded-graphics shares
code with Line, so using it made every line need more stack, and
scripts/stack_usage.sh failed. The pixels are the same.

Changelog:
- **Wide lines have closed corners.** `LineChart`, `CurveChart`, the outlines of `AnimatedStackedLineChart` and the connection lines of `ScatterChart` left a small notch on the outer side of a turn from a line width of about 6. It is now filled with the line colour, to a straight edge.
```
