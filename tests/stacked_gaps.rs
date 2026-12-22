//! Limits, settings and empty segments of the stacked charts.

#![cfg(all(feature = "stacked-charts", feature = "animations"))]

use embedded_charts::chart::traits::{Chart, ChartConfig, Margins};
use embedded_charts::chart::{
    AnimatedStackedBarChart as Bars, AnimatedStackedLineChart as Lines, StackedBarWidth,
    StackedData,
};
use embedded_charts::data::{DataSeries, Point2D, StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Records calls; `fill_solid` never walks the pixels of a rectangle.
#[derive(Default)]
struct Recorder {
    fills: Vec<Rectangle>,
    pixels: Vec<Point>,
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        rect(0, 0, 320, 240)
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.pixels.extend(pixels.into_iter().map(|p| p.0));
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        self.fills.push(*area);
        Ok(())
    }
}

fn data(layers: &[&[f32]]) -> Box<StackedData<Point2D, 256>> {
    let mut data = Box::new(StackedData::new());
    for ys in layers {
        let mut series = StaticDataSeries::new();
        for (i, y) in ys.iter().enumerate() {
            series.push(Point2D::new(i as f32, *y)).unwrap();
        }
        data.add_layer(series, "l", Rgb565::RED).unwrap();
    }
    data
}

/// No margins and no background.
fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins {
            top: 0,
            bottom: 0,
            left: 0,
            right: 0,
        },
        background_color: None,
        ..ChartConfig::default()
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

const VIEWPORT: Rectangle = Rectangle::new(Point::zero(), Size::new(100, 50));

/// The rectangles a bar chart fills.
fn fills(
    chart: &Bars<Rgb565>,
    data: &StackedData<Point2D, 256>,
    config: &ChartConfig<Rgb565>,
    viewport: Rectangle,
) -> Vec<Rectangle> {
    let mut target = Recorder::default();
    chart.draw(data, config, viewport, &mut target).unwrap();
    target.fills
}

#[test]
fn plot_edges_are_usable_up_to_2_pow_30_and_empty_beyond() {
    const LIMIT: i32 = 1 << 30;
    const L: u32 = 1 << 30;
    const FAR: i32 = -600_000_000;
    let data = data(&[&[1.0]]);
    let drawn = |viewport| !fills(&Bars::new(), &data, &config(), viewport).is_empty();

    assert!(drawn(rect(0, 0, L, 10)), "right edge at the limit");
    assert!(drawn(rect(0, 0, 10, L)), "bottom edge at the limit");
    assert!(drawn(rect(-LIMIT, 0, L + 100, 10)), "left edge at -limit");
    assert!(drawn(rect(0, -LIMIT, 10, L + 100)), "top edge at -limit");

    assert!(!drawn(rect(0, 0, L + 1, 10)), "too far right");
    assert!(!drawn(rect(0, 0, 10, L + 1)), "too far down");
    assert!(!drawn(rect(5, 0, L, 10)), "x + width beyond");
    assert!(!drawn(rect(0, 5, 10, L)), "y + height beyond");
    assert!(!drawn(rect(FAR, 0, u32::MAX, 10)), "huge width");
    assert!(!drawn(rect(0, FAR, 10, u32::MAX)), "huge height");
}

#[test]
fn background_is_not_filled_beyond_2_pow_20() {
    const L: u32 = 1 << 20;
    let data = data(&[&[1.0]]);
    let mut config = config();
    config.background_color = Some(Rgb565::BLUE);
    let filled = |viewport| fills(&Bars::new(), &data, &config, viewport).contains(&viewport);

    assert!(filled(rect(0, 0, 100, 100)));
    assert!(!filled(rect(10, 0, L, 100)), "right edge");
    assert!(!filled(rect(0, 10, 100, L)), "bottom edge");
    assert!(!filled(rect(0, 0, L + 1, 100)), "width");
    assert!(!filled(rect(0, 0, 100, L + 1)), "height");
}

#[test]
fn layers_without_points_make_the_stack_empty() {
    assert!(data(&[&[]]).is_empty());
}

#[test]
fn fixed_bar_width_set_on_the_chart_is_used() {
    let mut chart = Bars::new();
    chart.set_bar_width(StackedBarWidth::Fixed(10));
    let drawn = fills(&chart, &data(&[&[1.0]]), &config(), VIEWPORT);
    assert_eq!(drawn, [rect(45, 1, 10, 49)]);
}

#[test]
fn percentage_bar_width_is_a_share_of_the_plot() {
    let mut chart = Bars::new();
    chart.set_bar_width(StackedBarWidth::Percentage(0.25));
    let drawn = fills(&chart, &data(&[&[1.0]]), &config(), VIEWPORT);
    assert_eq!(drawn[0].size.width, 25);
}

#[test]
fn last_bar_is_clipped_at_the_right_edge_of_the_plot() {
    let mut chart = Bars::new();
    chart.set_bar_width(StackedBarWidth::Fixed(40));
    let data = data(&[&[1.0, 1.0, 1.0]]);
    let drawn = fills(&chart, &data, &config(), rect(10, 0, 100, 50));
    assert_eq!(drawn.len(), 3);
    assert_eq!(drawn[2], rect(100, 1, 10, 49));
}

#[test]
fn zero_height_segment_is_not_sent_to_the_display() {
    let data = data(&[&[10.0], &[0.0]]);
    let drawn = fills(&Bars::new(), &data, &config(), VIEWPORT);
    assert_eq!(drawn.len(), 1, "{drawn:?}");
}

#[test]
fn builder_bar_width_keeps_earlier_settings() {
    let chart = Bars::<Rgb565>::builder()
        .background_color(Rgb565::BLUE)
        .spacing(0)
        .bar_width(StackedBarWidth::Auto)
        .build()
        .unwrap();
    assert_eq!(chart.config().background_color, Some(Rgb565::BLUE));
    let drawn = fills(&chart, &data(&[&[1.0, 1.0]]), &config(), VIEWPORT);
    assert_eq!(drawn[0].size.width, 50);
}

#[test]
fn builder_spacing_keeps_earlier_settings() {
    let chart = Bars::<Rgb565>::builder()
        .background_color(Rgb565::BLUE)
        .bar_width(StackedBarWidth::Fixed(10))
        .spacing(20)
        .build()
        .unwrap();
    assert_eq!(chart.config().background_color, Some(Rgb565::BLUE));
    let drawn = fills(&chart, &data(&[&[1.0, 1.0]]), &config(), VIEWPORT);
    assert_eq!(drawn[0], rect(30, 1, 10, 49));
    assert_eq!(drawn[1].top_left.x, 60);
}

#[test]
fn line_chart_with_negative_upper_layer_stays_below_the_plot_top() {
    let mut chart = Lines::new();
    chart.set_line_width(1);
    let mut target = Recorder::default();
    let data = data(&[&[10.0, 10.0], &[-5.0, -5.0]]);
    chart
        .draw(&data, &config(), rect(0, 20, 100, 50), &mut target)
        .unwrap();
    let fill_rows = target.fills.iter().map(|area| area.top_left.y);
    let top = fill_rows.chain(target.pixels.iter().map(|p| p.y)).min();
    // `is_some_and`: a chart that draws nothing must not pass.
    assert!(top.is_some_and(|y| y >= 20), "top row: {top:?}");
}
