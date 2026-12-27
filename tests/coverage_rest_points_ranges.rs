//! Point constructors and conversions, the time series and percentage range
//! presets, and the percentage axis.

use embedded_charts::axes::presets::percentage_axis;
use embedded_charts::axes::range::{calculate_nice_range, presets};
use embedded_charts::axes::{traits::Axis, AxisOrientation, AxisPosition};
use embedded_charts::data::point::{IntPoint, TimestampedPoint};
use embedded_charts::data::DataPoint;

/// Called through function pointers, so that the `const fn`s run.
#[test]
fn int_points() {
    let new: fn(i32, i32) -> IntPoint = IntPoint::new;
    let from: fn((i32, i32)) -> IntPoint = IntPoint::from;
    for (x, y) in [(0, 0), (3, -7), (i32::MIN, i32::MAX)] {
        for point in [new(x, y), from((x, y))] {
            assert_eq!((point.x, point.y), (x, y));
            assert_eq!((point.x(), point.y()), (x, y));
            assert_eq!(<(i32, i32)>::from(point), (x, y));
        }
    }
}

#[test]
fn timestamped_points() {
    let new: fn(f32, f32) -> TimestampedPoint = TimestampedPoint::new;
    let from: fn((f32, f32)) -> TimestampedPoint = TimestampedPoint::from;
    for (timestamp, value) in [(0.0, 0.0), (12.5, -3.25), (f32::MIN, f32::MAX)] {
        for point in [new(timestamp, value), from((timestamp, value))] {
            assert_eq!((point.timestamp, point.value), (timestamp, value));
            // The timestamp is the x coordinate.
            assert_eq!((point.x(), point.y()), (timestamp, value));
        }
    }
}

/// "Time rarely starts from 0": a time span far from zero is not stretched
/// back to it, and the range still holds the data. A span that begins at zero
/// keeps zero.
#[test]
fn time_series_range() {
    let config = presets::time_series();
    for (first, last) in [(1000.0, 1060.0), (50.0, 90.0)] {
        let (min, max) = calculate_nice_range(first, last, config);
        assert!(min > 0.0 && min <= first, "{first}..{last}: from {min}");
        assert!(max >= last, "{first}..{last}: to {max}");
    }
    assert_eq!(calculate_nice_range(0.0, 60.0, config).0, 0.0);
}

/// "Always start from 0 for percentages", and 100 is the top of the scale.
#[test]
fn percentage_range() {
    let config = presets::percentage();
    for (low, high) in [(0.0, 100.0), (80.0, 95.0), (99.0, 100.0)] {
        assert_eq!(
            calculate_nice_range(low, high, config),
            (0.0, 100.0),
            "{low}..{high}"
        );
    }
}

/// "Create a percentage Y-axis (0-100)".
#[test]
fn a_percentage_axis_is_a_y_axis_from_0_to_100() {
    let axis = percentage_axis().build().unwrap();
    assert_eq!((axis.min(), axis.max()), (0.0, 100.0));
    assert_eq!(axis.orientation(), AxisOrientation::Vertical);
    assert_eq!(axis.position(), AxisPosition::Left);
}
