//! `ScaleConfig::include_zero` extends a linear scale to zero.
//!
//! Run it with the maths of every backend:
//! `scripts/backend_outside_tests.sh axis_scale_include_zero`.

use embedded_charts::axes::scale::{
    AxisScale, AxisScaleType, CustomScale, LinearScale, LogarithmicScale, ScaleConfig,
    ScaleTransform,
};

/// Checks that the scale runs from `min` to `max` and returns no value outside.
fn check_runs(scale: &LinearScale, min: f32, max: f32) {
    let ticks = scale.get_ticks(5).unwrap();
    assert_eq!((ticks[0], ticks[4]), (min, max), "{min:e}..{max:e}");
    assert_eq!(scale.transform(min), Ok(0.0), "{min:e}..{max:e}");
    assert_eq!(scale.transform(max), Ok(1.0), "{min:e}..{max:e}");
    assert_eq!(scale.inverse(0.0), Ok(min), "{min:e}..{max:e}");
    assert_eq!(scale.inverse(1.0), Ok(max), "{min:e}..{max:e}");
    for i in 0..=1000 {
        let value = scale.inverse(i as f32 / 1000.0).unwrap();
        assert!(
            (min..=max).contains(&value),
            "{min:e}..{max:e}: {value:e} at {i}/1000"
        );
    }
}

#[test]
fn linear_scales_extend_to_zero() {
    for (min, max, low, high) in [
        (2.0, 9.0, 0.0, 9.0),
        (-9.0, -2.0, -9.0, 0.0),
        (-3.0, 5.0, -3.0, 5.0),
        (0.0, 5.0, 0.0, 5.0),
        (-5.0, 0.0, -5.0, 0.0),
        (f32::MAX / 2.0, f32::MAX, 0.0, f32::MAX),
        (-f32::MAX, -f32::MAX / 2.0, -f32::MAX, 0.0),
        (-f32::MAX, f32::MAX, -f32::MAX, f32::MAX),
    ] {
        let config = ScaleConfig::new(min, max);
        check_runs(&LinearScale::new(config).unwrap(), min, max);
        check_runs(
            &LinearScale::new(config.with_include_zero(true)).unwrap(),
            low,
            high,
        );
    }
}

#[test]
fn positions_ticks_and_labels_are_those_of_the_wider_limits() {
    let config = ScaleConfig::new(2.0, 9.0).with_include_zero(true);
    let scale = AxisScale::new(AxisScaleType::Linear, config).unwrap();
    let wide = AxisScale::new(AxisScaleType::Linear, ScaleConfig::new(0.0, 9.0)).unwrap();
    assert_eq!(scale.get_ticks(10), wide.get_ticks(10));
    for value in [0.0, 1.0, 2.0, 5.5, 9.0] {
        assert_eq!(scale.transform(value), wide.transform(value));
        assert_eq!(scale.format_value(value), wide.format_value(value));
    }
}

#[test]
fn invalid_limits_are_still_refused() {
    for (min, max) in [
        (9.0, 2.0),
        (5.0, 5.0),
        (-5.0, -5.0),
        (f32::NAN, 1.0),
        (1.0, f32::NAN),
        (f32::NEG_INFINITY, -1.0),
        (1.0, f32::INFINITY),
    ] {
        let config = ScaleConfig::new(min, max).with_include_zero(true);
        assert!(LinearScale::new(config).is_err(), "{min}..{max}");
    }
}

#[test]
fn logarithmic_and_custom_scales_ignore_it() {
    let config = ScaleConfig::new(2.0, 9.0);
    let zero = config.with_include_zero(true);
    let log = |config| LogarithmicScale::base10(config).unwrap();
    assert_eq!(log(zero).transform(4.0), log(config).transform(4.0));
    assert_eq!(log(zero).inverse(0.0), log(config).inverse(0.0));
    assert_eq!(log(zero).get_ticks(5), log(config).get_ticks(5));
    let custom = CustomScale::new(zero, Ok, Ok);
    assert_eq!(custom.get_ticks(2).unwrap().as_slice(), [2.0, 9.0]);
}
