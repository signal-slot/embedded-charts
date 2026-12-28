# Small, monochrome and e-paper displays

Charts draw on any embedded-graphics 0.8 `DrawTarget`. The default settings are
made for colour screens of about 128x128 pixels and larger. This guide lists
what to change on other displays. Nothing in it was checked on a real display:
pictures were drawn into memory on a computer, and drivers ran with a stand-in
bus.

The code is taken from [the guide's tests](../tests/display_guide.rs), which
also hold the `use` lines. In it, `display` is your draw target and `data` is
your series.

## Small and monochrome displays

**Set every colour.** Converted to `BinaryColor`, the default blue, red and
black are `Off`. On a dark screen a default chart can be blank although `draw`
returns `Ok(())`.

**Reduce the margins.** The default is 10 pixels on each side, which is 20 of 32
rows.

```rust
let area = display.bounding_box();
let chart = LineChart::builder()
    .line_color(On)
    .margins(Margins::all(1))
    .build()?;
chart.draw(data, chart.config(), area, display)
```

These settings were tried at 128x32 and 128x64 in `BinaryColor` on a dark
screen. `On` and `Off` are `BinaryColor::On` and `BinaryColor::Off`.

| Chart | Settings |
|---|---|
| Line | `.line_color(On)`, `.margins(Margins::all(1))` |
| Curve | as line, and `.with_grid(GridSystem::new())`. Without axes or a grid a curve chart ignores its margins. The empty grid draws nothing |
| Scatter | `.point_color(On)`, `.point_size(3)`, `.margins(Margins::all(2))` |
| Bar | `.colors(&[On])`, `.spacing(1)`, `.bar_width(BarWidth::Percentage(1.0))`, and `Margins::all(1)` in the `ChartConfig` passed to `draw`. The automatic width is at least 5 pixels and drops bars that do not fit |
| Stacked bar | `.spacing(1)`, `.margins(Margins::all(1))`. Layer colours are `Rgb565`: give neighbours `WHITE` and `BLACK` in turn |
| Stacked line | `.margins(Margins::all(1))`, layer colours as for stacked bar |
| Box plot | `.box_color(On)`, `.median_color(Off)`, `.whisker_color(On)`, `.cap_width(3)`, `.margins(Margins::all(1))` |
| Error bars | `.color(On)`, `.cap_width(3)`, `.margins(Margins::all(1))` |
| Heatmap | a ramp with `add_stop(0.0, Off)` and `add_stop(0.5, On)`, and `.cell_gap(1)`. It shows only which half of the range a value is in |
| Pie | `.colors(&[On, Off])`, `.radius(h.min(w) / 2 - 1)` for a display `w` pixels wide and `h` high, no title. Draw a 1 pixel circle round it with embedded-graphics, so that dark slices have an edge |
| Donut | as pie, and `.donut_percentage(50)`, `.background_color(Off)` |

Pie, donut and heatmap give only a rough shape on a 1-bit display. A line or bar
chart reads better.

**Gauge.** The radius is 80 pixels unless you set it, whatever the size of the
display. This draws the upper half of a gauge along the bottom of the screen,
without the value as text:

```rust
let Size {
    width: w,
    height: h,
} = display.bounding_box().size;
let radius = h.min(w / 2) - 5;
let chart = GaugeChart::builder()
    // The upper half: angles go clockwise from the right.
    .gauge_type(GaugeType::Custom {
        start_angle: 180.0,
        end_angle: 360.0,
    })
    .radius(radius)
    .value_range(0.0, 40.0)
    .clear_threshold_zones()
    .add_threshold_zone(0.0, 40.0, On)
    .needle_style(NeedleShape::Line, On, 0.7, 1)
    .build()?;
let mut data: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
data.push(Point2D::new(0.0, value))?;
let config = ChartConfig {
    margins: Margins::all(0),
    ..ChartConfig::default()
};
// The centre of the viewport is the centre of the gauge: a viewport
// twice as high as the display puts it in the bottom row.
let area = Rectangle::new(Point::zero(), Size::new(w, 2 * h - 1));
chart.draw(&data, &config, area, display)
```

### Text

**Axis labels and legend text are black (`Off`) unless you set a colour**: axis
labels take that of their `LabelStyle`, and a legend renderer's `render` takes
the legend's `style.text.color`. The renderers' `draw_label` and `render_entry`
take no style and draw black. A pie chart title is black too, unless the chart's
background colour is black (`Off`); then it is white. Below about 64 rows, leave
out titles (they take 30 rows) and legends, and write one or two values yourself.

For example, give a line chart `Margins::new(1, 1, 1, 18)` and write the largest
and smallest value with embedded-graphics' `FONT_4X6` and `On`, at `(0, 6)` and
`(0, h - 1)`.

The library's axes can be drawn lit on dark or dark on lit: set the colours of
their lines, ticks and labels. This example lights the screen and draws
everything else dark:

```rust
let area = display.bounding_box();
let tall = area.size.height > 32;
// The screen is lit and everything else is drawn dark (`Off`).
let style = AxisStyle::new()
    .with_axis_line(LineStyle::solid(Off))
    .with_major_ticks(TickStyle::new(Off, 2))
    .with_labels(LabelStyle::new(Off))
    .with_label_offset(10);
let x = LinearAxisBuilder::new(AxisOrientation::Horizontal, AxisPosition::Bottom)
    .range(0.0, 11.0)
    .tick_count(3)
    .show_labels(tall)
    .style(style.clone())
    .build()?;
let y = LinearAxisBuilder::new(AxisOrientation::Vertical, AxisPosition::Left)
    .range(15.0, 30.0)
    .tick_count(3)
    .style(style)
    .build()?;
let bottom = if tall { 12 } else { 3 };
let chart = LineChart::builder()
    .line_color(Off)
    .background_color(On)
    .margins(Margins::new(6, 4, bottom, 17))
    .with_x_axis(x)
    .with_y_axis(y)
    .build()?;
chart.draw(data, chart.config(), area, display)
```

## E-paper

The colour types of `epd-waveshare` cannot be made from `Rgb565`, which charts
ask of their colour type, so drawing on its buffers directly does not compile.
Draw through `color_converted()` and give the chart `BinaryColor`:

```rust
let area = display.bounding_box();
let chart = LineChart::builder()
    .line_color(On)
    .margins(Margins::all(1))
    .build()?;
chart.draw(data, chart.config(), area, &mut display.color_converted())
```

This needs `use embedded_graphics::draw_target::DrawTargetExt;`.

- With `epd-waveshare`, `On` is black ink and `Off` is white. The default blue,
  red and black become `Off` here too, so set every colour to `On`.
- A new display buffer is all black. Clear it with `Color::White` first.
- On a three-colour panel this draws in black only. For a seven-colour panel,
  use `color_converted::<Rgb888>()` and `Rgb888` colours.
- With `default-features = false`, `epd-waveshare` 0.6 needs `graphics` and one
  of `epd2in13_v2` or `epd2in13_v3`, whichever panel you have.

## Driver crates

Tried on 2026-12-27 with embedded-graphics 0.8. Each was built for
`thumbv6m-none-eabi` without an allocator and run on a computer with a stand-in
bus. None was run on a real display.

| Display | Crate and version | Note |
|---|---|---|
| SSD1306 OLED | `ssd1306` 0.10.0 | call `into_buffered_graphics_mode()` |
| SH1106 OLED | `oled_async` 0.2.1 | async |
| SH1106 OLED | `sh1106` 0.5.0 | needs a HAL with embedded-hal 0.2 |
| ILI9341, ILI9342C, ST7789 | `mipidsi` 0.10.0 | |
| SSD1351 OLED | `ssd1351` 0.5.0 | |
| Waveshare e-paper: 4.2" black/white, 2.13" three-colour, 5.65" seven-colour | `epd-waveshare` 0.6.0 | convert colours, see above |

`embedded-graphics-simulator` 0.8.0 also works, on a computer only.

A driver's error does not convert to `ChartError`: handle the result of `init`
or `flush` separately from the result of `draw`.
