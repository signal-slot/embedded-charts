# Finding: `LinearAxis` overflows `i32`

**State: fixed on `main`** by `f46631f` "fix: saturate linear axis pixel
arithmetic". Checked on `d6257b8`: `check.sh` exits 0 (0 wrong, 0 unexpected,
0 timeouts with all five backends), and the 11 tests of
[`regression_test.rs`](regression_test.rs) pass in debug and release with the
default features. This directory holds no patch.

The fault was present on `51a4044` (`src/axes/linear.rs` as at `faea42e`). What
follows describes it as it was then.

## The fault

`src/axes/linear.rs` adds and subtracts screen coordinates in plain `i32`. In a
release build without overflow checks the sum wraps: a value far outside the
axis range lands on the wrong side, or a line that is entirely off the display
crosses it. With overflow checks (the default in a debug build) the call panics.
The two label calls overflow in `embedded-graphics`, to which the library hands
the position unchecked.

## The calls

"Without checks" is the result before the fix.

`V(l,t,w,h)` is a viewport rectangle; `axis(o)` is
`LinearAxis::<f32, Rgb565>::new(0.0, 10.0, o, Left or Bottom)`. For drawing,
ticks and labels are off and the display is 128x64. Lines are those of
`src/axes/linear.rs` at `faea42e`; `src/lib.rs` here holds the calls.

| # | Line | Call | Without checks | Correct |
|---|---|---|---|---|
| 1 | 379 | `axis(Vertical).transform_value(-1e12, V(0,0,128,64))` | -2147483585 (far above) | below the viewport, y > 63 |
| 2 | 375 | `axis(Horizontal).transform_value(1e12, V(1,0,128,64))` | `i32::MIN` (far left) | right of the viewport, x > 128 |
| 3 | 366 | axis 1.0..1.0, `transform_value(1.0, V(i32::MAX,0,2,2))` | `i32::MIN` | `i32::MAX` |
| 4 | 392 | `axis(Horizontal).inverse_transform(i32::MIN, V(1,0,128,64))` | 169093200 | -169093200 |
| 5 | 113 | `axis(Horizontal).draw(V(0,i32::MAX,1,2))` | nothing visible | draws nothing |
| 6 | 116 | `axis(Horizontal).draw(V(i32::MAX,0,128,64))` | 256 lit pixels | draws nothing |
| 7 | 130 | `axis(Vertical).draw(V(0,i32::MAX,128,64))` | 128 lit pixels | draws nothing |
| 8 | 554 | `draw_tick((5,i32::MAX), 1, Horizontal)` | 64 lit pixels | draws nothing |
| 9 | 561 | `draw_tick((i32::MIN,5), 1, Vertical)` | 128 lit pixels | draws nothing |
| 10 | 599, then `embedded-graphics` `text.rs:140` | `draw_label("0", (i32::MAX,i32::MAX))` | nothing visible | draws nothing |
| 11 | 599, then `embedded-graphics-core` `point.rs:297` | `draw_label("0", (i32::MIN,i32::MIN))` | nothing visible | draws nothing |

Why these are correct:

- 1, 2: the axis puts higher values up or right (the library's "Y-axis is
  flipped (higher values at the top)"), so a value far below the range is below
  the viewport and one far above it is to the right. `i32` cannot hold the exact
  pixel; any `i32` on that side passes.
- 3: an empty range is placed in the middle of the viewport, here
  `i32::MAX + 1`. The nearest `i32` is `i32::MAX`, which is also the only one
  not left of the viewport.
- 4: `(coordinate - left) / (width - 1) * (max - min) + min`
  = `(-2147483648 - 1) / 127 * 10`, within the precision of `f32` (+-200).
- 5 to 11: every pixel of the line or label is outside the display.

## Where it shows

All five maths backends (floating-point, libm, fixed-point, integer, CORDIC),
on the host and on `thumbv6m-none-eabi` under QEMU `mps2-an385` (a Cortex-M3
running Cortex-M0 code), with the same values on every one, before the fix:

- without checks: calls 1-4 and 6-9 are wrong; 5, 10 and 11 look right;
- with checks: all 11 panic.

Nothing here ran on a board.

## Running it

```sh
./check.sh                               # this tree, all five backends
./check.sh --backend integer-math        # one backend
./check.sh /path/to/other/checkout       # the same calls against another library
```

It needs `qemu-system-arm` and the Rust target `thumbv6m-none-eabi`. Each call
prints one line per mode (`normal`, `checked`), backend and side. Probes 0 and
12 are deliberate overflows, in this crate and in `embedded-graphics-core`: they
must panic in `checked` and must not in `normal`. The script also reads cargo's
log to see that `embedded_charts` itself was compiled as asked.

| Status | Meaning |
|---|---|
| 0 | every call is correct |
| 1 | a known fault is still there |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 4 | a call timed out (`RUN_TIMEOUT`, default 20 s) |
| 5 | unexpected result: another wrong value or panic, the checks or the backend not as asked, or a failed step of the script |

A fault is "known" if it gives the value of the table, or panics with an
overflow in the file named there (the line may move).

## With the fix

Before it landed, the `src/` changes of the fix on its review branch were applied
to a copy of `51a4044`: `check.sh <copy>` exited 0. All 11 calls are correct in both modes, on host and
target, with all five backends. Calls 1-3 return `i32::MAX`, call 4 returns
-169093200, and calls 5-11 draw nothing.

## Coverage by the fix's tests

Measured on `tests/robustness_axes.rs` of the fix as it was in review
(floating-point, debug build):
each call's site in `src/axes/linear.rs` was put back to plain `i32`, one at a
time, and the tests run. For 10 and 11 the `draw_label` guard was removed for
positive or for negative positions.

| # | Panic caught by | Result asserted |
|---|---|---|
| 1 | `regression_transform_value_saturates`, `regression_axis_edges_saturate` | no |
| 2 | `regression_transform_value_saturates`, `regression_axis_edges_saturate`, `regression_grid_positions_saturate` | no |
| 3 | random property tests only (`zero_range_axes_never_panic` and others) | no |
| 4 | `regression_transform_value_saturates`, `regression_axis_edges_saturate` | no |
| 5 | `regression_axis_edges_saturate` | no |
| 6 | `regression_axis_edges_saturate` | no |
| 7 | `regression_axis_edges_saturate` | no |
| 8 | `regression_axis_edges_saturate` | no |
| 9 | `regression_axis_edges_saturate`, `regression_labels_near_i32_limits` | no |
| 10 | `regression_labels_near_i32_limits` | no |
| 11 | `regression_labels_near_i32_limits` | no |

So every call has a test that catches a panic, call 3 only by chance, and no
test says what the result must be. As a demonstration, with the fix's
`offset_coord` changed to wrap instead of saturate (and `wrapping_sub` in
`inverse_transform`), all 32 tests of that file still pass.

[`regression_test.rs`](regression_test.rs) has one test per call that states the
result; cargo does not compile it here. Copy it to `tests/axis_overflow.rs`.

| Tree | debug | release |
|---|---|---|
| fix | 11 pass | 11 pass |
| main `51a4044` | 11 fail | 8 fail (5, 10, 11 pass) |
| fix changed to wrap, as above | 8 fail (5, 10, 11 pass) | not run |
