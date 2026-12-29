//! `TwoColorPreset` on a 128x64 one-bit display: with its settings, the data of
//! every chart can be seen, on dark and on light paper.
//!
//! Axis labels are drawn in black whatever their style says, so they are checked
//! on light paper here, and on dark paper only in ignored tests.

use embedded_charts::{
    axes::{Axis, LinearAxis},
    legend::{LegendBuilder, LegendRenderer, StandardLegendBuilder, StandardLegendRenderer},
    style::TwoColorPreset,
};
use embedded_graphics::{
    pixelcolor::BinaryColor::{self, Off, On},
    prelude::*,
    primitives::Rectangle,
};

const W: i32 = 128;
const H: i32 = 64;
const AREA: Rectangle = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));
/// Ink and paper.
const PAIRS: [(BinaryColor, BinaryColor); 2] = [(On, Off), (Off, On)];

#[derive(Clone, PartialEq)]
struct Fb(Vec<BinaryColor>);

// Not every chart feature uses every helper.
#[allow(dead_code)]
impl Fb {
    fn new(cleared_to: BinaryColor) -> Self {
        Self(vec![cleared_to; (W * H) as usize])
    }

    fn get(&self, x: i32, y: i32) -> BinaryColor {
        self.0[(y * W + x) as usize]
    }

    /// Pixels of `color` in columns `x` and rows `y`, ends included.
    fn count(&self, x: (i32, i32), y: (i32, i32), color: BinaryColor) -> usize {
        (y.0..=y.1)
            .flat_map(|y| (x.0..=x.1).map(move |x| (x, y)))
            .filter(|&(x, y)| self.get(x, y) == color)
            .count()
    }

    fn total(&self, color: BinaryColor) -> usize {
        self.count((0, W - 1), (0, H - 1), color)
    }

    fn near(&self, x: i32, y: i32, color: BinaryColor) -> bool {
        self.count(
            ((x - 1).max(0), (x + 1).min(W - 1)),
            ((y - 1).max(0), (y + 1).min(H - 1)),
            color,
        ) > 0
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        AREA.size
    }
}

impl DrawTarget for Fb {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(p, c) in pixels {
            if AREA.contains(p) {
                self.0[(p.y * W + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

/// Draws dark on light and light on dark, and checks both pictures.
fn draw_both(
    draw: impl Fn(TwoColorPreset<BinaryColor>, &mut Fb),
    check: impl Fn(&Fb, BinaryColor),
) -> [Fb; 2] {
    PAIRS.map(|(ink, paper)| {
        let mut fb = Fb::new(paper);
        draw(TwoColorPreset::new(ink, paper), &mut fb);
        check(&fb, ink);
        fb
    })
}

/// Whether the light picture is the dark one inverted, in columns `x` and rows
/// `y`, ends included.
fn assert_inverted(pictures: &[Fb; 2], x: (i32, i32), y: (i32, i32)) {
    for row in y.0..=y.1 {
        for col in x.0..=x.1 {
            assert_eq!(
                pictures[0].get(col, row),
                pictures[1].get(col, row).invert(),
                "pixel ({col}, {row})"
            );
        }
    }
}

/// [`draw_both`] for a picture without axis labels that has no color of its own.
fn on_both(draw: impl Fn(TwoColorPreset<BinaryColor>, &mut Fb), check: impl Fn(&Fb, BinaryColor)) {
    let pictures = draw_both(draw, check);
    assert_inverted(&pictures, (0, W - 1), (0, H - 1));
}

/// [`draw_both`] for a picture with axes: everything but the labels, which are
/// left of column 14 and below row 53, is the same on both papers.
fn on_both_with_axes(
    draw: impl Fn(TwoColorPreset<BinaryColor>, &mut Fb),
    check: impl Fn(&Fb, BinaryColor),
) {
    let pictures = draw_both(draw, check);
    assert_inverted(&pictures, (14, W - 1), (0, 53));
}

/// The y axis, the x axis and their ticks, where `config_with_axes` puts them:
/// the plot is columns 17 to 123 and rows 8 to 51.
fn assert_axis_lines(fb: &Fb, ink: BinaryColor) {
    assert_eq!(fb.count((17, 17), (8, 51), ink), 44, "y axis");
    assert_eq!(fb.count((17, 123), (51, 51), ink), 107, "x axis");
    // Two ticks of two pixels beside each axis.
    assert!(fb.count((15, 16), (8, 51), ink) >= 4, "y ticks");
    assert!(fb.count((17, 123), (52, 53), ink) >= 4, "x ticks");
}

/// The labels of both axes, not cut at the edges.
fn assert_labels(fb: &Fb, ink: BinaryColor) {
    // Left of the y axis' ticks.
    assert!(fb.count((0, 13), (0, 50), ink) > 40, "y labels");
    assert_eq!(fb.count((0, 0), (0, H - 1), ink), 0);
    assert_eq!(fb.count((0, W - 1), (0, 0), ink), 0);
    // Below the x axis' ticks.
    assert!(fb.count((14, W - 1), (54, H - 2), ink) > 20, "x labels");
    assert_eq!(fb.count((0, W - 1), (H - 1, H - 1), ink), 0);
}

fn draw_axes(preset: TwoColorPreset<BinaryColor>, fb: &mut Fb) {
    let area = preset.config_with_axes().margins.apply_to(AREA);
    fb.clear(preset.paper()).unwrap();
    let axis: LinearAxis<f32, _> = preset.y_axis(15.0, 30.0).build().unwrap();
    axis.draw(area, &mut *fb).unwrap();
    let axis: LinearAxis<f32, _> = preset.x_axis(0.0, 7.0).build().unwrap();
    axis.draw(area, fb).unwrap();
}

#[test]
fn axis_lines_and_ticks_are_visible() {
    on_both_with_axes(draw_axes, assert_axis_lines);
}

#[test]
fn axis_labels_are_visible_on_light_paper() {
    let mut fb = Fb::new(On);
    draw_axes(TwoColorPreset::new(Off, On), &mut fb);
    assert_labels(&fb, Off);
}

#[test]
#[ignore = "known: axis labels are drawn in black whatever their style says"]
fn axis_labels_are_visible_on_dark_paper() {
    let mut fb = Fb::new(Off);
    draw_axes(TwoColorPreset::new(On, Off), &mut fb);
    assert_labels(&fb, On);
}

fn draw_legend(preset: TwoColorPreset<BinaryColor>, fb: &mut Fb) {
    let mut legend = StandardLegendBuilder::new()
        .add_line_entry("Temp", preset.ink())
        .unwrap()
        .build()
        .unwrap();
    legend.set_style(preset.legend_style());
    StandardLegendRenderer::new()
        .render(&legend, AREA, fb)
        .unwrap();
}

/// Text starts 25 pixels from the left.
fn assert_legend(fb: &Fb, ink: BinaryColor) {
    assert!(fb.count((0, 22), (0, 15), ink) > 10, "symbol");
    assert!(fb.count((25, 60), (0, 15), ink) > 40, "text");
}

#[test]
fn legend_is_visible_on_both() {
    on_both(draw_legend, assert_legend);
}

#[cfg(any(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "gauge"
))]
mod series {
    use super::*;
    // Scatter and gauge builders do not need `ChartBuilder`.
    use embedded_charts::chart::Chart;
    #[allow(unused_imports)]
    use embedded_charts::chart::ChartBuilder;
    use embedded_charts::data::{Point2D, StaticDataSeries};

    #[cfg(any(feature = "line", feature = "scatter", feature = "bar"))]
    pub const VALUES: [f32; 8] = [18.0, 21.0, 19.0, 24.0, 27.0, 23.0, 25.0, 20.0];

    pub fn series<const N: usize>(values: &[f32]) -> StaticDataSeries<Point2D, N> {
        let mut series = StaticDataSeries::new();
        for (i, &y) in values.iter().enumerate() {
            series.push(Point2D::new(i as f32, y)).unwrap();
        }
        series
    }

    /// Where value `i` belongs in a plot scaled to the data, with margins of
    /// one pixel.
    #[cfg(any(feature = "line", feature = "scatter"))]
    fn point(i: usize) -> (i32, i32) {
        let plot = embedded_charts::chart::Margins::all(1).apply_to(AREA);
        let (w, h) = (plot.size.width as f32 - 1.0, plot.size.height as f32 - 1.0);
        (
            plot.top_left.x + (i as f32 / 7.0 * w) as i32,
            plot.top_left.y + ((27.0 - VALUES[i]) / 9.0 * h) as i32,
        )
    }

    /// Draws `$builder` with both axes into `fb`.
    #[cfg(any(feature = "line", feature = "scatter"))]
    macro_rules! draw_with_axes {
        ($builder:ident) => {
            |preset: TwoColorPreset<BinaryColor>, fb: &mut Fb| {
                let chart = preset
                    .$builder()
                    .with_x_axis(preset.x_axis(0.0, 7.0).build().unwrap())
                    .with_y_axis(preset.y_axis(15.0, 30.0).build().unwrap())
                    .build()
                    .unwrap();
                chart
                    .draw(&series(&VALUES), &preset.config_with_axes(), AREA, fb)
                    .unwrap();
            }
        };
    }

    /// Finds the data and axes on both papers and the labels on light paper.
    #[cfg(any(feature = "line", feature = "scatter"))]
    macro_rules! check_with_axes {
        ($builder:ident) => {
            on_both_with_axes(draw_with_axes!($builder), |fb, ink| {
                // Inside the axes.
                assert!(fb.count((19, 123), (8, 49), ink) > 60, "data");
                assert_axis_lines(fb, ink);
            });
            let mut fb = Fb::new(On);
            draw_with_axes!($builder)(TwoColorPreset::new(Off, On), &mut fb);
            assert_labels(&fb, Off);
        };
    }

    /// Draws without axes and finds every value.
    #[cfg(any(feature = "line", feature = "scatter"))]
    macro_rules! check_values {
        ($builder:ident) => {
            on_both(
                |preset, fb| {
                    let chart = preset.$builder().build().unwrap();
                    chart
                        .draw(&series(&VALUES), &preset.config(), AREA, fb)
                        .unwrap();
                },
                |fb, ink| {
                    for i in 0..VALUES.len() {
                        let (x, y) = point(i);
                        assert!(fb.near(x, y, ink), "value {i} at ({x}, {y})");
                    }
                    assert!(fb.total(ink) < 700);
                },
            );
        };
    }

    #[test]
    #[cfg(feature = "line")]
    fn line_is_visible() {
        check_values!(line_chart);
        check_with_axes!(line_chart);
    }

    #[test]
    #[cfg(feature = "line")]
    fn curve_is_visible() {
        // Without axes, only what holds whatever margins the curve uses.
        let draw = |preset: TwoColorPreset<BinaryColor>, values: &[f32], fb: &mut Fb| {
            let chart = preset.curve_chart().build().unwrap();
            chart
                .draw(&series(values), &preset.config(), AREA, fb)
                .unwrap();
        };
        let rising = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let falling = [8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0];
        for (values, rises) in [(&rising, true), (&falling, false)] {
            on_both(
                |preset, fb| draw(preset, values, fb),
                |fb, ink| {
                    assert!((80..700).contains(&fb.total(ink)), "{}", fb.total(ink));
                    // Which half of the left and of the right quarter it is in.
                    let top = (0, H / 2 - 1);
                    let bottom = (H / 2, H - 1);
                    let (left, right) = ((0, W / 4), (W - 1 - W / 4, W - 1));
                    let (low, high) = if rises { (left, right) } else { (right, left) };
                    assert!(fb.count(low, bottom, ink) > 10);
                    assert_eq!(fb.count(low, top, ink), 0);
                    assert!(fb.count(high, top, ink) > 10);
                    assert_eq!(fb.count(high, bottom, ink), 0);
                },
            );
        }
        check_with_axes!(curve_chart);
    }

    #[test]
    #[cfg(feature = "scatter")]
    fn points_are_visible() {
        check_values!(scatter_chart);
        check_with_axes!(scatter_chart);
    }

    #[test]
    #[cfg(any(feature = "line", feature = "scatter"))]
    #[ignore = "known: axis labels are drawn in black whatever their style says"]
    fn chart_axis_labels_are_visible_on_dark_paper() {
        let check = |draw: &dyn Fn(TwoColorPreset<BinaryColor>, &mut Fb)| {
            let mut fb = Fb::new(Off);
            draw(TwoColorPreset::new(On, Off), &mut fb);
            assert_labels(&fb, On);
        };
        #[cfg(feature = "line")]
        {
            check(&draw_with_axes!(line_chart));
            check(&draw_with_axes!(curve_chart));
        }
        #[cfg(feature = "scatter")]
        check(&draw_with_axes!(scatter_chart));
    }

    #[test]
    #[cfg(feature = "bar")]
    fn every_bar_is_visible() {
        on_both(
            |preset, fb| {
                let chart = preset.bar_chart().build().unwrap();
                chart
                    .draw(&series(&VALUES), &preset.config(), AREA, fb)
                    .unwrap();
            },
            |fb, ink| {
                // Heights in pixels, one group of columns per bar.
                let mut heights = Vec::new();
                let mut last = 0;
                for x in 0..W {
                    let height = fb.count((x, x), (0, H - 1), ink);
                    if height > 0 && last == 0 {
                        heights.push(height as f32);
                    }
                    last = height;
                }
                assert_eq!(heights.len(), VALUES.len(), "{heights:?}");
                for (height, value) in heights.iter().zip(VALUES) {
                    assert!((height - value / 27.0 * 62.0).abs() <= 1.5, "{heights:?}");
                }
            },
        );
    }

    #[test]
    #[cfg(feature = "pie")]
    fn pie_slices_have_their_shares() {
        for donut in [false, true] {
            on_both(
                |preset, fb| {
                    let mut chart = preset.pie_chart().center(AREA.center()).radius(30);
                    if donut {
                        chart = chart.donut_percentage(50);
                    }
                    let chart = chart.build().unwrap();
                    let data = series(&[40.0, 30.0, 20.0, 10.0]);
                    chart.draw(&data, &preset.config(), AREA, fb).unwrap();
                },
                |fb, ink| {
                    // Slices 1 and 3 are 60 % of the disc or ring.
                    let hole = if donut { 0.75 } else { 1.0 };
                    let expected = 0.6 * hole * std::f32::consts::PI * 30.0 * 30.0;
                    let ratio = fb.total(ink) as f32 / expected;
                    assert!((0.93..1.07).contains(&ratio), "{ratio}");
                },
            );
        }
    }

    #[test]
    #[cfg(feature = "pie")]
    fn pie_title_is_visible() {
        on_both(
            |preset, fb| {
                let chart = preset.pie_chart().with_title("Load").build().unwrap();
                let config = embedded_charts::chart::ChartConfig {
                    title: chart.config().title.clone(),
                    ..preset.config()
                };
                let data = series(&[40.0, 30.0, 20.0, 10.0]);
                chart.draw(&data, &config, AREA, fb).unwrap();
            },
            |fb, ink| assert!(fb.count((0, W - 1), (7, 18), ink) > 40),
        );
    }

    #[test]
    #[cfg(feature = "gauge")]
    fn gauge_arc_and_needle_are_visible() {
        let draw = |preset: TwoColorPreset<BinaryColor>, value: f32, fb: &mut Fb| {
            let chart = preset.gauge_chart(AREA.size).build().unwrap();
            let data = series(&[value]);
            chart.draw(&data, &preset.config(), AREA, fb).unwrap();
        };
        // Not `on_both`: the hub is black on both.
        draw_both(
            |preset, fb| draw(preset, 50.0, fb),
            |fb, ink| {
                // The needle points to the right, then comes the arc.
                assert!(fb.count((72, 82), (31, 33), ink) >= 10, "needle");
                // Top, right and bottom of the half circle, on the display.
                for (x, y) in [(66, 5), (91, 32), (66, 59)] {
                    assert!(fb.near(x, y, ink), "arc at ({x}, {y})");
                }
            },
        );
        for (ink, paper) in PAIRS {
            let picture = |value| {
                let mut fb = Fb::new(paper);
                draw(TwoColorPreset::new(ink, paper), value, &mut fb);
                fb
            };
            assert!(picture(25.0) != picture(60.0));
        }
    }
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
#[test]
fn stacked_layers_are_visible() {
    use embedded_charts::chart::{
        AnimatedStackedBarChart, AnimatedStackedLineChart, Chart, StackedData,
    };
    use embedded_charts::data::{Point2D, StaticDataSeries};
    use embedded_graphics::pixelcolor::Rgb565;

    for lines in [false, true] {
        on_both(
            |preset, fb| {
                let mut data: StackedData<Point2D, 256> = StackedData::new();
                for color in [preset.ink(), preset.paper(), preset.ink()] {
                    let mut layer = StaticDataSeries::new();
                    for i in 0..4 {
                        layer.push(Point2D::new(i as f32, 10.0)).unwrap();
                    }
                    data.add_layer(layer, "layer", Rgb565::from(color)).unwrap();
                }
                let config = preset.config();
                if lines {
                    let chart = AnimatedStackedLineChart::<BinaryColor>::new();
                    chart.draw(&data, &config, AREA, fb).unwrap();
                } else {
                    let chart = AnimatedStackedBarChart::<BinaryColor>::new();
                    chart.draw(&data, &config, AREA, fb).unwrap();
                }
            },
            |fb, ink| {
                // Column 20 is in the first bar: ink, paper, ink from below.
                for (y, visible) in [(55, true), (32, false), (10, true)] {
                    assert_eq!(fb.get(20, y) == ink, visible, "lines {lines}, row {y}");
                }
            },
        );
    }
}

#[cfg(feature = "heatmap")]
#[test]
fn hot_cells_are_visible() {
    use embedded_charts::chart::HeatmapData;

    on_both(
        |preset, fb| {
            let chart = preset.heatmap_chart().build().unwrap();
            let cells = HeatmapData::from_rows([[0.0, 6.0, 1.0, 9.0], [8.0, 2.0, 5.0, 3.0]]);
            chart.draw(&cells, AREA, fb).unwrap();
        },
        |fb, ink| {
            for (row, hot) in [[false, true, false, true], [true, false, true, false]]
                .into_iter()
                .enumerate()
            {
                for (col, hot) in hot.into_iter().enumerate() {
                    let (x, y) = (16 + 32 * col as i32, 16 + 32 * row as i32);
                    assert_eq!(fb.get(x, y) == ink, hot, "cell {col}, {row}");
                }
            }
        },
    );
}

#[cfg(feature = "box-plot")]
#[test]
fn boxes_whiskers_and_medians_are_visible() {
    use embedded_charts::chart::{BoxPlotData, BoxPlotStats};

    on_both(
        |preset, fb| {
            let mut data = BoxPlotData::<1>::new();
            data.push(BoxPlotStats::new(0.0, 20.0, 50.0, 80.0, 100.0).unwrap())
                .unwrap();
            let chart = preset.box_plot_chart().build().unwrap();
            chart.draw(&data, AREA, fb).unwrap();
        },
        |fb, ink| {
            // Upper whisker, box, median, box, lower whisker.
            for (y, visible) in [(8, true), (22, true), (42, true), (56, true)] {
                assert_eq!(fb.near(64, y, ink), visible, "row {y}");
            }
            assert!(fb.count((60, 60), (28, 35), ink) < 8, "median");
            assert!(fb.count((40, 40), (28, 35), ink) > 0, "box");
        },
    );
}

#[cfg(feature = "error-bars")]
#[test]
fn error_bars_are_visible() {
    use embedded_charts::chart::{ErrorBarData, ErrorPoint, ErrorValue};
    use embedded_charts::data::Point2D;

    on_both(
        |preset, fb| {
            let mut data = ErrorBarData::<3>::new();
            for (i, y) in [30.0, 60.0, 50.0].into_iter().enumerate() {
                let point = Point2D::new(i as f32, y);
                data.push(ErrorPoint::new(point, ErrorValue::symmetric(20.0)))
                    .unwrap();
            }
            preset.error_bars().build().draw(&data, AREA, fb).unwrap();
        },
        // Three whiskers of 40 of the 70 units between the lowest and highest
        // end, on 62 rows.
        |fb, ink| assert!(fb.total(ink) >= 3 * 34, "{}", fb.total(ink)),
    );
}
