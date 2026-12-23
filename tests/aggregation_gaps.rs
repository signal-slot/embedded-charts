//! Assertions for changes to `src/data/aggregation.rs` that no other test
//! noticed (mutation survey).

use embedded_charts::data::{
    AggregationConfig, DataAggregation, DataPoint, DataSeries, DownsamplingConfig, Point2D,
    StaticDataSeries,
};

type Series = StaticDataSeries<Point2D, 16>;

fn series(points: &[(f32, f32)]) -> Series {
    let mut s = Series::new();
    for &(x, y) in points {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

fn lttb(points: &[(f32, f32)], max_points: usize) -> Series {
    let config = DownsamplingConfig::new().with_max_points(max_points);
    series(points).downsample_lttb(&config).unwrap()
}

/// The point between the two endpoints of a series downsampled to three points.
fn lttb_middle(points: &[(f32, f32)]) -> (f32, f32) {
    let out = lttb(points, 3);
    assert_eq!(out.len(), 3);
    let p = out.as_slice()[1];
    (p.x(), p.y())
}

#[test]
fn group_stats_find_a_smaller_x_after_the_first_point() {
    let s = series(&[(5.0, 0.0), (1.0, 0.0), (3.0, 0.0)]);
    let stats = s.calculate_group_stats(s.as_slice()).unwrap();
    assert_eq!(stats.min_x, 1.0);
}

#[test]
fn a_single_nan_x_point_is_not_duplicated_by_aggregation() {
    let s = series(&[(f32::NAN, 1.0)]);
    let config = AggregationConfig::new().with_target_points(0);
    let out: Series = s.aggregate(&config).unwrap();
    assert_eq!(out.len(), 1);
}

#[test]
fn lttb_downsamples_at_exactly_the_minimum_reduction_ratio() {
    // 6 / 4 == 1.5, the default `min_reduction_ratio`.
    let points = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0].map(|x| (x, 0.0));
    assert_eq!(lttb(&points, 4).len(), 4);
}

#[test]
fn lttb_last_bucket_stops_before_the_last_point() {
    // 6 points to 5: the accumulated bucket end rounds to just above 5.
    let config = DownsamplingConfig::new()
        .with_max_points(5)
        .with_min_reduction_ratio(1.0);
    let s = series(&[
        (0.0, 0.0),
        (1.0, 0.0),
        (2.0, 0.0),
        (3.0, 0.0),
        (4.0, 0.0),
        (5.0, 100.0),
    ]);
    let out: Series = s.downsample_lttb(&config).unwrap();
    assert_eq!(out.len(), 5);
    let x = out.as_slice();
    assert!(x.windows(2).all(|w| w[0].x() < w[1].x()), "{x:?}");
}

#[test]
fn lttb_picks_the_peak_when_every_area_is_below_one() {
    let points = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.1), (3.0, 0.0), (4.0, 0.0)];
    assert_eq!(lttb_middle(&points), (2.0, 0.1));
}

#[test]
fn lttb_picks_the_peak_of_tiny_values() {
    let points = [(0.0, 0.0), (1.0, 0.0), (2.0, 1e-12), (3.0, 0.0), (4.0, 0.0)];
    assert_eq!(lttb_middle(&points), (2.0, 1e-12));
}

#[test]
fn lttb_picks_the_larger_of_two_huge_values() {
    let points = [(0.0, 0.0), (1.0, 5e37), (2.0, 8e37), (3.0, 0.0), (4.0, 0.0)];
    assert_eq!(lttb_middle(&points), (2.0, 8e37));
}
