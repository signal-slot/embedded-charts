# Sign of zero differs between host and small processors

Both differences are still present on d821e47. The values compare equal, so
only bits and printed text differ.

- Host: x86_64 Linux, rustc 1.100.1, the library built with
  `default-features = false` plus one backend.
- Target: thumbv6m-none-eabi on QEMU 8.2.2 `mps2-an385` (a Cortex-M3 running
  Cortex-M0 code). This is an emulator result, not an on-board one.
- Backends run: `floating-point` and `libm-math`, each in release
  (`opt-level = "s"`, LTO) and in debug, with the same values. `fixed-point`,
  `cordic-math`, `integer-math` and riscv32imac were not run here.

Each example in [`zero-sign/`](zero-sign/) has its run recipe in its top comment.

## A5: `RingBuffer::bounds()`

- Source: `src/data/ring_buffer.rs:190-193`, `DataBounds::include` uses
  `f32::min` and `f32::max`, which leave the sign of a zero result unspecified.
- Backends: both run (no backend code is involved).
- Smallest call, on `PointRingBuffer<2>`: `push_point((0.0, 0.0))`,
  `push_point((-0.0, -0.0))`, `bounds()`; then the same in the opposite order.
- Example: [`zero-sign/ring_buffer_bounds_zero.rs`](zero-sign/ring_buffer_bounds_zero.rs)

Before (x and y are the same, both backends):

| pushed | host | thumbv6m |
|---|---|---|
| 0.0 then -0.0 | min=-0.0 max=-0.0 | min=-0.0 max=0.0 |
| -0.0 then 0.0 | min=0.0 max=0.0 | min=-0.0 max=0.0 |

After patch A5 (both backends):

| pushed | host | thumbv6m |
|---|---|---|
| 0.0 then -0.0 | min=-0.0 max=0.0 | min=-0.0 max=0.0 |
| -0.0 then 0.0 | min=-0.0 max=0.0 | min=-0.0 max=0.0 |

Visible effect: a caller that formats the bounds sees the sign. `{}` prints
`-0` for -0.0 and `{:.1}` prints `-0.0`; `examples/basic/ring_buffer_demo.rs`
labels the bounds with `{:.1}`. The host shows `X: -0.0 - -0.0` or
`X: 0.0 - 0.0` depending on push order, the target `X: -0.0 - 0.0` for both.

The patch makes -0.0 order below +0.0, which is what the target already did in
these calls, so the result no longer depends on push order. A NaN is still
ignored. The bounds-changed event compares with `==`, so a change of sign alone
still raises none.

```diff
diff --git a/src/data/ring_buffer.rs b/src/data/ring_buffer.rs
index 1865516..83a743b 100644
--- a/src/data/ring_buffer.rs
+++ b/src/data/ring_buffer.rs
@@ -97,6 +97,7 @@
 
 use crate::data::{DataPoint, Point2D};
 use crate::error::{ChartError, ChartResult, DataError};
+use crate::math::{max_f32, min_f32};
 use heapless::Vec as HeaplessVec;
 
 /// Configuration for ring buffer behavior
@@ -187,10 +188,10 @@ impl DataBounds {
 
     /// Extend the bounds to `point`; a NaN coordinate is ignored
     fn include(&mut self, point: &Point2D) {
-        self.min_x = self.min_x.min(point.x);
-        self.max_x = self.max_x.max(point.x);
-        self.min_y = self.min_y.min(point.y);
-        self.max_y = self.max_y.max(point.y);
+        self.min_x = min_f32(self.min_x, point.x);
+        self.max_x = max_f32(self.max_x, point.x);
+        self.min_y = min_f32(self.min_y, point.y);
+        self.max_y = max_f32(self.max_y, point.y);
     }
 
     /// Whether `point` lies on one of the four bounds
diff --git a/src/math/mod.rs b/src/math/mod.rs
index 77703b9..0dd8fa8 100644
--- a/src/math/mod.rs
+++ b/src/math/mod.rs
@@ -237,6 +237,27 @@ impl Math {
     }
 }
 
+/// The smaller of two numbers, with `-0.0` below `+0.0`; a NaN is ignored.
+///
+/// `f32::min` leaves the sign of a zero result unspecified, and it differs
+/// between x86_64 and soft-float targets.
+pub(crate) fn min_f32(a: f32, b: f32) -> f32 {
+    if b < a || a.is_nan() || (a == b && b.is_sign_negative()) {
+        b
+    } else {
+        a
+    }
+}
+
+/// The larger of two numbers, with `+0.0` above `-0.0`; a NaN is ignored.
+pub(crate) fn max_f32(a: f32, b: f32) -> f32 {
+    if b > a || a.is_nan() || (a == b && b.is_sign_positive()) {
+        b
+    } else {
+        a
+    }
+}
+
 /// Exact floor of an `f32`, independent of the active math backend.
 ///
 /// Gives the same result as `micromath`'s and `libm`'s `floor` for every
```

## A6: `FloatBounds::nice_bounds()`

- Source: `src/data/bounds.rs:233-234`, `.min(min)` and `.max(max)` in
  `nice_axis`.
- Backend: `floating-point`. `libm-math` shows no difference.
- Smallest call: `DataBounds::new(-0.0, 10.0, -10.0, -0.0)?.nice_bounds()`.
- Example: [`zero-sign/nice_bounds_zero.rs`](zero-sign/nice_bounds_zero.rs)

Why only some backends: `k.round()` is micromath's under `floating-point`
(`src/math/f32ops.rs:30`), which turns -0.0 into +0.0, so the last step is
`(+0.0).max(-0.0)`, with an unspecified sign. libm's `roundf` keeps -0.0, so
both arguments are -0.0.

`max_y` (the other fields agree: min_x=-0.0 max_x=10.0 min_y=-10.0):

| backend | host before | thumbv6m before | host after | thumbv6m after |
|---|---|---|---|---|
| floating-point | -0.0 | 0.0 | 0.0 | 0.0 |
| libm-math | -0.0 | -0.0 | -0.0 | -0.0 |

Visible effect: a caller's own `{}` or `{:.1}` label shows `-0` or `-0.0` on
the host and `0` or `0.0` on the target. The crate's `AxisValue::format` for
`f32` and `LinearScale::format_value` print `0` for both signs (run in the
example). From reading the source, not run: `CustomScale::format_value`
(`src/axes/scale.rs:408`, `{value:.2}`) would print `-0.00` if handed -0.0.

The patch uses the two helpers that patch A5 adds, so apply A5 first. It makes
host and target agree per backend. It does not remove -0.0 altogether:
`libm-math` still returns it on both, and `min_x=-0.0` stays. If labels must
never show `-0`, `nice_axis` would also have to turn a zero end into +0.0.

```diff
diff --git a/src/data/bounds.rs b/src/data/bounds.rs
index ab06a20..ffd1bf8 100644
--- a/src/data/bounds.rs
+++ b/src/data/bounds.rs
@@ -2,6 +2,7 @@
 
 use crate::data::point::DataPoint;
 use crate::error::{DataError, DataResult};
+use crate::math::{max_f32, min_f32};
 // Without `std` the trait provides `floor`, `ceil` and `round`; with `std` the
 // inherent `f32` methods are already available.
 #[cfg(not(feature = "std"))]
@@ -230,8 +231,14 @@ fn nice_axis(min: f32, max: f32) -> (f32, f32) {
     let k_min = in_steps(min);
     let k_max = in_steps(max);
     // `min`/`max` keep the data inside after snapping and product rounding.
-    let lo = from_steps(on_step(k_min).unwrap_or_else(|| k_min.floor())).min(min);
-    let hi = from_steps(on_step(k_max).unwrap_or_else(|| k_max.ceil())).max(max);
+    let lo = min_f32(
+        from_steps(on_step(k_min).unwrap_or_else(|| k_min.floor())),
+        min,
+    );
+    let hi = max_f32(
+        from_steps(on_step(k_max).unwrap_or_else(|| k_max.ceil())),
+        max,
+    );
     if lo.is_finite() && hi.is_finite() {
         (lo, hi)
     } else {
```

## Checks with both patches

In a scratch clone of d821e47 with A5 and A6 applied, all passed:

- `cargo test`: 2283 passed, 0 failed, 97 ignored
- `cargo test --all-features`: 3314 passed, 0 failed, 130 ignored
- `cargo test --no-default-features --features libm-math --test ring_buffer_bounds --test nice_bounds`: 24 passed
- `cargo fmt --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo +1.88.0 check --all-features`
- `cargo build --target thumbv6m-none-eabi --no-default-features --features no_std,basic-charts`

Landing the patches changes what users can see, so it needs a changelog line.
