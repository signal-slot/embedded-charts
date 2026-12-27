# Library patches from the emulator checks

The emulator checks found faults in `src/`. While `src/` is held by other work,
their patches are kept here as files. Everything below was checked against
`main` at `faea42e3` on 2026-12-24.

- Seven patches change `src/`. Apply them in the order of their numbers; only
  patch 2 needs another one (patch 1).
- Patches 8 and 9 hold **only a regression test**: both faults already have a
  fix in review.
- Nothing here is compiled by the repository's own cargo commands.

"Target" means thumbv6m-none-eabi code on QEMU `mps2-an385`, a Cortex-M3
running Cortex-M0 code. Nothing here was run on a board.

## Check

```sh
bash tests/no-std-run/findings/library-patches/check-patches.sh [commit]
```

The script copies the committed tree (default `HEAD`) to `$TMPDIR`, applies the
patches in order and runs their tests without and with the patches: with each
maths backend alone and with none. It ends with an error if a patch does not
apply and its change is not in `src/`, if a test does not fail without its patch
where it should, or if a test fails with it. A patch that has landed, or whose
fault was fixed in another way, is a `note`, not an error. It takes about a minute
on four cores.

The copies have no dev-dependencies, so the check needs no SDL and the library
is built without `std`, as on a small processor. Two parts run only if the clone
has the commits: the tests of patches 8 and 9 on the fix in review, and the port
of patch 3 on the aggregation rewrite. Otherwise they print `SKIP`.

The fix in review is a branch that is made again from time to time. The script
lists its known tips, newest first, and tests the first one that the clone has:
`b50bb6e` on `connected/01a2b774-29b7-721b-97b8-38b65df25a2f`, else `496dfe1` on
`connected/01a2b3e0-9bf9-77ff-beef-7968982bdf5c`. Add a newer tip at the top of
`render_fixes`.

To apply all source patches in a checkout:

```sh
git apply tests/no-std-run/findings/library-patches/0[1-7]-*[!e].patch
```

(The pattern leaves out the port of patch 3.) With all nine applied,
`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
`cargo +1.88.0 check --all-features` and the thumbv6m-none-eabi build with
`no_std,basic-charts` pass.

## State

| Patch | Fault | Changes a drawing | Changes a public result | State |
|---|---|---|---|---|
| [1](01-ring-buffer-bounds-zero.patch) | Sign of zero in `RingBuffer::bounds()` | no | sign of a zero | open |
| [2](02-nice-bounds-zero.patch) | Sign of zero in `nice_bounds()` | no | sign of a zero | open, needs patch 1 |
| [3](03-median-nan.patch) | `Median` depends on a NaN's sign bit | no | yes | open, has a [port](03-median-nan.port-for-aggregation-rewrite.patch) |
| [4](04-nice-range-cuts-data.patch) | `calculate_nice_range` cuts off data | if the program gives the range to an axis | yes | open |
| [5](05-linear-scale-span.patch) | `LinearScale` returns NaN for a huge span | no | an error instead of NaN | open |
| [6](06-log-scale-same-logarithm.patch) | `LogarithmicScale` returns NaN for nearly equal ends | no | an error instead of NaN | open |
| [7](07-gauge-comments.patch) | Wrong gauge comments | no | no | open, comments only |
| [8](08-clip-line-test-only.patch) | `clip_line` panics or never returns | not used by the charts | yes | fix in review |
| [9](09-frame-clock-test-only.patch) | `AnimationFrameRenderer::update` overflows | no | debug builds no longer panic | fix in review |
| – | `draw_grid` never returns for a zero spacing | | | fix in review |
| – | `LogTickGenerator` from NaN to infinity never returns | | | **fixed on `main`**: `e9d0912` |
| – | `LinearAxis::draw` at the ends of `i32` | | | **fixed on `main`**: `f46631f` |

"Open" means that no version of the file on the 476 remote branches in this
clone has a fix. The remote has more branches than that, which were not read.

Since then, two of these faults were fixed on `main` (checked on `d6257b8`):
`e9d0912` "fix: bound the LogTickGenerator power loop" and `f46631f` "fix:
saturate linear axis pixel arithmetic". Patch 4 is the one to use for
`calculate_nice_range`; a rival in [no-backend.md](../no-backend.md) is compared
in [library-faults.md](../library-faults.md#existing-fix).

The fixes still in review are render helpers. Their ids change when the branch is
made again, so look for the commit subjects:

| Fault | Commit subjects |
|---|---|
| `clip_line` | "fix: clip lines to the last visible pixel without overflow" |
| `AnimationFrameRenderer::update` | "fix: keep the frame rate of AnimationFrameRenderer", "fix: lose no step when the clock of AnimationFrameRenderer wraps" |
| `draw_grid` | "fix: draw_grid ends for a zero spacing and extreme areas", "fix: keep draw_grid inside its area" |

On a branch with these commits, the tests of patches 8 and 9 and the three tests
of the `draw_grid` example pass in debug and release (default features).

## The patches

### 1. Sign of zero in `RingBuffer::bounds()`

- **Source:** `src/data/ring_buffer.rs:190-193`, `DataBounds::include`.
  `f32::min` and `f32::max` leave the sign of a zero result open.
- **Smallest call:** on a `PointRingBuffer<2>`, push `(0.0, 0.0)` and
  `(-0.0, -0.0)`, then call `bounds()`. The host gives `-0.0..-0.0`, the target
  `-0.0..0.0`, and Rust 1.88 on the host `0.0..0.0`.
- **Shown by:** every backend and none; host against target.
- **After:** `-0.0..0.0` everywhere, in either push order.
- **Test:** `tests/ring_buffer_bounds_zero.rs` and a unit test of the new
  helpers `min_f32` and `max_f32` in `src/math/mod.rs`.
- **Changelog** (with patch 2):
  > **`RingBuffer::bounds()` and `FloatBounds::nice_bounds()` give a zero limit the same sign on every processor and Rust version.** -0.0 now counts as below 0.0. Before, a label made from a limit could read `-0.0` on one processor and `0.0` on another.

### 2. Sign of zero in `nice_bounds()`

- **Source:** `src/data/bounds.rs:233-234`, `nice_axis`.
- **Needs:** patch 1, for the helpers.
- **Smallest call:** `DataBounds::new(-0.0, 10.0, -10.0, -0.0)?.nice_bounds()`.
  `max_y` is -0.0 on the host and 0.0 on the target.
- **Shown by:** `floating-point`, `fixed-point` and no backend, host against
  target. `integer-math` and `cordic-math` give the same -0.0 on the host but
  were not run on the target. `libm-math` gives -0.0 on both, before and after.
- **Test:** none in the patch, because `cargo test` cannot show the fault: a
  dev-dependency brings `std` into the library's build, and the `round` of `std`
  keeps -0.0. `check-patches.sh` has no dev-dependencies and does show it, with
  a small test that it writes itself.
- **Changelog:** see patch 1.

### 3. `Median` depends on the sign bit of a NaN

- **Source:** `src/data/aggregation.rs:879`, `kth_smallest`, which orders with
  `total_cmp`. That puts a NaN with its sign bit set below all numbers. The sign
  of a *computed* NaN is set on x86_64 and clear on the target.
- **Smallest call:** the `Median` of `[NaN, 1.0, 2.0]` as one group: 1 if the
  NaN's sign bit is set, otherwise 2.
- **Shown by:** every backend and none; host against target for a computed NaN.
- **After:** every NaN sorts after all numbers. The sign bit of a NaN that
  `Mean` returns still differs between processors.
- **Test:** `tests/aggregation_median_nan.rs`.
- **Port:** `03-median-nan.port-for-aggregation-rewrite.patch` is for branch
  `connected/01a2a7a5-5951-7362-ac43-ee10a955abd2` (`fcae2be6`, approved, pull
  request #3014). The rewrite sorts in another way, and its documentation and
  `tests/aggregation_median_order.rs` state the old order, which the port
  changes. If the rewrite lands first, use the port **instead of** patch 3 and
  take the test file from patch 3. `check-patches.sh` then does the same.
- **Changelog:**
  > **`AggregationStrategy::Median` sorts every NaN after all numbers.** Before, a NaN with its sign bit set sorted first, so the same data could give another median on another processor.

### 4. `calculate_nice_range` cuts off data

- **Source:** `src/axes/range.rs:152`, `179`, `217` and `256`. Without a float
  backend the decade is always 1 and the ceiling is a rounding.
- **Smallest call:** `calculate_nice_range(8.0, 41.0, RangeCalculationConfig::default())`.

  | Data | Before | After |
  |---|---|---|
  | 8..41 | 0..40 | 0..50 |
  | 0.008..0.09 | 0..0 | 0..0.1 |
  | 105..190 | 94.5..194.5 | 90..190 |
  | -5..5 | -5.5..4.5 | -5.5..9.5 |

- **Shown by:** `fixed-point`, `integer-math`, `cordic-math` and no backend, on
  host and target alike. The float backends are right and stay as they are.
- **Test:** `tests/axes_nice_range.rs`.
- **Note:** `src/axes/traits.rs` gets the shared helper `nice_multiple`. If the
  tick patch of plan #590 has rewritten `nice_decade_step` by then, keep that
  version and add only the helper.
- **Changelog:**
  > **`calculate_nice_range` no longer cuts off data or returns an empty range under `fixed-point`, `integer-math`, `cordic-math` or with no maths backend:** data 8..41 gave 0..40, and 0.008..0.09 gave 0..0, which an axis `build()` rejects. The limits now match those of the floating-point backends to within `f32` rounding. `calculate_nice_ranges_from_bounds` and `calculate_nice_ranges_separate_config` are fixed with it. Charts whose axes use these limits look different.

### 5. `LinearScale` returns NaN for a huge span

- **Source:** `src/axes/scale.rs:95`, `LinearScale::new`: `max - min` is infinite.
- **Smallest call:** `LinearScale::new(ScaleConfig::new(-f32::MAX, f32::MAX))` is
  accepted, and its results are then `Ok(NaN)`.
- **Shown by:** every backend and none, on host and target alike.
- **After:** `ChartError::InvalidRange`, also for an infinite end.
- **Test:** `tests/axis_scales_span.rs`.
- **Changelog:**
  > **`LinearScale::new` returns `ChartError::InvalidRange` for a range wider than `f32::MAX`.** Before, its results were NaN. `CustomScale::get_ticks` returns the same error.

### 6. `LogarithmicScale` returns NaN for nearly equal ends

- **Source:** `src/axes/scale.rs:192`, `LogarithmicScale::new`: both ends have
  the same `f32` logarithm, so `transform` divides by 0 (line 229).
- **Smallest call:**
  `AxisScale::new(AxisScaleType::Log10, ScaleConfig::new(9.0, 9.0f32.next_up()))`
  is accepted, and `transform(9.0)` then gives `Ok(NaN)`.
- **Shown by:** every backend and none, on host and target alike. Which ends
  share a logarithm depends on the backend, so the test tries 2,000.
- **After:** `ChartError::InvalidRange`.
- **Test:** `tests/axis_scales_log_range.rs`.
- **Changelog:**
  > **`LogarithmicScale::new` returns `ChartError::InvalidRange` when both ends have the same `f32` logarithm.** Before, `transform` returned NaN.

### 7. Gauge comments

- **Source:** `src/chart/gauge.rs:389-390` and `1443-1444`. They say that sine
  and cosine are constants without a maths backend. `Math` has its own
  `core`-only versions by now.
- **Test and changelog:** none, because no code changes. The check only builds it.

### 8. `ClippingRenderer::clip_line` panics or never returns (test only)

- **Source:** `src/render/base.rs:545-576` on `main`.
- **Smallest calls found** (`MIN` and `MAX` are the ends of `i32`):

  | Start | End | Bounds | Release build on `main` |
  |---|---|---|---|
  | (0, 11) | (MIN, 10) | (0, 0), 10 x 10 | panics, line 564 |
  | (0, MIN) | (1, MAX) | (0, 0), 10 x MAX | panics, line 568 |
  | (11, 2^30) | (10, -2^30) | (0, -2^30), 10 x 2^31 | panics, line 572 |
  | (MIN, 0) | (MAX, 1) | (0, 0), MAX x 10 | panics, line 576 |
  | (-1, 10) | (1, MIN) | (0, 0), 10 x 10 | never returns |

  A debug build panics on all five.
- **Shown by:** every backend and none; no maths backend is involved.
- **Fix in review** ("fix: clip lines to the last visible pixel without
  overflow"): it computes in `i64`. It also ends a cut line on the
  last visible pixel instead of one behind it. A patch that was tried against
  this fault before keeps the old edge, so it is not stored here; it would
  conflict with that fix in code and in meaning.
- **Test:** `tests/render_clip_line_extremes.rs` has the five calls, the hang
  with a limit of 10 s, and a comparison with the old formula in `i64` for small
  values. The comparison accepts the old edge and the new one. All six tests pass
  on the fix, in debug and in release. Apply this patch together with the fix or
  after it.
- **Changelog:** the fix has its own line.

### 9. `AnimationFrameRenderer::update` overflows (test only)

- **Source:** `src/render/base.rs:856`, `self.time_accumulator += delta`.
- **Yes, a debug build overflows there through the public API.** The accumulator
  loses one frame per call, so it grows when `update` is called less often than
  the frame rate. It cannot overflow while the clock only runs forward within
  one `u32` range, but it does after the millisecond clock wraps (49.7 days) or
  is set back.
- **Smallest call found:** `AnimationFrameRenderer::new(60)`, then `update` with
  0, `u32::MAX`, 0 and `u32::MAX`. The test uses steps of 10^9 ms, which cross
  the wrap once.
- **Shown by:** every backend and none, only with overflow checks. A release
  build wraps the sum, so missed frames are forgotten.
- **Fix in review:** "fix: keep the frame rate of AnimationFrameRenderer", with
  "fix: lose no step when the clock of AnimationFrameRenderer wraps" for the
  clock wrap.
- **Test:** `tests/render_frame_clock_overflow.rs`; it passes with the fix. Apply
  it together with the fix or after it.
- **Changelog:** the fix has its own lines.
