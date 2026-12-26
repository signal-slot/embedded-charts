//! A stacked line chart of two layers with nothing set.
#![no_std]
#![no_main]

use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::{BinaryColor, Rgb565};

#[cortex_m_rt::entry]
fn main() -> ! {
    chart_size::show("stacked_lines", |frame| {
        // The chart first and then the data, as in the line image.
        let Ok(chart) = AnimatedStackedLineChart::<BinaryColor>::builder().build() else {
            return false;
        };
        let mut data = StackedData::<Point2D, 256>::new();
        for layer in black_box([[3., 9., 4.], [5., 2., 7.]]) {
            let mut series = StaticDataSeries::new();
            for (x, y) in [0., 1., 2.].into_iter().zip(layer) {
                if series.push(Point2D::new(x, y)).is_err() {
                    return false;
                }
            }
            if data.add_layer(series, "", Rgb565::new(31, 63, 31)).is_err() {
                return false;
            }
        }
        let config = ChartConfig::default();
        chart
            .draw(&data, &config, chart_size::viewport(), frame)
            .is_ok()
    });
    chart_size::done()
}
