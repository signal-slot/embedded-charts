# Finding: stacked lines find every edge in 64 bits

**State:** open on main (`a6d866a`). [`stacked-edges.patch`](stacked-edges.patch)
is not applied, because `src/chart/stacked.rs` belongs to other work.

`AnimatedStackedLineChart` fills the segment between two neighbouring points row
by row. For each row, `line_intersection_x` finds where an edge crosses it, with
a 64-bit subtraction, two 64-bit products and a 64-bit division. A Cortex-M has
no instruction for that division, and ARMv6-M has none for the product either.

Nothing here ran on a board. The instruction and stack figures are emulated.

## The patch

When both lengths of an edge, `dx` and `den`, lie in `-16383..=16383`, the same
formula runs in `i32`. Longer edges, and lengths that do not fit `i32`, keep the
64-bit path. No public API change, no `alloc`. The patch starts with its commit
message, `Changelog:` entry included.

**It cannot overflow.** The row lies between the two ends, so
`|y - start.y| <= |den|`, and `2 * num + den` is at most
2 × 16383² + 16383 = 536,821,761. The result lies between `start.x` and `end.x`.
A limit of 32,767 would still be safe; the patch keeps the smaller one.

## Running it

```sh
./check.sh                          # all features and the five maths backends
./check.sh fixed-point              # one configuration
./check.sh --tree /path/to/checkout
./check.sh --self-test              # damages the patch in four ways
```

It copies the library under `$TMPDIR` (which must be set) and applies the patch.
It then does two things:

- It cuts `line_intersection_x` out of `src/chart/stacked.rs` as it is without
  and with the patch, and compares the two with overflow and debug checks on:
  50,142,428 comparisons, 30,781,922 with both lengths within the limit. They
  cover every edge up to 48 pixels long at every row, also against the `i32`
  limits; both sides of 16,383 and of 32,767; a million seeded random edges of
  lengths up to 2^30; and lengths that do not fit `i32` on one axis.
- It runs `tests/stacked_*.rs` and the tests inside `chart::stacked` with the
  patch.

`--self-test` rounds halves down, rounds towards zero, widens the limit to one
that overflows, and changes a context line. The first three end with status 1,
the last with 3.

Edges with two lengths near 2^32 are not compared: there the 64-bit product
overflows without the patch already.

## Results

At `a6d866a` with the patch, rustc 1.101.0:

| Check | Result |
|---|---|
| `check.sh`, all features | 91 passed, 0 failed |
| `check.sh`, each of the five backends | 90 passed, 0 failed |
| `cargo test` | 3,582 passed, 0 failed, 63 ignored |
| `cargo test --all-features` | 5,313 passed, 0 failed, 113 ignored |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| `cargo +1.88.0 check --all-features` | builds |
| thumbv6m-none-eabi, `no_std,basic-charts,stacked-charts` | builds |

## Cost

All at `a6d866a`, without and with the patch.

**Instructions for one frame**, `scripts/instr_count.sh` (QEMU 8.2.2
`mps2-an505`, thumbv8m.main-none-eabi, rustc 1.101.0), scene `stackedline3x16`.
The five backends give the same figures.

| | Without | With | Change |
|---|---:|---:|---:|
| ARMv8-M | 698,800 | 498,000 | -29 % |

The script builds for ARMv8-M only. On ARMv6-M a study with its own port of the
harness, at `d80a615`, measured 1,201,160 → 827,520 (-31 %). That was not
repeated here.

Fill calls (853) and `draw_iter` pixels (910) do not change.

**Stack**, `scripts/stack_usage_charts.sh` (same machine and compiler), bytes,
the same under the five backends:

| Scenario | Without | With |
|---|---:|---:|
| `stackedline3x16` | 36,756 | 36,756 |
| `stackedlineinplace` (data in place, draw call) | 18,184 | 18,288 |
| Setup, stacked lines | 19,908 | 19,908 |

No other row of the table changes, and the frame checksums are the same.

**Flash**, `scripts/flash_size_check.sh`, program `stacked-line`, bytes. Both
sides were built in the same directory: the paths are part of the image.

| Compiler | | thumbv6m `s` | thumbv6m `z` | thumbv7em `s` | thumbv7em `z` |
|---|---|---:|---:|---:|---:|
| 1.101.0 | without | 10,004 | 9,644 | 7,772 | 7,312 |
| 1.101.0 | with | 10,852 | 9,792 | 8,576 | 7,420 |
| 1.88.0 | without | 10,276 | 10,104 | 7,968 | 7,544 |
| 1.88.0 | with | 11,184 | 10,248 | 8,808 | 7,644 |

So the speed costs 804 to 908 bytes at `opt-level = "s"` and 100 to 148 at `"z"`.
No other program uses the changed code.

### A variant for the owner to weigh

The patch as above, plus `#[inline(never)]` on `line_intersection_x`, is **not**
in the patch file, and `check.sh` does not test it. It was only measured:

| | Patch | Patch, out of line |
|---|---:|---:|
| Instructions, `stackedline3x16` | 498,000 | 581,350 (-17 % against main) |
| `stackedlineinplace` stack | 18,288 | 18,048 |
| Flash, 1.101.0: thumbv6m `s` / `z` | 10,852 / 9,792 | 9,492 / 9,788 |
| Flash, 1.101.0: thumbv7em `s` / `z` | 8,576 / 7,420 | 7,156 / 7,424 |
| Flash, 1.88.0: thumbv6m `s` / `z` | 11,184 / 10,248 | 9,780 / 10,240 |
| Flash, 1.88.0: thumbv7em `s` / `z` | 8,808 / 7,644 | 7,296 / 7,640 |

It saves less time, but at `"s"` the program is smaller than on main.

## What remains: the work grows with the points, not with the picture

The patch makes each crossing cheaper. It does not reduce their number.
`draw_stacked_areas` walks, for every layer and every segment, all rows from the
highest to the lowest of the segment's four corners, and `draw_filled_quad` asks
for five crossings in each row (the diagonal and four sides). Segments that
share rows repeat the work, however narrow they are: a layer of height `h` with
`n` points costs about `5 * h * (n - 1)` calls, and one fill call per row and
segment.

Measured with the data of `stackedline3x16` and more points (3 layers, the same
128x64 frame; pixels counted on the host):

| Points | Instructions without | with | Fill calls | Pixels written by fills | Different pixels drawn |
|---:|---:|---:|---:|---:|---:|
| 16 | 698,800 | 498,000 | 853 | 4,472 | 3,837 |
| 32 | 1,441,650 | 1,020,850 | 1,774 | 5,377 | 3,996 |
| 64 | 2,911,800 | 2,059,550 | 3,605 | 7,206 | 4,198 |
| 128 | 5,884,700 | 4,156,100 | 7,296 | 10,889 | 4,433 |
| 255 | 11,787,800 | 8,321,900 | 14,639 | 18,219 | 4,629 |

From 16 to 255 points the instructions grow 17 times and the pixels drawn by a
fifth. At 255 points the plot has more segments than columns, and neighbouring
segments write the same columns again. An earlier study measured 47 million
instructions for 3 layers of 256 points.

A fill that walks each row or column of a layer once would cost in proportion to
the picture. That changes how the layers are filled, has to keep the pixels
`tests/stacked_line_spans.rs` pins, and is not part of this patch.
