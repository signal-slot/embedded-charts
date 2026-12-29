//! The public `CordicBackend`, which no test called. Its values are `fixed`'s
//! `I16F16`, which the crate does not re-export; the type is inferred from the
//! trait implementation of `FixedPointBackend`, so this file needs no dependency on `fixed`.

#![cfg(feature = "cordic-math")]

use embedded_charts::math::backends::{CordicBackend, FixedPointBackend};
use embedded_charts::math::traits::MathBackend;

macro_rules! num {
    ($value:expr) => {{
        // `FixedPointBackend` has one impl, so this array is of `I16F16`.
        [
            FixedPointBackend.floor(Default::default()),
            From::from($value as i16),
        ][1]
    }};
}

macro_rules! close {
    ($got:expr, $expected:expr, $tolerance:expr) => {{
        let got = f64::from($got);
        assert!(
            (got - $expected).abs() <= $tolerance,
            "got {got}, expected {}",
            $expected
        );
    }};
}

const PI: f64 = core::f64::consts::PI;

#[test]
fn trigonometry_in_radians() {
    let b = CordicBackend;
    let right = b.to_radians(num!(90));
    let sixth = b.to_radians(num!(30));
    let quarter = b.to_radians(num!(45));
    close!(right, PI / 2.0, 2e-4);
    close!(b.to_degrees(right), 90.0, 0.01);
    close!(b.sin(sixth), 0.5, 4e-4);
    close!(b.cos(sixth), (PI / 6.0).cos(), 4e-4);
    close!(b.sin(b.to_radians(num!(-30))), -0.5, 4e-4);
    close!(b.tan(quarter), 1.0, 2e-3);
}

/// "Tangent from sine and cosine, ±100 where the cosine is about zero."
/// 1.57 rad is just below the right angle, so the tangent has the sign of the
/// angle. 90 degrees has no fixed side: its nearest `I16F16` value may lie above.
#[test]
fn tangent_saturates_at_a_right_angle() {
    let b = CordicBackend;
    let below_right = num!(157) / num!(100);
    close!(b.tan(below_right), 100.0, 0.0);
    close!(b.tan(-below_right), -100.0, 0.0);
}

#[test]
fn rounding_and_comparisons() {
    let b = CordicBackend;
    let half = num!(1) / num!(2);
    close!(b.floor(num!(2) + half), 2.0, 0.0);
    close!(b.ceil(num!(2) + half), 3.0, 0.0);
    close!(b.floor(num!(-2) - half), -3.0, 0.0);
    close!(b.ceil(num!(-2) - half), -2.0, 0.0);
    close!(b.abs(num!(-7)), 7.0, 0.0);
    close!(b.min(num!(3), num!(-4)), -4.0, 0.0);
    close!(b.max(num!(3), num!(-4)), 3.0, 0.0);
}

/// `abs` and `ceil` saturate at the ends of the I16F16 range instead of
/// overflowing.
#[test]
fn the_ends_of_the_range_saturate() {
    let b = CordicBackend;
    let max = 32768.0 - 1.0 / 65536.0;
    close!(b.abs(num!(i16::MIN)), max, 0.0);
    let just_below_end = num!(i16::MAX) + num!(1) / num!(2);
    close!(b.ceil(just_below_end), max, 0.0);
}

#[test]
fn roots_powers_logarithms_and_angles() {
    let b = CordicBackend;
    close!(b.sqrt(num!(16)), 4.0, 1e-4);
    close!(b.pow(num!(2), num!(10)), 1024.0, 0.01);
    close!(b.ln(num!(1)), 0.0, 1e-4);
    close!(b.log10(num!(1000)), 3.0, 1e-3);
    close!(b.atan2(num!(0), num!(1)), 0.0, 1e-3);
    close!(b.atan2(num!(1), num!(0)), PI / 2.0, 1e-3);
}
