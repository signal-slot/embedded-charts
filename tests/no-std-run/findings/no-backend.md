# Findings: the build without a maths backend

Confirmed on commit 38d8326. "Without a backend" means none of
`floating-point`, `libm-math`, `fixed-point`, `integer-math` or `cordic-math`
(and so neither `std` nor `no_std`). `src/` was not changed; both patches were
tried in a copy of the repository. Neither has been applied or reviewed.

`tests/no-std-run/no-backend/check.sh` itself finds no difference: all 20
scenarios give the same frame on the host and as thumbv6m-none-eabi code on
QEMU mps2-an385 (a Cortex-M3 running Cortex-M0 code).

## (a) `calculate_nice_range` gives another range

State: open. **Do not apply the patch below; use
[library-patches/04](library-patches/04-nice-range-cuts-data.patch)** for this
fault. On finite data of ordinary size the two give the same results without a
backend and with `fixed-point`, `integer-math`, `cordic-math` and
`floating-point`. Where they differ, patch 4 is the better one: see the
comparison in [library-faults.md](library-faults.md#existing-fix). It includes
`libm-math`, where this patch does change some results, unlike what is said
below.

```rust
use embedded_charts::axes::range::calculate_nice_range;
calculate_nice_range(105.0, 190.0, Default::default());
```

| features | result |
|---|---|
| `std`, `floating-point`, `libm-math` | (90.0, 190.0) |
| none, `fixed-point`, `integer-math`, `cordic-math` | (94.5, 194.5) |

So the difference is not limited to the build without a backend: the three
backends without `f32` maths in this function give it too. The results are the
same on the host, where they were measured; no chart calls this function.

Source: `src/axes/range.rs`. The simplified branch is taken whenever neither
`std`, `floating-point` nor `libm-math` is enabled: the magnitude at line 152
(unused) and line 217 (always 1), the lower end at line 179
(`min * far_from_zero_margin`, not rounded) and the tick count at line 256
(rounds to nearest instead of up).

### What `F32Ops` alone does

Replacing all the `cfg` blocks with the crate's `F32Ops` methods (the likely
fix) gives (90.0, 190.0) in every configuration, and leaves `std`,
`floating-point` and `libm-math` bit for bit as before. It is not enough on its
own: the fallback's `powf(10.0, 2.0)` is not exactly 100, so

```rust
calculate_nice_range(1000.0, 1010.0, Default::default());
```

gives (800.00006, 1050.0) without a backend, where `libm-math` gives
(900.0, 1050.0) and the code of today (900.0, 1010.0).

### Proposed patch

`F32Ops`, plus a power of ten found by multiplication in the builds that have
no exact one. Measured over 28056 `(min, max)` pairs (`a * s` to `(a + d) * s`;
`s` in 1e-6, 1e-3, 0.1, 1, 10, 1e3, 1e5, 1e9; `a` in -100..=400; `d` in 1, 3,
7, 20, 85, 300, 1000):

- `std`, `floating-point`, `libm-math`: every result bit for bit as before.
- No backend against `libm-math`, counting ends more than 1e-4 of the range
  apart: 27341 pairs before the patch, 53 after. All 53 have values of 1.15e11
  or more, where powers of ten are no longer exact in `f32`.
- No result cuts off data.
- `axes::range` unit tests pass under all six backend choices, `cargo test`
  passes, and `check.sh` still matches.

The other pairs of builds are not identical either: `floating-point` and
`libm-math` already differ on 308 of these pairs today.

```diff
diff --git a/src/axes/range.rs b/src/axes/range.rs
index e63e1dd..8a5eccf 100644
--- a/src/axes/range.rs
+++ b/src/axes/range.rs
@@ -10,6 +10,9 @@
 #![allow(unused_imports)] // Allow unused micromath imports in test/doctest environments
 
 use crate::data::DataBounds;
+// With `std` the inherent `f32` methods win.
+#[allow(unused_imports)]
+use crate::math::f32ops::F32Ops;
 
 /// Configuration for axis range calculation
 #[derive(Debug, Clone, Copy)]
@@ -68,6 +71,35 @@ impl RangeCalculationConfig {
     }
 }
 
+/// The largest power of ten that is not above `v`.
+#[cfg(any(feature = "std", feature = "floating-point", feature = "libm-math"))]
+fn decade(v: f32) -> f32 {
+    10.0_f32.powf(v.log10().floor())
+}
+
+/// The same, by multiplication: the `log10` and `powf` of this build are not
+/// exact (`powf(10.0, 2.0)` is not 100), which moves a `floor` or `ceil` of a
+/// whole quotient by one.
+#[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
+fn decade(v: f32) -> f32 {
+    if !(v > 0.0 && v.is_finite()) {
+        return 10.0_f32.powf(v.log10().floor());
+    }
+    // Powers of ten up to 1e10 are exact in f32, and so is each step.
+    let mut p = 1.0_f32;
+    if v >= 1.0 {
+        while p * 10.0 <= v {
+            p *= 10.0;
+        }
+        p
+    } else {
+        while 1.0 / p > v {
+            p *= 10.0;
+        }
+        1.0 / p
+    }
+}
+
 /// Calculate a nice axis range for a single dimension
 ///
 /// This function takes a minimum and maximum value and returns a "nice" range
@@ -121,63 +153,8 @@ pub fn calculate_nice_range(min: f32, max: f32, config: RangeCalculationConfig)
             0.0
         } else {
             // Data far from zero - round down to nice value
-            #[cfg(feature = "std")]
-            let magnitude = 10.0_f32.powf((min * config.far_from_zero_margin).log10().floor());
-            #[cfg(all(
-                not(feature = "std"),
-                any(feature = "floating-point", feature = "libm-math")
-            ))]
-            let magnitude = {
-                #[cfg(feature = "floating-point")]
-                {
-                    #[cfg(all(not(feature = "std"), not(test), not(doctest)))]
-                    {
-                        use micromath::F32Ext;
-                        10.0_f32.powf((min * config.far_from_zero_margin).log10().floor())
-                    }
-                    #[cfg(any(feature = "std", test, doctest))]
-                    {
-                        10.0_f32.powf((min * config.far_from_zero_margin).log10().floor())
-                    }
-                }
-                #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
-                {
-                    libm::powf(
-                        10.0_f32,
-                        libm::floorf(libm::log10f(min * config.far_from_zero_margin)),
-                    )
-                }
-            };
-            #[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
-            let _magnitude = 1.0; // Simplified for fixed-point and integer math
-
-            #[cfg(feature = "std")]
-            let result = (min * config.far_from_zero_margin / magnitude).floor() * magnitude;
-            #[cfg(all(
-                not(feature = "std"),
-                any(feature = "floating-point", feature = "libm-math")
-            ))]
-            let result = {
-                #[cfg(feature = "floating-point")]
-                {
-                    #[cfg(all(not(feature = "std"), not(test), not(doctest)))]
-                    {
-                        use micromath::F32Ext;
-                        (min * config.far_from_zero_margin / magnitude).floor() * magnitude
-                    }
-                    #[cfg(any(feature = "std", test, doctest))]
-                    {
-                        (min * config.far_from_zero_margin / magnitude).floor() * magnitude
-                    }
-                }
-                #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
-                {
-                    libm::floorf(min * config.far_from_zero_margin / magnitude) * magnitude
-                }
-            };
-            #[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
-            let result = min * config.far_from_zero_margin; // Simplified for fixed-point and integer math
-            result
+            let magnitude = decade(min * config.far_from_zero_margin);
+            (min * config.far_from_zero_margin / magnitude).floor() * magnitude
         }
     } else {
         // Negative data - add margin
@@ -189,32 +166,7 @@ pub fn calculate_nice_range(min: f32, max: f32, config: RangeCalculationConfig)
     let rough_step = data_range / config.target_tick_count as f32;
 
     // Round step to nice values
-    #[cfg(feature = "std")]
-    let magnitude = 10.0_f32.powf(rough_step.log10().floor());
-    #[cfg(all(
-        not(feature = "std"),
-        any(feature = "floating-point", feature = "libm-math")
-    ))]
-    let magnitude = {
-        #[cfg(feature = "floating-point")]
-        {
-            #[cfg(all(not(feature = "std"), not(test), not(doctest)))]
-            {
-                use micromath::F32Ext;
-                10.0_f32.powf(rough_step.log10().floor())
-            }
-            #[cfg(any(feature = "std", test, doctest))]
-            {
-                10.0_f32.powf(rough_step.log10().floor())
-            }
-        }
-        #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
-        {
-            libm::powf(10.0_f32, libm::floorf(libm::log10f(rough_step)))
-        }
-    };
-    #[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
-    let magnitude = 1.0; // Simplified for fixed-point and integer math
+    let magnitude = decade(rough_step);
 
     let normalized_step = rough_step / magnitude;
     let nice_step = if normalized_step <= 1.0 {
@@ -228,32 +180,7 @@ pub fn calculate_nice_range(min: f32, max: f32, config: RangeCalculationConfig)
     };
 
     // Find the first tick at or beyond max
-    #[cfg(feature = "std")]
     let ticks_from_min = ((max - nice_min) / nice_step).ceil();
-    #[cfg(all(
-        not(feature = "std"),
-        any(feature = "floating-point", feature = "libm-math")
-    ))]
-    let ticks_from_min = {
-        #[cfg(feature = "floating-point")]
-        {
-            #[cfg(all(not(feature = "std"), not(test), not(doctest)))]
-            {
-                use micromath::F32Ext;
-                ((max - nice_min) / nice_step).ceil()
-            }
-            #[cfg(any(feature = "std", test, doctest))]
-            {
-                ((max - nice_min) / nice_step).ceil()
-            }
-        }
-        #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
-        {
-            libm::ceilf((max - nice_min) / nice_step)
-        }
-    };
-    #[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
-    let ticks_from_min = ((max - nice_min) / nice_step + 0.5) as i32 as f32; // Simple ceiling for fixed-point and integer math
     let nice_max = nice_min + (ticks_from_min * nice_step);
 
     (nice_min, nice_max)
```

A test to go with it: both calls above in `tests/no_backend_math.rs`, expecting
(90.0, 190.0) and (900.0, 1050.0).

## (b) Outdated comments on the gauge's maths

State: open, comments only.

Since dbd04a5 the fallback computes real sines and cosines:

```rust
use embedded_charts::math::Math;
Math::sin(core::f32::consts::FRAC_PI_2); // 1.0, the comments say 0
Math::cos(core::f32::consts::PI);        // -1.0, the comments say 1
```

Source: `src/chart/gauge.rs` lines 389-390 (on `segments_drawable`) and
1443-1444 (on `HAS_MATH_BACKEND`).

That a build without a backend draws the exact ring is documented in
`docs/CHANGELOG.md` and stays. Proposed patch, comments only:

```diff
diff --git a/src/chart/gauge.rs b/src/chart/gauge.rs
index 62d2b55..1bc0bf1 100644
--- a/src/chart/gauge.rs
+++ b/src/chart/gauge.rs
@@ -386,8 +386,8 @@ where
     /// [`MAX_SEGMENT_ANGLE`], more than [`MAX_ARC_SEGMENTS`] segments, or a
     /// stroke width times segment length beyond what a thick `Line` can
     /// square in `i32`. A target wider than the span cache's 8192 columns is
-    /// excluded as well, and so is a build without any math backend, whose
-    /// sine and cosine are constants.
+    /// excluded as well, and so is a build without any math backend, which
+    /// always draws the exact ring.
     #[inline(never)]
     fn segments_drawable(&self, center: Point, bounds: Rectangle) -> bool {
         if !HAS_MATH_BACKEND {
@@ -1440,8 +1440,8 @@ const MAX_NEEDLE_MASK_EXTENT: i64 = 32 * BAND_ROWS as i64;
 /// twice that product in `i32` (see [`stroke_width`]).
 const MAX_STROKE_PRODUCT: u64 = 23_170;
 
-/// Whether a math backend is enabled. Without one the sine and cosine of
-/// [`crate::math::Math`] are the constants 0 and 1.
+/// Whether a math backend is enabled. A build without one draws the arcs and
+/// zones as an exact ring (see [`GaugeChart::segments_drawable`]).
 const HAS_MATH_BACKEND: bool = cfg!(any(
     feature = "floating-point",
     feature = "libm-math",
```
