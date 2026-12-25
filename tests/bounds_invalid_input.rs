//! `DataBounds` with input it cannot represent: NaN limits, integer ranges
//! wider than the type, shrinking padding and series without points.
//!
//! Everything here is plain `f32` or integer arithmetic, so it runs for every
//! math backend and without one.

use embedded_charts::data::bounds::{
    calculate_multi_series_bounds, DataBounds, FloatBounds, IntBounds,
};
use embedded_charts::data::point::Point2D;
use embedded_charts::error::DataError;

const NAN: f32 = f32::NAN;

fn literal(min: f32, max: f32) -> FloatBounds {
    DataBounds {
        min_x: min,
        max_x: max,
        min_y: min,
        max_y: max,
    }
}

/// `with_padding` of `min..max`, checked to be the same on both axes.
fn padded(min: f32, max: f32, percent: f32) -> (f32, f32) {
    let b = literal(min, max).with_padding(percent);
    assert_eq!(b.min_x.to_bits(), b.min_y.to_bits());
    assert_eq!(b.max_x.to_bits(), b.max_y.to_bits());
    (b.min_x, b.max_x)
}

#[test]
fn new_rejects_nan_in_any_limit() {
    for i in 0..4 {
        let mut v = [0.0, 1.0, 0.0, 1.0];
        v[i] = NAN;
        assert_eq!(
            DataBounds::new(v[0], v[1], v[2], v[3]),
            Err(DataError::InvalidDataPoint),
            "NaN in limit {i}"
        );
    }
    assert_eq!(
        DataBounds::new(NAN, NAN, NAN, NAN),
        Err(DataError::InvalidDataPoint)
    );
}

#[test]
fn new_still_accepts_infinite_and_integer_limits() {
    assert!(DataBounds::new(f32::NEG_INFINITY, f32::INFINITY, 0.0, 0.0).is_ok());
    assert!(DataBounds::new(i32::MIN, i32::MAX, i32::MIN, i32::MAX).is_ok());
}

#[test]
fn integer_width_works_up_to_the_type_maximum() {
    let b: IntBounds = DataBounds::new(i32::MIN, -1, 0, i32::MAX).unwrap();
    assert_eq!((b.width(), b.height()), (i32::MAX, i32::MAX));
    // The documented way to get the size of a wider range.
    let full: IntBounds = DataBounds::new(i32::MIN, i32::MAX, i32::MIN, i32::MAX).unwrap();
    assert_eq!(full.max_x.abs_diff(full.min_x), u32::MAX);
}

#[test]
fn negative_padding_shrinks_to_the_centre_at_most() {
    assert_eq!(padded(0.0, 10.0, -25.0), (2.5, 7.5));
    assert_eq!(padded(0.0, 10.0, -50.0), (5.0, 5.0));
    assert_eq!(padded(0.0, 10.0, -100.0), (5.0, 5.0));
    assert_eq!(padded(0.0, 10.0, -1e30), (5.0, 5.0));
    assert_eq!(padded(0.0, 10.0, f32::NEG_INFINITY), (5.0, 5.0));
    assert_eq!(padded(-30.0, -10.0, -100.0), (-20.0, -20.0));
    // Subtracting and adding half the size misses the centre by rounding here.
    let (min, max) = (-467.29498, 695.55005);
    let centre = min * 0.5 + max * 0.5;
    for p in [-50.0, -100.0] {
        assert_eq!(padded(min, max, p), (centre, centre), "at {p}%");
    }
}

#[test]
fn padding_never_reverses_bounds() {
    let ends = [
        f32::MIN,
        -1e30,
        -16_777_217.0,
        -10.3,
        -0.1,
        0.0,
        f32::MIN_POSITIVE,
        0.7,
        1.0 + f32::EPSILON,
        33.333_332,
        1e7,
        f32::MAX,
    ];
    let percents = [
        -1e9, -100.0, -50.000004, -50.0, -49.999996, -33.3, -0.1, 0.0, 10.0, 1e9,
    ];
    for &min in &ends {
        for &max in ends.iter().filter(|&&max| max >= min) {
            for &p in &percents {
                let (lo, hi) = padded(min, max, p);
                assert!(lo <= hi, "{min}..{max} at {p}% gave {lo}..{hi}");
            }
        }
    }
}

#[test]
fn padding_a_range_wider_than_f32() {
    assert_eq!(padded(f32::MIN, f32::MAX, 0.0), (f32::MIN, f32::MAX));
    let (lo, hi) = padded(f32::MIN, f32::MAX, -25.0);
    assert_eq!((lo, hi), (f32::MIN / 2.0, f32::MAX / 2.0));
    assert_eq!(padded(f32::MIN, f32::MAX, -100.0), (0.0, 0.0));
}

#[test]
fn nan_padding_changes_nothing() {
    assert_eq!(padded(0.0, 10.0, NAN), (0.0, 10.0));
}

#[test]
fn padding_does_not_make_nan_limits() {
    // Zero size times an infinite padding, and infinite ends.
    assert_eq!(padded(3.0, 3.0, f32::INFINITY), (3.0, 3.0));
    let inf = f32::INFINITY;
    for (min, max) in [(0.0, inf), (-inf, 0.0), (-inf, inf), (inf, inf)] {
        for p in [-100.0, -10.0, 0.0, 10.0] {
            let (lo, hi) = padded(min, max, p);
            assert!(lo <= hi, "{min}..{max} at {p}% gave {lo}..{hi}");
        }
    }
}

fn multi(series: &[&[(f32, f32)]]) -> Result<(f32, f32, f32, f32), DataError> {
    calculate_multi_series_bounds(
        series
            .iter()
            .map(|s| s.iter().map(|&(x, y)| Point2D::new(x, y))),
    )
    .map(|b| (b.min_x, b.max_x, b.min_y, b.max_y))
}

#[test]
fn multi_series_bounds_skip_series_without_points() {
    let a: &[(f32, f32)] = &[(0.0, 1.0), (2.0, 3.0)];
    let b: &[(f32, f32)] = &[(-1.0, 5.0)];
    let nan: &[(f32, f32)] = &[(NAN, 100.0), (100.0, NAN)];
    let want = Ok((-1.0, 2.0, 1.0, 5.0));
    assert_eq!(multi(&[&[], a, b]), want);
    assert_eq!(multi(&[a, &[], b]), want);
    assert_eq!(multi(&[a, b, &[]]), want);
    assert_eq!(multi(&[nan, a, nan, b]), want);
}

#[test]
fn multi_series_bounds_without_any_point_is_an_error() {
    let nan: &[(f32, f32)] = &[(NAN, NAN)];
    assert_eq!(multi(&[]), Err(DataError::InsufficientData));
    assert_eq!(multi(&[&[], &[]]), Err(DataError::InsufficientData));
    assert_eq!(multi(&[&[], nan]), Err(DataError::InsufficientData));
}
