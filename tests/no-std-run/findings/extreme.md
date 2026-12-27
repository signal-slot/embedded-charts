# Extreme inputs: two calls that did not end

**Both faults are fixed on `main`** (checked on `d6257b8`):

- fault 1 by `e9d0912` "fix: bound the LogTickGenerator power loop";
- fault 2 by `f46631f` "fix: saturate linear axis pixel arithmetic".

`extreme/check.sh --findings` now passes with all five backends, on the host and
both targets. The `HANGING` list in `extreme/src/lib.rs` is still there and can
go. The rest of this document is the history of the finding, as written on
`56db89c`; its present tense and line numbers are of that commit.

Found with [`extreme/`](../extreme/) on `56db89c`, rustc 1.100.1, release build
with overflow checks off. Host: x86_64 Linux. Targets: `thumbv6m-none-eabi` on
QEMU 8.2.2 `mps2-an385` (a Cortex-M3 that runs Cortex-M0 code) and
`riscv32imac-unknown-none-elf` on QEMU's riscv32 `virt`. These are emulator
results, not on-board ones.

| Fault | Function | Backends | Fix |
|---|---|---|---|
| 1. About 2^31 rounds for the range NaN to infinity | `LogTickGenerator::generate_ticks` | `floating-point`, `libm-math`, `cordic-math` | **fixed on `main`**: `e9d0912` |
| 2. Billions of pixels for a viewport at the ends of `i32` | `LinearAxis::draw` | all five | **fixed on `main`**: `f46631f` |

Host and targets behave the same in both. There was no panic, and no difference
between host and target in any other case.

When this was written both fixes were only on review branches, and
`extreme/check.sh --findings`, which runs only the cases that
`extreme/check.sh` leaves out, failed.

## 1. Logarithmic ticks from NaN to infinity

**Fixed on `main`** by `e9d0912` "fix: bound the LogTickGenerator power loop".
The diff below is history: it no longer applies, because its change is in.

**Smallest call**

```rust
LogTickGenerator::new().generate_ticks(f32::NAN, f32::INFINITY, 5)
```

**Expected:** it returns, with no ticks. **Actual:** the host program had not
returned after 60 s (`floating-point`); on both targets it was stopped after 10 s
with each of the three backends. `fixed-point` and `integer-math` return at once.

**Source:** `src/axes/ticks.rs:453-456`. The check for `min <= 0.0` lets NaN pass.
The powers then run from `floor(ln NaN) as i32`, which is 0, to
`ceil(ln inf) as i32`, which is `i32::MAX`. The loop ends early only when the tick
list is full, and `value >= min` is never true for NaN, so no tick is ever added.
Every round calls `pow`.

**Effect:** a program that passes the limits of its data to the generator stops,
if a sensor delivered both a NaN and an infinity. Nothing else in `src/` uses
`LogTickGenerator`; `LogarithmicScale::get_ticks` has its own loop, limited to 20
rounds.

**Patch** as proposed then, the source part of the fix on the review branch.

```diff
diff --git a/src/axes/ticks.rs b/src/axes/ticks.rs
index 449a728..b5559f6 100644
--- a/src/axes/ticks.rs
+++ b/src/axes/ticks.rs
@@ -450,8 +450,12 @@ impl TickGenerator<f32> for LogTickGenerator {
         let log_min = f32::from_number(Math::ln(min_num)) / ln_base;
         let log_max = f32::from_number(Math::ln(max_num)) / ln_base;
 
-        let start_power = floor_f32(log_min) as i32;
-        let end_power = -floor_f32(-log_max) as i32;
+        // The base is at least 2, so powers outside -150..=130 are 0 or
+        // infinite in f32; clamping bounds the loop for a range such as
+        // `MIN_POSITIVE..MAX` or an infinite logarithm.
+        const POWER_LIMIT: i32 = 150;
+        let start_power = (floor_f32(log_min) as i32).clamp(-POWER_LIMIT, POWER_LIMIT);
+        let end_power = (-floor_f32(-log_max) as i32).clamp(-POWER_LIMIT, POWER_LIMIT);
 
         for power in start_power..=end_power {
             if ticks.len() >= max_ticks.min(32) {
@@ -461,6 +465,10 @@ impl TickGenerator<f32> for LogTickGenerator {
             let power_num = (power as f32).to_number();
             let value_num = Math::pow(base_num, power_num);
             let value = f32::from_number(value_num);
+            if value > max {
+                // Powers only grow from here
+                break;
+            }
             if value >= min && value <= max {
                 // Simple no_std formatting
                 let mut label = heapless::String::new();
```

## 2. An axis at the ends of `i32`

**Fixed on `main`** by `f46631f` "fix: saturate linear axis pixel arithmetic".
No patch is needed.

**Smallest calls**

```rust
// The axis line: 6,442,450,941 pixels
LinearAxis::<f32, Rgb565>::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
    .show_ticks(false)
    .show_labels(false)
    .draw(Rectangle::new(Point::new(i32::MAX, 0), Size::new(128, 64)), &mut display)

// One tick of one pixel: 2,147,483,647 pixels
DefaultAxisRenderer::<Rgb565>::new().draw_tick(
    Point::new(i32::MIN, 0), 1, AxisOrientation::Vertical, &style, &mut display)
```

**Expected:** nothing is drawn and it returns. **Actual:** the end of the line
wraps round to the other end of `i32`, so the line crosses the whole range:

| Display | Result |
|---|---|
| uses the default `fill_solid` of `DrawTarget` | every pixel is sent one by one: 1.3 to 5.5 s per call on the host; stopped after 10 s on both targets |
| `fill_solid` clips to the display | returns at once, but with a wrong line through the picture: 256 and 128 pixels for the two calls above |

Pixels were counted on the host with `floating-point` and `fixed-point`. The
targets were stopped in this fault with `fixed-point` and `integer-math`; with the
other three, fault 1 comes first in `--findings`, so there it is shown on the host
only. No backend code is involved. With overflow checks the same additions panic
(from reading, not run).

**Source:** `src/axes/linear.rs`, plain `i32` arithmetic on the position:

- lines 113-156 (`calculate_axis_line`), `top_left + size - 1`;
- lines 554 and 561 (`draw_tick`), `position + length` and `position - length`.

`draw_axis_aligned` (line 512) then fills the long line without clipping it.

**Effect:** low. A viewport has to be within its own size of an end of `i32`,
which means that its position was computed wrongly. `docs/ROBUSTNESS.md` promises
"no overflow; clip" for this input. The five cases are `axis/left` at `i32_min`,
`i32_max` and `i32_min_max`, and `axis/bottom` at `i32_max` and `i32_max_empty`.
The charts themselves end at all these viewports.

**Fix:** "fix: saturate linear axis pixel arithmetic", on `main` as `f46631f`. It
adds saturating helpers and uses them in all these places, such as:

```rust
/// `origin + offset`, saturated to the `i32` range.
pub(crate) fn offset_coord(origin: i32, offset: i64) -> i32 {
    (origin as i64 + offset).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}
```

Clipping in `draw_axis_aligned` alone would end the hang but keep the wrong line.

## Checks with both patches

In a scratch copy of `56db89c` with both applied:

- `--findings` cases: all end, with no pixel drawn, the same on the host and both
  targets with all five backends;
- the other cases on the host: no frame changed with any backend. The value
  checksum changed in 37 `axis/...` cases per backend (from reading:
  `transform_value` and `inverse_transform` now saturate instead of wrapping), and
  in `ticks/log2/max..inf` with the backends of fault 1;
- `cargo test --lib axes`: 38 passed. The full test suite was not run.
