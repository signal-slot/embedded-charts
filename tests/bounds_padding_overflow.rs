//! `DataBounds` padding of huge ranges, and NaN in `merge` and
//! `expand_to_include`.
//!
//! Everything here is plain `f32` arithmetic, so it runs for every math backend
//! and without one.

use embedded_charts::data::bounds::{DataBounds, FloatBounds};
use embedded_charts::data::point::Point2D;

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

fn close(got: (f32, f32), want: (f32, f32)) {
    let tol = (want.1 - want.0).abs() * 1e-5;
    assert!(
        (got.0 - want.0).abs() <= tol && (got.1 - want.1).abs() <= tol,
        "{got:?} != {want:?}"
    );
}

#[test]
fn padding_a_huge_range_does_not_overflow() {
    close(padded(0.0, 1e37, 50.0), (-5e36, 1.5e37));
    close(padded(0.0, 1e37, 40.0), (-4e36, 1.4e37));
    close(padded(0.0, 1e37, -40.0), (4e36, 6e36));
    close(padded(-1e37, 0.0, 50.0), (-1.5e37, 5e36));
}

#[test]
fn padding_an_ordinary_range_is_bit_identical() {
    // Multiplying before dividing, as before: `width * (percent / 100.0)`
    // rounds differently for these.
    for (min, max, percent) in [
        (0.0f32, 10.0f32, 7.0f32),
        (-3.3, 17.9, 33.3),
        (0.1, 0.7, -12.5),
        (1.0, 1234.567, 0.1),
    ] {
        let padding = (max - min) * percent / 100.0;
        let (lo, hi) = padded(min, max, percent);
        assert_eq!(lo.to_bits(), (min - padding).to_bits());
        assert_eq!(hi.to_bits(), (max + padding).to_bits());
    }
}

#[test]
fn merge_takes_the_limit_that_is_not_nan_in_either_order() {
    let one = [1.0f32, 2.0, 3.0, 4.0];
    let build = |v: [f32; 4]| DataBounds {
        min_x: v[0],
        max_x: v[1],
        min_y: v[2],
        max_y: v[3],
    };
    // Every choice of NaN limits on one side.
    for mask in 0..16 {
        let mut v = [-10.0, 10.0, -10.0, 10.0];
        let mut want = [-10.0, 10.0, -10.0, 10.0];
        for i in 0..4 {
            if mask & (1 << i) != 0 {
                v[i] = NAN;
                want[i] = one[i];
            }
        }
        assert_eq!(build(v).merge(&build(one)), build(want), "mask {mask}");
        assert_eq!(build(one).merge(&build(v)), build(want), "mask {mask}");
    }
    // A limit that is NaN on both sides stays NaN.
    let both = build([NAN; 4]).merge(&build([NAN; 4]));
    assert!(both.min_x.is_nan() && both.max_x.is_nan());
    assert!(both.min_y.is_nan() && both.max_y.is_nan());
}

#[test]
fn expand_to_include_skips_a_point_with_a_nan_coordinate() {
    let start = literal(0.0, 1.0);
    for point in [
        Point2D::new(NAN, 9.0),
        Point2D::new(9.0, NAN),
        Point2D::new(NAN, -9.0),
        Point2D::new(-9.0, NAN),
        Point2D::new(NAN, NAN),
    ] {
        let mut b = start;
        b.expand_to_include(&point);
        assert_eq!(b, start, "{point:?}");
    }
    // An infinite coordinate is not NaN and still counts.
    let mut b = start;
    b.expand_to_include(&Point2D::new(f32::INFINITY, 9.0));
    assert_eq!((b.max_x, b.max_y), (f32::INFINITY, 9.0));
}
