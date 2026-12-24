//! Line, smoothed line, curve and stacked line scenarios.

use crate::{FrameBuffer, Scenario};
use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::{
    geometry::Dimensions,
    pixelcolor::{Rgb565, RgbColor},
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[Scenario::draw("line_plain", line_plain)];

/// Y values at x = 0, 1, 2, ...
const VALUES: [f32; 12] = [
    3.0, 7.5, 5.25, 12.0, 9.5, 15.75, 11.0, 18.5, 14.25, 8.0, 10.5, 4.75,
];

/// A line chart with default settings over the whole frame.
fn line_plain(fb: &mut FrameBuffer) -> bool {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    let mut x = 0.0;
    for y in black_box(VALUES) {
        if data.push(Point2D::new(x, y)).is_err() {
            return false;
        }
        x += 1.0;
    }
    let Ok(chart) = LineChart::builder().line_color(Rgb565::GREEN).build() else {
        return false;
    };
    let viewport = black_box(fb.bounding_box());
    chart.draw(&data, chart.config(), viewport, fb).is_ok()
}
