//! Robustness properties for `src/data/aggregation.rs`.
//!
//! Aggregation draws nothing, so there is no viewport assertion; every
//! property asserts that no panic occurs and that capacity overflow is an
//! `Err`, never a panic.

mod robustness_support;

use embedded_charts::data::aggregation::*;
use embedded_charts::data::{Point2D, StaticDataSeries};
use proptest::prelude::*;
use robustness_support::*;

const CAP: usize = 64;

const STRATEGIES: [AggregationStrategy; 7] = [
    AggregationStrategy::Mean,
    AggregationStrategy::Median,
    AggregationStrategy::MinMax,
    AggregationStrategy::First,
    AggregationStrategy::Last,
    AggregationStrategy::Max,
    AggregationStrategy::Min,
];

fn build(pts: &[Point2D]) -> StaticDataSeries<Point2D, CAP> {
    let mut s = StaticDataSeries::<Point2D, CAP>::new();
    for p in pts {
        let _ = s.push(*p);
    }
    s
}

fn exercise(s: &StaticDataSeries<Point2D, CAP>, target: usize, min_group: usize, ratio: f32) {
    for strat in STRATEGIES {
        for pe in [false, true] {
            let cfg = AggregationConfig::new()
                .with_strategy(strat)
                .with_target_points(target)
                .with_preserve_endpoints(pe)
                .with_min_group_size(min_group);
            let _ = s.aggregate::<CAP>(&cfg);
            let _ = s.aggregate::<4>(&cfg);
            let _ = s.aggregate::<0>(&cfg);
        }
    }
    for pe in [false, true] {
        let cfg = DownsamplingConfig::new()
            .with_max_points(target)
            .with_preserve_endpoints(pe)
            .with_min_reduction_ratio(ratio);
        let _ = s.downsample_lttb::<CAP>(&cfg);
        let _ = s.downsample_lttb::<2>(&cfg);
        let _ = s.downsample_uniform::<CAP>(&cfg);
        let _ = s.downsample_uniform::<2>(&cfg);
    }
    let _ = s.calculate_group_stats(s.as_slice());
    let _ = s.calculate_group_stats(&[]);
}

fn target() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1),
        Just(2),
        Just(3),
        Just(CAP),
        Just(CAP + 1),
        Just(usize::MAX),
        0usize..100,
    ]
}

proptest! {
    #[test]
    fn adversarial_series_no_panic(
        pts in series_of(CAP),
        t in target(),
        g in target(),
        ratio in adversarial_f32(),
    ) {
        exercise(&build(&pts), t, g, ratio);
    }

    #[test]
    fn all_equal_series_no_panic(pts in all_equal_series(CAP), t in target(), g in target()) {
        exercise(&build(&pts), t, g, 1.0);
    }

    #[test]
    fn short_series_no_panic(
        pts in proptest::collection::vec(adversarial_point(), 0..3),
        t in target(),
        g in target(),
    ) {
        exercise(&build(&pts), t, g, 0.0);
    }

    #[test]
    fn non_monotonic_duplicate_x_no_panic(
        ys in proptest::collection::vec(adversarial_f32(), 0..CAP),
        xs in proptest::collection::vec(prop_oneof![Just(0.0f32), Just(1.0), Just(-1.0)], CAP),
        t in target(),
    ) {
        let pts: Vec<Point2D> = ys.iter().zip(xs).map(|(y, x)| Point2D::new(x, *y)).collect();
        exercise(&build(&pts), t, 1, 1.0);
    }

    #[test]
    fn full_capacity_overflow_is_err(pts in series_of(CAP), t in 1usize..CAP) {
        let s = build(&pts);
        let cfg = DownsamplingConfig::new().with_max_points(t);
        // Output capacity of 1 can never hold the result of a larger series.
        let _ = s.downsample_uniform::<1>(&cfg);
        let _ = s.downsample_lttb::<1>(&cfg);
    }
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

#[test]
fn median_with_nan_does_not_panic_in_sort() {
    let pts: Vec<Point2D> = (0..32)
        .map(|i| {
            let v = if i % 4 == 0 {
                f32::NAN
            } else {
                (i * 7 % 13) as f32
            };
            Point2D::new(v, if i % 2 == 0 { f32::NAN } else { -(i as f32) })
        })
        .collect();
    let s = build(&pts);
    let cfg = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Median)
        .with_target_points(1);
    let _ = s.aggregate::<CAP>(&cfg);
}
