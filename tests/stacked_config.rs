//! The stacked charts fill the viewport with the background colour of the
//! config passed to `draw`, and hand back the config their builder stored.

#![cfg(feature = "stacked-charts")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData,
    },
    data::{point::Point2D, series::StaticDataSeries, DataSeries},
    error::ChartResult,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIZE: usize = 64;
const BACKGROUND: Rgb565 = Rgb565::YELLOW;
/// What a pixel that was never drawn holds.
const UNTOUCHED: Rgb565 = Rgb565::BLACK;

#[derive(Debug, PartialEq)]
struct Canvas(Vec<Rgb565>);

impl Canvas {
    fn new() -> Self {
        Self(vec![UNTOUCHED; SIZE * SIZE])
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(SIZE as u32, SIZE as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < SIZE && (p.y as usize) < SIZE {
                self.0[p.y as usize * SIZE + p.x as usize] = color;
            }
        }
        Ok(())
    }
}

type Data = StackedData<Point2D, 256>;

/// Two layers of `points` points each.
fn data(points: usize) -> Data {
    let mut data = StackedData::new();
    for (label, value, color) in [("a", 3.0, Rgb565::RED), ("b", 1.0, Rgb565::BLUE)] {
        let mut series = StaticDataSeries::new();
        for x in 0..points {
            series
                .push(Point2D::new(x as f32, value + x as f32))
                .unwrap();
        }
        data.add_layer(series, label, color).unwrap();
    }
    data
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::new(8, 4), Size::new(48, 40))
}

fn config(background_color: Option<Rgb565>, margins: Margins) -> ChartConfig<Rgb565> {
    ChartConfig {
        background_color,
        margins,
        ..ChartConfig::default()
    }
}

fn draw<C>(chart: &C, data: &Data, config: &ChartConfig<Rgb565>) -> Canvas
where
    C: Chart<Rgb565, Data = Data, Config = ChartConfig<Rgb565>>,
{
    let mut canvas = Canvas::new();
    chart.draw(data, config, viewport(), &mut canvas).unwrap();
    canvas
}

/// The picture with a background is the picture without one, with the
/// background colour wherever that one left a pixel of the viewport untouched.
/// Pixels outside the viewport are the same in both.
fn assert_background_under(plain: &Canvas, filled: &Canvas) {
    for y in 0..SIZE as i32 {
        for x in 0..SIZE as i32 {
            let index = y as usize * SIZE + x as usize;
            let expected = match plain.0[index] {
                UNTOUCHED if viewport().contains(Point::new(x, y)) => BACKGROUND,
                drawn => drawn,
            };
            assert_eq!(filled.0[index], expected, "pixel ({x}, {y})");
        }
    }
}

fn check_background<C>(chart: &C)
where
    C: Chart<Rgb565, Data = Data, Config = ChartConfig<Rgb565>>,
{
    // The last margins leave no drawing area; the viewport is still filled.
    for margins in [Margins::all(0), Margins::all(6), Margins::all(100)] {
        for points in [1, 4] {
            let data = data(points);
            let plain = draw(chart, &data, &config(None, margins));
            let filled = draw(chart, &data, &config(Some(BACKGROUND), margins));
            assert_background_under(&plain, &filled);
        }
    }
}

#[test]
fn stacked_bar_chart_fills_the_background() {
    check_background(&AnimatedStackedBarChart::<Rgb565>::new());
}

#[test]
fn stacked_line_chart_fills_the_background() {
    check_background(&AnimatedStackedLineChart::<Rgb565>::new());
}

/// Without anything to plot nothing is drawn, not even the background.
fn check_no_data<C>(chart: &C)
where
    C: Chart<Rgb565, Data = Data, Config = ChartConfig<Rgb565>>,
{
    let config = config(Some(BACKGROUND), Margins::all(0));
    for empty in [Data::new(), data(0)] {
        assert_eq!(draw(chart, &empty, &config), Canvas::new());
    }

    let mut uneven = data(2);
    let mut series = StaticDataSeries::new();
    series.push(Point2D::new(0.0, 1.0)).unwrap();
    uneven.add_layer(series, "short", Rgb565::GREEN).unwrap();
    assert_eq!(uneven.layer(2).map(|layer| layer.len()), Some(1));
    let mut canvas = Canvas::new();
    let result: ChartResult<()> = chart.draw(&uneven, &config, viewport(), &mut canvas);
    assert!(result.is_err());
    assert_eq!(canvas, Canvas::new());
}

#[test]
fn stacked_charts_draw_nothing_without_data() {
    check_no_data(&AnimatedStackedBarChart::<Rgb565>::new());
    check_no_data(&AnimatedStackedLineChart::<Rgb565>::new());
}

/// A viewport far beyond any display is not filled: a target without a fast
/// fill would walk every pixel of it.
fn check_huge_viewport<C>(chart: &C)
where
    C: Chart<Rgb565, Data = Data, Config = ChartConfig<Rgb565>>,
{
    let huge = Rectangle::new(Point::zero(), Size::new(u32::MAX, u32::MAX));
    let mut canvas = Canvas::new();
    let config = config(Some(BACKGROUND), Margins::all(0));
    chart.draw(&data(2), &config, huge, &mut canvas).unwrap();
    assert!(!canvas.0.contains(&BACKGROUND));
}

#[test]
fn stacked_charts_do_not_fill_a_viewport_no_display_has() {
    check_huge_viewport(&AnimatedStackedBarChart::<Rgb565>::new());
    check_huge_viewport(&AnimatedStackedLineChart::<Rgb565>::new());
}

#[cfg(feature = "animations")]
#[test]
fn draw_animated_fills_the_background() {
    use embedded_charts::chart::traits::AnimatedChart;

    fn check<C>(chart: &C)
    where
        C: AnimatedChart<Rgb565, Data = Data, Config = ChartConfig<Rgb565>>,
    {
        let data = data(4);
        let animated = |config: &ChartConfig<Rgb565>| {
            let mut canvas = Canvas::new();
            chart
                .draw_animated(&data, config, viewport(), &mut canvas, 50)
                .unwrap();
            canvas
        };
        let margins = Margins::all(6);
        assert_background_under(
            &animated(&config(None, margins)),
            &animated(&config(Some(BACKGROUND), margins)),
        );
    }

    check(&AnimatedStackedBarChart::<Rgb565>::new());
    check(&AnimatedStackedLineChart::<Rgb565>::new());
}

fn stored_margins() -> Margins {
    Margins::new(2, 4, 6, 8)
}

fn assert_stored(config: &ChartConfig<Rgb565>) {
    assert_eq!(config.title.as_deref(), Some("Title"));
    assert_eq!(config.background_color, Some(BACKGROUND));
    assert_eq!(config.margins, stored_margins());
}

#[test]
fn bar_builder_settings_apply_through_config() {
    let mut chart = AnimatedStackedBarChart::<Rgb565>::builder()
        .with_title("Title")
        .background_color(BACKGROUND)
        .margins(stored_margins())
        .build()
        .unwrap();
    assert_stored(chart.config());

    let data = data(4);
    let expected = draw(&chart, &data, &config(Some(BACKGROUND), stored_margins()));
    assert_eq!(draw(&chart, &data, chart.config()), expected);

    // The config passed to `draw` wins over the stored one.
    let passed = config(None, Margins::all(0));
    assert_eq!(
        draw(&chart, &data, &passed),
        draw(&AnimatedStackedBarChart::new(), &data, &passed)
    );

    chart.set_config(passed);
    assert_eq!(chart.config().background_color, None);
    assert_eq!(chart.config().margins, Margins::all(0));
    assert_eq!(chart.config().title, None);
}

#[test]
fn line_builder_settings_apply_through_config() {
    let mut chart = AnimatedStackedLineChart::<Rgb565>::builder()
        .with_title("Title")
        .background_color(BACKGROUND)
        .margins(stored_margins())
        .build()
        .unwrap();
    assert_stored(chart.config());

    let data = data(4);
    let expected = draw(&chart, &data, &config(Some(BACKGROUND), stored_margins()));
    assert_eq!(draw(&chart, &data, chart.config()), expected);

    // The config passed to `draw` wins over the stored one.
    let passed = config(None, Margins::all(0));
    assert_eq!(
        draw(&chart, &data, &passed),
        draw(&AnimatedStackedLineChart::new(), &data, &passed)
    );

    chart.set_config(passed);
    assert_eq!(chart.config().background_color, None);
    assert_eq!(chart.config().margins, Margins::all(0));
    assert_eq!(chart.config().title, None);
}
