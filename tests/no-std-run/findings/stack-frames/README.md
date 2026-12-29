# Finding: stack taken by the rotation of series sorting

**State:** open on main (`0eebc79`).
[`02-sort-rotation.patch`](02-sort-rotation.patch) is not applied: `src/` is held
by other work.

The patch cuts about two thirds of the stack of `sort_by_x` and `sort_by_y` for
more than 16 points: 1,204 of 1,868 bytes on thumbv6m for 256 random points,
with every backend. It costs no instructions, and at most 72 bytes of flash
(riscv32imac; thumbv6m saves 8).

This finding had a second patch, `01-fixed-point-conversions.patch`. Main no
longer needs it; see [Patch 01, removed](#patch-01-removed).

**These are emulator results, not on-board results.** thumbv6m code runs on QEMU
`mps2-an385`, a Cortex-M3, and riscv32imac code on QEMU's `virt` machine.
Instruction counts are not times.

## The cause

`merge_in_place` (`src/data/series.rs:310`) calls `slice::rotate_left` (line 333)
and then itself (lines 335 and 336). `core` rotates short slices through a local
buffer of 32 words (`BufType` in `library/core/src/slice/rotate.rs`), 128 bytes
here. Inlined, it is in the frame of every level of the recursion: 200 bytes on
thumbv6m and 192 on riscv32imac. With the rotation in an `#[inline(never)]`
helper, a level takes 40 and 48 bytes, and the buffer exists once. (The frame
sizes were read at `c81a734`; `series.rs` has not changed since.)

## Stack

Peak in bytes of `sort_by_x` on a series of `IntPoint` that the caller holds. The
last row also has the series, 2,060 bytes, on the stack.

| Operation | thumbv6m | patched | riscv32imac | patched |
|---|--:|--:|--:|--:|
| 16 points, any order (insertion sort) | 60 | 60 | 8 | 8 |
| 64 random | 1,276 | 560 | 1,028 | 420 |
| 64 sorted | 1,468 | 348 | 1,220 | 340 |
| 64 reversed | 1,276 | 576 | 1,028 | 420 |
| 256 random | 1,868 | 664 | 1,604 | 548 |
| 256 sorted | 1,868 | 428 | 1,604 | 436 |
| 256 reversed | 1,676 | 656 | 1,412 | 516 |
| 256 reversed, with the series | 3,812 | 2,792 | 3,524 | 2,628 |

All five backends give these values. `sort_by_y` uses the same functions; it was
not measured on its own.

**Method.** An assembly routine paints 64 KiB below the stack pointer, calls the
operation and looks for the deepest changed word. A probe that writes one word
4 to 40,000 bytes down is reported exactly, and a function with a 1 KiB array as
1,024 to 1,152 bytes. Space that is reserved but never written is not counted.

**Compiler:** rustc 1.100.1 (20ddd0171, 2026-11-25), LLVM 23.1.5, `opt-level = "s"`,
fat LTO, `codegen-units = 1`, `panic = "abort"`. Values depend on it; compare only
builds with the same settings.

## Instructions

thumbv6m on `mps2-an385`, `fixed-point`, for the sort call alone. SysTick under
`-icount shift=0` ticks every 40 instructions, so a difference of 40 or 80 is
none. Loops of 2,000, 200,000 and 20,000,000 instructions are counted to within
that.

| `sort_by_x` | before | patched | |
|---|--:|--:|--:|
| 16 random / sorted / reversed | 1,320 / 440 / 1,960 | the same | 0.0 % |
| 64 random | 45,880 | 44,840 | -2.3 % |
| 64 sorted | 14,240 | 13,920 | -2.2 % |
| 64 reversed | 41,200 | 40,560 | -1.6 % |
| 256 random | 290,520 | 285,080 | -1.9 % |
| 256 sorted | 61,480 | 60,360 | -1.8 % |
| 256 reversed | 203,400 | 200,640 | -1.4 % |

## Flash

Code, constants and initialised data of `size_sort`, a small image with one
`sort_by_x`, in bytes. The same with all five backends.

| thumbv6m | patched | riscv32imac | patched |
|--:|--:|--:|--:|
| 6,368 | 6,360 (-8) | 5,126 | 5,198 (+72) |

## Nothing else changes

12,000 seeded series of 0 to 256 points, half of them with many equal x, give the
same order on the host, on thumbv6m and on riscv32imac, with and without the
patch, with all five backends.

6,000 series with `i32` x and 4,000 with NaN, `-0.0` and `0.0` in x, ordered by
`f32::total_cmp`, are in the order of the stable sort of the standard library.
`Point2D` cannot be sorted by x, because `f32` is not `Ord`; so NaN needs an x
type of the user's own. If that type calls NaN equal to everything, its order is
not valid and no result is right: 2,000 such series are only compared with the
result before the patch, and are the same.

The 90 scenarios of [`../../an385`](../../an385/) and
[`../../riscv-virt`](../../riscv-virt/) also give the same lines with the patch as
without, with all five backends, on main `0eebc79`.

## Library tests with the patch

In a copy of main `0eebc79` with the patch, all pass:

| Check | Result |
|---|---|
| `cargo test` | 2,610 passed |
| `cargo test --all-features` | 3,828 passed |
| tests with `fixed-point` as the only backend (1) | 3,510 passed |
| clippy with `-D warnings`: `--all-targets --all-features`, and (1) | pass |
| `cargo fmt --check` | pass |
| `cargo +1.88.0 check --all-features` | pass |
| thumbv6m-none-eabi build with `no_std,basic-charts` | pass |

(1) `--no-default-features --features fixed-point,basic-charts,advanced-charts,heatmap,box-plot,error-bars,interaction,animations,color-support`.

## Patch 01, removed

**What it was.** With `fixed-point`, `to_number` and `from_number` of
`impl NumericConversion<f32> for f32` are software conversions. Inlined 28 times
into `LineView::transform_point`, they gave it a frame of 576 bytes on thumbv6m
and 944 on riscv32imac. The patch kept the two functions out of line with that
backend.

**What made it unnecessary.** Commit `dabf2bb`, "fix: map line chart data to
pixels in f32 on every math backend", takes the line chart's data past `Number`,
so those conversions are gone from `transform_point`. Run on `dabf2bb^`, the
check of that time measured the patch's saving in full; on `dabf2bb` it measured
none.

**Numbers** on main `0eebc79`, `fixed-point`, the only backend the patch changed.
Peak stack in bytes:

| Operation | thumbv6m | with 01 | riscv32imac | with 01 |
|---|--:|--:|--:|--:|
| `line_32` | 3,892 | 3,892 | 3,768 | 3,768 |
| `line_32_smoothed` | 4,364 | 4,364 | 4,184 | 4,184 |
| `curve_16` | 6,220 | 6,220 | 6,088 | 6,088 |
| `gauge_3_zones` | 2,172 | 2,188 | 2,008 | 2,008 |
| `scatter_32` | 3,724 | 3,724 | 3,648 | 3,648 |
| `error_bars_8`, over a line | 4,500 | 4,500 | 4,328 | 4,328 |

No chart saves anything. The instruction counts are the same but for the gauge
(5,772,480 to 5,798,560, +0.5 %) and scatter (+40, one tick). An image with one
line chart goes from 29,520 to 29,508 bytes of flash on thumbv6m and from 37,822
to 37,762 on riscv32imac. With cargo's default of 16 codegen units no chart saves
stack either (the gauge again takes 16 bytes more on thumbv6m).

These numbers cannot be repeated with this directory any more. The patch and the
chart measurements are in its history:
`git log -- tests/no-std-run/findings/stack-frames`.

## Running it

```sh
./check.sh                    # fixed-point, under a minute on four cores
./check.sh all                # all five backends, about five minutes
./check.sh --tree <checkout>  # the library of another checkout
./check.sh --self-test        # damages the patch in three ways, about a minute and a half
```

It needs `git`, `size` (binutils), `qemu-system-arm` and the Rust targets
`thumbv6m-none-eabi` and `riscv32imac-unknown-none-elf`. Without
`qemu-system-riscv32` it skips that processor and prints `SKIPPED`. It builds in a new
directory under `$TMPDIR`, which must be set, and removes it.

No checksum is stored: the expected results come from the host build without the
patch. Once the patch has landed, it is taken out of the copy that is measured
without it.

| Status | Meaning |
|---|---|
| 0 | the results are the same everywhere, no sort takes over 5 % more instructions, and the sort of 256 random points needs at least 35 % less stack with the patch. **Expected today** |
| 1 | one of these is not so, or a probe of the method is wrong |
| 2 | wrong usage, or a tool is missing |
| 3 | build error, or the patch no longer applies |

## Proposed commit message

```
perf: keep the rotation buffer out of the recursion of series sorting

slice::rotate_left has a buffer of 32 words. Inlined into merge_in_place, it
was on the stack once for every level of the recursion. Call it through a
function that is not inlined, so that it is there once.

Emulated, sort_by_x on 256 random points needs 1868 -> 664 bytes of stack on
thumbv6m and 1604 -> 548 on riscv32imac, and takes 1.9 % fewer instructions
on thumbv6m. The order of the points does not change.

Changelog:
- **`sort_by_x` and `sort_by_y` need about a third of the stack** for more than 16 points: 664 bytes instead of 1,868 for 256 random points on a Cortex-M0. The result is unchanged.
```
