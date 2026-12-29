//! Random calls of the median and of LTTB.

use core::ops::{Add, Div};

use embedded_charts::data::{
    AggregationConfig, AggregationStrategy, DataPoint, DownsamplingConfig, Point2D,
    StaticDataSeries,
};

use crate::{Rng, Sum, Walk};

const CASES: u32 = 2_000;
const LONGEST: usize = 256;
/// Smaller than some results, so that a full output is an outcome as well.
const OUTPUT: usize = 64;

/// A coordinate that holds more than an `f32`: neighbouring values can have the
/// same `f32`, and then it matters which point is taken.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub struct Wide(i32);

impl From<Wide> for f32 {
    fn from(value: Wide) -> f32 {
        value.0 as f32
    }
}

impl From<f32> for Wide {
    fn from(value: f32) -> Wide {
        Wide(value as i32)
    }
}

impl Add for Wide {
    type Output = Wide;
    fn add(self, other: Wide) -> Wide {
        Wide(self.0.wrapping_add(other.0))
    }
}

impl Div<f32> for Wide {
    type Output = Wide;
    fn div(self, by: f32) -> Wide {
        Wide((self.0 as f32 / by) as i32)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct WidePoint(Wide, Wide);

impl DataPoint for WidePoint {
    type X = Wide;
    type Y = Wide;
    fn new(x: Wide, y: Wide) -> Self {
        Self(x, y)
    }
    fn x(&self) -> Wide {
        self.0
    }
    fn y(&self) -> Wide {
        self.1
    }
}

/// The calls for one series, which is generic over the point type.
macro_rules! call {
    ($point:ty, $rng:expr, $name:expr, $next:expr, $add:expr) => {{
        let rng: &mut Rng = $rng;
        let mut series = StaticDataSeries::<$point, LONGEST>::new();
        let len = match rng.below(3) {
            0 => rng.below(12),
            1 => rng.below(64),
            _ => rng.below(LONGEST as u32 + 1),
        };
        for _ in 0..len {
            let _ = series.push($next(rng));
        }
        let mut out = StaticDataSeries::<$point, OUTPUT>::new();
        // Mostly few output points, so that groups and buckets are large.
        let target = match rng.below(2) {
            0 => rng.below(8),
            _ => rng.below(len + 3),
        } as usize;
        let endpoints = rng.below(2) == 0;
        let result = if $name == "median" {
            let config = AggregationConfig::new()
                .with_strategy(AggregationStrategy::Median)
                .with_target_points(target)
                .with_preserve_endpoints(endpoints)
                .with_min_group_size(rng.below(6) as usize);
            series.aggregate_into(&config, &mut out)
        } else {
            let config = DownsamplingConfig::new()
                .with_max_points(target)
                .with_preserve_endpoints(endpoints)
                .with_min_reduction_ratio([0.0, 1.5][rng.below(2) as usize]);
            series.downsample_lttb_into(&config, &mut out)
        };
        let mut sum = Sum::default();
        sum.int(result.is_ok() as u32);
        sum.int(out.as_slice().len() as u32);
        for point in out.as_slice() {
            $add(&mut sum, point);
        }
        sum
    }};
}

pub fn run(factor: u32, see: &mut dyn FnMut(&str, u32, Sum)) {
    for (seed, name) in [(1, "median"), (2, "lttb")] {
        for case in 0..CASES * factor {
            let mut rng = Rng::new(case * 4 + seed);
            let sum = if case % 5 == 4 {
                let base = rng.bits() as i32;
                let next = |rng: &mut Rng| {
                    let mut near = || Wide(base.wrapping_add(rng.below(200) as i32));
                    WidePoint(near(), near())
                };
                call!(
                    WidePoint,
                    &mut rng,
                    name,
                    next,
                    |sum: &mut Sum, p: &WidePoint| {
                        sum.int(p.0 .0 as u32);
                        sum.int(p.1 .0 as u32);
                    }
                )
            } else {
                let (mut x, mut y) = (Walk::new(&mut rng), Walk::new(&mut rng));
                if name == "lttb" && case % 5 < 3 {
                    x = Walk::time(&mut rng);
                }
                let mut next = |rng: &mut Rng| Point2D::new(x.next(rng), y.next(rng));
                call!(Point2D, &mut rng, name, next, Sum::point)
            };
            see(name, case, sum);
        }
    }
}
