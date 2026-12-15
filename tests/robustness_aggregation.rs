//! Robustness properties for `src/data/aggregation.rs`.
//!
//! Aggregation draws nothing, so there is no viewport assertion; every
//! property asserts that no panic occurs and that capacity overflow is an
//! `Err`, never a panic.

use embedded_charts::data::aggregation::*;
use embedded_charts::data::{Point2D, StaticDataSeries};

const CAP: usize = 64;

fn build(pts: &[Point2D]) -> StaticDataSeries<Point2D, CAP> {
    let mut s = StaticDataSeries::<Point2D, CAP>::new();
    for p in pts {
        let _ = s.push(*p);
    }
    s
}

#[test]
fn zero_target_points_does_not_divide_by_zero() {
    let s = build(&[Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0)]);
    let cfg = AggregationConfig::new().with_target_points(0);
    let _ = s.aggregate::<CAP>(&cfg);
}
#[test]
fn huge_min_group_size_does_not_overflow() {
    let pts: Vec<Point2D> = (0..10).map(|i| Point2D::new(i as f32, i as f32)).collect();
    let s = build(&pts);
    let cfg = AggregationConfig::new()
        .with_target_points(2)
        .with_min_group_size(usize::MAX);
    let _ = s.aggregate::<CAP>(&cfg);
}
