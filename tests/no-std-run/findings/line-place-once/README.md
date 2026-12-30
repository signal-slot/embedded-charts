# Finding: line and curve charts map every inner point to the screen twice

**State:** open, last checked on main at `b5916f6`.
[`line-place-once.patch`](line-place-once.patch) is not applied, because
`src/chart/line.rs` is held by other work.

## Cause

`42378a3` cut line and curve data at the plot area of a fixed range.
Since then `draw_polyline` in `src/chart/line.rs` turns both ends of every
segment into pixels (`Mapping::place`, after a range check of each). An inner
point ends one segment and starts the next, so this is done twice for it.

## The patch

The pixel of a point in range is kept for the segment that starts there. A
segment with both ends in range uses the two kept pixels; any other is cut with
`cut_segment` and mapped as before. No API change, no `alloc`.

The pictures cannot change: `place` only reads the plot area, and the same
segments are drawn.

- A point that is not finite is still `None`, and ends the run.
- A point outside a fixed range has no kept pixel, so its segments go to
  `cut_segment`.
- A segment that crosses the range with both ends outside goes there too.
- `in_range` calls NaN fractions (from an infinite range) in range, before and
  after.

A point in range that draws no segment (between two gaps) is now mapped, which
has no effect on the drawing.

The diff was proposed against `a6d866a`. It applies to `b5916f6` unchanged.

## Results

Measured at `b5916f6` with rustc 1.101.0 (4fe83d837 2026-12-22) and QEMU 8.2.2,
floating-point backend. These are emulated counts and link-time sizes.
**Nothing ran on a board**, and no time was measured.

### Instructions (`scripts/instr_count.sh`)

| Scene | Without | With |
|---|--:|--:|
| `curve16` | 718,500 | **652,100** |
| `lineaxesgridlegend` | 204,750 | **185,100** |
| `dashboard2x2` | 1,082,950 | **1,075,250** |

The other nine scenes do not change, and neither do the fill calls or the
`draw_iter` pixels of any scene.

### Stack, bytes (`scripts/stack_usage.sh`, `scripts/stack_usage_charts.sh`)

No row rises and no frame checksum changes. The rows that fall:

| Row | Without | With |
|---|--:|--:|
| `line32` (both scripts) | 2,676 | 2,660 |
| `smooth_line_565` | 4,140 | 4,132 |
| `errorbars8` | 4,548 | 4,540 |
| `legendaxesgrid` | 4,160 | 4,152 |
| `curvemax` | 6,604 | 6,596 |
| `line32panel` | 2,764 | 2,748 |
| `curve16own` | 5,108 | 5,100 |
| `curve16panel` | 5,196 | 5,188 |
| `dashboard2x2panel` | 5,060 | 5,052 |

`scripts/stack_usage_charts.sh --check` passes with the patch.

### Flash, bytes (`scripts/flash_size_check.sh`)

Each cell is without -> with. The other programs do not change.

| Program | thumbv6m `s` | thumbv6m `z` | thumbv7em `s` | thumbv7em `z` |
|---|--:|--:|--:|--:|
| `line` | 6740 -> 6772 | 6928 -> 7012 | 4352 -> 4340 | 4784 -> 4852 |
| `line-twice` | 31496 -> 31480 | 29760 -> 29860 | 27104 -> 27112 | 25592 -> 25616 |
| `line-bar-pie` | 14596 -> 14636 | 14872 -> 14932 | 11376 -> 11480 | 11992 -> 12032 |
| `scatter` | 5376 | 32392 | 3408 | 28652 -> 28660 |
| `line-gauge` | 20208 -> 20248 | 30764 -> 30912 | 16348 -> 16288 | 26780 -> 26816 |
| `line-scatter` | 9924 -> 9972 | 37652 -> 37700 | 7336 -> 7304 | 33932 -> 34036 |
| `curve` | 33164 -> 33176 | 30768 -> 30872 | 28800 -> 28772 | 26612 -> 26696 |
| `line-axes` | 16516 -> 16564 | 17112 -> 17164 | 13044 -> 13024 | 13560 -> 13584 |

The changes run from -60 to +148 bytes.

### Same draw calls

A scratch test (not kept here) drew 30,000 random `LineChart` and `CurveChart`
cases (lines, smoothed lines, linear, spline and Catmull-Rom curves; widths 0
to 300, area fill, markers, anti-aliasing with all features) and hashed every
call of the draw target in order, with all its arguments. The data held NaN,
infinities, `f32::MAX`, 1e30 and values on and far past the limits; 26,459
cases had a fixed x or y range, and 15,012 could draw such special values.

With all features and with each of the five backends, the result and the call
stream of **every case are the same** without and with the patch. 453 cases
return an error (448 `MemoryFull`, 5 `InsufficientData`), alike on both sides;
none panics.

The comparison notices broken copies of the patched code. Cases that differ:

| Broken copy | All features | Each backend |
|---|--:|--:|
| a kept pixel one row off | 17,824 | 20,350 |
| cut segments not drawn | 11,232 | 12,759 |
| lines joined across gaps | 1,908 | 2,138 |

### Project checks, with the patch

`cargo fmt --check`, clippy with all targets and features (`-D warnings`),
`cargo test` (3,582 passed, 63 ignored), `cargo test --all-features` (5,313
passed, 113 ignored), `cargo +1.88.0 check --all-features` and the
thumbv6m-none-eabi builds with `no_std,basic-charts` and
`no_std,advanced-charts` pass, and so does `cargo test` with
`basic-charts` and each of libm-math, fixed-point, integer-math and
cordic-math.

## With line-direct-fill

[`line-direct-fill.patch`](../line-direct-fill/) changes the lines right after
the ones changed here. **In neither order does the second patch apply with
plain `git apply`**; `git apply --check` refuses it. In both orders
`git apply -C1` (one line of context) accepts it, with no edit by hand:

```sh
git apply <the first patch>
git apply -C1 <the second patch>
```

Both orders give the same files. On that tree `cargo fmt --check`, clippy,
`cargo test` (3,582 passed), `cargo test --all-features` (5,313 passed),
`cargo +1.88.0 check --all-features` and the thumbv6m `no_std,basic-charts`
build pass, and the 30,000 cases above make the same calls as with
`line-direct-fill.patch` alone, under all six configurations. Stack, flash and
instructions of the two together were not measured.

After one of the two has landed, the `check.sh` of the other reports that its
patch does not apply (status 3) until the patch is made again against the new
code. Here, `check.sh` also says when `-C1` still works.

## Applying it

```sh
git apply tests/no-std-run/findings/line-place-once/line-place-once.patch
```

The commit message is at the top of the patch file. Its changelog entry is:

```
Changelog:
- **Line and curve charts draw with fewer instructions.** Each point is mapped to the screen once instead of twice; the pictures are unchanged.
```

When it lands, lower the stored limits of `curve16`, `lineaxesgridlegend` and
`dashboard2x2` if the instruction script has any by then.

## Check

```sh
./check.sh                # OPEN (0), LANDED (0) or STALE (3)
./check.sh --tree <dir>   # another checkout of the library
```

It only tries the patch with `git apply --check`; it does not build or measure.
