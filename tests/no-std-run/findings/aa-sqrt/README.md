# Finding: the square root of anti-aliased drawing is 17 times less exact than promised

**State:** present on `main` (`c2be35f`). The patch here repairs it and is not applied:
`src/` is held by other results. No stored patch cures it (see "Other patches").

`sqrt` in `src/render/aa.rs:101` refines micromath's estimate with one Newton-Raphson
step, which its comment says "brings the error below 1e-4". It does not. The copy
`aa_sqrt` in `src/chart/pie.rs:1092` has the same error. The result is too large, so
edges lie too far in and edge pixels are too dark: by one step on a thin line, but by
up to 39 of 255 at the edge of a disc or pie of radius 90.

```sh
./check.sh      # needs TMPDIR; 12 s on 4 cores
```

It applies the patch to a scratch copy and exits with 0 if the tests fail without the
patch and pass with it. Once a fix has landed it exits with 1: delete the finding then.
To land it, apply [`aa-sqrt.patch`](aa-sqrt.patch), copy
[`aa_square_root.rs`](aa_square_root.rs) to `tests/` and use the message below.

## The error

Every `f32` from 1e-12 to 1e12, against `f64::sqrt`:

| | Largest relative error | At | In pixels, for distances up to 1.5 (line of width 2) |
|---|---|---|---|
| promised | 1e-4 | | |
| micromath's estimate | 6.07e-2 | 2.0 | 0.086 |
| **one step (`main`)** | **1.735e-3** | **2.0** (result 1.416667, exact 1.414214) | **0.00245** |
| two steps (patch) | 1.57e-6 | 1.9999994 | 0.0000022 |

- The error repeats with every factor of 4, so it is as large at 0.5, 8, 32 and so on.
  It is never negative beyond `f32` rounding (9e-8).
- In pixels it grows with the distance. A line only needs distances up to
  `width / 2 + 0.5`; a disc needs its radius.
- The module's own documentation already says "about 0.2 %" for discs, against the
  comment.

**Backends:** only `floating-point` runs this code. `anti-aliasing` enables that backend
and it outranks the others; `check.sh` gets the same pixels when `libm-math` is named
too. `libm-math`, `fixed-point`, `integer-math` and `cordic-math` alone have no
anti-aliasing. Their square roots are in `src/math` and are not part of this finding.

## The wrong pixels

The chart of `aa_line_rgb565` (`tests/aa_clipped_targets.rs`) with its viewport at
(0, 0), against the exact coverage:

| Cause | Pixels |
|---|---|
| square root | **33** |
| rounding of the coverage in `f32` | 0 |
| rounding in the colour blend | 0 |

A pixel counts for the square root if the library's `f32` calculation gives the drawn
colour with one step and the exact colour with an exact root. `check.sh` lists all 33
with these values. Exact and drawn colour use the same blend (8 bits, then `Rgb565`).
Example: (56, 40) has 255 * coverage = 4.654, which is red 1; one step gives 4.283,
which is red 0. At the baseline's own position there is a 34th pixel, which comes from
the position (`../place-patches/`).

Discs, rings and pies in white on black, `Rgb888`, centre on a pixel:

| Radius | Largest error of 255 | Disc or pie: pixels more than 1 off | with the patch |
|---|---|---|---|
| 5 | 1 | 0 | 0 |
| 20 | 3 | 80 | 0 |
| 45 | 21 | 288 | 0 |
| 90 | 39 | 636 | 0 |

Other radii can be better: at 60 and 120 no pixel is more than 1 off.

## The patch

- `sqrt` takes a second step. An infinite value returns early, because the second step
  would make it NaN.
- `pie.rs` uses this function instead of its copy.
- `coverage`, for lines, compares squared distances first and takes no root for a pixel
  out of reach. This changes no pixel (checked on 15 pictures) and pays for the second
  step on thin lines.
- The comments give the measured bound, and a unit test guards it.

No `f64` or `alloc` outside tests, no public API change.

Considered and not taken: one step of Halley's method (one division, error 5.1e-5) costs
1 to 2 % more instructions than two Newton steps. A better constant for the estimate is
nearly free, but leaves 7.8e-4.

## Cost

`thumbv6m-none-eabi` code (Cortex-M0) on QEMU `mps2-an385`, a Cortex-M3; `opt-level =
"s"`, LTO, rustc 1.100.1, 160x120 frame. **These are instruction counts, not times on a
board.** Measured with the image of the finding `aa-short-segments` (`c5a8cf2`, in
review). Millions of instructions for one `draw`:

| Picture | Width | `main` | second step only | patch | Patch / `main` |
|---|---|---|---|---|---|
| Line, 10 points | 1 | 34.8 | 38.9 | 31.0 | 0.89 |
| | 3 | 50.1 | 56.0 | 45.8 | 0.92 |
| | 8 | 91.2 | 102.2 | 87.0 | 0.95 |
| Line, 100 points | 1 | 98.6 | 110.3 | 91.9 | 0.93 |
| | 3 | 170.6 | 191.1 | 166.0 | 0.97 |
| | 8 | 409.3 | 459.3 | 419.3 | 1.02 |
| Line, 256 points | 1 | 228.5 | 255.7 | 217.5 | 0.95 |
| | 3 | 411.0 | 460.5 | 406.9 | 0.99 |
| | 8 | 1,015.1 | 1,139.2 | 1,052.2 | 1.04 |
| Steady signal, 256 points | 1 | 95.7 | 107.3 | 90.1 | 0.94 |
| | 3 | 192.5 | 216.3 | 191.8 | 1.00 |
| | 8 | 598.1 | 673.3 | 635.2 | 1.06 |
| Curve, 10 points | 1 | 36.7 | 41.0 | 34.0 | 0.93 |
| | 3 | 68.6 | 76.8 | 67.1 | 0.98 |
| | 8 | 186.3 | 209.1 | 193.9 | 1.04 |
| Pie, radius 50, 5 slices | | 42.4 | | 43.6 | 1.03 |
| Donut, radius 50, 5 slices | | 34.5 | | 35.8 | 1.04 |
| Scatter, 20 discs of size 8 | | 6.7 | | 8.5 | **1.27** |

The last three are from the same image with these charts added; that change is not stored.

| Bytes | `main` | patch |
|---|---|---|
| Flash, `thumbv6m` image with an anti-aliased line | 40,940 | 41,008 (+68) |
| Flash, image with a curve | 42,796 | 42,864 (+68) |
| Flash, image with line, pie and scatter | 55,740 | 55,780 (+40) |
| Stack on `thumbv6m`: line, curve, pie, donut, scatter | 492, 2,980, 428, 428, 684 | the same |
| `scripts/stack_usage.sh` (Cortex-M33): `aa_line_bw` | 3,768 | 3,776 (+8) |
| `aa_line_565` | 3,776 | 3,784 (+8) |
| its other 11 scenarios, `line32` among them | | the same |

The FRDM and M5Stack firmware do not enable `anti-aliasing`.

## Changed test pictures

All in the patch. `cargo test` without features changes nothing.

| File in `tests/` | Test | What changes |
|---|---|---|
| `aa_chart_baseline.rs` | `aa_chart_output_is_pinned` | 7 of 12 pictures: both line charts in `Rgb565`, all pies and donuts |
| `aa_clipped_targets.rs` | `aa_line_rgb565`, `aa_pie_binary`, `aa_pie_rgb565`, `aa_donut_binary`, `aa_donut_rgb565` | 3 hashes each |
| `aa_line_draw_calls.rs` | `aa_line_draw_calls_spans` | 5,721 pixels in spans become 5,724, 5,736 in all become 5,739 |
| | `aa_line_nan_point_is_deterministic` | 4 hashes |
| `aa_pie_scatter_draw_calls.rs` | `aa_pie_scatter_draw_calls` | 31,725 pixels become 31,757; the calls stay |
| `aa_pie_scatter_variants_baseline.rs` | `aa_pie_scatter_variants_match_baseline` | 15 of 30 pictures |
| `aa_scatter_border.rs` | `rgb565_320x240_counts` | 2 hashes |
| `smoothed_fill_baseline.rs` | `smoothed_fill_anti_aliased_pixels_are_pinned` | 1 hash |
| `smoothed_line_edge_cases.rs` | `smoothed_line_anti_alias_is_pinned` | 2 hashes |

Changed without a stored picture:

- `aa_polyline_reference.rs` repeats the algorithm, so it takes the second step too.
- `aa_draw_calls.rs` allowed 4 steps for the error of the square root. Now it allows 1.
- `coverage_rest_draw_errors.rs`, `polyline_rows_written_as_runs`: its V of width 2 had
  fully covered pixels on the limit of coverage 1. At width 2.5 it tests both kinds of
  call, without and with the patch.

`scripts/stack_usage.sh` prints other checksums for `aa_line_565` and the four pies and
donuts. No check stores them, but the tables in `tests/stack-usage/README.md` list them.

## Other patches

| Patch | Cures it? | Together with this one |
|---|---|---|
| `../maths-accuracy/` and its split (`8ab6890`) | no: `sqrt-zero.patch` only changes the root of 0 | different files |
| `aa-short-segments` (`c5a8cf2`) | no: it changes which segment owns a pixel | both apply, in either order; its test and six of the files above pass |
| `../place-patches/aa-line-far-from-origin.patch` | no | leave out its three new hashes: with this patch the baseline no longer depends on the position. Its test then finds 0 inexact pixels instead of 33 |
| `pie-cost` (branch `01a2b725`) | no | both apply; two baseline files pass |
| line fixes in review (`d7f8717`) | no | `src/` applies and `aa_square_root.rs` passes; some hashes must be taken again |

`place-patches` and `aa-short-segments` change the same call in `line.rs` and clash with
each other, whether this patch is there or not.

## Checks with the patch

| Command | Result |
|---|---|
| `cargo test` | 2,735 passed, 0 failed, 72 ignored |
| `cargo test --all-features` (with `aa_square_root.rs`) | 4,066 passed, 0 failed, 120 ignored |
| `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| `cargo +1.88.0 check --all-features`; `thumbv6m-none-eabi` build with `no_std,basic-charts` | pass |
| `sweep-aa/check.sh floating-point`: host against `mps2-an385` and riscv32 `virt` | 480 anti-aliased and 240 fill cases equal on each |

## Proposed commit message

```text
fix: draw anti-aliased edges with the exact brightness

The square root of the anti-aliased renderers was up to 1.7e-3 too large,
not 1e-4 as its comment said, so edges lay too far in. A second
Newton-Raphson step brings the error to 1.6e-6. Lines take no root for
pixels out of reach, which pays for the step on thin lines.

Stored pictures of anti-aliased lines, pies, donuts and markers change.

Changelog:
- **Anti-aliased edges have the right brightness.** The edges of lines, discs, rings, pies, donuts and round markers drawn with anti-aliasing were slightly too dark: by one step for thin lines, by up to 15 % of full brightness for a pie of radius 90. Stored pictures of anti-aliased charts can change.
```
