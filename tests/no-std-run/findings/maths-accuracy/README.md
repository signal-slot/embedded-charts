# The five maths backends against exact values

A host program that calls every function of `embedded_charts::math::Math` and
compares the result with `f64` maths. [`../../maths`](../../maths) compares a
processor with the host on the same backend, so it cannot see a result that is
wrong on both. This does. Nothing here ran on a processor or an emulator.

Measured on `0306afe`, x86_64 Linux, micromath 2.2.0, library built without
`std`, `alloc` and `no_std`.

## Result

- One fault reaches a chart: with `floating-point`, the default backend,
  `Math::sqrt(-0.0)` is 2.8e19. A bubble chart draws a point of value -0.0 at the
  largest size instead of the smallest (F1).
- 13 faults in all. No review branch fixes F1 to F7; there is a tested patch
  below. F8 to F13 are fixed or documented on review branches.
- No function panicked, with overflow checks on. `libm-math` has no fault.

## Running

```sh
./check.sh                     # all five backends, one line per function
./check.sh --faults            # also the faults, and the largest error without them
./check.sh --examples          # the smallest call of each fault, and its effect
./check.sh --self-test         # prove that the check can fail
```

The check fails on a fault that the list below does not have, on a listed one
that shows up for another kind of input or with a larger error, and on a public
function of `Math` without a line. A listed fault that is gone is reported as
`GONE` and is no failure, so a fix in the library does not break the check.

## How results are sorted

The reference is `f64` maths on the value that the backend received, so the
rounding of an input does not count. It is then rounded to `f32`, or limited to
the range of `I16F16` or the scaled `i32`, which the library documents.

| Class | Meaning |
|---|---|
| ordinary | within what the documentation or the number format implies |
| `large` | further off, or infinite |
| `undefined` | no finite result exists, and it is not the documented stand-in (such as 0 for the square root of a negative number) |
| `nan`, `sign`, `panic` | NaN, a wrong sign or a panic for finite input |

The limits are in `Limits` in [`src/number.rs`](src/number.rs) and the `*_allowed`
functions in [`src/main.rs`](src/main.rs). They sort results and promise nothing.
They come from micromath's documentation, the documentation of the backends and,
where neither says anything, `tests/math_backend_accuracy.rs`. That test sweeps
ordinary values; the inputs here add zeros, values around zero, multiples of
pi/2 with their neighbours, and the ends of each type. Pairs are all combined.

| Inputs | Values, with both signs |
|---|---|
| `chart` | 0.001 to 32000.5: data values, percentages, degrees |
| `quarter-turn` | multiples of pi/2 up to 8 pi, and 100, 1000 and 10001 times pi/2, each with its three neighbours on both sides |
| `zero` | 0 and -0 |
| `near-zero` | smallest subnormal to 0.0001; the smallest steps of the integer types |
| `limit` | 1e6 to the largest `f32`; near the ends of the integer types |

## Faults

"Effect" says whether a chart, axis or animation calls the function with such
input. Outside `src/math`, `src/` calls only `sqrt`, `abs`, `floor`, `pow`, `ln`,
`log10`, `sin` and `cos` of `Math`. Lines are those of `0306afe`; `b:` stands for
`src/math/backends.rs`.

| Id | Backend | Smallest call | Result | Exact | Source | Effect on a chart | State and patch |
|---|---|---|---|---|---|---|---|
| F1 | `floating-point` | `sqrt(-0.0)` | 2.8e19 | -0.0 | b:13 | **Yes**, see below | new, patch below |
| F2 | `floating-point` | `atan2(0.0, 0.0)`, `atan2(0.0, 1e-23)`, `atan2(1e-23, -1e-22)` | NaN, NaN, 3.1416 | 0, 0, 3.0419 | b:95 | none found: nothing calls `atan2` | open, patch below. `1dd47b1` documents only NaN for (0, 0) |
| F3 | `floating-point` | `atan2(-0.0, -1.0)`, `atan2(-1e-10, -1.0)` | +pi | -pi | b:95 | none found, as F2 | documented by `1dd47b1` for a tiny y, patch below |
| F4 | `floating-point` | `pow(-4.0, 0.5)` | 2.0 | NaN | b:55 | none found: `pow` gets base 10 or a log tick base of at least 2 | new, patch below |
| F5 | `floating-point` | `pow(-1.0, 5e9)` | NaN | 1.0 | b:55 | none found, as F4 | new, patch below |
| F6 | `floating-point` | `sin(32000.5)`, `cos(1e6)` | 0.2330, 0.924 | 0.2350, 0.937 | b:70, b:75 | Only where the angle is that large, see below | new, patch below |
| F7 | `integer-math` | `ceil(-2147483.648)` | -2147483.648 | -2147483 | b:771-778 | none found: nothing calls `ceil` | new, patch below |
| F8 | `fixed-point`, `integer-math`, `cordic-math` | `atan2(1.0, 1.0)` (`fixed-point`, `cordic-math`); `atan2(12.0, -23.4)` (`integer-math`) | 0.724; 2.740 | 0.785; 2.668 | b:369-392; b:863-873 | none found, as F2 | fix in review, `1dd47b1` |
| F9 | `integer-math`, `cordic-math` | `atan2(0.0, -1.0)` (`integer-math`); `atan2(-1e-10, -1.0)` (`cordic-math`) | -pi; +pi | +pi; -pi | b:880; b:1177-1180 | none found, as F2 | fix in review, `1dd47b1`; it documents that `cordic-math` does not tell -0.0 from 0.0 |
| F10 | `fixed-point`, `integer-math`, `cordic-math` | `tan(1.571)` | 100 | -4910 | b:303; b:822; b:994 | none found: nothing calls `tan` | fix in review, `1dd47b1` |
| F11 | `fixed-point`, `integer-math` | `tan(1.57)` | 100 | 1256 | b:301-307; b:820-826 | none found, as F10 | kept and documented by `1dd47b1`; `cordic-math` documents it on `main`. No other patch proposed |
| F12 | `fixed-point`, `integer-math` | `to_degrees(1.0)`; `to_radians(720.0)` | 57.29588 and 57.288; 12.56635 and 12.568 | 57.29578; 12.56637 | b:317-318, b:325-326; b:835, b:841 | none found: nothing calls either | fix in review, `358eb86` |
| F13 | `fixed-point` | `log10(0.0)` | -43.43 | -100 stands in for minus infinity, as in `ln` | b:279-281 | A linear axis calls it for a step below 1/65536, but gets the same step (10) with -43.43 and with -100 | fix in review, `46ac2bb` |

The three review commits are on
`refs/connected/origin/remotes/origin/connected/01a2ae9d-566e-7095-84d3-1e60ca43029f`
(tip `46ac2bb`). There F10, F12 and F13 are gone, F8 and F9 are left only for
signed zeros under `cordic-math`, which it documents, and F11 stays. F1 to F7 are
not changed there.

### F1: a bubble of the wrong size

`ScatterChart` with `SizeScaling::SquareRoot` calls `Math::sqrt` on
`(y - min) / (max - min)` (`src/chart/scatter.rs:524`). For y = -0.0 and a
minimum of 0.0 that is -0.0, which `clamp(0.0, 1.0)` lets through. Values 0.0,
-0.0 and 10.0 with sizes 4 to 20 and square markers:

| Middle value | `floating-point` | the other four |
|---|---|---|
| 0.0 | 4 x 4 pixels | 4 x 4 |
| -0.0 | **20 x 20 pixels** | 4 x 4 |

-0.0 is an ordinary result: -0.04 rounded to one decimal, or `0.0 * -1.0`. The
0.0 must come first in the data, so that it is the minimum. `F32Ops::sqrt`
(`src/math/f32ops.rs:33`) has the same fault, but its callers only pass sums of
squares, which are never -0.0. The other `Math::sqrt` calls do the same.

micromath's `sqrt(0.0)` is 8.1e-20. That counts as ordinary error here, and the
patch makes it 0.

### F6: large angles

`fill_aa_sector` passes its angles on unreduced. A sector of radius 40 and 1.5
radians, compared with the one from the same angle reduced to one turn:

| Start angle | Pixels that differ | With the patch |
|---|---|---|
| 1000 | 8 | 8 |
| 32000.5 | 71 | 0 |
| 1e6 | 158 | 0 |
| 1e7 | 731 | 453 |

Its documentation already warns that a slice is inexact from about 10,000
radians, because neighbouring `f32` angles are then 0.001 apart. Pie charts use
angles within one turn.

## Proposed patch for F1 to F7

Against `0306afe`; it also applies to `46ac2bb`. The documentation comment that
`1dd47b1` adds to `FloatingPointBackend` (NaN for `atan2(0, 0)`, +pi for a tiny
negative y) must then go. No public API change. `F1` alone needs only the two
`sqrt` parts.

With it, F1 to F5 and F7 are gone, and F6 for every tested angle up to 1e12
radians. From 1e18 on `f64` cannot reduce the angle either; neighbouring `f32`
values are far more than a turn apart there. The `f64` remainder of F6 adds software `f64` code on a processor
without a double-precision unit; its size and time were not measured.

```diff
diff --git a/src/math/backends.rs b/src/math/backends.rs
index 84e31b2..f903066 100644
--- a/src/math/backends.rs
+++ b/src/math/backends.rs
@@ -10,6 +10,10 @@ pub struct FloatingPointBackend;
 impl MathBackend<f32> for FloatingPointBackend {
     #[inline]
     fn sqrt(&self, x: f32) -> f32 {
+        // micromath gives 2.8e19 for -0.0 and 8.1e-20 for 0.0.
+        if x == 0.0 {
+            return x;
+        }
         micromath::F32Ext::sqrt(x)
     }
 
@@ -52,6 +56,16 @@ impl MathBackend<f32> for FloatingPointBackend {
 
     #[inline]
     fn pow(&self, x: f32, y: f32) -> f32 {
+        if x < 0.0 {
+            // micromath takes 0.5, 0.25, ... for whole numbers, and whole
+            // numbers above 2^32 for fractions. From 2^24 on all are even.
+            if y != micromath::F32Ext::floor(y) {
+                return f32::NAN;
+            }
+            if y.abs() >= 16_777_216.0 {
+                return micromath::F32Ext::powf(-x, y);
+            }
+        }
         micromath::F32Ext::powf(x, y)
     }
 
@@ -67,12 +81,12 @@ impl MathBackend<f32> for FloatingPointBackend {
 
     #[inline]
     fn sin(&self, x: f32) -> f32 {
-        micromath::F32Ext::sin(x)
+        micromath::F32Ext::sin(within_a_turn(x))
     }
 
     #[inline]
     fn cos(&self, x: f32) -> f32 {
-        micromath::F32Ext::cos(x)
+        micromath::F32Ext::cos(within_a_turn(x))
     }
 
     #[inline]
@@ -92,7 +106,48 @@ impl MathBackend<f32> for FloatingPointBackend {
 
     #[inline]
     fn atan2(&self, y: f32, x: f32) -> f32 {
-        micromath::F32Ext::atan2(y, x)
+        if x.is_nan() || y.is_nan() {
+            return f32::NAN;
+        }
+        // Only the ratio matters. micromath squares both values, which gives
+        // NaN when the squares underflow or overflow, so the larger one is
+        // brought to 1. Its sign for a tiny negative y is wrong as well, so it
+        // gets the magnitude of y.
+        let largest = x.abs().max(y.abs());
+        let unit = |v: f32| {
+            if v.abs() == largest {
+                1.0
+            } else {
+                v.abs() / largest
+            }
+        };
+        let angle = if largest == 0.0 {
+            0.0
+        } else {
+            micromath::F32Ext::atan2(unit(y), unit(x))
+        };
+        let angle = if x.is_sign_negative() {
+            core::f32::consts::PI - angle
+        } else {
+            angle
+        };
+        if y.is_sign_negative() {
+            -angle
+        } else {
+            angle
+        }
+    }
+}
+
+/// `x` reduced to one turn if it is so large that micromath's own reduction in
+/// `f32` is off by more than its documented 0.002. The remainder is taken in
+/// `f64`, because the error of an `f32` turn would add up as well.
+#[cfg(feature = "floating-point")]
+fn within_a_turn(x: f32) -> f32 {
+    if x.abs() > 4096.0 {
+        (f64::from(x) % core::f64::consts::TAU) as f32
+    } else {
+        x
     }
 }
 
@@ -769,12 +824,10 @@ impl MathBackend<i32> for IntegerBackend {
 
     #[inline]
     fn ceil(&self, x: i32) -> i32 {
-        let floor = self.floor(x);
-        if floor == x {
-            floor
-        } else {
-            floor.saturating_add(INTEGER_SCALE)
-        }
+        // In i64: the floor of the lowest values does not fit an i32.
+        let scale = INTEGER_SCALE as i64;
+        let ceil = -(-(x as i64)).div_euclid(scale) * scale;
+        ceil.min(i32::MAX as i64) as i32
     }
 
     #[inline]
diff --git a/src/math/f32ops.rs b/src/math/f32ops.rs
index a4fe6fa..14a45c2 100644
--- a/src/math/f32ops.rs
+++ b/src/math/f32ops.rs
@@ -30,6 +30,10 @@ impl F32Ops for f32 {
         micromath::F32Ext::round(self)
     }
     fn sqrt(self) -> f32 {
+        // micromath gives 2.8e19 for -0.0 and 8.1e-20 for 0.0.
+        if self == 0.0 {
+            return self;
+        }
         micromath::F32Ext::sqrt(self)
     }
     fn log(self, base: f32) -> f32 {
```

Tried in a clone of `0306afe`:

| Check | Result |
|---|---|
| `cargo test --all-features` | 3,545 passed, 0 failed |
| `cargo test` | 2,431 passed, 0 failed |
| `cargo test`, `floating-point` without `std`, all chart features but anti-aliasing | 3,285 passed, 0 failed |
| the same with `integer-math` | 3,228 passed, 0 failed |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo +1.88.0 check --all-features`, the `thumbv6m-none-eabi` build | pass |

The library's tests were not run with the patch on `46ac2bb`; this check was.

## Largest errors

Without the faults, whose errors are in the list at the end. The input shown is
the one that comes closest to the limit of its class, which is not always the
one with the largest number. 0 means that every result is the exact one, rounded
to the type.

### `floating-point`

| Function | Absolute | Relative | At | Faults |
|---|---|---|---|---|
| `sqrt` | 4.29e-2 | 6.07e-2 | `sqrt(0.5) = 0.75, should be 0.7071067690849304` | F1 |
| `abs` | 0 | 0 | every input |  |
| `min` | 0 | 0 | every input |  |
| `max` | 0 | 0 | every input |  |
| `floor` | 0 | 0 | every input |  |
| `ceil` | 0 | 0 | every input |  |
| `pow` | 1.26e14 | 1.67e-4 | `pow(0.99, -4096.0) = 7.553587845655429e17, should be 7.554848848053535e17` | F4, F5 |
| `ln` | 6.10e-5 | 7.34e-6 | `ln(4096.0) = 8.317827224731445, should be 8.317766189575195` |  |
| `log10` | 3.05e-5 | 8.05e-7 | `log10(1.1754944e-38) = -37.9298095703125, should be -37.929779052734375` |  |
| `sin` | 1.56e-3 | 5.09e-3 | `sin(-10000.0) = 0.3040579557418823, should be 0.3056143820285797` | F6 |
| `cos` | 1.19e-3 | 6.48e-1 | `cos(15709.532) = 0.0030278139747679234, should be 0.0018377122469246387` | F6 |
| `tan` | 1.19e-7 | 1.95e-7 | `tan(3.4028235e38) = -0.6117980480194092, should be -0.6117979288101196` |  |
| `to_radians` | 3.05e-5 | 1.11e-7 | `to_radians(15709.532) = 274.18304443359375, should be 274.1830749511719` |  |
| `to_degrees` | 9.77e-4 | 1.14e-7 | `to_degrees(150.0) = 8594.3662109375, should be 8594.3671875` |  |
| `atan2` | 2.83e-3 | 1.36e-3 | `atan2(-25.132738, -14.137169) = -2.0860140323638916, should be -2.083185911178589` | F2, F3 |

### `libm-math`

| Function | Absolute | Relative | At | Faults |
|---|---|---|---|---|
| `sqrt` | 0 | 0 | every input |  |
| `abs` | 0 | 0 | every input |  |
| `min` | 0 | 0 | every input |  |
| `max` | 0 | 0 | every input |  |
| `floor` | 0 | 0 | every input |  |
| `ceil` | 0 | 0 | every input |  |
| `pow` | 1.19e-7 | 1.16e-7 | `pow(10.995571, 0.01) = 1.0242645740509033, should be 1.0242646932601929` |  |
| `ln` | 2.38e-7 | 1.06e-7 | `ln(9.424779) = 2.243342399597168, should be 2.243342161178589` |  |
| `log10` | 1.19e-7 | 1.14e-7 | `log10(10.995573) = 1.0412178039550781, should be 1.0412179231643677` |  |
| `sin` | 0 | 0 | every input |  |
| `cos` | 0 | 0 | every input |  |
| `tan` | 1.49e-8 | 1.05e-7 | `tan(3.0) = -0.14254653453826904, should be -0.14254654943943024` |  |
| `to_radians` | 3.05e-5 | 1.11e-7 | `to_radians(15709.532) = 274.18304443359375, should be 274.1830749511719` |  |
| `to_degrees` | 9.77e-4 | 1.14e-7 | `to_degrees(150.0) = 8594.3662109375, should be 8594.3671875` |  |
| `atan2` | 2.38e-7 | 7.61e-8 | `atan2(0.1, -14.137169) = 3.134519100189209, should be 3.134519338607788` |  |

### `fixed-point`

| Function | Absolute | Relative | At | Faults |
|---|---|---|---|---|
| `sqrt` | 1.52e-5 | 7.01e-6 | `sqrt(4.71240234375) = 2.1707916259765625, should be 2.1708068416489756` |  |
| `abs` | 0 | 0 | every input |  |
| `min` | 0 | 0 | every input |  |
| `max` | 0 | 0 | every input |  |
| `floor` | 0 | 0 | every input |  |
| `ceil` | 0 | 0 | every input |  |
| `pow` | 7.63e-6 | 3.33e-1 | `pow(30, -3.14154052734375) = 1.52587890625e-5, should be 2.288567438217689e-5` |  |
| `ln` | 9.77e-5 | 9.40e-6 | `ln(32767.49998474121) = 10.3970947265625, should be 10.397192449028033` |  |
| `log10` | 4.72e-5 | 1.05e-5 | `log10(32767.49998474121) = 4.5153961181640625, should be 4.515443307899031` | F13 |
| `sin` | 8.70e-6 | 4.64e-5 | `sin(32767) = 0.1875152587890625, should be 0.18750655394138943` |  |
| `cos` | 7.69e-6 | 7.92e-6 | `cos(32000.5) = 0.97198486328125, should be 0.9719925582159192` |  |
| `tan` | 2.62e-5 | 2.49e-5 | `tan(32766) = -1.0533294677734375, should be -1.0533556752765227` | F10, F11 |
| `to_radians` | 1.53e-5 | 7.95e-5 | `to_radians(10.995620727539063) = 0.19189453125, should be 0.191909784996091` | F12 |
| `to_degrees` | 1.45e-5 | 1.01e-6 | `to_degrees(0.25) = 14.323959350585938, should be 14.32394487827058` | F12 |
| `atan2` | 3.05e-5 | 1.76e-5 | `atan2(6.283172607421875, -1.0099945068359375) = 1.7301483154296875, should be 1.7301788278998524` | F8 |

### `integer-math`

| Function | Absolute | Relative | At | Faults |
|---|---|---|---|---|
| `sqrt` | 9.99e-4 | 9.99e-5 | `sqrt(99.9) = 9.994, should be 9.99499874937461` |  |
| `abs` | 0 | 0 | every input |  |
| `min` | 0 | 0 | every input |  |
| `max` | 0 | 0 | every input |  |
| `floor` | 0 | 0 | every input |  |
| `ceil` | 0 | 0 | every input | F7 |
| `pow` | 5.00e-4 | 2.00e-1 | `pow(400, -1) = 0.003, should be 0.0025` |  |
| `ln` | 5.11e-4 | 3.70e-5 | `ln(1000000) = 13.815, should be 13.815510557964274` |  |
| `log10` | 4.93e-4 | 3.99e-4 | `log10(17.278) = 1.237, should be 1.237493469668728` |  |
| `sin` | 4.95e-4 | 4.96e-4 | `sin(1.5) = 0.997, should be 0.9974949866040544` |  |
| `cos` | 5.18e-4 | 1.24e-3 | `cos(1073741.824) = -0.42, should be -0.41948185007809313` |  |
| `tan` | 1.34e-3 | 5.26e-3 | `tan(0.25) = 0.254, should be 0.25534192122103627` | F10, F11 |
| `to_radians` | 9.69e-4 | 5.05e-3 | `to_radians(10.999) = 0.191, should be 0.19196876442685631` | F12 |
| `to_degrees` | 9.58e-4 | 1.67e-3 | `to_degrees(0.01) = 0.572, should be 0.5729577951308232` | F12 |
| `atan2` | 1.00e-3 | 1.00e0 | `atan2(0.001, 1) = 0.0, should be 0.0009999996666668668` | F8, F9 |

### `cordic-math`

| Function | Absolute | Relative | At | Faults |
|---|---|---|---|---|
| `sqrt` | 4.77e-7 | 1.02e-7 | `sqrt(21.991152) = 4.689472198486328, should be 4.689472675323486` |  |
| `abs` | 0 | 0 | every input |  |
| `min` | 0 | 0 | every input |  |
| `max` | 0 | 0 | every input |  |
| `floor` | 0 | 0 | every input |  |
| `ceil` | 0 | 0 | every input |  |
| `pow` | 1.19e-7 | 1.19e-7 | `pow(6.283184, 1e-7) = 1.0000001192092896, should be 1.000000238418579` |  |
| `ln` | 1.19e-7 | 1.04e-7 | `ln(3.1415927) = 1.1447298526763916, should be 1.1447299718856812` |  |
| `log10` | 1.49e-8 | 7.60e-8 | `log10(1.5707967) = 0.1961199790239334, should be 0.1961199939250946` |  |
| `sin` | 5.40e-4 | 1.01e-3 | `sin(-1.6e7) = -0.5335540771484375, should be -0.5330138802528381` |  |
| `cos` | 5.23e-4 | 8.36e-4 | `cos(1.6777216e7) = 0.6268463134765625, should be 0.6263229846954346` |  |
| `tan` | 9.75e-4 | 1.55e-3 | `tan(-1.6e7) = -0.6309356689453125, should be -0.6299607157707214` | F10 |
| `to_radians` | 3.05e-5 | 1.11e-7 | `to_radians(15709.532) = 274.18304443359375, should be 274.1830749511719` |  |
| `to_degrees` | 9.77e-4 | 1.14e-7 | `to_degrees(150.0) = 8594.3662109375, should be 8594.3671875` |  |
| `atan2` | 3.05e-5 | 1.11e-5 | `atan2(-2.0, -4.7123876) = -2.7402496337890625, should be -2.7402191162109375` | F8, F9 |

## List of faults for `check.sh`

Backend, function, kind, inputs, largest absolute error, id. `inf` stands for a
NaN or infinite error.

<!-- faults -->
```text
floating-point sqrt large zero 2.77e19 F1
floating-point pow nan limit inf F5
floating-point pow undefined chart,quarter-turn,near-zero,limit inf F4
floating-point sin large chart,limit 9.89e-1 F6
floating-point cos large limit 1.00e0 F6
floating-point atan2 large near-zero,limit 4.84e-1 F2
floating-point atan2 nan zero,near-zero,limit inf F2
floating-point atan2 sign chart,quarter-turn,zero,near-zero,limit 6.28e0 F3
fixed-point log10 undefined chart,quarter-turn,zero,near-zero,limit inf F13
fixed-point tan large quarter-turn 1.90e4 F11
fixed-point tan sign quarter-turn 1.90e4 F10
fixed-point to_radians large chart,quarter-turn,limit 1.17e-3 F12
fixed-point to_degrees large chart,quarter-turn 4.63e-2 F12
fixed-point atan2 large chart,quarter-turn,near-zero,limit 6.16e-2 F8
integer-math ceil large limit 6.48e-1 F7
integer-math tan large quarter-turn 1.92e2 F11
integer-math tan sign quarter-turn 3.95e2 F10
integer-math to_radians large chart,quarter-turn,limit 4.86e0 F12
integer-math to_degrees large chart,quarter-turn 2.38e2 F12
integer-math atan2 large chart,quarter-turn,near-zero,limit 7.24e-2 F8
integer-math atan2 sign zero,near-zero,limit 6.28e0 F9
cordic-math tan sign quarter-turn 8.76e3 F10
cordic-math atan2 large chart,quarter-turn,zero,near-zero,limit 3.14e0 F8
cordic-math atan2 sign zero,near-zero,limit 6.28e0 F9
```
<!-- end of faults -->
