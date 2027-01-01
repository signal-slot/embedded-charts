# Finding: stacked line outlines cost most of what is left after the fill patch

**State:** open, last checked on main at `4cb9c04`.
[`stacked-outline.patch`](stacked-outline.patch) is not applied, because
`src/chart/stacked.rs` belongs to other work.

With [`stacked-fill-runs`](../stacked-fill-runs/README.md) applied, about 73 % of
the instructions of a chart with 3x256 points are the outline and the maths of the
points (from the study below, made at `174ca99`). Each layer point is mapped to
the screen several times, and embedded-graphics' line iterator takes about 38
instructions per outline pixel.

## The patch

- Each column is mapped once per layer. The area, its lower edge and the outline
  share the result.
- `StrokeRuns` walks the outline run by run. It gives the pixels of
  embedded-graphics' `Line` in the same order. A new unit test compares the two.
- The middle line of a steep segment is not sent. The area has already drawn those
  pixels in the same colour.
- A horizontal or vertical outline segment is one `fill_solid`.

The finished pictures are identical. No public API change, no `alloc`, no frame
buffer. `add_to_total` and `max_total` are shared with stacked bars, which also
need fewer instructions.

## Order of the two patches

1. `../stacked-fill-runs/stacked-fill-runs.patch`
2. `stacked-outline.patch`

The second does not apply without the first. It also does not fit the fill patch's
variant that keeps every draw call.

## Results

Instructions of one frame, `scripts/instr_count.sh` at `4cb9c04`, `floating-point`
backend, rustc 1.101.0 (4fe83d837 2026-12-22), QEMU 8.2.2. These are emulated
Cortex-M33 counts, not time. **Nothing ran on a board.**

| `stackedline3x16` (128x64) | Before | Fill patch | Both patches |
|---|--:|--:|--:|
| instructions | 818,600 | 484,450 | **408,300** |
| `fill_solid` calls | 853 | 472 | 472 |
| `draw_iter` pixels | 910 | 910 | **747** |

`stackedbar3x6` goes from 13,450 to 11,150 with both patches.

From the study (connected agent `01a2c8dd-1109-7194-a3b2-73ed8827ad2b`, made at
`174ca99`), not measured again: 320x240, three layers.

| | Fill patch | Both patches |
|---|--:|--:|
| instructions, 16 points | 793,500 | **674,950** |
| instructions, 64 points | 2,038,850 | **1,468,050** |
| instructions, 256 points | 6,812,950 | **4,381,850** |
| `draw_iter` pixels, 256 points | 67,688 | **44,509** |
| draw calls, 256 points | 3,235 | 3,235 |
| stack, `stackedlineinplace` (bytes) | 18,168 | **17,880** |
| flash, thumbv6m, `s` / `z` (bytes) | 8,536 / 8,504 | 8,672 / 8,496 |
| flash, thumbv7em, `s` / `z` (bytes) | 6,260 / 6,164 | 6,068 / 6,060 |

## The changed tests

Fifteen tests fail without an edit. They read how the outline is sent, and that
changes; no pixel of a finished picture does. No pinned picture hash is changed.

| Test file | Why it fails | Change |
|---|---|---|
| `everyday_data.rs` (8 tests) | took the last calls of a layer for its outline | finds the vertices in the drawn pixels of each layer |
| `robustness_stacked.rs` (4) | compared the `draw_iter` pixels with `Line` | compares the finished picture with the area plus `Line` |
| `dashboard_panel_target_charts.rs` (1) | wanted runs in `draw_iter` from straight outlines | expects no `draw_iter` call from them |
| `stacked_line_spans.rs` (2) | took a flat outline for a second fill of the row, and a tall fill for several calls | tells layers apart by colour, counts real calls, limits lowered to the measured values |

The edited `everyday_data.rs` and `robustness_stacked.rs` also pass on the library
with the fill patch alone, so they do not depend on this change.

What was compared at `4cb9c04`, with and without both patches:

- `check.sh all`: the 5,400 random charts of the fill finding, as a 128x96 display
  shows them, in six configurations. None differs.
- With both patches, `cargo test` and `cargo test --all-features` pass.

At `e4406be`, and not repeated since: the same charts, not clipped and with lines
of 1 to 40 px, with each of the five backends. None differed. This used an edited
copy that is not stored.

## Landing it

```sh
git apply tests/no-std-run/findings/stacked-fill-runs/stacked-fill-runs.patch
# commit, then
git apply tests/no-std-run/findings/stacked-outline/stacked-outline.patch
```

The commit message is at the top of the patch file and ends with the `Changelog:`
entry. After landing:

- Update the stacked line figures in `docs/STACK_AND_DRAW_CALLS.md` and
  `tests/instr-count/README.md`.
- Lower the limit of `stackedline3x16` in `tests/instr-count/limits.txt`.
- `check.sh` reports `LANDED`, and this directory can be deleted.

## The fallback

If the order of the drawing must not change yet, there is a smaller version: every
outline pixel is still sent, and after the area as today. At `e4406be` it needed
350,300 instructions for `stackedline3x16`, where both patches needed 305,750 and
the fill patch alone 383,450; from the study, it needs 5,708,100 for 256 points at
320x240. **No test needs an edit** beyond those of the fill patch: the stacked tests
passed with it in all six configurations at `e4406be`.

Apply only the source part (`git apply --include='src/*'`) and change it:

1. In `draw_outline`, replace the whole `let drawn = if … else …;` with

   ```rust
   let mut runs = StrokeRuns::new(start, end, width);
   let pixels = StrokePixels {
       point: start,
       step: runs.major,
       count: 0,
       runs: &mut runs,
   };
   let drawn = target.draw_iter(pixels.map(|point| Pixel(point, color)));
   ```

2. Remove `middle_is_filled` and the import of `axis_line_rect`.
3. In `StrokeRuns::new`, put this after `let delta = end - start;`, and use `length`
   for the field of that name:

   ```rust
   let length = delta.x.abs().max(delta.y.abs()) as u32 + 1;
   // A line without length has no direction and is drawn as a horizontal one.
   let delta = if start == end { Point::new(1, 0) } else { delta };
   ```

4. Remove the `start == end` exception from the new unit test.
5. Remove the `self.draw_outline(top_start, …)` line from the segment loop and add
   this after that loop:

   ```rust
   // Draw the outline for this layer
   let top = |point_idx: usize| {
       let (_, total) = data.totals_at(layer_idx, point_idx);
       Point::new(screen_x(point_idx), screen_y(total))
   };
   let mut start = top(0);
   for point_idx in 1..data_point_count {
       let end = top(point_idx);
       self.draw_outline(start, end, color, target)?;
       start = end;
   }
   ```

The comments that name the skipped middle line and the order then need rewording,
and so does the commit message.

## Check

```sh
./check.sh                  # all features, under a minute on four cores
./check.sh all              # all features and the five backends, a few minutes
./check.sh fixed-point      # one configuration
./check.sh --self-test      # damages the patch in four ways
./check.sh --tree <dir>     # another checkout of the library
```

It copies the library to `${TMPDIR:-target}`, applies the fill patch if it has not
landed and then this one, and runs the library's unit tests and every test file that
uses stacked line data. It also compares the pictures of the random charts in
`../stacked-fill-runs/stacked_fill_frames.rs` before and after. If that directory
has been deleted, it says so and leaves the comparison out.

| Status | Meaning |
|---|---|
| 0 | the tests pass and no picture differs; or the library contains the change already (`LANDED`) |
| 1 | a test fails or a picture differs |
| 2 | wrong usage, or a tool is missing |
| 3 | a patch does not apply, or a build failed |
