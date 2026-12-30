# Finding: stacked line layers are filled row by row, with a 64-bit division per edge

**State:** open, last checked on main at `8499dac`.
[`stacked-fill-runs.patch`](stacked-fill-runs.patch) is not applied, because
`src/chart/stacked.rs` belongs to other work.

`AnimatedStackedLineChart` fills each segment of each layer one row at a time.
In every row `line_intersection_x` divides in 64 bits for each edge, and each
filled row is a `fill_solid` call of its own.

## The patch

- A private struct `Edge` steps an edge from one run of rows with the same column
  to the next with an integer remainder. It replaces `line_intersection_x`.
- Neighbouring rows with the same spans become one `fill_solid` rectangle.
- The diagonal of a segment is only used where opposite edges cross.

The pictures are identical. No public API change, no `alloc`, no frame buffer.
The patch also changes the unit test (`test_line_intersection` becomes
`test_edge_runs`) and three test files that pin the old fills:

| Test file | Change |
|---|---|
| `tests/stacked_line_backends_draw_calls.rs` | `fill_solid_calls` 1145 becomes 348 in five tables |
| `tests/stacked_backends_draw_calls.rs` | `LINES`: 2401 fills become 620 |
| `tests/stacked_line_spans.rs` | the recorder's `fill_solid` accepts fills taller than one row |

The pinned picture hashes do not change.

This patch replaces the earlier idea of doing the edge arithmetic in 32 bits:
`line_intersection_x`, which that idea would speed up, no longer exists.

## Results

Before is main at `8499dac`; after is the same with the patch. rustc 1.101.0
(4fe83d837 2026-12-22), QEMU 8.2.2, `floating-point` backend. Instructions are
emulated Cortex-M33 counts, not time. **Nothing ran on a board.**

### Measured again for this finding

Instructions and fill calls of one frame, three layers:

| Scene | Instructions before | patch | variant | Fill calls before | patch | variant |
|---|--:|--:|--:|--:|--:|--:|
| 16 points, 320x240 | 2,739,350 | **793,500** | 961,650 | 4,169 | **1,327** | 4,169 |
| 64 points, 320x240 | 11,549,100 | **2,038,850** | 2,906,500 | 17,638 | **1,732** | 17,638 |
| 256 points, 320x240 | 47,079,750 | **6,812,950** | 10,535,100 | 71,885 | **2,470** | 71,885 |
| `stackedline3x16` (128x64) | 698,800 | **383,450** | 409,750 | 853 | **472** | 853 |

`stackedline3x16` is the scene of `scripts/instr_count.sh`. The 320x240 scenes
are not in the repository: they were added to `tests/instr-count` in a scratch
copy, with the data pattern of `stackedline3x16`. The counts are multiples of
50, and differ from the study's by at most that.

Stack (`scripts/stack_usage_charts.sh`) and flash (`scripts/flash_size_check.sh`,
program `stacked-line`), in bytes:

| | Before | Patch | Variant |
|---|--:|--:|--:|
| stack, `stackedlineinplace` | 18,184 | **18,168** | 18,176 |
| stack, `stackedline3x16` | 36,756 | 36,756 | 36,756 |
| flash, thumbv6m, `s` | 10,004 | **8,536** | 8,508 |
| flash, thumbv6m, `z` | 9,644 | **8,504** | 8,504 |
| flash, thumbv7em, `s` | 7,772 | **6,260** | 6,264 |
| flash, thumbv7em, `z` | 7,312 | **6,164** | 6,188 |

The picture checksum of both stack rows (`06baf102`) is unchanged.

`check.sh`, over the 5,400 random charts of
[`stacked_fill_frames.rs`](stacked_fill_frames.rs), with all features and with
each of the five backends: no chart is drawn differently, no chart needs more
fill calls, and the total falls from 7,735,457 to 1,343,944. These totals
describe no particular chart. The stacked tests pass in all six configurations
(1,426 with all features, 1,170 to 1,186 with a backend).

### From the study, not measured again

Made at `a6d866a`; `src/chart/stacked.rs` and the three test files did not change
between it and `8499dac`.

- At 256 points the fill was 89.4 % of the 47M instructions: the edge arithmetic
  with its division about half, the rest combining the crossings and drawing each
  row as a styled rectangle.
- With the patch, the instruction counts of the four scenes are the same under
  all five backends.
- At 256 points the fill is now about 1.8M of 6.8M instructions. The rest is the
  outline and the float maths of the points.

## The variant that keeps every draw call

If the number of draw calls must not change yet, fill each held row on its own.
In the patched `draw_filled_quad`, replace the `for (start_x, end_x) in held…`
loop with

```rust
for row in held_top..y {
    for (start_x, end_x) in held.into_iter().flatten() {
        let rect = Rectangle::new(
            Point::new(start_x, row),
            Size::new((end_x - start_x) as u32 + 1, 1),
        );
        target
            .fill_solid(&rect, color)
            .map_err(|_| ChartError::RenderingError)?;
    }
}
```

and apply only the part for `src/` (`git apply --include='src/*'`): **no test
needs an edit.** The doc comment's "are one rectangle" then needs rewording. It
is 78 % cheaper than now at 256 points instead of 86 %, and can be changed to the
merged rectangles later by changing this one loop.

Checked here with `check.sh` (the variant given as `STACKED_FILL_PATCH`): the
tests pass and no chart differs in any configuration. It ends with status 1 only
because the fill calls do not fall (7,735,457 before and after). That the order
and arguments of the calls are those of today was checked by the study; `check.sh`
does not compare the order of fill calls.

## Applying it

```sh
git apply tests/no-std-run/findings/stacked-fill-runs/stacked-fill-runs.patch
```

The commit message is at the top of the patch file. Its changelog entry is:

```
Changelog:
- `AnimatedStackedLineChart` fills its layers with fewer, taller `fill_solid` calls and much less arithmetic; the output is unchanged.
```

When it lands, the stacked line figures of `docs/STACK_AND_DRAW_CALLS.md` and
`tests/instr-count/README.md` are out of date, and the limit of `stackedline3x16`
in `tests/instr-count/limits.txt` can be lowered.

## Check

```sh
./check.sh                  # all features and the five backends, a few minutes
./check.sh floating-point   # one configuration
./check.sh --self-test      # damages the patch in five ways
./check.sh --tree <dir>     # another checkout of the library
```

It copies the library, draws the charts of `stacked_fill_frames.rs`, applies the
patch, runs the library's unit tests and every test file that uses stacked line
data, and draws the charts again. The charts have 1 to 5 layers and up to 256
points: general ones, steep segments, zero-height layers, segments a few pixels
wide, viewports partly outside the target or near ±2^30, crossing edges, and
extreme values including NaN and infinity. Each is compared by the rows its fill
calls write (not clipped), a clipped 128x96 picture and the outline pixels. It
needs `TMPDIR`; it does not run the instruction, stack or flash scripts.

| Status | Meaning |
|---|---|
| 0 | the tests pass, no chart is drawn differently and the fill calls fall; or the library contains the change already (`LANDED`) |
| 1 | one of these is not so |
| 2 | wrong usage, or a tool is missing |
| 3 | the patch does not apply, or a build failed |

The self-test rounds a half the other way on edges that go left, ignores crossing
edges, makes each rectangle one row too high, puts a wrong fill count in a test
(status 1 each), and changes a context line (status 3).
