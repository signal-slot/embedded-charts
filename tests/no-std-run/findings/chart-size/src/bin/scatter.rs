//! A scatter chart with nothing set but its colour.
#![no_std]
#![no_main]

use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::BinaryColor;

#[cortex_m_rt::entry]
fn main() -> ! {
    chart_size::show("scatter", |frame| {
        // The chart first and then the data through `black_box`: the other
        // order lets the compiler remove most of the unused code by itself.
        let Ok(chart) = ScatterChart::builder().point_color(BinaryColor::On).build() else {
            return false;
        };
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for (x, y) in black_box([(0., 3.), (1., 9.), (2., 4.), (3., 12.), (4., 7.), (5., 10.)]) {
            if data.push(Point2D::new(x, y)).is_err() {
                return false;
            }
        }
        chart
            .draw(&data, chart.config(), chart_size::viewport(), frame)
            .is_ok()
    });
    chart_size::done()
}
