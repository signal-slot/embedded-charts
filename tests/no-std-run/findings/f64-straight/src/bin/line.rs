//! A line chart with nothing set but its colour.
#![cfg_attr(target_os = "none", no_std, no_main)]
f64_straight::image!(image::draw);

#[cfg(target_os = "none")]
mod image {
    use core::hint::black_box;
    use embedded_charts::prelude::*;
    use embedded_graphics::pixelcolor::BinaryColor;
    use f64_straight::image::{viewport, Frame};

    pub fn draw(frame: &mut Frame) -> bool {
        // The chart first and then the data through `black_box`: the other
        // order lets the compiler remove most of the unused code by itself.
        let Ok(chart) = LineChart::builder().line_color(BinaryColor::On).build() else {
            return false;
        };
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for (x, y) in black_box([(0., 3.), (1., 9.), (2., 4.), (3., 12.), (4., 7.), (5., 10.)]) {
            if data.push(Point2D::new(x, y)).is_err() {
                return false;
            }
        }
        chart.draw(&data, chart.config(), viewport(), frame).is_ok()
    }
}
