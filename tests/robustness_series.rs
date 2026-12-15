//! Robustness properties for data series, bounds and points.
//!
//! No pixel is drawn by this module, so there is no viewport assertion.
#![cfg(feature = "line")]

mod robustness_support;

use embedded_charts::data::bounds::{
    calculate_bounds, calculate_multi_series_bounds, DataBounds, FloatBounds, IntBounds,
};
use embedded_charts::data::point::{DataPoint, IntPoint, Point2D, TimestampedPoint};
use embedded_charts::data::series::{DataSeries, MultiSeries, StaticDataSeries};
use proptest::prelude::*;
use robustness_support::*;

type Series8 = StaticDataSeries<Point2D, 8>;

fn int_extreme() -> impl Strategy<Value = i32> {
    prop_oneof![
        Just(i32::MIN),
        Just(i32::MAX),
        Just(0),
        -1000i32..1000,
        any::<i32>()
    ]
}

fn int_points(len: usize) -> impl Strategy<Value = Vec<IntPoint>> {
    proptest::collection::vec(
        (int_extreme(), int_extreme()).prop_map(|(x, y)| IntPoint::new(x, y)),
        0..=len,
    )
}

proptest! {
    #[test]
    fn push_past_capacity_is_err(pts in series_of(0..24)) {
        let mut s = Series8::new();
        for (i, p) in pts.iter().enumerate() {
            let r = s.push(*p);
            prop_assert_eq!(r.is_ok(), i < 8);
        }
        prop_assert!(s.len() <= 8);
        let _ = s.bounds();
        let _ = s.is_full();
        let _ = s.remaining_capacity();
    }

    #[test]
    fn extend_and_from_tuples(pts in series_of(0..24)) {
        let mut s = Series8::new();
        let r = s.extend(pts.iter().copied());
        prop_assert_eq!(r.is_ok(), pts.len() <= 8);
        let tuples: Vec<(f32, f32)> = pts.iter().map(|p| (p.x, p.y)).collect();
        let r2 = Series8::from_tuples(&tuples);
        prop_assert_eq!(r2.is_ok(), pts.len() <= 8);
    }

    #[test]
    fn bounds_of_adversarial_series(pts in series_of(0..9)) {
        let mut s = Series8::new();
        s.extend(pts.iter().copied()).unwrap();
        match s.bounds() {
            Ok(b) => {
                // NaN is skipped, so the result is ordered
                prop_assert!(b.min_x <= b.max_x);
                prop_assert!(b.min_y <= b.max_y);
                let _ = b.with_padding(10.0);
                let _ = b.nice_bounds();
                let _ = b.merge(&b);
            }
            Err(_) => {}
        }
    }

    #[test]
    fn bounds_all_equal(pts in all_equal_series(0..9)) {
        let mut s = Series8::new();
        s.extend(pts.iter().copied()).unwrap();
        let _ = s.bounds().map(|b| (b.with_padding(5.0), b.nice_bounds()));
    }

    #[test]
    fn multi_series(all in proptest::collection::vec(series_of(0..5), 0..6)) {
        let mut m = MultiSeries::<Point2D, 4, 4>::new();
        for (i, pts) in all.iter().enumerate() {
            let mut s = StaticDataSeries::<Point2D, 4>::new();
            s.extend(pts.iter().copied()).unwrap();
            prop_assert_eq!(m.add_series(s).is_ok(), i < 4);
        }
        let _ = m.combined_bounds();
        let _ = calculate_multi_series_bounds(all.iter().map(|v| v.iter().copied()));
        let _ = calculate_bounds(all.iter().flatten().copied());
    }

    #[test]
    fn bounds_ops(a in adversarial_f32(), b in adversarial_f32(), c in adversarial_f32(),
                  d in adversarial_f32(), pad in adversarial_f32(), p in adversarial_point()) {
        if let Ok(bd) = FloatBounds::new(a, b, c, d) {
            let _ = bd.with_padding(pad);
            let _ = bd.nice_bounds();
            let _ = bd.contains(&p);
            let mut e = bd;
            e.expand_to_include(&p);
            let _ = e.merge(&bd);
            let _ = (bd.width(), bd.height());
        }
    }

    #[test]
    fn int_series_and_sorting(pts in int_points(32)) {
        let mut s = StaticDataSeries::<IntPoint, 32>::new();
        s.extend(pts.iter().copied()).unwrap();
        s.sort_by_x();
        for w in s.as_slice().windows(2) { prop_assert!(w[0].x <= w[1].x); }
        s.sort_by_y();
        for w in s.as_slice().windows(2) { prop_assert!(w[0].y <= w[1].y); }
        let _ = s.bounds();
    }

    #[test]
    fn int_bounds_extremes(a in int_extreme(), b in int_extreme(), c in int_extreme(), d in int_extreme()) {
        if let Ok(bd) = IntBounds::new(a, b, c, d) {
            let _ = bd.merge(&bd);
            let _ = bd.contains(&IntPoint::new(a, c));
        }
    }

    #[test]
    fn point_helpers(a in adversarial_point(), b in adversarial_point(), t in adversarial_f32()) {
        let _ = a.distance_to(&b);
        let ta = TimestampedPoint::new(a.x, a.y);
        let _ = (ta.x(), ta.y());
        let _ = embedded_charts::data::point::validate_point(&a);
        let _ = t;
    }

    #[test]
    fn int_point_conversion(x in int_extreme(), y in int_extreme()) {
        let p = IntPoint::new(x, y).to_f32();
        let _ = p.distance_to(&Point2D::new(0.0, 0.0));
    }
}

#[test]
fn empty_and_single_point() {
    let s = Series8::new();
    assert!(s.bounds().is_err());
    let one = Series8::from_tuples(&[(1.0, 1.0)]).unwrap();
    let b = one.bounds().unwrap();
    assert_eq!(b.min_x, b.max_x);
    let _ = b.with_padding(10.0);
    let _ = b.nice_bounds();
    let m = MultiSeries::<Point2D, 2, 2>::new();
    assert!(m.combined_bounds().is_err());
    let _: DataBounds<f32, f32> = b;
}

/// A NaN point must not poison the bounds.
#[test]
fn nan_does_not_poison_bounds() {
    let s = Series8::from_tuples(&[(f32::NAN, f32::NAN), (1.0, 2.0), (3.0, 4.0)]).unwrap();
    let b = s.bounds().unwrap();
    assert_eq!((b.min_x, b.max_x, b.min_y, b.max_y), (1.0, 3.0, 2.0, 4.0));
    let s = Series8::from_tuples(&[(f32::NAN, f32::NAN)]).unwrap();
    assert!(s.bounds().is_err());
}

#[cfg(feature = "animations")]
mod window {
    use super::*;
    use embedded_charts::data::series::SlidingWindowSeries;

    proptest! {
        #[test]
        fn sliding_window(pts in series_of(0..20)) {
            let mut w = SlidingWindowSeries::<Point2D, 4>::new();
            for p in &pts { w.push(*p); }
            prop_assert!(w.current_len() <= 4);
            let _ = w.iter().count();
            let _ = w.get(100);
        }
    }

    /// Zero-capacity window: `push` used to index an empty buffer.
    #[test]
    fn zero_capacity_window_push() {
        let mut w = SlidingWindowSeries::<Point2D, 0>::new();
        w.push(Point2D::new(1.0, 1.0));
        assert_eq!(w.current_len(), 0);
        assert_eq!(w.iter().count(), 0);
        assert!(w.get(0).is_none());
    }
}
