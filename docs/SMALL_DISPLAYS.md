# Charts on very small displays

Settings for viewports of 128x64, 128x32, 96x64, 72x40, 64x48 and 96x16 pixels.

The default settings suit larger displays. At 96x16 the default 10 px margins
leave no plot, and `draw` still returns `Ok`. The default gauge is larger than
every one of these sizes.

**What is checked.** `tests/small_display_settings.rs` makes the calls in this
guide at each size, with `Rgb565` and in part with `BinaryColor`, and checks
that something is drawn, that nothing is written outside the viewport, that the
plot area is not empty and that the picture is not squeezed into a corner or a
single row. It does not check where each value lands, nor whether text covers
data. Statements marked **(not in the test)** are not covered by it; most come
from a study of the library's pictures at these sizes, with the data of that
study. Longer labels and titles need more room. All of this is about the pixels
the library writes, not about any particular display.

## Recommended settings

`view` is the chart's viewport, `w` and `h` are its width and height.

| Chart | Settings |
|---|---|
| line | `.margins(Margins::all(1))` |
| smoothed line | `.smooth(true).margins(Margins::symmetric(1, h.div_ceil(10)))` |
| curve | `.margins(Margins::all(1))` and two axes that draw nothing |
| bar | `.colors(&[color]).spacing(1).bar_width(BarWidth::Percentage(1.0))`, config margins 0 |
| pie | defaults, without a title |
| donut | `.balanced_donut()`, without a title |
| scatter | `.point_size(3).margins(Margins::all(2))` |
| gauge | upper half circle, see below; not usable at 96x16 |
| stacked bars | `.margins(Margins::all(1)).spacing(1)` |
| stacked lines | `.margins(Margins::all(1)).line_width(1)` |
| heatmap | defaults; `.ramp(..)` is required anyway |
| box plot | `.margins(Margins::all(1))` |
| error bars | `.margins(Margins::all(2)).cap_width(3)` |

Keep the smoothed line's top and bottom margins: the curve swings past its
data, and with margins of 1 px it can be drawn outside the viewport
**(not in the test)**.

### Line and smoothed line

```rust
let line = LineChart::<Rgb565>::builder()
    .margins(Margins::all(1))
    .build()?;
line.draw(&data, line.config(), view, &mut display)?;

let smoothed = LineChart::<Rgb565>::builder()
    .smooth(true)
    .margins(Margins::symmetric(1, view.size.height.div_ceil(10)))
    .build()?;
smoothed.draw(&data, smoothed.config(), view, &mut display)?;
```

### Curve

A curve chart uses its margins only when it has axes or a grid. Give it axes
that draw nothing, with the ranges of your data:

```rust
let x = LinearAxisBuilder::<f32, Rgb565>::new(AxisOrientation::Horizontal, AxisPosition::Bottom)
    .range(0.0, 7.0)
    .show_line(false)
    .show_ticks(false)
    .show_labels(false)
    .build()?;
let y = LinearAxisBuilder::<f32, Rgb565>::new(AxisOrientation::Vertical, AxisPosition::Left)
    .range(0.0, 100.0)
    .show_line(false)
    .show_ticks(false)
    .show_labels(false)
    .build()?;
let curve = CurveChart::<Rgb565>::builder()
    .margins(Margins::all(1))
    .with_x_axis(x)
    .with_y_axis(y)
    .build()?;
curve.draw(&data, curve.config(), view, &mut display)?;
```

### Bar

The bar chart builder has no margins setter, so pass `draw` a config of your
own. `BarWidth::Auto`, the default, is at least 1 px wide: bars go missing only
when there is no room for 1 px each and the spacing between them.

```rust
let chart = BarChart::<Rgb565>::builder()
    .colors(&[Rgb565::BLUE])
    .spacing(1)
    .bar_width(BarWidth::Percentage(1.0))
    .build()?;
let config = ChartConfig {
    margins: Margins::all(0),
    ..chart.config().clone()
};
chart.draw(&data, &config, view, &mut display)?;
```

### Pie, donut and scatter

```rust
let pie = PieChart::<Rgb565>::builder().build()?;
let donut = PieChart::<Rgb565>::builder().balanced_donut().build()?;
let scatter = ScatterChart::<Rgb565>::builder()
    .point_size(3)
    .margins(Margins::all(2))
    .build()?;
```

Do not call `with_title` on a pie or donut **(not in the test)**: its title
takes 30 rows from the pie.

### Gauge

The radius is not fitted to the viewport. Draw an upper half circle and work out
the radius from the size. The gauge puts its centre in the middle of the area
inside the margins, so the top margin below places it 6 px above the bottom.

```rust
let (w, h) = (view.size.width, view.size.height);
let cy = h - 6;
let r = ((cy.min(w / 2) - 4) / 5 * 5).max(5);
let chart = GaugeChart::<Rgb565>::builder()
    .gauge_type(GaugeType::Custom {
        start_angle: -180.0,
        end_angle: 0.0,
    })
    .radius(r)
    .needle_style(NeedleShape::Line, Rgb565::BLACK, 0.8, 2)
    .build()?;
let config = ChartConfig {
    margins: Margins::new((2 * cy).saturating_sub(h), 0, 0, 0),
    ..chart.config().clone()
};
chart.draw(&data, &config, view, &mut display)?;
```

At 96x16 the radius is 5 and the hub covers the whole needle, whatever the value.

### Stacked bars and lines, heatmap, box plot, error bars

```rust
let bars = AnimatedStackedBarChart::<Rgb565>::builder()
    .margins(Margins::all(1))
    .spacing(1)
    .build()?;
let lines = AnimatedStackedLineChart::<Rgb565>::builder()
    .margins(Margins::all(1))
    .line_width(1)
    .build()?;
let heatmap = HeatmapChart::<Rgb565>::builder()
    .ramp(ColorRamp::from_colors(&[Rgb565::BLUE, Rgb565::RED])?)
    .build()?;
let boxes = BoxPlotChart::<Rgb565>::builder()
    .margins(Margins::all(1))
    .build()?;
let errors = ErrorBarRenderer::<Rgb565>::builder()
    .margins(Margins::all(2))
    .cap_width(3)
    .build();
```

## What the default settings do

Charts with margins have 10 px of them on every side by default, so the plot is
20 px narrower and lower than the viewport. The plot sizes are arithmetic; the
test covers only that 96x16 has none. The rest of this section is
**(not in the test)**.

| | 128x64 | 128x32 | 96x64 | 72x40 | 64x48 | 96x16 |
|---|---|---|---|---|---|---|
| Default plot | 108x44 | 108x12 | 76x44 | 52x20 | 44x28 | none |
| line, smoothed line, curve, scatter, stacked bars and lines, box plot | drawn | drawn | drawn | drawn | drawn | `Ok`, nothing drawn |
| error bars | drawn | drawn | drawn | drawn | drawn | marks drawn although there is no plot |
| bar, 5 values | drawn | drawn | drawn | drawn | drawn | `Ok`, nothing drawn |
| bar, 12 values: bars shown | 12 | 12 | 11 | 8 | 7 | none |
| pie, donut: diameter | 63 | 31 | 63 | 39 | 47 | 15 |
| pie with a title: diameter | 33 | 1 | 33 | 9 | 17 | nothing drawn, no title either |
| gauge (radius 80) | outside | outside | outside | outside | outside | outside |
| heatmap (no margins) | drawn | drawn | drawn | drawn | drawn | drawn |

"Outside" means the gauge writes pixels beyond its viewport; the test does check
this for the gauge at every size.

Default axes (`LinearAxis` with its default style) and a default legend cover
data at these sizes, on both line and bar charts, and axis labels can leave the
viewport. `AxisStyle::minimal()` alone is not enough: its label offset of 4 px
is less than the 7 px font, so the axis line crosses the labels.

## Title

Only pie and donut draw the title given to `with_title`, and it takes too much
room here. Draw your own text and give the chart the rest:

- from 32 rows up (40 for pie, donut and gauge), reserve 11 rows at the top;
- below that, put a 60 px title at the right (10 characters of `FONT_6X10`) and
  the chart in the left `w - 62` columns.

```rust
use embedded_charts::layout::ChartLayout;
use embedded_graphics::mono_font::{ascii::FONT_6X10, MonoTextStyle};
use embedded_graphics::text::{Baseline, Text};

let round = false; // true for pie, donut and gauge
let (title_at, chart_view) = if view.size.height >= if round { 40 } else { 32 } {
    let chart = ChartLayout::new(view).with_title(11)?.chart_area();
    (view.top_left, chart)
} else {
    let w = view.size.width;
    (
        view.top_left + Point::new(w as i32 - 60, 0),
        Rectangle::new(view.top_left, Size::new(w - 62, view.size.height)),
    )
};
Text::with_baseline(
    "Temp",
    title_at,
    MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE),
    Baseline::Top,
)
.draw(&mut display)?;
// Draw the chart into `chart_view`, with `h` and `w` taken from it.
```

## Axes, grid and legend

This section is for line and bar charts. At 96x16 there is room for a legend but
not for axes: leave them out and use margins 1 (line) or 0 (bar).

Give the legend an area of its own, at the right up to 32 rows and at the top
above that:

```rust
// The layout module has its own LegendPosition, not the one of the legend module.
use embedded_charts::layout::{ChartLayout, LegendPosition as Side};
use embedded_charts::legend::{
    LegendBuilder, LegendRenderer, LegendStyle, StandardLegendBuilder, StandardLegendRenderer,
    TextStyle,
};

let side = if view.size.height <= 32 { Side::Right } else { Side::Top };
let layout = ChartLayout::new(view).with_legend(side, Size::new(54, 11))?;
let chart_view = layout.chart_area();

let legend = StandardLegendBuilder::<Rgb565>::new()
    .style(LegendStyle::new().with_text(TextStyle::new().with_line_height(10)))
    .add_line_entry("Temp", Rgb565::BLUE)?
    .build()?;
if let Some(area) = layout.legend_area {
    StandardLegendRenderer::new().render(&legend, area, &mut display)?;
}
```

Then draw the chart in `chart_view` with room for the labels: label offset 11
for the y axis and 9 for the x axis, 2 ticks up to 40 rows and otherwise 3
(here `h` is the height of `chart_view`).

```rust
let ticks = if chart_view.size.height <= 40 { 2 } else { 3 };
let x = LinearAxisBuilder::<f32, Rgb565>::new(AxisOrientation::Horizontal, AxisPosition::Bottom)
    .range(0.0, 7.0)
    .style(AxisStyle::minimal().with_label_offset(9))
    .tick_count(ticks)
    .without_minor_ticks()
    .show_ticks(false)
    .build()?;
let y = LinearAxisBuilder::<f32, Rgb565>::new(AxisOrientation::Vertical, AxisPosition::Left)
    .range(0.0, 90.0)
    .style(AxisStyle::minimal().with_label_offset(11))
    .tick_count(ticks)
    .without_minor_ticks()
    .show_ticks(false)
    .build()?;
let grid = GridSystem::builder()
    .horizontal_linear(GridSpacing::Auto)
    .vertical_linear(GridSpacing::Auto)
    .minimal()
    .build();
let margins = Margins::new(7, 3, 9, 20); // top, right, bottom, left
```

A line chart takes all three:

```rust
let line = LineChart::<Rgb565>::builder()
    .margins(margins)
    .with_x_axis(x)
    .with_y_axis(y)
    .with_grid(grid)
    .build()?;
line.draw(&data, line.config(), chart_view, &mut display)?;
```

A bar chart has no axis or grid setters. Draw the grid before it and the value
axis after it, around the same plot area. Its bars start at zero, so start the
y axis there too. `bar` is built as in [Bar](#bar).

```rust
let plot = margins.apply_to(chart_view);
grid.draw(plot, &mut display)?;
let config = ChartConfig {
    margins,
    ..bar.config().clone()
};
bar.draw(&data, &config, chart_view, &mut display)?;
y.draw_axis_only(plot, &mut display)?;
```

Grid lines of `GridSpacing::Auto` need not meet the axis ticks
**(not in the test)**.

## `BinaryColor` displays

The library's default colors are chosen for color displays, and several of them
turn `Off` on a one-bit display. Set them yourself. The calls are those above,
with `BinaryColor` as the color type and these additions, on a display cleared
to `Off`:

| Chart | Add |
|---|---|
| line, smoothed line, curve | `.line_color(BinaryColor::On)` (smoothed line and curve **not in the test**) |
| bar | `.colors(&[BinaryColor::On])` |
| scatter | `.point_color(BinaryColor::On)` |
| pie **(not in the test)** | `.colors(&[BinaryColor::On, BinaryColor::Off])` |
| donut | `.colors(&[BinaryColor::On, BinaryColor::Off]).background_color(BinaryColor::Off)` |
| gauge | `On` as the needle color; `.clear_threshold_zones()`, then `.add_threshold_zone(start, end, color)` with zones that alternate `Off` and `On` |
| stacked bars and lines | layer colors are `Rgb565`: alternate `Rgb565::WHITE` (`On`) and `Rgb565::BLACK` (`Off`) |
| heatmap | a ramp of `[BinaryColor::Off, BinaryColor::On]` |
| box plot | `.box_color(BinaryColor::On).median_color(BinaryColor::Off).whisker_color(BinaryColor::On)` |
| error bars | `.color(BinaryColor::On)` |

Use `On` for data and `Off` for the slice, layer or median next to it. With an
even number of pie slices, two neighbors never share a color; with an odd number
the last and the first do **(not in the test)**.

**With axes, turn the picture round** **(not in the test)**: axis labels are
always drawn black, which is `Off`. Clear the display to `On` and draw the data,
and the legend's symbols, in `Off`.
