//! Aggregation and downsampling of finite values near the `f32` limit.
//!
//! Sums, differences and products of such values overflow although the median,
//! the mean and the point that LTTB should keep are well defined. Every
//! expected value is a literal, or comes from `f64` or from the same series
//! scaled down by a power of two, so the tests hold for every maths backend.

use embedded_charts::data::{
    aggregation::{AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig},
    DataPoint, DataSeries, Point2D, StaticDataSeries,
};

type Series = StaticDataSeries<Point2D, 256>;

const MAX: f32 = f32::MAX;
const INF: f32 = f32::INFINITY;
const NAN: f32 = f32::NAN;

fn series(points: &[(f32, f32)]) -> Series {
    let mut s = Series::new();
    for &(x, y) in points {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

/// Deterministic pseudo-random numbers (xorshift64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 16) % n
    }

    /// A number with a random sign and mantissa and an exponent in
    /// `top - spread..=top`.
    fn float(&mut self, top: i32, spread: u64) -> f32 {
        let exponent = top - self.below(spread + 1) as i32;
        let sign = (self.below(2) as u32) << 31;
        let mantissa = self.below(1 << 23) as u32;
        f32::from_bits(sign | ((exponent + 127) as u32) << 23 | mantissa)
    }
}

/// Aggregates `values`, used as x and as y, to one point.
#[track_caller]
fn aggregate_one(strategy: AggregationStrategy, values: &[f32]) -> f32 {
    let points: Vec<_> = values.iter().map(|&v| (v, v)).collect();
    let config = AggregationConfig::new()
        .with_strategy(strategy)
        .with_target_points(1)
        .with_preserve_endpoints(false);
    let out: Series = series(&points).aggregate(&config).unwrap();
    assert_eq!(out.len(), 1);
    let point = out.get(0).unwrap();
    assert_eq!(point.x().to_bits(), point.y().to_bits(), "x and y differ");
    point.x()
}

// --- Median -----------------------------------------------------------------

#[track_caller]
fn assert_median(values: &[f32], expected: f32) {
    let got = aggregate_one(AggregationStrategy::Median, values);
    assert_eq!(got, expected, "median of {values:?}");
}

#[test]
fn median_of_an_even_group_near_the_limit_is_finite() {
    assert_median(&[3e38, 3e38], 3e38);
    assert_median(&[-3e38, -3e38], -3e38);
    assert_median(&[MAX, MAX], MAX);
    assert_median(&[-MAX, -MAX], -MAX);
    assert_median(&[3e38, 1.0, 2e38, MAX], 2.5e38);
}

#[test]
fn median_near_the_limit_matches_f64() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..2000 {
        let (a, b) = (rng.float(127, 3), rng.float(127, 3));
        assert_median(&[a, b], ((f64::from(a) + f64::from(b)) / 2.0) as f32);
    }
}

#[test]
fn median_next_to_an_infinity_is_unchanged() {
    assert_median(&[INF, INF], INF);
    assert_median(&[3e38, INF], INF);
    assert_median(&[-INF, 3e38], -INF);
    assert!(aggregate_one(AggregationStrategy::Median, &[-INF, INF]).is_nan());
}

// --- Mean -------------------------------------------------------------------

/// Checks the mean of `values` from `aggregate` and `calculate_group_stats`.
#[track_caller]
fn mean(values: &[f32]) -> f32 {
    // Aggregation copies a series that is short enough already
    let points: Vec<_> = values.iter().map(|&v| (v, v)).collect();
    let s = series(&points);
    let stats = s.calculate_group_stats(s.as_slice()).unwrap();
    assert_eq!(stats.mean_x.to_bits(), stats.mean_y.to_bits());
    if values.len() > 1 {
        let aggregated = aggregate_one(AggregationStrategy::Mean, values);
        assert_eq!(aggregated.to_bits(), stats.mean_x.to_bits());
    }
    stats.mean_x
}

#[test]
fn mean_near_the_limit_is_finite() {
    assert_eq!(mean(&[3e38, 3e38]), 3e38);
    assert_eq!(mean(&[-3e38, -3e38]), -3e38);
    assert_eq!(mean(&[3e38, 1e38]), 2e38);
}

#[test]
fn mean_is_right_when_only_a_partial_sum_overflows() {
    assert_eq!(mean(&[3e38, 3e38, -3e38, -3e38]), 0.0);
    assert_eq!(mean(&[3e38, 3e38, -3e38, -3e38, 5.0]), 1.0);
    // The small value survives the scaling
    assert_eq!(mean(&[3e38, 3e38, -3e38, -3e38, 5e-30]), 1e-30);
}

#[test]
fn mean_of_equal_limits_does_not_round_to_infinity() {
    for n in 1..=256 {
        assert_eq!(mean(&vec![MAX; n]), MAX, "{n} values");
        assert_eq!(mean(&vec![-MAX; n]), -MAX, "{n} values");
    }
}

#[test]
fn mean_near_the_limit_matches_f64() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for round in 0..2000 {
        let n = 2 + rng.below(100) as usize;
        let values: Vec<f32> = (0..n).map(|_| rng.float(127, round % 40)).collect();
        let exact = values.iter().map(|&v| f64::from(v)).sum::<f64>() / n as f64;
        // Each addition rounds once, relative to a sum of at most `total`
        let total = values.iter().map(|&v| f64::from(v.abs())).sum::<f64>();
        let tolerance = total * f64::from(f32::EPSILON);
        let got = mean(&values);
        assert!(
            (f64::from(got) - exact).abs() <= tolerance,
            "{got:e} instead of {exact:e} for {values:?}"
        );
    }
}

#[test]
fn mean_of_a_group_with_nan_or_infinity_is_unchanged() {
    assert_eq!(mean(&[3e38, 3e38, INF]), INF);
    assert_eq!(mean(&[3e38, -3e38, -INF]), -INF);
    assert!(mean(&[INF, -INF]).is_nan());
    assert!(mean(&[3e38, 3e38, NAN]).is_nan());
    assert!(mean(&[NAN, 3e38, 3e38]).is_nan());
}

// --- LTTB -------------------------------------------------------------------

/// Indices of the points that LTTB keeps. The points must be distinct.
#[track_caller]
fn lttb(points: &[(f32, f32)], max_points: usize) -> Vec<usize> {
    let config = DownsamplingConfig::new()
        .with_max_points(max_points)
        .with_min_reduction_ratio(1.0);
    let out: Series = series(points).downsample_lttb(&config).unwrap();
    let bits = |x: f32, y: f32| (x.to_bits(), y.to_bits());
    out.iter()
        .map(|p| {
            points
                .iter()
                .position(|&(x, y)| bits(x, y) == bits(p.x(), p.y()))
                .unwrap()
        })
        .collect()
}

/// 2^`exponent`, for a normal result.
fn pow2(exponent: i32) -> f32 {
    f32::from_bits(((exponent + 127) as u32) << 23)
}

#[test]
fn lttb_keeps_the_peak_when_the_areas_overflow() {
    for s in [1.0, 1e3, 1e10, 1e30, 8e37] {
        let points = [
            (0.0, 0.0),
            (s, 1e37),
            (2.0 * s, 3e37),
            (3.0 * s, -5e36),
            (4.0 * s, 0.0),
        ];
        assert_eq!(lttb(&points, 3), [0, 2, 4], "x step {s:e}");
        let swapped = points.map(|(x, y)| (y, x));
        assert_eq!(lttb(&swapped, 3), [0, 2, 4], "y step {s:e}");
    }
}

#[test]
fn lttb_keeps_the_peak_when_the_offsets_overflow() {
    // The distance from the first point to the others is above f32::MAX, for x
    // steps from tiny to ordinary
    for s in [1e-40, 1e-30, 1e-3, 1.0] {
        let points = [
            (0.0, -3e38),
            (s, 1e38),
            (2.0 * s, 3e38),
            (3.0 * s, 2e38),
            (4.0 * s, -3e38),
        ];
        assert_eq!(lttb(&points, 3), [0, 2, 4], "x step {s:e}");
    }
    assert_eq!(
        lttb(&[(-MAX, 0.0), (0.0, 1.0), (1.0, 5.0), (MAX, 0.0)], 3),
        [0, 2, 3]
    );
}

#[test]
fn lttb_handles_an_overflowing_average() {
    // Next bucket: every offset is finite, their sum is not. Its average is
    // about (0.53, 2.5e38), so point 2, far below the line to it, forms the
    // largest triangle.
    let points = [
        (0.0, 0.0),
        (0.1, 1e38),
        (0.2, -1e38),
        (0.3, 1.2e38),
        (0.4, 2.5e38),
        (0.5, 2.4e38),
        (0.7, 2.6e38),
        (0.8, 0.0),
    ];
    assert_eq!(lttb(&points, 4)[..2], [0, 2]);
}

#[test]
fn lttb_compares_heights_near_the_limit_when_only_one_corner_is_finite() {
    // No finite point after the bucket, then none before it
    let points = [(0.0, -3e38), (1.0, 1e38), (2.0, 3e38), (3.0, NAN)];
    assert_eq!(lttb(&points, 3)[1], 2);
    let points = [(0.0, INF), (1.0, 1e38), (2.0, 3e38), (3.0, -3e38)];
    assert_eq!(lttb(&points, 3)[1], 2);
}

#[test]
fn lttb_small_areas_do_not_vanish_next_to_a_huge_point() {
    // Point 1 lies on the line from the first to the last point, but its
    // products overflow. The areas of the others are some 2^260 times smaller
    // than those products, and must still be told apart.
    let (huge, side) = (pow2(123), pow2(23));
    let mut points = [
        (0.0, 0.0),
        (huge, huge),
        (pow2(-37), pow2(-36)),
        (pow2(-36), pow2(-38)),
        (side, side),
    ];
    assert_eq!(lttb(&points, 3), [0, 3, 4]);
    points.swap(2, 3);
    assert_eq!(lttb(&points, 3), [0, 2, 4]);
}

/// Series of `n` distinct points with coordinates of up to 2^128 and exponents
/// that differ by up to `spread`.
fn near_limit_series(rng: &mut Rng, n: usize, spread: u64) -> Vec<(f32, f32)> {
    (0..n)
        .map(|_| (rng.float(127, spread), rng.float(127, spread)))
        .collect()
}

/// Buckets of whole points: `buckets` of `size`, plus the first and last point.
fn bucket_layouts() -> impl Iterator<Item = (usize, usize)> {
    [1, 2, 5]
        .into_iter()
        .flat_map(|buckets| [2, 3, 7, 20].map(|size| (buckets, size)))
}

#[test]
fn lttb_near_the_limit_selects_the_largest_area_in_f64() {
    let mut rng = Rng(0xd1b5_4a32_d192_ed03);
    for round in 0..300 {
        for (buckets, size) in bucket_layouts() {
            let points = near_limit_series(&mut rng, buckets * size + 2, round % 60);
            let kept = lttb(&points, buckets + 2);
            assert_eq!(kept.len(), buckets + 2);
            let wide = |i: usize| (f64::from(points[i].0), f64::from(points[i].1));

            for bucket in 0..buckets {
                let start = 1 + bucket * size;
                let end = start + size;
                let next = end..(end + size).min(points.len());
                let (ox, oy) = wide(kept[bucket]);
                let n = next.len() as f64;
                let cx = next.clone().map(|i| wide(i).0 - ox).sum::<f64>() / n;
                let cy = next.clone().map(|i| wide(i).1 - oy).sum::<f64>() / n;
                // Both products of the triangle's cross product
                let products = |i: usize| ((wide(i).0 - ox) * cy, cx * (wide(i).1 - oy));
                let area = |i: usize| (products(i).0 - products(i).1).abs();

                let chosen = kept[bucket + 1];
                assert!((start..end).contains(&chosen));
                let largest = (start..end).map(area).fold(0.0, f64::max);
                // Rounding of the f32 calculation: a few units in the last
                // place of the coordinates that go into it
                let extent = |axis: fn((f64, f64)) -> f64, o: f64| {
                    (start..next.end)
                        .map(|i| axis(wide(i)).abs())
                        .fold(o.abs(), f64::max)
                };
                let scale = extent(|p| p.0, ox) * extent(|p| p.1, oy);
                let tolerance = scale * 32.0 * f64::from(f32::EPSILON);
                assert!(
                    area(chosen) >= largest - tolerance,
                    "bucket {bucket}: kept {chosen} with {:e}, largest is {largest:e}: {points:?}",
                    area(chosen)
                );
            }
        }
    }
}

#[test]
fn lttb_near_the_limit_selects_the_same_points_as_scaled_down() {
    // Scaling by a power of two is exact, and nothing overflows after it
    let mut rng = Rng(0xa076_1d64_78bd_642f);
    for round in 0..300 {
        for (buckets, size) in bucket_layouts() {
            let points = near_limit_series(&mut rng, buckets * size + 2, round % 50);
            let small: Vec<_> = points
                .iter()
                .map(|&(x, y)| (x * pow2(-100), y * pow2(-90)))
                .collect();
            assert_eq!(
                lttb(&points, buckets + 2),
                lttb(&small, buckets + 2),
                "{points:?}"
            );
        }
    }
}
