# Finding: a push into a full ring buffer rescans every point

**State:** present on `main` (`b68169e`). [`ring-push.patch`](ring-push.patch)
repairs it. It is not applied, because `src/` is held by other work.

With a rising `x`, `RingBuffer::push_point` visits every stored point on each
push into a full buffer. With the patch it visits about 2, at any capacity. At
32 points that is 1116 instead of 9608 instructions. Bounds, events, statistics
and stored order stay the same, bit for bit.

Nothing here ran on a board. "Target" is thumbv6m-none-eabi code on QEMU
`mps2-an385`, a Cortex-M3 running Cortex-M0 code. Instruction counts are
emulator counts, not cycles and not times.

## Cause

`push_point` calls `rescan_bounds_without` for the overwritten point
(`src/data/ring_buffer.rs:434`). If that point lay on any of the four bounds,
`rescan_after_removal` (line 243) recomputes all four from every stored point.
In a time series the oldest point always has the lowest `x`, so it always does.

## Check

```sh
./check.sh               # about a minute on 4 cores
./check.sh --host-only   # without QEMU and image sizes
./check.sh --self-test   # proves that the check can fail
./check.sh <tree>        # another checkout; the patch may be in it already
```

It builds copies of the library in `$TMPDIR` without and with the patch. The
expected values come from the unpatched copy; none is stored. It exits with 0
only if nothing differs and fewer points are visited.

- **Comparison:** 288 000 seeded operations (`push_point`, `push`, `extend`,
  `pop`, `clear`, `reset_stats`) at capacities 0, 1, 2, 3, 8 and 32, in every
  overflow mode, with bounds tracking on and off. After each one it compares the
  result, length, bounds (by their bits), statistics, events, and the points in
  time and storage order. The host compares every operation, the target one
  checksum over all of them. The values rise, fall, stay, repeat, are random, or
  are NaNs with different bits, infinities, both zeros or any bit pattern.
- **Self-test:** a damaged patch file and ten faults put into the patched code
  are all noticed.

## Cost before → after

Averages over 20 000 pushes into a full buffer (host count). While the buffer
still has free space, `push_point` visits no point, before and after. Reading the
oldest and the newest point is not a visit; the instruction counts include it.

**Points visited per push, by capacity**

| Input | 8 | 32 | 128 | 512 |
|---|---|---|---|---|
| rising x, random y | 8.0 → 1.8 | 32.0 → 2.0 | 128.0 → 2.0 | 512.0 → 2.2 |
| rising x, y of 8 levels | 8.0 → 1.9 | 32.0 → 2.0 | 128.0 → 1.9 | 512.0 → 2.2 |
| rising x, constant y | 8.0 → 1.0 | 32.0 → 1.0 | 128.0 → 1.0 | 512.0 → 1.0 |
| rising x, rising y | 8.0 → 8.0 | 32.0 → 32.0 | 128.0 → 128.0 | 512.0 → 512.0 |
| rising x, y NaN every 50th | 8.0 → 1.8 | 32.0 → 1.9 | 128.0 → 2.1 | 512.0 → 2.0 |
| rising x, y -0.0 every 50th | 8.0 → 3.7 | 32.0 → 32.0 | 128.0 → 128.0 | 512.0 → 512.0 |
| constant x, random y | 8.0 → 1.8 | 32.0 → 2.0 | 128.0 → 2.1 | 512.0 → 2.2 |
| falling x, random y | 8.0 → 8.0 | 32.0 → 32.0 | 128.0 → 128.0 | 512.0 → 512.0 |
| random x and y | 3.5 → 3.2 | 3.9 → 3.8 | 4.1 → 4.1 | 4.0 → 4.0 |

**Rescans per 100 pushes, by capacity.** After the patch: pushes that visit any
stored point. Most of those look at one side only or stop early.

| Input | 8 | 32 | 128 | 512 |
|---|---|---|---|---|
| rising x, random y | 100.0 → 22.6 | 100.0 → 6.1 | 100.0 → 1.5 | 100.0 → 0.4 |
| rising x, y of 8 levels | 100.0 → 36.5 | 100.0 → 25.3 | 100.0 → 25.0 | 100.0 → 25.0 |
| rising x, constant y | 100.0 → 100.0 | 100.0 → 100.0 | 100.0 → 100.0 | 100.0 → 100.0 |
| rising x, rising y | 100.0 → 100.0 | 100.0 → 100.0 | 100.0 → 100.0 | 100.0 → 100.0 |
| rising x, y NaN every 50th | 100.0 → 22.3 | 100.0 → 6.0 | 100.0 → 1.6 | 100.0 → 0.4 |
| rising x, y -0.0 every 50th | 100.0 → 45.9 | 100.0 → 99.9 | 100.0 → 100.0 | 100.0 → 100.0 |
| constant x, random y | 100.0 → 22.3 | 100.0 → 6.1 | 100.0 → 1.7 | 100.0 → 0.4 |
| falling x, random y | 100.0 → 100.0 | 100.0 → 100.0 | 100.0 → 100.0 | 100.0 → 100.0 |
| random x and y | 43.9 → 39.8 | 12.2 → 12.0 | 3.2 → 3.2 | 0.8 → 0.8 |

**Instructions per push into a full buffer** (target, `opt-level = "s"`,
`floating-point`, 1024 pushes in one SysTick count)

| Input | 8 | 32 | 128 | 512 |
|---|---|---|---|---|
| rising x, random y | 2 413 → 1 065 | 9 608 → 1 116 | 38 109 → 1 034 | 152 046 → 962 |
| rising x, y of 8 levels | 2 478 → 1 063 | 9 922 → 1 062 | 39 518 → 979 | 158 117 → 1 032 |
| rising x, constant y | 3 052 → 1 028 | 12 621 → 1 045 | 50 823 → 971 | 203 858 → 971 |
| rising x, rising y | 2 570 → 1 835 | 10 564 → 4 636 | 42 478 → 15 698 | 170 361 → 60 242 |
| rising x, y NaN every 50th | 2 398 → 1 045 | 9 599 → 1 072 | 38 119 → 1 005 | 152 181 → 961 |
| rising x, y -0.0 every 50th | 2 423 → 1 418 | 9 571 → 8 132 | 38 052 → 39 391 | 152 071 → 157 238 |
| constant x, random y | 2 954 → 1 149 | 11 698 → 1 183 | 46 426 → 1 140 | 185 654 → 1 111 |
| falling x, random y | 2 254 → 1 860 | 8 209 → 4 663 | 31 991 → 15 766 | 126 582 → 60 343 |
| random x and y | 1 477 → 1 283 | 1 814 → 1 375 | 1 736 → 1 279 | 1 688 → 1 250 |

**Instructions per push while there is free space** (one `clear` per filling
included)

| Input | 8 | 32 | 128 | 512 |
|---|---|---|---|---|
| rising x, random y | 482 → 586 | 515 → 626 | 498 → 570 | 510 → 571 |
| rising x, y of 8 levels | 491 → 596 | 526 → 637 | 508 → 580 | 522 → 583 |
| rising x, constant y | 561 → 666 | 610 → 721 | 597 → 669 | 611 → 672 |
| rising x, rising y | 536 → 641 | 582 → 693 | 568 → 640 | 582 → 643 |
| rising x, y NaN every 50th | 481 → 586 | 514 → 625 | 497 → 569 | 510 → 571 |
| rising x, y -0.0 every 50th | 481 → 581 | 514 → 609 | 497 → 533 | 510 → 530 |
| constant x, random y | 538 → 644 | 574 → 687 | 555 → 628 | 568 → 630 |
| falling x, random y | 371 → 480 | 392 → 507 | 372 → 448 | 383 → 448 |
| random x and y | 435 → 542 | 472 → 584 | 453 → 526 | 466 → 528 |

### What the patch costs

| | Before | After |
|---|---|---|
| Image that calls `push_point` and `bounds` | 1944 bytes | 2592 bytes (+648) |
| Image that also calls `push`, `extend`, `pop` and `clear` | 4604 bytes | 5468 bytes (+864) |
| `PointRingBuffer<32>` on the target | 328 bytes | 328 bytes |
| `PointRingBuffer<32>` on a 64-bit host | 336 bytes | 336 bytes |

A push into free space takes 20 to 120 instructions more. With a stored -0.0 at
capacity 128 or 512, a push into a full buffer takes 3 to 4 % more.

## The patch

A new private field, `rising`, says how many of the newest points are in `x`
order. Knowing the order costs 4 bytes and one `f32` comparison per push. The
length of the point storage becomes a `u32`, which makes room for the field, so
the buffer does not grow. No `alloc`, public API change or new trait bound.

When the overwritten or popped point lay on a bound:

1. **`x` never falls among the stored points:** its limits are the oldest and
   the newest point. Nothing is searched.
2. **Any other touched side:** only that side is searched, and the search stops
   at the first point that lies on the old bound.
3. **The old scan of all points and sides** stays for three cases: a stored
   -0.0, values added with `push` or `extend`, and a coordinate without any
   number left. There the result depends on more than the touched side.

The patch adds `tests/ring_buffer_bounds_incremental.rs`. That test guards the
behaviour, so it also passes without the patch.

### What stays slow

- **`y` that rises or falls steadily, and falling `x`:** still N points per push,
  but with fewer instructions: 17 to 29 % at 8 points, 43 to 65 % from 32 points
  on. Following the order of `y` and the other direction would cost more
  state, flash and work on every push.
- **A -0.0 in the buffer:** the old cost for as long as it is stored.
- **After one step back of `x`:** `x` is searched until that step has left the
  buffer.

## Streaming buffer and chart manager

- **`UnifiedStreamingBuffer` has the same cost, and this patch does not change
  it.** `update_bounds` (`src/data/streaming.rs:322`) calls `calculate_bounds`
  over the whole window when the overwritten point lay on a bound. With a rising
  `x` that is N points on every push: 8, 32, 128 and 512. `check.sh` prints the
  rows. `StreamingDataSource` pushes into this buffer and has the same counts.
  This applies while `auto_scale` is on, which is the default.
- **`StreamingChartManager` does not have it.** It stores no points, and
  `update` only counts.

The same idea should work there, but NaN points are skipped as a whole and the
ties of zeros follow other rules, so it needs a patch and a comparison of its own.

## With library patch 01

[`01-ring-buffer-bounds-zero.patch`](../library-patches/01-ring-buffer-bounds-zero.patch)
changes other lines of the same file. Both apply with `git apply` in either order
and give the same `src/`, so no merged text is needed. On a tree with both,
`check.sh` finds no difference against patch 01 alone, and the ring buffer tests
of both patches pass. The two images grow by 696 and 804 bytes there.

## Tests with the patch applied

| Check | Result |
|---|---|
| `cargo test` | 2592 passed, 0 failed |
| `cargo test --all-features` | 3801 passed, 0 failed |
| Model test of [`sweep-ops`](../../sweep-ops/) | passes |
| `cargo fmt --check`, clippy with all targets and features, `cargo +1.88.0 check --all-features`, `cargo doc` without warnings, thumbv6m-none-eabi build with `no_std,basic-charts` | pass |

## Changelog

For the message of the library commit, not for `docs/CHANGELOG.md`:

```text
Changelog:
- perf: **`RingBuffer::push_point` no longer visits every stored point on each push into a full buffer when `x` rises or stays the same.** It takes the limits of `x` from the oldest and newest point and searches only the side of the bounds that the overwritten point lay on. Bounds, events, statistics and the size of the buffer are unchanged; an image that uses it grows by about 0.6 to 0.9 KB.
```
