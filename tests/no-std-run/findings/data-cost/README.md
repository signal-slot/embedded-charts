# Finding: median, LTTB and streaming pushes scan the data again and again

**State:** present on `main` (`ab1ae22`). Two patches repair it. They are not
applied, because `src/` is held by other work.

| Patch | Changes | Should it land? |
|---|---|---|
| [`01-aggregation.patch`](01-aggregation.patch) | `Median` and LTTB | **Only if the aggregation rewrite in review does not** (see [below](#part-1-and-the-aggregation-rewrite)) |
| [`02-streaming.patch`](02-streaming.patch) | `UnifiedStreamingBuffer` | **Yes**, for time series; it costs 760 bytes of flash |
| [`03-median-nan.with-part-1.patch`](03-median-nan.with-part-1.patch) | library patch 03, on top of part 1 | Instead of patch 03, if part 1 lands |

Every result stays the same, bit for bit. Nothing here ran on a board. "Target"
is thumbv6m-none-eabi code on QEMU `mps2-an385`, a Cortex-M3 running Cortex-M0
code. Instruction counts are emulator counts, not cycles and not times.

## Causes

- **Median:** `kth_smallest` (`src/data/aggregation.rs:1078`) counts the whole
  group again for every candidate, so the cost is quadratic in the group size.
- **LTTB:** for every bucket, `downsample_lttb_into` (lines 653 and 654) looks
  for a finite point through the output so far and through all later points.
  That is quadratic when many values are NaN.
- **Streaming:** `update_bounds` (`src/data/streaming.rs:322`) scans the window
  when the overwritten point lay on a bound. With a rising `x` the oldest point
  always has the lowest `x`, so every push into a full buffer scans everything.
- **Reading the window:** `ManagedSlidingWindow::iter` (`src/memory.rs:172`)
  computes `% N` for each point, a division in software if `N` is no power of 2.

## Check

```sh
./check.sh               # about a minute on 4 cores
./check.sh --host-only   # without QEMU and image sizes
./check.sh --self-test   # proves that the check can fail
./check.sh <tree>        # another checkout; the patches may be in it already
```

It needs `TMPDIR`, `qemu-system-arm` and the Rust target `thumbv6m-none-eabi`.
It builds copies of the library without and with the patches; `src/` is only
read. The expected values come from the copy without them. It exits with 0 only
if all of this holds:

- **Repeated scans:** they are there without each part and gone with it. For
  part 1 a point type counts the reads of its coordinates. For part 2 the copy
  of the library counts the points read from the window, because the test of
  part 2 guards the behaviour only and also passes without the patch.
- **Same results:** 500 000 seeded cases (40 000 medians, 40 000 LTTB calls,
  420 000 operations on streaming buffers of 0 to 100 points) for each of the
  five maths backends on the host. The values include NaNs of any kind,
  infinities, both zeros and any bit pattern, and points whose coordinates hold
  more than an `f32`.
- **Target:** 25 000 of these cases give the same checksum without and with the
  patches, and the same as on the host. For the comparison with the host every
  NaN counts as one value: the sign of a computed NaN differs between
  processors, with and without the patches.
- **Tests:** those of the patches pass, for each part alone and for both.
- **Variant:** it does what library patch 03 does without part 1.

`--self-test` damages each patch file in three ways and puts twelve faults into
the patched code. All are noticed, and so is a patch without a gain.

## Part 1: aggregation

The patch halves the range of values that can hold the median: it maps each
`f32` to an `i32` that sorts like `total_cmp`, counts the values up to the
middle, and moves the ends to stored values. That takes at most 33 passes and no
buffer. LTTB keeps the last finite output point and the index of the next finite
point; both only move forward.

Instructions, `libm-math`, before → after:

| Call | 64 points | 256 | 1,024 |
|---|---|---|---|
| Median to 16 points | 25,560 → 30,520 | 220,720 → 114,640 | 3,202,600 → 536,520 |
| Median, groups of 4 | 25,520 → 29,640 | 110,640 → 126,840 | 446,480 → 517,320 |
| LTTB to 16 points | 112,200 → 113,600 | 352,440 → 357,120 | 1,284,040 → 1,283,960 |
| LTTB to a quarter | 110,920 → 112,280 | 478,280 → 484,080 | 1,917,000 → 1,915,240 |
| LTTB, second half NaN | 76,000 → 74,640 | 374,200 → 334,400 | 2,113,560 → 1,336,960 |
| LTTB, every `y` NaN | 51,240 → 41,440 | 381,800 → 176,200 | 4,120,640 → 716,520 |

- **Gains:** medians of large groups, and LTTB on series with many gaps.
- **Pays:** medians of groups of 4 cost 15 to 19 % more. LTTB on finite data
  costs at most 1.4 % more.
- **Flash of an image with one use:** median 3,880 → 3,844 bytes, LTTB
  5,708 → 5,780 bytes.

### Part 1 and the aggregation rewrite

Branches in review rewrite the same code, for example `a48424e`, `c36d09c` and
`d6a0fa4`; part 1 does not apply to them. `a48424e` has no quadratic scan either,
and mostly costs less than part 1, counted with this program:

| 1,024 points | `main` | Part 1 | `a48424e` |
|---|---|---|---|
| Median to 16 | 3,202,600 | 536,520 | 229,320 |
| Median, groups of 4 | 446,480 | 517,320 | 445,920 |
| LTTB to a quarter | 1,917,000 | 1,915,240 | 1,658,480 |
| LTTB, second half NaN | 2,113,560 | 1,336,960 | 1,230,480 |
| LTTB, every `y` NaN | 4,120,640 | 716,520 | 761,680 |
| Flash: median / LTTB image | 3,880 / 5,708 | 3,844 / 5,780 | 3,460 / 5,520 |

That branch starts from an older `main`. It also changes results on purpose: the
median of two values near `f32::MAX` is no longer infinite. The test of part 1
expects today's result there; its two tests of the cost pass on the rewrite.

**So drop part 1 when the rewrite lands.** Its LTTB repair is a commit of its
own (`fcae2be`, "LTTB without quadratic time"); check that it lands too.

## Part 2: streaming

A private field of `StreamingConfig` says whether `x` never falls in the window.
While that holds, the limits of `x` come from the oldest and the newest point. A
search for a `y` bound ends at the first point that also lies on it. The window
is read as two runs, without `% N`.

Instructions per push into a full buffer, `libm-math`, before → after:

| Input | 32 points | 100 | 512 | 2,048 |
|---|---|---|---|---|
| rising x, random y | 6,141 → 1,375 | 23,226 → 1,393 | 88,693 → 1,301 | 354,932 → 1,948 |
| rising x, constant y | 6,141 → 1,242 | 23,225 → 1,274 | 88,693 → 1,293 | 354,931 → 1,243 |
| constant x, random y | 6,172 → 1,360 | 23,325 → 1,438 | 89,203 → 1,533 | 356,978 → 1,028 |
| rising x, y NaN every 200th | 6,088 → 2,465 | 23,061 → 13,192 | 87,925 → **109,899** | 351,868 → **412,104** |
| rising x, one step back in 200 | 6,110 → 2,507 | 23,105 → 13,280 | 88,266 → **110,421** | 353,212 → **413,874** |
| rising x, rising y | 6,172 → 6,048 | 23,325 → 16,718 | 89,204 → 80,494 | 356,978 → 316,485 |
| falling x, random y | 6,141 → **7,372** | 23,225 → 21,069 | 88,691 → **103,921** | 354,930 → **408,513** |
| random x and y | 1,532 → **1,689** | 1,898 → 1,782 | 1,835 → **1,978** | 886 → **983** |
| every point NaN | 1,856 → **1,961** | 10,094 → 4,565 | 20,574 → 20,243 | 84,571 → 74,475 |

| Other cost | Before → after |
|---|---|
| Push while there is free space | 771 to 807 → 843 to 879 (8 to 10 % more) |
| Reading a point, `N` = 100 | 85 → 25 |
| Reading a point, `N` = 512 or 2,048 | 17 to 19 → 18 to 19 |
| Flash of an image with one use | 2,840 → 3,600 bytes (+760) |

- **Gains:** a time series without gaps or steps back, at any capacity, and every
  program that reads a window whose size is no power of 2.
- **Pays:** pushes into free space, and pushes that hit no bound.
- **Stays slow:** a steadily rising `y`, a falling `x`, and a window of NaN
  points still scan the window. **One NaN or one step back of `x` brings the
  scan back until that point has left the window.** With such a point in every
  window of 512 points or more, a push costs 17 to 25 % more than today. A
  program with gaps should leave the points out instead of pushing NaN.
- **Visible difference:** the new private field shows in the `{:?}` text of a
  `StreamingConfig`, as `bounds_exact` does today. No other result changes.

The sizes of `StreamingConfig`, `UnifiedStreamingBuffer`, `StreamingDataSource`,
`StreamingDataPipeline` and `StreamingChartManager` are the same as before, on
the host and on the target.

### Changes against the patch of the study

The study that found this (`insn-data`) had a patch without these two changes:

- **A constant `x`** scanned the window twice per push: 563,021 instructions at
  2,048 points, against 356,978 without a patch. It now takes 1,028.
- **`update_config` clears the new field.** Without that, the patch applies to
  `b1f40a8` ("streaming buffer bounds follow a change of auto_scale", in review)
  without a conflict and then gives wrong bounds.

## With other work

| Work | Result |
|---|---|
| [`library-patches/03-median-nan.patch`](../library-patches/03-median-nan.patch) | Conflicts with part 1. Use the variant instead: it holds the test of 03 and takes every NaN as `f32::NAN` in the mapping. Equal to 03 in 500 000 cases |
| Library patches 01, 02 and 04 to 09 | Apply on top of both parts |
| `ring-push` (`67818e1`, in review) | No conflict. Either order gives the same tree, and `check.sh --host-only` passes on a tree with it |
| `b1f40a8` (`auto_scale`, in review) | Part 2 conflicts in `update_config`. **Keep both sides:** `x_rising = false` directly after `bounds_exact = false`, then the new block. All cases then equal `b1f40a8` alone |
| `198483b`, `f88c498` (metrics, in review) | Part 2 needs `git apply -C1`: a comment after the changed function is gone. All cases then equal `f88c498` alone |
| `a305961`, `47b7ffb`, `6c125af` (in review) | Both parts apply |

## Which programs link this code

The FRDM firmware does **not**: nothing under `hardware/` uses aggregation or
the streaming buffer. Its default image is byte for byte the same with both
parts (28,664 bytes, of the 28,672 that `scripts/hardware_check.sh` allows).

## Tests with both parts applied

On a scratch copy of `ab1ae22`:

| Check | Result |
|---|---|
| `cargo test` | 2602 passed, 0 failed |
| `cargo test --all-features` | 3815 passed, 0 failed |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo +1.88.0 check --all-features`, thumbv6m-none-eabi build with `no_std,basic-charts` | pass |

## Proposed commit messages

The changelog entry goes into the commit message, not into `docs/CHANGELOG.md`.

Part 1 (only without the rewrite):

```text
perf: median and LTTB read each point a bounded number of times

The median counted the whole group again for every candidate, and LTTB searched
all output and all later points for a finite one in every bucket. The median now
halves the range of values, and LTTB keeps both finite points. Results are
unchanged. Medians of groups of 4 cost 15 to 19 % more instructions.

Changelog:
- perf: **`AggregationStrategy::Median` and LTTB downsampling no longer take quadratic time**, for large groups and for series with many NaN values. On an emulated Cortex-M0 build, the median of 1,024 points to 16 needs 0.54 instead of 3.2 million instructions. Results are unchanged.
```

Part 2:

```text
perf: streaming pushes no longer scan the window when x rises

With a rising x the overwritten point always holds the lowest x, so each push
into a full buffer calculated the bounds from every point. The buffer now knows
whether x never falls in the window and takes the limits of x from its ends.
Reading the window needs no division per point. Bounds are unchanged.

Changelog:
- perf: **Pushing into a full `UnifiedStreamingBuffer` or `StreamingDataSource` no longer visits every stored point when `x` rises or stays the same.** On an emulated Cortex-M0 build, a push into 2,048 points needs about 2,000 instead of 355,000 instructions. Bounds and type sizes are unchanged; an image that uses it grows by about 0.8 KB. A NaN or a step back of `x` in the window still causes the scan.
```

Variant of library patch 03: use the changelog entry of
[patch 3](../library-patches/README.md).
