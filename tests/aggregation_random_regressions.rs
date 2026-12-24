//! Faults that comparing aggregation with an exact model on random data found.
//! Both tests hold with every math backend.

use embedded_charts::data::{
    aggregation::{AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig},
    DataPoint, DataSeries, Point2D, StaticDataSeries,
};

type Series = StaticDataSeries<Point2D, 8>;

fn series(points: &[(f32, f32)]) -> Series {
    let mut s = Series::new();
    for &(x, y) in points {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

/// The finite values overflow to the infinity opposite to the one in the data,
/// which made the mean NaN.
#[test]
fn mean_is_infinite_when_the_finite_values_overflow_the_other_way() {
    let config = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Mean)
        .with_target_points(1)
        .with_preserve_endpoints(false);
    for sign in [1.0, -1.0] {
        let huge = -3e38 * sign;
        let infinity = f32::INFINITY * sign;
        // The same group with the values in x and in y, and in either order
        for values in [[huge, huge, infinity], [infinity, huge, huge]] {
            let points: Vec<_> = values.iter().map(|&v| (v, v)).collect();
            let s = series(&points);
            let out: Series = s.aggregate(&config).unwrap();
            let mean = out.get(0).unwrap();
            assert_eq!((mean.x(), mean.y()), (infinity, infinity), "{values:?}");
            let stats = s.calculate_group_stats(s.as_slice()).unwrap();
            assert_eq!(
                (stats.mean_x, stats.mean_y),
                (infinity, infinity),
                "{values:?}"
            );
        }
    }
}

/// Every triangle area rounds to 0, which kept the first point of the bucket.
#[test]
fn lttb_keeps_the_peak_when_the_areas_underflow() {
    let points = [(0.0, 0.0), (1e-23, 0.0), (2e-23, 1e-23), (3e-23, 0.0)];
    let config = DownsamplingConfig::new()
        .with_max_points(3)
        .with_min_reduction_ratio(1.0);
    let out: Series = series(&points).downsample_lttb(&config).unwrap();
    assert_eq!(out.get(1).unwrap(), Point2D::new(2e-23, 1e-23));
}
