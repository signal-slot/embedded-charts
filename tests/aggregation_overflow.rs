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
