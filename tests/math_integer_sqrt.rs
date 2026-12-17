//! `Math::sqrt` under the integer-math backend works on `Number`s scaled by
//! 1000, so `sqrt(4.0)` must read back as 2.0, not as `sqrt(4000) / 1000`.
//!
//! Only meaningful when integer-math is the active backend. `std` and
//! `no_std` enable `floating-point`, so run it with
//! `--no-default-features --features integer-math`.
#![cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]

use embedded_charts::math::{Math, NumericConversion};

/// `|actual - expected|` within 1% of `expected` or one unit of the scaled
/// representation (0.001).
fn assert_close(input: f32, actual: f32, expected: f32) {
    let tolerance = (expected * 0.01).max(0.001);
    assert!(
        (actual - expected).abs() <= tolerance,
        "sqrt({input}) = {actual}, expected {expected}"
    );
}

#[test]
fn sqrt_keeps_the_integer_scale_f32() {
    for &(x, expected) in &[
        (0.0f32, 0.0f32),
        (1.0, 1.0),
        (2.0, core::f32::consts::SQRT_2),
        (4.0, 2.0),
        (100.0, 10.0),
        (10000.0, 100.0),
    ] {
        let result = f32::from_number(Math::sqrt(x.to_number()));
        assert_close(x, result, expected);
    }
}

#[test]
fn sqrt_keeps_the_integer_scale_i32() {
    for &(x, expected) in &[(0i32, 0i32), (1, 1), (4, 2), (100, 10), (10000, 100)] {
        assert_eq!(
            i32::from_number(Math::sqrt(x.to_number())),
            expected,
            "sqrt({x})"
        );
    }
}

#[test]
fn sqrt_of_negative_and_extremes() {
    assert_eq!(Math::sqrt((-4i32).to_number()), 0);
    assert_eq!(Math::sqrt(i32::MIN), 0);
    // i32::MAX scaled by 1000 does not overflow: sqrt(2147483.647) ≈ 1465.4.
    let max = f32::from_number(Math::sqrt(i32::MAX));
    assert_close(2_147_483.6, max, 1465.42);
}
