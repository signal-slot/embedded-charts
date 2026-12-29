//! The settings of `docs/DISPLAYS.md`.
//!
//! Each `draw_*` function holds the settings the guide gives for one chart,
//! and the guide's Rust snippets are copies of lines from them;
//! `every_guide_block_is_tested_here` fails when a block differs. The tests draw
//! into an in-memory frame buffer of 128x32 and 128x64 pixels and check what
//! the guide says about the chart, not whole pictures. Nothing here was checked
//! on a real display.

#![cfg(any(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "gauge",
    feature = "stacked-bars",
    feature = "stacked-lines",
    feature = "heatmap",
    feature = "box-plot",
    feature = "error-bars"
))]
// Which helpers are used depends on the chart features.
#![allow(dead_code, unused_imports)]

use embedded_charts::chart::Margins;
use embedded_charts::error::ChartResult;
use embedded_graphics::{
    pixelcolor::BinaryColor::{self, Off, On},
    prelude::*,
    primitives::Rectangle,
};

/// The lines of a text without indentation and blank lines, each between newlines.
fn normalized<'a>(lines: impl IntoIterator<Item = &'a str>) -> String {
    lines
        .into_iter()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .fold(String::from("\n"), |text, l| text + l + "\n")
}

/// Whether the guide hides this line of a block on purpose (`# ...`, as in
/// rustdoc). Such lines are NOT compared with the tested code. The guide
/// shortens no other line: every other line of a block has to be in this file.
fn hidden(line: &str) -> bool {
    let line = line.trim_start();
    line == "#" || line.starts_with("# ")
}

/// Each Rust block of the guide has to be a run of whole lines of this file.
#[test]
fn every_guide_block_is_tested_here() {
    let this_file = normalized(include_str!("display_guide.rs").lines());
    let mut lines = include_str!("../docs/DISPLAYS.md").lines().enumerate();
    let mut checked = 0;

    while let Some((index, line)) = lines.next() {
        if line.starts_with("```rust") {
            let block = lines.by_ref().map(|(_, l)| l).take_while(|l| *l != "```");
            let code = normalized(block.filter(|l| !hidden(l)));
            assert!(
                this_file.contains(&code),
                "the Rust block at line {} of docs/DISPLAYS.md differs from the code \
                 in tests/display_guide.rs:{code}",
                index + 1
            );
            checked += 1;
        }
    }

    assert_eq!(checked, 4, "number of Rust blocks in docs/DISPLAYS.md");
}

/// The display sizes of the guide.
const SIZES: [(i32, i32); 2] = [(128, 32), (128, 64)];

struct Fb<C> {
    w: i32,
    h: i32,
    px: Vec<C>,
}

impl<C: PixelColor> Fb<C> {
    fn new((w, h): (i32, i32), cleared_to: C) -> Self {
        Self {
            w,
            h,
            px: vec![cleared_to; (w * h) as usize],
        }
    }

    fn get(&self, x: i32, y: i32) -> Option<C> {
        ((0..self.w).contains(&x) && (0..self.h).contains(&y))
            .then(|| self.px[(y * self.w + x) as usize])
    }
}

impl Fb<BinaryColor> {
    fn lit(&self, x: i32, y: i32) -> bool {
        self.get(x, y) == Some(On)
    }

    /// Whether a pixel within one pixel of `(x, y)` is lit.
    fn lit_near(&self, x: i32, y: i32) -> bool {
        (y - 1..=y + 1).any(|py| (x - 1..=x + 1).any(|px| self.lit(px, py)))
    }

    /// Number of separate groups of neighbouring columns with a lit pixel.
    fn lit_column_groups(&self) -> usize {
        let lit: Vec<bool> = (0..self.w)
            .map(|x| (0..self.h).any(|y| self.lit(x, y)))
            .collect();
        (0..lit.len())
            .filter(|&x| lit[x] && (x == 0 || !lit[x - 1]))
            .count()
    }

    fn art(&self) -> String {
        let mut s = String::from("\n");
        for y in 0..self.h {
            s.extend((0..self.w).map(|x| if self.lit(x, y) { '#' } else { '.' }));
            s.push('\n');
        }
        s
    }
}

impl<C> OriginDimensions for Fb<C> {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
    }
}

impl<C: PixelColor> DrawTarget for Fb<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, c) in pixels {
            if (0..self.w).contains(&p.x) && (0..self.h).contains(&p.y) {
                self.px[(p.y * self.w + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

type Series = embedded_charts::data::StaticDataSeries<embedded_charts::data::Point2D, 256>;

const TEMPERATURES: [f32; 12] = [
    18.2, 18.9, 20.1, 21.7, 23.4, 25.0, 26.3, 27.0, 26.1, 24.2, 22.0, 20.3,
];

fn series() -> Series {
    let mut s = Series::new();
    for (i, &y) in TEMPERATURES.iter().enumerate() {
        s.push(embedded_charts::data::Point2D::new(i as f32, y))
            .unwrap();
    }
    s
}

/// Where temperature `i` belongs if the first and last index and the lowest and
/// highest value are on the edges of the display inside `margin`.
fn plot_point((w, h): (i32, i32), margin: i32, i: usize) -> (i32, i32) {
    let x = i as f32 / 11.0 * (w - 1 - 2 * margin) as f32;
    let y = (TEMPERATURES[i] - 18.2) / (27.0 - 18.2) * (h - 1 - 2 * margin) as f32;
    (margin + x as i32, h - 1 - margin - y as i32)
}

#[cfg(feature = "line")]
#[track_caller]
fn assert_every_point(fb: &Fb<BinaryColor>, margin: i32) {
    for i in 0..TEMPERATURES.len() {
        let (x, y) = plot_point((fb.w, fb.h), margin, i);
        assert!(fb.lit_near(x, y), "no lit pixel for point {i}{}", fb.art());
    }
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::axes::{
        AxisOrientation, AxisPosition, AxisStyle, LabelStyle, LinearAxisBuilder, TickStyle,
    };
    use embedded_charts::chart::{Chart, ChartBuilder, ChartConfig, CurveChart, LineChart};
    use embedded_charts::grid::GridSystem;
    use embedded_charts::style::LineStyle;

    fn draw_line<D>(display: &mut D, data: &Series) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let chart = LineChart::builder()
            .line_color(On)
            .margins(Margins::all(1))
            .build()?;
        chart.draw(data, chart.config(), area, display)
    }

    fn draw_curve<D>(display: &mut D, data: &Series) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        // The empty grid draws nothing. It makes the curve use the margins.
        let chart = CurveChart::builder()
            .line_color(On)
            .margins(Margins::all(1))
            .with_grid(GridSystem::new())
            .build()?;
        chart.draw(data, chart.config(), area, display)
    }

    fn draw_line_with_numbers<D>(display: &mut D, data: &Series) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        use embedded_graphics::{
            mono_font::{ascii::FONT_4X6, MonoTextStyle},
            text::Text,
        };

        let area = display.bounding_box();
        let chart = LineChart::builder()
            .line_color(On)
            .margins(Margins::new(1, 1, 1, 18))
            .build()?;
        chart.draw(data, chart.config(), area, display)?;

        // The largest and the smallest value of the data.
        let text = MonoTextStyle::new(&FONT_4X6, On);
        let bottom = area.size.height as i32 - 1;
        for (value, y) in [("27.0", 6), ("18.2", bottom)] {
            Text::new(value, Point::new(0, y), text)
                .draw(display)
                .map_err(|_| embedded_charts::error::ChartError::RenderingError)?;
        }
        Ok(())
    }

    fn draw_line_with_axes<D>(display: &mut D, data: &Series) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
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
    }

    #[test]
    fn line_shows_every_point() {
        for size in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_line(&mut fb, &series()).unwrap();
            assert_every_point(&fb, 1);
        }
    }

    #[test]
    fn curve_shows_every_point() {
        for size in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_curve(&mut fb, &series()).unwrap();
            assert_every_point(&fb, 1);
        }
    }

    #[test]
    fn numbers_stand_beside_the_line() {
        for size @ (w, h) in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_line_with_numbers(&mut fb, &series()).unwrap();
            // Text in the two left corners of the margin.
            for rows in [0..6, h - 6..h] {
                assert!(
                    rows.clone().any(|y| (0..16).any(|x| fb.lit(x, y))),
                    "no number in rows {rows:?}{}",
                    fb.art()
                );
            }
            // The line starts after the margin and reaches the last column but one.
            assert!((0..h).any(|y| fb.lit(18, y)), "{}", fb.art());
            assert!((0..h).any(|y| fb.lit(w - 2, y)), "{}", fb.art());
        }
    }

    #[test]
    fn line_with_axes_is_dark_on_a_lit_screen() {
        for size @ (_, h) in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_line_with_axes(&mut fb, &series()).unwrap();
            // Dark pixels of the y labels, left of the axis.
            assert!(
                (0..h).any(|y| (0..14).any(|x| !fb.lit(x, y))),
                "no label{}",
                fb.art()
            );
            // Every data point has a dark pixel: the plot area is x 17..=123,
            // and the y axis runs from 15 to 30.
            let bottom = h - 1 - if h > 32 { 12 } else { 3 };
            for (i, v) in TEMPERATURES.iter().enumerate() {
                let x = 17 + (i as f32 / 11.0 * (size.0 - 17 - 4 - 1) as f32) as i32;
                let y = bottom - ((v - 15.0) / 15.0 * (bottom - 6) as f32) as i32;
                assert!(
                    (y - 1..=y + 1).any(|y| (x - 1..=x + 1).any(|x| !fb.lit(x, y))),
                    "no dark pixel for point {i}{}",
                    fb.art()
                );
            }
        }
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{Chart, ChartBuilder, ScatterChart};

    fn draw_scatter<D>(display: &mut D, data: &Series) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let chart = ScatterChart::builder()
            .point_color(On)
            .point_size(3)
            .margins(Margins::all(2))
            .build()?;
        chart.draw(data, chart.config(), area, display)
    }

    #[test]
    fn scatter_shows_every_point() {
        for size in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_scatter(&mut fb, &series()).unwrap();
            for i in 0..TEMPERATURES.len() {
                let (x, y) = plot_point(size, 2, i);
                assert!(fb.lit_near(x, y), "no lit pixel for point {i}{}", fb.art());
            }
        }
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{BarChart, BarWidth, Chart, ChartBuilder, ChartConfig};

    fn draw_bar<D>(display: &mut D, data: &Series) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let chart = BarChart::builder()
            .colors(&[On])
            .spacing(1)
            .bar_width(BarWidth::Percentage(1.0))
            .build()?;
        let config = ChartConfig {
            margins: Margins::all(1),
            ..ChartConfig::default()
        };
        chart.draw(data, &config, area, display)
    }

    #[test]
    fn every_bar_is_lit() {
        for size in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_bar(&mut fb, &series()).unwrap();
            assert_eq!(fb.lit_column_groups(), TEMPERATURES.len(), "{}", fb.art());
        }
    }
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked {
    use super::*;
    use embedded_charts::chart::{
        AnimatedStackedBarChart, AnimatedStackedLineChart, Chart, ChartBuilder, StackedData,
    };
    use embedded_charts::data::{Point2D, StaticDataSeries};
    use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

    const LAYERS: [[f32; 6]; 3] = [
        [8.0, 9.0, 10.0, 12.0, 11.0, 9.0],
        [6.0, 7.0, 6.0, 8.0, 7.0, 6.0],
        [4.0, 4.0, 5.0, 6.0, 5.0, 4.0],
    ];

    fn layers() -> [Series; 3] {
        LAYERS.map(|values| {
            let mut s = StaticDataSeries::new();
            for (i, y) in values.into_iter().enumerate() {
                s.push(Point2D::new(i as f32, y)).unwrap();
            }
            s
        })
    }

    fn stacked_data([low, middle, high]: [Series; 3]) -> ChartResult<StackedData<Point2D, 256>> {
        // Layer colours are `Rgb565`: `WHITE` is lit, `BLACK` is dark.
        let mut data = StackedData::new();
        data.add_layer(low, "low", Rgb565::WHITE)?;
        data.add_layer(middle, "middle", Rgb565::BLACK)?;
        data.add_layer(high, "high", Rgb565::WHITE)?;
        Ok(data)
    }

    fn draw_stacked_bar<D>(display: &mut D, data: &StackedData<Point2D, 256>) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let chart = AnimatedStackedBarChart::builder()
            .spacing(1)
            .margins(Margins::all(1))
            .build()?;
        chart.draw(data, chart.config(), area, display)
    }

    fn draw_stacked_line<D>(display: &mut D, data: &StackedData<Point2D, 256>) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let chart = AnimatedStackedLineChart::builder()
            .margins(Margins::all(1))
            .build()?;
        chart.draw(data, chart.config(), area, display)
    }

    #[test]
    fn every_stacked_bar_is_lit() {
        for size in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_stacked_bar(&mut fb, &stacked_data(layers()).unwrap()).unwrap();
            assert_eq!(fb.lit_column_groups(), 6, "{}", fb.art());
        }
    }

    #[test]
    fn stacked_line_has_a_lit_pixel_at_every_point() {
        for size @ (w, h) in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_stacked_line(&mut fb, &stacked_data(layers()).unwrap()).unwrap();
            for i in 0..6 {
                let x = 1 + (i as f32 / 5.0 * (w - 3) as f32) as i32;
                assert!((0..h).any(|y| fb.lit(x, y)), "point {i}{}", fb.art());
            }
        }
    }
}

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    fn draw_box_plot<D>(display: &mut D, data: &BoxPlotData<8>) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let chart = BoxPlotChart::builder()
            .box_color(On)
            .median_color(Off)
            .whisker_color(On)
            .cap_width(3)
            .margins(Margins::all(1))
            .build()?;
        chart.draw(data, area, display)
    }

    #[test]
    fn every_box_is_lit() {
        let mut data = BoxPlotData::<8>::new();
        for i in 0..6 {
            let low = 10.0 + i as f32 * 3.0;
            data.push(
                BoxPlotStats::new(low, low + 10.0, low + 20.0, low + 30.0, low + 40.0).unwrap(),
            )
            .unwrap();
        }
        for size in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_box_plot(&mut fb, &data).unwrap();
            assert_eq!(fb.lit_column_groups(), 6, "{}", fb.art());
        }
    }
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{Chart, ChartConfig, GaugeChart, GaugeType, NeedleShape};
    use embedded_charts::data::{Point2D, StaticDataSeries};

    fn draw_gauge<D>(display: &mut D, value: f32) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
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
    }

    #[test]
    fn gauge_shows_its_arc_and_needle() {
        for size @ (w, h) in SIZES {
            let radius = h.min(w / 2) - 5;
            // A point at `degrees` around the centre in the bottom row.
            let at = |degrees: f32, r: i32| {
                let (sin, cos) = degrees.to_radians().sin_cos();
                (
                    w / 2 + (r as f32 * cos).round() as i32,
                    h - 1 + (r as f32 * sin).round() as i32,
                )
            };
            // 10 of 0..40 is a quarter of the way from 180 to 360 degrees.
            for (value, needle) in [(10.0, 225.0), (30.0, 315.0)] {
                let mut fb = Fb::new(size, Off);
                draw_gauge(&mut fb, value).unwrap();
                for degrees in [182.0, 225.0, 270.0, 315.0, 358.0] {
                    let (x, y) = at(degrees, radius);
                    assert!(fb.lit_near(x, y), "arc at {degrees}{}", fb.art());
                }
                let (x, y) = at(needle, radius / 2);
                assert!(fb.lit_near(x, y), "needle at {needle}{}", fb.art());
            }
        }
    }
}

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    fn draw_heatmap<D>(display: &mut D, data: &HeatmapData<4, 2>) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let mut ramp = ColorRamp::<BinaryColor, 2>::new();
        ramp.add_stop(0.0, Off)?;
        ramp.add_stop(0.5, On)?;
        let chart = HeatmapChart::builder().ramp(ramp).cell_gap(1).build()?;
        chart.draw(data, area, display)
    }

    #[test]
    fn upper_half_cells_are_lit() {
        let data = HeatmapData::from_rows([[0.0, 1.0, 0.2, 0.8], [0.9, 0.1, 0.7, 0.3]]);
        for size @ (w, h) in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_heatmap(&mut fb, &data).unwrap();
            // The middle of each cell.
            for (row, col, lit) in [(0, 0, false), (0, 1, true), (1, 0, true), (1, 1, false)] {
                let (x, y) = ((2 * col + 1) * w / 8, (2 * row + 1) * h / 4);
                assert_eq!(fb.lit(x, y), lit, "cell {row},{col}{}", fb.art());
            }
        }
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{Chart, ChartBuilder, PieChart};
    use embedded_graphics::primitives::{Circle, PrimitiveStyle};

    fn draw_pie<D>(display: &mut D, data: &Series) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let radius = area.size.height.min(area.size.width) / 2 - 1;
        let chart = PieChart::builder()
            .radius(radius)
            .colors(&[On, Off])
            .build()?;
        chart.draw(data, chart.config(), area, display)?;
        outline(display, radius)
    }

    fn draw_donut<D>(display: &mut D, data: &Series) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let radius = area.size.height.min(area.size.width) / 2 - 1;
        let chart = PieChart::builder()
            .radius(radius)
            .colors(&[On, Off])
            .donut_percentage(50)
            .background_color(Off)
            .build()?;
        chart.draw(data, chart.config(), area, display)?;
        outline(display, radius)
    }

    /// A circle round the pie, so that its dark slices have an edge.
    fn outline<D>(display: &mut D, radius: u32) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let size = display.bounding_box().size;
        let centre = Point::new(size.width as i32 / 2, size.height as i32 / 2);
        Circle::with_center(centre, 2 * radius + 1)
            .into_styled(PrimitiveStyle::with_stroke(On, 1))
            .draw(display)
            .map_err(|_| embedded_charts::error::ChartError::RenderingError)
    }

    /// On a portrait screen the smaller side is the width: the circle round
    /// the pie has to be whole, clear of the left and right edge.
    #[test]
    fn pie_and_donut_fit_a_portrait_display() {
        let (w, h) = (135, 240);
        let mut data = Series::new();
        for i in 0..4 {
            data.push(embedded_charts::data::Point2D::new(i as f32, 1.0))
                .unwrap();
        }
        for donut in [false, true] {
            let mut fb = Fb::new((w, h), Off);
            if donut {
                draw_donut(&mut fb, &data).unwrap();
            } else {
                draw_pie(&mut fb, &data).unwrap();
            }
            for x in [0, w - 1] {
                assert!(
                    (0..h).all(|y| !fb.lit(x, y)),
                    "cut at column {x}, donut: {donut}{}",
                    fb.art()
                );
            }
            // And it still fills the width: the circle is in the next columns.
            for x in [1, w - 2] {
                assert!(fb.lit(x, h / 2), "too small{}", fb.art());
            }
        }
    }

    #[test]
    fn pie_and_donut_have_lit_and_dark_slices() {
        let mut data = Series::new();
        for i in 0..4 {
            data.push(embedded_charts::data::Point2D::new(i as f32, 1.0))
                .unwrap();
        }
        for size @ (w, h) in SIZES {
            for donut in [false, true] {
                let mut fb = Fb::new(size, Off);
                if donut {
                    draw_donut(&mut fb, &data).unwrap();
                } else {
                    draw_pie(&mut fb, &data).unwrap();
                }
                // Three quarters of the way out, in the middle of each quarter.
                let d = (h / 2) * 3 / 4 * 7 / 10;
                let lit = [(d, -d), (-d, -d), (-d, d), (d, d)]
                    .iter()
                    .filter(|(dx, dy)| fb.lit(w / 2 + dx, h / 2 + dy))
                    .count();
                assert_eq!(lit, 2, "{}", fb.art());
                if donut {
                    assert!(!fb.lit(w / 2 + 2, h / 2 - 2), "no hole{}", fb.art());
                }
            }
        }
    }
}

#[cfg(feature = "error-bars")]
mod error_bars {
    use super::*;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    use embedded_charts::data::Point2D;

    fn draw_error_bars<D>(display: &mut D, data: &ErrorBarData<8>) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let area = display.bounding_box();
        let renderer = ErrorBarRenderer::builder()
            .color(On)
            .cap_width(3)
            .margins(Margins::all(1))
            .build();
        renderer.draw(data, area, display)
    }

    #[test]
    fn every_error_bar_is_lit() {
        let mut data = ErrorBarData::<8>::new();
        for i in 0..6 {
            data.push(ErrorPoint::new(
                Point2D::new(i as f32, 20.0 + i as f32),
                ErrorValue::symmetric(5.0),
            ))
            .unwrap();
        }
        for size in SIZES {
            let mut fb = Fb::new(size, Off);
            draw_error_bars(&mut fb, &data).unwrap();
            assert_eq!(fb.lit_column_groups(), 6, "{}", fb.art());
        }
    }
}

/// E-paper colour types, such as those of `epd-waveshare`, can be made from
/// `BinaryColor` but not from `Rgb565`, which charts ask of their colour type.
#[cfg(feature = "line")]
mod epaper {
    use super::*;
    use embedded_charts::chart::{Chart, ChartBuilder, LineChart};
    use embedded_graphics::draw_target::DrawTargetExt;

    /// A stand-in for such a colour type.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Paper {
        White,
        Black,
    }

    impl PixelColor for Paper {
        type Raw = ();
    }

    impl From<BinaryColor> for Paper {
        /// `On` is ink, as in `epd-waveshare`.
        fn from(color: BinaryColor) -> Self {
            match color {
                On => Paper::Black,
                Off => Paper::White,
            }
        }
    }

    fn draw_epaper<D>(display: &mut D, data: &Series) -> ChartResult<()>
    where
        D: DrawTarget,
        D::Color: From<BinaryColor>,
    {
        let area = display.bounding_box();
        let chart = LineChart::builder()
            .line_color(On)
            .margins(Margins::all(1))
            .build()?;
        chart.draw(data, chart.config(), area, &mut display.color_converted())
    }

    #[test]
    fn epaper_line_shows_every_point() {
        for size in SIZES {
            let mut fb = Fb::new(size, Paper::White);
            draw_epaper(&mut fb, &series()).unwrap();
            for i in 0..TEMPERATURES.len() {
                let (x, y) = plot_point(size, 1, i);
                assert!(
                    (y - 1..=y + 1)
                        .any(|y| (x - 1..=x + 1).any(|x| fb.get(x, y) == Some(Paper::Black))),
                    "no ink for point {i} at {size:?}"
                );
            }
        }
    }
}
