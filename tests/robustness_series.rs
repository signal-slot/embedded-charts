//! Robustness properties for data series, bounds and points.
#![cfg(feature = "line")]

mod robustness_support;

#[cfg(feature = "animations")]
#[test]
fn zero_capacity_window_push() {
    use embedded_charts::data::point::Point2D;
    use embedded_charts::data::series::{DataSeries, SlidingWindowSeries};
    let mut w = SlidingWindowSeries::<Point2D, 0>::new();
    w.push(Point2D::new(1.0, 1.0));
    assert_eq!(w.current_len(), 0);
    assert_eq!(w.iter().count(), 0);
    assert!(w.get(0).is_none());
}

#[test]
fn nan_does_not_poison_bounds() {
    use embedded_charts::data::point::Point2D;
    use embedded_charts::data::series::StaticDataSeries;
    let s = StaticDataSeries::<Point2D, 8>::from_tuples(&[
        (f32::NAN, f32::NAN),
        (1.0, 2.0),
        (3.0, 4.0),
    ])
    .unwrap();
    let b = s.bounds().unwrap();
    assert_eq!((b.min_x, b.max_x, b.min_y, b.max_y), (1.0, 3.0, 2.0, 4.0));
    let s = StaticDataSeries::<Point2D, 8>::from_tuples(&[(f32::NAN, f32::NAN)]).unwrap();
    assert!(s.bounds().is_err());
}
