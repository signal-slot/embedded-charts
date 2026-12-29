//! Behaviour of data aggregation and downsampling that a second mutation test
//! run, on the reworked median, mean and LTTB code, found unchecked.
//!
//! Every expected value is calculated exactly in the comments, or is a promise
//! of the documentation. All numbers are powers of two or sums of a few of
//! them, so the tests hold for every maths backend.

use embedded_charts::data::{
    aggregation::{AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig},
    DataPoint, DataSeries, Point2D, StaticDataSeries,
};

/// 2^`exponent`, for a normal result.
fn pow2(exponent: i32) -> f32 {
    f32::from_bits(((exponent + 127) as u32) << 23)
}

fn lttb_config(max_points: usize) -> DownsamplingConfig {
    DownsamplingConfig::new()
        .with_max_points(max_points)
        .with_min_reduction_ratio(1.0)
}

/// LTTB of `LEN` points on a horizontal line keeps the first and the last point
/// and points between them, in their order, and no more than asked for.
fn check_flat_lttb<const LEN: usize>(max_points: usize) {
    let mut series: Box<StaticDataSeries<Point2D, LEN>> = Box::default();
    for i in 0..LEN {
        series.push(Point2D::new(i as f32, 0.0)).unwrap();
    }
    let mut out: Box<StaticDataSeries<Point2D, LEN>> = Box::default();
    series
        .downsample_lttb_into(&lttb_config(max_points), &mut out)
        .unwrap();
    let out = out.as_slice();
    assert!(out.len() <= max_points, "{} points", out.len());
    assert_eq!(out[0].x(), 0.0);
    assert_eq!(out[out.len() - 1].x(), (LEN - 1) as f32);
    assert!(out.windows(2).all(|w| w[0].x() < w[1].x()));
}

/// The bucket limits are sums of thousands of `f32` steps. For these lengths
/// the rounding takes the start of the bucket after the last one to the end of
/// the series (8207 points) and one past it (30001 points). There is no next
/// bucket then, and LTTB has to do with the last point.
#[test]
fn lttb_of_a_long_series_stays_inside_it() {
    // The series are large for the stack of a test thread
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(|| {
            check_flat_lttb::<8207>(8193);
            check_flat_lttb::<30001>(14876);
        })
        .unwrap()
        .join()
        .unwrap();
}

/// All products of the triangle areas are about 2^-160 and vanish in an `f32`,
/// and no side of a triangle is horizontal or vertical. In units of 2^-80 the
/// line goes from (0, 0) to (3, 1), so twice the areas are
/// |1 * 1 - 3 * 1| = 2 for (1, 1) and |2 * 1 - 3 * 3| = 7 for (2, 3).
#[test]
fn lttb_keeps_the_peak_when_areas_of_sloping_sides_underflow() {
    let unit = pow2(-80);
    let mut series: StaticDataSeries<Point2D, 4> = StaticDataSeries::new();
    for (x, y) in [(0.0, 0.0), (1.0, 1.0), (2.0, 3.0), (3.0, 1.0)] {
        series.push(Point2D::new(x * unit, y * unit)).unwrap();
    }
    let out: StaticDataSeries<Point2D, 4> = series.downsample_lttb(&lttb_config(3)).unwrap();
    assert_eq!(out.len(), 3);
    assert_eq!(out.as_slice()[1], Point2D::new(2.0 * unit, 3.0 * unit));
}

/// The average y of a large next bucket is below the normal range although the
/// sum is not, so a plain division would round it.
///
/// Two buckets of 1024 points. In the second one x is 2^30 and the y values add
/// up to (2^29 + 448) * 2^-149, so the third corner is
/// (2^30, (2^19 + 7/16) * 2^-149). With the first point at (0, 0), twice the
/// areas in the first bucket, in units of 2^30 * 2^-149, are
/// - (0, (2^29 + 256) * 2^-149): 2^29 + 256
/// - (2^40, 0): 2^10 * (2^19 + 7/16) = 2^29 + 448, the largest
/// - (0, 0), all others: 0
///
/// An average rounded to 2^19 * 2^-149 would make the second one 2^29 only.
#[test]
fn lttb_does_not_round_the_small_average_of_a_large_bucket() {
    const SIZE: usize = 1024;
    // A whole number of 2^-149, the smallest `f32`
    let tiny = |n: u32| n as f32 * f32::from_bits(1);
    let mut series: StaticDataSeries<Point2D, { 2 * SIZE + 2 }> = StaticDataSeries::new();
    for i in 0..2 * SIZE + 2 {
        let (x, y) = match i {
            5 => (0.0, tiny((1 << 29) + 256)),
            9 => (pow2(40), 0.0),
            _ if i <= SIZE => (0.0, 0.0),
            _ if i == SIZE + 1 => (pow2(30), tiny((1 << 29) + 448)),
            _ => (pow2(30), 0.0),
        };
        series.push(Point2D::new(x, y)).unwrap();
    }
    let out: StaticDataSeries<Point2D, 4> = series.downsample_lttb(&lttb_config(4)).unwrap();
    assert_eq!(out.len(), 4);
    assert_eq!(out.as_slice()[1], Point2D::new(pow2(40), 0.0));
}

/// The large values overflow the plain sum and cancel each other out. The mean
/// of the 256 values is then exactly `small` / 256, with all bits of `small`.
#[test]
fn mean_keeps_all_bits_of_a_small_value_next_to_large_ones_that_cancel() {
    const COUNT: usize = 256;
    // 2^-107 and the last bit of its mantissa
    let small = f32::from_bits(pow2(-107).to_bits() | 1);
    let mut series: StaticDataSeries<Point2D, COUNT> = StaticDataSeries::new();
    for i in 0..COUNT {
        let value = match i {
            0 | 1 => f32::MAX,
            2 | 3 => -f32::MAX,
            4 => small,
            _ => 0.0,
        };
        series.push(Point2D::new(value, value)).unwrap();
    }
    // Dividing by a power of two is exact here: the result is a normal number
    let expected = small / COUNT as f32;

    let stats = series.calculate_group_stats(series.as_slice()).unwrap();
    assert_eq!((stats.mean_x, stats.mean_y), (expected, expected));

    let config = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Mean)
        .with_target_points(1)
        .with_preserve_endpoints(false);
    let out: StaticDataSeries<Point2D, 1> = series.aggregate(&config).unwrap();
    assert_eq!(out.as_slice(), [Point2D::new(expected, expected)]);
}
