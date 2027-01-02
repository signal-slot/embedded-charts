//! Stacked charts in a plot exactly 2^31 pixels wide or tall.
//!
//! Such a plot starts and ends inside the accepted range (-2^30 to 2^30), but
//! its length does not fit `i32`. It is left empty, like every larger plot.

#![cfg(feature = "stacked-charts")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const START: i32 = -(1 << 30);
const TOO_LONG: u32 = 1 << 31;

/// Keeps the filled rectangles; their pixels would be billions. It stops after
/// a few, so that a chart that draws a span per row of such a plot fails
/// instead of filling the memory.
#[derive(Default)]
struct Fills(Vec<Rectangle>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("expected filled rectangles only");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        assert!(self.0.len() < 16, "more rectangles than one bar needs");
        self.0.push(*area);
        Ok(())
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn data(points: usize) -> StackedData<Point2D, 256> {
    let mut series = StaticDataSeries::new();
    for x in 0..points {
        series.push(Point2D::new(x as f32, 1.0)).unwrap();
    }
    let mut data = StackedData::new();
    data.add_layer(series, "layer", Rgb565::RED).unwrap();
    data
}

fn config(margin: u32) -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins::all(margin),
        ..ChartConfig::default()
    }
}

fn bars(viewport: Rectangle, margin: u32) -> Vec<Rectangle> {
    let mut fills = Fills::default();
    AnimatedStackedBarChart::<Rgb565>::new()
        .draw(&data(1), &config(margin), viewport, &mut fills)
        .unwrap();
    fills.0
}

fn lines(viewport: Rectangle) -> Vec<Rectangle> {
    let mut fills = Fills::default();
    AnimatedStackedLineChart::<Rgb565>::new()
        .draw(&data(2), &config(0), viewport, &mut fills)
        .unwrap();
    fills.0
}

#[test]
fn a_bar_plot_two_to_the_31_pixels_tall_is_left_empty() {
    assert_eq!(bars(rect(0, START, 1, TOO_LONG), 0), []);
    // The same plot inside margins.
    assert_eq!(bars(rect(0, START - 1, 40, TOO_LONG + 2), 1), []);
}

#[test]
fn a_bar_plot_two_to_the_31_pixels_wide_is_left_empty() {
    assert_eq!(bars(rect(START, 0, TOO_LONG, 40), 0), []);
    assert_eq!(bars(rect(START - 1, 0, TOO_LONG + 2, 40), 1), []);
}

#[test]
fn a_line_plot_two_to_the_31_pixels_long_is_left_empty() {
    assert_eq!(lines(rect(0, START, 40, TOO_LONG)), []);
    assert_eq!(lines(rect(START, 0, TOO_LONG, 40)), []);
}

/// One pixel shorter than 2^31 is still drawn.
#[test]
fn the_longest_bar_plots_are_drawn() {
    assert_eq!(
        bars(rect(START, 0, TOO_LONG - 1, 40), 0),
        [rect(START, 1, TOO_LONG - 1, 39)]
    );
    // The free top row is lost in the rounding of `f32`.
    assert_eq!(
        bars(rect(0, START, 40, TOO_LONG - 1), 0),
        [rect(0, START, 40, TOO_LONG - 1)]
    );
}
