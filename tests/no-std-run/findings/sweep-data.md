# Data sweep: scales returned NaN, and its sign bit differed

**Fixed by `efd7eef`.** Both cases below are gone: `sweep-data/check.sh` exits 0
and counts no `Ok(NaN)` case. A linear range wider than `f32::MAX` now maps
correctly, and so does a logarithmic range only a few `f32` steps wide;
`tests/axis_scale_limits.rs` covers both. The rest of this page is the finding as
it was on d821e47, and its line numbers are of that commit.

Found by [`sweep-data`](../sweep-data/README.md) on d821e47. Not known before:
the moving average's NaN comes from infinite inputs, these come from finite ones.

`LogarithmicScale` and `LinearScale` accept some finite ranges for which they
then return `Ok(NaN)`. The bits of a computed NaN are not defined by Rust: the
x86_64 host makes `ffc00000`, both targets `7fc00000`. The sign bit is only how
it was noticed; the NaN is the fault, and it occurs on the host too.

- Host: x86_64 Linux, rustc 1.100.1, release, library with one maths backend and
  without `std`.
- Targets: `thumbv6m-none-eabi` on QEMU 8.2.2 `mps2-an385` (a Cortex-M3 running
  Cortex-M0 code) and `riscv32imac-unknown-none-elf` on QEMU's riscv32 `virt`
  machine. These are emulator results, not on-board ones.
- Both targets give the same values, and all five backends are affected.

Of 1320 cases per backend these differ, on each target, only in the bits of NaN,
so `sweep-data/check.sh` lists them as `NANBITS` and exits 3. Its `OKNAN` lines
count the same numbers of cases with a NaN result:

| backend | `log-scale` | `linear-scale` |
|---|---|---|
| floating-point, libm-math | 20 | 3 |
| fixed-point, integer-math, cordic-math | 24 | 3 |

Every differing value is such a NaN. No other family differs.

## 1. `LogarithmicScale::transform`: ends that are nearly equal

```rust
use core::hint::black_box;
let min = black_box(9.0f32);
let scale = AxisScale::new(AxisScaleType::Log10, ScaleConfig::new(min, min.next_up()))?;
scale.transform(min) // Ok(NaN)
```

Source: `src/axes/scale.rs:192`, `log_range = log_max - log_min`. The two
logarithms round to the same `f32`, so `log_range` is 0 and `transform` divides
0 by 0 (line 229).

| backend | host | thumbv6m | riscv32imac |
|---|---|---|---|
| all five | `ffc00000` | `7fc00000` | `7fc00000` |

This is not rare for neighbouring numbers: of the ranges `n..n.next_up()` with
whole `n` from 1 to 2000, between 1632 (`floating-point`) and 1741 (`libm-math`)
give NaN on the host.

## 2. `LinearScale`: a span above `f32::MAX`

```rust
use core::hint::black_box;
let max = black_box(f32::MAX);
let scale = LinearScale::new(ScaleConfig::new(-max, max))?;
scale.transform(max)         // Ok(NaN)
scale.inverse(black_box(0.0)) // Ok(NaN)
scale.get_ticks(3)?[0]       // NaN
```

Source: `src/axes/scale.rs:95`, `range = config.max - config.min` is infinite.
`transform` divides infinity by infinity (line 106); `inverse` (line 115) and
`get_ticks` (line 132) multiply 0 by infinity. No maths backend is involved.

| call | host | thumbv6m | riscv32imac |
|---|---|---|---|
| each of the three, all five backends | `ffc00000` | `7fc00000` | `7fc00000` |

Other values are wrong without being NaN: `transform(0.0)` is 0, not 0.5, and
`inverse(0.5)` is infinite.

`black_box` keeps the compiler from computing the results at build time.

## Visible effect

A caller that turns the result into a pixel gets 0 for NaN (`NaN as i32`), so
the point lands at the start of the axis without an error. No chart in `src/`
uses these scales; they are public types for the caller's own drawing.

## Proposed patch (not applied)

`efd7eef` maps these ranges instead of refusing them, so this patch is obsolete.
It is kept as part of the record.

Refuse such a range when the scale is built, with the error that `min >= max`
already gives. No single position is right for these values, and
`docs/ROBUSTNESS.md` asks for `Err(InvalidRange)` at build for bad scale ranges.

```diff
--- a/src/axes/scale.rs
+++ b/src/axes/scale.rs
@@ -93,6 +93,10 @@
         }
 
         let range = config.max - config.min;
+        // An infinite range would turn values into NaN.
+        if !range.is_finite() {
+            return Err(ChartError::InvalidRange);
+        }
         Ok(Self { config, range })
     }
 }
@@ -190,6 +194,11 @@
         #[cfg(not(feature = "std"))]
         let (log_min, log_max) = (config.min.log(base), config.max.log(base));
         let log_range = log_max - log_min;
+        // Ends too close for their logarithms to differ, or a base too close
+        // to 1: dividing by this range would turn values into NaN.
+        if log_range == 0.0 || !log_range.is_finite() {
+            return Err(ChartError::InvalidRange);
+        }
 
         Ok(Self {
             config,
```

Tried in a copy of d821e47:

- `sweep-data/check.sh` exits 0: 1320 of 1320 cases equal for every backend on
  both targets (tried before the check had status 3);
- `cargo test --all-features`: 3314 passed, 0 failed, 130 ignored;
- `cargo clippy --all-targets --all-features -- -D warnings` and
  `cargo fmt --check`: clean.

It changes behaviour: ranges that were accepted become an error, so it needs a
regression test for each case and a changelog line. `CustomScale::get_ticks`
builds a `LinearScale` and would return the same error.
