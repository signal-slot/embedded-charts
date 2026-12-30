# Bubble sizes, error bar ends and the dash period

> **Faults 2 and 3 are fixed on `main`, fault 1 is open.**

Checked at `5e74222` on 2026-12-30 with rustc 1.101.0:

| Fault | State at `5e74222` | Its test without the patch | Its patch, `git apply --check` |
|---|---|---|---|
| 1. Square-root marker sizes | **open** | fails with `floating-point` (2 of 3) and `integer-math` (1 of 3), passes with the other backends and none; with the patch it passes everywhere | [`scatter-square-root.patch`](scatter-square-root.patch) applies |
| 2. Error bar ends | **fixed**, in `8be31e0`, "fix: error bar ends in very narrow ranges" | passes with all five backends and none (6 of 6) | [`error-bar-ends.patch`](error-bar-ends.patch) does not apply |
| 3. Dash period | **fixed**, in `5a7832d`, "fix: repeat dashed grid lines every 12 pixels under floating-point" | passes with all five backends and none (3 of 3) | [`grid-pattern-period.patch`](grid-pattern-period.patch) does not apply |

`check.sh` exits with 0. For faults 2 and 3 it prints "the fault is fixed in
src/". The fixing commits are confirmed by runs on each of them and on its parent:

| Commit | Fault 2 test | Fault 3 test, `floating-point` | `check.sh` |
|---|---|---|---|
| `73a7f9e`, parent of `8be31e0` | fails (4 of 6, all backends and none) | fails (3 of 3) | exits with 1: fault 2 is there, its patch does not apply |
| `8be31e0` | passes | fails (3 of 3) | exits with 0 |
| `6df7f25`, parent of `5a7832d` | passes | fails (3 of 3) | exits with 1: fault 3 is there, its patch does not apply |
| `5a7832d` | passes | passes | exits with 0 |

`369eb8a` changed the code of fault 3 again; the test still passes at `5e74222`.

Flash of the programs of `check.sh` at `5e74222`, `floating-point`, without →
with the one patch that applies: `scatter-square-root` 14,284 → 14,460 (+176).
The other three programs do not change.

**The rest of this file is the investigation as of `db99ee3`.** Its numbers, line
references, proposed commit messages and statements about `main` and the branches
are of that commit. The branches were not searched again.

Three small inaccuracies that [small-range](../small-range/README.md) (C, F) and
[display-size](../display-size/README.md) name. Reproduced on `main` at `db99ee3`
on the host, through the public API. No emulator or board was used. `src/**` is
not edited here.

| Fault | Source at `db99ee3` | Backends | State at `db99ee3` |
|---|---|---|---|
| 1. Square-root marker sizes are up to 6 % of the size range too large | `src/chart/scatter.rs:522-525`, `src/math/backends.rs:13` | `floating-point`; slightly `integer-math` | open, [patch](scatter-square-root.patch), [test](scatter_square_root_size.rs) |
| 2. Error bar ends are off by more than a pixel in a very narrow range | `src/chart/error_bar.rs:205-208`, `447-448`, `460-461` | all five, and none | open, [patch](error-bar-ends.patch), [test](error_bar_exact_ends.rs) |
| 3. Dashed, dotted and dash-dot grid lines repeat too early | `src/grid/traits.rs:556-560` | `floating-point` | open, [patch](grid-pattern-period.patch), [test](grid_pattern_period.rs) |

**Open** means: not fixed on `main`, and none of the 476 remote and 24 local
branches in this clone changes these lines. Another 3,640 refs were not in the
clone and the remote could not be reached, so they were not searched. What
branches change nearby:

| Branch (`connected/...`) | Commit | Change | These faults |
|---|---|---|---|
| `01a2b3dc-df2b-72cb-a451-be1919dd294b` | `6edbe73` | place of points moved by a collision | not touched |
| `01a2b557-d238-760c-a5a1-30affd7683e8` | `d0fdfd8` | which scatter connections are drawn | not touched |
| `01a2b1ec-a571-75f2-b291-a862ca6e386b` | `95c4914` | distance *colours* without a square root | 1 not touched |
| `01a29f25-191e-7099-b162-6991c12e8ca2`, not in this clone | on `main` as `aebb275` | phase of a grid pattern | 3 not touched |
| `01a2b45d-d4e3-728a-9b81-d0d65cdcf381` | `534a984` | exact `Point2D::distance_to` | not used by 1 or 3 |

No branch changes `error_bar.rs`. The patch in
[maths-accuracy](../maths-accuracy/README.md) cures only the size of a value of
-0.0, not the 6 %.

## Check

```sh
tests/no-std-run/findings/size-and-dash/check.sh [--flash-all] [<commit>]
```

It copies the committed tree to `$TMPDIR`, runs the three tests without and with
the patches on each backend alone and with none, and prints the flash sizes. It
takes about a minute on four cores; `--flash-all` takes longer. A patch that has
landed, or whose fault was fixed in another way, is reported and is no failure.

To apply one by hand:

```sh
git apply tests/no-std-run/findings/size-and-dash/scatter-square-root.patch
cp tests/no-std-run/findings/size-and-dash/scatter_square_root_size.rs tests/
```

## Results

Failed tests without the patch; with it all pass on every backend.

| Test | `floating-point` | `libm-math` | `fixed-point` | `integer-math` | `cordic-math` | none |
|---|---|---|---|---|---|---|
| `scatter_square_root_size` | 2 of 3 | - | - | 1 of 3 | - | - |
| `error_bar_exact_ends` | 4 of 6 | 4 of 6 | 4 of 6 | 4 of 6 | 4 of 6 | 4 of 6 |
| `grid_pattern_period` | 3 of 3 | - | - | - | - | - |

Two error bar tests pass on both sides on purpose. They guard against a fix that
moves ends in an ordinary range: `the_outermost_ends_touch_the_edges` and
`ends_in_an_ordinary_range_do_not_move`.

Flash of small thumbv6m-none-eabi programs (`check.sh` holds them), code and constants in bytes, rustc 1.100.1, `opt-level = "s"`, LTO:

| Program | `floating-point` | `libm-math` | `fixed-point` | `integer-math` | `cordic-math` |
|---|---|---|---|---|---|
| 1. scatter chart with square-root sizes | 11,680 → 11,984 (**+304**) | +368 | +172 | +204 | +140 |
| 2. error bars in x and y, `draw` | 5,900 → 6,604 (**+704**) | +704 | +704 | +704 | +704 |
| 2. the same, only `draw_with_bounds` | 4,920 → 6,736 (**+1,816**) | +1,816 | +1,816 | +1,816 | +1,816 |
| 3. dashed grid lines | 11,756 → 11,928 (**+172**) | +140 | +124 | +88 | +128 |

No patch adds `f64`, a public item or `alloc`. The new arithmetic runs once per
marker, error bar end or grid line, not per pixel. Time was not measured.

With the patches, the limits that `small-range/check.sh` measures change like
this and in no other row, so that its table needs these new cells when they land:

| Row | Backends | Before | After |
|---|---|---|---|
| scatter-size-sqrt, y, 0 and 20 | `floating-point` | wrong at every range | none |
| error-bar, y, 20 | all five | 5e-4 / 2e-4 | none |
| error-bar, x, 20 | all five | 2e-3 / 1e-3 | none |

## 1. Square-root marker sizes

micromath's `sqrt` is an approximation, never too short and up to 6 % too long.
With sizes from 1 to 41, a value at 0.5525 of the range is 32 pixels wide; 30.7
is exact. A value of -0.0 gets the largest size instead of the smallest.
`integer-math` keeps three decimals of the value: with sizes from 0 to 64, a
value at 1/16 of the range is 15 pixels wide instead of 16.

The patch takes the root with `square_root`, the integer root that the chart
already has for dashed connections, so the size no longer depends on the backend.

- **Changes in drawings:** markers with `SizeScaling::SquareRoot` become up to
  6 % of the size range smaller under `floating-point`, which includes `std`.
  Of the examples this is `bubble_chart`; it was not rendered.
- **Changed baselines:** none.

```text
fix: draw square-root bubble sizes exactly with every maths backend

The size mapping took the root from the maths backend. micromath's is up to
6 % too long, so a marker could be 32 pixels wide where 30.7 is exact, and
the root of -0.0 gave the largest size. integer-math lost digits.

Take the integer root that the chart already uses for dashed connections.

Changelog:
- **`SizeScaling::SquareRoot` gives scatter markers their exact size with every maths backend.** With `floating-point` (also enabled by `std` and `no_std`) markers were up to 6 % of the size range too large, and a value of -0.0 got the largest size. With `integer-math` some were a pixel too small.
```

## 2. Error bar ends

`value - error` and `value + error` are rounded to `f32` before they are placed,
once for the bounds and once for each end. Around 20 the steps of `f32` are
0.0000019. With 200 pixels for a range of 0.0002, an end is drawn at row 168
where 166.4 is exact. Data around 1000 has the same fault from a range of 0.01.

The patch keeps what the rounding cuts off as a second `f32` (Knuth's two-sum)
and adds it after the lower bound has been subtracted. `ErrorBarData::bounds()`
returns the same values as before.

No end is moved onto a bound because it rounds to it:

- **`draw` without configured bounds** uses the exact bounds of the data. The
  outermost ends equal them, so they lie on the edges. Every other end is within
  a pixel of its exact place, also if it rounds to a bound.
- **`draw_with_bounds` and configured bounds** are taken as given. An end half an
  `f32` step beyond such a bound is outside, and its cap is left out.
- **Given bounds that equal `data.bounds()`** on an axis, both the lower and the
  upper one, are replaced by the exact bounds on that axis. The drawing is then
  that of `draw`. Without this the outermost ends could lose their caps.

A rest below 1/65,536 of the range (0.003 pixels of 200) is left out. Otherwise an
end like 9.9 + 0.1 in the range 5 to 10 would be drawn one pixel beside the edge.

**Limit:** in the third case the exact bounds are up to half an `f32` step away
from the ones given. In a very narrow range the centres can therefore be some
pixels away from `to_screen` and from a line chart drawn with the same
`data.bounds()`. The documentation of `draw_with_bounds` says so. Bounds that
differ from `data.bounds()` avoid it.

- **Changes in drawings:** ends, and centres when the bounds are those of the
  data, move only if half an `f32` step of the values is more than 1/65,536 of
  the range (around 20: a range below 0.06). Down to about 1/20,000 of the values
  that is one pixel at most, where a place was next to a pixel boundary.
- **Changed baselines:** none.
- **Is it worth 704 bytes?** Or 1,816 in a program that only calls
  `draw_with_bounds`, which now has to compute the bounds of the data too. The
  fault needs a range of about 1/20,000 of the values or less, and the patch is
  the most expensive of the three. It is complete and tested, but leaving it out
  is a fair choice. The text for that case, in the documentation of
  `ErrorBarRenderer`:

  > The ends are computed as `value ± error` in `f32`. If the plotted range is
  > smaller than about 1/20,000 of the values (0.001 around 20), an end can be
  > more than a pixel off. Subtract a common offset from the values first.

```text
fix: place error bar ends without rounding value plus error to f32

value - error and value + error were rounded before they were scaled. Around
20 that moves an end by up to 0.000001, more than a pixel once the plot spans
0.0002. Keep the part that rounding cuts off and add it after the lower bound
has been subtracted. No f64 is used.

Given bounds that equal those of the data on an axis stand for the exact
ones, so that the outermost ends stay on the edges. Other given bounds are
taken as they are.

Changelog:
- **Error bars of data in a very narrow range end at the right pixel.** With values around 20 and a range of 0.0002, whisker ends and caps were more than a pixel off, with every maths backend. `ErrorBarData::bounds()` returns the same values as before. If these are passed to `draw_with_bounds`, the outermost ends lie on the edges of the plot area; in such a narrow range the centres can then be some pixels away from `to_screen`.
```

## 3. Dash period

**Confirmed against the intended lengths.** The public documentation gives none.
`draw_dashed_line` has `DASH_LENGTH` 8 and `GAP_LENGTH` 4, and
`tests/grid_dashed.rs` says "8-long dashes and 4-long gaps", so the period is 12;
dots repeat after 6 and dash-dot after 16. The other four backends draw exactly
that. A dash covers both its ends, so 9 pixels are lit and 3 are not.

The pattern is laid out along a length from micromath's `sqrt`. How much too
long that is depends on the line, so parallel grids of two sizes had different
dashes:

| Line, pixels | 63 | 95 | 127 | 200 | 239 | 319 | 479 | 799 | 1000 | 1279 |
|---|---|---|---|---|---|---|---|---|---|---|
| Period before | 11.80 | 11.38 | 11.90 | 11.59 | 11.95 | 11.70 | 11.95 | 11.63 | 11.99 | 11.71 |
| Period after | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 | 12 |

The patch takes the length of a horizontal or vertical line without a root. A
diagonal line, which only a direct call of `draw_grid_line` can ask for, gets
two Newton steps under `floating-point`.

- **Changes in drawings:** patterned grid lines under `floating-point`, by a
  pixel at the start and by whole dashes further along. They now equal those of
  the other backends. No example draws one.
- **Changed baselines**, in the patch: `tests/grid_dashed.rs` (`LAST_ON` is 8 for
  every backend) and `tests/grid_dashed_draw_calls.rs` (the separate
  `floating-point` hashes go; the hashes of the other backends hold for all).

```text
fix: repeat dashed grid lines every 12 pixels under floating-point

The pattern is laid out along the length of the line, which came from
micromath's approximate square root. It is up to 6 % too long, so dashes,
dots and dash-dots repeated too early, by an amount that depends on the
line. Horizontal and vertical lines need no root; diagonal ones get two
Newton steps. The pinned frames now are those of the other backends.

Changelog:
- **Dashed, dotted and dash-dot grid lines have the same pattern with every maths backend.** With `floating-point` (also enabled by `std` and `no_std`) dashes repeated after 11.4 to 12 pixels, depending on the length of the line, instead of 12.
```

## Checks

In a scratch copy with the three patches and the three tests:

| Command | Result |
|---|---|
| `cargo test` | 2,593 passed, 0 failed, 73 ignored |
| `cargo test --all-features` | 3,811 passed, 0 failed, 121 ignored |
| `libm-math`, `fixed-point`, `integer-math`, `cordic-math` alone: unit tests and the 71 test files with scatter, error bar, grid, axis, chart or board in their name | 1,067 to 1,072 passed, 0 failed |
| `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --check`, `cargo +1.88.0 check --all-features` | pass |
| `cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts` | passes |

A throw-away test drew 300,000 random sets of four points with `draw` and with
`draw_with_bounds(data.bounds())`, with ranges from about 3 to 3 million
`f32` steps. Compared with `f64`, no end was more than 1.0043 pixels off.

With only the `src/` part of the patches, exactly two existing tests failed in
the first two commands: `dashed_differs_from_solid_and_has_gaps` and
`dashed_grid_pixels_and_draw_calls`, the baselines named in section 3.

The emulator checks were not run with the patches. They compare target and host
of the same build, so their checksums change on both sides together.

The patches apply in any order. Each also applies to the other four
branches in the first section, and after
[`chart-size/02-scatter-unused-code.patch`](../chart-size/02-scatter-unused-code.patch)
together with
[`scatter-collision.patch`](../scatter-collision/scatter-collision.patch); those
combinations were not built.
