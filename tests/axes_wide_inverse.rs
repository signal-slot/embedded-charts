//! Reading a pixel back on an axis whose limits are more than `f32::MAX` apart.

use embedded_charts::axes::{Axis, AxisOrientation, AxisPosition, LinearAxis};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

#[test]
fn a_very_wide_axis_reads_back_the_value_of_each_pixel() {
    // The width of the range is not finite: every pixel gave NaN or infinity
    let area = Rectangle::new(Point::zero(), Size::new(101, 101));
    let axis = |orientation, position| {
        LinearAxis::<f32, Rgb565>::new(-2.0e38, 2.0e38, orientation, position)
    };
    let x = axis(AxisOrientation::Horizontal, AxisPosition::Bottom);
    let y = axis(AxisOrientation::Vertical, AxisPosition::Left);
    for (pixel, value) in [
        (0, -2.0e38),
        (25, -1.0e38),
        (50, 0.0),
        (75, 1.0e38),
        (100, 2.0e38),
    ] {
        for back in [
            x.inverse_transform(pixel, area),
            y.inverse_transform(100 - pixel, area),
        ] {
            assert!((back - value).abs() <= 1.0e32, "{pixel}: {back:e}");
        }
    }
    // Every pixel comes back to itself, up to one for the cut-off fraction
    for pixel in 0..=100 {
        let there = x.transform_value(x.inverse_transform(pixel, area), area);
        assert!((there - pixel).abs() <= 1, "{pixel}: {there}");
    }
}
