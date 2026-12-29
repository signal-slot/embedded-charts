//! `AggregationStrategy::Median` compared, bit by bit, with a full sort by
//! total order, for many group sizes and with special values.
//!
//! Small and large groups may be selected in different ways, so every size up
//! to well past that limit is checked, and some larger ones. Nothing here
//! depends on the maths backend.

use embedded_charts::data::{
    aggregation::{AggregationConfig, AggregationStrategy, DataAggregation},
    DataPoint, DataSeries, Point2D, StaticDataSeries,
};

type Series = StaticDataSeries<Point2D, 256>;

/// Deterministic pseudo-random numbers (xorshift64).
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) % n
    }
}

/// Values that are easy to order wrongly.
fn special(rng: &mut Rng) -> f32 {
    const VALUES: [f32; 14] = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        -f32::MAX,
        3.0e38,
        3.4e38,
        f32::MIN_POSITIVE,
        1.0e-45,
        -1.0e-45,
        2.5,
    ];
    match rng.below(18) {
        // NaNs of both signs and different payloads
        14 => f32::from_bits(0x7fc0_0000),
        15 => f32::from_bits(0xffc0_0000),
        16 => f32::from_bits(0x7fc0_0001 + rng.below(3) as u32),
        17 => f32::from_bits(0xffc0_0001 + rng.below(3) as u32),
        i => VALUES[i as usize],
    }
}

/// The data patterns, each giving `n` values.
fn values(pattern: usize, n: usize, rng: &mut Rng) -> Vec<f32> {
    (0..n)
        .map(|i| match pattern {
            0 => i as f32,
            1 => (n - i) as f32,
            2 => ((i * 37) % 101) as f32 * 0.5 - 20.0,
            3 => 7.0,
            4 => rng.below(4) as f32,
            5 => {
                if rng.below(2) == 0 {
                    0.0
                } else {
                    -0.0
                }
            }
            // Finite values near the limit: the middle pair of an even group
            // overflows when added
            6 => (3.0e38 + rng.below(1000) as f32 * 1.0e34) * if i % 7 == 0 { -1.0 } else { 1.0 },
            7 => -(3.0e38 + rng.below(1000) as f32 * 1.0e34),
            8 => f32::from_bits(rng.below(1 << 32) as u32),
            _ => special(rng),
        })
        .collect()
}

const PATTERNS: usize = 10;

/// The median of `values` by sorting them all.
fn reference(values: &[f32]) -> f32 {
    let mut v = values.to_vec();
    v.sort_by(f32::total_cmp);
    let mid = v.len() / 2;
    if v.len() % 2 == 1 {
        return v[mid];
    }
    let (lo, hi) = (v[mid - 1], v[mid]);
    let sum = lo + hi;
    if sum.is_finite() || !lo.is_finite() || !hi.is_finite() {
        sum / 2.0
    } else {
        lo / 2.0 + hi / 2.0
    }
}

/// Which NaN an addition of two NaNs gives is not specified, so an even group
/// only has to agree on being NaN. An odd group returns one of its values.
#[track_caller]
fn assert_same(actual: f32, expected: f32, even: bool, context: &str) {
    if even && expected.is_nan() {
        assert!(actual.is_nan(), "{context}: {actual} is not NaN");
    } else {
        assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "{context}: {actual} instead of {expected}"
        );
    }
}

fn median_config(groups: usize) -> AggregationConfig {
    AggregationConfig::new()
        .with_strategy(AggregationStrategy::Median)
        .with_target_points(groups)
        .with_preserve_endpoints(false)
}

/// Aggregates `xs`/`ys` into `groups` groups and checks every one of them.
fn check(xs: &[f32], ys: &[f32], groups: usize, context: &str) {
    let mut series = Series::new();
    for (&x, &y) in xs.iter().zip(ys) {
        series.push(Point2D::new(x, y)).unwrap();
    }
    let out: Series = series.aggregate(&median_config(groups)).unwrap();
    let size = xs.len().div_ceil(groups);
    assert_eq!(out.len(), xs.len().div_ceil(size), "{context}");
    for ((point, xs), ys) in out.iter().zip(xs.chunks(size)).zip(ys.chunks(size)) {
        let even = xs.len() % 2 == 0;
        assert_same(point.x, reference(xs), even, context);
        assert_same(point.y, reference(ys), even, context);
    }
}

/// One group of `n` points, every pattern. `aggregate` copies a series that is
/// not longer than the target, so a group of one is not a median.
fn check_size(n: usize, rng: &mut Rng) {
    for pattern in 0..PATTERNS {
        let xs = values(pattern, n, rng);
        let ys = values((pattern + 3) % PATTERNS, n, rng);
        check(&xs, &ys, 1, &format!("{n} points, pattern {pattern}"));
    }
}

#[test]
fn every_group_size_up_to_130() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for n in 2..=130 {
        check_size(n, &mut rng);
    }
}

#[test]
fn large_group_sizes() {
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    for n in [199, 200, 255, 256] {
        check_size(n, &mut rng);
    }
}

#[test]
fn special_values_many_times() {
    let mut rng = Rng(0xd1b5_4a32_d192_ed03);
    for round in 0..3000 {
        let n = 2 + rng.below(63) as usize;
        let xs = values(9, n, &mut rng);
        let ys = values(9, n, &mut rng);
        check(&xs, &ys, 1, &format!("round {round}, {n} points"));
    }
}

#[test]
fn several_groups_of_one_series() {
    let mut rng = Rng(0x8a5c_d789_635d_2dff);
    for n in [250, 256] {
        for groups in [2, 4, 5, 25, 100] {
            for pattern in 0..PATTERNS {
                let xs = values(pattern, n, &mut rng);
                let ys = values((pattern + 5) % PATTERNS, n, &mut rng);
                check(&xs, &ys, groups, &format!("{n} to {groups}, {pattern}"));
            }
        }
    }
}

/// A coordinate that says more than its `f32` value does.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Tagged {
    value: f32,
    tag: usize,
}

impl From<f32> for Tagged {
    fn from(value: f32) -> Self {
        Tagged {
            value,
            tag: usize::MAX,
        }
    }
}

impl From<Tagged> for f32 {
    fn from(t: Tagged) -> f32 {
        t.value
    }
}

impl core::ops::Add for Tagged {
    type Output = Tagged;
    fn add(self, other: Tagged) -> Tagged {
        Tagged::from(self.value + other.value)
    }
}

impl core::ops::Div<f32> for Tagged {
    type Output = Tagged;
    fn div(self, by: f32) -> Tagged {
        Tagged::from(self.value / by)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TaggedPoint(Tagged, Tagged);

impl DataPoint for TaggedPoint {
    type X = Tagged;
    type Y = Tagged;
    fn x(&self) -> Tagged {
        self.0
    }
    fn y(&self) -> Tagged {
        self.1
    }
    fn new(x: Tagged, y: Tagged) -> Self {
        TaggedPoint(x, y)
    }
}

/// An odd group gives the coordinate of the first point that has the median
/// value, not a new one made from that `f32`.
#[test]
fn odd_group_returns_the_first_original_coordinate() {
    for n in [3, 9, 55, 57, 129] {
        let mut series: StaticDataSeries<TaggedPoint, 256> = StaticDataSeries::new();
        for tag in 0..n {
            // 0, 1, 2, 0, 1, 2, ...: the median is 1, first at index 1
            let c = Tagged {
                value: (tag % 3) as f32,
                tag,
            };
            series.push(TaggedPoint(c, c)).unwrap();
        }
        let out: StaticDataSeries<TaggedPoint, 256> = series.aggregate(&median_config(1)).unwrap();
        let point = out.iter().next().unwrap();
        assert_eq!(point.0, Tagged { value: 1.0, tag: 1 }, "{n} points");
        assert_eq!(point.1, Tagged { value: 1.0, tag: 1 }, "{n} points");
    }
}
