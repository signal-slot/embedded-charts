# Cheaper versions of the four library patches that cost the most instructions

Four of the patches in [`../patch-order-late/`](../patch-order-late/) made an
operation more expensive. Each has a small patch here that applies after the last
step of that order and makes the operation cheaper with the same results.
`src/` itself is not changed.

**The counts are instructions of `thumbv6m-none-eabi` code on QEMU's
`mps2-an385`. They are not board times**: a real processor needs a different
number of cycles for each instruction, and waits for its flash.

| Operation | Patch | Main | Order, 84 steps | With the patch | Change |
|---|---|---:|---:|---:|---:|
| Median, 1,024 points to 16 | [median.patch](median.patch) | 244,927 | 680,267 | 275,591 | −59 % |
| Median, 64 points to 16 | same | 29,809 | 41,152 | 30,462 | −26 % |
| Two axes with labels, 0 to 20 | [ticks.patch](ticks.patch) | 114,070 | 127,717 | 111,757 | −12 % |
| Solid grid, 10x16 pixels | [solid-grid.patch](solid-grid.patch) | 21,158 | 23,826 | 22,417 | −6 % |
| Line of 5 pixels, 12 points | [joints.patch](joints.patch) | 85,819 | 170,193 | 132,604 | −22 % |

These are the `floating-point` counts; all five backends are below. The wide line
stays 55 % above main and the grid 6 %; the reasons are in the next section.

## Check

```sh
D=tests/no-std-run/findings/late-cost
$D/check.sh --apply-only   # seconds: does everything still apply?
$D/check.sh                # 4 minutes on 4 cores: also proves equal results
```

| Status | Meaning |
|---|---|
| 0 | the patches apply after the last step, and all tests pass |
| 1 | a patch is damaged or does not apply (it is named), a step of the order does not apply, a test failed or a result differs |
| 2 | a branch or a file of the order is missing (the order's script names it) |
| 3 | wrong usage or a missing tool |

Arguments `name=ref` go to the script of the order. Five of its branches are
deleted on GitHub (2026-12-28); their files are on `main` since `e289d8a`. More will
follow as they land; the script then names them. From `1efe7c9`:

```sh
git fetch https://github.com/signal-slot/embedded-charts.git main \
  connected/01a2b3e0-9bf9-77ff-beef-7968982bdf5c:refs/remotes/origin/connected/01a2b3e0-9bf9-77ff-beef-7968982bdf5c
M=$(git rev-parse FETCH_HEAD)   # main, the first ref of the command
$D/check.sh maths-split=$M axis-large=$M size-and-dash=$M fill-cost=$M distance-colours=$M
```

**With `main` as the start commit the order itself does not replay:** at `7b7ce31`
it stops at step 7 (`05-linear-scale-span`), at `e289d8a` at step 2
(`01-ring-buffer-bounds-zero`), because `main` changed the same places. Until
`../patch-order-late/` is updated, start from an older commit, such as `1efe7c9`.

## What each patch does

- **`median.patch`** (`src/data/aggregation.rs`). Step 4 asked `is_nan()`, a
  soft-float call, for every value in every pass. The NaNs with a sign have the
  lowest integer keys. Moving all keys down by their number wraps them around to
  the top, above the other NaNs, so one integer subtraction replaces the call. The
  NaNs become equal only at the end, where the result is chosen.
- **`ticks.patch`** (`src/axes/ticks.rs`). Step 25 divided for every tick to find
  its number. Now the number is counted. Where all ticks are whole numbers below
  2^24, the step is added, which is exact there. A tick number from 2^21 on still
  takes the old way.
- **`solid-grid.patch`** (`src/grid/`). Step 56 draws through `Clipped` of
  embedded-graphics, which goes through the corners of both rectangles. Every grid
  line reaches one pixel past the area, so clipping cannot be skipped. A small
  target of the grid's own does the same clipping with a few comparisons and
  passes on the same calls. The dashed grid gains, too: 105,618 to 96,108.
- **`joints.patch`** (`src/chart/joint.rs`). Step 59 tested every pixel of a
  joint's bounding box against three edges. Now the edges are followed row by row
  and only the pixels between them are visited, in the same order and in one call.
  The corners are calculated in 32 bits for strokes of up to 4,095 pixels.

**Not all of the wide line's increase comes from the joints.** Without any joint
the line takes 112,182 instructions on the tree of the order, 26,000 more than on
main. They come with step 57 (`smoothed-line-inside`): the smoothed line then draws
through a second type of target, and the compiler no longer inlines
embedded-graphics' iterator over the pixels of a wide line. This patch does not
touch that.

**A smaller `ticks.patch` was tried and dropped.** Without counting, only with
adding, it costs 230 bytes less flash and gives 111,861 for the axes above. But the
axes with steps below 1 then get 1 % more expensive instead of 15 % cheaper.

## Equal results

`check.sh` compares the tree of the order without and with all four patches:

- **Seeded cases** ([probe/](probe/)), for each of the five backends: 9,300 as
  thumbv6m code on QEMU and 186,000 on the host. The checksums cover every value,
  the final frames, and every call to the display with its pixels in order. The
  host is built with overflow checks, so the results without the patches are valid
  ones.
- **Unit tests** in the patches compare the new code with the old rule: 20,000
  medians with sorting, the 100 next ticks from about 110,000 starts with a division
  for each, every small rectangle with `Clipped`, and the triangles with those of
  embedded-graphics.
- **Named edge cases:** NaNs of both signs, infinities and both zeros; ranges with
  one tick, around the limits 2^21 and 2^22, and up to all of `f32` and `i32`; grid
  areas partly and wholly outside the target, and empty ones; sharp, flat and
  right-angled corners and repeated points.

Fifteen deliberate faults in the patches were tried. The unit tests find 14 and the
probe 12 of them. The last one is in `draw_iter` of the grid's target, which gets no
pixel from straight lines. An altered line and an image that does not end also make
`check.sh` fail.

Two results are not compared:

- **Grid lines that reach past `i32::MAX`.** Without the patch embedded-graphics
  overflows there: a debug build panics, a release build draws something wrong or
  nothing. With the patch the line is cut correctly; a unit test compares this with
  64-bit arithmetic. No display has such coordinates.
- **The sign of a computed NaN** between host and emulator: the midpoint of the two
  infinities is a NaN with another sign on x86 than on ARM. This is so without the
  patches, too. Without and with the patches the signs are equal.

## Stack and flash

| | Order | With the patches | Limit |
|---|---:|---:|---:|
| `line32` of `scripts/stack_usage.sh` | 3,360 | 3,360 | 3,700 |
| FRDM default image, text + data | 26,580 | 25,880 | 28,672 |
| FRDM image with `shield` | 32,808 | 32,560 | – |

The images grow or shrink by 4 bytes with the length of the build path.

Changes of 24 bytes or more in the other stack scripts: line chart with axes, grid
and legend 4,432 to 4,464 bytes, axes only 4,080 to 4,144 (`ticks.patch`).

Flash of the counting image, `floating-point`: `median` −28 bytes, `ticks` +508,
`solid-grid` −4, `joints` −212.

## Results on the tree with all patches

rustc 1.100.1, QEMU 8.2.2, on `1efe7c9` with the order's tree `f3880fb6`.
With `fill-cost` and `distance-colours` from `e289d8a` the tree is `c76098ff`; there
`check.sh` passes, and the counts and the FRDM images are the same.

| Check | Result |
|---|---|
| `cargo fmt --check` | pass |
| clippy with all targets and features, `-D warnings` | pass |
| `cargo +1.88.0 check --all-features` | pass |
| `thumbv6m-none-eabi` build with `no_std,basic-charts` | pass |
| `cargo test` | 2,932 passed, 0 failed, 70 ignored |
| `cargo test --all-features` | 4,309 passed, 0 failed, 118 ignored |
| `scripts/stack_usage.sh` | exit 0 |

`check.sh` runs only the first row, the unit tests of each backend and the probe.

## All counts

"Main" is `1efe7c9`, whose `src/` is that of `552c253`. Frame of 128x64 Rgb565
pixels in memory. Only the call is counted, not the setup. Two complete runs gave
the same counts.

| Operation | Backend | Main | Order | With the patches |
|---|---|---:|---:|---:|
| Median, 64 points | all five | 29,809 | 41,152 | 30,462 |
| Median, 1,024 points | all five | 244,927 | 680,267 | 275,591 |
| Axes, 0 to 20 (steps of 5) | floating-point | 114,070 | 127,717 | 111,757 |
|  | libm-math | 117,587 | 127,721 | 111,761 |
|  | fixed-point | 108,271 | 127,725 | 111,765 |
|  | integer-math | 118,619 | 127,725 | 111,765 |
|  | cordic-math | 114,313 | 127,717 | 111,757 |
| Axes, 0 to 1 (steps of 0.2) | floating-point | 31,696 | 98,717 | 83,513 |
|  | libm-math | 29,205 | 98,721 | 83,517 |
|  | fixed-point | 27,879 | 99,261 | 84,057 |
|  | integer-math | 38,435 | 98,713 | 83,509 |
|  | cordic-math | 35,297 | 98,721 | 83,517 |
| Axes, 0 to 2e11 (steps of 5e10) | floating-point | 375,197 | 291,865 | 283,833 |
|  | libm-math | 390,998 | 291,869 | 283,837 |
|  | fixed-point | 1,831,677 | 291,873 | 283,841 |
|  | integer-math | 2,341,209 | 291,873 | 283,841 |
|  | cordic-math | 376,158 | 291,865 | 283,833 |
| Solid grid | floating-point, libm-math | 21,158 | 23,826 | 22,417 |
|  | fixed-point | 21,171 | 23,904 | 22,443 |
|  | integer-math, cordic-math | 21,171 | 23,839 | 22,443 |
| Dashed grid | floating-point | 239,289 | 105,618 | 96,108 |
|  | libm-math | 247,154 | 105,651 | 96,141 |
|  | fixed-point | 276,126 | 105,683 | 96,095 |
|  | integer-math | 265,739 | 105,579 | 96,069 |
|  | cordic-math | 292,311 | 105,579 | 96,088 |
| Line, 1 pixel | all five | 39,555 | 39,099 | 39,099 |
| Line, 5 pixels | all five | 85,819 | 170,193 | 132,604 |
| Line, 15 pixels | all five | 148,020 | 332,487 | 225,397 |

- **The counts differ a little from those of the study** that found the four
  operations, because its test program is another one. The increases are the same
  ones.
- **Steps below 1 and very large steps:** main draws other ticks or labels there,
  which earlier steps of the order correct. Its counts are for another picture.
- **Lines of 1 pixel** draw no joints; they show that nothing was added.

## Counting again

```sh
$D/check.sh --apply-only --keep    # names two trees, before and after
$D/count.sh . <before> <after>     # 3 to 4 minutes
```

[count.sh](count.sh) builds [count.rs](probe/src/bin/count.rs) for each tree and
backend, with `opt-level = "s"` and LTO, and runs it with the QEMU plugin
[count.c](count.c). That counts the instructions between two marker functions. It
fetches `qemu-plugin.h` of the installed QEMU version if it is not there.

**Proof of the method:** a loop in assembly has 5 + 2n instructions between the
markers. The plugin counts 7 for n = 1, 2,005 for 1,000 and 2,000,005 for
1,000,000. `count.sh` fails if it does not.

## When landing

Each patch applies alone, in any order, once the step that it follows is in:

| Patch | After step | Changelog entry |
|---|---|---|
| `median.patch` | 4 | `- Median downsampling needs far fewer instructions on processors without an FPU` |
| `ticks.patch` | 25 | `- Drawing axes needs fewer instructions on processors without an FPU` |
| `solid-grid.patch` | 56 | `- Drawing grids needs fewer instructions` |
| `joints.patch` | 59 | `- Wide lines need fewer instructions for their joints` |

A patch that lands together with its step needs no entry of its own.
