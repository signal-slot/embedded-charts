//! `NumericConversion<i32>` behaves the same under every math backend: a
//! `Number` converts to `i32` by rounding towards zero. Only the range differs.

use embedded_charts::math::{Number, NumericConversion};

fn to_i32(value: f32) -> i32 {
    i32::from_number(value.to_number())
}

#[test]
fn from_number_rounds_towards_zero() {
    for (value, expected) in [
        (0.0, 0),
        (1.5, 1),
        (-1.5, -1),
        (-0.5, 0),
        (7.0, 7),
        (-7.0, -7),
        (0.5, 0),
        (1.999, 1),
        (-1.999, -1),
        (1000.25, 1000),
        (-1000.25, -1000),
        (-32767.5, -32767),
    ] {
        assert_eq!(to_i32(value), expected, "{value}");
    }
}

#[test]
fn integers_in_every_range_round_trip() {
    for value in [0, 1, -1, 7, -7, 32767, -32767, -32768] {
        assert_eq!(i32::from_number(value.to_number()), value);
    }
}

#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
mod fixed_point {
    use super::*;

    #[test]
    fn extreme_numbers_round_towards_zero() {
        for (n, expected) in [
            (Number::MIN, -32768),
            (Number::MIN + Number::DELTA, -32767),
            (-Number::DELTA, 0),
            (Number::ZERO, 0),
            (Number::DELTA, 0),
            (Number::MAX, 32767),
        ] {
            assert_eq!(i32::from_number(n), expected, "{n}");
        }
    }

    #[test]
    fn integers_saturate_at_the_i16f16_range() {
        for (value, expected) in [
            (32768, 32767),
            (-32769, -32768),
            (i32::MAX, 32767),
            (i32::MIN, -32768),
        ] {
            assert_eq!(i32::from_number(value.to_number()), expected, "{value}");
        }
    }
}

#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
mod integer_math {
    use super::*;

    #[test]
    fn extreme_numbers_round_towards_zero() {
        for (n, expected) in [
            (Number::MIN, -2_147_483),
            (-1001, -1),
            (-999, 0),
            (999, 0),
            (Number::MAX, 2_147_483),
        ] {
            assert_eq!(i32::from_number(n), expected, "{n}");
        }
    }

    #[test]
    fn integers_saturate_at_a_thousandth_of_the_i32_range() {
        for (value, expected) in [
            (2_147_483, 2_147_483),
            (-2_147_483, -2_147_483),
            (2_147_484, 2_147_483),
            (-2_147_484, -2_147_483),
            (i32::MAX, 2_147_483),
            (i32::MIN, -2_147_483),
        ] {
            assert_eq!(i32::from_number(value.to_number()), expected, "{value}");
        }
    }
}

/// The backends whose `Number` is `f32`, including the no-backend fallback.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    not(any(feature = "fixed-point", feature = "integer-math")),
    all(feature = "cordic-math", not(feature = "fixed-point"))
))]
mod f32_number {
    use super::*;

    #[test]
    fn extreme_numbers_saturate_at_the_i32_range() {
        for (n, expected) in [
            (Number::MIN, i32::MIN),
            (Number::NEG_INFINITY, i32::MIN),
            (Number::NAN, 0),
            (Number::INFINITY, i32::MAX),
            (Number::MAX, i32::MAX),
        ] {
            assert_eq!(i32::from_number(n), expected, "{n}");
        }
    }

    #[test]
    fn integers_beyond_24_bits_take_the_nearest_f32() {
        for (value, expected) in [
            (16_777_216, 16_777_216),
            (16_777_217, 16_777_216),
            (-16_777_217, -16_777_216),
            (i32::MAX, i32::MAX),
            (i32::MIN, i32::MIN),
        ] {
            assert_eq!(i32::from_number(value.to_number()), expected, "{value}");
        }
    }
}
