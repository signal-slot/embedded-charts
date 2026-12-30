//! Pins the strings of axis labels, as made by `f32::format` (up to six
//! significant digits) and by `LogTickGenerator` (up to two).

use embedded_charts::axes::{traits::AxisValue, traits::TickGenerator, LogTickGenerator};

#[track_caller]
fn assert_formats(cases: &[(f32, &str)]) {
    for &(value, expected) in cases {
        assert_eq!(value.format().as_str(), expected, "{value:e}");
        if value != 0.0 && !value.is_nan() {
            let negated = match expected.strip_prefix('-') {
                Some(positive) => positive.to_string(),
                None => format!("-{expected}"),
            };
            assert_eq!((-value).format().as_str(), negated, "-({value:e})");
        }
    }
}

#[test]
fn every_count_of_decimals() {
    // From no decimals to nine, the most there are
    assert_formats(&[
        (123_456.78, "123457"),
        (12_345.678, "12345.7"),
        (1_234.567_8, "1234.57"),
        (123.456_78, "123.457"),
        (12.345_678, "12.3457"),
        (1.234_567_8, "1.23457"),
        (0.123_456_78, "0.123457"),
        (0.012_345_678, "0.0123457"),
        (0.001_234_567_8, "0.00123457"),
        (0.000_123_456_78, "0.000123457"),
        (0.000_012_345_678, "0.000012346"),
        (0.000_001_234_567_8, "0.000001235"),
    ]);
}

#[test]
fn trailing_zeros_are_left_out() {
    assert_formats(&[
        (1.0, "1"),
        (10.0, "10"),
        (100.0, "100"),
        (100_000.0, "100000"),
        (0.5, "0.5"),
        (2.75, "2.75"),
        (0.1, "0.1"),
        (0.01, "0.01"),
        (0.000_001, "0.000001"),
        (1.0 / 3.0, "0.333333"),
        (2.0 / 3.0, "0.666667"),
    ]);
}

#[test]
fn rounding_up_to_one_more_digit() {
    assert_formats(&[
        (9.999_999, "10"),
        (99.999_95, "100"),
        (999.999_5, "1000"),
        (9_999.995, "10000"),
        (99_999.49, "99999.5"),
        (99_999.5, "100000"),
        (99_999.95, "100000"),
        (999_999.5, "1000000"),
        (0.999_999_9, "1"),
        (0.099_999_99, "0.1"),
    ]);
}

#[test]
fn zero_and_values_that_are_not_finite() {
    assert_formats(&[
        (0.0, "0"),
        (-0.0, "0"),
        (f32::NAN, "NaN"),
        (f32::INFINITY, "inf"),
    ]);
    assert_eq!(f32::NEG_INFINITY.format().as_str(), "-inf");
}

#[test]
fn very_small_and_very_large_values() {
    assert_formats(&[
        (9.999_999e-7, "1e-6"),
        (1.0e-7, "1e-7"),
        (2.5e-7, "2.5e-7"),
        (f32::MIN_POSITIVE, "1.17549e-38"),
        (1.0e-45, "1.4013e-45"),
        (2_147_483_520.0, "2147483520"),
        (2_147_483_648.0, "2.14748e9"),
        (1.0e12, "1e12"),
        (f32::MAX, "3.40282e38"),
    ]);
}

#[track_caller]
fn assert_log_labels(base: f32, min: f32, max: f32, expected: &[&str]) {
    let ticks = LogTickGenerator::with_base(base).generate_ticks(min, max, 32);
    let labels: Vec<&str> = ticks
        .iter()
        .map(|tick| tick.label.as_ref().unwrap().as_str())
        .collect();
    assert_eq!(labels, expected, "base {base}, {min:e}..{max:e}");
}

#[test]
fn two_digit_labels_of_logarithmic_ticks() {
    assert_log_labels(10.0, 1.0e-3, 10.0, &["0.001", "0.01", "0.1", "1", "10"]);
    assert_log_labels(2.0, 0.0625, 1.0, &["0.063", "0.13", "0.25", "0.5", "1"]);
    assert_log_labels(3.0, 0.01, 1.0, &["0.012", "0.037", "0.11", "0.33", "1"]);
}

// The fixed-point and integer backends cannot compute these tick values
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    all(feature = "cordic-math", not(feature = "fixed-point"))
))]
#[test]
fn two_digit_labels_of_very_small_and_very_large_ticks() {
    assert_log_labels(10.0, 1.0e-9, 2.0e-6, &["1e-9", "1e-8", "1e-7", "0.000001"]);
    assert_log_labels(10.0, 5.0e10, 2.0e13, &["1e11", "1e12", "1e13"]);
    assert_log_labels(10.0, 5.0e35, 3.0e38, &["1e36", "1e37", "1e38"]);
}
