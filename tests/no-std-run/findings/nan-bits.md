# A computed NaN has another sign bit on Cortex-M0 than on x86_64

Checked on d821e47. Both places are still there.

**Decision:** do not canonicalise the averages; compare NaN as one value. Do
change one thing: `Median` aggregation turns the sign bit into a different
*number*. A patch for that was tried and is given below (not applied to `src/`).

## Smallest call

```rust
let inf = core::hint::black_box(f32::INFINITY);
let mut ring: PointRingBuffer<4> = PointRingBuffer::new();
ring.push_point(Point2D::new(0.0, inf))?;
ring.push_point(Point2D::new(1.0, -inf))?;
ring.moving_average(2).unwrap().y.to_bits();
```

The aggregation case passes the same two points to
`StaticDataSeries::calculate_group_stats` and reads `mean_y`;
`AggregationStrategy::Mean` returns the same value.
`black_box` matters: with constant operands the x86_64 compiler folds
`inf + -inf` to `7fc00000`.

Example and how to run it: [`nan-bits/nan_bits.rs`](nan-bits/nan_bits.rs).

## Outputs

rustc 1.100.1, release, library with `default-features = false` and one backend.
Host is x86_64-unknown-linux-gnu; target is thumbv6m-none-eabi on QEMU
mps2-an385 (a Cortex-M3 running Cortex-M0 code). The results were the same for
`floating-point` and `libm-math`.

| output | host | thumbv6m |
|---|---|---|
| `moving_average(2).y` bits | `ffc00000` | `7fc00000` |
| `calculate_group_stats(..).mean_y` bits | `ffc00000` | `7fc00000` |
| `aggregate(Mean)` y bits | `ffc00000` | `7fc00000` |
| median of [that average, 1, 2] | **1** | **2** |
| median of [`f32::NAN`, 1, 2] | 2 | 2 |

All the NaNs print as `NaN`. riscv32imac was not rerun here; the audit at
063f47c reported `7fc00000` for it.

## Source lines

- `src/data/ring_buffer.rs:717` `moving_average`: sums in `f32` (727-731) and
  divides (734). `inf + -inf` creates the NaN.
- `src/data/aggregation.rs:452-458` `calculate_group_stats`: same, `mean_x` and
  `mean_y`. Used by `Mean` (759-761).
- `src/data/aggregation.rs:879` `kth_smallest`: orders by `total_cmp` (885),
  which puts a negative NaN before every number and a positive one after.

The sign comes from the processor or soft-float routine that does the addition,
not from this crate. Rust does not specify it.

## Is a NaN average the documented result?

It follows from IEEE arithmetic but is only partly documented.
`moving_average` mentions overflow to infinity, not NaN. The aggregation module
documentation says `Mean` is NaN for a group that *contains* a NaN; it does not
mention a group with both infinities. Nothing promises any NaN's bits. `Median`
says nothing about NaN.

## Visible effect

The average itself: none unless the caller reads `to_bits`, `is_sign_*` or
`total_cmp` on it. `Median`: if a computed NaN is among the points (the
library's own average fed back, or a caller's `0.0 / 0.0`), host and target
return different finite values, as in the table. `StreamingDataSource` rejects
non-finite points (`src/data/streaming.rs:824-826`), so infinities reach these
functions only from data put into a ring buffer or series directly.

## Uses of `to_bits`, `total_cmp` and sign tests in `src/`

Found with `grep -rnE 'to_bits|total_cmp|is_sign_|signum|copysign' src`.

| use | can it see the sign of a computed NaN? |
|---|---|
| `data/aggregation.rs:885` `total_cmp` (`Median`) | **yes**, see above |
| `math/backends.rs:1350,1353` `is_sign_negative` (fallback `atan2`) | no, NaN returns at 1331 |
| `math/backends.rs:701` `signum` | no, `i64` |
| `math/backends.rs` 208-327, 399, 1008: `to_bits` on `I16F16`, `from_bits` | no, fixed-point values |
| `math/backends.rs:1225` `f32_parts` (CORDIC `sqrt`, `atan2`, log) | no, NaN is excluded first (1034, 1168-1175, 1207) |
| `math/mod.rs:250` `floor_f32` | no, masks the sign off and returns NaN unchanged |
| `math/f32ops.rs:90,184` (`ln`, `sqrt`) | no, NaN returns first (80, 173) |
| `interaction.rs:755` `ordinal` (used at 711, 782-804, 822-824) | no, NaN is excluded first (696, 777, 813) |
| `interaction.rs:817-818` | no, finite only (813) |
| `platform/{mod,arm,riscv,esp32}.rs` square-root bit tricks | only if a caller passes a NaN to these public helpers; nothing else in `src/` calls them |
| `chart/curve.rs`, `math/interpolation.rs`, `math/f32ops.rs:252-389` | tests |

This lists uses in `src/` only, not what dependencies (micromath, libm) do with a
NaN's sign.

## Why the averages should not change

Replacing a NaN result with `f32::NAN` in both functions would cost code on every
call, would not make any other computed NaN portable (the caller's own, or one
from another function), and so would not fix `Median`. A comparison between host
and target should treat every NaN as equal.

## Recommended patch: `Median` treats every NaN alike

**Apply [library-patches/03-median-nan.patch](library-patches/03-median-nan.patch),
not the diff below:** it has the same change to the code, with the documentation
sentence and a test, and applies on `d6257b8`. The diff below is history; `git
apply` refuses it because its header holds an absolute path. The fault is still
on `main`.

```diff
--- src/data/aggregation.rs	2026-12-24 09:57:41.000000000 +0000
+++ /home/orion/connected-work/task.tmp/nb/patched/src/data/aggregation.rs	2026-12-24 09:59:18.244696887 +0000
@@ -877,6 +877,16 @@
 /// Picks the candidate `c` with `count(< c) <= k < count(<= c)`; O(n^2)
 /// comparisons, O(1) stack, no buffer. `k` must be below `points.len()`.
 fn kth_smallest<P>(points: &[P], k: usize, key: impl Fn(&P) -> f32) -> usize {
+    // The sign of a computed NaN differs between processors, and `total_cmp`
+    // orders by it: take every NaN as the same value, after all numbers.
+    let key = |p: &P| {
+        let value = key(p);
+        if value.is_nan() {
+            f32::NAN
+        } else {
+            value
+        }
+    };
     for (i, p) in points.iter().enumerate() {
         let c = key(p);
         let mut less = 0usize;
```

Tried in a scratch copy of d821e47:

- the example then gives median 2 on host and target, both backends; the NaN
  bits in the other rows are unchanged, as intended;
- `cargo test`: 2283 passed, 0 failed, 97 ignored;
- `cargo test --all-features`: 3314 passed, 0 failed, 130 ignored;
- `cargo clippy --all-targets --all-features -- -D warnings` and
  `cargo fmt --check`: clean.

Behaviour change: an input NaN with the sign bit set now sorts last on every
processor, not first. If applied, it needs a regression test (median of
`[-f32::NAN, 1.0, 2.0]` is 2), a changelog line, and on
`AggregationStrategy::Median` the sentence "NaN values sort after all numbers".
