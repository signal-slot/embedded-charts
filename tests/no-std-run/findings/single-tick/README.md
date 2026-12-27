# Axes that show one tick or lose their first or last tick

Four faults of the linear axis, with two patches. Checked on `main` at
`2a1514a` (`src/axes/` is unchanged since `d5d20a2`, where a study found them),
on the host and on QEMU mps2-an385, a Cortex-M3 running Cortex-M0 code. No board
was used. `src/**` is not edited here.

```sh
tests/no-std-run/findings/single-tick/check.sh   # exit 1: faults there, patches repair them
```

It needs `TMPDIR` and takes 2 to 3 minutes on 4 cores; `--backend <name>` runs
one maths backend (about 40 seconds), `--host-only` leaves QEMU out, `--help` lists the exit codes.

| Fault | Smallest call, `LinearTickGenerator::new(5).generate_ticks(min, max, 32)` | Where | Fixed by |
|---|---|---|---|
| N1. One tick when the step is rounded up past the ends | `(-45.0, 45.0)` gives 0; `(15.5, 24.5)` gives 20 | `traits.rs:211-219`, called from `ticks.rs:67` | [1-two-ticks.patch](1-two-ticks.patch) |
| N2. An `i32` axis near ±2e9 has saturated ticks | `(-2_000_000_128, 2_000_000_128)` gives -147483648, 1852516352 | `ticks.rs:148`, `195` | [2-exact-ticks.patch](2-exact-ticks.patch) |
| N3. Adding the step up drifts past the last tick | `(-1.0000001e11, 0.0)` loses 0; `2.4e9..2.5e9` ends in 2499999700 | `ticks.rs:195` | same |
| N4. A nice limit lands beside its tick, which is lost | `calculate_nice_range(0.0, 0.39, default)` gives 0.39999998 | `range.rs:257` | same |

No branch under `refs/connected/origin/` in this clone fixes any of them.

**Which backends.** N1: all five. N2 and N3: `floating-point`, `libm-math` and
`cordic-math` today; `fixed-point` and `integer-math` once the large-range patch
is in. N4: `libm-math` today; `fixed-point`, `integer-math` and `cordic-math`
once library patch 04 is in. With `floating-point` N4 has the other sign: the
upper limit is 0.40000004, which loses nothing, but the *lower* limit can land
above its tick: data whose limits are 0.02..0.05 got 0.020000001 and lost 0.02.

## The patches

Neither changes the public API, uses `alloc`, or touches the label text.

**1-two-ticks.patch** applies to `main` by itself. If fewer than two ticks lie on
the axis, it tries the next smaller nice step, at most twice. If that does not
give two ticks either, the axis stays as it was.

- An axis that had two ticks is never touched.
- The new axes have 2 to 5 ticks. Fewer than two multiples of 5 means that the
  axis is narrower than 10, which holds at most 5 multiples of 2. (From 10 to 5
  and from 2 to 1 it is at most 4.) So ticks are at least a fifth of the axis
  apart: 12 rows on an axis 64 pixels high. The label font is 10 rows high, so
  **labels do not overlap**. The test checks this for 59,892 axes.
- An axis with minor ticks gets those too; with one major tick it had none.

**2-exact-ticks.patch** needs a tick-steps patch first: `needs/tick-steps.patch`,
which is the version of the patch-order branch
(`connected/01a2b211-4bf4-739f-bca4-299fbdf5b89b`), or `tick-steps-rebased.patch`
of the tick-labels finding.

- N2: the running tick is an `f32` and becomes the axis type only when it is
  returned.
- N3: the next tick is the next whole multiple of the step, not a sum.
- N4: a limit within 4 rounding steps (`f32::EPSILON`) of a short decimal number
  becomes that number. It does not move past the data by this.

It does not need the large-range patch or library patch 04. They only make N2 to
N4 visible with more backends, so `check.sh` applies them. The two patches here
can go in either order.

**Combinations tried:** both patches apply with tick-steps or
tick-steps-rebased, tick-labels, scale-labels, both forms of the large-range
patch, library patch 04 and nice-range-f32-ends. With all of them together, the
axis tests of each patch pass (`libm-math`).

`needs/large-range.patch` is copied from the report of agent
`01a2b4f1-574b-767d-9cd3-29eaa7717beb` (its `1-common` and `2-main` in one file).
Both files in `needs/` belong to other findings. Drop them when those patches land.

## How many axes change

280,000 random axes with five wanted ticks, 40,000 of each kind, before and
after, per backend. `src/survey.rs` says what the kinds are.

**1-two-ticks.patch on `main`.** Share of axes whose ticks change:

| Kind | FP, libm | cordic-math | integer-math | fixed-point |
|---|---|---|---|---|
| symmetric, 4 to 1e6 wide | 10.51 % | 10.51 % | 10.51 % | 8.84 % |
| 0..y, 4 to 1e6 | 0 | 0 | 0 | 0 |
| anywhere, 4 to 1e6 | 2.35 % | 2.35 % | 2.35 % | 1.94 % |
| anywhere, 1e-3 to 4 | 3.72 % | 3.72 % | 3.71 % | 3.72 % |
| anywhere, 1e6 to 1e12 | 1.62 % | 1.62 % | 0.36 % | 0 |
| limits from `calculate_nice_range` | 1.41 % | 2.33 % | 2.19 % | 1.99 % |
| `i32`, 4 to 4e9 | 1.90 % | 1.90 % | 1.43 % | 0.98 % |

**Every changed axis had one tick or none before.** No axis that already had two
changed, with any backend. From a width of 4 to 1e6, every axis now has two ticks
or more. Examples (`floating-point`):

| Axis | Before | After |
|---|---|---|
| -4.163735..4.163735 | 0 | -4, -2, 0, 2, 4 |
| 10.567613..19.020172 | 15 | 12, 14, 16, 18 |
| -3.3090851..4.990636 | 0 | -2, 0, 2, 4 |
| 100851.5..182932.38 | 150000 | 120000, 140000, 160000, 180000 |
| `i32` -8727..-716 | -5000 | -8000, -6000, -4000, -2000 |

**Axes narrower than 4 need tick-steps.** On `main` 38,512 of the 40,000 still
have fewer than two ticks after this patch, because steps below 1 are wrong
there. With tick-steps first, this patch changes 1.65 % of them and none is left
with fewer than two. Until the tick-labels patch is in, ticks between whole
numbers are labelled with whole numbers.

**2-exact-ticks.patch**, on top of patch 1, tick-steps, large-range and patch 04:

| Kind | FP | the other four |
|---|---|---|
| symmetric, 0..y, anywhere up to 1e6, narrow | 0 | 0 |
| anywhere, 1e6 to 1e12 | 13.81 % | 13.81 % |
| limits from `calculate_nice_range` | 3.17 % | 3.42 % |
| `i32`, 4 to 4e9 | 4.77 % | 4.77 % |

These are repairs of axes that had two ticks or more:

- **Large:** the number of ticks stays; -10000001000 becomes -10000000000.
- **Nice limits:** 1,267 (FP) or 1,370 axes get the lost end tick back. For
  example 0.004..0.007999999 with ticks up to 0.007 is now 0.004..0.008 with
  ticks up to 0.008. The limits themselves lose their rounding error on 5,945
  (FP) or 4,211 axes, mostly without an effect on the ticks.
- **`i32`:** -2147483648, -1647483648, ... becomes -2000000000, -1500000000, ...
  Axes that end near 2147483647 lose a false tick there, which was out of step.

## Pictures

An axis -45..45, 64 pixels high, without its grid lines; rows from the top to the
middle:

```text
    before                                    after
 0  ..............###.........                ...#.#..#...#.###.........
 1  ..............###.........                ..#..#..#...#.###.........
 2  ..............###.........                ..#####.#...#.###.........
 3  ..............###.........                .....#...#.#..###.........
 4  ..............###.........                .....############.........
 5  ..............###.........                ..............###.........
 6  ..............###.........                ..............###.........
 7  ..............###.........                ..............###.........
 8  ..............###.........                ..............###.........
 9  ..............###.........                ..............###.........
10  ..............###.........                ..............###.........
11  ..............###.........                ..............###.........
12  ..............###.........                ...###....#...###.........
13  ..............###.........                ..#...#..#.#..###.........
14  ..............###.........                ......#.#...#.###.........
15  ..............###.........                ....##..#...#.###.........
16  ..............###.........                ...#....#...#.###.........
17  ..............###.........                ..#......#.#..###.........
18  ..............###.........                ..###############.........
19  ..............###.........                ..............###.........
20  ..............###.........                ..............###.........
21  ..............###.........                ..............###.........
22  ..............###.........                ..............###.........
23  ..............###.........                ..............###.........
24  ..............###.........                ..............###.........
25  ..............###.........                ..............###.........
26  .......#......###.........                .......#......###.........
27  ......#.#.....###.........                ......#.#.....###.........
28  .....#...#....###.........                .....#...#....###.........
29  .....#...#....###.........                .....#...#....###.........
30  .....#...#....###.........                .....#...#....###.........
31  ......#.#.....###.........                ......#.#.....###.........
32  .....############.........                .....############.........
```

The label of a tick close to the end of the axis reaches past the end, as "100"
on 0..100 does today. Here "40" loses its top rows at the edge of the display.

**No stored picture baseline changes.** All baseline tests of the repository pass
unchanged with both patches. The first frame of 33 examples, rendered from
`main`, from `main` with patch 1, and with all patches of `check.sh`, is
identical. `time_provider_demo` draws no window, and later frames were not
compared. The emulator checks compare host and target of the same build, so
their checksums move on both sides together; they were not run with the patches.

**Host and target agree.** `check.sh` draws ten axes with ticks, labels and grid
lines, among them -45..45 upright, lying and with minor ticks, and 15.5..24.5.
Pixels, tick values and their bits are the same on the host and on QEMU
mps2-an385 with all five backends, with patch 1 alone and with everything.

## Checks

Regression tests, from `check.sh`, the same with each of the five backends:

| Test | Without its patch | With it |
|---|---|---|
| `tests/axis_two_ticks.rs` (patch 1) | 3 of 4 fail | 4 pass |
| `tests/axis_exact_ticks.rs` (patch 2) | 3 of 4 fail | 4 pass |

The fourth test in each file passes on both sides on purpose: axes with two ticks
stay, and nice limits hold the data. `axis_exact_ticks.rs` also passes, without
testing much, where another open fault hides N2 to N4 (see its header).

In scratch copies, with patch 1 alone and with everything that `check.sh` applies:

| Command | Patch 1 | Everything |
|---|---|---|
| `cargo test` | 2,594 passed, 0 failed | 2,611 passed, 0 failed |
| `cargo test --all-features` | 3,803 passed, 0 failed | 3,820 passed, 0 failed |
| unit, axis, grid and line tests with each of the other four backends alone | 0 failed | 0 failed |
| `cargo fmt --check`, clippy with all targets and features and `-D warnings`, `cargo +1.88.0 check --all-features`, thumbv6m-none-eabi build with `no_std,basic-charts` | pass | pass |

`tick_steps.rs` of the tick-steps finding passes with everything (`fixed-point`).

`check.sh` was itself tried with a broken patch (exit 5), a changed checksum
(exit 5), an emulator that hangs (exit 4), a tree with patch 1 (exit 1) and a
tree with all patches (exit 0).

Flash, thumbv6m release images of `tests/no-alloc-link`, bytes:

| Image | `main` | Patch 1 | All before patch 2 | Patch 2 |
|---|---|---|---|---|
| `axes_grid` | 55,200 | 55,852 (+652) | 58,392 | 58,908 (+516) |
| `no-alloc-link` | 98,892 | 99,212 (+320) | 101,356 | 101,520 (+164) |

## Draft changelog entries

For the commit that applies patch 1:

```text
Changelog:
- **An axis no longer shows a single tick because its step was rounded up past its ends.** An axis such as -45..45 or 15.5..24.5 now takes the next smaller step: -40, -20, 0, 20, 40. Grid lines that follow the axis appear as well. Axes that already had two ticks do not change.
```

For patch 2:

```text
Changelog:
- **Axes no longer lose their first or last tick to rounding.** Ticks are whole multiples of the step also for large values (2500000000, not 2499999700), `i32` axes near ±2,000,000,000 have no saturated ticks, and `calculate_nice_range` returns 0.4 instead of 0.39999998.
```

## Left open

- Above a step of about 1e11 `main` drops the power of ten (N5 of the study);
  such axes can keep fewer than two ticks until the large-range patch is in.
- `calculate_nice_range` multiplies negative minima by 1.1, so -0.5 gives -0.55.
  Such a limit is no tick by design. The upper limit can still be one rounding
  step below negative data, as before (-0.050000012 for -0.049999997).
