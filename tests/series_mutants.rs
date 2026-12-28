//! Assertions for wrong results that no other test notices, found by mutation
//! testing of `data/point.rs` and `data/bounds.rs`.
//!
//! The expected values follow from the documentation or from exact arithmetic.
//! No test uses a math backend's square root or trigonometry, so every test
//! holds for every backend and without one.

use embedded_charts::data::bounds::{DataBounds, FloatBounds};
use embedded_charts::data::point::{DataPoint, IntPoint, Point2D, TimestampedPoint};

/// The first number of a tuple is `x`, also for the types that no chart uses.
#[test]
fn tuples_convert_into_points_in_order() {
    assert_eq!(IntPoint::from((-7, 9)), IntPoint { x: -7, y: 9 });
    assert_eq!(
        TimestampedPoint::from((3.0, -4.0)),
        TimestampedPoint {
            timestamp: 3.0,
            value: -4.0
        }
    );
}

/// `DataPoint::new(x, y)`, as generic code calls it, stores `x` as `x`.
#[test]
fn generic_constructor_keeps_x_and_y_apart() {
    fn coordinates<P: DataPoint>(x: P::X, y: P::Y) -> (P::X, P::Y) {
        let point = P::new(x, y);
        (point.x(), point.y())
    }

    assert_eq!(coordinates::<IntPoint>(-7, 9), (-7, 9));
    assert_eq!(coordinates::<TimestampedPoint>(3.0, -4.0), (3.0, -4.0));
}

/// Both numbers are small enough for `f32` to hold them exactly.
#[test]
fn int_point_converts_to_the_same_float_point() {
    assert_eq!(
        IntPoint::new(-7, 16_777_216).to_f32(),
        Point2D::new(-7.0, 16_777_216.0)
    );
}

/// Between two equal ends every `t` gives that number, also outside 0 to 1:
/// the difference is 0, and `a + 0 * t` is `a`. For 2^127 and `t` = 3,
/// `a * (1 - t) + a * t` would overflow on the way.
#[cfg(feature = "animations")]
#[test]
fn equal_huge_ends_extrapolate_to_that_number() {
    use embedded_charts::data::point::Interpolatable;

    let huge = 2.0_f32.powi(127);
    let point = TimestampedPoint::new(huge, -huge);
    for t in [-3.0, 3.0] {
        assert_eq!(point.interpolate(&point, t), point, "t = {t}");
    }
}

/// `nice_bounds` of `min..max`, checked to be the same on both axes.
fn nice(min: f32, max: f32) -> (f32, f32) {
    let bounds: FloatBounds = DataBounds {
        min_x: min,
        max_x: max,
        min_y: min,
        max_y: max,
    };
    let nice = bounds.nice_bounds();
    assert_eq!((nice.min_x, nice.max_x), (nice.min_y, nice.max_y));
    (nice.min_x, nice.max_x)
}

/// The step is 1. An end 9e-5 below 0 is hundreds of times further away than
/// any `f32` rounding error in this range (5 has neighbours 5e-7 away), so it
/// is not "on the step" and moves down to -1.
#[test]
fn an_end_clearly_off_a_step_is_rounded_outwards() {
    assert_eq!(nice(-9e-5, 5.0), (-1.0, 5.0));
}

/// The step is 1. The next `f32` after 20005 is 1/512 away: the smallest
/// possible error, and less than 1/100 of a step. The end is on the step and
/// stays, instead of moving to 20006.
#[test]
fn one_ulp_off_a_step_far_from_zero_stays() {
    let max = f32::from_bits(20_005.0_f32.to_bits() + 1);
    assert_eq!(max - 20_005.0, 1.0 / 512.0);
    assert_eq!(nice(20_000.0, max), (20_000.0, max));
}
