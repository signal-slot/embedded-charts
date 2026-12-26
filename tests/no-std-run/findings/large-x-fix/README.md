# Finding: `LineChart` can draw large x and y values with every backend

**State:** the fault is present on main (`7e4d971`).
[`line-large-values.patch`](line-large-values.patch) repairs it for
`fixed-point` and `integer-math` and leaves pictures of small values as they
are. It is not applied, because `src/` is held by other work.

Nothing here ran on a board. "Target" is thumbv6m-none-eabi code on QEMU
`mps2-an385`, a Cortex-M3 running Cortex-M0 code.

## The fault

`LineView::transform_point` (`src/chart/line.rs:519-567`) converts x, y and the
data bounds or axis ranges to the backend's `Number`, and back to `f32` before
it uses them. `I16F16` saturates at 32 768, and `i32` thousandths come back
rounded, then saturate at 2 147 483. `CurveChart` uses the same function.

`transform_point_f32`, the anti-aliased path, needs no change: the
`anti-aliasing` feature enables `floating-point`, whose `Number` is `f32`.

## First wrong value

64 samples in a 128x64 frame, a triangle wave of height 8 and period 16. The
right picture is the same window at small values. The number is the largest x or
y in the first window whose picture differs in any pixel.

| Backend | x before | x after | y before | y after |
|---|---|---|---|---|
| `fixed-point` | 32 769 | 16 777 217 | 32 769 | 16 777 217 |
| `integer-math` | 134 219 | 16 777 217 | 268 441 | 16 777 217 |
| `floating-point` | 16 777 217 | 16 777 217 | 16 777 217 | 16 777 217 |
| `libm-math` | 16 777 217 | 16 777 217 | 16 777 217 | 16 777 217 |
| `cordic-math` | 16 777 217 | 16 777 217 | 16 777 217 | 16 777 217 |

Every window from 64 up to the first wrong one was drawn (`check.sh --full`).

What is left is the limit of `f32`: above 2^24 neighbouring whole numbers are
equal. The `integer-math` onset on y depends on the shape of the data.

## The patch

A new private function `plot_value` reads each value. From 2^15 on it returns
the `f32` unchanged; below that it does the round trip through `Number` as
before. Infinity and NaN also go the old way. No public API and no `alloc`.

### Why not simply read `f32` everywhere

That was the first idea. It gives the same limits, and is smaller and faster,
but it changes pictures of small values that have a fraction, because the round
trip rounds them to 1/65 536 or cuts them to 1/1000. Of 15 000 seeded pictures
at small values (`src/pictures.rs`: five kinds of data, five looks of
`LineChart` and a `CurveChart`):

| | Plain idea | The patch |
|---|---|---|
| `fixed-point`: pictures changed | 2089 | 0 |
| `integer-math`: pictures changed | 5414 | 0 |
| `f32` backends: pictures changed | 0 | 0 |

With whole numbers the plain idea changed none. Of the pictures it changed, 2056
(`fixed-point`) and 973 (`integer-math`) became equal to those of
`floating-point`; 11 and 68 were equal before. So it would be the better patch
if changed pictures are acceptable: let `plot_value` always return `value`, and
store two baselines again (see below).

## Cost on thumbv6m-none-eabi

Image: `src/bin/size.rs`, a firmware that draws one line chart, with
`opt-level = "s"` and LTO; code and read-only data in bytes. Instructions:
**emulator counts** (`-icount shift=0`) for one frame with 64 points, drawing
into memory included. They are not measurements and not cycles.

| | `fixed-point` image | instructions | `integer-math` image | instructions |
|---|---|---|---|---|
| before | 28 732 | 326 630 | 27 272 | 444 508 |
| **the patch** | 28 804 | 318 844 | 27 496 | 448 732 |
| plain idea | 27 172 | 246 314 | 26 712 | 278 790 |

So per point the patch takes about 120 instructions fewer with `fixed-point` and
66 more (1 % of the frame) with `integer-math`: the extra comparisons work on the
bits, without soft-float calls, and fewer conversions back to `f32` remain. It
adds 72 and 224 bytes. The plain idea would save about 1250 and 2600
instructions per point.

For the three `f32` backends the image size and the count do not change.

## Tests and baselines

**The patch changes no existing test or baseline.** All of these pass with it:

- `cargo test` (2448 tests with its own two) and `cargo test --all-features` (3591);
- `cargo test --no-default-features --features basic-charts,<backend>`, as in
  `ci.yml`, for `libm-math`, `fixed-point`, `integer-math` and `cordic-math`;
- all tests with every chart feature, for `fixed-point` and `integer-math`;
- the robustness tests in all six variants of `robustness.yml` (1024 cases);
- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo +1.88.0 check --all-features`, `cargo doc`, and the thumbv6m-none-eabi
  build with `no_std,basic-charts`.

**The plain idea breaks two `integer-math` baselines:** `smooth_line_binary` in
`tests/aa_clipped_targets.rs` and `smoothed_fill_pixels_are_pinned` in
`tests/smoothed_fill_baseline.rs`. It passes `cargo test`, `cargo test
--all-features` and the `libm-math` and `fixed-point` suites; `cordic-math` was
not run with it.

The patch adds `tests/line_large_values.rs`. Without the patch both of its tests
fail with `fixed-point` and `integer-math`.

## Limits of the result

- Smoothed lines and `CurveChart` still differ from the small-value picture
  earlier than 2^24, with every backend, because the interpolated points
  between the samples need the lost fraction bits. Of five offsets tried
  (40 000, 200 000, 1 000 000, 3 000 000, 8 000 000), the first that differs:

  | | on x | on y |
  |---|---|---|
  | `floating-point`, `fixed-point` | 8 000 000 | 1 000 000 |
  | `integer-math`, smoothed line | 8 000 000 | 3 000 000 |
  | `integer-math`, `CurveChart` | 8 000 000 | 1 000 000 |

- A chart with its own axis range that ends on a fraction differs at 8 000 000
  on x, with every backend, for the same reason.
- A `fixed-point` or `integer-math` picture with fractional values of 32 768 or
  more can change, towards that of `floating-point`.
- Ticks, labels and grid of the axes, and other chart types, were not looked at.

## Running it

```sh
./check.sh                          # this tree
./check.sh --host-only              # no image sizes, no QEMU
./check.sh --full                   # draw every window up to 2^24
./check.sh /path/to/other/checkout
```

The script copies the library twice under `$TMPDIR` (which must be set), applies
the patch to one copy, and builds each in its own target directory. It checks
the limits above, that no picture of small values changed, that the target draws
the same pictures as the host, and the patch's own test. It needs the Rust target
`thumbv6m-none-eabi`, `qemu-system-arm` and `size` (binutils). It takes
about two and a half minutes on four cores, with `--full` 16.

| Status | Meaning |
|---|---|
| 0 | the library tree draws large values correctly |
| 1 | the known fault is still in the library tree, and the patch repairs it |
| 2 | wrong usage, or a tool is missing |
| 3 | build error |
| 4 | a program timed out (`RUN_TIMEOUT`, default 120 s, with `--full` 1800 s) |
| 5 | unexpected result: another limit, a changed small picture, the patch does not apply or does not help, or a failed step of the script |

On `7e4d971` the status is **1**. On a tree with the patch applied it is 0; the
script then builds that tree alone and prints it as `before`.

## When it is applied

Changelog line:

> **`LineChart` and `CurveChart` draw large x and y values correctly with `fixed-point` and `integer-math`.** Whole numbers are right up to 16 777 216, as with the other backends. Before, a `fixed-point` chart was wrong from 32 769 and an `integer-math` chart from about 134 219.
