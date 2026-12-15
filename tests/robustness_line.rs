//! Robustness (no-panic) tests for the line chart.
#![cfg(feature = "line")]

mod robustness_support;

use embedded_charts::{
    chart::{
        line::LineChart,
        traits::{Chart, ChartBuilder, Margins},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use robustness_support::*;

fn draw_default(pts: &[Point2D], viewport: Rectangle) {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for p in pts {
        let _ = data.push(*p);
    }
    let c = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .margins(Margins::all(10))
        .build()
        .unwrap();
    let mut t = RecordingTarget::<Rgb565>::new();
    let _ = c.draw(&data, c.config(), viewport, &mut t);
}

/// `Margins::apply_to` overflowed `i32` for a viewport at the i32 limits.
#[test]
fn regression_viewport_at_i32_max_with_margins() {
    let pts = [Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0)];
    for (x, y) in [(i32::MAX, i32::MAX), (i32::MAX - 5, 0)] {
        draw_default(&pts, Rectangle::new(Point::new(x, y), Size::new(100, 100)));
    }
}
