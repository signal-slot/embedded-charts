//! Axis limits that are not finite numbers are rejected, and limits near those
//! of `f32` give finite nice ranges.

use embedded_charts::axes::range::{calculate_nice_range, presets, RangeCalculationConfig};
use embedded_charts::axes::{AxisOrientation, AxisPosition, CustomAxisBuilder, LinearAxisBuilder};
use embedded_charts::error::ChartError;
use embedded_graphics::pixelcolor::Rgb565;

const NOT_FINITE: [(f32, f32); 8] = [
    (f32::NAN, 10.0),
    (0.0, f32::NAN),
    (f32::NAN, f32::NAN),
    (0.0, f32::INFINITY),
    (f32::NEG_INFINITY, 10.0),
    (f32::NEG_INFINITY, f32::INFINITY),
    (f32::INFINITY, f32::INFINITY),
    (f32::NEG_INFINITY, f32::NEG_INFINITY),
];

fn linear(min: f32, max: f32) -> Option<ChartError> {
    LinearAxisBuilder::<f32, Rgb565>::new(AxisOrientation::Vertical, AxisPosition::Left)
        .range(min, max)
        .build()
        .err()
}

fn custom(min: f32, max: f32) -> Option<ChartError> {
    CustomAxisBuilder::<f32, Rgb565>::new(AxisOrientation::Vertical, AxisPosition::Left)
        .range(min, max)
        .build()
        .err()
}

#[test]
fn linear_builder_rejects_limits_that_are_not_finite() {
    for (min, max) in NOT_FINITE {
        assert_eq!(
            linear(min, max),
            Some(ChartError::InvalidConfiguration),
            "{min}..{max}"
        );
    }
}

#[test]
fn custom_builder_rejects_limits_that_are_not_finite() {
    for (min, max) in NOT_FINITE {
        assert_eq!(
            custom(min, max),
            Some(ChartError::InvalidConfiguration),
            "{min}..{max}"
        );
    }
}

#[test]
fn builders_keep_their_answers_for_finite_limits() {
    for build in [linear, custom] {
        for (min, max) in [(5.0, 5.0), (10.0, 0.0)] {
            assert_eq!(build(min, max), Some(ChartError::InvalidConfiguration));
        }
        for (min, max) in [(0.0, 10.0), (-3.0e38, 3.0e38), (0.0, f32::MAX)] {
            assert_eq!(build(min, max), None, "{min}..{max}");
        }
    }
}

fn assert_finite_and_holds(min: f32, max: f32, config: RangeCalculationConfig) {
    let (lo, hi) = calculate_nice_range(min, max, config);
    let (low, high) = (min.min(max), min.max(max));
    // Room for the rounding of `lo + ticks * step`
    let slack = lo.abs().max(hi.abs()) * f32::EPSILON;
    assert!(
        lo.is_finite() && hi.is_finite() && lo < hi && lo <= low + slack && hi >= high - slack,
        "{min:e}..{max:e} gives {lo:e}..{hi:e} with {config:?}"
    );
}

#[test]
fn finite_data_gives_finite_limits_that_hold_it() {
    let tiny = f32::from_bits(1);
    let values = [
        0.0,
        tiny,
        -tiny,
        1.0e-40,
        f32::MIN_POSITIVE,
        1.0e-20,
        -0.1,
        1.0,
        -100.0,
        1.0e30,
        1.0e38,
        -1.0e38,
        3.0e38,
        -3.0e38,
        f32::MAX,
        f32::MIN,
    ];
    for min in values {
        for max in values {
            for config in [
                RangeCalculationConfig::default(),
                presets::tight(),
                presets::loose(),
                presets::time_series(),
                presets::percentage(),
            ] {
                assert_finite_and_holds(min, max, config);
            }
        }
    }
}

#[test]
fn settings_that_overflow_leave_the_data_limits() {
    let config = RangeCalculationConfig::default().with_target_tick_count(0);
    assert_finite_and_holds(8.0, 35.0, config);
    let config = RangeCalculationConfig::default().with_negative_margin(f32::INFINITY);
    assert_finite_and_holds(-8.0, 35.0, config);
}

#[test]
fn builders_refuse_the_nice_range_of_data_that_is_not_finite() {
    let not_finite = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for bad in not_finite {
        for (min, max) in [(bad, 35.0), (8.0, bad), (-8.0, bad), (bad, bad)] {
            let (lo, hi) = calculate_nice_range(min, max, RangeCalculationConfig::default());
            for build in [linear, custom] {
                assert_eq!(
                    build(lo, hi),
                    Some(ChartError::InvalidConfiguration),
                    "data {min}..{max} gives {lo}..{hi}"
                );
            }
        }
    }
}
