//! `Math::tan` at a right angle, where the fixed-point and integer backends
//! take their guard against a division by zero.

#![cfg(any(feature = "fixed-point", feature = "integer-math"))]
#![cfg(not(any(feature = "floating-point", feature = "libm-math")))]
// cordic-math wins over integer-math and uses `f32`.
#![cfg(any(feature = "fixed-point", not(feature = "cordic-math")))]

use embedded_charts::math::{Math, NumericConversion};

/// Near a right angle the tangent is large, and it is an odd function. The sign
/// at 90 degrees is not asked for: the rounded angle may lie past the right
/// angle (integer-math holds it as 1571 mrad, more than pi/2).
#[test]
fn tangent_at_a_right_angle_is_large_and_odd() {
    let tan = |degrees: f32| f32::from_number(Math::tan(Math::to_radians(degrees.to_number())));
    assert!(tan(90.0).abs() >= 100.0, "{}", tan(90.0));
    assert_eq!(tan(-90.0), -tan(90.0));
}
