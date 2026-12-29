# Axis tick labels that do not say the tick's value

Reproduced on `main` at `8df31eb` on the host, through the public API, with
each of the five maths backends. No emulator or board was used. `src/**` is not
edited here.

```sh
tests/no-std-run/findings/tick-labels/check.sh             # exit 1: faults there
tests/no-std-run/findings/tick-labels/check.sh --patched   # exit 0: gone
```

`--tick-steps` also applies tick-steps first. `check.sh --help` lists the exit
codes. The labels of every case are in `target/check/<backend>.txt`.

| Fault | Where | Backends | State |
|---|---|---|---|
| 1. A fraction is cut off: 0.5 reads "0", 42.7 reads "42" | `f32::format`, `src/axes/traits.rs:272` | all five | open, [tick-labels.patch](tick-labels.patch) |
| 2. Below 1 every label is "0.1": so are 0.01 and 0.001 | `LogTickGenerator`, `src/axes/ticks.rs:509` | all five | open, same patch |
| 3a. From 1000 on the label is cut to thousands: 1024 reads "1k" (base 2), 1096.6 reads "1k" (base e) | `LogTickGenerator`, `ticks.rs:476` | all five | open, same patch |
| 3b. High digits are lost from about 1e11: "00000000k" for 1e11, "47483647k" for 1e13 | `ticks.rs:479` (8-digit buffer, `i32` cast) | floating-point, libm-math, cordic-math (the others make no such tick) | open, same patch |
| 4a. 2.5 reads "2" and 7.5 reads "8" on a scale 0..10 | `LinearScale::format_value`, `src/axes/scale.rs:150` | all, `f32` only | open, [scale-labels.patch](scale-labels.patch) |
| 4b. 0.002 reads "0.0" (base 10), 0.001 reads "0.00" (base 2) | `LogarithmicScale::format_value`, `scale.rs:330`, `339` | all | open, same patch |
| 4c. 0.001 reads "0.00" | `CustomScale::format_value`, `scale.rs:408` | all | open, same patch |

Faults 4a to 4c are the same fault in the scale types. No chart or axis of the
library calls them; they are public API.

Where the fault shows today: `LinearAxis` draws `value.format()`, but with the
present tick steps its linear ticks are whole numbers. Fractions reach it once
[tick-steps](../tick-steps/README.md) lands, so **land the two together**: with
tick-steps alone the axis 0..1 reads 0, 0, 1. `AxisValue::format` and
`LogTickGenerator` show the faults on their own.

Not label faults, but they limit what a label can be: under `fixed-point` and
`integer-math` the logarithmic tick values themselves are inexact or missing
(0.1000061 for 0.1 after a dropped 0.01; nothing above 32768 under
`fixed-point`). The patched label shows the value the tick really has
("0.100006"). tick-steps repairs the values below 1.

## What the patches change for users

`tick-labels.patch`:

- **Whole-number labels are unchanged**, including "5k" for whole thousands on a
  logarithmic axis. `i32` axes are not affected.
- A fraction shows **six significant digits, at least two and at most ten
  decimals, trailing zeros removed**: "0.5", "42.7", "0.333333", "100000.5",
  "1234567.5". A value that rounds to zero is "0", never "-0".
- Logarithmic ticks: values that are not whole thousands are written in full
  ("1024"); below 5e-7 and from 1e15 they use an exponent ("1e-9", "1e16").

Why decimals from the value and not from the tick step: `AxisValue::format`
takes only the value, and its signature must not change. Trimming zeros keeps
the labels of the usual steps (1, 2, 5 times a power of ten) short, as short as
the step would. Six digits hide the `f32` noise (0.70000005 reads "0.7"); the
two-decimal minimum keeps 100000.05 apart from 100000. The price: a user who
formats 1/3 now gets "0.333333".

`scale-labels.patch` changes only labels that said another value: fractions from
1 to 1000 (`LinearScale`), values below 1 that are not a power of ten
(`LogarithmicScale`), and values below 0.01 (`CustomScale`). It needs
`tick-labels.patch`.

**Wider labels.** Labels are centred 8 pixels from the tick (default style), so
on a left axis a label of three or more characters reaches the tick marks and
the axis line. "100" does so today; "0.5" now does too, and longer fractions
cross further. A layout change is not part of these patches.

The code is integer arithmetic on the bits of the `f32`: no `alloc`, no public
API change, no `core` float formatting, the same result with every backend, and
at most 16 characters. Flash, thumbv6m release images of `tests/no-alloc-link`:

| Image | Before | Both patches |
|---|---|---|
| `axes_grid` | 55,200 | 55,936 (+736) |
| `no-alloc-link` | 98,892 | 99,348 (+456) |
| `axis_scales` | 26,516 | 28,480 (+1,964) |

The FRDM measurement image (`hardware/frdm-mcxa153`) draws no axis: 28,664
bytes of text before and after.

## Applying

```sh
git apply tests/no-std-run/findings/tick-labels/tick-labels.patch
git apply tests/no-std-run/findings/tick-labels/scale-labels.patch
```

### Together with tick-steps

**`tick-steps.patch` no longer applies to `main`**: the bounded power loop of
`LogTickGenerator` landed after it was written.
[tick-steps-rebased.patch](tick-steps-rebased.patch) is that patch resolved as
its README says (the clamps and the early `break` stay); one line also bounds
its new `while` loop by `POWER_LIMIT`. Apply it in place of the original,
before or after the two patches here. Its changelog line is still the one in
the tick-steps README, without "Labels still show whole numbers only".

One test of the tick-steps example then fails,
`line_chart_from_zero_to_one_has_y_ticks`: it finds tick rows by sampling one
column, which the wider "0.5" label now reaches (rows 5, 24, 27, 30, 55 instead
of 5, 30, 55). The ticks are where they were. If that example becomes a test,
replace its last assertion by:

```rust
for row in [5, 30, 55] {
    assert!(rows.contains(&row));
}
```

### Work in review

- The axes branch that edits `src/axes/linear.rs`,
  `connected/01a2b35c-9876-748a-b4ee-4d306ecff806` (empty viewports), touches no
  file of these patches.
- The other axes branch in this clone, `connected/01a29f25-…`, has the same
  `src/axes` as `main`.
- The numbered library patches in [library-patches](../library-patches/) that
  apply to `8df31eb` were tried one at a time, each followed by both patches
  here: no conflict. The results were not built.
  `label-colour/axis-label-colour.patch`, `nice-range-float`, `pie-title-size`
  and the aggregation port of patch 03 do not apply to `8df31eb` by themselves,
  so they were not tried.

## Existing tests that change

`tick-labels.patch` changes expectations that pinned the faults:

- `tests/axes_traits_comprehensive.rs:31`, `32`: 42.7 reads "42.7", not "42".
- the same file, line 72: 0.00001 reads "0.00001", not "0".
- `tests/axes_ticks_coverage_improvement.rs:280`: the label of 0.01 had to
  contain "0.1"; it now has to say the tick's value.
- `tests/axes_ticks_comprehensive.rs:350`: every label below 1 had to be "0.1";
  the same change.

New: `tests/axis_tick_labels.rs` (6 tests) and `tests/axis_scale_labels.rs`
(3). All 9 fail without their `src/` change (run on the default backend).

## Checks

In a scratch clone of `8df31eb`, for `tick-labels.patch` alone, both patches,
and both on top of `tick-steps-rebased.patch`: `cargo fmt --check`,
`cargo clippy --all-targets --all-features -- -D warnings`,
`cargo +1.88.0 check --all-features` and the thumbv6m-none-eabi build with
`no_std,basic-charts` pass, and:

| Patches | `cargo test` | `cargo test --all-features` |
|---|---|---|
| `tick-labels` | 2,567 passed, 0 failed | 3,771 passed, 0 failed |
| both | 2,570, 0 | 3,774, 0 |
| `tick-steps-rebased` and both | 2,570, 0 | 3,774, 0 |

`cargo test --no-default-features --features <backend>,line --lib --tests`
passes before and after both patches with each backend (9 more tests after).
`cargo test` in `hardware/chart-bench` passes with both (102).

## Left open

- `f32::format` still prints "2147483647" or "-2147483648" for a whole value
  outside `i32`. A unit test (`src/axes/traits.rs`, -3e9) pins it, and
  whole-number labels were to stay.
- `LinearScale` keeps its two-decimal and one-decimal forms: 0.125 reads "0.12"
  and 1050 reads "1.0k" or "1.1k". `tests/axis_scales_comprehensive.rs` pins
  this style ("1.2k" for 1234).

`check.sh` prints these under "OPEN" and does not count them.

## Draft changelog entry

For the commit that applies the patches:

```text
Changelog:
- **Axis tick labels now show the tick's value.** `f32::format` no longer cuts off fractions (0.5 read "0"); it shows up to six significant digits without trailing zeros. `LogTickGenerator` no longer labels every value below 1 "0.1", writes 1024 instead of "1k", and no longer drops digits of very large values. Whole-number labels do not change. Fraction labels are wider than before.
- `LinearScale`, `LogarithmicScale` and `CustomScale` no longer format 2.5 as "2" or small values as "0.00".
```
