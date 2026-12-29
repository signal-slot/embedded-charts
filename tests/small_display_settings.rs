//! The chart settings recommended in `docs/SMALL_DISPLAYS.md`, at the display
//! sizes it covers. The guide's calls are the ones made here: change both
//! together.
//!
//! Each chart is drawn into a viewport inside a larger target, and checked for:
//! something drawn, nothing outside the viewport, a plot area of at least 2x2
//! pixels after the margins, and a picture that is not squeezed into a corner or
//! a single row.

// Which helpers are used depends on the chart features.
#![allow(dead_code, unused_imports, unused_variables)]

use std::collections::BTreeMap;

use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig, Margins};
use embedded_charts::data::point::Point2D;
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::error::ChartResult;
use embedded_charts::layout::ChartLayout;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

// ---- Harness ----

const SIZES: [(u32, u32); 6] = [(128, 64), (128, 32), (96, 64), (72, 40), (64, 48), (96, 16)];

/// Where the viewport lies in the target, so that writes past any of its four
/// edges are seen.
const ORIGIN: Point = Point::new(100, 100);

fn view(width: u32, height: u32) -> Rectangle {
    Rectangle::new(ORIGIN, Size::new(width, height))
}

/// A display that keeps every written pixel, wherever it is.
struct Target<C> {
    pixels: BTreeMap<(i32, i32), C>,
}

impl<C> Target<C> {
    fn new() -> Self {
        Self {
            pixels: BTreeMap::new(),
        }
    }
}

impl<C: PixelColor> OriginDimensions for Target<C> {
    fn size(&self) -> Size {
        Size::new(400, 300)
    }
}

impl<C: PixelColor> DrawTarget for Target<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, c) in pixels {
            self.pixels.insert((p.x, p.y), c);
        }
        Ok(())
    }
}

/// How much of the viewport a picture has to cover.
#[derive(Clone, Copy)]
enum Span {
    /// Half of the width and half of the height: the data reaches both ends.
    Plot,
    /// Half of the shorter side, both ways: a pie.
    Round,
    /// A gauge of this radius: its diameter wide and its radius high.
    Dial(u32),
}

impl Span {
    fn least(self, view: Size) -> Size {
        match self {
            Span::Plot => view / 2,
            Span::Round => Size::new_equal(view.width.min(view.height) / 2),
            Span::Dial(r) => Size::new(2 * r, r),
        }
    }
}

/// What a chart function reports besides the pixels.
struct Drawn {
    result: ChartResult<()>,
    /// The margins the chart was drawn with.
    margins: Margins,
    span: Span,
}

fn drawn(result: ChartResult<()>, margins: Margins, span: Span) -> Drawn {
    Drawn {
        result,
        margins,
        span,
    }
}

type ChartFn<C> = fn(Rectangle, &mut Target<C>) -> Drawn;

/// Whether the pixels of `target` satisfy the conditions of the module docs.
fn judge<C: PixelColor>(view: Rectangle, d: Drawn, target: &Target<C>) -> Result<(), String> {
    d.result.map_err(|e| format!("draw failed: {e:?}"))?;
    let plot = d.margins.apply_to(view).size;
    if plot.width < 2 || plot.height < 2 {
        return Err(format!("empty plot area {plot:?}"));
    }
    if target.pixels.is_empty() {
        return Err("nothing drawn".into());
    }
    let outside = target
        .pixels
        .keys()
        .filter(|&&(x, y)| !view.contains(Point::new(x, y)))
        .count();
    if outside > 0 {
        return Err(format!("{outside} pixels outside the viewport"));
    }
    let xs = target.pixels.keys().map(|p| p.0);
    let ys = target.pixels.keys().map(|p| p.1);
    let size = Size::new(
        (xs.clone().max().unwrap() - xs.min().unwrap() + 1) as u32,
        (ys.clone().max().unwrap() - ys.min().unwrap() + 1) as u32,
    );
    let least = d.span.least(view.size);
    if size.width < least.width || size.height < least.height {
        return Err(format!(
            "picture of {size:?} is smaller than {least:?}: squeezed"
        ));
    }
    Ok(())
}

fn check<C: PixelColor>(view: Rectangle, chart: ChartFn<C>) -> Result<(), String> {
    let mut target = Target::new();
    let d = chart(view, &mut target);
    judge(view, d, &target)
}

/// Check `chart` in the viewport of every size, and report all that fail.
#[track_caller]
fn assert_sizes<C: PixelColor>(sizes: &[(u32, u32)], chart: ChartFn<C>) {
    let failures: Vec<String> = sizes
        .iter()
        .filter_map(|&(w, h)| {
            check(view(w, h), chart)
                .err()
                .map(|e| format!("{w}x{h}: {e}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[track_caller]
fn assert_all_sizes<C: PixelColor>(chart: ChartFn<C>) {
    assert_sizes(&SIZES, chart);
}

fn series<const N: usize>(values: &[f32]) -> StaticDataSeries<Point2D, N> {
    let mut data = StaticDataSeries::new();
    for (i, &y) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, y)).unwrap();
    }
    data
}

const VALUES: [f32; 8] = [10.0, 40.0, 25.0, 90.0, 55.0, 70.0, 15.0, 60.0];
/// Data that swings, so that a smoothed line overshoots it.
const SWING: [f32; 8] = [10.0, 90.0, 90.0, 10.0, 10.0, 90.0, 90.0, 10.0];

// ---- Title placement ----

/// Height below which the title goes to the right of the chart instead of
/// above it. Pie, donut and gauge use 40, the other charts 32.
const TITLE_ROWS: u32 = 32;
const ROUND_TITLE_ROWS: u32 = 40;

/// The areas of a title and of the chart next to it.
fn title_split(view: Rectangle, min_rows: u32) -> (Rectangle, Rectangle) {
    let Size { width, height } = view.size;
    if height >= min_rows {
        let chart = ChartLayout::new(view).with_title(11).unwrap().chart_area();
        (Rectangle::new(view.top_left, Size::new(width, 11)), chart)
    } else {
        let title = Rectangle::new(
            view.top_left + Point::new(width as i32 - 60, 0),
            Size::new(60, height),
        );
        let chart = Rectangle::new(view.top_left, Size::new(width - 62, height));
        (title, chart)
    }
}

/// The title and the chart below or left of it, at `sizes`: each stays in its
/// own area.
#[track_caller]
fn assert_titled(sizes: &[(u32, u32)], min_rows: u32, chart: ChartFn<Rgb565>) {
    for &(w, h) in sizes {
        let (title_area, chart_area) = title_split(view(w, h), min_rows);
        assert!(title_area.intersection(&chart_area).is_zero_sized());

        check(chart_area, chart).unwrap_or_else(|e| panic!("{w}x{h} titled: {e}"));

        let mut title = Target::new();
        Text::with_baseline(
            "Temp",
            title_area.top_left,
            MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE),
            Baseline::Top,
        )
        .draw(&mut title)
        .unwrap();
        assert!(!title.pixels.is_empty());
        assert!(title
            .pixels
            .keys()
            .all(|&(x, y)| title_area.contains(Point::new(x, y))));
    }
}

// ---- Line, smoothed line, curve ----

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::axes::{
        AxisOrientation, AxisPosition, AxisStyle, LinearAxis, LinearAxisBuilder,
    };
    use embedded_charts::chart::{CurveChart, LineChart};

    fn line(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        let chart = LineChart::<Rgb565>::builder()
            .margins(Margins::all(1))
            .build()
            .unwrap();
        let result = chart.draw(&series(&VALUES), chart.config(), view, target);
        drawn(result, chart.config().margins, Span::Plot)
    }

    fn smoothed(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        let h = view.size.height;
        let chart = LineChart::<Rgb565>::builder()
            .smooth(true)
            .margins(Margins::symmetric(1, h.div_ceil(10)))
            .build()
            .unwrap();
        let result = chart.draw(&series(&SWING), chart.config(), view, target);
        drawn(result, chart.config().margins, Span::Plot)
    }

    /// An axis that only gives the chart its range.
    fn silent_axis(
        orientation: AxisOrientation,
        position: AxisPosition,
        max: f32,
    ) -> LinearAxis<f32, Rgb565> {
        LinearAxisBuilder::<f32, _>::new(orientation, position)
            .range(0.0, max)
            .show_line(false)
            .show_ticks(false)
            .show_labels(false)
            .build()
            .unwrap()
    }

    fn curve(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        let chart = CurveChart::<Rgb565>::builder()
            .margins(Margins::all(1))
            .with_x_axis(silent_axis(
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
                7.0,
            ))
            .with_y_axis(silent_axis(
                AxisOrientation::Vertical,
                AxisPosition::Left,
                100.0,
            ))
            .build()
            .unwrap();
        let result = chart.draw(&series(&VALUES), chart.config(), view, target);
        drawn(result, chart.config().margins, Span::Plot)
    }

    #[test]
    fn line_at_all_sizes() {
        assert_all_sizes(line);
        assert_titled(&SIZES, TITLE_ROWS, line);
    }

    #[test]
    fn smoothed_line_at_all_sizes() {
        assert_all_sizes(smoothed);
        assert_titled(&SIZES, TITLE_ROWS, smoothed);
    }

    #[test]
    fn curve_at_all_sizes() {
        assert_all_sizes(curve);
        assert_titled(&SIZES, TITLE_ROWS, curve);
    }

    #[test]
    fn default_margins_leave_no_plot_at_96x16() {
        fn defaults(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let chart = LineChart::<Rgb565>::builder().build().unwrap();
            let result = chart.draw(&series(&VALUES), chart.config(), view, target);
            drawn(result, chart.config().margins, Span::Plot)
        }
        let mut target = Target::new();
        let d = defaults(view(96, 16), &mut target);
        assert!(d.result.is_ok());
        assert!(target.pixels.is_empty());
        assert!(check(view(96, 16), defaults).is_err());
    }

    #[test]
    fn line_on_a_one_bit_display() {
        fn chart(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let chart = LineChart::<BinaryColor>::builder()
                .line_color(BinaryColor::On)
                .margins(Margins::all(1))
                .build()
                .unwrap();
            let result = chart.draw(&series(&VALUES), chart.config(), view, target);
            assert!(target.pixels.values().all(|c| c.is_on()));
            drawn(result, chart.config().margins, Span::Plot)
        }
        assert_all_sizes(chart);
    }
}

// ---- Bar ----

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{BarChart, BarWidth};

    const FIVE: [f32; 5] = [10.0, 40.0, 90.0, 25.0, 60.0];
    const TWELVE: [f32; 12] = [
        10.0, 40.0, 25.0, 90.0, 55.0, 70.0, 15.0, 60.0, 35.0, 80.0, 20.0, 50.0,
    ];

    fn bars<C>(color: C, values: &[f32], view: Rectangle, target: &mut Target<C>) -> Drawn
    where
        C: PixelColor + From<Rgb565> + 'static,
    {
        let chart = BarChart::builder()
            .colors(&[color])
            .spacing(1)
            .bar_width(BarWidth::Percentage(1.0))
            .build()
            .unwrap();
        let config = ChartConfig {
            margins: Margins::all(0),
            ..chart.config().clone()
        };
        let result = chart.draw(&series(values), &config, view, target);
        drawn(result, config.margins, Span::Plot)
    }

    fn five(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        bars(Rgb565::BLUE, &FIVE, view, target)
    }

    fn twelve(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        bars(Rgb565::BLUE, &TWELVE, view, target)
    }

    #[test]
    fn five_bars_at_all_sizes() {
        assert_all_sizes(five);
        assert_titled(&SIZES, TITLE_ROWS, five);
    }

    #[test]
    fn twelve_bars_at_all_sizes() {
        assert_all_sizes(twelve);
        assert_titled(&SIZES, TITLE_ROWS, twelve);
    }

    /// Every one of the twelve bars is there: a gap separates each from the next.
    #[test]
    fn twelve_bars_are_all_drawn() {
        for (w, h) in SIZES {
            let mut target = Target::new();
            twelve(view(w, h), &mut target);
            let columns: std::collections::BTreeSet<i32> =
                target.pixels.keys().map(|p| p.0).collect();
            let runs = columns
                .iter()
                .filter(|&&x| !columns.contains(&(x - 1)))
                .count();
            assert_eq!(runs, 12, "{w}x{h}");
        }
    }

    #[test]
    fn default_margins_leave_no_plot_at_96x16() {
        fn defaults(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let chart = BarChart::<Rgb565>::builder().build().unwrap();
            let result = chart.draw(&series(&FIVE), chart.config(), view, target);
            drawn(result, chart.config().margins, Span::Plot)
        }
        let mut target = Target::new();
        let d = defaults(view(96, 16), &mut target);
        assert!(d.result.is_ok());
        assert!(target.pixels.is_empty());
        assert!(check(view(96, 16), defaults).is_err());
    }

    #[test]
    fn bars_on_a_one_bit_display() {
        fn chart(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let d = bars(BinaryColor::On, &FIVE, view, target);
            assert!(target.pixels.values().all(|c| c.is_on()));
            d
        }
        assert_all_sizes(chart);
    }
}

// ---- Pie and donut ----

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::PieChart;

    const SLICES: [f32; 4] = [40.0, 30.0, 20.0, 10.0];

    fn pie(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        let chart = PieChart::<Rgb565>::builder().build().unwrap();
        let result = chart.draw(&series(&SLICES), chart.config(), view, target);
        drawn(result, Margins::all(0), Span::Round)
    }

    fn donut(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        let chart = PieChart::<Rgb565>::builder()
            .balanced_donut()
            .build()
            .unwrap();
        let result = chart.draw(&series(&SLICES), chart.config(), view, target);
        drawn(result, Margins::all(0), Span::Round)
    }

    #[test]
    fn pie_at_all_sizes() {
        assert_all_sizes(pie);
        assert_titled(&SIZES, ROUND_TITLE_ROWS, pie);
    }

    #[test]
    fn donut_at_all_sizes() {
        assert_all_sizes(donut);
        assert_titled(&SIZES, ROUND_TITLE_ROWS, donut);
    }

    #[test]
    fn donut_on_a_one_bit_display() {
        fn chart(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let chart = PieChart::<BinaryColor>::builder()
                .colors(&[BinaryColor::On, BinaryColor::Off])
                .balanced_donut()
                .background_color(BinaryColor::Off)
                .build()
                .unwrap();
            let result = chart.draw(&series(&SLICES), chart.config(), view, target);
            // The background is painted over the whole viewport, so look at
            // the lit pixels only.
            assert!(target.pixels.values().any(|c| c.is_on()));
            drawn(result, Margins::all(0), Span::Round)
        }
        assert_all_sizes(chart);
    }
}

// ---- Scatter ----

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::ScatterChart;

    fn scatter(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        let chart = ScatterChart::<Rgb565>::builder()
            .point_size(3)
            .margins(Margins::all(2))
            .build()
            .unwrap();
        let result = chart.draw(&series(&VALUES), chart.config(), view, target);
        drawn(result, chart.config().margins, Span::Plot)
    }

    #[test]
    fn scatter_at_all_sizes() {
        assert_all_sizes(scatter);
        assert_titled(&SIZES, TITLE_ROWS, scatter);
    }

    #[test]
    fn default_margins_leave_no_plot_at_96x16() {
        fn defaults(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let chart = ScatterChart::<Rgb565>::builder().build().unwrap();
            let result = chart.draw(&series(&VALUES), chart.config(), view, target);
            drawn(result, chart.config().margins, Span::Plot)
        }
        assert!(check(view(96, 16), defaults).is_err());
    }

    #[test]
    fn scatter_on_a_one_bit_display() {
        fn chart(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let chart = ScatterChart::<BinaryColor>::builder()
                .point_color(BinaryColor::On)
                .point_size(3)
                .margins(Margins::all(2))
                .build()
                .unwrap();
            let result = chart.draw(&series(&VALUES), chart.config(), view, target);
            assert!(target.pixels.values().all(|c| c.is_on()));
            drawn(result, chart.config().margins, Span::Plot)
        }
        assert_all_sizes(chart);
    }
}

// ---- Gauge ----

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{GaugeChart, GaugeChartBuilder, GaugeType, NeedleShape};

    /// The sizes at which the gauge is usable: all but 96x16.
    const DIAL_SIZES: [(u32, u32); 5] = [(128, 64), (128, 32), (96, 64), (72, 40), (64, 48)];

    fn dial<C>(
        view: Rectangle,
        needle: C,
        value: f32,
        target: &mut Target<C>,
        zones: fn(GaugeChartBuilder<C>) -> GaugeChartBuilder<C>,
    ) -> Drawn
    where
        C: PixelColor + From<Rgb565> + 'static,
    {
        let (w, h) = (view.size.width, view.size.height);
        let cy = h - 6;
        let r = ((cy.min(w / 2) - 4) / 5 * 5).max(5);
        let builder = GaugeChart::<C>::builder()
            .gauge_type(GaugeType::Custom {
                start_angle: -180.0,
                end_angle: 0.0,
            })
            .radius(r)
            .needle_style(NeedleShape::Line, needle, 0.8, 2);
        let chart = zones(builder).build().unwrap();
        let config = ChartConfig {
            margins: Margins::new((2 * cy).saturating_sub(h), 0, 0, 0),
            ..chart.config().clone()
        };
        let mut data: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, value)).unwrap();
        let result = chart.draw(&data, &config, view, target);
        drawn(result, config.margins, Span::Dial(r))
    }

    fn gauge(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        dial(view, Rgb565::BLACK, 65.0, target, |b| b)
    }

    #[test]
    fn gauge_at_all_usable_sizes() {
        assert_sizes(&DIAL_SIZES, gauge);
        assert_titled(&DIAL_SIZES, ROUND_TITLE_ROWS, gauge);
    }

    /// At 96x16 the picture stays inside, but the hub covers the needle.
    #[test]
    fn gauge_at_96x16_stays_inside_and_hides_its_needle() {
        assert_sizes(&[(96, 16)], gauge);

        let needle = |value: f32| {
            let mut target = Target::new();
            // A colour of its own, to find the needle's pixels.
            dial(view(96, 16), Rgb565::BLUE, value, &mut target, |b| b);
            target
                .pixels
                .values()
                .filter(|&&c| c == Rgb565::BLUE)
                .count()
        };
        assert_eq!(needle(0.0) + needle(50.0) + needle(100.0), 0);
    }

    #[test]
    fn default_radius_does_not_fit_any_size() {
        for (w, h) in SIZES {
            let chart = GaugeChart::<Rgb565>::builder().build().unwrap();
            let mut data: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
            data.push(Point2D::new(0.0, 65.0)).unwrap();
            let mut target = Target::new();
            let view = view(w, h);
            chart
                .draw(&data, chart.config(), view, &mut target)
                .unwrap();
            assert!(
                target
                    .pixels
                    .keys()
                    .any(|&(x, y)| !view.contains(Point::new(x, y))),
                "{w}x{h}"
            );
        }
    }

    #[test]
    fn gauge_on_a_one_bit_display() {
        fn chart(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let d = dial(view, BinaryColor::On, 65.0, target, |b| {
                b.clear_threshold_zones()
                    .add_threshold_zone(0.0, 30.0, BinaryColor::Off)
                    .add_threshold_zone(30.0, 70.0, BinaryColor::On)
                    .add_threshold_zone(70.0, 100.0, BinaryColor::Off)
            });
            assert!(target.pixels.values().any(|c| c.is_on()));
            assert!(target.pixels.values().any(|c| c.is_off()));
            d
        }
        assert_sizes(&DIAL_SIZES, chart);
    }
}

// ---- Stacked bars and lines ----

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked {
    use super::*;
    use embedded_charts::chart::{AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData};

    fn layers(colors: [Rgb565; 3]) -> StackedData<Point2D, 256> {
        let mut data = StackedData::new();
        for (values, color) in [
            [10.0, 30.0, 20.0, 40.0, 25.0],
            [20.0, 10.0, 30.0, 20.0, 15.0],
            [15.0, 20.0, 10.0, 30.0, 20.0],
        ]
        .iter()
        .zip(colors)
        {
            data.add_layer(series(values), "layer", color).unwrap();
        }
        data
    }

    const RGB: [Rgb565; 3] = [Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN];
    /// Neighbouring layers alternate; `WHITE` is `On` and `BLACK` is `Off`.
    const ONE_BIT: [Rgb565; 3] = [Rgb565::WHITE, Rgb565::BLACK, Rgb565::WHITE];

    fn bars<C>(colors: [Rgb565; 3], view: Rectangle, target: &mut Target<C>) -> Drawn
    where
        C: PixelColor + From<Rgb565> + 'static,
    {
        let chart = AnimatedStackedBarChart::<C>::builder()
            .margins(Margins::all(1))
            .spacing(1)
            .build()
            .unwrap();
        let result = chart.draw(&layers(colors), chart.config(), view, target);
        drawn(result, chart.config().margins, Span::Plot)
    }

    fn lines<C>(colors: [Rgb565; 3], view: Rectangle, target: &mut Target<C>) -> Drawn
    where
        C: PixelColor + From<Rgb565> + 'static,
    {
        let chart = AnimatedStackedLineChart::<C>::builder()
            .margins(Margins::all(1))
            .line_width(1)
            .build()
            .unwrap();
        let result = chart.draw(&layers(colors), chart.config(), view, target);
        drawn(result, chart.config().margins, Span::Plot)
    }

    #[test]
    fn stacked_bars_at_all_sizes() {
        fn chart(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            bars(RGB, view, target)
        }
        assert_all_sizes(chart);
        assert_titled(&SIZES, TITLE_ROWS, chart);
    }

    #[test]
    fn stacked_lines_at_all_sizes() {
        fn chart(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            lines(RGB, view, target)
        }
        assert_all_sizes(chart);
        assert_titled(&SIZES, TITLE_ROWS, chart);
    }

    #[test]
    fn default_margins_leave_no_plot_at_96x16() {
        fn default_bars(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let chart = AnimatedStackedBarChart::<Rgb565>::builder()
                .build()
                .unwrap();
            let result = chart.draw(&layers(RGB), chart.config(), view, target);
            drawn(result, chart.config().margins, Span::Plot)
        }
        fn default_lines(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let chart = AnimatedStackedLineChart::<Rgb565>::builder()
                .build()
                .unwrap();
            let result = chart.draw(&layers(RGB), chart.config(), view, target);
            drawn(result, chart.config().margins, Span::Plot)
        }
        assert!(check(view(96, 16), default_bars).is_err());
        assert!(check(view(96, 16), default_lines).is_err());
    }

    #[test]
    fn stacked_charts_on_a_one_bit_display() {
        fn one_bit_bars(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let d = bars(ONE_BIT, view, target);
            assert!(target.pixels.values().any(|c| c.is_on()));
            d
        }
        fn one_bit_lines(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let d = lines(ONE_BIT, view, target);
            assert!(target.pixels.values().any(|c| c.is_on()));
            d
        }
        assert_all_sizes(one_bit_bars);
        assert_all_sizes(one_bit_lines);
    }
}

// ---- Heatmap ----

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    fn cells<C>(colors: &[C], view: Rectangle, target: &mut Target<C>) -> Drawn
    where
        C: PixelColor + From<Rgb565> + Into<embedded_graphics::pixelcolor::Rgb888> + 'static,
    {
        let chart = HeatmapChart::<C>::builder()
            .ramp(ColorRamp::from_colors(colors).unwrap())
            .build()
            .unwrap();
        let mut data: HeatmapData<8, 4> = HeatmapData::new();
        for row in 0..4 {
            for col in 0..8 {
                data.set(col, row, (row * 8 + col) as f32).unwrap();
            }
        }
        let result = chart.draw(&data, view, target);
        drawn(result, chart.style().margins, Span::Plot)
    }

    fn heatmap(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        cells(&[Rgb565::BLUE, Rgb565::RED], view, target)
    }

    #[test]
    fn heatmap_at_all_sizes() {
        assert_all_sizes(heatmap);
        assert_titled(&SIZES, TITLE_ROWS, heatmap);
    }

    #[test]
    fn heatmap_on_a_one_bit_display() {
        fn chart(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let d = cells(&[BinaryColor::Off, BinaryColor::On], view, target);
            assert!(target.pixels.values().any(|c| c.is_on()));
            assert!(target.pixels.values().any(|c| c.is_off()));
            d
        }
        assert_all_sizes(chart);
    }
}

// ---- Box plot ----

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    fn stats() -> BoxPlotData<4> {
        let mut data = BoxPlotData::new();
        for [min, q1, median, q3, max] in [
            [0.0, 20.0, 40.0, 60.0, 80.0],
            [10.0, 30.0, 50.0, 70.0, 100.0],
            [20.0, 35.0, 45.0, 55.0, 75.0],
            [5.0, 25.0, 55.0, 65.0, 90.0],
        ] {
            data.push(BoxPlotStats::new(min, q1, median, q3, max).unwrap())
                .unwrap();
        }
        data
    }

    fn boxes(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        let chart = BoxPlotChart::<Rgb565>::builder()
            .margins(Margins::all(1))
            .build()
            .unwrap();
        let result = chart.draw(&stats(), view, target);
        drawn(result, Margins::all(1), Span::Plot)
    }

    #[test]
    fn box_plot_at_all_sizes() {
        assert_all_sizes(boxes);
        assert_titled(&SIZES, TITLE_ROWS, boxes);
    }

    #[test]
    fn default_margins_leave_no_plot_at_96x16() {
        fn defaults(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let chart = BoxPlotChart::<Rgb565>::builder().build().unwrap();
            let result = chart.draw(&stats(), view, target);
            drawn(result, Margins::all(10), Span::Plot)
        }
        assert!(check(view(96, 16), defaults).is_err());
    }

    #[test]
    fn box_plot_on_a_one_bit_display() {
        fn chart(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let chart = BoxPlotChart::<BinaryColor>::builder()
                .box_color(BinaryColor::On)
                .median_color(BinaryColor::Off)
                .whisker_color(BinaryColor::On)
                .margins(Margins::all(1))
                .build()
                .unwrap();
            let result = chart.draw(&stats(), view, target);
            assert!(target.pixels.values().any(|c| c.is_on()));
            assert!(target.pixels.values().any(|c| c.is_off()));
            drawn(result, Margins::all(1), Span::Plot)
        }
        assert_all_sizes(chart);
    }
}

// ---- Error bars ----

#[cfg(feature = "error-bars")]
mod error_bars {
    use super::*;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};

    fn points() -> ErrorBarData<8> {
        let mut data = ErrorBarData::new();
        for (i, y) in VALUES.into_iter().enumerate() {
            data.push(ErrorPoint::new(
                Point2D::new(i as f32, y),
                ErrorValue::symmetric(8.0),
            ))
            .unwrap();
        }
        data
    }

    fn bars<C>(color: Option<C>, view: Rectangle, target: &mut Target<C>) -> Drawn
    where
        C: PixelColor + From<Rgb565> + 'static,
    {
        let mut builder = ErrorBarRenderer::<C>::builder()
            .margins(Margins::all(2))
            .cap_width(3);
        if let Some(color) = color {
            builder = builder.color(color);
        }
        let result = builder.build().draw(&points(), view, target);
        drawn(result, Margins::all(2), Span::Plot)
    }

    fn error_bars(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
        bars(None, view, target)
    }

    #[test]
    fn error_bars_at_all_sizes() {
        assert_all_sizes(error_bars);
        assert_titled(&SIZES, TITLE_ROWS, error_bars);
    }

    #[test]
    fn default_margins_leave_no_plot_at_96x16() {
        fn defaults(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let result =
                ErrorBarRenderer::<Rgb565>::builder()
                    .build()
                    .draw(&points(), view, target);
            drawn(result, Margins::all(10), Span::Plot)
        }
        assert!(check(view(96, 16), defaults).is_err());
    }

    #[test]
    fn error_bars_on_a_one_bit_display() {
        fn chart(view: Rectangle, target: &mut Target<BinaryColor>) -> Drawn {
            let d = bars(Some(BinaryColor::On), view, target);
            assert!(target.pixels.values().all(|c| c.is_on()));
            d
        }
        assert_all_sizes(chart);
    }
}

// ---- Axes, grid and legend ----

#[cfg(any(feature = "line", feature = "bar"))]
mod axes_grid_legend {
    use super::*;
    // The layout module has its own LegendPosition, not the one of the legend
    // module.
    use embedded_charts::axes::{
        AxisOrientation, AxisPosition, AxisStyle, LinearAxis, LinearAxisBuilder,
    };
    use embedded_charts::grid::{GridSpacing, GridSystem};
    use embedded_charts::layout::LegendPosition as Side;
    use embedded_charts::legend::{
        LegendBuilder, LegendRenderer, LegendStyle, StandardLegendBuilder, StandardLegendRenderer,
        TextStyle,
    };

    /// The sizes with room for axes: all but 96x16.
    const AXIS_SIZES: [(u32, u32); 5] = [(128, 64), (128, 32), (96, 64), (72, 40), (64, 48)];

    /// Room for the axis labels around the plot.
    const AXIS_MARGINS: Margins = Margins::new(7, 3, 9, 20);

    fn axis(
        orientation: AxisOrientation,
        position: AxisPosition,
        label_offset: u32,
        max: f32,
        height: u32,
    ) -> LinearAxis<f32, Rgb565> {
        LinearAxisBuilder::<f32, _>::new(orientation, position)
            .range(0.0, max)
            .style(AxisStyle::minimal().with_label_offset(label_offset))
            .tick_count(if height <= 40 { 2 } else { 3 })
            .without_minor_ticks()
            .show_ticks(false)
            .build()
            .unwrap()
    }

    fn x_axis(height: u32) -> LinearAxis<f32, Rgb565> {
        axis(
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
            9,
            7.0,
            height,
        )
    }

    fn y_axis(height: u32) -> LinearAxis<f32, Rgb565> {
        axis(
            AxisOrientation::Vertical,
            AxisPosition::Left,
            11,
            90.0,
            height,
        )
    }

    fn grid() -> GridSystem<Rgb565> {
        GridSystem::builder()
            .horizontal_linear(GridSpacing::Auto)
            .vertical_linear(GridSpacing::Auto)
            .minimal()
            .build()
    }

    /// The legend area and the chart area of a viewport.
    fn legend_split(view: Rectangle) -> (Rectangle, Rectangle) {
        let side = if view.size.height <= 32 {
            Side::Right
        } else {
            Side::Top
        };
        let layout = ChartLayout::new(view)
            .with_legend(side, Size::new(54, 11))
            .unwrap();
        (layout.legend_area.unwrap(), layout.chart_area())
    }

    /// The legend fits its own area at every size.
    #[test]
    fn legend_at_all_sizes() {
        for (w, h) in SIZES {
            let (legend_area, chart_area) = legend_split(view(w, h));
            assert!(legend_area.intersection(&chart_area).is_zero_sized());

            let legend = StandardLegendBuilder::<Rgb565>::new()
                .style(LegendStyle::new().with_text(TextStyle::new().with_line_height(10)))
                .add_line_entry("Temp", Rgb565::BLUE)
                .unwrap()
                .build()
                .unwrap();
            let mut target = Target::new();
            StandardLegendRenderer::new()
                .render(&legend, legend_area, &mut target)
                .unwrap();
            assert!(!target.pixels.is_empty(), "{w}x{h}");
            assert!(
                target
                    .pixels
                    .keys()
                    .all(|&(x, y)| legend_area.contains(Point::new(x, y))),
                "{w}x{h}"
            );
        }
    }

    #[cfg(feature = "line")]
    #[test]
    fn line_with_axes_grid_and_legend() {
        use embedded_charts::chart::LineChart;

        fn chart(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let h = view.size.height;
            let chart = LineChart::<Rgb565>::builder()
                .margins(AXIS_MARGINS)
                .with_x_axis(x_axis(h))
                .with_y_axis(y_axis(h))
                .with_grid(grid())
                .build()
                .unwrap();
            let result = chart.draw(&series(&VALUES), chart.config(), view, target);
            drawn(result, chart.config().margins, Span::Plot)
        }
        for (w, h) in AXIS_SIZES {
            let area = legend_split(view(w, h)).1;
            check(area, chart).unwrap_or_else(|e| panic!("{w}x{h}: {e}"));
        }
        // At 96x16 there is room for the legend but not for axes.
        fn no_axes(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let chart = LineChart::<Rgb565>::builder()
                .margins(Margins::all(1))
                .build()
                .unwrap();
            let result = chart.draw(&series(&VALUES), chart.config(), view, target);
            drawn(result, chart.config().margins, Span::Plot)
        }
        check(legend_split(view(96, 16)).1, no_axes).unwrap();
    }

    /// A bar chart has no axis or grid setters: draw the grid before it and the
    /// value axis after it, around the same plot area.
    #[cfg(feature = "bar")]
    #[test]
    fn bar_with_axis_grid_and_legend() {
        use embedded_charts::chart::{BarChart, BarWidth};

        fn bars(view: Rectangle, margins: Margins, target: &mut Target<Rgb565>) -> ChartResult<()> {
            let chart = BarChart::<Rgb565>::builder()
                .colors(&[Rgb565::BLUE])
                .spacing(1)
                .bar_width(BarWidth::Percentage(1.0))
                .build()
                .unwrap();
            let config = ChartConfig {
                margins,
                ..chart.config().clone()
            };
            chart.draw(
                &series(&[10.0, 40.0, 90.0, 25.0, 60.0]),
                &config,
                view,
                target,
            )
        }
        fn chart(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let plot = AXIS_MARGINS.apply_to(view);
            grid().draw(plot, target).unwrap();
            let result = bars(view, AXIS_MARGINS, target);
            y_axis(view.size.height)
                .draw_axis_only(plot, target)
                .unwrap();
            drawn(result, AXIS_MARGINS, Span::Plot)
        }
        for (w, h) in AXIS_SIZES {
            let area = legend_split(view(w, h)).1;
            check(area, chart).unwrap_or_else(|e| panic!("{w}x{h}: {e}"));
        }
        fn no_axes(view: Rectangle, target: &mut Target<Rgb565>) -> Drawn {
            let result = bars(view, Margins::all(0), target);
            drawn(result, Margins::all(0), Span::Plot)
        }
        check(legend_split(view(96, 16)).1, no_axes).unwrap();
    }
}
