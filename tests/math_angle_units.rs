//! `to_radians`, `to_degrees` and `log10` of zero on every maths backend.
//!
//! The reference is the same conversion in `f64` of the value the backend really
//! received, limited to the range of the result type. Each backend is tested
//! directly, so `--all-features` covers all of them, and [`Math`] is tested on
//! top for the active one. Add `-- --nocapture` to see the measured maxima.

// The no-backend fallback has no maths worth testing.
#![cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]

use embedded_charts::math::{backends::*, traits::MathBackend, Math, NumericConversion};

/// Backends on 32-bit integers or fixed-point values. Both conversions only
/// multiply by a constant, so the raw bits of any scale can be compared.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
mod scaled {
    use super::*;

    /// Largest error in steps of the type: half a step from the rounding, and
    /// a hundredth for the scaled constant.
    const LIMIT: f64 = 0.51;

    /// Raw inputs: all small ones, a sweep over the whole range, both ends, and
    /// the neighbourhood of the largest angle whose degrees fit.
    fn inputs() -> impl Iterator<Item = i32> {
        let last_fit = (f64::from(i32::MAX).to_radians()) as i32;
        (-20_000..=20_000)
            .chain((i32::MIN..=i32::MAX).step_by(4093))
            .chain(i32::MIN..i32::MIN + 1000)
            .chain(i32::MAX - 1000..=i32::MAX)
            .chain(last_fit - 1000..last_fit + 1000)
            .chain(-last_fit - 1000..-last_fit + 1000)
    }

    fn check(name: &str, convert: impl Fn(i32) -> i32, exact: impl Fn(f64) -> f64) {
        let (mut worst, mut at) = (0.0, String::new());
        for x in inputs() {
            let got = convert(x);
            let want = exact(f64::from(x)).clamp(i32::MIN.into(), i32::MAX.into());
            let error = (f64::from(got) - want).abs();
            if error > worst {
                worst = error;
                at = format!("raw {x} gives {got}, should be {want:.3}");
            }
        }
        println!("{name}: max error {worst:.4} steps, {at}");
        assert!(worst <= LIMIT, "{name}: {worst:.4} steps, {at}");
    }

    #[cfg(feature = "integer-math")]
    #[test]
    fn integer_to_radians() {
        check(
            "integer to_radians",
            |x| IntegerBackend.to_radians(x),
            f64::to_radians,
        );
        assert_eq!(IntegerBackend.to_radians(360_000), 6_283);
        assert_eq!(IntegerBackend.to_radians(-360_000), -6_283);
        assert_eq!(IntegerBackend.to_radians(32_767_000), 571_892);
        assert_eq!(IntegerBackend.to_radians(i32::MIN), -37_480_660);
    }

    #[cfg(feature = "integer-math")]
    #[test]
    fn integer_to_degrees() {
        check(
            "integer to_degrees",
            |x| IntegerBackend.to_degrees(x),
            f64::to_degrees,
        );
        assert_eq!(IntegerBackend.to_degrees(6_283), 359_989);
        assert_eq!(IntegerBackend.to_degrees(-33_554_433), -1_922_527_395);
        assert_eq!(IntegerBackend.to_degrees(i32::MAX), i32::MAX);
        assert_eq!(IntegerBackend.to_degrees(i32::MIN), i32::MIN);
    }

    #[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
    mod i16f16 {
        use super::*;
        use fixed::types::I16F16;

        fn to_radians(name: &str, backend: impl MathBackend<I16F16>) {
            let convert = |x| backend.to_radians(I16F16::from_bits(x)).to_bits();
            check(&format!("{name} to_radians"), convert, f64::to_radians);
            let got = backend.to_radians(I16F16::from_num(32_767));
            assert_eq!(got, I16F16::from_num(32_767_f64.to_radians()));
        }

        fn to_degrees(name: &str, backend: impl MathBackend<I16F16>) {
            let convert = |x| backend.to_degrees(I16F16::from_bits(x)).to_bits();
            check(&format!("{name} to_degrees"), convert, f64::to_degrees);
            let got = backend.to_degrees(I16F16::from_num(-400));
            assert_eq!(got, I16F16::from_num(-400_f64.to_degrees()));
            assert_eq!(backend.to_degrees(I16F16::MAX), I16F16::MAX);
            assert_eq!(backend.to_degrees(I16F16::MIN), I16F16::MIN);
        }

        fn log10(backend: impl MathBackend<I16F16>) {
            for x in [I16F16::ZERO, -I16F16::DELTA, -I16F16::ONE, I16F16::MIN] {
                assert_eq!(backend.log10(x), -100, "log10({x})");
            }
            assert_eq!(backend.log10(I16F16::ONE), 0);
            // The smallest positive value is still a real logarithm.
            let smallest: f64 = backend.log10(I16F16::DELTA).to_num();
            assert!((smallest + 4.816_48).abs() < 0.001, "{smallest}");
        }

        #[test]
        fn fixed_point_to_radians() {
            to_radians("fixed-point", FixedPointBackend);
        }

        #[test]
        fn fixed_point_to_degrees() {
            to_degrees("fixed-point", FixedPointBackend);
        }

        #[test]
        fn fixed_point_log10_of_zero_and_below() {
            log10(FixedPointBackend);
        }

        #[cfg(feature = "cordic-math")]
        #[test]
        fn cordic_i16f16_to_radians() {
            to_radians("cordic I16F16", CordicBackend);
        }

        #[cfg(feature = "cordic-math")]
        #[test]
        fn cordic_i16f16_to_degrees() {
            to_degrees("cordic I16F16", CordicBackend);
        }

        #[cfg(feature = "cordic-math")]
        #[test]
        fn cordic_i16f16_log10_of_zero_and_below() {
            log10(CordicBackend);
        }
    }
}

/// Backends on `f32`.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "cordic-math"
))]
mod float {
    use super::*;

    /// Largest error in units in the last place of the exact result.
    const LIMIT: f64 = 1.5;

    /// The distance between neighbouring `f32` values around `x`.
    fn ulp(x: f64) -> f64 {
        let x = (x.abs() as f32).min(f32::from_bits(f32::MAX.to_bits() - 1));
        f64::from(f32::from_bits(x.to_bits() + 1)) - f64::from(x)
    }

    /// Finite values over all exponents, subnormals and both ends included.
    fn inputs() -> impl Iterator<Item = f32> {
        let max = f32::MAX.to_bits();
        (0..2000)
            .chain((0..=max).step_by(4093))
            .chain(max - 2000..=max)
            .map(f32::from_bits)
            .chain((0..=72_000).map(|i| i as f32 / 100.0))
            .flat_map(|x| [x, -x])
    }

    fn check(name: &str, convert: impl Fn(f32) -> f32, exact: impl Fn(f64) -> f64) {
        let (mut worst, mut at) = (0.0, String::new());
        for x in inputs() {
            let got = convert(x);
            let want = exact(f64::from(x));
            let error = if want.abs() > f64::from(f32::MAX) {
                // Does not fit: infinity with the right sign, or at the very
                // edge still the largest value.
                if got.abs() >= f32::MAX && (got > 0.0) == (want > 0.0) {
                    0.0
                } else {
                    f64::INFINITY
                }
            } else {
                (f64::from(got) - want).abs() / ulp(want)
            };
            // A NaN result counts as an error.
            if error > worst || error.is_nan() {
                worst = if error.is_nan() { f64::INFINITY } else { error };
                at = format!("{x:e} gives {got:e}, should be {want:e}");
            }
        }
        println!("{name}: max error {worst:.3} units in the last place, {at}");
        assert!(worst <= LIMIT, "{name}: {worst:.3} ulp, {at}");
    }

    fn both(name: &str, backend: impl MathBackend<f32>) {
        check(
            &format!("{name} to_radians"),
            |x| backend.to_radians(x),
            f64::to_radians,
        );
        check(
            &format!("{name} to_degrees"),
            |x| backend.to_degrees(x),
            f64::to_degrees,
        );
        assert!(backend.to_radians(f32::NAN).is_nan());
        assert!(backend.to_degrees(f32::NAN).is_nan());
        assert_eq!(backend.to_radians(f32::INFINITY), f32::INFINITY);
        assert_eq!(backend.to_degrees(f32::NEG_INFINITY), f32::NEG_INFINITY);
    }

    #[cfg(feature = "floating-point")]
    #[test]
    fn floating_point() {
        both("floating-point", FloatingPointBackend);
    }

    #[cfg(feature = "libm-math")]
    #[test]
    fn libm() {
        both("libm-math", LibmBackend);
    }

    #[cfg(feature = "cordic-math")]
    #[test]
    fn cordic() {
        both("cordic-math", CordicBackend);
    }
}

/// The functions users call, whichever backend is active.
#[test]
fn math_converts_common_angles() {
    // The coarsest type holds thousandths, and `to_number` cuts off the rest:
    // up to 0.001 radians, which is 0.057 degrees.
    for degrees in [-720.0_f32, -360.0, -90.0, 0.0, 1.0, 45.0, 180.0, 360.0] {
        let radians = degrees.to_radians();
        let got = f32::from_number(Math::to_radians(degrees.to_number()));
        assert!((got - radians).abs() < 0.0015, "{degrees} deg: {got}");
        let got = f32::from_number(Math::to_degrees(radians.to_number()));
        assert!((got - degrees).abs() < 0.06, "{radians} rad: {got}");
    }
}
