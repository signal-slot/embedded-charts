# Two library faults, handed over

Both were found while proving the library on small targets. Both behave the same
on host and target, because they depend on the maths backend and not on the
processor. Confirmed on `main` at `d62af9c` with a host program (no emulator or
board was used). `src/**` is not edited here: results in review hold it.

| Fault | Function | Backends | Existing fix |
|---|---|---|---|
| 1. Never returns for a zero grid spacing | `ChartRenderer::draw_grid` | all five | committed on unmerged branches |
| 2. Axis limit below the data | `calculate_nice_range` | `fixed-point`, `integer-math`, `cordic-math` | patch [library-patches/04](library-patches/04-nice-range-cuts-data.patch), not in `src/` |

Both faults still show on `d6257b8`: with the examples below, the three tests of
fault 1 fail on all five backends, and the two of fault 2 fail on the three
backends named.

The failing examples are in [library-faults/](library-faults/). Each says at the
top how to run it. No normal build compiles them.

## 1. `draw_grid` never returns for a zero spacing

**Smallest call**

```rust
ChartRenderer::draw_grid(
    Rectangle::new(Point::zero(), Size::new(20, 20)),
    Size::new(0, 5), // or (5, 0), or (0, 0)
    &LineStyle::solid(Rgb565::WHITE),
    &mut display,
)
```

**Expected:** it returns. **Actual:** it draws the same line forever. A release
host program was stopped by `timeout 10` (exit code 124) for spacings `0x5`,
`5x0` and `0x0` on each of the five backends; `5x5` returned `Ok(())`. On a
processor without a watchdog this is a hang.

**Source:** `src/render/base.rs:183-198`. `x += grid_spacing.width as i32` (line
188) and `y += grid_spacing.height as i32` (line 197) add 0, so the loop
condition stays true. The same lines can also overflow `i32` for areas or
spacings near its limits (from reading only, not run).

**Effect on a chart:** none of the library's own charts. Nothing in `src/` calls
`ChartRenderer::draw_grid`; charts draw their grids through the axes and
`GridSystem`. It affects a program that calls this public function itself, for
example with a spacing computed as `area.size.width / columns` with more columns
than pixels.

**Existing fix:** the commits "fix: draw_grid ends for a zero spacing and extreme
areas" and "fix: keep draw_grid inside its area", in review and not on `main`.
Their ids change when the branch is made again, so look for the subjects. On a
branch that has both, the three tests of the example pass in debug and release
(default features). **Prefer that fix.** When tried on `d62af9c`, the two commits
did not apply on their own: they build on earlier commits of their branch.

**Proposed patch**, only if a fix is wanted on `main` before that work lands. As
in the first of those commits, a spacing of 0 draws no lines in that direction. It does not clip,
so a huge area with a small spacing is still very slow; the existing fix handles
that too. No API change.

```diff
diff --git a/src/render/base.rs b/src/render/base.rs
index 9e0b4ee..64d2954 100644
--- a/src/render/base.rs
+++ b/src/render/base.rs
@@ -179,22 +179,25 @@ impl ChartRenderer {
         C: PixelColor,
         D: DrawTarget<Color = C>,
     {
-        // Draw vertical lines
-        let mut x = area.top_left.x;
-        while x <= area.top_left.x + area.size.width as i32 {
-            let start = Point::new(x, area.top_left.y);
-            let end = Point::new(x, area.top_left.y + area.size.height as i32);
+        // Draw vertical lines. A spacing of 0 draws none, and a position
+        // past the end of `i32` ends the loop.
+        let right = area.top_left.x + area.size.width as i32;
+        let mut x = (grid_spacing.width > 0).then_some(area.top_left.x);
+        while let Some(line_x) = x.filter(|&line_x| line_x <= right) {
+            let start = Point::new(line_x, area.top_left.y);
+            let end = Point::new(line_x, area.top_left.y + area.size.height as i32);
             Self::draw_line(start, end, style, target)?;
-            x += grid_spacing.width as i32;
+            x = line_x.checked_add_unsigned(grid_spacing.width);
         }
 
         // Draw horizontal lines
-        let mut y = area.top_left.y;
-        while y <= area.top_left.y + area.size.height as i32 {
-            let start = Point::new(area.top_left.x, y);
-            let end = Point::new(area.top_left.x + area.size.width as i32, y);
+        let bottom = area.top_left.y + area.size.height as i32;
+        let mut y = (grid_spacing.height > 0).then_some(area.top_left.y);
+        while let Some(line_y) = y.filter(|&line_y| line_y <= bottom) {
+            let start = Point::new(area.top_left.x, line_y);
+            let end = Point::new(area.top_left.x + area.size.width as i32, line_y);
             Self::draw_line(start, end, style, target)?;
-            y += grid_spacing.height as i32;
+            y = line_y.checked_add_unsigned(grid_spacing.height);
         }
 
         Ok(())
```

## 2. `calculate_nice_range` ends below the largest value

**Smallest call**

```rust
calculate_nice_range(-5.0, 5.0, RangeCalculationConfig::default())
```

| Backend | Result |
|---|---|
| `floating-point`, `libm-math` (and `std`) | `(-5.5, 9.5)` |
| `fixed-point`, `integer-math`, `cordic-math` | `(-5.5, 4.5)` |

**Expected:** a range that contains -5..5. **Actual** (second row): 5 is above
the upper limit.

**Source:** `src/axes/range.rs`, in the branches for builds without a float
backend. Line 256 (the line that does the damage here) rounds the tick count to
the nearest integer, `(.. + 0.5) as i32`, instead of up. Line 217 takes the
decade of the step to be 1.0, and line 152 does the same for the lower limit;
line 179 does not round that limit. A build with no backend takes the same
branches.

The crate's unit tests in `range.rs` pass with `fixed-point` all the same: none
of their inputs meets the fault. Under `cfg(test)` their `floating-point` path
also uses `std` maths, so they say nothing about micromath; the sweep below
builds the library normally.

### Sweep

2,470 data ranges, each with the five configurations of
`RangeCalculationConfig` (default and the `tight`, `loose`, `time_series` and
`percentage` presets), 12,350 calls per build. Magnitudes run from 1e-4 to
about 1e9. A limit counts as cutting the data if it is inside it by more than
1e-5 of the larger of the width and `|max|`.

`floating-point` (micromath, without `std`), `libm-math` and `std`: **no failure
of any kind.**

`fixed-point`, `integer-math` and `cordic-math`: identical results to each other.

| Kind of data | Calls | Upper limit below the data | Of which the range is empty (`lo >= hi`) |
|---|---|---|---|
| `0..a` | 650 | 192 | 175 |
| positive, `min <= 0.3 max` | 1,950 | 656 | 532 |
| positive, `min > 0.3 max` | 2,600 | 1,058 | 801 |
| all negative | 1,950 | 715 | 586 |
| `-a..a` | 650 | 225 | 165 |
| `-a..b`, `a != b` | 2,600 | 930 | 629 |
| `-a..0` | 650 | 231 | 175 |
| equal values, positive | 650 | 0 | 0 |
| equal values, negative | 650 | 0 | 0 |

The lower limit never cut the data, and no result was non-finite. So every kind
of range with two different values is affected; equal values (handled by an early
return) are not. By configuration: default 801 of 2,470 bad, `tight` 885,
`loose` 781, `time_series` 853, `percentage` 687.

Examples with the default configuration: `(3, 5)` gives `(2.7, 4.7)`, `(-5, 2.7)`
gives `(-5.5, 2.5)`, `(8, 41)` gives `(0, 40)`, `(0, 0.0001)` gives `(0, 0)`.
The empty results come from small ranges, where the tick count rounds to 0.

### Effect on a chart

Yes, it draws outside the plot area. A `LineChart` in a 64 x 64 viewport with
margins of 10 (left 30) has its plot area on rows 10..=53. With a y axis built
from the returned range:

| Data | Float backends | `fixed-point`, `integer-math`, `cordic-math` |
|---|---|---|
| -5..5 | top of the line on row 10 | range -5.5..4.5, line reaches row 8 |
| 8..41 | row 10 | range 0..40, line reaches row 9 |
| 0.008..0.09 | row 10 | range 0..0, axis `build()` returns `InvalidConfiguration` |

The line chart maps a value with `(y - min) / (max - min)`
(`src/chart/line.rs:559-583`) and does not clip to the plot area, so a value
above the axis lands above it, over the margin or a title. How far depends on how
much the limit cuts: in a larger viewport it is proportionally more pixels. Only
the line chart was tried. No chart calls `calculate_nice_range` itself; a program
is affected when it passes the result to an axis.

### Existing fix

**Use [library-patches/04](library-patches/04-nice-range-cuts-data.patch).** It has
the `src/` change shown below and its tests, and applies on `d6257b8`. A rival
patch is in [no-backend.md](no-backend.md#proposed-patch). The two were compared
on `d6257b8` on the host, on 42,496 `(min, max)` pairs with each of the five
configurations (212,480 calls per build):

| Build | Results that differ between the two |
|---|---|
| none, `fixed-point`, `integer-math`, `cordic-math` | none for ordinary data; 35 calls with an end of 1e-38, where the rival returns NaN and patch 4 does not |
| `floating-point` | none |
| `libm-math` | 8,727 calls with values of 1.6e11 or more, at most 1.7e-6 of the range; patch 4 leaves every result as without a patch, the rival does not |

The rest of this section is as written on `d62af9c`. No commit: the function is identical on every ref under
`refs/connected/origin/`. Plan #590 has the fix as patches in its results:

- `nice-range-trial` (agent `01a2a660-26fa-7656-be47-bb52206ca023`): the patch
  below, with its test `tests/axes_nice_range.rs`.
- `axes-merge-trial` (agent `01a2a680-38cf-7071-9139-429f9cc1bfbd`): puts the
  axis patches in one series on top of plan #500's axes branch.
- `nice-limit-ticks` (a study of limits that end on a tick, a behaviour change
  for float backends too) and `axis-invalid-limits` (running when this was
  written) build on the first.

### Proposed patch

The source part of `nice-range-trial`'s patch, unchanged, so that there is one
fix and not two. No public API change (`nice_multiple` is `pub(crate)`). With it
the sweep above has no failure on any build, the line stays on rows 10..=53, and
the float backends give the same chart rows and limits as before. Take
that result's test file and changelog line with it.

```diff
diff --git a/src/axes/range.rs b/src/axes/range.rs
index e63e1dd..4f9e91f 100644
--- a/src/axes/range.rs
+++ b/src/axes/range.rs
@@ -9,7 +9,10 @@
 
 #![allow(unused_imports)] // Allow unused micromath imports in test/doctest environments
 
+use crate::axes::traits::nice_multiple;
 use crate::data::DataBounds;
+#[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
+use crate::math::floor_f32;
 
 /// Configuration for axis range calculation
 #[derive(Debug, Clone, Copy)]
@@ -149,7 +152,7 @@ pub fn calculate_nice_range(min: f32, max: f32, config: RangeCalculationConfig)
                 }
             };
             #[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
-            let _magnitude = 1.0; // Simplified for fixed-point and integer math
+            let magnitude = decade_scale(min * config.far_from_zero_margin);
 
             #[cfg(feature = "std")]
             let result = (min * config.far_from_zero_margin / magnitude).floor() * magnitude;
@@ -176,7 +179,7 @@ pub fn calculate_nice_range(min: f32, max: f32, config: RangeCalculationConfig)
                 }
             };
             #[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
-            let result = min * config.far_from_zero_margin; // Simplified for fixed-point and integer math
+            let result = floor_f32(min * config.far_from_zero_margin / magnitude) * magnitude;
             result
         }
     } else {
@@ -214,18 +217,10 @@ pub fn calculate_nice_range(min: f32, max: f32, config: RangeCalculationConfig)
         }
     };
     #[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
-    let magnitude = 1.0; // Simplified for fixed-point and integer math
+    let magnitude = decade_scale(rough_step);
 
     let normalized_step = rough_step / magnitude;
-    let nice_step = if normalized_step <= 1.0 {
-        magnitude
-    } else if normalized_step <= 2.0 {
-        2.0 * magnitude
-    } else if normalized_step <= 5.0 {
-        5.0 * magnitude
-    } else {
-        10.0 * magnitude
-    };
+    let nice_step = nice_multiple(normalized_step) * magnitude;
 
     // Find the first tick at or beyond max
     #[cfg(feature = "std")]
@@ -253,12 +248,43 @@ pub fn calculate_nice_range(min: f32, max: f32, config: RangeCalculationConfig)
         }
     };
     #[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
-    let ticks_from_min = ((max - nice_min) / nice_step + 0.5) as i32 as f32; // Simple ceiling for fixed-point and integer math
+    let ticks_from_min = -floor_f32(-((max - nice_min) / nice_step)); // Ceiling
     let nice_max = nice_min + (ticks_from_min * nice_step);
 
     (nice_min, nice_max)
 }
 
+/// `10^floor(log10(value))` in plain `f32`, for builds without a float backend.
+///
+/// The backends' `Number` cannot do this: `I16F16` and the scaled `i32` hold
+/// neither very large nor very small values. Zero and non-finite values are
+/// returned unchanged, so that the range comes out as with a float backend.
+#[cfg(not(any(feature = "std", feature = "floating-point", feature = "libm-math")))]
+fn decade_scale(value: f32) -> f32 {
+    if value <= 0.0 || !value.is_finite() {
+        return if value < 0.0 { f32::NAN } else { value };
+    }
+    // 10^39 is not an f32, so lift very small values first.
+    let (value, unit) = if value < 1.0e-30 {
+        (value * 1.0e30, 1.0e-30)
+    } else {
+        (value, 1.0)
+    };
+    // Multiply up and divide once: powers of ten up to 10^10 are exact.
+    let mut power = 1.0f32;
+    if value >= 1.0 {
+        while value >= power * 10.0 {
+            power *= 10.0;
+        }
+        power * unit
+    } else {
+        while value * power < 1.0 {
+            power *= 10.0;
+        }
+        unit / power
+    }
+}
+
 /// Calculate nice axis ranges for both X and Y axes from data bounds
 ///
 /// This is a convenience function that applies nice range calculation to both
diff --git a/src/axes/traits.rs b/src/axes/traits.rs
index acb63a9..2e5602c 100644
--- a/src/axes/traits.rs
+++ b/src/axes/traits.rs
@@ -195,6 +195,20 @@ pub trait AxisValue: Copy + PartialOrd + core::fmt::Display {
     fn format(&self) -> heapless::String<16>;
 }
 
+/// The 1, 2, 5 or 10 that a step of `normalized` times a power of ten is
+/// rounded up to. Shared by the tick step and the nice axis limits.
+pub(crate) fn nice_multiple(normalized: f32) -> f32 {
+    if normalized <= 1.0 {
+        1.0
+    } else if normalized <= 2.0 {
+        2.0
+    } else if normalized <= 5.0 {
+        5.0
+    } else {
+        10.0
+    }
+}
+
 /// A "nice" step (1, 2, 5 or 10 times a power of ten) for `value`, whose
 /// decade is taken from `log_input` (normally `|value|` as a [`Number`]).
 ///
@@ -208,15 +222,7 @@ pub(crate) fn nice_decade_step(log_input: Number, value: f32) -> f32 {
     let scale = f32::from_number(Math::pow(10.0f32.to_number(), magnitude));
     let normalized = value / scale;
 
-    let nice_normalized = if normalized <= 1.0 {
-        1.0
-    } else if normalized <= 2.0 {
-        2.0
-    } else if normalized <= 5.0 {
-        5.0
-    } else {
-        10.0
-    };
+    let nice_normalized = nice_multiple(normalized);
 
     if magnitude >= 0.0f32.to_number() && magnitude <= 10.0f32.to_number() {
         nice_normalized * scale
```

## How the patches were tried

In a clone of `d62af9c`, with both patches applied together (they touch
different files), and the `tests/axes_nice_range.rs` of `nice-range-trial` added.

Failing examples, `--no-default-features --features <backend>,line`:

| Example | Without the patches | With them |
|---|---|---|
| `draw_grid_zero_spacing` (3 tests) | 3 fail on all five backends | 3 pass on all five |
| `nice_range_cuts_data` (2 tests) | 2 fail on `fixed-point`, `integer-math`, `cordic-math`; 2 pass on the float backends | 2 pass on all five |

The library's tests with the patches, `cargo test --no-fail-fast`. The backend
rows use `--no-default-features` with `basic-charts, advanced-charts,
color-support, heatmap, box-plot, error-bars, interaction, animations` and the
backend:

| Build | Passed | Failed |
|---|---|---|
| `floating-point` | 3,078 | 0 |
| `libm-math` | 3,033 | 0 |
| `fixed-point` | 3,038 | 0 |
| `integer-math` | 3,036 | 0 |
| `cordic-math` | 3,040 | 0 |
| default features | 2,289 | 0 |
| `--all-features` | 3,314 | 0 |

Also passing with the patches: `cargo fmt --check`, `cargo clippy --all-targets
--all-features -- -D warnings`, library clippy with `fixed-point`,
`integer-math` and `cordic-math`, `cargo +1.88.0 check --all-features`, and the
`thumbv6m-none-eabi` build with `no_std,basic-charts`.
