//! Random ranges for `calculate_nice_range` and the axis builders. The seed is
//! fixed, so every run and every math backend sees the same cases.

use embedded_charts::axes::range::{calculate_nice_range, presets, RangeCalculationConfig};
use embedded_charts::axes::{AxisOrientation, AxisPosition, CustomAxisBuilder, LinearAxisBuilder};
use embedded_charts::error::ChartError;
use embedded_graphics::pixelcolor::Rgb565;

const SEED: u64 = 612;
const CASES: usize = 100_000;

/// SplitMix64
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// A positive value from about `1e-30` to `1e30`. Half are short decimals,
    /// which lie on or next to a tick; the others have any mantissa.
    fn magnitude(&mut self) -> f32 {
        if self.below(2) == 0 {
            let digits = 1 + self.below(999);
            let exponent = self.below(58) as i32 - 30;
            format!("{digits}e{exponent}").parse().unwrap()
        } else {
            let exponent = 127 - 99 + self.below(199) as u32;
            f32::from_bits((exponent << 23) | (self.next() as u32 & 0x007f_ffff))
        }
    }

    fn signed(&mut self) -> f32 {
        let value = self.magnitude();
        if self.below(2) == 0 {
            value
        } else {
            -value
        }
    }

    /// A finite `min < max`: positive, negative, across zero, from or to zero,
    /// or only a few `f32` steps wide.
    fn range(&mut self) -> (f32, f32) {
        loop {
            let (a, b) = (self.magnitude(), self.magnitude());
            let (low, high) = (a.min(b), a.max(b));
            let (min, max) = match self.below(6) {
                0 => (low, high),
                1 => (-high, -low),
                2 => (-a, b),
                3 => (0.0, a),
                4 => (-a, 0.0),
                _ => {
                    let steps = 1 + self.below(16) as u32;
                    let next = f32::from_bits(a.to_bits() + steps);
                    if self.below(2) == 0 {
                        (a, next)
                    } else {
                        (-next, -a)
                    }
                }
            };
            if min < max {
                return (min, max);
            }
        }
    }

    /// Data for `calculate_nice_range`: mostly a range, sometimes reversed or a
    /// single value.
    fn data(&mut self) -> (f32, f32) {
        let (min, max) = self.range();
        match self.below(20) {
            0 => (max, min),
            1 => (min, min),
            2 => (max, max),
            _ => (min, max),
        }
    }

    fn config(&mut self) -> RangeCalculationConfig {
        let config = match self.below(5) {
            0 => presets::standard(),
            1 => presets::tight(),
            2 => presets::loose(),
            3 => presets::time_series(),
            _ => presets::percentage(),
        };
        if self.below(2) == 0 {
            config.with_target_tick_count(1 + self.below(20) as usize)
        } else {
            config
        }
    }

    fn not_finite(&mut self) -> f32 {
        match self.below(3) {
            0 => f32::INFINITY,
            1 => f32::NEG_INFINITY,
            // A NaN of either sign with any payload
            _ => f32::from_bits(self.next() as u32 | 0x7f80_0001),
        }
    }
}

/// The errors of both builders for one pair of limits
fn build(min: f32, max: f32) -> [Option<ChartError>; 2] {
    let (orientation, position) = (AxisOrientation::Vertical, AxisPosition::Left);
    [
        LinearAxisBuilder::<f32, Rgb565>::new(orientation, position)
            .range(min, max)
            .build()
            .err(),
        CustomAxisBuilder::<f32, Rgb565>::new(orientation, position)
            .range(min, max)
            .build()
            .err(),
    ]
}

/// Calls `check` with the data, the config and the result of each random case.
fn for_nice_ranges(mut check: impl FnMut((f32, f32), RangeCalculationConfig, (f32, f32))) {
    let mut rng = Rng(SEED);
    for _ in 0..CASES {
        let (min, max) = rng.data();
        let config = rng.config();
        check((min, max), config, calculate_nice_range(min, max, config));
    }
}

#[test]
fn nice_limits_are_finite_and_in_order() {
    for_nice_ranges(|(min, max), config, (lo, hi)| {
        assert!(
            lo.is_finite() && hi.is_finite() && lo < hi,
            "{min:e}..{max:e} gives {lo:e}..{hi:e} with {config:?}"
        );
    });
}

#[test]
fn nice_limits_contain_the_data() {
    for_nice_ranges(|(min, max), config, (lo, hi)| {
        assert!(
            lo <= min.min(max) && hi >= min.max(max),
            "{min:e}..{max:e} gives {lo:e}..{hi:e} with {config:?}"
        );
    });
}

#[test]
fn builders_accept_finite_limits_in_order() {
    let mut rng = Rng(SEED);
    for _ in 0..CASES {
        let (min, max) = rng.range();
        assert_eq!(build(min, max), [None, None], "{min:e}..{max:e}");
    }
}

#[test]
fn builders_refuse_limits_that_are_not_finite() {
    let refused = [Some(ChartError::InvalidConfiguration); 2];
    let mut rng = Rng(SEED);
    for _ in 0..CASES {
        let finite = rng.signed();
        let bad = rng.not_finite();
        for (min, max) in [(bad, finite), (finite, bad), (bad, rng.not_finite())] {
            assert_eq!(build(min, max), refused, "{min:e}..{max:e}");
        }
    }
}
