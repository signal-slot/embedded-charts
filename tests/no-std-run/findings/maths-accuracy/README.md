# The five maths backends against exact values

A host program that calls every function of `embedded_charts::math::Math` and
compares the result with `f64` maths. [`../../maths`](../../maths) compares a
processor with the host on the same backend, so it cannot see a result that is
wrong on both. This does. Nothing here ran on a processor or an emulator.

Measured on `9947777`, whose `src/` is that of `0306afe`, x86_64 Linux, micromath 2.2.0, library built without
`std`, `alloc` and `no_std`.

## Result

- One fault reaches a chart: with `floating-point`, the default backend,
  `Math::sqrt(-0.0)` is 2.8e19. A bubble chart draws a point of value -0.0 at the
  largest size instead of the smallest (F1).
- 13 faults in all. No review branch fixes F1 to F7; there are tested patches
  [below](#proposed-patches-for-f1-to-f7). Land F2 to F5 and F7, then F1; leave
  F6 out. F8 to F13 are fixed or documented on review branches.
- No function panicked, with overflow checks on. `libm-math` has no fault.

## Running

```sh
./check.sh                     # all five backends, one line per function
./check.sh --faults            # also the faults, and the largest error without them
./check.sh --examples          # the smallest call of each fault, and its effect
./check.sh --tables            # the error tables and the list of faults below
./check.sh --self-test         # prove that the check can fail
./check.sh --patch atan2-pow-ceil --patch sqrt-zero   # try patches, see below
```

The check fails on a fault that the list below does not have, on a listed one
that shows up for another kind of input or with a larger absolute or relative error, and on a public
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
| F1 | `floating-point` | `sqrt(-0.0)` | 2.8e19 | -0.0 | b:13 | **Yes**, see below | new, patch `sqrt-zero` |
| F2 | `floating-point` | `atan2(0.0, 0.0)`, `atan2(0.0, 1e-23)`, `atan2(1e-23, -1e-22)` | NaN, NaN, 3.1416 | 0, 0, 3.0419 | b:95 | none found: nothing calls `atan2` | open, patch `atan2-pow-ceil`. `1dd47b1` documents only NaN for (0, 0) |
| F3 | `floating-point` | `atan2(-0.0, -1.0)`, `atan2(-1e-10, -1.0)` | +pi | -pi | b:95 | none found, as F2 | documented by `1dd47b1` for a tiny y, patch `atan2-pow-ceil` |
| F4 | `floating-point` | `pow(-4.0, 0.5)` | 2.0 | NaN | b:55 | none found: `pow` gets base 10 or a log tick base of at least 2 | new, patch `atan2-pow-ceil` |
| F5 | `floating-point` | `pow(-1.0, 5e9)` | NaN | 1.0 | b:55 | none found, as F4 | new, patch `atan2-pow-ceil` |
| F6 | `floating-point` | `sin(32000.5)`, `cos(1e6)` | 0.2330, 0.924 | 0.2350, 0.937 | b:70, b:75 | Only where the angle is that large, see below | new, patch `large-angles`, not recommended |
| F7 | `integer-math` | `ceil(-2147483.648)` | -2147483.648 | -2147483 | b:771-778 | none found: nothing calls `ceil` | new, patch `atan2-pow-ceil` |
| F8 | `fixed-point`, `integer-math`, `cordic-math` | `atan2(1.0, 1.0)` (`fixed-point`, `cordic-math`); `atan2(12.0, -23.4)` (`integer-math`) | 0.724; 2.740 | 0.785; 2.668 | b:369-392; b:863-873 | none found, as F2 | fix in review, `1dd47b1` |
| F9 | `integer-math`, `cordic-math` | `atan2(0.0, -1.0)` (`integer-math`); `atan2(-1e-10, -1.0)` (`cordic-math`) | -pi; +pi | +pi; -pi | b:880; b:1177-1180 | none found, as F2 | fix in review, `1dd47b1`; it documents that `cordic-math` does not tell -0.0 from 0.0 |
| F10 | `fixed-point`, `integer-math`, `cordic-math` | `tan(1.571)` | 100 | -4910 | b:303; b:822; b:994 | none found: nothing calls `tan` | fix in review, `1dd47b1` |
| F11 | `fixed-point`, `integer-math` | `tan(1.57)` | 100 | 1256 | b:301-307; b:820-826 | none found, as F10 | kept. The proposed patch is the documentation change in `1dd47b1`; `cordic-math` documents the cut on `main` |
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

| Start angle | Pixels that differ | With `large-angles` |
|---|---|---|
| 1000 | 8 | 8 |
| 32000.5 | 71 | 0 |
| 1e6 | 158 | 0 |
| 1e7 | 731 | 453 |

Its documentation already warns that a slice is inexact from about 10,000
radians, because neighbouring `f32` angles are then 0.001 apart. Pie charts use
angles within one turn.

## Proposed patches for F1 to F7

| Patch | Faults | Recommendation |
|---|---|---|
| [`atan2-pow-ceil.patch`](atan2-pow-ceil.patch) | F2, F3, F4, F5, F7 | **Land.** 0 bytes in the FRDM image. F2 must never land without F3: `atan2(0.0, -0.0)` would be 0 instead of pi. |
| [`sqrt-zero.patch`](sqrt-zero.patch) | F1 | **Land after the change that frees flash in the FRDM image.** 12 bytes, and there are 12 left. |
| [`large-angles.not-recommended.patch`](large-angles.not-recommended.patch) | F6 (`within_a_turn`) | **Leave out.** 216 bytes and a 2.3 % longer gauge draw in every program, and charts use angles within a few turns. |

The first two apply to `0830e0c` alone and in either order. All three together
give the same `src/` as the [combined patch](#combined-patch) below, which was
made against `0306afe` and also applies to `46ac2bb`. No public API change. No
part removes either of the two known picture errors, square-root bubble sizes and
the gauge needle tip.

```sh
./check.sh --patch atan2-pow-ceil                    # F2, F3, F4, F5, F7 gone
./check.sh --patch sqrt-zero                         # F1 gone
./check.sh --patch atan2-pow-ceil --patch sqrt-zero  # only F6 of F1 to F7 left
```

`--patch` applies the files to a scratch copy under `$TMPDIR`, runs the check
there and adds one `PATCHED` line per backend that sorts the listed faults into
gone and present. `large-angles` names the third patch.

**With `atan2-pow-ceil`, when `1dd47b1` (in review) is on the start commit:** the
documentation comment that it adds to `FloatingPointBackend` (NaN for
`atan2(0, 0)`, +pi for a tiny negative y) must go, and
`tests/math_atan2_accuracy.rs` then expects 0 and not NaN at the origin
(`at_the_origin_the_angle_is_as_documented`, for `floating-point`).

### Cost and effect

From a study on `d5d20a2` with rustc 1.100.1; not repeated by `check.sh`. No
board was used. The instruction counts come from an emulator (QEMU 8.2.2
`mps2-an505`, FRDM optimisation settings, 128 x 64 one-bit frame, a pie with 5
slices and a semicircle gauge, both of radius 28) and are not board timings. The
unpatched FRDM image has 28,660 bytes of text and data, 12 under the limit of
28,672.

The pixels are those of `floating-point`; the other backends changed none.
"Ordinary" is 280 frames of pie, donut, gauge, curve, smoothed line and scatter.

| Part | Ordinary pixels changed | Special frames (better / worse / changed) | Flash added | Free under 28,672 | Instructions added, pie / gauge |
|---|---|---|---:|---:|---|
| F1 | 0 | bubble of -0.0: 50,560 / 0 / 50,560 in 40 frames | +12 | 0 | 0 / 0 |
| F2 | 0 | 0 | 0 | 12 | 0 / 0 |
| F3 | 0 | 0 | 0 | 12 | 0 / 0 |
| F4 | 0 | 0 | 0 | 12 | 0 / 0 |
| F5 | 0 | 0 | 0 | 12 | 0 / 0 |
| F6 | 0 | gauge beyond 4096 radians: 0 / 251 / 259 in 3 of 40 frames (1) | +216 | -204 | +672 (+0.1 %) / +57,617 (+2.3 %) |
| F7 | 0 | 0 | 0 | 12 | 0 / 0 |
| all | 0 | F1 and F6 | +228 | -216 | +672 / +57,617 |

1. A small sample. In 3,000 needles per band, F6 is slightly better at large
   angles (needle ends not exact: 335 instead of 354 from 4,096 to 10,000
   radians, 288 instead of 361 up to 32,000) and changes nothing within one turn.

- F2 to F5 and F7 add nothing to that image because it does not call these
  functions. A program that calls `pow` or `atan2` will pay something; that was
  not measured. Only programs that call `Math` directly gain, as no chart
  reaches these inputs.
- The 12 bytes of F1 come from its `backends.rs` half.
- With the stored [`pie-title-size`](../pie-title-size/) change, ported by hand,
  the image is 22,432 bytes and the parts cost the same.

### Commit messages

For `atan2-pow-ceil.patch`:

```text
fix: correct atan2, pow and the integer ceil at the edges of the maths backends

floating-point: atan2 gave NaN or a wrong angle near zero and the wrong
sign for a tiny negative y, and pow took some fractional exponents of a
negative base for whole numbers. integer-math: ceil was wrong for the
lowest values.

Changelog:
- **`floating-point`: `Math::atan2` is right near zero.** It returned NaN for two zeros or tiny values, and pi instead of -pi for a negative zero or a tiny negative y.
- **`floating-point`: `Math::pow` with a negative base** returns NaN for every fractional exponent, and a number for whole exponents above 2^32.
- **`integer-math`: `Math::ceil` is right for the lowest values.**
```

For `sqrt-zero.patch`:

```text
fix: return zero for the square root of zero under floating-point

micromath gives 2.8e19 for -0.0, so a bubble chart with square-root
sizes drew a value of -0.0 at the largest size.

Changelog:
- **`floating-point`: `Math::sqrt(-0.0)` is -0.0 instead of 2.8e19.** A bubble of value -0.0 was drawn at the largest size. `sqrt(0.0)` is 0.0 instead of 8.1e-20.
```

All of F1 to F7 together, tried in a clone of each commit:

| Check | `0306afe` | `46ac2bb` |
|---|---|---|
| `check.sh`, all five backends | passes, F1 to F7 `GONE` | passes, F1 to F7 `GONE` |
| `cargo test --all-features` | 3,545 passed, 0 failed | 3,476 passed, 2 failed (1) |
| `cargo test` | 2,431 passed, 0 failed | 2,366 passed, 0 failed |
| `cargo test`, `floating-point` without `std` (2) | 3,285 passed, 0 failed | 3,208 passed, 2 failed (1) |
| the same with `integer-math` | 3,228 passed, 0 failed | 3,157 passed, 0 failed |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo +1.88.0 check --all-features`, `thumbv6m-none-eabi` release build | pass | pass |

1. `scatter::distance_colour::negative` and `small` in `tests/backend_agreement.rs`.
   They fail on `46ac2bb` without the patch too, with the same numbers.
2. `--no-default-features` with `basic-charts`, `advanced-charts`, `heatmap`,
   `box-plot`, `error-bars`, `interaction`, `animations` and `color-support`.

On `46ac2bb` the patch also needs a change to `tests/math_atan2_accuracy.rs`:
`at_the_origin_the_angle_is_as_documented` expects the documented NaN from
`floating-point`. The runs above had 0.0 there, as for the other backends.

`sin` and `cos` of 20 million `f32` angles of both signs from 4096 up to the
largest are off by at most 0.0011 with `large-angles`; micromath documents 0.002.

### Combined patch

F1 to F7 as one diff, for
[`../patch-order/check.sh`](../patch-order/check.sh), which reads the only
`diff` block of this file. It contains `large-angles`, which is not recommended:
do not land it from here. `patch-order` takes this step for landed only when
`within_a_turn` exists, so it needs a change once the recommended patches are on
`main`.

<details>
<summary>The diff</summary>

```diff
diff --git a/src/math/backends.rs b/src/math/backends.rs
index 84e31b2..1076837 100644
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
@@ -92,7 +106,75 @@ impl MathBackend<f32> for FloatingPointBackend {
 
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
+/// `x` reduced to half a turn either way if it is so large that micromath's own
+/// reduction in `f32` is off by more than its documented 0.002.
+///
+/// `x` is a 24-bit integer times a power of two. That integer times the bits of
+/// 1/(2 pi) from there on gives the turns; whole turns drop out as overflow. So
+/// this is exact to about 2^-32 turns for every `f32`.
+#[cfg(feature = "floating-point")]
+fn within_a_turn(x: f32) -> f32 {
+    /// 32 zero bits, then the first 192 bits of 1/(2 pi).
+    const TURNS_PER_RADIAN: [u32; 7] = [
+        0,
+        0x28be_60db,
+        0x9391_054a,
+        0x7f09_d5f4,
+        0x7d4d_3770,
+        0x36d8_a566,
+        0x4f10_e410,
+    ];
+    if x.is_infinite() {
+        return f32::NAN;
+    }
+    if x.is_nan() || x.abs() <= 4096.0 {
+        return x;
+    }
+    let mantissa = u64::from(x.to_bits() & 0x007f_ffff | 0x0080_0000);
+    // Bits that only give whole turns: 21 above 4096, 136 for the largest f32.
+    let skip = (x.to_bits() >> 23 & 0xff) as usize - 118;
+    let word = |i: usize| u64::from(TURNS_PER_RADIAN[skip / 32 + i]);
+    let shift = skip % 32;
+    let bits = (word(0) << 32 | word(1)) << shift | word(2) << shift >> 32;
+    let turns = (mantissa.wrapping_mul(bits) >> 32) as i32;
+    let angle = turns as f32 * (core::f32::consts::TAU / 4_294_967_296.0);
+    if x < 0.0 {
+        -angle
+    } else {
+        angle
     }
 }
 
@@ -769,12 +851,10 @@ impl MathBackend<i32> for IntegerBackend {
 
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

</details>

## Largest errors

Without the faults, whose errors are in the list at the end. `check.sh --tables`
prints these tables and that list. The largest absolute and the largest relative
error are found separately, each over all calls and with its own input.

- 0 means that every result is the exact one, rounded to the type.
- A relative error exists only where the exact result is not 0. Next to a zero of
  the function it is large even for a good result: `sin(3.1415927)` cannot be
  better than the steps of the type.
- Not in the tables: documented stand-ins, and with `cordic-math` angles above
  16,777,216, for which it documents no meaning.
- `check.sh --faults` also gives the largest share of the allowed error and its
  call (`share`).

### `floating-point`

| Function | Absolute | At | Relative | At | Faults |
|---|---|---|---|---|---|
| `sqrt` | 3.27e16 | `sqrt(1e38) = 1.0032696157781623e19, should be 9.999999980506448e18` | 2.17e3 | `sqrt(1e-45) = 8.131516293641283e-20, should be 3.743392066509216e-23` | F1 |
| `abs` | 0 |  | 0 |  |  |
| `min` | 0 |  | 0 |  |  |
| `max` | 0 |  | 0 |  |  |
| `floor` | 0 |  | 0 |  |  |
| `ceil` | 0 |  | 0 |  |  |
| `pow` | 3.72e35 | `pow(0.3, -72.6) = 9.103821411948343e37, should be 9.141024421763841e37` | 4.69e-2 | `pow(1.01, 1570.7966) = 6425237.0, should be 6137520.0` | F4, F5 |
| `ln` | 6.10e-5 | `ln(4096.0) = 8.317827224731445, should be 8.317766189575195` | 2.93e-3 | `ln(1.01) = 0.009979486465454102, should be 0.009950321167707443` |  |
| `log10` | 3.05e-5 | `log10(1.1754942e-38) = -37.9298095703125, should be -37.929779052734375` | 2.93e-3 | `log10(1.01) = 0.00433403579518199, should be 0.004321369808167219` |  |
| `sin` | 1.56e-3 | `sin(-10000.0) = 0.3040579557418823, should be 0.3056143820285797` | 3.20e1 | `sin(18.849556) = -1.4781953723286279e-6, should be 4.769952255401222e-8` | F6 |
| `cos` | 1.19e-3 | `cos(15709.532) = 0.0030278139747679234, should be 0.0018377122469246387` | 2.58e1 | `cos(23.561945) = -1.4781953723286279e-6, should be 5.962440496887211e-8` | F6 |
| `tan` | 2.00e0 | `tan(1.5707964) = -22877330.0, should be -22877332.0` | 1.95e-7 | `tan(3.4028235e38) = -0.6117980480194092, should be -0.6117979288101196` |  |
| `to_radians` | 6.34e29 | `to_radians(3.4028235e38) = 5.939047009418473e36, should be 5.939047643243774e36` | 1.11e-7 | `to_radians(15709.532) = 274.18304443359375, should be 274.1830749511719` |  |
| `to_degrees` | 4.84e24 | `to_degrees(1e30) = 5.729577710207967e31, should be 5.729578193778295e31` | 1.14e-7 | `to_degrees(150.0) = 8594.3662109375, should be 8594.3671875` |  |
| `atan2` | 2.83e-3 | `atan2(-25.132738, -14.137169) = -2.0860140323638916, should be -2.083185911178589` | 1.00e0 | `atan2(0.001, 1.9e19) = 0.0, should be 5.2631578439664626e-23` | F2, F3 |

### `libm-math`

| Function | Absolute | At | Relative | At | Faults |
|---|---|---|---|---|---|
| `sqrt` | 0 |  | 0 |  |  |
| `abs` | 0 |  | 0 |  |  |
| `min` | 0 |  | 0 |  |  |
| `max` | 0 |  | 0 |  |  |
| `floor` | 0 |  | 0 |  |  |
| `ceil` | 0 |  | 0 |  |  |
| `pow` | 2.03e31 | `pow(1570.7966, 12.0) = 2.256521914343419e38, should be 2.256521711519323e38` | 7.35e-6 | `pow(4096.0, -10.995571) = 1.9056257816353187e-40, should be 1.905639794619962e-40` |  |
| `ln` | 2.38e-7 | `ln(9.424779) = 2.243342399597168, should be 2.243342161178589` | 1.06e-7 | `ln(9.424779) = 2.243342399597168, should be 2.243342161178589` |  |
| `log10` | 1.19e-7 | `log10(10.995573) = 1.0412178039550781, should be 1.0412179231643677` | 1.14e-7 | `log10(10.995573) = 1.0412178039550781, should be 1.0412179231643677` |  |
| `sin` | 0 |  | 0 |  |  |
| `cos` | 0 |  | 0 |  |  |
| `tan` | 2.38e-7 | `tan(5.0) = -3.3805148601531982, should be -3.3805150985717773` | 1.05e-7 | `tan(3.0) = -0.14254653453826904, should be -0.14254654943943024` |  |
| `to_radians` | 6.34e29 | `to_radians(3.4028235e38) = 5.939047009418473e36, should be 5.939047643243774e36` | 1.11e-7 | `to_radians(15709.532) = 274.18304443359375, should be 274.1830749511719` |  |
| `to_degrees` | 4.84e24 | `to_degrees(1e30) = 5.729577710207967e31, should be 5.729578193778295e31` | 1.14e-7 | `to_degrees(150.0) = 8594.3662109375, should be 8594.3671875` |  |
| `atan2` | 2.38e-7 | `atan2(0.1, -14.137169) = 3.134519100189209, should be 3.134519338607788` | 1.19e-7 | `atan2(12.566368, 100.0) = 0.12500841915607452, should be 0.12500840425491333` |  |

| Function | Absolute | At | Relative | At | Faults |
|---|---|---|---|---|---|
| `sqrt` | 1.52e-5 | `sqrt(4.71240234375) = 2.1707916259765625, should be 2.1708068416489756` | 9.13e-4 | `sqrt(0.0000457763671875) = 0.0067596435546875, should be 0.0067658234670659265` |  |
| `abs` | 0 |  | 0 |  |  |
| `min` | 0 |  | 0 |  |  |
| `max` | 0 |  | 0 |  |  |
| `floor` | 0 |  | 0 |  |  |
| `ceil` | 0 |  | 0 |  |  |
| `pow` | 2.07e-1 | `pow(1.0099945068359375, 1013.25) = 23781.260147094727, should be 23781.467548465112` | 1.00e0 | `pow(0.001007080078125, 2) = 0.0, should be 1.014210283756256e-6` |  |
| `ln` | 9.77e-5 | `ln(32767.49998474121) = 10.3970947265625, should be 10.397192449028033` | 2.68e-3 | `ln(1.0099945068359375) = 0.009918212890625, should be 0.009944892062078381` |  |
| `log10` | 4.72e-5 | `log10(32767.49998474121) = 4.5153961181640625, should be 4.515443307899031` | 3.71e-3 | `log10(1.0099945068359375) = 0.004302978515625, should be 0.004319011745684092` | F13 |
| `sin` | 8.70e-6 | `sin(32767) = 0.1875152587890625, should be 0.18750655394138943` | 1.00e0 | `sin(3.1415863037109375) = 0.0, should be 6.34987885569579e-6` |  |
| `cos` | 7.69e-6 | `cos(32000.5) = 0.97198486328125, should be 0.9719925582159192` | 1.00e0 | `cos(1.57080078125) = 0.0, should be -4.454455103366037e-6` |  |
| `tan` | 5.77e-4 | `tan(1013.25) = -11.549972534179688, should be -11.549395103776412` | 1.00e0 | `tan(3.1415863037109375) = 0.0, should be -6.349878855823807e-6` | F10, F11 |
| `to_radians` | 1.53e-5 | `to_radians(10.995620727539063) = 0.19189453125, should be 0.191909784996091` | 1.00e0 | `to_radians(0.0000152587890625) = 0.0, should be 2.663161090079238e-7` | F12 |
| `to_degrees` | 1.45e-5 | `to_degrees(0.25) = 14.323959350585938, should be 14.32394487827058` | 5.16e-3 | `to_degrees(0.0000152587890625) = 0.0008697509765625, should be 0.0008742642137616321` | F12 |
| `atan2` | 3.05e-5 | `atan2(6.283172607421875, -1.0099945068359375) = 1.7301483154296875, should be 1.7301788278998524` | 1.00e0 | `atan2(0.001007080078125, 72.60000610351563) = 0.0, should be 1.387162525337085e-5` | F8 |

### `integer-math`

| Function | Absolute | At | Relative | At | Faults |
|---|---|---|---|---|---|
| `sqrt` | 9.99e-4 | `sqrt(99.9) = 9.994, should be 9.99499874937461` | 1.97e-2 | `sqrt(0.001) = 0.031, should be 0.03162277660168379` |  |
| `abs` | 0 |  | 0 |  |  |
| `min` | 0 |  | 0 |  |  |
| `max` | 0 |  | 0 |  |  |
| `floor` | 0 |  | 0 |  |  |
| `ceil` | 0 |  | 0 |  | F7 |
| `pow` | 2.32e-1 | `pow(2.5, 15.706) = 1778466.625, should be 1778466.8569739542` | 1.00e0 | `pow(0.001, 1.5) = 0.0, should be 3.1622776601683795e-5` |  |
| `ln` | 5.11e-4 | `ln(1000000) = 13.815, should be 13.815510557964274` | 5.01e-3 | `ln(0.99) = -0.01, should be -0.01005033585350145` |  |
| `log10` | 4.93e-4 | `log10(17.278) = 1.237, should be 1.237493469668728` | 8.36e-2 | `log10(0.99) = -0.004, should be -0.004364805402450088` |  |
| `sin` | 4.95e-4 | `sin(1.5) = 0.997, should be 0.9974949866040544` | 1.00e0 | `sin(3.142) = 0.0, should be -0.00040734639894142617` |  |
| `cos` | 5.18e-4 | `cos(1073741.824) = -0.42, should be -0.41948185007809313` | 1.00e0 | `cos(1.571) = 0.0, should be -0.00020367320369517786` |  |
| `tan` | 5.94e-2 | `tan(1.5) = 14.042, should be 14.101419947171719` | 1.00e0 | `tan(3.142) = 0.0, should be 0.00040734643273714614` | F10, F11 |
| `to_radians` | 9.69e-4 | `to_radians(10.999) = 0.191, should be 0.19196876442685631` | 1.00e0 | `to_radians(0.001) = 0.0, should be 1.7453292519943296e-5` | F12 |
| `to_degrees` | 9.58e-4 | `to_degrees(0.01) = 0.572, should be 0.5729577951308232` | 5.16e-3 | `to_degrees(0.001) = 0.057, should be 0.057295779513082325` | F12 |
| `atan2` | 1.00e-3 | `atan2(0.001, 1) = 0.0, should be 0.0009999996666668668` | 1.00e0 | `atan2(0.001, 1) = 0.0, should be 0.0009999996666668668` | F8, F9 |

### `cordic-math`

| Function | Absolute | At | Relative | At | Faults |
|---|---|---|---|---|---|
| `sqrt` | 3.81e-6 | `sqrt(1570.7963) = 39.633270263671875, should be 39.63327407836914` | 2.05e-5 | `sqrt(1e-45) = 3.743315389229229e-23, should be 3.743392066509216e-23` |  |
| `abs` | 0 |  | 0 |  |  |
| `min` | 0 |  | 0 |  |  |
| `max` | 0 |  | 0 |  |  |
| `floor` | 0 |  | 0 |  |  |
| `ceil` | 0 |  | 0 |  |  |
| `pow` | 4.66e32 | `pow(1.1754944e-38, -1.01) = 2.0374073925614414e38, should be 2.0374027276072325e38` | 3.39e-5 | `pow(0.99, 4096.0) = 1.323698049984667e-18, should be 1.323653175436436e-18` |  |
| `ln` | 1.19e-7 | `ln(3.1415927) = 1.1447298526763916, should be 1.1447299718856812` | 4.68e-7 | `ln(1.01) = 0.00995031651109457, should be 0.009950321167707443` |  |
| `log10` | 1.49e-8 | `log10(1.5707967) = 0.1961199790239334, should be 0.1961199939250946` | 5.39e-7 | `log10(1.01) = 0.004321367479860783, should be 0.004321369808167219` |  |
| `sin` | 5.40e-4 | `sin(-1.6e7) = -0.5335540771484375, should be -0.5330138802528381` | 2.18e40 | `sin(1e-45) = 3.0517578125e-5, should be 1.401298464324817e-45` |  |
| `cos` | 5.23e-4 | `cos(1.6777216e7) = 0.6268463134765625, should be 0.6263229846954346` | 5.12e3 | `cos(4.712389) = 6.103515625e-5, should be 1.1924880638503055e-8` |  |
| `tan` | 2.04e1 | `tan(15709.535) = -936.1856689453125, should be -915.7721557617188` | 2.18e40 | `tan(1e-45) = 3.0517578125e-5, should be 1.401298464324817e-45` | F10 |
| `to_radians` | 6.34e29 | `to_radians(3.4028235e38) = 5.939047009418473e36, should be 5.939047643243774e36` | 1.11e-7 | `to_radians(15709.532) = 274.18304443359375, should be 274.1830749511719` |  |
| `to_degrees` | 4.84e24 | `to_degrees(1e30) = 5.729577710207967e31, should be 5.729578193778295e31` | 1.14e-7 | `to_degrees(150.0) = 8594.3662109375, should be 8594.3671875` |  |
| `atan2` | 3.05e-5 | `atan2(-2.0, -4.7123876) = -2.7402496337890625, should be -2.7402191162109375` | 1.00e0 | `atan2(0.001, 72.6) = 0.0, should be 1.3774105354968924e-5` | F8, F9 |

## List of faults for `check.sh`

Backend, function, kind, inputs, largest absolute error, largest relative error,
id. `inf` stands for a NaN or infinite error, `-` for no relative error because
the exact result is always 0. The check compares both errors.

The `tan large` row of `integer-math` allows for more than is found now (1.80e4
and 9.94e-1). With F10 fixed, as on `46ac2bb`, its calls have the right sign but
are still cut to 100, so they become `large` (F11), with 5.43e4 and 9.98e-1.

<!-- faults -->
```text
floating-point sqrt large zero 2.77e19 - F1
floating-point pow nan limit inf inf F5
floating-point pow undefined chart,quarter-turn,near-zero,limit inf inf F4
floating-point sin large chart,limit 9.89e-1 1.00e0 F6
floating-point cos large limit 1.00e0 1.00e0 F6
floating-point atan2 large near-zero,limit 4.84e-1 1.00e0 F2
floating-point atan2 nan zero,near-zero,limit inf inf F2
floating-point atan2 sign chart,quarter-turn,zero,near-zero,limit 6.28e0 2.18e0 F3
fixed-point log10 undefined chart,quarter-turn,zero,near-zero,limit inf inf F13
fixed-point tan large quarter-turn 3.27e4 9.97e-1 F11
fixed-point tan sign quarter-turn 3.29e4 1.01e0 F10
fixed-point to_radians large chart,quarter-turn,limit 1.17e-3 5.73e-5 F12
fixed-point to_degrees large chart,quarter-turn 4.63e-2 2.02e-6 F12
fixed-point atan2 large chart,quarter-turn,near-zero,limit 6.16e-2 7.84e-2 F8
integer-math ceil large limit 6.48e-1 3.02e-7 F7
integer-math tan large quarter-turn 5.43e4 9.98e-1 F11
integer-math tan sign quarter-turn 5.45e4 1.34e0 F10
integer-math to_radians large chart,quarter-turn,limit 4.86e0 1.30e-4 F12
integer-math to_degrees large chart,quarter-turn 2.38e2 2.75e-4 F12
integer-math atan2 large chart,quarter-turn,near-zero,limit 7.24e-2 1.00e0 F8
integer-math atan2 sign zero,near-zero,limit 6.28e0 2.00e0 F9
cordic-math tan sign quarter-turn 2.80e7 1.01e0 F10
cordic-math atan2 large chart,quarter-turn,zero,near-zero,limit 3.14e0 1.00e0 F8
cordic-math atan2 sign zero,near-zero,limit 6.28e0 2.00e0 F9
```
<!-- end of faults -->
