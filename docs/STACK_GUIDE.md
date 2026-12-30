# How much stack does a chart need?

Use this to judge whether a chart fits a small microcontroller, for example one
with 24 KiB (24576 bytes) of RAM. The details are in two dated records:
[drawing][draw] and [data handling][data].

**These figures come from an emulated Cortex-M33 (QEMU), not from a board.**

## Stack peak per chart type

One draw into a 128x64 `BinaryColor` frame buffer, rounded up to the next
0.5 KiB. Measured with [`scripts/stack_usage_charts.sh`][script] at commit
`0c53160`, target `thumbv8m.main-none-eabi`, rustc 1.101.0 (release,
`opt-level = "s"`, LTO, `floating-point` backend, QEMU 8.2.2).

| Chart (what was drawn) | Approximate peak |
|---|---:|
| Line chart, 32 points (for comparison) | 4.0 KiB |
| Gauge: semicircle with threshold zones | 3.0 KiB |
| Scatter, 32 points | 4.0 KiB |
| Stacked bars, 3 layers x 6, data returned by value | 36.0 KiB |
| Stacked lines, 3 layers x 16, data returned by value | 36.0 KiB |
| Stacked bars, data filled in place (draw call) | 17.5 KiB |
| Stacked lines, data filled in place (draw call) | 18.0 KiB |
| Curve, 16 points | 5.5 KiB |
| Heatmap, 8x4 | 0.5 KiB |
| Box plot, 5 categories | 1.0 KiB |
| Error bars, 8 points, over a line chart | 4.5 KiB |
| Line chart with legend, axes and grid | 4.5 KiB |

A peak **includes** the library's frames and what the measured scenario holds on
its stack: its data and the chart values. A 256-point series is 2092 bytes, a
line-style chart value about 1 KB (scatter 1064, curve 1020).

It **leaves out** your own frames below the draw, interrupt handlers, the
display driver, the frame buffer and static RAM. Add those, and leave a margin:
other options, sizes and compilers give other numbers (in the same run, the
scatter chart with axes and a tick-based grid took 3984 bytes).
`thumbv6m` (Cortex-M0) was not measured.

## What makes the stack grow, and what to do

**Large values returned by value.** `StackedData<Point2D, 256>` is 17052 bytes,
however few points and layers you use. A function that returns it can hold two
copies at once: that is the 36 KiB above, which does not fit in 24 KiB. Pass
`&mut StackedData` to the function that fills it, or keep it in a `static`.
Filled in place, filling and building still peaked at about 19.5 KiB, so on a
24 KiB part a stacked chart leaves very little; consider another chart.
(`add_layer` still takes each series by value.)

**Values that live on the stack.** In the scatter scenario the series and the
chart value are most of a 3192-byte frame (the script with `--frames 40`,
commit `0c53160`). A chart draws from a `&` reference, so build the
chart once, keep one series, and refill it (second sample below) instead of
making new ones in deeper functions. Moving a value to a `static` takes it off
the stack but not out of RAM: budget it as static RAM.

**Series capacity.** Line, curve, bar, pie and scatter charts take a
`StaticDataSeries<Point2D, 256>`: 32 points cost the same as 256, and every
extra series you keep costs another 2092 bytes (the gauge's series holds one
point). Where you can choose the capacity (`HeatmapData`, `BoxPlotData`,
`ErrorBarData` and the data pipeline), choose what the data needs. For example, a
`StreamingDataPipeline<Point2D, N>` is 18352 bytes for `N` = 256 and 2992 for
`N` = 16.

**By-value data methods.** With animations, `value_at` on an animated 256-point
series peaked at 12664 bytes and `value_into`, which writes into your own
series, at 8512 (`scripts/stack_usage_data.sh`, commit `0c53160`, rustc
1.101.0; method in the [record][data]). The pipeline sizes above are from the
same run.

**Long curves.** A curve has `(points - 1) * subdivisions + 1` interpolated
points (open curve; default 8 subdivisions). Up to 128 it uses a smaller
buffer: 121 points (16 data points) took 5244 bytes, 129 (17) took 6268
(commit `0c53160`; for 129 the `curve16` scenario was edited temporarily to
17 points). Use up to 16 points, or lower `subdivisions`.

**Extra parts.** For a 32-point line chart, the grid added most: 4992 bytes
against 3724 without it. Axes alone gave 3952, a `DefaultLegend` alone 3832,
all three 5048 (same run as the table). These rows, and the table's line chart
row, are from one image; do not compare them with the table's legend row.

**Legend builder chains.** Without a chart, a 3-entry `StandardLegend` took
1796 bytes from `StandardLegendBuilder` and 1960 from `StandardLegend::new`
with `add_entry`. Long chains are different: 16 entries in one builder chain
took 22388 bytes, nearly all of a 24 KiB part, against 2064 with `add_entry`
(that one from a temporary edit of the `legendbuilder16` scenario). An 8-entry
`CompactLegendBuilder` chain took 3088 bytes. For many `StandardLegend`
entries, use `add_entry`. (Same run as the table.)

**Math backend.** It hardly matters: across the script's scenarios the five
backends differed by at most 32 bytes, on the gauge and dashboard ones
(`--backend`, commit `0c53160`, rustc 1.101.0). Choose it for other reasons.

## Samples

Neither needs `alloc` or `unsafe`. A `HeatmapData` can be built in a `static`
at compile time (feature `heatmap`):

```rust
// In a `static`: the values are not on the stack.
static TEMPERATURES: HeatmapData<4, 2> =
    HeatmapData::from_rows([[18.0, 19.5, 21.0, 22.5], [20.0, 23.0, 26.0, 27.0]]);

fn draw_temperatures<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = BinaryColor>,
{
    let ramp = ColorRamp::<BinaryColor, 8>::from_colors(&[BinaryColor::Off, BinaryColor::On])?;
    let chart = HeatmapChart::<BinaryColor>::builder().ramp(ramp).build()?;
    let area = display.bounding_box();
    chart.draw(&TEMPERATURES, area, display)
}
```

`StaticDataSeries` and `StackedData` have no `const` constructor. To put one in
a `static` and fill it at run time you need a cell that hands out `&mut`, from
your HAL, RTOS or a crate such as `static_cell`. Otherwise keep it where it
lives for the whole program and pass it down (feature `line`):

```rust
// Fills the caller's series. It does not return one.
fn fill(series: &mut Series, samples: &[f32]) -> ChartResult<()> {
    series.clear();
    for (i, &y) in samples.iter().enumerate() {
        series.push(Point2D::new(i as f32, y))?;
    }
    Ok(())
}

// Keep one `series` and one `chart` and pass them in for every frame.
fn redraw<D>(
    display: &mut D,
    chart: &LineChart<BinaryColor>,
    series: &mut Series,
    samples: &[f32],
) -> ChartResult<()>
where
    D: DrawTarget<Color = BinaryColor>,
{
    fill(series, samples)?;
    let area = display.bounding_box();
    chart.draw(series, chart.config(), area, display)
}
```

Here `Series` is `StaticDataSeries<Point2D, 256>`.

## Measure your own program

**Paint the stack.** With interrupts off, write a pattern such as `0xA5A5A5A5`
over the free RAM below the stack pointer. Turn interrupts on again, run your
program, then look
from the bottom for the first word that changed: the distance from there to the top of
the stack is what was used. This includes your frames and driver, and
interrupts that ran. It only covers the paths that ran, so draw your worst
case. This needs a little `unsafe` code in your firmware.

**Or add a scenario to the harness.** In
[`tests/stack-usage-charts`][harness], write an `#[inline(never)]` function like
the ones in `src/main.rs` (and enable your chart's library feature in its
`Cargo.toml` if it is not there), add a `measure("name", ...)` call to `main`,
raise `EXPECTED_ROWS` in the script by one, and run
`scripts/stack_usage_charts.sh`. It runs in QEMU, so no board is needed.

[draw]: https://github.com/signal-slot/embedded-charts/blob/main/docs/STACK_AND_DRAW_CALLS.md
[data]: https://github.com/signal-slot/embedded-charts/blob/main/docs/STACK_DATA_PATHS.md
[script]: https://github.com/signal-slot/embedded-charts/blob/main/scripts/stack_usage_charts.sh
[harness]: https://github.com/signal-slot/embedded-charts/blob/main/tests/stack-usage-charts/README.md
