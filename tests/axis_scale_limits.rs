//! Scales reject limits that are not finite numbers, and give finite, correct
//! results for every finite range, up to the full range of `f32`.
//!
//! The tolerances are wide enough for every maths backend.

use embedded_charts::axes::scale::{
    AxisScale, AxisScaleType, CustomScale, LinearScale, LogarithmicScale, ScaleConfig,
    ScaleTransform,
};
use embedded_charts::error::ChartError;

const NAN: f32 = f32::NAN;
const INF: f32 = f32::INFINITY;
const MAX: f32 = f32::MAX;

const NOT_FINITE: [(f32, f32); 9] = [
    (NAN, 10.0),
    (1.0, NAN),
    (NAN, NAN),
    (1.0, INF),
    (-INF, 10.0),
    (-INF, INF),
    (INF, INF),
    (-INF, -INF),
    (INF, 1.0),
];

/// Finite linear ranges whose width or sum of limits overflows.
const WIDE: [(f32, f32); 6] = [
    (-3.0e38, 3.0e38),
    (f32::MIN, MAX),
    (-2.0e38, 2.0e38),
    (-3.0e38, 1.0e38),
    (-1.0e38, 3.0e38),
    (f32::MIN, 1.0e38),
];

#[track_caller]
fn assert_near(got: f32, expected: f64, tolerance: f64) {
    assert!(
        (f64::from(got) - expected).abs() <= tolerance,
        "{got:e} instead of {expected:e}"
    );
}

#[test]
fn linear_scale_rejects_limits_that_are_not_finite() {
    for (min, max) in NOT_FINITE {
        let config = ScaleConfig::new(min, max);
        for error in [
            LinearScale::new(config).err(),
            AxisScale::new(AxisScaleType::Linear, config).err(),
        ] {
            assert_eq!(error, Some(ChartError::InvalidRange), "{min}..{max}");
        }
    }
}

#[test]
fn logarithmic_scale_rejects_limits_that_are_not_finite() {
    for (min, max) in NOT_FINITE {
        let config = ScaleConfig::new(min, max);
        for error in [
            LogarithmicScale::new(config, 2.0).err(),
            LogarithmicScale::base10(config).err(),
            LogarithmicScale::natural(config).err(),
            AxisScale::new(AxisScaleType::Log10, config).err(),
            AxisScale::new(AxisScaleType::LogE, config).err(),
            AxisScale::new(AxisScaleType::LogBase(2.0), config).err(),
        ] {
            assert_eq!(error, Some(ChartError::InvalidRange), "{min}..{max}");
        }
    }
}

#[test]
fn logarithmic_scale_rejects_a_base_that_is_not_finite() {
    for base in [NAN, INF, -INF] {
        assert_eq!(
            LogarithmicScale::new(ScaleConfig::new(1.0, 100.0), base).err(),
            Some(ChartError::InvalidConfiguration),
            "base {base}"
        );
    }
}

#[test]
fn custom_scale_has_no_ticks_for_limits_that_are_not_finite() {
    for (min, max) in NOT_FINITE {
        let scale = CustomScale::new(ScaleConfig::new(min, max), Ok, Ok);
        assert_eq!(scale.get_ticks(5), Err(ChartError::InvalidRange));
    }
}

#[test]
fn empty_and_reversed_ranges_are_still_rejected() {
    for (min, max) in [(5.0, 5.0), (9.0, 1.0), (MAX, MAX), (3.0e38, 2.0e38)] {
        let config = ScaleConfig::new(min, max);
        assert_eq!(
            LinearScale::new(config).err(),
            Some(ChartError::InvalidRange)
        );
        assert_eq!(
            LogarithmicScale::base10(config).err(),
            Some(ChartError::InvalidRange)
        );
    }
}

#[test]
fn wide_linear_ranges_map_every_value_to_its_place() {
    for (min, max) in WIDE {
        let scale = LinearScale::new(ScaleConfig::new(min, max)).unwrap();
        let (lo, hi) = (f64::from(min), f64::from(max));
        for value in [min, -1.0e38, -1.0, 0.0, 1.0, 5.0e37, max, f32::MIN, MAX] {
            let expected = ((f64::from(value) - lo) / (hi - lo)).clamp(0.0, 1.0);
            assert_near(scale.transform(value).unwrap(), expected, 1e-6);
        }
        assert_eq!(scale.transform(min), Ok(0.0));
        assert_eq!(scale.transform(max), Ok(1.0));
    }
}

#[test]
fn wide_linear_ranges_map_back() {
    for (min, max) in WIDE {
        let scale = LinearScale::new(ScaleConfig::new(min, max)).unwrap();
        let (lo, hi) = (f64::from(min), f64::from(max));
        for t in [0.0, 1.0e-6, 0.25, 0.5, 0.75, 1.0] {
            let expected = lo + f64::from(t) * (hi - lo);
            assert_near(scale.inverse(t).unwrap(), expected, 1e32);
        }
        assert_eq!(scale.inverse(0.0), Ok(min));
        assert_eq!(scale.inverse(1.0), Ok(max));
    }
}

#[test]
fn wide_linear_ranges_have_even_ticks() {
    for (min, max) in WIDE {
        let config = ScaleConfig::new(min, max);
        let linear = LinearScale::new(config).unwrap();
        let custom = CustomScale::new(config, Ok, Ok);
        let (lo, hi) = (f64::from(min), f64::from(max));
        for count in [2, 3, 5, 16, 40] {
            let ticks = linear.get_ticks(count).unwrap();
            assert_eq!(ticks.len(), count.min(16));
            for (i, &tick) in ticks.iter().enumerate() {
                let expected = lo + (hi - lo) * i as f64 / (ticks.len() - 1) as f64;
                assert_near(tick, expected, 1e32);
            }
            assert_eq!(custom.get_ticks(count).unwrap(), ticks);
        }
    }
}

#[test]
fn a_single_tick_is_in_the_middle_of_large_limits() {
    for (min, max) in [(2.0e38, 3.0e38), (-3.0e38, -2.0e38), (3.0e38, MAX)] {
        let scale = LinearScale::new(ScaleConfig::new(min, max)).unwrap();
        let middle = (f64::from(min) + f64::from(max)) / 2.0;
        assert_near(scale.get_ticks(1).unwrap()[0], middle, 1e32);
    }
}

/// The width rounds up here, so `min + width` alone is infinite.
#[test]
fn rounding_the_width_does_not_push_the_upper_end_to_infinity() {
    let min = 1.5 * f32::from_bits((127 + 104) << 23); // 1.5 * 2^104
    let scale = LinearScale::new(ScaleConfig::new(min, MAX)).unwrap();
    assert_eq!(scale.inverse(1.0), Ok(MAX));
    assert_eq!(scale.get_ticks(3).unwrap()[2], MAX);
}

#[test]
fn logarithmic_ranges_up_to_the_ends_of_f32_stay_finite() {
    let smallest = f32::from_bits(1);
    for (min, max) in [
        (1.0, MAX),
        (1.0e38, MAX),
        (1.0e-38, 3.0e38),
        (f32::MIN_POSITIVE, MAX),
        (smallest, 1.0),
        (smallest, MAX),
        (1.0e-40, 1.0e-38),
    ] {
        for base in [10.0, core::f32::consts::E, 2.0, 0.5] {
            let scale = LogarithmicScale::new(ScaleConfig::new(min, max), base).unwrap();
            let case = (min, max, base);
            assert_eq!(scale.transform(min).unwrap().abs(), 0.0, "{case:?}");
            assert_near(scale.transform(max).unwrap(), 1.0, 1e-6);
            let mut last = 0.0;
            for i in 0..=64 {
                let value = scale.inverse(i as f32 / 64.0).unwrap();
                assert!(value > 0.0 && value.is_finite(), "{case:?}: {value:e}");
                assert!(value >= last, "{case:?}: {value:e} after {last:e}");
                last = value;
            }
            for tick in scale.get_ticks(10).unwrap() {
                assert!((min..=max).contains(&tick), "{case:?}: tick {tick:e}");
            }
        }
    }
}

/// The logarithms of both limits can be equal here, or in the wrong order
/// with an approximate logarithm.
#[test]
fn logarithmic_ranges_a_few_steps_wide_keep_their_order() {
    for start in [0.003f32, 1.5, 1000.0, 1.0e30, 3.0e38] {
        for steps in 1..=40 {
            let max = f32::from_bits(start.to_bits() + steps);
            for base in [10.0, 2.0, 0.5] {
                let scale = LogarithmicScale::new(ScaleConfig::new(start, max), base).unwrap();
                let case = (start, steps, base);
                assert_eq!(scale.transform(start).unwrap().abs(), 0.0, "{case:?}");
                assert_eq!(scale.transform(max), Ok(1.0), "{case:?}");
                assert_eq!(scale.transform(start / 2.0).unwrap().abs(), 0.0);
                for t in [0.0, 0.5, 1.0] {
                    let value = scale.inverse(t).unwrap();
                    // As close as the backend's `powf` is
                    assert!((value / start - 1.0).abs() < 1e-3, "{case:?}: {value:e}");
                }
            }
        }
    }
}

#[test]
fn logarithmic_scale_rejects_zero_and_negative_limits() {
    for (min, max) in [(0.0, 10.0), (-0.0, 10.0), (-1.0, 10.0), (-5.0, -1.0)] {
        for base in [10.0, 2.0, 0.5] {
            assert_eq!(
                LogarithmicScale::new(ScaleConfig::new(min, max), base).err(),
                Some(ChartError::InvalidRange),
                "{min}..{max} base {base}"
            );
        }
    }
}

/// Only a range too wide for `f32` is halved: halving loses the last bit of
/// the smallest numbers.
#[test]
fn the_narrowest_linear_range_keeps_its_middle() {
    let tiny = f32::from_bits(1);
    let scale = LinearScale::new(ScaleConfig::new(0.0, 2.0 * tiny)).unwrap();
    assert_eq!(scale.transform(tiny), Ok(0.5));
}
