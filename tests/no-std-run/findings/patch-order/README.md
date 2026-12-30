# Landing order of the proposed library patches

The checks of the emulator work left patches for `src/` in several places. They
all work together, in the order below. Two of them clash with a branch in
review; their merged versions are stored here.

Checked on `main` at `b0995fb` on 2026-12-26, on the host. The order and the
merged text come from a study on `7e4d971` (agent
`01a2b1b7-f2ac-748a-a76b-bca510519c41`), which also ran the emulator checks. No
board was used.

## Check

```sh
tests/no-std-run/findings/patch-order/check.sh                # about 4 minutes on 4 cores
tests/no-std-run/findings/patch-order/check.sh --apply-only   # seconds, runs no test
```

The script clones the repository into `$TMPDIR` (else `target/`), applies
everything in order, and runs `cargo test` and `cargo test --all-features` there.
Its header lists the arguments.

- **A branch is missing:** it ends with status 2 and names each missing branch.
  A commit that is still in the clone without its branch is not used unless it is
  given, for example `render=ec3fc7c`.
- **A branch was made again:** give the new one, `axes=<ref>`. A branch that moved
  is used at its new tip, with a `note`.
- **A fix is already on the start commit:** it is left out with a `note`, and its
  branch is not needed. The script knows a landed fix by its test file or by a
  line of its code (last column of `steps` in the script). Whether it works is
  decided by the tests.
- **A patch neither applies nor has landed:** status 1, and the step is named.

`docs/CHANGELOG.md` is merged with git's `union` driver in the scratch clone only.

## The order

Branch names are `connected/<id>` on the remote. "Lib" is
[`../library-patches/`](../library-patches/), on `main` since `3586856`.
"Findings" is `tests/no-std-run/findings/` on the named branch.

| # | Step | Commit | Stored in | Needs |
|---|---|---|---|---|
| 1 | Axes branch, 12 commits | `d9eb3d1` | branch `01a2afd1-562d-746c-8990-806e5741f1bd` | – |
| 2 | Render branch, 15 commits | `ec3fc7c` | branch `01a2b113-d455-75c0-b87c-6b761e5b5f3a` | – |
| 3 | `01-ring-buffer-bounds-zero` | `3586856` | Lib | – |
| 4 | `02-nice-bounds-zero` | `3586856` | Lib | 3 |
| 5 | `03-median-nan` | `3586856` | Lib | – |
| 6 | `04-nice-range-cuts-data` | `3586856` | Lib | – |
| 7 | `nice-range-f32-ends` | `66995a1` | Findings `nice-range-float/`, branch `01a2b17d-0ba2-72ed-8e4a-ab17eff7cd1e` | 6 |
| 8 | `05-linear-scale-span` | `3586856` | Lib | – |
| 9 | `06-log-scale-same-logarithm` | `3586856` | Lib | – |
| 10 | `07-gauge-comments` | `3586856` | Lib | – |
| 11 | `08-clip-line-test-only` | `3586856` | Lib | 2, for the fix |
| 12 | `09-frame-clock-test-only` | `3586856` | Lib | 2, for the fix |
| 13 | `legend-text-colour` | `4b51d66` | Findings `label-colour/`, branch `01a2b17d-1419-7535-bb2b-ad697619df59` | – |
| 14 | Cortex-M0 line drawing | `3f8f4ef` | [`../../platform/README.md`](../../platform/README.md), "Proposed patch" | – |
| 15 | `maths-accuracy`, F1 to F7 | `8e6cd84` | Findings `maths-accuracy/README.md`, branch `01a2b11d-8a53-73e6-9d58-5f53e8f5a7e9` | – |
| 16 | `tick-steps`, **merged** | original `949b807` | [tick-steps.on-axes-branch.patch](tick-steps.on-axes-branch.patch); its test is in Findings `tick-steps/`, branch `01a2b17d-0377-7192-ac42-238b6473772e` | 1 |
| 17 | `axis-label-colour`, **merged** | original `4b51d66` | [axis-label-colour.on-axes-branch.patch](axis-label-colour.on-axes-branch.patch) | 1 |
| 18 | `frame-timer`, test only | `0eca9c1` | Findings `frame-timer/`, branch `01a2b0e4-74e3-7752-969b-ba47ef882cf4` | 2, for the fix |
| 19 | `draw_grid` with zero spacing, test only | `b10228d` | [`../library-faults/draw_grid_zero_spacing.rs`](../library-faults/draw_grid_zero_spacing.rs) | 2, for the fix |

Steps 16 and 17 apply in either order, and also directly on `main` with step 1.

## Clashes

| Patch | Clashes with | Place | Resolution |
|---|---|---|---|
| `tick-steps` | `74ffd8e` (axes) | `LogTickGenerator::generate_ticks`, `src/axes/ticks.rs` | Merged here. The branch's limit of 150 powers either way and its early `break` stay. Limits and powers below 1 use the patch's `inverse_power`. |
| `axis-label-colour` | `60b7aa4` (axes) | `draw_label`, `src/axes/linear.rs` | Merged here. The branch's off-screen check moves into the patch's helper `draw_colored_label`, so `LinearAxis` and direct `draw_label` calls both have it. |
| `frame-timer` | `b358eb2`, `91ce868` (render) | `AnimationFrameRenderer::update` | The branch already saturates. Only the test is taken. |
| `draw_grid` patch in [`../library-faults.md`](../library-faults.md) | `e951026`, `ba3e360` (render) | `ChartRenderer::draw_grid` | The branch also clips. Only the test is taken. |

If steps 16 or 17 have to land **before** the axes branch, use the original
patches; the axes branch then needs the same resolution.

Not in the order, but known to touch the same code:

- **Legend:** `1ee5502`, in review, fixes the same fault as step 13. Take only one.
  The README of step 13 prefers `1ee5502`. The script accepts either: with
  `1ee5502` on the start commit, it leaves step 13 out, and all tests of the
  other steps pass.
- **Aggregation rewrite** `fcae2be6`: if it lands first, step 5 needs
  `03-median-nan.port-for-aggregation-rewrite.patch` from Lib. The script does
  this by itself.
- **Maths** `46ac2bb`, in review: step 15 applies on it, but then one test and one
  comment must change; see the README of step 15.

## Results

On `b0995fb` with everything applied:

| Check | Result |
|---|---|
| `cargo test` | 2,578 passed, 0 failed, 62 ignored |
| `cargo test --all-features` | 3,734 passed, 0 failed, 91 ignored |
| Tests of the axes branch and of steps 6 to 9, 13, 16 and 17, on each of the five maths backends alone | all pass |
| `cargo fmt --check`, clippy with all targets and features, `cargo +1.88.0 check --all-features`, `thumbv6m-none-eabi` build with `no_std,basic-charts` | pass |

The script runs only the first two rows. They use `floating-point`, so they
cannot show faults of the other backends. For those, use `--keep` and run in the
tree that it names, once per backend:

```sh
cargo test --no-default-features --features fixed-point,basic-charts,animations \
    --test robustness_axes --test tick_steps --test axis_label_colour \
    --test axes_nice_range --test axes_nice_range_f32_ends \
    --test axis_scales_span --test axis_scales_log_range --test legend_text_colour
```

## Pictures that change

From the study, which drew the first frame of the examples: 15 of 33 change.

| Step | Pictures | Change |
|---|---|---|
| 13, `legend-text-colour` | `bar_chart`, `bubble_chart`, `donut_chart`, `gauge_chart`, `interactive_scatter_demo`, `legend_demo`, `line_chart`, `multi_series_chart`, `multi_series_dashboard`, `pie_chart`, `scatter_chart`, `stacked_bar_chart`, `stacked_line_chart`, `temperature_monitor` | Legend labels go from black to dark grey, the colour that `LegendStyle::professional()` sets. The README of the patch does not list these. |
| 2, render branch | `gradient_showcase` | Two gradients no longer spill 1 or 2 pixels over their edge. |

Programs can also see:

- Step 6: other axis limits, if they come from `calculate_nice_range` without a
  floating-point backend.
- Step 15: a bubble of value -0.0 at the smallest size, not the largest.
- Step 16: more ticks, labels and grid lines on axes with a tick step below 1.
- Step 17: axis labels in the colour that was set and ignored before.

## Changelog

No patch changes a public signature or adds `alloc`. The branches of steps 1 and
2 bring their own lines.

- **Steps 3 to 6, 8 and 9:** lines in the README of Lib.
- **Steps 7 and 16:** lines in the READMEs next to the original patches.
- **Steps 10 to 12, 18 and 19:** none needed.

Steps 13, 14, 15 and 17 had no line. Drafts:

> **Legend labels use `LegendStyle::text.color`.** The colour was ignored and labels were always black. Legends with the professional style now have dark grey labels.

> **`CortexM0Platform::draw_line_optimized` draws the same pixels as `embedded-graphics`.** Some lines differed by a few pixels.

> **`floating-point`: `Math::sqrt(-0.0)` is -0.0 instead of 2.8e19,** which drew a bubble of value -0.0 at the largest size. `pow` with a negative base, `atan2` near zero, and `sin` and `cos` of large angles are corrected too. `integer-math`: `ceil` is right for the lowest values.

> **Axis labels use `AxisStyle::labels.color`.** The colour was ignored and labels were always black. Default styles still give black labels.

## Open decisions

1. **Labels still cut off the fraction after step 16.** An axis 0..1 has ticks at
   0, 0.5 and 1 but reads "0, 0, 1". `f32::format` in `src/axes/traits.rs` does
   this, and `tests/axes_traits_comprehensive.rs` (lines 31, 32 and 72) pins it.
   `LogTickGenerator` labels every value below 1 "0.1". Best fixed in the same
   release; otherwise add a `Changelog:` entry to the commit message:
   "Labels still show whole numbers only."
2. **Legend colour:** step 13 or `1ee5502`.
3. **Text that stays black:** pie titles and direct `render_entry` and
   `draw_label` calls have no colour setting. The `label-colour` README proposes
   one for pie titles.
4. **NaN and infinite data:** `calculate_nice_range` still returns limits that are
   not finite. The `nice-range-float` README proposes to document that.
5. **Maths faults F8 to F13** stay until `46ac2bb` lands.
