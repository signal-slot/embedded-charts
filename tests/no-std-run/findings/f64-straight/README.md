# Axis, grid and line chart images link 64-bit float routines they do not need

> **Fixed on `main`**: the fix landed as commit `f9a5d0a`, "perf: link less axis
> and grid code into small programs", and not as the patch kept here.

Checked at `5e74222` on 2026-12-30 with rustc 1.101.0. `check.sh` exits with 0:

```text
Patch f64-straight: conflicts
...
FIXED: no axis, grid or line chart image links f64 routines
```

With each of the five maths backends, the images `axis`, `grid`, `line` and
`line_axes` have 0 `f64` routines. `scatter` and `renderer` still have 15 and 17;
the script does not require anything else of them. Neither `f64-straight.patch`
nor `f64-straight.on-grid-cost.patch` passes `git apply --check`, so the script
does not compare drawings or run the unit test of the patch.

| Commit, all five backends | `f64` routines in `axis`, `grid`, `line`, `line_axes` | `check.sh` |
|---|---|---|
| `f2e561e`, before the fix | 15, 18, 17, 17 | exits with 5: the patch conflicts |
| `f9a5d0a`, the fix | 0 | exits with 0 |
| `5e74222` | 0 | exits with 0 |

[`f64-straight.patch`](f64-straight.patch) is a record of the other way to remove
the routines. **The rest of this file is the investigation as of `c81a734e`,
2026-12-27,** when the library was unchanged. Its numbers, line references and
statements about `main`, the patch and the fix "in review" are of that time.

An image that draws only an axis, a grid or a line chart links 15 to 18 software
`f64` routines, with every maths backend. The library uses them there only to
clip **diagonal** lines and to place the dashes of clipped lines. Axes and grids
draw horizontal and vertical lines only. The patch leaves the routines out and
saves **4.3 to 6.0 KB** of flash on `thumbv6m-none-eabi`. No picture and no draw
call changes.

The images are only linked, and the drawings run on the host. Nothing here ran on
an emulator or a board.

> **Take only one** (as of 2026-12-27): commit `bc87fa6`, "perf: link less axis
> and grid code into small programs" (branch
> `connected/01a2b76a-5a5e-768e-b53a-157d53650ad6`, in review then), removes the
> same routines in another way and saves more. The two conflict. If it lands, this
> patch is not needed; see [below](#the-other-fix-in-review). It has since landed,
> carried over to a newer `main`, as `f9a5d0a`.

## Check

```sh
tests/no-std-run/findings/f64-straight/check.sh                  # HEAD, all five backends
tests/no-std-run/findings/f64-straight/check.sh --on <patch>     # on top of another patch
tests/no-std-run/findings/f64-straight/check.sh <commit>         # another version of the library
```

It takes 3 to 4.5 minutes on four cores; `--backend floating-point --cases 20000`
takes 50 seconds. It works on copies of the committed tree in `$TMPDIR`.
At `c81a734e` it exited with 1. Those times are of that state: without the
drawings, the run at `5e74222` took 54 seconds.

| Exit status | Meaning |
|---|---|
| 0 | **Fixed library:** no axis, grid or line chart image has an `f64` routine |
| 1 | **Open fault** (`main` at `c81a734e`): they have them, and the patch removes them with the same pictures and draw calls |
| 2 | Wrong usage, or a tool is missing |
| 3 | Build error |
| 4 | The host program timed out |
| 5 | Unexpected: a patch does not apply or does not help, a drawing or the dash distance changed, or the check did not notice a wrong dash distance |

What it does:

1. **Drawings.** `compare` draws 100,000 seeded cases per backend in each of five
   families, without and with the patch: axes, grids (linear, custom, tick-based
   and `draw_with_axes`), line charts, straight lines and diagonal lines given to
   the public renderers. All patterns, widths 0 to 39, coordinates up to the `i32`
   limits, targets away from the origin and targets that refuse a call. Every call
   with its arguments, the result and the picture must be equal.
2. **A wrong copy.** The dash distance is replaced by
   `part * length / whole` in whole numbers, which rounds differently. The
   drawings and the unit test in the patch must both notice it.
3. **Images.** It links seven images without and with the patch and looks for
   `f64` routines among their symbols. `axis`, `grid`, `line` and `line_axes` must
   have some without the patch and none with it. They draw no sine or cosine, for
   which `libm` itself uses `f64`.

Tried by hand on `floating-point`: a damaged patch, a patch with the simpler dash
distance and one that clips a pixel too early each give 5; a run that takes too
long gives 4; a library with the patch and `bc87fa6` give 0.

## Flash

Bytes of vector table, code and constants, before → after; rustc 1.100.1,
`opt-level = "s"`, LTO, `thumbv6m-none-eabi`. An image without a chart has 226.

| Image | floating-point | libm-math | fixed-point | integer-math | cordic-math |
|---|---|---|---|---|---|
| Two axes with grid lines | 17,582 → 11,626 (**-5,956**) | 17,842 → 11,886 (**-5,956**) | 19,068 → 13,156 (**-5,912**) | 18,680 → 12,768 (**-5,912**) | 17,638 → 11,722 (**-5,916**) |
| Two grids | 14,344 → 9,396 (**-4,948**) | 14,828 → 9,964 (**-4,864**) | 14,964 → 10,080 (**-4,884**) | 14,792 → 9,912 (**-4,880**) | 14,724 → 9,832 (**-4,892**) |
| Plain line chart | 32,210 → 27,466 (**-4,744**) | 32,994 → 28,302 (**-4,692**) | 35,232 → 30,932 (**-4,300**) | 33,480 → 28,832 (**-4,648**) | 32,450 → 27,750 (**-4,700**) |
| Line chart, axes, dashed grid | 32,582 → 27,898 (**-4,684**) | 33,370 → 28,694 (**-4,676**) | 35,420 → 31,076 (**-4,344**) | 33,856 → 29,224 (**-4,632**) | 32,830 → 28,182 (**-4,648**) |
| Public grid renderer, any line | 13,252 → 13,620 (**+368**) | 13,712 → 14,148 (**+436**) | 13,852 → 14,264 (**+412**) | 13,708 → 14,100 (**+392**) | 13,632 → 14,112 (**+480**) |

`f64` routines in the first four rows: 15 to 18 before, 0 after.

The line and scatter images change by up to about 400 bytes from run to run, the
others by a few bytes, with
the directory of the copy. The axis saves more than the `f64` routines because
the line drawing of embedded-graphics drops out too.

**Images that grow:** those that call the public grid renderer
(`DefaultGridRenderer` as a `GridRenderer`) themselves, by about 0.4 to 0.5 KB. The
line may be diagonal, so its `f64` clipping stays, and the integer dash distance
comes on top. The study measured 260 to 404 bytes for its image, and 312 to 380
more for an image with every emulator scenario, which calls the renderer too.

**Scatter charts keep their `f64` routines** (13 before and after): the clipping
of connections uses them. See the `chart-size` row below.

## The patch

- `src/axes/linear.rs`: `clip_segment` is split. `clip_straight` handles
  horizontal and vertical segments in `i64`; the diagonal part keeps its `f64`.
  The axis draws its line, ticks and grid lines through `draw_straight`, which
  calls `clip_straight` and one `fill_solid`. The public renderer methods that
  accept any direction keep the diagonal path.
- `src/grid/`: the grids call a new `pub(crate)` method,
  `DefaultGridRenderer::draw_straight_line`.
- `src/grid/traits.rs`: the dash distance
  `(part as f64 / whole as f64 * length as f64) as i64` becomes the integer
  function `part_of_length`. It repeats both roundings to 53 bits: a plain
  integer formula changes the draw calls of lines that start very far off the
  target. A unit test compares it with the `f64` expression.

No public API changes and no `alloc`. It applies with `git apply`. It is the
patch of the study `f64-cost` (agent `01a2b739-2d97-771e-8675-b6e9badcd38f`),
with `part_of_length` moved up in the file so that it does not conflict with
`grid-pattern-period.patch`.

## Together with other patches

Each was tried alone with this patch: `check.sh --cases 20000 --on …` with all
five backends (no drawing differs in any of them), `cargo fmt --check`, clippy
with all features, `cargo test`, and the unit tests with each other backend. All
pass. "Both orders" means that both apply and give the same tree.

| Patch | Applies | Works together |
|---|---|---|
| `grid-cost` (`0b6eff1`), since landed in another form, see below | **conflicts** in either order | **yes**, with the merged text below; the grid image saves 4,780 to 4,840 bytes |
| `size-and-dash/grid-pattern-period` (`880fc60`, the newest found) | both orders | yes |
| `axis-large`, `1-common` and `2-main` (`7d34ee1`) | both orders | drawings yes, **flash only in part**, see below |
| `single-tick`, `1-two-ticks` (`cfed992`), and with `needs/tick-steps` and `2-exact-ticks` | both orders | yes |
| `tick-labels` and `scale-labels` (`fd3c54d`) | both orders | yes |
| `label-colour/axis-label-colour.patch` | **does not apply to `main`** itself (`linear.rs:583`), so not because of this patch | not tried |
| its merged version, [`patch-order/axis-label-colour.on-axes-branch.patch`](../patch-order/axis-label-colour.on-axes-branch.patch) | both orders | yes |
| [`chart-size/02-scatter-unused-code.patch`](../chart-size/02-scatter-unused-code.patch) | both orders | yes, see below |

**`grid-cost`** has landed, as `369eb8a` and in another form than
`grid-cost.patch`: see [its README](../grid-cost/README.md). On `369eb8a`,
`git apply --check` rejects `grid-cost.patch`, `f64-straight.patch` and
`f64-straight.on-grid-cost.patch`, so none of them can be applied there.
[`f64-straight.on-grid-cost.patch`](f64-straight.on-grid-cost.patch) is a record
of the merge with the stored patch. It applies to the source of `80843298` or
`c81a734e` after `grid-cost.patch`, in place of `f64-straight.patch`. Neither
commit contains these patch files: take them from a later one, `grid-cost.patch`
from `7a44f97` and the other from `cd24ed4`.

The merged closure keeps the shortcut of `grid-cost.patch` for lines that are not
clipped, and has no `f64` left:

```rust
// The ends of a line that is not clipped need no division.
if part == whole {
    length as i64
} else {
    part_of_length(part, whole, length)
}
```

`grid-cost.patch` also needs its `pattern_tests.rs`; its four tests passed on the
merged text with every backend.

**`axis-large`** uses `f64` itself for the step and the labels of large values
(`1-common.patch`). With it, axis and line chart images still have 14 `f64`
routines after this patch, and `check.sh --on` exits with 5 for that reason. The
patch then saves only about 2,910 bytes in the axis image and 1,460 to 1,530 in
the line charts; the grid image saves as much as before. The other way round,
`axis-large` adds about 3.0 KB to the axis image of `main` (`floating-point`) but
6.0 KB once this patch is in. To keep the full saving, it would need integer
arithmetic.

**Scatter chart** with nothing set but its colour, bytes:

| | floating-point | libm-math | fixed-point | integer-math | cordic-math |
|---|---|---|---|---|---|
| `main` | 21,152 | 21,232 | 21,624 | 21,644 | 21,516 |
| this patch | 20,944 | 21,272 | 21,624 | 21,436 | 21,516 |
| `02-scatter-unused-code` | 10,100 | 10,128 | 10,128 | 10,168 | 10,140 |
| both | **10,100** | **10,100** | **10,100** | **10,100** | **10,140** |

`02-scatter-unused-code` alone removes all `f64` routines from this image; this
patch adds nothing there, and the small differences are the noise named above.
With `codegen-units = 1` the compiler finds the unused connections by itself, and
the image has no `f64` routine even on `main` (12,092 bytes, `floating-point`).

### The other fix in review

`bc87fa6` rewrites the same functions with 32-bit offsets and one pattern loop.
Its message says that 23 million random drawings are the same; that was not
repeated here. `check.sh bc87fa6` exits with 0. `floating-point`, bytes:

| Image | `main` | this patch | `bc87fa6` |
|---|---|---|---|
| Two axes with grid lines | 17,582 | 11,626 | 11,636 |
| Two grids | 14,344 | 9,396 | **5,486** |
| Plain line chart | 32,210 | 27,466 | **24,678** |
| Line chart, axes, dashed grid | 32,582 | 27,898 | **25,098** |
| Public grid renderer, any line | 13,252 | 13,620 | **12,432** |

## Project gates

In a scratch clone of `c81a734e` with the patch:

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --all-features -- -D warnings` | pass |
| `cargo test` | 2,599 passed, 0 failed, 72 ignored |
| `cargo test --all-features` | 3,812 passed, 0 failed, 120 ignored |
| `cargo +1.88.0 check --all-features` | pass |
| `cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts` | pass |

## Proposed commit message

```text
perf: leave f64 routines out of images that draw only straight axis and grid lines

Axes and grids only draw horizontal and vertical lines, but went through code
that also clips diagonal ones in f64. The dash distance of a clipped line was
an f64 product too. On a processor without an FPU that linked 15 to 18
software routines into every axis, grid and line chart image.

Straight lines now have their own path in integers. The dash distance repeats
both roundings of the f64 expression, so no picture and no draw call changes;
a unit test compares the two. Lines of any direction given to the public
renderers keep the f64 clipping. A program that calls the grid renderer itself
grows by about 0.4 KB.

Changelog:
- **Axes, grids and line charts no longer link 64-bit floating-point routines on processors without an FPU.** That is 4.3 to 6.0 KB less flash on thumbv6m-none-eabi. Pictures are unchanged. A program that calls `DefaultGridRenderer` itself grows by up to 0.5 KB.
```
