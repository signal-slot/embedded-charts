# Flash size of plain line, scatter and stacked line charts

A line or scatter chart that sets no options still links the code behind them. A
plain line chart carries axes, ticks, grid, smoothing, area fill, markers, text
and a font. `src/` is held by other work, so the two patches that remove this code
are kept here as files. They were tested on `main` at `252c986` on 2026-12-27;
every number here was measured there.

The third fault, a sort in the stacked line chart, is fixed in the library since
`c401c441`. The check still builds that image and fails if the sort comes back.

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
four cores; `--backend all` takes several times as long.

| Exit status | Meaning |
|---|---|
| 0 | **Fixed library:** no plain chart links the unneeded code |
| 1 | **Open fault** (`main` today): a plain chart links it, and the patch removes it with the same pictures |
| 2 | Wrong usage, or a tool is missing |
| 3 | Build error |
| 4 | An emulator run timed out |
| 5 | Unexpected: a patch does not apply to a tree that has the fault, or does not help; the stacked line image links the sort again, for which there is no patch; a picture changed, is empty or is missing |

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

| Backend | line | scatter | stacked lines (no patch) |
|---|---|---|---|
| floating-point | 31,632 → 5,580 | 20,928 → 9,880 | 9,176 |
| libm-math | 32,396 → 5,520 | 21,196 → 9,880 | 9,176 |
| fixed-point | 32,900 → 5,528 | 21,548 → 9,880 | 9,176 |
| integer-math | 32,136 → 5,520 | 21,420 → 9,880 | 9,176 |
| cordic-math | 31,860 → 5,520 | 21,440 → 9,920 | 9,176 |

The line image changes by up to about 70 bytes from run to run, with the
directory of the copy.

## The patches

They touch one file each, are independent and change no public API.

| Patch | Change | Draft commit subject |
|---|---|---|
| [1](01-line-point-map.patch) `src/chart/line.rs` | The drawing code gets the axis ranges and margins by value (`PointMap`). Closures and functions that are not inlined kept the chart's address, so the compiler could not see that it has no axes or grid. | `perf: leave axes, grid and text out of a plain line chart's code` |
| [2](02-scatter-unused-code.patch) `src/chart/scatter.rs` | Size and colour mapping are called only if set; the connection pass is a function of its own; the constructors on the way are always inlined. | `perf: leave unused options out of a plain scatter chart's code` |

With both applied, `cargo fmt --check`, clippy with `-D warnings`,
`cargo test` (2,740 passed), `cargo test --all-features` (4,067 passed),
`cargo +1.88.0 check --all-features` and the thumbv6m-none-eabi build with
`no_std,basic-charts` pass.

## Stack

`scripts/stack_usage.sh` and `scripts/stack_usage_charts.sh` on a copy without and
with both patches: Cortex-M33 code on QEMU `mps2-an505`, bytes for one draw
including its data. All frame checksums are the same.

| Scenario | Without | With | Change |
|---|---|---|---|
| `line32` | 3,684 | 3,660 | -24 |
| `partsplain` (plain line) | 3,756 | 3,796 | +40 |
| `axesonly` | 3,960 | 4,000 | +40 |
| `legendaxesgrid` | 4,368 | 4,408 | +40 |
| `errorbars8` | 4,492 | 4,532 | +40 |
| `curve16` | 6,100 | 6,124 | +24 |
| `aa_line_bw` / `aa_line_565` | 3,768 / 3,776 | 3,800 / 3,800 | +32 / +24 |
| `smooth_line_bw` / `smooth_line_565` | 4,140 / 4,436 | 4,156 / 4,444 | +16 / +8 |
| `scatter32` | 3,696 | 3,656 | -40 |

The other scenarios do not change. Only floating-point was measured. Speed was
not measured.
