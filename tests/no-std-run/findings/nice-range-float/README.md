# `calculate_nice_range` limits that cannot be used

Found on `main` at `c8a8eff`, rustc 1.100.1, release build, overflow checks off.
Host results only (x86_64): [`extreme/`](../../extreme/) already compares the
float backends' results with two emulated processors. `src/**` is not edited.

## Answer

- **Finite input is affected on all five backends, also with patch 4.** Only at
  the ends of `f32`: limits from about 1.4e38 up, or a width of one or two
  subnormal steps (at most 2.8e-45). No ordinary data is affected once patch 4
  is in. [nice-range-f32-ends.patch](nice-range-f32-ends.patch) fixes it.
- **NaN and infinite input** gives limits that are not finite. That is left as it
  is, with a proposal below.
- The 153 of 270 noticed by the extreme-input check are its cases with a **NaN
  upper limit**: 58 with finite ends and 95 with an infinite end. Another 42
  with finite ends have an infinite one, so 195 of the 270 are unusable: 100 of
  175 finite and 95 of 95 infinite.

"Patch 4" is `04-nice-range-cuts-data.patch` of the plan item `lib-patches`
(`connected/01a2a85b-532a-7075-a065-9e3c182f5481`, in review).

## Smallest wrong finite call

```rust
calculate_nice_range(0.0, f32::from_bits(1), RangeCalculationConfig::default())
// (0.0, NaN) with all five backends and patch 4
```

`src/axes/range.rs:189` (line 192 with patch 4):
`rough_step = data_range / target_tick_count` rounds to zero. Its decade is then
0, `normalized_step` is `0 / 0`, the step is 0, the tick count `inf`, and line
257 (252) computes `inf * 0`.

At the other end, with the default configuration and patch 4:

| Data | Result | First `x` that fails | Where it overflows (line on `main`) |
|---|---|---|---|
| `0..3.1e38` | `(0, inf)` | 3.0e38 | 257, `nice_min + ticks * step` |
| `-x..0`, `x = 3.2e38` | `(-inf, NaN)` | 2.73e38 | 184, `min * negative_margin` |
| `-x..x`, `x = f32::MAX` | `(-inf, NaN)` | 1.43e38 | 257, then 188 `max - nice_min` |
| `3e38..3e38` | `(0, inf)` | 2.84e38 | 108, `min * 1.2` |

## What is promised

- **Rustdoc** of the function: "a nice range", returned as a tuple. It names no
  error, no restriction on the input and nothing about NaN or infinity.
- **`docs/ROBUSTNESS.md` line 250:** for NaN, infinity, `f32::MAX`/`MIN`, equal
  values and `min > max`, a "finite range with `min < max`".

So for finite input the results above are **broken promises**: the data is valid,
a finite range that holds it exists, and `ROBUSTNESS.md` asks for it. They are
unlikely in practice: no sensor delivers 1e38 or a width of 1e-45.

For NaN and infinite input no finite range holds the data. The rustdoc is not
broken. The `ROBUSTNESS.md` row asks for more than the function does. This is
not reported as a library fault: it is input that a caller should not pass, and a
row and a function that disagree.

## Counts

Calls with an unusable result / calls, with all five presets. For finite input:
a limit is not finite, `lo >= hi`, or a limit cuts the data by more than 1e-5.
For NaN or infinite input: a limit is not finite or `lo >= hi`.

Backends: **F** = `floating-point`, `libm-math` (identical counts). **X** =
`fixed-point`, `integer-math`, `cordic-math` (identical counts).

### Finite input

| Class | F without | F with patch 4 | X without | X with patch 4 | all five, both patches |
|---|---|---|---|---|---|
| extreme-check numbers, `min < max` | 100 / 175 | 100 / 175 | 145 / 175 | 100 / 175 | 0 |
| ordinary, 1e-4 to 1e9, `min < max` | 0 / 57,400 | 0 | 19,793 | 0 | 0 |
| edge values, `min < max` | 460 / 2,640 | 460 | 2,011 | 460 | 0 |
| edge values, `min == max` | 20 / 165 | 20 | 20 | 20 | 0 |
| edge values, `min > max` | 0 / 2,640 | 0 | 0 | 0 | 0 |
| random bits, up to 1e37 | 0 / 958,950 | 0 | 420,755 | 0 | 0 |
| random bits, near the ends | 1,117 / 41,050 | 1,117 | 20,340 | 1,117 | 0 |

`min > max` returns the two values swapped, not rounded. "Near the ends" is a
limit above 1e37 or a width below 1e-36.

### Infinite and NaN input

| Class | F without | F with patch 4 | X without | X with patch 4 | all five, both patches |
|---|---|---|---|---|---|
| extreme-check numbers, infinite end, `min < max` | 95 / 95 | 95 | 56 | 95 | 95 |
| infinite end, `min < max` | 55 / 55 | 55 | 36 | 55 | 55 |
| infinite end, `min == max` | 10 / 10 | 10 | 10 | 10 | 10 |
| infinite end, `min > max` | 55 / 55 | 55 | 55 | 55 | 55 |
| a NaN end | 55 / 55 | 55 | 55 | 55 | 55 |

The lower numbers of X without patch 4 are not better: those calls return finite
limits unrelated to the data (`0..inf` gives `(0, 2.1e10)`).

## Effect on a chart

No chart calls `calculate_nice_range`; this is a program that gives the result to
a y axis. `./run.sh effect` draws a two-point `LineChart` on 64 x 64 pixels,
plot rows 10..=53. **No call hung or panicked, and no picture was empty.**

With the float backends (the same without and with patch 4):

| Data | Limits | `LinearAxisBuilder::build` | Picture |
|---|---|---|---|
| `f32::MIN..MAX` | `(-inf, NaN)` | `Ok` | **wrong**: flat line at mid-height, no ticks |
| `0..3.1e38`, `3e38..3e38` | `(0, inf)` | `Ok` | **wrong**: flat line on the bottom row, ticks 0, 1, 2, 3 ... |
| `0..1e-45` | `(0, NaN)` | `Ok` | **wrong**: flat line at mid-height, no ticks |
| `0..inf`, `-inf..10`, `0..NaN` | a NaN limit | `Ok` | **wrong**: flat line at mid-height, no ticks |

No error reaches the program: `build` tests `min >= max`, which is false for NaN.

With the other three backends and patch 4, `build` is `Ok` too: `MIN..MAX` draws
above the plot area (rows 0..=49), `3e38..3e38` draws on the top row and
`-inf..10` on the top row. Without patch 4, `build` returns
`InvalidConfiguration` for `MIN..MAX`, `0..1e-45`, `-inf..10` and `0..NaN`.

With both patches and finite data, the limits are right and the float backends
draw `0..3.1e38` and `0..1e-45` correctly. **Some pictures stay wrong for other
reasons**, not in this function: `MIN..MAX` is a flat line on the bottom row
with the float backends (the chart computes `max - min`, which is `inf`), tick
labels are wrong for such ranges, and X cannot represent values this large or
small.

## Existing fixes

- **Branches under `refs/connected/origin/`:** none changes these cases.
  `src/axes/range.rs` is either the file on `main` or an older version of it. The
  chart effects were repeated on `01a29f25-191e-7099-b162-6991c12e8ca2`, which
  changes `linear.rs`: same pictures.
- **Patch 4** fixes every ordinary case on X and none of the cases above.
- **`axis-invalid-limits`** (plan #590, agent
  `01a2a684-2acc-73c1-9356-ed523d03aef2`, a patch in its report, not committed)
  has the finite fix. The patch here is **its `range.rs` part**, so that there is
  one fix and not two, with one rustdoc sentence added and its own small test.
- **`nice-limit-ticks`** (same plan, a behaviour change for the owner) rewrites
  the same lines. Not tried here; its report says NaN and infinite input behave
  as before.

## The patch

Apply after patch 4:

```sh
git apply 04-nice-range-cuts-data.patch
git apply tests/no-std-run/findings/nice-range-float/nice-range-f32-ends.patch
```

For finite input only limits that were not finite change: they become the data
value. No public API change. Its test is `tests/axes_nice_range_f32_ends.rs`.

On `c8a8eff` with patch 4:

| Check | Result |
|---|---|
| new test without the source change, each backend and none | 2 of 2 fail |
| new test and patch 4's test with it, each backend and none | all pass |
| `cargo test` / `cargo test --all-features` | 2,445 / 3,588 passed, 0 failed |
| `cargo fmt --check`, clippy with all targets and features | pass |
| `cargo +1.88.0 check --all-features`, `thumbv6m-none-eabi` build | pass |

Changelog line (Unreleased, Fixed):

> **`calculate_nice_range` returns finite limits for all finite data:** near
> `f32::MAX`, or for data only a few subnormals wide, it returned a NaN or
> infinite limit, and now returns the data value as that limit.

## Proposal for NaN and infinite input

The smallest behaviour is the present one, written down:

1. **Rustdoc** (in the patch): "For NaN or infinite input at least one limit is
   not finite." The counts above confirm it on all five backends with patch 4.
2. **Axis builders reject such limits**, so that the program gets an error. The
   `builder.rs` part of `axis-invalid-limits` does this; it is not in the patch
   here.
3. **Owner:** change the `ROBUSTNESS.md` row to match.

The alternative, to return `(0.0, 1.0)`, meets the row as written but turns bad
data into a plausible picture without an error. It also contradicts the test
`non_finite_data_does_not_give_a_finite_range` of patch 4.

## Run it

```sh
./run.sh counts [patch...]    # the tables, about half a minute when built
./run.sh effect [patch...]    # the chart effects
```

The committed tree is copied to `$TMPDIR` and the patches are applied to the
copy. To get patch 4:

```sh
git show origin/connected/01a2a85b-532a-7075-a065-9e3c182f5481:tests/no-std-run/findings/library-patches/04-nice-range-cuts-data.patch >"$TMPDIR/04.patch"
```

The counts use the five presets only; other configurations (a tick count of 0,
margins that are NaN or infinite) were not counted.
