//! Gaps a mutation check found in the tests of the smaller box plot code. Box
//! plots use no maths backend, so these hold for all of them.

#![cfg(feature = "box-plot")]

use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats, Margins};
use embedded_charts::error::ChartError;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics::{mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*};

/// `from_samples` checks for an empty slice itself.
#[test]
fn no_samples_are_insufficient_data() {
    assert_eq!(
        BoxPlotStats::from_samples(&mut []),
        Err(ChartError::InsufficientData)
    );
}

/// A cap one pixel wide is drawn. With ordered statistics the whisker or the
/// box paints the same pixel, so the public fields are set out of order here:
/// with the maximum below the minimum, only the cap reaches its row.
#[test]
fn a_cap_one_pixel_wide_is_drawn() {
    let mut stats = BoxPlotStats::new(0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
    (stats.min, stats.q1, stats.median, stats.q3, stats.max) = (4.0, 8.0, 9.0, 10.0, 2.0);
    let mut data = BoxPlotData::<1>::new();
    data.push(stats).unwrap();
    let chart: BoxPlotChart<Rgb565> = BoxPlotChart::builder()
        .whisker_color(Rgb565::GREEN)
        .cap_width(1)
        .margins(Margins::all(0))
        .value_range(0.0, 10.0)
        .build()
        .unwrap();

    // 51 rows, 5 per unit: the maximum of 2 is on row 40.
    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    let viewport = Rectangle::new(Point::zero(), Size::new(11, 51));
    chart.draw(&data, viewport, &mut display).unwrap();

    assert_eq!(display.get_pixel(Point::new(5, 40)), Some(Rgb565::GREEN));
    assert_eq!(display.get_pixel(Point::new(4, 40)), None);
    assert_eq!(display.get_pixel(Point::new(6, 40)), None);
}
