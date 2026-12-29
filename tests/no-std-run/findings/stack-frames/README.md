# Finding: stack taken by two inlined helpers

**State:** open on main (`c81a734`). The two patches here are not applied:
`src/` is held by other work.

| Patch | Saves | Costs |
|---|---|---|
| A, [`01-fixed-point-conversions.patch`](01-fixed-point-conversions.patch) | 664 to 680 bytes of stack on riscv32imac and 320 to 328 on thumbv6m, in line charts, curves and error bars over a line; 1.5 to 8 KB of flash. **`fixed-point` only** | a gauge takes 0.5 % more instructions and 16 bytes more stack on thumbv6m |
| B, [`02-sort-rotation.patch`](02-sort-rotation.patch) | about two thirds of the stack of `sort_by_x` and `sort_by_y` above 16 points: 1,204 of 1,868 bytes on thumbv6m for 256 random points; every backend | at most 40 bytes of flash |

Both are worth landing, in either order. No chart gets slower by more than 0.5 %,
so the limit of 5 % is far away. **Patch A saves almost no stack on RISC-V once
[`large-x-fix`](../large-x-fix/) is in**; see
[Together with the line patches](#together-with-the-line-patches).

**These are emulator results, not on-board results.** thumbv6m code runs on QEMU
`mps2-an385`, a Cortex-M3, and riscv32imac code on QEMU's `virt` machine.
Instruction counts are not times.

## The causes

**A. Conversions copied into `transform_point`.** `to_number` and `from_number` of
`impl NumericConversion<f32> for f32` (`src/math/mod.rs:291`) are `#[inline]`. With
`fixed-point` they are software conversions of 70 to 165 instructions, not a move.
`LineView::transform_point` (`src/chart/line.rs:503`) calls them 28 times, and every
inlined copy adds to its frame:

| `transform_point` | without A | with A |
|---|--:|--:|
| riscv32imac, frame | 944 bytes | 64 bytes |
| riscv32imac, instructions in the function | 3,074 | 347 |
| thumbv6m, frame | 576 bytes | 96 bytes |
| thumbv6m, instructions in the function | 1,244 | 361 |

The saving of a chart is smaller, because `to_number` has a frame of its own and
another call is then the deepest one. The patch keeps the two functions out of line
if `fixed-point` is the active backend, and `#[inline]` otherwise.

**B. A buffer in every level of a recursion.** `merge_in_place`
(`src/data/series.rs:310`) calls `slice::rotate_left` (line 333) and then itself
(lines 335 and 336). `core` rotates short slices through a local buffer of 32 words
(`BufType` in `library/core/src/slice/rotate.rs`), 128 bytes here. Inlined, it is in
the frame of every level: 200 bytes on thumbv6m and 192 on riscv32imac. With the
rotation in an `#[inline(never)]` helper, a level takes 40 and 48 bytes, and the
buffer exists once.

## Stack

Peak in bytes, `fixed-point`. Each chart builds its data and itself on its own
stack and draws once into 128x64 pixels, as in `tests/stack-usage-charts`.

| Operation | thumbv6m | with A | riscv32imac | with A |
|---|--:|--:|--:|--:|
| `line_32` | 4,220 | 3,892 | 4,448 | 3,768 |
| `line_32_smoothed` | 4,692 | 4,364 | 4,864 | 4,184 |
| `curve_16` | 6,540 | 6,220 | 6,752 | 6,088 |
| `gauge_3_zones` | 2,172 | 2,188 | 2,008 | 2,008 |
| `scatter_32` | 3,724 | 3,724 | 3,648 | 3,648 |
| `error_bars_8`, over a line | 4,828 | 4,500 | 5,008 | 4,328 |

`sort_by_x` on a series of `IntPoint` that the caller holds. The last row also has
the series, 2,060 bytes, on the stack.

| Operation | thumbv6m | with B | riscv32imac | with B |
|---|--:|--:|--:|--:|
| 16 points, any order (insertion sort) | 60 | 60 | 8 | 8 |
| 64 random | 1,276 | 560 | 1,028 | 420 |
| 64 sorted | 1,468 | 348 | 1,220 | 340 |
| 64 reversed | 1,276 | 576 | 1,028 | 420 |
| 256 random | 1,868 | 664 | 1,604 | 548 |
| 256 sorted | 1,868 | 428 | 1,604 | 436 |
| 256 reversed | 1,676 | 656 | 1,412 | 516 |
| 256 reversed, with the series | 3,812 | 2,792 | 3,524 | 2,628 |

The judged row, 256 random points, is the same with all five backends. `sort_by_y`
uses the same functions; it was not measured on its own.

**Method.** An assembly routine paints 64 KiB below the stack pointer, calls the
operation and looks for the deepest changed word. A probe that writes one word
4 to 40,000 bytes down is reported exactly, and a function with a 1 KiB array as
1,084 bytes (thumbv6m) and 1,052 (riscv32imac). Space that is reserved but never
written is not counted.

**Compiler:** rustc 1.100.1 (20ddd0171, 2026-11-25), LLVM 23.1.5, `opt-level = "s"`,
fat LTO, `codegen-units = 1`, `panic = "abort"`. Values depend on it; compare only
builds with the same settings. With cargo's default of 16 codegen units the savings
stay: `line_32` 4,084 to 3,904 and 4,464 to 3,788, 256 random points as above.

## Instructions

thumbv6m on `mps2-an385`, `fixed-point`, for the draw or sort call alone. SysTick
under `-icount shift=0` ticks every 40 instructions, so a difference of 40 or 80 is
none. Loops of 2,000, 200,000 and 20,000,000 instructions are counted exactly.

| Operation | before | with A | |
|---|--:|--:|--:|
| `line_32` | 174,560 | 172,960 | -0.9 % |
| `line_32_smoothed` | 2,133,760 | 2,121,280 | -0.6 % |
| `curve_16` | 1,170,440 | 1,164,400 | -0.5 % |
| `gauge_3_zones` | 5,772,480 | 5,798,560 | **+0.5 %** |
| `scatter_32` | 88,920 | 88,960 | 0.0 % |
| `error_bars_8`, both draw calls | 100,800 | 100,400 | -0.4 % |

| `sort_by_x` | before | with B | |
|---|--:|--:|--:|
| 16 random / sorted / reversed | 1,320 / 440 / 1,960 | the same | 0.0 % |
| 64 random | 45,880 | 44,840 | -2.3 % |
| 64 sorted | 14,200 | 13,920 | -2.0 % |
| 64 reversed | 41,240 | 40,520 | -1.7 % |
| 256 random | 290,480 | 285,080 | -1.9 % |
| 256 sorted | 61,440 | 60,360 | -1.8 % |
| 256 reversed | 203,440 | 200,640 | -1.4 % |

## Flash

Code, constants and initialised data of a small image, in bytes, `fixed-point`.

| Image | thumbv6m | patched | riscv32imac | patched |
|---|--:|--:|--:|--:|
| `size_line`, one line chart, patch A | 31,144 | 29,600 (**-1,544**) | 46,238 | 37,954 (**-8,284**) |
| `size_sort`, one `sort_by_x`, patch B | 6,404 | 6,396 (-8) | 5,190 | 5,230 (+40) |

## Nothing else changes

With all five backends, the results below are the same on the host, on thumbv6m and
on riscv32imac, without a patch, with A and with B:

- 100,016 conversions from `f32` to `Number` and back, with NaN, infinities and the
  limits of `I16F16`;
- 1,000 seeded pictures: lines (some smoothed, filled, with markers or axes),
  curves, scatter charts, gauges and error bars, some with NaN, infinite or huge
  values;
- 12,000 seeded series of 0 to 256 points through `sort_by_x`, half of them with
  many equal x.

**With the other four backends, the images with patch A are the same byte for byte**
as those without, on both processors.

**Order of the sorted series.** 6,000 series with `i32` x and 4,000 with NaN, `-0.0`
and `0.0` in x, ordered by `f32::total_cmp`, are in the order of the stable sort of
the standard library. `Point2D` cannot be sorted by x, because `f32` is not `Ord`; so
NaN needs an x type of the user's own. If that type calls NaN equal to everything,
its order is not valid and no result is right: 2,000 such series are only compared
with the result before the patch, and are the same.

The 90 scenarios of [`../../an385`](../../an385/) and
[`../../riscv-virt`](../../riscv-virt/) also give the same lines with both patches as
without, with all five backends.

## Library tests with both patches

In a copy of `c81a734`, all pass:

| Check | Result |
|---|---|
| `cargo test` | 2,598 passed |
| `cargo test --all-features` | 3,811 passed |
| tests with `fixed-point` as the only backend (1) | 3,488 passed |
| clippy with `-D warnings`: `--all-targets --all-features`, and (1) | pass |
| `cargo fmt --check` | pass |
| `cargo +1.88.0 check --all-features` | pass |
| thumbv6m-none-eabi build with `no_std,basic-charts` | pass |

(1) `--no-default-features --features fixed-point,basic-charts,advanced-charts,heatmap,box-plot,error-bars,interaction,animations,color-support`.
Patch A is active only there.

## Together with the line patches

Every one of these applies together with A and B, before or after them, and results
do not change. Peak stack of `line_32` with `fixed-point`, without and with A, and
the flash that A saves in `size_line`:

| Line patch | thumbv6m | riscv32imac | Flash | Does the saving remain? |
|---|--:|--:|--:|---|
| none | 4,220 → 3,892 | 4,448 → 3,768 | 1,544 / 8,284 | |
| `fill-cost` (`84662aa`) | 4,220 → 3,892 | 4,448 → 3,768 | 1,544 / 8,284 | yes |
| `smooth-fill-holes` (`dfd8781`) | 4,220 → 3,892 | 4,448 → 3,768 | 1,544 / 8,284 | yes |
| `line-joints` (`18e174d`) | 4,244 → 3,964 | 4,480 → 3,832 | 1,608 / 8,356 | yes |
| [`chart-size`](../chart-size/) 1 | 4,268 → 3,932 | 4,476 → 3,800 | 1,632 / 7,396 | yes |
| [`large-x-fix`](../large-x-fix/) | 4,132 → 3,892 | 3,792 → 3,768 | 1,448 / 1,992 | **thumbv6m only** |
| first three and `chart-size` 1 | 4,284 → 3,996 | 4,508 → 3,864 | 1,632 / 7,428 | yes |
| first three and `large-x-fix` | 4,156 → 3,964 | 3,832 → 3,832 | 1,512 / 2,064 | **thumbv6m only** |

`large-x-fix` moves the conversions into a function of its own, `plot_value`, which
the compiler keeps out of line. That alone cuts the frame of `transform_point` on
riscv32imac to 208 bytes. With it, patch A makes lines and curves 0.5 to 1.1 %
slower instead of faster. **It is still worth landing then**, for 1.4 to 2 KB of
flash and 190 to 240 bytes of stack on thumbv6m, but the commit message must not
promise the RISC-V saving. `check.sh --tree` ends with status 1 on such a tree.

`large-x-fix` and `chart-size` 1 exclude each other, so they were not tried together.
With `fill-cost`, `smooth-fill-holes` needs its variant `on-fill-cost.patch`.

## Running it

```sh
./check.sh                    # fixed-point, about a minute on four cores
./check.sh all                # all five backends, about six and a half minutes
./check.sh --tree <checkout>  # the library of another checkout
./check.sh --self-test        # damages the patches in four ways, about two minutes
```

It needs `git`, `size` (binutils), `qemu-system-arm` and the Rust targets
`thumbv6m-none-eabi` and `riscv32imac-unknown-none-elf`. Without
`qemu-system-riscv32` it skips that processor and prints `SKIPPED`. It builds in a new
directory under `$TMPDIR`, which must be set, and removes it.

No checksum is stored: the expected results come from the host build without a
patch. A patch that has landed is taken out of the copy that is measured without it.

| Status | Meaning |
|---|---|
| 0 | the results are the same everywhere, no operation takes over 5 % more instructions, `line_32` needs at least 4 % (thumbv6m) and 8 % (riscv32imac) less stack with A, and the sort of 256 random points 35 % less with B. **Expected today** |
| 1 | one of these is not so, or a probe of the method is wrong |
| 2 | wrong usage, or a tool is missing |
| 3 | build error, or a patch no longer applies |

## Proposed commit messages

Patch A, if `large-x-fix` is not in:

```
perf: keep the fixed-point conversions out of line

With the fixed-point backend, to_number and from_number are software
conversions of 70 to 165 instructions on a processor without an FPU.
Inlined into LineView::transform_point they gave it a stack frame of 944
bytes on riscv32imac and 576 on thumbv6m. Keep them out of line there. The
other backends still inline them, and their code does not change.

Emulated, a line chart of 32 points needs 4448 -> 3768 bytes of stack on
riscv32imac and 4220 -> 3892 on thumbv6m. A gauge takes 0.5 % more
instructions, lines and curves slightly fewer.

Changelog:
- **Line and curve charts need less stack and flash with `fixed-point`.** On a 32-bit RISC-V processor a line chart takes about 680 bytes less stack and 8 KB less flash, on a Cortex-M0 about 330 bytes and 1.5 KB. The pictures are unchanged.
```

If `large-x-fix` is in, use this entry, and leave the figures out of the body:

```
Changelog:
- **Line and curve charts need less flash with `fixed-point`:** about 1.4 KB on a Cortex-M0, with about 200 bytes less stack, and 2 KB on a 32-bit RISC-V processor. The pictures are unchanged.
```

Patch B:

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
