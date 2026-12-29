# Patches for charts drawn far from the origin or at a target's edge

Tested patches for two of the four faults in [sweep-place.md](../sweep-place.md).
Checked on `main` at `2a1514a` with rustc 1.100.1. `src/**` is not edited here.

| Patch | Fault | Source | Backends | Test |
|---|---|---|---|---|
| [`aa-line-far-from-origin.patch`](aa-line-far-from-origin.patch) | 4: anti-aliased line colours change with the distance from the origin | `src/chart/line.rs:1079` | `floating-point`, the only one with anti-aliasing | [`aa_line_far_from_origin.rs`](aa_line_far_from_origin.rs) |
| [`marker-edges.patch`](marker-edges.patch) | 2: borders and strokes of markers are cut off at the target's edge | `src/chart/scatter.rs:684` | all five | [`marker_edges.rs`](marker_edges.rs) |

```sh
./check.sh      # needs TMPDIR; about 40 s on 4 cores
```

`check.sh` applies the patches to a scratch copy of the library and runs the tests
without and with them. It exits with 0 if each fault shows without its patch and is
gone with it. Once a fix has landed the patch no longer applies and it exits with 1:
delete the patch then.

To land one, apply the patch, copy its test to `tests/`, and use the commit message
below. The patches are independent of each other and change no public API.

## The line patch

The positions are computed relative to the viewport, and `translated` moves them to
their place. This is the patch of `sweep-place.md` with one addition: there a target
whose first pixel is at the end of the `i32` range, for example at `i32::MIN`, made
`translated` panic with overflow checks on. `main` does not panic there. The patch
draws such a target as before (`target_at_the_ends_of_i32_does_not_panic`).

Cost, from `scripts/stack_usage.sh` (QEMU, Cortex-M33): 40 to 64 bytes more peak stack
for the anti-aliased and smoothed line, all frame checksums there unchanged.

| Scenario | Before | After |
|---|---|---|
| `aa_line_bw` | 3768 | 3832 |
| `aa_line_565` | 3776 | 3816 |
| `smooth_line_bw` | 4140 | 4180 |
| `smooth_line_565` | 4436 | 4476 |

### Changed baselines

Three hashes of `aa_line_rgb565` in `tests/aa_clipped_targets.rs`, all in the patch:

| View | Old | New |
|---|---|---|
| plain | `0x7b97dcf7e0136f0d` | `0xb866b3d8a1d24275` |
| clipped | `0xeaca9c4d49239165` | `0x1ef8fca152a3d25d` |
| translated | `0x6e074db6a6f6d9c5` | `0x0f0b940931be350d` |

No other test of `cargo test` or `cargo test --all-features` changes.

**Evidence.** The three views show one chart, with its viewport at (-20, -10). In that
whole viewport the old and the new picture differ in **one pixel**, (112, 121), by one
step of red:

| | Red (0 to 31) |
|---|---|
| old | 3 |
| new | 4 |
| the same chart at (0, 0), without and with the patch | 4 |
| exact, 255 * coverage = 28.9838 computed in `f64` | 4 |

`baseline_chart_is_the_unmoved_picture` computes this. It compares all pixels with the
exact coverage too: 34 had a neighbouring colour before, 33 have it now. Those 33 are
the same at (0, 0), so they do not come from the position. They are all one step too
dark, which fits the approximate `sqrt` of `src/render/aa.rs`. This patch leaves it alone.

### With 7e65f85 and 2a2e5b3

Both unmerged commits (`7e65f85` contains `2a2e5b3`) were readable. **The change of
`src/` applies on neither**; the change of the hashes does. `2a2e5b3` adds a condition
to the `if let` above the call, and `7e65f85` puts the call into a loop. `2a2e5b3` also
adds a second call with the same fault, in `draw_smoothed_aa`.

To merge, compute `origin` and `local` before each of the two calls (a shared helper is
shortest), pass `local` to `transform_point_f32` and `&mut target.translated(origin)` as
the target. Tried on both commits: the regression test, `aa_clipped_targets` with the new
hashes and seven other test files for lines, smoothing and markers pass, with no
further baseline changed.

## The marker patch

A marker was skipped if its centre was more than `size / 2` outside the target. The
patch adds the part that is drawn outside that radius: half of the border, and at
least 1 pixel for one side of the 2 pixels wide stroke of `Cross` and `X`.

`marker_edges.rs` draws all 7 shapes in 7 sizes, with borders of 0 to 9 pixels, and
moves a small target over every position around the marker. The picture must be the
full one inside the target. Without the patch `Cross` and `X` fail with no border, and
every shape but `Star`, whose border lies inside, fails with borders of 2 and more.

No stored picture changes.

**Relation to `814908a`.** `sweep-place.md` says that commit adds half of the border to
the radius, and that `Cross` and `X` need one line more. This patch is written for `main`
alone and does both, so land **either** this patch **or** `814908a` with that line.
`814908a` could not be read in this clone, so it was not tried together with this
patch; expect a conflict, because both change the same lines. If `814908a` lands
first, `strokes_are_not_cut_off` is the test that should still fail.

The patch applies to `2a2e5b3` and `7e65f85`.

## The sweep with both patches

`sweep-place/check.sh` in a scratch copy with both patches: PASS with all five backends
on the host and on both emulated processors. Of its known list:

| Entry | With both patches |
|---|---|
| `4 floating-point moved line 8` | passes |
| `4 floating-point moved line 16` | passes |
| `4 floating-point moved smoothed_line 0` | passes |
| `4 floating-point moved smoothed_line 2` | passes |
| `4 floating-point moved smoothed_line 16` | passes |
| `1 * clipped scatter 12` | still fails: fault 1 |
| `3 * moved curve 9` and `28` | still fail: fault 3 |

Fault 2 has no entry there. With 5000 cases it shows ("before" is from
`sweep-place.md`):

| Failed cases | `floating-point` before | with both | `fixed-point` before | with both |
|---|---|---|---|---|
| `clipped scatter` | 215 | 129 | 224 | 129 |
| `moved line` | 378 | 32 | 48 | 48 |
| `moved smoothed_line` | 402 | 69 | 41 | 41 |
| `moved curve` | 98 | 98 | 98 | 98 |

The rest are faults 1 and 3: with stand-ins for their fixes added in the scratch copy
(every connection segment drawn, the fill edge interpolated in integers as in
`7e65f85`), none of the 45 properties failed with these two backends.

## Other checks with both patches and their tests

| Command | Result |
|---|---|
| `cargo test` | 2590 passed, 0 failed, 73 ignored |
| `cargo test --all-features` | 3805 passed, 0 failed, 121 ignored |
| `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| `cargo +1.88.0 check --all-features` | passes |
| `thumbv6m-none-eabi` build with `no_std,basic-charts` | passes |

## Proposed commit messages

For `aa-line-far-from-origin.patch`:

```text
fix: draw anti-aliased lines the same at any distance from the origin

The line was computed in absolute f32 screen positions, which lose the
fraction of a pixel far from the origin. It is now computed relative to
the viewport. A target at the end of the i32 range is drawn as before.

Three hashes of aa_line_rgb565 change: one pixel, by one step of red, to
the exact colour.

Changelog:
- **An anti-aliased line no longer changes with the position of its chart.** The colours of a few edge pixels depended on the distance of the viewport from (0, 0): usually one pixel by one step on a normal display, more from about 100,000 pixels away. Stored pictures of anti-aliased line charts can change by such a pixel.
```

For `marker-edges.patch`:

```text
fix: draw scatter markers that reach into the target from outside

A marker was skipped if its centre was more than half its size outside
the target. Half of the border and one side of the stroke of Cross and X
are drawn further out, so they were cut off.

Changelog:
- **Scatter markers at the edge of a draw target are complete.** The border of a marker, and the stroke of `PointShape::Cross` and `PointShape::X`, were left out if the marker's centre was just outside the target, for example in a partial repaint through `clipped`.
```
