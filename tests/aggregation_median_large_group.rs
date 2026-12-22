//! `AggregationStrategy::Median` must take the median over the whole group,
//! whatever its size (it once kept only the first 32 points of a group).
//!
//! Each case builds a series, aggregates it into groups without endpoint
//! preservation and compares every output point with a median computed here by
//! sorting a plain array copy of the group. Values are exact in f32.

use embedded_charts::data::{
    aggregation::{AggregationConfig, AggregationStrategy, DataAggregation},
    DataPoint, DataSeries, Point2D, StaticDataSeries,
};

type Series = StaticDataSeries<Point2D, 256>;

fn reference(vals: &[f32]) -> f32 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    if v.len() & 1 == 0 {
        (v[v.len() / 2 - 1] + v[v.len() / 2]) / 2.0
    } else {
        v[v.len() / 2]
    }
}

/// `n` points, aggregated into `groups` groups; `f` gives (x, y) of point i.
fn check(n: usize, groups: usize, f: impl Fn(usize) -> (f32, f32)) {
    let mut s = Series::new();
    let pts: Vec<(f32, f32)> = (0..n).map(&f).collect();
    for &(x, y) in &pts {
        s.push(Point2D::new(x, y)).unwrap();
    }
    let cfg = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Median)
        .with_target_points(groups)
        .with_preserve_endpoints(false)
        .with_min_group_size(1);
    let out = s.aggregate::<256>(&cfg).unwrap();
    assert_eq!(out.len(), groups);
    let size = n / groups;
    for (g, p) in out.iter().enumerate() {
        let lo = g * size;
        let hi = if g + 1 == groups { n } else { lo + size };
        let xs: Vec<f32> = pts[lo..hi].iter().map(|p| p.0).collect();
        let ys: Vec<f32> = pts[lo..hi].iter().map(|p| p.1).collect();
        assert_eq!(p.x(), reference(&xs), "x of group {g} ({} points)", hi - lo);
        assert_eq!(p.y(), reference(&ys), "y of group {g} ({} points)", hi - lo);
    }
}

#[test]
fn even_groups_of_fifty() {
    // reversed x, scrambled y
    check(100, 2, |i| {
        ((1000 - i) as f32, ((i * 37) % 101) as f32 * 0.5)
    });
}

#[test]
fn odd_group_of_33() {
    check(33, 1, |i| ((i * 7 % 33) as f32, (33 - i) as f32 * 0.25));
}

#[test]
fn even_group_of_34() {
    check(34, 1, |i| ((i * 5 % 34) as f32, -((i * 13 % 34) as f32)));
}

#[test]
fn one_large_group_of_256_with_duplicates() {
    check(256, 1, |i| ((i % 10) as f32, ((255 - i) / 3) as f32));
}

#[test]
fn groups_of_large_odd_size() {
    // 3 groups of 85 (odd), values descending
    check(255, 3, |i| ((300 - i) as f32, (i * 11 % 256) as f32));
}

#[test]
fn median_late_points_matter() {
    // first 32 points of the group are 0, the rest are 10: the median is 10
    check(100, 1, |i| (i as f32, if i < 32 { 0.0 } else { 10.0 }));
}
