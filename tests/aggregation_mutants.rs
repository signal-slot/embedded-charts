//! Behaviour of data aggregation and downsampling that a mutation test run found
//! unchecked.

use embedded_charts::data::{
    aggregation::{AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig},
    DataPoint, DataSeries, Point2D, StaticDataSeries,
};

fn series<const N: usize>(
    points: impl IntoIterator<Item = (f32, f32)>,
) -> StaticDataSeries<Point2D, N> {
    let mut s = StaticDataSeries::new();
    for (x, y) in points {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

/// The median of an even group is the mean of the two middle values, so two
/// equal values give that value, also for the smallest positive `f32`.
#[test]
fn median_of_two_equal_tiny_values_is_that_value() {
    let tiny = f32::from_bits(1);
    let s = series::<2>([(tiny, tiny), (tiny, tiny)]);
    let config = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Median)
        .with_target_points(1)
        .with_preserve_endpoints(false);
    let out: StaticDataSeries<Point2D, 2> = s.aggregate(&config).unwrap();
    assert_eq!(out.len(), 1);
    let p = out.as_slice()[0];
    assert_eq!((p.x().to_bits(), p.y().to_bits()), (1, 1));
}

/// LTTB leaves non-finite points out of what it compares with. When the whole
/// next bucket is such points, the triangle reaches to the finite data after
/// it: (1, 10) lies on the line from (0, 0) to (5, 50) and spans no area, while
/// (2, 5) does.
#[test]
fn lttb_looks_past_a_next_bucket_without_finite_points() {
    let s = series::<8>([
        (0.0, 0.0),
        (1.0, 10.0),
        (2.0, 5.0),
        (3.0, f32::NAN),
        (4.0, f32::NAN),
        (5.0, 50.0),
    ]);
    let config = DownsamplingConfig::new().with_max_points(4);
    let out: StaticDataSeries<Point2D, 8> = s.downsample_lttb(&config).unwrap();
    assert_eq!(out.len(), 4);
    let p = out.as_slice()[1];
    assert_eq!((p.x(), p.y()), (2.0, 5.0));
}

/// Without endpoint preservation, uniform downsampling takes every Nth point
/// from the first one on. With a few thousand points and N just above 1, the
/// rounding of repeated `f32` steps reaches past the end of the series, which
/// must still give points of the series.
#[test]
fn uniform_without_endpoints_stays_inside_a_long_series() {
    const LEN: usize = 7068;
    const MAX_POINTS: usize = 7066;
    let s = series::<8192>((0..LEN).map(|i| (i as f32, 0.0)));
    let config = DownsamplingConfig::new()
        .with_max_points(MAX_POINTS)
        .with_preserve_endpoints(false)
        .with_min_reduction_ratio(1.0);
    let out: StaticDataSeries<Point2D, 8192> = s.downsample_uniform(&config).unwrap();
    assert_eq!(out.len(), MAX_POINTS);
    assert_eq!(out.as_slice()[0].x(), 0.0);
    assert!(out.as_slice().windows(2).all(|w| w[0].x() < w[1].x()));
    let n = LEN as f64 / MAX_POINTS as f64;
    for (k, p) in out.iter().enumerate() {
        let off = f64::from(p.x()) - k as f64 * n;
        assert!(off.abs() <= 1.5, "point {k} is {}", p.x());
    }
}
