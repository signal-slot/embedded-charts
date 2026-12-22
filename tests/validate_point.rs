//! `validate_point` rejects NaN coordinates and accepts everything else.

use embedded_charts::data::point::{
    validate_point, DataPoint, IntPoint, Point2D, TimestampedPoint,
};
use embedded_charts::error::DataError;

const NON_NAN: [f32; 7] = [
    0.0,
    -0.0,
    1.5,
    f32::MAX,
    f32::MIN,
    f32::INFINITY,
    f32::NEG_INFINITY,
];

const NANS: [(f32, f32); 3] = [(f32::NAN, 1.0), (1.0, f32::NAN), (f32::NAN, f32::NAN)];

#[test]
fn nan_coordinates_are_rejected() {
    for (x, y) in NANS {
        for (x, y) in [(x, y), (-x, -y)] {
            assert_eq!(
                validate_point(&Point2D::new(x, y)),
                Err(DataError::InvalidDataPoint),
                "Point2D({x}, {y})"
            );
            assert_eq!(
                validate_point(&TimestampedPoint::new(x, y)),
                Err(DataError::InvalidDataPoint),
                "TimestampedPoint({x}, {y})"
            );
        }
    }
}

#[test]
fn nan_next_to_infinity_is_rejected() {
    let point = Point2D::new(f32::NAN, f32::INFINITY);
    assert_eq!(validate_point(&point), Err(DataError::InvalidDataPoint));
}

#[test]
fn finite_and_infinite_coordinates_are_accepted() {
    for x in NON_NAN {
        for y in NON_NAN {
            assert_eq!(validate_point(&Point2D::new(x, y)), Ok(()), "({x}, {y})");
            assert_eq!(
                validate_point(&TimestampedPoint::new(x, y)),
                Ok(()),
                "({x}, {y})"
            );
        }
    }
}

#[test]
fn integer_points_are_accepted() {
    for x in [i32::MIN, -1, 0, 1, i32::MAX] {
        for y in [i32::MIN, -1, 0, 1, i32::MAX] {
            assert_eq!(validate_point(&IntPoint::new(x, y)), Ok(()), "({x}, {y})");
        }
    }
}

/// The check works for any coordinate type, not only the built-in `f32` points.
#[test]
fn custom_point_types_are_checked() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Wide(f64, u8);

    impl DataPoint for Wide {
        type X = f64;
        type Y = u8;

        fn x(&self) -> f64 {
            self.0
        }

        fn y(&self) -> u8 {
            self.1
        }

        fn new(x: f64, y: u8) -> Self {
            Self(x, y)
        }
    }

    assert_eq!(validate_point(&Wide(1.0, 2)), Ok(()));
    assert_eq!(
        validate_point(&Wide(f64::NAN, 2)),
        Err(DataError::InvalidDataPoint)
    );
}
