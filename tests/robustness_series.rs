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
