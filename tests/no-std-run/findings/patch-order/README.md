# Landing order of the proposed library patches

The checks of the emulator work left patches for `src/` in several places. This
directory holds the order in which steps 1 to 48 work together, and the merged
text of the patches that do not apply as they are stored.

Checked on `main` at `8e94011` on 2027-01-01 with rustc 1.101.0, on the host.
**Nothing here is verified on hardware.** Image sizes are those of linked files;
stack figures come from QEMU.

Of the 48 steps, 23 are open and apply (some only add a test), 24 have landed
and one (27) is held. 29 counts as landed: only its test is still to add. Step
44a is `fill-edge`, which came later.
The steps after 48 are in [`../patch-order-late/`](../patch-order-late/), which
still starts from an older `main`.

## Check

```sh
tests/no-std-run/findings/patch-order/check.sh                # 5 to 7 minutes on 4 cores
tests/no-std-run/findings/patch-order/check.sh --apply-only   # seconds, runs no test
```

The script clones the repository into `$TMPDIR` (else `target/`), applies every
open step in order, one commit per step, and runs `cargo fmt --check`,
`cargo test` and `cargo test --all-features` there. `--keep` leaves the tree.

- **A step has landed:** it is left out with a `note`. The script knows a landed
  fix by a test file or a line of code (last column of `steps`).
- **A landed fix is gone again:** status 1.
- **A stored patch is damaged:** status 1. The script has the SHA-256 of every
  file that it uses, also of those in other directories, because damage in an
  added line would still apply. After an intended edit, put in the new sum.
- **A patch neither applies nor has landed:** status 1, and the step is named.
- **A file is missing:** status 2.

All patches leave out `docs/CHANGELOG.md`: put their lines in the commit message.

## Open steps, in order

"As stored" is the patch in its own directory. "Merged" is a text of this
directory, used instead of the patch; "+" is a correction on top of it.
Directories are below [`..`](..); "lib" is `library-patches/`.

| # | Step | Text to land | What it changes elsewhere when it lands |
|---|---|---|---|
| 3 | `lib/02-nice-bounds-zero` | merged: [02-nice-bounds-zero.with-helpers.patch](02-nice-bounds-zero.with-helpers.patch) | `lib/README.md`, `lib/check-patches.sh` |
| 4 | `lib/03-median-nan` | `lib/03-median-nan.port-for-aggregation-rewrite.patch`, and `tests/` of `lib/03-median-nan.patch` | `lib/` as above; `tests/aggregation_median_order.rs` (in the patch) |
| 9 | `lib/08-clip-line-test-only` | as stored; test only, the fault is fixed | `lib/` as above |
| 10 | `lib/09-frame-clock-test-only` | as stored; test only, the fault is fixed | `lib/` as above |
| 11 | Cortex-M0 line drawing | the `diff` block of [`../../platform/README.md`](../../platform/README.md) | the finding in that README, "lines of `CortexM0Platform`" |
| 12 | `maths-accuracy/atan2-pow-ceil` | as stored + [atan2-pow-ceil.on-atan2-docs.patch](atan2-pow-ceil.on-atan2-docs.patch) | `maths-accuracy/check.sh` prints F2 to F5 and F7 as `GONE`: take them off its README |
| 13 | `maths-accuracy/sqrt-zero` | as stored | the same for F1 |
| 15 | `tick-steps/tick_steps.rs` | as stored + [tick_steps.on-tick-labels.patch](tick_steps.on-tick-labels.patch) (correction 1); test only | – |
| 17 | `frame-timer/frame-timer` | `tests/` of it; test only, the fault is fixed | – |
| 18 | `library-faults/draw_grid_zero_spacing.rs` | as stored; test only, the fault is fixed | – |
| 26 | `gauge-edges/01-round-ends` | merged: [01-round-ends.on-segment-calls.patch](01-round-ends.on-segment-calls.patch) | `gauge-edges/check.sh` stays at status 5 (its patches no longer apply); with 28, the gauge row of `small-range` for y |
| 28 | `thin-slices/gauge` | as stored | `thin-slices/check.sh` goes from 1 to 0 |
| 29 | `thin-slices/pie`, the test | `tests/` of `thin-slices/pie-after-close-wheel.patch`; the fix is `2782b4bd` | – |
| 30, 33 | `size-and-dash/scatter-square-root` with its test | as stored + [scatter_square_root_size.on-clipped-markers.patch](scatter_square_root_size.on-clipped-markers.patch) | `scatter-size-sqrt` rows of `small-range`; `size-and-dash/check.sh` finds no size difference |
| 36, 38 | `place-patches/aa-line-far-from-origin` with its test | merged: [aa-line-far-from-origin.on-smoothed-aa.patch](aa-line-far-from-origin.on-smoothed-aa.patch) | `known` entries of `../../sweep-place` and `../sweep-place.md` for anti-aliased lines with `floating-point` |
| 37, 39 | `place-patches/marker-edges` with its test | merged: [marker-edges.on-border-reach.patch](marker-edges.on-border-reach.patch); `6e079e5` landed the border part, this is the rest | `../sweep-place.md` |
| 42 | `fill-cost/line-area-fill-one-pass` | merged: [line-area-fill-one-pass.on-column-top.patch](line-area-fill-one-pass.on-column-top.patch), and `tests/` of the original | `fill-cost/check.sh` stays at status 1 (its patch does not apply) |
| 43, 44 | `smooth-fill-holes`, needs 42 | merged: [on-fill-cost.on-column-top.patch](on-fill-cost.on-column-top.patch) + [line-area-fill-one-pass.on-smooth-fill-holes.patch](line-area-fill-one-pass.on-smooth-fill-holes.patch) (correction 2), and `tests/` of `fill-from-the-top.patch` | `smooth-fill-holes/check.sh` goes from 1 to 0 |
| 44a | `fill-edge/fill-edge`, the test | `tests/area_fill_place.rs` of it; the fix is `aa2ffd0` | – |
| 47 | `scatter-collision/scatter-collision` | as stored + [scatter-collision.on-offset-inside.patch](scatter-collision.on-offset-inside.patch) | `scatter-collision/check.sh` with `integer-math` goes from 1 to 0 |
| 48 | `radial-halfway/radial-halfway` | as stored | `radial-halfway/check.sh` goes from 1 to 0 |

The statuses were measured by running those scripts on `8e94011` and on the full
tree: `maths-accuracy` with `floating-point` and `integer-math`,
`radial-halfway` with `floating-point`, the others in full. The
`sweep-place` entries were read, not run.

**Land together:** 15 with its correction; 30 and 33 with their correction;
36 and 38; 37 and 39; 43 and 44 with correction 2. Each row of the table is one
commit in the script. On `fa11ac4` the tests of the tree compiled after each
one. The full test runs were made at the end only.

## Landed steps

| # | Step | On `main` as |
|---|---|---|
| 1 | render branch | `3af1191` to `144bbc7`, 14 commits. Two dependency commits of its CI files were left out: `main` has its own |
| 2 | `lib/01-ring-buffer-bounds-zero` | `1097ac3`, **another rule**: a bound of zero is always +0.0. Two of the three tests of the patch expect -0.0 to +0.0 |
| 5 | `lib/04-nice-range-cuts-data` | `a3fa701` |
| 6 | `nice-range-float/nice-range-f32-ends` | `c14c661` |
| 7, 8 | `lib/05`, `lib/06` | `efd7eef`; the patch files are gone from `main` |
| 14 | `tick-steps` | `dc5cd0b` |
| 16 | `label-colour/axis-label-colour` | `6f7841f` |
| 19, 20 | `tick-labels` | `dc5cd0b`, `3bc4ca5`, `28c8d2f`, **other label texts**: for example "0.002", not "2.0e-3" |
| 21 | `grid-ticks` | `9d388c2` |
| 22, 23 | `axis-large` | `28c8d2f`, **other label texts** |
| 24 | `single-tick/1-two-ticks` | `c6a1814` |
| 25 | `single-tick/2-exact-ticks` | `28c8d2f`, `c14c661`, **other values** in two of its four tests |
| 29 | `thin-slices/pie`, the fix | `2782b4bd`, **another rule**: such a slice is not drawn; the patch drew the pixels on its start edge. The test of the patch passes with all five backends |
| 31, 34 | `size-and-dash/error-bar-ends` | `8be31e0` |
| 32, 35 | `size-and-dash/grid-pattern-period` | `5a7832d` |
| 40 | `legend-stack` | `b98f854` |
| 41 | `pie-title-size` | `de13685` |
| 44a | `fill-edge`, the fix | `aa2ffd0` |
| 45 | `distance-colours` | `108c300`, `4def2aa` |
| 46 | `ring-push` | `b19d658` |

Where `main` chose another rule or text, `main` wins and the tests of the old
patch are not added. Nothing here says which of the two is better.

The merged texts for steps 14 and 16 that this directory had are removed: no step
uses them. Some READMEs still link to them, and two scripts name the one for
step 16: `../patch-order-late/check.sh`, which stopped with status 2 before, and
`../wide-labels/check.sh` with its option for the label colour, which has landed.

## Not in the order

- **27, `gauge-edges/02-cached-ring.patch`: held.** It does not apply, on top of
  the merged step 26 either: later commits rewrote the segment code that it
  deletes. It has to be made again, and first the maintainer has to decide
  whether gauges may stop looking like those of 0.4.0. No later step needs it.
- **`lib/07-gauge-comments`:** was in an older order, not in these 48 steps. It
  no longer applies.

Every other patch could be obtained; all of them are on `main`.

## What was merged

- **3:** the patch uses `min_f32` and `max_f32`, which came with step 2. The text
  brings them and their test.
- **12:** `main` documents and pins NaN for `atan2(0, 0)` with `floating-point`.
  The patch gives 0, so the comment and `tests/math_atan2_accuracy.rs` change.
- **26:** same change of the source. Tests written since pin the segments with
  cut ends: the reference drawing in `tests/gauge_raster_mutants.rs` rounds now,
  and some bounds on calls and repeated writes go up. The largest: a full circle
  of radius 100 with six zones writes 475 pixels twice, not 216. Two tuned rings
  need up to 3 calls more than the fewest possible.
- **30:** `8e94011` cuts markers off at the viewport. The test measures whole
  markers, so its chart has wider margins now.
- **36:** `draw_smoothed_aa` is newer than the patch and is not changed. It
  probably has the same fault far from the origin; not checked.
- **42, 43:** the fill edge comes from `FillArea::column_top` now, and the
  anti-aliased line asks which row a column is filled from. Both use the same
  rule. The model and eight pins of `tests/area_fill_unsorted_baseline.rs` go
  from the first segment to the highest one.
- **47:** `1fdab1d` keeps a moved marker inside the plot area; one expected
  position follows.

**Left as it is in step 43:** where a line rises in a vertical step, the column
of that step is filled from the end of the segment before it, not from the top
of the step. `main` does the same.

## Size of the FRDM image

Default image of `hardware/frdm-mcxa153`, text + data, against its limit of
28,672 bytes:

| Tree | as it is | with the code of 41 taken out |
|---|---|---|
| `8e94011` | 24,268 | 24,904 |
| + 13 | 24,268 | 24,908 |
| all steps | **24,268** | 24,908 |

29 is in all rows, because its fix is on `main`. On `fa11ac4`, before that, the
pie patch of 29 added 116 bytes.

**The place of 41 no longer matters.** `pie-title-size` had to come before
`sqrt-zero` (13) and `thin-slices/pie` (29) while the image was close to the
limit: 28,660 bytes before `f06b3fe` made the benchmark firmware smaller. It has
landed, so it is before both. Without it the largest image would still be 3,764
bytes under the limit. The full order leaves 4,404 bytes.

The `shield` image, which has no limit, has 30,384 bytes with and without the
steps.

## Results on the full tree

| Check | Result |
|---|---|
| `cargo test` | 3,795 passed, 0 failed, 45 ignored |
| `cargo test --all-features` | 5,612 passed, 0 failed, 86 ignored |
| `libm-math`, `fixed-point`, `integer-math`, `cordic-math`, each alone with all chart features | 4,988 / 5,010 / 4,995 / 5,029 passed, 0 failed |
| `cargo fmt --check`, clippy with all targets and features and `-D warnings`, `cargo +1.88.0 check --all-features`, `thumbv6m-none-eabi` build with `no_std,basic-charts` | pass |
| `scripts/stack_usage.sh` (QEMU `mps2-an505`) | pass, frame hashes unchanged; `line32` and `pie5` unchanged, smoothed lines +56 bytes, anti-aliased lines +88 to +96 |

The script runs only the first two rows and `cargo fmt --check`. For the other
backends use `--keep` and run in the tree that it names, once per backend:

```sh
cargo test --lib --tests --no-default-features --features \
    fixed-point,basic-charts,advanced-charts,heatmap,box-plot,error-bars,interaction,animations,color-support
```
