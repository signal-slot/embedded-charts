# Stack use and draw calls per chart type

## Purpose and background

[ROADMAP.md](../ROADMAP.md) (v0.5.0) and [hardware/README.md](../hardware/README.md)
record two lessons from the first board run: the stack use was too large for
small MCUs, and the pie chart was far slower than line and bar because it
drew pixel by pixel. The board scenarios only cover line, bar and pie. This
document applies the same measurements to the other chart types (gauge,
scatter, stacked, curve, heatmap, box plot, error bars, legend with axes and
grid, and dashboard layouts), and records what was fixed and what changed.

**Nothing in this document was measured on a board.** All numbers come from
the host (draw-call counts) and from QEMU (stack use). Board numbers may be
a few dozen bytes higher for the stack, and say nothing about time.

## Why the draw-call count matters

A panel without a frame buffer (for example an ST7789 or SSD1306 driven
directly) takes one bus transaction, with address window setup, per
`draw_iter` pixel, but one per rectangle for `fill_solid` and one per run for
`fill_contiguous`. A shape that reaches the target through `draw_iter`
costs time proportional to its pixel count, while the same shape drawn as
rectangles or spans costs time proportional to its height. This is why
per-pixel pie slices were slow and why they were changed to horizontal
spans. The aim is to find charts that still draw large areas, or many
1-px items, through `draw_iter`.

## Tools

Run from the repository root.

Stack use (QEMU, Cortex-M, one scenario per chart type):

```sh
scripts/stack_usage_charts.sh
scripts/stack_usage_charts.sh --max 4096   # fail if a scenario needs more
scripts/stack_usage_charts.sh --frames 10  # list the largest stack frames
```

It follows [tests/stack-usage/README.md](../tests/stack-usage/README.md): a
standalone `no_std` crate (`tests/stack-usage-charts`) built for
`thumbv8m.main-none-eabi` with the board profile, run on QEMU
`mps2-an505`. That README describes how QEMU is obtained and the stack
painting method. The existing line, bar and pie scenarios stay in
`scripts/stack_usage.sh`.

Draw calls (host):

```sh
cargo test --test chart_draw_call_counts -- --nocapture
cargo test --all-features --test chart_draw_call_counts -- --nocapture
```

The test counts calls on a recording `DrawTarget`, in the style of
`tests/draw_call_counts.rs` and `tests/render_base_draw_calls.rs`.

## What each number means

- **Stack beyond the data**: peak stack touched by one scenario function,
  minus the size of the data series the scenario holds on its own stack.
  This is what the library needs, measured by painting (a path the scenario
  does not take is not covered).
- **Calls**: the number of `DrawTarget` method calls (`draw_iter`,
  `fill_solid`, `fill_contiguous`, `clear`) for one `draw`.
- **draw_iter pixels**: the number of pixels delivered through `draw_iter`
  in that draw. It is the part that costs time per pixel on a panel
  without a frame buffer.

## How pixel identity is guaranteed

Each fix must not change the output. Before a chart is changed, a baseline
test pins its pixels, like `tests/pie_render_baseline.rs`: the chart is drawn
into a fixed-size buffer and an FNV-1a hash (plus the lit-pixel count) is
compared with a constant. Chart types whose geometry goes through the math
backend have one pinned value per backend (`cargo test` with each of the
math features), so a change has to produce the same hash under every
backend. The stack scenarios also print the frame buffer hash, so a change
to the rendering shows up next to the stack numbers.

Every change also has to pass `cargo fmt --check`, clippy with all
features, the tests with default and all features, `cargo +1.88.0 check`
and the `thumbv6m` `no_std` build, and must not add alloc use.

## Results

`TBD` cells are filled in by a later item. "Before" is the commit before the
fix of that chart, "after" the commit after it; charts that are only
measured have the same value in both columns.

### 128x64 BinaryColor

| Chart | stack before | stack after | calls before | calls after | draw_iter pixels before | draw_iter pixels after |
|---|---|---|---|---|---|---|
| gauge | TBD | TBD | TBD | TBD | TBD | TBD |
| scatter | TBD | TBD | TBD | TBD | TBD | TBD |
| stacked | TBD | TBD | TBD | TBD | TBD | TBD |
| curve | TBD | TBD | TBD | TBD | TBD | TBD |
| heatmap | TBD | TBD | TBD | TBD | TBD | TBD |
| box plot | TBD | TBD | TBD | TBD | TBD | TBD |
| error bars | TBD | TBD | TBD | TBD | TBD | TBD |
| legend + axes + grid | TBD | TBD | TBD | TBD | TBD | TBD |
| dashboard layout | TBD | TBD | TBD | TBD | TBD | TBD |

### 320x240 Rgb565

| Chart | stack before | stack after | calls before | calls after | draw_iter pixels before | draw_iter pixels after |
|---|---|---|---|---|---|---|
| gauge | TBD | TBD | TBD | TBD | TBD | TBD |
| scatter | TBD | TBD | TBD | TBD | TBD | TBD |
| stacked | TBD | TBD | TBD | TBD | TBD | TBD |
| curve | TBD | TBD | TBD | TBD | TBD | TBD |
| heatmap | TBD | TBD | TBD | TBD | TBD | TBD |
| box plot | TBD | TBD | TBD | TBD | TBD | TBD |
| error bars | TBD | TBD | TBD | TBD | TBD | TBD |
| legend + axes + grid | TBD | TBD | TBD | TBD | TBD | TBD |
| dashboard layout | TBD | TBD | TBD | TBD | TBD | TBD |
