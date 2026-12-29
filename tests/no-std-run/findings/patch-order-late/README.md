# Landing order of the later library patches, from step 49

[`../patch-order/`](../patch-order/) stores an older order of the proposed
patches for `src/`; an update to 48 steps is planned there. This directory holds
what comes after those 48 steps: the order from step 49, and the merged texts
that existed only in study reports.

Checked on `main` at `552c253` on 2026-12-27. **All results come from the host
and from emulators, none from a board.** [Step 85](#step-85-line-runs) was added on
2026-12-28; it is checked on `c936dfe`.

## Check

```sh
D=tests/no-std-run/findings/patch-order-late
$D/check.sh --apply-only            # seconds: does the order still apply?
$D/check.sh                         # 4 to 8 minutes on 4 cores: also runs the tests
$D/check.sh --line-stack-after-55   # line-stack in the recommended place
```

The script clones the repository into `$TMPDIR` (else `target/`) and applies
steps 1 to 85 there, one commit per step. Then it runs `cargo fmt --check`,
`cargo test` and `cargo test --all-features`. `--keep` leaves the clone.

Since 2026-12-28 some of the branches are gone, and these commands need more
arguments: see [Which start commit](#which-start-commit).

| Status | Meaning |
|---|---|
| 0 | everything is in the tree, and the tests pass unless `--apply-only` is given |
| 1 | a stored text is damaged, or a step does not apply (the step is named), or a test failed |
| 2 | a branch or a file is missing (each is named), or wrong usage |

- **A branch was made again:** give the new one, for example
  `grid-overflow=origin/connected/<id>`. A branch that moved is used at its new
  tip, with a `note`.
- **A fix is already on the start commit:** its step is skipped with a `note`, and
  its branch is not needed. The script knows a landed fix by a line of its code or
  by its test file (the "sign" column in the script). A fix that landed with other
  text is not recognised; its step then fails and is named.
- **A text here was edited on purpose:** put its new SHA-256 sum in the script.

## Steps 1 to 48

They are in the script, because steps 49 onwards need them. They are the steps of
the report `patches-newest-2`, with two changes:

- **Step 4** is `03-median-nan.port-for-aggregation-rewrite.patch` plus the test of
  `03-median-nan.patch`, because `c2be35f` rewrote the aggregation.
- **Steps 26 and 27** come from `3d5f1d4`, which applies to `main` without the
  gauge diff of that report.

Two tests need a correction after step 48:
[tick_steps.on-tick-labels.patch](tick_steps.on-tick-labels.patch) (steps 15
and 19) and
[line-area-fill-one-pass.on-smooth-fill-holes.patch](line-area-fill-one-pass.on-smooth-fill-holes.patch)
(steps 42 and 43). Each can land together with the later of its two steps.

## The order from step 49

"F" is `tests/no-std-run/findings/`. Branch names are `connected/<id>` on the
remote. "Needs" names what the step's text was written for; other orders were not
tried.

| Step | Patch | Stored in | Commit, branch | Merged text here | Needs |
|---|---|---|---|---|---|
| 49 | `01-aggregation`, **only** `tests/data_path_linear.rs` | F `data-cost/` | `a69b6fc`, `01a2b74d-1469-7592-bc44-9678e5d3d47d` | [01-aggregation.on-aggregation-rewrite.patch](01-aggregation.on-aggregation-rewrite.patch) | `c2be35f`, on `main` |
| 50 | `02-streaming` | F `data-cost/` | same | – | – |
| 51 | `log-ticks` | F `log-ticks/` | `d55b89f`, `01a2b74d-1cf6-75b2-b597-4e952c2d670f` | – | – |
| 52 | `grid-cost`, and `pattern_tests.rs` copied to `src/grid/traits/` | F `grid-cost/` | `0b6eff1`, `01a2b762-1d2a-729e-a93f-f2fc4da6c8ed` | – | 32 |
| 53 | `f64-straight.on-grid-cost` | F `f64-straight/` | `284fd6a`, `01a2b785-6ff0-7312-97c9-5bb4772e83cd` | – | 52 |
| 54 | **left out:** `stack-frames/01` saves no stack on `main` any more | – | – | – | – |
| 55 | `02-sort-rotation` | F `stack-frames/` | `38d738a`, `01a2b850-d63e-757f-9629-224a548314f4` | – | – |
| 56 | `grid-inside-area` | F `small-display/` | `b968053`, `01a2b8d7-a959-745b-a306-21cb7de3be21` | [grid-inside-area.on-grid-cost.patch](grid-inside-area.on-grid-cost.patch) | 52; 74 for the stack limit |
| 57 | `smoothed-line-inside` | F `small-display/` | same | – | 74 for the stack limit |
| 58 | `docs` | F `small-display/` | same | – | – |
| 59 | `line-joints` | F `line-joints/` | `624e6a3`, `01a2b7f7-07c5-75f3-89ca-f440e954086c` | only if 74 is in: [line-joints.on-line-stack.patch](line-joints.on-line-stack.patch) | – |
| 60 | `scatter-joints` | F `line-joints/` | same | – | 59 |
| 61 | `1-scatter-repeated-point` | F `strokes/` | `624e12a`, `01a2b8d7-9c8a-774c-a0ce-6b6e287d7d15` | – | 60 |
| 62 | `2-aa-marker-border` | F `strokes/` | same | – | – |
| 63 | `3-top-right-ticks` | F `strokes/` | same | – | – |
| 64 | `4-axis-corner` | F `strokes/` | same | – | – |
| 65 | `5-line-repeated-point.on-line-joints` | F `strokes/` | same | only if 74 is in: [5-line-repeated-point.on-line-stack.patch](5-line-repeated-point.on-line-stack.patch) and [line-stack.on-repeated-point.patch](line-stack.on-repeated-point.patch) | 59 |
| 66 | `fill-edge` | F `fill-edge/` | `84e5a54`, `01a2b8d7-a5ed-76f2-8daf-ada2953e1b75` | – | 43 |
| 67 | `wide-labels.on-label-colour` | F `wide-labels/` | `31fc3cc`, `01a2b8d5-6051-77eb-8eb7-00856c62b92f` | – | 16, 19, 20 |
| 68 | `pie-cost` | original: F `pie-cost/` | `6da15c2`, `01a2b725-49cf-726a-afac-332d6cdbeb3c` | [pie-cost.on-thin-slices.patch](pie-cost.on-thin-slices.patch), **instead of** the original | 29 |
| 69 | `aa-short-segments`, without its `src/chart/line.rs` part | F `aa-short-segments/` | `c5a8cf2`, `01a2b6f9-fb1e-75cf-9d4c-5cb65a7687cf` | [aa-short-segments.on-place-patches.patch](aa-short-segments.on-place-patches.patch) | 36 |
| 70 | `01-line-point-map` | original: [`../chart-size/`](../chart-size/) | `main` | [01-line-point-map.on-late-order.patch](01-line-point-map.on-late-order.patch), **instead of** the original | 57 |
| 71 | `02-scatter-unused-code` | [`../chart-size/`](../chart-size/) | `main` | [02-scatter-unused-code.on-axis-corner.patch](02-scatter-unused-code.on-axis-corner.patch) | 64 |
| 72 | `01-series-clone-in-place`, `series_clone.rs` | [`../stacked-stack/`](../stacked-stack/) | `main` | – | – |
| 73 | `02-cumulative-in-place`, `stacked_cumulative.rs` | [`../stacked-stack/`](../stacked-stack/) | `main` | – | – |
| **74** | **`line-stack`, better after step 55, see below** | F `line-stack/` | `6e27ca0`, `01a2b84f-43c5-7700-af64-98fafcc19f54` | [line-stack.on-repeated-point.patch](line-stack.on-repeated-point.patch), once 65 is in | – |
| 75 | `01-fixed-minimum` | F `package-deps/` | `aacf354`, `01a2b5f9-efb7-7134-94cd-3f0cecebd44c` | – | – |
| 76 | `02-readme` | F `package-deps/` | same | – | – |
| 77 | `aa-sqrt`, without its parts for three tests; `aa_square_root.rs` | F `aa-sqrt/` | `5e29aeb`, `01a2b8fc-ca79-7073-9489-4a76aee919c0` | [aa-sqrt.on-late-order.patch](aa-sqrt.on-late-order.patch) | 36, 62, 69 |
| 78–84 | `README.md`, `docs-MIGRATION.md`, `src-lib.rs`, `examples-memory_report.rs`, `examples-simple_{bar,line,pie}_chart.rs` | [`../../guide-blocks/patches/`](../../guide-blocks/patches/) | `main` | – | – |
| 85 | `line-runs`, without its parts for three tests; **changes `draw=` checksums, [see below](#step-85-line-runs)** | F `line-runs/` | `0389f4f`, `01a2b963-7081-777a-b33e-274a896a618d` | [line-runs.on-late-order.patch](line-runs.on-late-order.patch) | 74; test counts: 63, 64, 65 |

- **Parts of a patch:** use `git apply --include=<path>` or `--exclude=<path>`.
- **`docs/CHANGELOG.md`** is left out of every patch, because the changelog is
  written from the commit messages. Only the render branch (step 1) brings lines of
  its own into the scratch clone; drop them when landing it.
- **Not in the order:** the two other `guide-blocks` patches (both guides were
  measured again), `library-patches/07` and
  `maths-accuracy/large-angles.not-recommended`.

## Where to land `line-stack`

**Recommended: after step 55, before step 56.** Both places give the same final
tree, but only there does every measured step keep `scripts/stack_usage.sh`
passing. Its limit for `line32` is 3,700 bytes; the budget of the FRDM image is
28,672 bytes.

| After step | `line32`, `line-stack` as step 74 | Script | FRDM | `line32`, `line-stack` after 55 | Script | FRDM |
|---|---:|---|---:|---:|---|---:|
| 55 | 3,676 | 0 | 22,592 | 3,384 (with it) | 0 | 23,068 |
| 56 | **3,724** | **1** | 22,592 | 3,384 | 0 | 23,068 |
| 57 | **3,724** | **1** | 22,592 | 3,384 | 0 | 23,068 |
| 59 | not measured | | | 3,400 | 0 | 26,328 |
| 65 | **3,740** | **1** | 25,808 | 3,392 | 0 | 26,296 |
| 70 | 3,700 | 0 | 26,144 | 3,360 | 0 | 26,624 |
| 74 | 3,360 | 0 | 26,580 | – | | |
| 84 | **3,360** | **0** | **26,580** | **3,360** | **0** | **26,580** |

Stack is the peak on QEMU `mps2-an505`; flash is text + data of the default image
of `hardware/frdm-mcxa153`. The script calls the step "74" in both places. In the
recommended place it takes the three texts named for steps 59 and 65, and it does
so by itself when `line-stack` is already on the start commit.

## The merged texts

Each file says at its top which report it comes from. All five reports could be
read, so no text had to be rebuilt.

| Text | Report | Changed from the report |
|---|---|---|
| `tick_steps.on-tick-labels` | `patches-newest-2`, correction 1 | – |
| `line-area-fill-one-pass.on-smooth-fill-holes` | `patches-newest-2`, correction 2 | – |
| `01-aggregation.on-aggregation-rewrite` | `full-tree-stack`, correction 3 | – |
| `grid-inside-area.on-grid-cost` | `patches-newest-3`, text C | **yes:** `clip_area` of `b968053` has a second argument, the bounds of the target |
| `line-joints.on-line-stack` | `full-tree-stack`, step 59 | – |
| `5-line-repeated-point.on-line-stack` | `full-tree-stack`, step 65 | – |
| `line-stack.on-repeated-point` | `patches-outside`, section 4 (`full-tree-stack`, correction 4, has the same code) | – |
| `pie-cost.on-thin-slices` | `patches-outside`, section 4 | the new hunk is put into the stored patch |
| `aa-short-segments.on-place-patches` | `patches-outside`, section 4 | – |
| `01-line-point-map.on-late-order` | `patches-outside`, section 4 | – |
| `02-scatter-unused-code.on-axis-corner` | `patches-outside`, section 4 | one context line: the `cfg` line of `624e12a` |
| `aa-sqrt.on-late-order` | `patches-outside`, section 4 | written out as a patch from its description |
| `line-runs.on-late-order` | `full-tree-3`, part 2 | – |

Texts of the reports that are **not** needed: A (`c2be35f` replaces it), B
(`b968053` has the values), the gauge diff (`3d5f1d4`), strokes 5 of
`patched-emu-4` (`624e12a`), the fill correction (`fill-edge` has the same code)
and the `cfg` line (`624e12a`).

## Results on the finished tree

rustc 1.100.1, QEMU 8.2.2, all 84 steps on `552c253`:

| Check | Result |
|---|---|
| `cargo fmt --check` | pass |
| clippy with all targets and features, `-D warnings` | pass |
| `cargo +1.88.0 check --all-features` | pass |
| `thumbv6m-none-eabi` build with `no_std,basic-charts` | pass |
| `cargo test` | 2,925 passed, 0 failed, 70 ignored |
| `cargo test --all-features` | 4,302 passed, 0 failed, 118 ignored |
| `floating-point` alone, with `anti-aliasing,smooth-curves` | 4,015 passed, 0 failed |
| `libm-math` alone | 3,764 passed, 0 failed |
| `fixed-point` alone | 3,744 passed, 0 failed |
| `integer-math` alone | 3,752 passed, 0 failed |
| `cordic-math` alone | 3,774 passed, 0 failed |
| `scripts/stack_usage.sh` | exit 0, `line32` 3,360 of 3,700 bytes |
| FRDM default image | 26,580 of 28,672 bytes, 2,092 free |
| `guide-blocks/check.sh` | 39 blocks link, 0 fail |

The script runs only the first row and the two full test suites. For one backend
alone, use `--keep` and run in the tree that it names:

```sh
cargo test --lib --tests --no-default-features --features \
  fixed-point,basic-charts,advanced-charts,heatmap,box-plot,error-bars,interaction,animations,color-support
```

**The overflow of the first grid patch is gone for its known input.**
`grid_queries_never_panic` failed with `Horizontal`, `Pixels(0)`, positions
`[2147483647]`, viewport at (0, 1), size 0 x 2147483647. The same calls with this
input pass on the finished tree with each of the five backends, and panic with the
first version of the patch (`eb9f67e`). The test uses random inputs, so this does
not prove that no other input fails.

## Step 85, `line-runs`

A line one pixel wide goes out as one `fill_solid` call per horizontal or vertical
run, so a display without a frame buffer needs fewer address windows. See
[`../line-runs/`](../line-runs/) for the measurements and the costs.

- **It needs `line-stack` (step 74).** Its `src/` part changes the function that
  `line-stack` adds.
- **The call counts in its tests depend on steps 63 to 65** (the ticks of the top and
  right axis, the axis corner, the repeated point). The stored patch alone has other
  numbers in three test files; the merged text has the numbers of this order.

**It changes the `draw=` checksums of the `hardware/chart-bench` firmware**, which
cover the drawing calls. The picture checksums (`fnv=`) do not change.

- **Do not land it between flashing a board and comparing its output.**
- **Build the firmware and the host reference from the same commit.**
- **Correct the old `draw=` values when it lands,** in
  [`hardware/README.md`](../../../../hardware/README.md) and
  [`hardware/camera-check/render/README.md`](../../../../hardware/camera-check/render/README.md).
  Take the new values from the host reference of that commit; those in the README of
  `line-runs` were measured with `line-stack` alone, not with this order.

### Which start commit

`main` was at `c1330c4` on 2026-12-28.

| Start commit | Steps 1–85 | Tests of the 85-step tree |
|---|---|---|
| `c1330c4` | **step 7 does not apply:** `efd7eef` changed `src/axes/scale.rs`, and says that it supersedes steps 7 and 8 (`library-patches/05` and `06`) | not run |
| `c936dfe`, the parent of `efd7eef` | all apply | **2 tests fail** in `tests/scatter_mutants.rs`, see below |
| `be0bf09`, the parent of `e885a55` | all apply | all pass |

`e885a55` added `tests/scatter_mutants.rs`, after the order was made. Two of its
tests pass at step 48 and fail on the finished tree, with or without step 85. The
order has to deal with them before it can land on a newer `main`:

- `a_line_that_touches_a_corner_draws_the_corner` fails from step 61
  (`1-scatter-repeated-point`): nothing is drawn where `(0, 64)` is expected.
- `anti_aliased_borders_without_width_or_without_fill` fails from step 62
  (`2-aa-marker-border`): pixels of the fill remain under a wide border.

It was not examined whether the steps or the tests are wrong.

Four branches of the order are gone from the remote. Their patch files are on
`main` by now, so name a commit of `main` in their place:

```sh
D=tests/no-std-run/findings/patch-order-late
$D/check.sh be0bf09 axis-large=c1330c4 distance-colours=c1330c4
```

For `552c253` or `a88a8e8`, add `maths-split=c1330c4 size-and-dash=c1330c4` too.

### Results with 85 steps

rustc 1.100.1, QEMU 8.2.2, on `be0bf09`:

| Check | Result |
|---|---|
| `check.sh`: `cargo fmt --check` | pass |
| `check.sh`: `cargo test` | 2,940 passed, 0 failed, 70 ignored |
| `check.sh`: `cargo test --all-features` | 4,317 passed, 0 failed, 118 ignored |
| clippy with all targets and features, `-D warnings` | pass |
| `scripts/stack_usage.sh` | exit 0, `line32` 3,360 of 3,700 bytes |

On `c936dfe`, `cargo test` passes (2,948) and `cargo test --all-features` gives
4,335 passed and the 2 failures above. The other rows of the table for 84 steps,
and the emulator checks, were not run again here; the report `full-tree-3` ran the
emulator checks with `line-runs` on `a88a8e8`.

## When landing

- **README sizes:** step 78 writes flash sizes for two boards that are out of date by
  then (16,808 and 20,208 bytes). On the finished tree `scripts/board_sizes.sh`
  gives 19,556 for `rp2040-st7789` and 24,152 for `stm32f4-ssd1306`. Run it again
  after the last landing and use its figures.
- **`wide-labels/check.sh`** ends with status 5 on this tree although the overlaps
  are gone: step 63 turns the ticks of the right axis outwards, and its settings
  for that axis are older (from `patches-outside`, not repeated here).
- **`fill-cost/check.sh`** ends with status 1 once step 43 is in (from
  `patches-newest-2`, not repeated here).
- **The checks of the other findings** use their own stored patch. Those of the
  patches with a merged text here may report that it does not apply.
