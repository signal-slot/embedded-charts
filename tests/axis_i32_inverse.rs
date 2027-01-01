//! `inverse_transform` of an `i32` axis gives the nearest whole number over the
//! whole range of the type, checked against `i128` arithmetic. On a plot one
//! pixel wide or high, `i32` and `f32` axes give the lower limit.

use embedded_charts::axes::{Axis, AxisOrientation, AxisPosition, LinearAxis};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

fn axes<T>(min: T, max: T) -> [LinearAxis<T, Rgb565>; 2]
where
    T: Copy + embedded_charts::axes::traits::AxisValue,
{
    [
        LinearAxis::new(min, max, AxisOrientation::Horizontal, AxisPosition::Bottom),
        LinearAxis::new(min, max, AxisOrientation::Vertical, AxisPosition::Left),
    ]
}

/// The value `steps` pixels after `min`, halves up.
fn exact(min: i32, max: i32, steps: i64, size: u32) -> i32 {
    let last = i128::from(size) - 1;
    let distance = i128::from(steps) * (i128::from(max) - i128::from(min));
    let value = i128::from(min) + (2 * distance + last).div_euclid(2 * last);
    value.clamp(i32::MIN.into(), i32::MAX.into()) as i32
}

#[test]
fn every_pixel_gives_the_nearest_whole_number() {
    for (min, max) in [
        // The first pixel gave 16777216
        (16_777_217, 16_777_227),
        (1_700_000_000, 1_700_000_060),
        (1_700_000_000, 1_700_086_400),
        (-1_700_003_600, -1_700_000_000),
        (i32::MIN, i32::MIN + 1),
        (i32::MAX - 7, i32::MAX),
        (i32::MIN, i32::MAX),
        (0, 100),
        (-7, 3),
    ] {
        for size in [2, 11, 61, 320] {
            let area = Rectangle::new(Point::new(10, -20), Size::new(size, size));
            let last = size as i32 - 1;
            let [x, y] = axes(min, max);
            // Also some pixels beside the plot
            for step in -5..=last + 5 {
                let want = exact(min, max, step.into(), size);
                assert_eq!(x.inverse_transform(10 + step, area), want, "{min}..{max}");
                assert_eq!(
                    y.inverse_transform(last - 20 - step, area),
                    want,
                    "{min}..{max}"
                );
            }
        }
    }
}

#[test]
fn far_coordinates_are_cut() {
    let ends = [i32::MIN, i32::MAX];
    for size in [2, 1000, u32::MAX] {
        for (origin, coordinate) in [(ends[0], ends[1]), (ends[1], ends[0])] {
            let area = Rectangle::new(Point::new(origin, origin), Size::new(size, size));
            let [x, y] = axes(i32::MIN, i32::MAX);
            let steps = i64::from(coordinate) - i64::from(origin);
            let want = exact(i32::MIN, i32::MAX, steps, size);
            assert_eq!(x.inverse_transform(coordinate, area), want);
            let want = exact(i32::MIN, i32::MAX, i64::from(size) - 1 - steps, size);
            assert_eq!(y.inverse_transform(coordinate, area), want);
        }
    }
}

#[test]
fn a_plot_of_one_pixel_gives_the_lower_limit() {
    let area = Rectangle::new(Point::new(10, 20), Size::new(1, 1));
    // The pixel of the plot and pixels beside it
    for coordinate in [0, 10, 20, 30] {
        // Was 0, which is not on the axis
        for axis in axes(100i32, 200) {
            assert_eq!(axis.inverse_transform(coordinate, area), 100);
        }
        // Was NaN or an infinity
        for axis in axes(100.0f32, 200.0) {
            assert_eq!(axis.inverse_transform(coordinate, area), 100.0);
        }
    }
}
