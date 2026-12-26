# Flash size of plain line, scatter and stacked line charts

A chart that sets no options still links the code behind them. A plain line
chart carries axes, ticks, grid, smoothing, area fill, markers, text and a font.
`src/` is held by other work, so the three patches that remove this code are kept
here as files. They were tested on `main` at `b0995fb4` on 2026-12-26.

Everything here was built for `thumbv6m-none-eabi` and run on QEMU `mps2-an385`,
a Cortex-M3 running Cortex-M0 code. Nothing was run on a board.

## Check

```sh
tests/no-std-run/findings/chart-size/check.sh                  # HEAD, floating-point
tests/no-std-run/findings/chart-size/check.sh --backend all    # all five maths backends
tests/no-std-run/findings/chart-size/check.sh <commit>         # another version of the library
```

The script copies the committed tree twice, applies the patches to the second
copy, builds the same images in both and compares size, symbols and picture
checksums. No checksum or size is stored. It needs `qemu-system-arm`, `nm`,
`size` and `rustup target add thumbv6m-none-eabi`, and takes about 30 seconds on
four cores (`--backend all`: 75 seconds).

| Exit status | Meaning |
|---|---|
| 0 | **Fixed library:** no plain chart links the unneeded code |
| 1 | **Open fault** (`main` today): a plain chart links it, and the patch removes it with the same pictures |
| 2 | Wrong usage, or a tool is missing |
| 3 | Build error |
| 4 | An emulator run timed out |
| 5 | Unexpected: a patch does not apply to a tree that has the fault, or does not help; a picture changed, is empty or is missing |

The status depends on symbols, not on a size limit:

| Image | Symbols it must not have |
|---|---|
| `line` | modules `mono_font` and `axes` |
| `scatter` | collisions, dashed and clipped connections, size and colour mapping |
| `stacked_lines` | `core::slice::sort` |

A sixteen-picture image, `options`, draws the charts with axes, grid, smoothing,
fill, markers, connections, mappings, collisions and steep layers, because the
patches move that code. It has no size goal.

The images build the chart **before** the data goes through `black_box`. In the
other order the compiler removes most of the unused code by itself, which hides
the fault.

## Sizes

Bytes of `.vector_table`, `.text`, `.rodata` and `.data` above an image without a
chart (1,424 bytes); rustc 1.100.1, `opt-level = "s"`, LTO.

| Backend | line | scatter | stacked lines |
|---|---|---|---|
| floating-point | 23,228 → 5,520 | 20,780 → 9,884 | 10,752 → 8,372 |
| libm-math | 23,976 → 5,504 | 21,048 → 9,884 | 10,752 → 8,372 |
| fixed-point | 27,888 → 7,668 | 21,576 → 9,880 | 10,752 → 8,372 |
| integer-math | 25,532 → 6,416 | 21,312 → 9,924 | 10,752 → 8,372 |
| cordic-math | 24,792 → 5,504 | 21,252 → 9,884 | 10,752 → 8,372 |

The line image changes by up to about 70 bytes from run to run, with the
directory of the copy. The study that found the fault measured 22,668 → 4,884,
20,140 → 9,268 and 10,528 → 8,144 with its own images.

## The patches

They touch one file each, are independent and change no public API.

| Patch | Change | Draft commit subject |
|---|---|---|
| [1](01-line-point-map.patch) `src/chart/line.rs` | The drawing code gets the axis ranges and margins by value (`PointMap`). Closures and functions that are not inlined kept the chart's address, so the compiler could not see that it has no axes or grid. | `perf: leave axes, grid and text out of a plain line chart's code` |
| [2](02-scatter-unused-code.patch) `src/chart/scatter.rs` | Size and colour mapping are called only if set; the connection pass is a function of its own; the constructors on the way are always inlined. | `perf: leave unused options out of a plain scatter chart's code` |
| [3](03-stacked-min-max.patch) `src/chart/stacked.rs` | A row of the area fill takes the smallest and largest of at most three numbers instead of sorting them. | `perf: fill stacked line charts without a sort` |

With all three applied, `cargo fmt --check`, clippy with `-D warnings`,
`cargo test` (2,451 passed), `cargo test --all-features` (3,594 passed),
`cargo +1.88.0 check --all-features` and the thumbv6m-none-eabi build with
`no_std,basic-charts` pass.

## Stack

`scripts/stack_usage.sh` and `scripts/stack_usage_charts.sh` on a copy without and
with the three patches: Cortex-M33 code on QEMU `mps2-an505`, bytes for one draw
including its data. All frame checksums are the same.

| Scenario | Without | With | Change |
|---|---|---|---|
| `line32` | 3,684 | 3,660 | -24 |
| `partsplain` (plain line) | 3,764 | 3,796 | +32 |
| `axesonly` | 3,968 | 4,000 | +32 |
| `legendaxesgrid` | 4,432 | 4,456 | +24 |
| `errorbars8` | 4,556 | 4,580 | +24 |
| `curve16` | 6,028 | 6,052 | +24 |
| `aa_line_bw` / `aa_line_565` | 3,768 / 3,776 | 3,800 / 3,800 | +32 / +24 |
| `smooth_line_bw` / `smooth_line_565` | 4,140 / 4,436 | 4,156 / 4,444 | +16 / +8 |
| `scatter32` | 3,696 | 3,656 | -40 |
| `stackedline3x16` | 36,620 | 36,620 | 0 |

The other scenarios do not change. `stack_usage_charts.sh` gives the same changes
with each of the five backends; the absolute numbers differ slightly. Speed was
not measured.

## Branches in review

These are the 36 branches in this clone that change one of the three files; the
remote has more, which were not read. "Conflicts" means that the patch does not
apply and that a merge conflicts in the file. The sizes are those of the branch
merged with `main`, floating-point.

**Patch 1, line.** The branches build on each other:

| Branch `connected/…` | Patch 1 | Plain line without it |
|---|---|---|
| `01a2af96-6a97-7110-b0a1-d3ef1520f31e`, `01a2b15b-8503-7581-9d2b-37c384194554` | applies | 23,216, with it 5,504 |
| `01a2b15b-8c60-710f-a2e9-3eceb3486421`, `01a2b188-5924-7126-946d-f0704b0d7f18`, `01a2b188-5f20-74b0-8a7b-14d66e4a526e` | conflicts (`eee2478`) | 23,188 |
| `01a2b188-52f6-7718-bb4d-cd9ad55ecbf0` | conflicts | 23,216 |
| `01a2b19b-0701-72c6-ad1c-2497e20eefc2` | conflicts | 24,828 |
| `01a2b1e2-0962-7591-8c75-d263d83c9734`, `01a2b1c0-7a19-73e2-b21b-593dce1708ed`, `01a2b1e2-0264-7125-8421-0b1223bc7162` | conflicts, **not needed** | 5,520 |
| `01a2b1f4-cf9c-71c3-ba32-b074b16dde36` | conflicts, **not needed** | 6,560 |

From `7e65f85` on, the plain line image has no axes or font symbols even without
the patch. Checked with all five backends on `01a2b1e2-0962` and `01a2b1f4`. That
commit was not made for size, so run the check again after it lands. The old local
branch `test/axes-coverage-improvement` (2025-06) conflicts with `main` itself.

**Patch 2, scatter:**

| Branch `connected/…` | Patch 2 |
|---|---|
| `01a2a76a-026f-7762-9bd3-256d831abce0`, `01a2acfd-f2e9-74a0-83c4-1cc7733ddafb`, `01a2ad45-1b58-735d-ba10-958ee1b2ac69`, `01a2ad7c-c2ed-7446-a7ad-546940ac8a63` | conflicts in one place |
| the other 16 that change `scatter.rs` | applies |

The conflict is a new last argument of `calculate_point_color`. Keep the patch's
version and add the argument (`farthest_squared` on `01a2ad7c`):

```rust
if self.style.color_mapping.is_some() {
    point_style.color = self.calculate_point_color(&point, index, data_bounds, farthest);
}
```

Tested this way, with the same pictures: `01a2ad45` 20,940 → 12,096 and
`01a2ad7c` 21,020 → 9,964 bytes, without the unneeded symbols.

**Patch 3, stacked lines:**

| Branch `connected/…` | Patch 3 |
|---|---|
| `01a2a255-7da4-7617-aef5-bcb233cf9955`, `01a2a852-9044-750b-ac45-3e8782c78260`, `01a2b173-db4b-7298-aaca-f90a5dab525b` | conflicts, **not needed**: "fill stacked line charts with one span per row" removes the sort too (9,176 bytes) |
| `01a29f96-d4dd-71a0-ade9-a4df5719e959` | applies; its change is already in `main` |

If a "not needed" branch lands first, drop the patch: the script then reports
that chart as fixed.
