//! Aggregation and downsampling of finite values near the `f32` limit.
//!
//! Sums of such values overflow although the result is well defined. Every
//! expected value is a literal or comes from `f64`, so the tests hold for every
//! maths backend.

use embedded_charts::data::{
    aggregation::{AggregationConfig, AggregationStrategy, DataAggregation},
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
