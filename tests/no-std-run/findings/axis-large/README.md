# Axes with large ranges: overlapping ticks and labels that read 2147483647

Reproduced on `main` at `d6257b8` on the host, through the public API, with each
of the five maths backends. `src/**` is not edited here.

```sh
tests/no-std-run/findings/axis-large/check.sh    # exit 1: fault there, patch cures it
```

| Fault | Where | Backends | State |
|---|---|---|---|
| 1. The step stops growing with the range, so ticks and labels overlap | `f32::nice_step`, `i32::nice_step`, `LinearTickGenerator`: the power of ten is taken from the backend's number type | `fixed-point` from about 2,190,000, `integer-math` from about 219,000,000 | open, this patch |
| 2. A whole number outside `i32` reads "2147483647" or "-2147483648" | `f32::format`, `src/axes/traits.rs` (`*self as i32`) | all five | open, this patch |
| 3. From a step of about 1e11 the power of ten is dropped: 0..1e12 has ticks 0, 5, 10, 15 … | `nice_decade_step`, `src/axes/traits.rs` | `floating-point`, `libm-math`, `cordic-math` (the other two already overlap, fault 1) | open, this patch |

## Smallest calls

`LinearTickGenerator::new(5).generate_ticks(min, max, 32)`, labels:

| Call | Backend | Before | After (all backends) |
|---|---|---|---|
| `0.0f32, 2.19001e6` | `fixed-point` | 22 ticks: 0, 100000, 200000 … | 0, 1000000, 2000000 |
| `0.0f32, 2.19001e8` | `integer-math` | 22 ticks: 0, 10000000, 20000000 … | 0, 100000000, 200000000 |
| `0.0f32, 2.4e9` | `fixed-point` | 32 ticks: 0, 100000 … | 0, 1000000000, 2000000000 |
| `0.0f32, 1.0e12` | `floating-point` | 32 ticks: 0, 5, 10 … | 0, 5e11, 1e12 |
| `2.4e9f32.format()` | all five | "2147483647" | "2400000000" |

The other backends give the "after" ticks for the first three calls already.

## Limits before the patch

Measured by the study that wrote the patch, on the host at `d5d20a2`
(`src/axes` is the same at `d6257b8`). `check.sh` does not measure them again.

- Each cell reads last right / first wrong. FP (`floating-point`) and libm are
  always equal.
- "Right": at least two ticks, distinct labels, each tick within 1.25 pixels of
  its label's value, labels at least 10 rows apart, no tick missing, ticks
  reaching both ends. Vertical axis, 220 rows high.
- "Explicit" is a range given to `LinearAxisBuilder`; "data" is data put through
  `calculate_nice_range` with its default configuration (no chart does this by
  itself).
- The one-tick fault of symmetric ranges (N1 below) is not counted.

| Range | Kind | FP, libm | fixed-point | integer-math | cordic-math |
|---|---|---|---|---|---|
| 0..Y | explicit | 2.99998e9 / 3.00001e9 | 2.19000e6 / 2.19001e6 | 2.18999e8 / 2.19001e8 | as FP |
| -Y..0 | explicit | 2.99998e9 / 3.00001e9 | 2.19999e6 / 2.20001e6 | 2.19999e8 / 2.20001e8 | as FP |
| -Y..Y | explicit | 3.989e9 / 5.008e9 (N1 between) | 1.09999e6 / 1.10000e6 | 1.10000e8 / 1.10001e8 | as FP |
| -0.3Y..Y and -Y..0.3Y | explicit | 2.99998e9 / 3.00001e9 | 1.69030e6 / 1.69031e6 | 1.69029e8 / 1.69030e8 | as FP |
| -Y ± 50 | explicit | 3.67225e8 / 3.67228e8 | same | same | same |
| 0..Y | data | 2.50000e9 / 2.50002e9 | 2.19000e6 / 2.19001e6 | 2.18999e8 / 2.19001e8 | 2.99998e9 / 3.00001e9 |
| -Y..0 | data | 2.72726e9 / 2.72728e9 | 3.09289e5 / 3.09291e5 | 3.09289e5 / 3.09291e5 | 3.09289e5 / 3.09291e5 |
| -Y..Y | data | 2.85714e9 / 2.85716e9 | 1.04557e6 / next | 1.04557e8 / 1.04558e8 | 3.63635e9 / 3.63637e9 |
| -0.3Y..Y | data | 2.25562e9 / 2.25564e9 | 1.65009e6 / 1.65010e6 | 1.65009e8 / 1.65011e8 | 2.99998e9 / 3.00001e9 |
| -Y..0.3Y | data | 2.72726e9 / 2.72728e9 | 1.56707e6 / 1.56708e6 | 1.56708e8 / 1.56710e8 | 2.72726e9 / 2.72728e9 |
| -Y ± 50 | data | 1.95474e9 / 1.95476e9 | 2.19454e7 / 2.19455e7 | 1.10297e9 / 1.10298e9 | 1.95474e9 / 1.95476e9 |

## Limits after the patch

| Range | This patch alone | With the other axis patches too |
|---|---|---|
| 0..Y and mixed, explicit | none up to 1e37 | the same |
| -Y..0, explicit | 1.0e11 (N3) | the same |
| 0..Y, data | FP 3e19, libm 3e12, others none | FP 3e19, libm 3e12, others 3e25 (N4) |
| -Y..0, data | FP 2.7e19, libm 2.7e12, others still 3.09e5 | others 2.7e25 |
| -Y..Y, data | FP and libm 1.4e12, others 1.7e15 | 1.4e12 |
| -0.3Y..Y, data | FP and libm 2.3e11, others 5.1e15 | 2.3e11 |
| -Y..0.3Y, data | FP 2.1e19, libm 2.1e12, others 1.7e15 | FP 2.1e19, libm 2.1e12, others 2.1e25 |
| -Y ± 50, data | 8.3e10 | 8.3e10 |

"The other axis patches" are [tick-steps](../tick-steps/README.md), tick-labels
and library patch `04-nice-range-cuts-data`. Patch 04 is the one that lifts the
3.09e5 limit of -Y..0 data ranges.

## The patch

- [1-common.patch](1-common.patch): the step for finite values of 1 and above
  takes its power of ten from an `f64` loop, not from the backend's number type;
  `i32::nice_step` and `LinearTickGenerator` use `f32::nice_step`; whole numbers
  outside `i32` are written with the shortest digits that give the same `f32`,
  in full up to ten digits and with an exponent ("2.5e11") from 1e10. It also
  adds the test `tests/axis_large_ranges.rs` (7 tests).
- Then **exactly one** of:
  - [2-main.patch](2-main.patch) for `main` without tick-labels;
  - [2-after-tick-labels.patch](2-after-tick-labels.patch) when tick-labels is
    already applied.

`1-common.patch` alone does not build. No `alloc`, no public API change, labels
stay within 16 characters. The label of infinity does not change.

```sh
git apply tests/no-std-run/findings/axis-large/1-common.patch
git apply tests/no-std-run/findings/axis-large/2-main.patch
```

## Landing order

1. `tick-steps-rebased.patch` and `tick-labels.patch` (both of the tick-labels
   finding, on branch `connected/01a2b47a-15f0-7201-8a03-8d93aaf5f881` until it
   lands).
2. `1-common.patch` with `2-after-tick-labels.patch`, as one commit.

To land this fix first, use `2-main.patch`; `tick-labels.patch` then needs a
manual merge in `f32::format` and the import line of `ticks.rs`. tick-labels
must go in before this patch, not after it.

## Checks

`check.sh`, `tests/axis_large_ranges.rs` on each backend alone, with and without
`--tick-labels` (same counts):

| Backend | Without the patch | With the patch |
|---|---|---|
| `floating-point`, `libm-math`, `cordic-math` | 5 of 7 fail | 7 pass |
| `fixed-point`, `integer-math` | 7 of 7 fail | 7 pass |

`check.sh` exits 1 while the fault is there and the patch cures it, 0 once the
test passes without the patch, and above 1 on any other result (`--help` lists
the codes). It needs `TMPDIR` and works only in a scratch copy there.

The whole suite, in scratch copies of `d6257b8`, `cargo test` and
`cargo test --all-features` (0 failed everywhere):

| Tree | `cargo test` passed | `--all-features` passed |
|---|---|---|
| `main` with this patch | 2,597 | 3,806 |
| tick-labels only | 2,596 | 3,805 |
| tick-labels and this patch | 2,603 | 3,812 |
| `tick-steps-rebased`, tick-labels and this patch | 2,603 | 3,812 |

On each of the three trees with this patch, `cargo fmt --check`,
`cargo clippy --all-targets --all-features -- -D warnings`,
`cargo +1.88.0 check --all-features` and the thumbv6m-none-eabi build with
`no_std,basic-charts` pass.

**Changed baselines:**

- One unit test, in `src/axes/traits.rs`: `(-3.0e9f32).format()` now reads
  "-3000000000", not "-2147483648". `1-common.patch` changes it.
- [large-y](../large-y/README.md): the y-axis 0..Y row of its table becomes
  "none", so its `check.sh` will fail until the row is updated. This is from the
  study; `large-y` was not run here.

Flash, thumbv6m-none-eabi release images of `tests/no-alloc-link`, text + data:

| Image | main | patched | tick-labels | tick-labels and this |
|---|---|---|---|---|
| `axes_grid` | 55,200 | 57,024 (+1,824) | 55,780 | 57,120 (+1,340) |
| `no-alloc-link` | 98,892 | 100,332 (+1,440) | 99,348 | 100,576 (+1,228) |
| `pie_bar` (no axis) | 23,584 | 23,584 | 23,604 | 23,604 |

So images that draw axes grow by about 1.2 to 1.8 KB (the study, at `d5d20a2`,
said 1.3 to 1.6 KB).

From the study, not repeated here: host and QEMU mps2-an385 (a Cortex-M3 running
Cortex-M0 code) drew 16 patched pictures per backend alike, and in one million
random ranges per backend ticks changed only where the backend had rounded a
width just over a 1-2-5 boundary down (4 `floating-point`, 2 `fixed-point`).

## Left open

Faults the study found that this patch does not fix (all five backends):

| | Fault | Example | Source |
|---|---|---|---|
| N1 | One tick on a symmetric axis whose half width is 4 to 5 times a power of ten | -45..45 gives only 0 | `traits.rs`, the nice step |
| N2 | An `i32` axis beyond ±2e9 starts at a saturated tick | -2000000128..2000000128 | `ticks.rs`, `generate_ticks` |
| N3 | Adding the step repeatedly drifts, so the tick at 0 is lost (visible once patched) | -1.0000001e11..0 | `ticks.rs`, `generate_ticks` |
| N4 | The nice maximum lands just below the last tick, which is lost (visible once patched or with tick-steps) | `calculate_nice_range(0.0, 0.39, default)` | `range.rs` |

Line charts with `fixed-point` and `integer-math` still clip large data
(large-y), although their axis is now right.

## Proposed commit

```text
fix: draw readable ticks on axes with large ranges

Changelog:
- **Axes with large ranges have readable ticks with every maths backend.** Under `fixed-point` and `integer-math` the labels overlapped from about 2,190,000 and 219,000,000. Labels outside the `i32` range show their value instead of 2147483647; from 1e10 they use an exponent ("2.5e11"). `f32::nice_step` and `i32::nice_step` change in the same way for large values.
```
