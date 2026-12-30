# Finding: scatter charts spend instructions and stack that change no pixel

**State:** open, last checked on main at `3d6b662`.
[`scatter-cost.patch`](scatter-cost.patch) is not applied, because
`src/chart/scatter.rs` belongs to other work.

## The patch

All changes are in `src/chart/scatter.rs`. No public API change and no `alloc`.

1. **`CollisionStrategy::None` draws without the collision path.** With detection
   enabled, the chart ran every pairwise check, discarded the results and kept a
   buffer of the accepted points. `draw` now takes the streaming path.
2. **The dash filter divides in 32 bits.** `DashedSegment` did two 64-bit
   divisions for each pixel of a dashed or dotted line. It does them in 32 bits
   when segment length, phase, period and the scaled projection all fit in
   `i32::MAX / 2`, and keeps the 64-bit form otherwise.
3. **Cross markers are two `fill_solid` calls** of the rectangles that
   `axis_line_rect` gives for the two arms, instead of two thick `Line`s drawn
   pixel by pixel. `fill_cross` is `#[inline(never)]`: inlined, it added 48 bytes
   of stack to other scenes (measured by the study below, not repeated).
4. **`floor_mul_div`** (star rows) takes quotient and rest from one 32-bit
   division when `t * factor` fits, instead of the bit-by-bit loop.
5. **`check_collision` returns early** when `dx` or `dy` alone is at least the
   minimum distance.

The patch also changes `tests/dashboard_panel_target_charts.rs`.
`scatter::cross_markers` expects crosses to reach `draw_iter`; without the edit
it fails. The test that replaces it asserts 0 `draw_iter` pixels and two
`fill_solid` calls for each point.

**Collision detection stays quadratic** in the accepted points. Changes 1 and 5
make it cheaper, not faster growing.

## Results

Measured at `3d6b662` with these five changes: Cortex-M33 code on QEMU 8.2.2
(`mps2-an505`, `-icount shift=0`), rustc 1.101.0, `opt-level = "s"`, LTO,
floating-point backend. **Emulated instruction counts, not time; nothing ran on a
board.** The stack is what one `draw` uses, found by painting the stack.

Unless a row says otherwise: 64 points, a 128x64 target that only counts calls,
round markers of size 3, no other option. "Ramp" is `x = i`,
`y = (7 i mod 23) + i / 2`; "spread" is `y = 97 i mod n`; "crowded" is two
corner points and the rest within 6 % of the middle. `min_distance` is 0.

| Scene | Instructions | Stack (B) |
|---|---|---|
| `None`, spread | 317,900 → 109,300 | 4848 → 536 |
| `None`, crowded | 682,600 → 109,300 | 4848 → 536 |
| `None`, crowded, 256 points | 10,055,250 → 437,600 | 4848 → 536 |
| cross, size 8, ramp | 286,400 → 99,150 | 804 → 496 |
| cross, size 32, ramp | 630,450 → 99,150 | 804 → 496 |
| star, size 6, ramp | 254,000 → 170,550 | 436 → 440 |
| star, size 32, ramp | 1,058,250 → 521,000 | 436 → 440 |
| dashed line, width 3, spread | 1,283,850 → 760,750 | 956 → 980 |
| dashed line, width 8, spread, 320x240 | 13,555,600 → 6,666,300 | 956 → 980 |
| `Hide`, spread | 317,900 → 171,200 | 4848 → 4840 |
| `Hide`, spread, 256 points | 3,920,000 → 1,399,950 | 4848 → 4840 |
| no option at all, ramp | 109,100 → 109,300 | 536 → 536 |

Only the cross scenes change their draw calls: 128 `draw_iter` calls (2,304
pixels at size 8, 8,448 at size 32) become 128 `fill_solid` calls.

The scenes were a temporary module in `tests/instr-count` with options chosen at
run time. It is not stored, and `check.sh` does not repeat the measurements.

### Flash

`scripts/flash_size_check.sh`, bytes, without → with the patch. The other
programs do not change.

| Program | v6m `s` | v6m `z` | v7em `s` | v7em `z` |
|---|---|---|---|---|
| `scatter` | 5376 → 5376 | 32,636 → 32,832 | 3408 → 3408 | 28,968 → 29,192 |
| `line-scatter` | 9924 → 9920 | 37,940 → 38,200 | 7336 → 7336 | 34,208 → 34,360 |

## Unchanged pictures

- The study that found these changes (at `174ca99`; `scatter.rs` and the changed
  test are the same at `3d6b662`) drew 30,000 random scatter charts with all
  shapes, borders, lines and collision strategies. Frame hashes were equal before
  and after with each of the five backends. It did not cover anti-aliasing. It
  had one more change applied, in `src/render/base.rs`, which is not part of this
  patch. Not repeated here.
- The collision path gives up with `MemoryFull` after 256 accepted points and the
  streaming path has no limit. `Chart::draw` takes a series of at most 256
  points, so `None` cannot behave differently here.
- With non-finite values in the data, `None` draws the same pixels as detection
  switched off, with solid and dashed connections, both before and after the
  patch (throw-away test, floating-point).

## With the other findings

Checked with `git apply` at `3d6b662`: this patch applies to main, and
[`scatter-collision.patch`](../scatter-collision/scatter-collision.patch) and
[`scatter-square-root.patch`](../size-and-dash/scatter-square-root.patch) apply
before or after it, also both together. **No order is required.**

With all three applied, the `tests/*scatter*.rs` files and
`scatter_square_root_size` were run with each backend. One test fails with every
backend: `a_point_closer_than_the_minimum_distance_is_moved` in
`tests/scatter_collision_distance.rs`, which `scatter-collision.patch` adds. It
fails the same way **without** this patch: it expects a moved marker outside its
small viewport, and since `1fdab1d` moved markers stay inside the plot area.
Its expectation has to be updated when that patch lands.

Landing `scatter-collision.patch` changes which markers collide under
`integer-math`, so instruction counts of collision scenes with that backend
change too. The early return of change 5 stays right: a distance is never
shorter than its longer side.

## Check

```sh
tests/no-std-run/findings/scatter-cost/check.sh [--target-dir <dir>] [<commit>]
```

It applies the patch to a scratch copy of the committed tree, never to the
working tree, runs `tests/*scatter*.rs` and the unit tests of `scatter.rs` with
each of the five backends, and runs `dashboard_panel_target_charts` with all
features. It took under 2 minutes on four cores. Exit status 0 is a pass, 1 a
failed test, 2 wrong usage or a missing tool, 3 a patch that does not apply or a
failed build.

At `3d6b662` it passes: 126 tests in `tests/*scatter*.rs` with
`floating-point` and 125 with each other backend, 10 unit tests with each, and 7
in `dashboard_panel_target_charts`.

To apply by hand:

```sh
git apply tests/no-std-run/findings/scatter-cost/scatter-cost.patch
```

## Suggested commit message

```text
perf: cheaper scatter crosses, stars, dashes and collision checks

CollisionStrategy::None ran every pairwise check and threw the results
away. The dash filter did 64-bit divisions for each pixel, and cross
markers were drawn pixel by pixel. The pictures do not change.

Changelog:
- **Scatter charts need fewer instructions for the same pixels:** star and cross markers, dashed and dotted connections and collision detection. `CollisionStrategy::None` no longer runs the checks, nor needs their 4 KB of stack.
- **Cross markers are drawn with `fill_solid`** instead of `draw_iter`.
```
