# Axis ticks missing for steps below 1

An axis whose tick step should be below 1 shows one tick or none. Reproduced
on `main` at `c8a8eff` on the host, through the public API, with each of the
five maths backends. No emulator or board was used. `src/**` is not edited here.

**Still open on `d6257b8`, and `tick-steps.patch` no longer applies** since
`e9d0912` "fix: bound the LogTickGenerator power loop". Use
[`../patch-order/tick-steps.on-axes-branch.patch`](../patch-order/tick-steps.on-axes-branch.patch).
It holds no test: the example [`tick_steps.rs`](tick_steps.rs) here passes 9 of 9
with it on each of the five backends.

| Fault | Function | Backends | State |
|---|---|---|---|
| 1. The step loses its power of ten | `nice_decade_step` | all five, and none | open, [patch](../patch-order/tick-steps.on-axes-branch.patch) |
| 2. The tick 0.01 is dropped on 0.01..100 | `LogTickGenerator` | `fixed-point` | open, same patch |

No fix was found on the 476 remote and 24 local branches in this clone. Another
3,066 refs were not in the clone and the remote could not be reached, so they
were not searched.

**Read "Labels" below before applying the patch:** the new ticks between whole
numbers are labelled with whole numbers.

## Calls and results

`LinearTickGenerator::new(5).generate_ticks(min, max, 32)`:

| Range | Backend | Before | After |
|---|---|---|---|
| 0..0.1 | `floating-point` | 0 | 0, 0.05, 0.1 |
| | `libm-math` | 0 | 0, 0.05, 0.1 |
| | `fixed-point` | 0 | 0, 0.05, 0.1 |
| | `integer-math` | 0 | 0, 0.05, 0.1 |
| | `cordic-math` | 0 | 0, 0.05, 0.1 |
| 0..1 | `floating-point` | 0 | 0, 0.5, 1 |
| | `libm-math` | 0 | 0, 0.5, 1 |
| | `fixed-point` | 0 | 0, 0.5, 1 |
| | `integer-math` | 0 | 0, 0.5, 1 |
| | `cordic-math` | 0 | 0, 0.5, 1 |
| 0..10 | `floating-point` | 0, 5, 10 | 0, 5, 10 |
| | `libm-math` | 0, 5, 10 | 0, 5, 10 |
| | `fixed-point` | 0, 5, 10 | 0, 5, 10 |
| | `integer-math` | 0, 5, 10 | 0, 5, 10 |
| | `cordic-math` | 0, 5, 10 | 0, 5, 10 |
| -1..0 | `floating-point` | 0 | -1, -0.5, 0 |
| | `libm-math` | 0 | -1, -0.5, 0 |
| | `fixed-point` | 0 | -1, -0.5, 0 |
| | `integer-math` | 0 | -1, -0.5, 0 |
| | `cordic-math` | 0 | -1, -0.5, 0 |

The fault is wider than "1 and below". The step is wrong when
`(max - min) / (count - 1)` is below 1, so with the default count of 5 for every
range **narrower than 4**: 0..2 and 0..3 also gave only 0. An `i32` axis has it
too: 0..3 gave only 0, and now gives 0, 1, 2, 3.

`LogTickGenerator::new().generate_ticks(min, max, 32)`:

| Range | Backend | Before | After |
|---|---|---|---|
| 0.01..100 | `fixed-point` | 0.1000061, 1, 10, 100 | 0.01, 0.1, 1, 10, 100 |
| | `floating-point` | 0.010000001, 0.1, 1, 10, 100 | 0.01, 0.1, 1, 10, 100 |
| | the other three | 0.01, 0.1, 1, 10, 100 | the same |
| 1e-6..1e-3 | `fixed-point` | 0.000015, 0.000107 | 1e-6, 1e-5, 1e-4, 1e-3 |
| | `integer-math` | 0.001 | 1e-6, 1e-5, 1e-4, 1e-3 |

`f32::nice_step` gave 5 for 0.25 and 0.0025; it now gives 0.5 and 0.005.

## Source lines

At `c8a8eff`:

- `src/axes/traits.rs:221`, `nice_decade_step`: the factor `scale` is applied
  only if the decade is 0 to 10. Otherwise the result is a bare 1, 2, 5 or 10.
  The branch is meant for extreme magnitudes but also takes -1, -2, ...
- `src/axes/ticks.rs:462`, `LogTickGenerator::generate_ticks`: `10^-2` as
  `I16F16` is 0.009995, just below the minimum of 0.01.

Three more lines fail once steps below 1 exist, so the patch covers them too:

- `src/axes/ticks.rs:195` adds the step up. Ten steps of 0.1 give 1.0000001 in
  `f32`, which would lose the last tick of 0..1.
- `src/axes/ticks.rs:270` drops a minor tick less than 0.001 before a major one,
  which would drop real ticks on small ranges.
- `src/axes/ticks.rs:74` rounds the step to the axis type. A step of 0.2 would
  become 0 on an `i32` axis, leaving only the two end ticks.

## Affected public paths

- `AxisValue::nice_step` for `f32`. For `i32` it takes whole numbers and is
  not affected.
- `LinearTickGenerator`, for `f32` and `i32`, with and without minor ticks.
- `LogTickGenerator`, for limits below 1. No chart or axis of the library uses it.
- `LinearAxis`: `draw`, `draw_axis_only` and `draw_grid_lines`.
- `LinearAxisBuilder`, `CustomAxisBuilder` (its `build` returns a `LinearAxis`
  that ignores the custom ticks) and the `axes::presets`, except
  `percentage_axis`, which is always 0..100.
- Grids that follow an axis: `GridSystem::draw_with_axes` and
  `TickBasedGrid::draw_with_axis` and `calculate_tick_positions`.
- Charts that draw axes: `LineChart`, `CurveChart` (through its line chart) and
  `ScatterChart`.

Not affected: `CustomTickGenerator`, the scales in `axes::scale`,
`calculate_nice_range` (its own faults are in
[library-faults.md](../library-faults.md)), and grids with a fixed spacing.

## An ordinary chart

A line chart of values from 0 to 1 with a y axis, 72x61 pixels, from the test
`line_chart_from_zero_to_one_has_y_ticks`. All five backends draw the ticks in
the same rows. Shown are columns 8 to 29 of the rows around the ticks, with the row
number (`#` axis, ticks and labels, `o` data):

```text
    before                   after
 0  ......................   ...##.................
 1  ......................   ..#.#.................
 2  ......................   ....#.................
 3  ......................   ....#.................
 4  ......................   ....#.................
 5  ...........###........   ..############........

24  ...........###........   ....#......###........
25  ...........###........   ...#.#.....###........
26  ...........###........   ..#...#....###........
27  ...........###........   ..#...#....###........
28  ...........###........   ..#...#....###........
29  ...........###........   ...#.#.....###........
30  ...........###........   ..############........

49  ....#......###.o......   ....#......###.o......
50  ...#.#.....###o.......   ...#.#.....###o.......
51  ..#...#....###o.......   ..#...#....###o.......
52  ..#...#....###........   ..#...#....###........
53  ..#...#....###........   ..#...#....###........
54  ...#.#.....###........   ...#.#.....###........
55  ..############........   ..############........
```

Tick rows before: 55. After: 5, 30 and 55. To see the whole picture, run the
example with `-- --nocapture`.

## Labels

`f32::format` cuts off the fraction (`src/axes/traits.rs:272`, "just show as
integer for simplicity"). Until now no tick lay between whole numbers, so it did
not show. **With this patch alone the axis 0..1 reads 0, 0, 1 and the axis 0..2
reads 0, 0, 1, 1, 2.** The positions are right, the text is not.

`LogTickGenerator` has a similar fault: it labels every value below 1 "0.1"
(`src/axes/ticks.rs:501`).

The patch leaves both alone. `tests/axes_traits_comprehensive.rs:31`, `32` and
`72` pin the present text (42.7 is "42"), so changing it is a decision of its
own. It should land together with this patch.

## The patch

[tick-steps.patch](tick-steps.patch), the original for `c8a8eff`, changes
`src/axes/traits.rs` and `src/axes/ticks.rs`, with no public API change and no `alloc`.

- Steps for values from 1e-10 up to 1 are computed in plain `f32`, not in the
  backend's number type: `integer-math` stores thousandths, so 0.0004 is 0 there.
- Ticks of a step below 1 are a whole number divided by the steps per unit, which
  gives the `f32` nearest to 0.3 or 0.7 and keeps the last tick.
- Values of 1 and above, and magnitudes outside 1e-10..1e11, take the old code.
- Logarithmic ticks below 1 are computed in plain `f32` as well.

```sh
git apply tests/no-std-run/findings/patch-order/tick-steps.on-axes-branch.patch
```

### Conflicts with other work

The axes work has since landed, and the version in `../patch-order/` is merged
with it. That version and library patch 4 apply together on `d6257b8`. As written
on `c8a8eff`:

- **Axes branch** (its "fix: bound the LogTickGenerator power loop" is now
  `e9d0912`): one hunk of `ticks.rs` conflicts. Keep its `clamp` in
  the two `else` branches of `start_power` and `end_power`, keep its
  `if value > max { break; }`, and take `value` from this patch. Merged that way,
  the unit tests, five axis test files and this example pass with
  `floating-point`, `fixed-point` and `integer-math`.
- **Library patch 4** (`04-nice-range-cuts-data.patch` on
  `connected/01a2a85b-532a-7075-a065-9e3c182f5481`) also edits
  `nice_decade_step`, on other lines. Both patches apply together in either
  order; the result was not built.

## Checks

The example, copied to `tests/`, on each backend alone:

| Backend | Without the patch | With the patch |
|---|---|---|
| `floating-point`, `fixed-point`, `integer-math` | 8 of 9 fail | 9 pass |
| `libm-math`, `cordic-math` | 7 of 9 fail | 9 pass |

`steps_of_one_and_above_stay` passes on both sides on purpose, and
`logarithmic_ticks_below_one` passes without the patch on the last two backends.

The whole suite, in a scratch copy without the example:

| Command | Without the patch | With the patch |
|---|---|---|
| `cargo test` | 2,437 passed, 0 failed, 62 ignored | the same |
| `cargo test --all-features` | 3,580 passed, 0 failed, 91 ignored | the same |

**No expectation changed.** No existing test pins the wrong ticks: those that use
ranges narrower than 4 only check that there are ticks, or that nothing panics.

Also with the patch:

- 53 test binaries (unit, axis, grid, line, curve, scatter and others) pass on
  each of `libm-math`, `fixed-point`, `integer-math` and `cordic-math` alone.
- `cargo test` in `hardware/chart-bench` passes.
- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo +1.88.0 check --all-features` and the thumbv6m-none-eabi build with
  `no_std,basic-charts` pass.
- `narrow_ranges_have_several_ticks_inside_them`, an ignored test for this fault
  in `tests/axis_data_alignment.rs` on
  `connected/01a2add8-9295-745a-87eb-2634a233642b`, fails without the patch and
  passes with it (`fixed-point`). Its `#[ignore]` can go when both have landed.
- One million random ranges per backend, old code against new. In the 507,304
  with a rough step of 1 or more, no tick and no `nice_step` differed. In the
  others no tick lay outside its range or out of order. One million logarithmic
  ranges from 1 upwards did not differ either.

## What changes in existing drawings

- An axis narrower than `count - 1` gets its missing ticks, labels and grid
  lines. All other axes are drawn as before.
- Of the examples, only `zoom_pan_hit_test` can change, and only when zoomed in
  to less than 5 units in x or 4 in y. The others that draw ticks have wider
  ranges. This is from reading them; they were not rendered.
- The emulator checks compare target and host of the same build, so their
  checksums change on both sides together. They were not run with the patch.

## Draft changelog line

> **Axes with a tick step below 1 now show all their ticks.** An axis 0..1, 0..0.1 or 0..3 had a single tick at 0, with every maths backend and for `i32` axes too; 0..1 now has ticks at 0, 0.5 and 1. Grid lines that follow such an axis appear as well, and `f32::nice_step` returns steps below 1 (0.5 instead of 5 for 0.25). `LogTickGenerator` no longer drops the tick 0.01 on 0.01..100 under `fixed-point`. Steps of 1 and above do not change.

If the label text is not fixed in the same release, add: "Labels still show whole
numbers only."
