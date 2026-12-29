# Finding: dimmed pixels in anti-aliased lines

**State:** present on main (`b0f978e`). The patches here repair it and are not
applied: `src/**` was held by other plans.

Nothing here ran on a board. "Emulated" is `thumbv6m-none-eabi` (Cortex-M0) code
on QEMU `mps2-an385`, which is a Cortex-M3.

## The fault

With `anti_alias(..)`, a `LineChart` or `CurveChart` whose segments are shorter
than the line is wide has faint or missing pixels. A pixel is shared out only
between a segment and its direct neighbours, so a later segment is blended over
what an earlier one had fully covered.

**Smallest call:** two pixels just above the peak, (59, 14) and (59, 15), are
drawn at 44 % and 0 % instead of 100 %.

```rust
// data: (0, 0), (49, 100), (51, 100), (100, 0) on a plot with 1 px per unit
LineChart::builder().line_width(7).anti_alias(BLACK).build()?
    .draw(&data, &config, viewport, &mut display)?;
```

**Source:** `src/render/aa.rs` lines 276-286, reached from `src/chart/line.rs`
line 1079. Only the `floating-point` backend has anti-aliasing. Host and emulated
pictures are the same, with and without the fault.

## Running the check

```sh
./check.sh            # the current files of this tree
./check.sh d7f8717    # another commit
```

It takes about 50 s on 4 cores and needs `qemu-system-arm` and the Rust target
`thumbv6m-none-eabi`. It copies the library twice, patches one copy, runs the
regression test on both, compares 15 pictures of the host with the emulated ones,
and prints the cost. No checksum is stored.

| Status | Meaning |
|---|---|
| 0 | the fix is already in `src/` |
| 1 | the fault is there, and the patch repairs it (**today**) |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 4 | a program timed out (`RUN_TIMEOUT`, default 120 s) |
| 5 | unexpected: a patch is damaged, does not apply or does not help; a picture differs or is missing; or a step of the script failed |

Tried: a patch file cut short and one with a wrong condition give 5, a time limit
of 1 s gives 4, a tree with the patch gives 0, and two runs at once from one
checkout both give 1.

## Which patch for which tree

| Tree | Patch |
|---|---|
| main (`b0f978e`) | [`aa-short-segments.patch`](aa-short-segments.patch), with its test |
| with the line fixes in review (`d7f8717`) | [`aa-short-segments.on-line-branch.patch`](aa-short-segments.on-line-branch.patch), and the test from the first patch |

```sh
git apply tests/no-std-run/findings/aa-short-segments/aa-short-segments.patch
# or, on the other tree:
git apply tests/no-std-run/findings/aa-short-segments/aa-short-segments.on-line-branch.patch
git apply --include=tests/aa_short_segments.rs \
    tests/no-std-run/findings/aa-short-segments/aa-short-segments.patch
```

**The patch for main:** a new crate-private `draw_aa_points` lets a pixel keep the
largest coverage of any segment. It marks the earlier segments within reach in a
256-bit set and computes their points again when needed, so it has no point
buffer. The public `draw_aa_polyline` and `draw_aa_polyline_iter` draw what they
drew before; the rustdoc of the first now states their limit.

**Relation to `50fce80`** (in review, part of `d7f8717`): it repairs the same
effect, but only for the smoothed `LineChart`, with a buffer of 256 points. The
second patch sends straight lines and curves through that renderer
(`draw_aa_curve`). It does not add the rustdoc note.

The study that found the fault had another text for that tree. It put two such
buffers into one stack frame, so a curve needed 7,372 bytes; the one stored here
needs 5,404 and draws the same pictures.

## Cost

160x120 frame in RAM, plot 140x100, `opt-level = "s"`, LTO, rustc 1.100.1.
Millions of instructions for one `draw`, writing to the frame included. **These
are counts, not times on a board.**

| Picture | Width | Before | After | Ratio | `d7f8717` before | after | Ratio |
|---|---|---|---|---|---|---|---|
| Line, 10 points | 1 | 34.8 | 35.0 | 1.01 | 34.8 | 35.0 | 1.01 |
| | 3 | 50.1 | 50.3 | 1.00 | 50.1 | 50.3 | 1.00 |
| | 8 | 91.2 | 91.6 | 1.00 | 91.2 | 91.6 | 1.00 |
| Line, 100 points | 1 | 98.6 | 126.5 | 1.28 | 98.5 | 114.9 | 1.17 |
| | 3 | 170.6 | 210.2 | 1.23 | 170.6 | 192.5 | 1.13 |
| | 8 | 409.3 | 486.9 | 1.19 | 409.2 | 448.2 | 1.10 |
| Line, 256 points | 1 | 228.5 | 339.2 | 1.48 | 228.5 | 300.7 | 1.32 |
| | 3 | 411.0 | 561.7 | 1.37 | 411.0 | 501.0 | 1.22 |
| | 8 | 1,015.1 | 1,315.5 | 1.30 | 1,015.0 | 1,174.1 | 1.16 |
| Steady signal with one peak, 256 points | 1 | 95.7 | 167.2 | 1.75 | 95.7 | 148.2 | 1.55 |
| | 3 | 192.5 | 326.2 | 1.69 | 192.5 | 275.6 | 1.43 |
| | 8 | 598.1 | 978.7 | 1.64 | 597.9 | 804.6 | 1.35 |
| Curve, 10 points, 73 on the screen | 1 | 36.7 | 42.4 | 1.16 | 36.7 | 40.7 | 1.11 |
| | 3 | 68.6 | 81.3 | 1.19 | 68.5 | 76.1 | 1.11 |
| | 8 | 186.3 | 218.9 | 1.17 | 186.3 | 203.7 | 1.09 |

| Bytes | Before | After | `d7f8717` before | after |
|---|---|---|---|---|
| Peak stack, line of 10 points | 492 | 596 | 492 | 2,796 |
| Peak stack, line of 100 or 256 points | 492 | 612 | 492 | 2,796 |
| Peak stack, curve | 2,980 | 3,116 | 3,188 | 5,404 |
| Flash, image with a line | 40,980 | 41,928 (+948) | 58,324 | 58,920 (+596) |
| Flash, image with a curve | 42,844 | 43,824 (+980) | 63,500 | 64,244 (+744) |

- The peak stack is the same at all three widths. It counts from the call of
  `draw`, without the data and the frame.
- No case is twice as expensive, so no cheaper form was looked for. The most
  expensive one is a steady dense signal: its points lie closest together. On a
  128x64 frame with a plot of 124x60 the largest ratio was 1.77.
- The images also hold the code that prints. Compare the differences. They change
  by some bytes with the directory of the copy.
- **How it is counted:** QEMU runs with `-icount shift=6`, where every instruction
  takes 64 ns of emulated time, and a timer of the machine is read before and
  after. Each image first counts a loop of 200,000 instructions; the result is
  200,002. No plugin is needed.

## Other checks

On scratch copies with the patch, on the host:

| | main | `d7f8717` |
|---|---|---|
| Regression test, 3 tests | fail before, pass after | fail before, pass after |
| `cargo test` | 2,598 passed, 0 failed, 72 ignored | not run |
| `cargo test --all-features` | 3,814 passed, 0 failed, 120 ignored | 3,819 passed, 0 failed, 131 ignored |
| clippy `-D warnings`: all targets and features; `anti-aliasing` without `line` | pass | pass |
| `cargo fmt --check` | pass | pass |
| `cargo +1.88.0 check --all-features`; `thumbv6m-none-eabi` build with `no_std,basic-charts` | pass | not run |

No stored picture or other baseline had to change. The patches were not tried
together with the other proposed ones (`../patch-order/`).

## Proposed commit message

```text
fix: keep anti-aliased lines at full strength where points are close

A pixel was shared out only between a segment and its direct neighbours. Where
segments are shorter than the line is wide, a later one was blended over what
an earlier one had fully covered, and the line had faint or missing pixels.
Every pixel now keeps the largest coverage of any segment.

The public draw_aa_polyline and draw_aa_polyline_iter draw as before.

Changelog:
- **Anti-aliased lines keep their full strength where points are close together.** With `anti_alias(..)`, a `LineChart` or `CurveChart` whose segments are shorter than the line is wide had faint or missing pixels, because a later segment was blended over an earlier one.
```
