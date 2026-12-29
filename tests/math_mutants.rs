//! Checks that a mutation test of `src/math` found missing.
//!
//! Every expected value is exact arithmetic (`f64`) or a documented result. Where
//! the approximation of a backend is coarse the bound says so; nothing here pins
//! what a backend happens to return. Results that are known to be wrong or that
//! depend on a side of a jump are left out, with a comment.
//!
//! The file holds under every math backend and without one:
//! `cargo test --no-default-features --features "line,<backend>" --test math_mutants`.

use core::f64::consts::{FRAC_PI_2, PI};
use embedded_charts::math::{Math, Number, NumericConversion};

/// What the active backend can hold and how exact its trigonometry is.
struct Active {
    /// Resolution of `Number`, or the relative one of an `f32` near 1.
    unit: f64,
    /// Documented absolute error of `sin` and `cos`.
    trig: f64,
    /// Whether `tan` is ±100 next to a right angle.
    bounded_tan: bool,
    /// Whether `atan2(0, 0)` is 0 (micromath gives NaN).
    atan2_origin: bool,
}

#[cfg(feature = "floating-point")]
const ACTIVE: Active = Active {
    unit: 1.0e-6,
    trig: 0.002,
    bounded_tan: false,
    atan2_origin: false,
};

#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
const ACTIVE: Active = Active {
    unit: 1.0e-6,
    trig: 1.0e-6,
    bounded_tan: false,
    atan2_origin: true,
};

#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
const ACTIVE: Active = Active {
    unit: 1.0 / 65_536.0,
    trig: 2.0e-5,
    bounded_tan: true,
    atan2_origin: true,
};

#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
const ACTIVE: Active = Active {
    unit: 1.0 / 65_536.0,
    trig: 4.0e-4,
    bounded_tan: true,
    atan2_origin: true,
};

#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
const ACTIVE: Active = Active {
    unit: 0.001,
    trig: 0.001,
    bounded_tan: true,
    atan2_origin: true,
};

#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
const ACTIVE: Active = Active {
    unit: 1.0e-6,
    trig: 1.0e-6,
    bounded_tan: false,
    atan2_origin: true,
};

fn num(v: f64) -> Number {
    (v as f32).to_number()
}

fn val(n: Number) -> f64 {
    f64::from(f32::from_number(n))
}

#[track_caller]
fn close(what: &str, got: f64, want: f64, allowed: f64) {
    assert!(
        (got - want).abs() <= allowed,
        "{what} = {got}, should be {want} within {allowed}"
    );
}

#[test]
fn min_max_and_abs() {
    let values = [-1000.5, -2.0, -0.5, 0.0, 0.5, 2.0, 1000.5];
    for (i, &low) in values.iter().enumerate() {
        for &high in &values[i..] {
            let (a, b) = (num(low), num(high));
            for (x, y) in [(a, b), (b, a)] {
                assert_eq!(val(Math::min(x, y)), low, "min of {low} and {high}");
                assert_eq!(val(Math::max(x, y)), high, "max of {low} and {high}");
            }
        }
        assert_eq!(val(Math::abs(num(low))), low.abs(), "abs({low})");
    }
    // Zero has no sign to lose.
    assert!(f32::from_number(Math::abs(num(0.0))).is_sign_positive());
}

#[test]
fn degrees_and_radians() {
    for degrees in [
        0.0f64, 1.0, 30.0, 45.0, 90.0, 180.0, 360.0, 1000.0, 30_000.0,
    ] {
        for v in [degrees, -degrees] {
            // The integer backend takes pi as 3.142, 0.013 % too much.
            let want = v.to_radians();
            let got = val(Math::to_radians(num(v)));
            close(
                "to_radians",
                got,
                want,
                want.abs() * 3.0e-4 + 2.0 * ACTIVE.unit,
            );
        }
    }
    for radians in [0.0, 0.5, 1.0, PI, 10.0, 100.0, 500.0] {
        for v in [radians, -radians] {
            let x = num(v);
            let want = val(x).to_degrees();
            let got = val(Math::to_degrees(x));
            close(
                "to_degrees",
                got,
                want,
                want.abs() * 3.0e-4 + 2.0 * ACTIVE.unit,
            );
        }
    }
}

/// `tan` is the quotient of sine and cosine, so its allowed error follows from
/// theirs: at most `e * (1 + |tan|) / (|cos| - e)`.
#[test]
fn tan_is_sine_over_cosine() {
    for i in -720..=720 {
        let x = num((f64::from(i) / 2.0).to_radians());
        let (want, cos) = (val(x).tan(), val(x).cos().abs());
        // Next to a right angle, see below.
        if cos < 0.02 {
            continue;
        }
        let allowed = ACTIVE.trig * (1.0 + want.abs()) / (cos - ACTIVE.trig) + 2.0 * ACTIVE.unit;
        close("tan", val(Math::tan(x)), want, allowed);
    }
}

/// Where the cosine is about zero `tan` is documented as ±100. Only angles just
/// short of the right angle have a sign here: beyond it the backends that take
/// the sign of the sine give the wrong one.
#[test]
fn tan_next_to_a_right_angle() {
    if !ACTIVE.bounded_tan {
        return;
    }
    let below = num(FRAC_PI_2 - 0.0007);
    assert_eq!(val(Math::tan(below)), 100.0);
    assert_eq!(val(Math::tan(num(-(FRAC_PI_2 - 0.0007)))), -100.0);
    // Nearest value to the right angle itself, where the cosine rounds to zero.
    for angle in [FRAC_PI_2, -FRAC_PI_2] {
        assert_eq!(val(Math::tan(num(angle))).abs(), 100.0, "tan({angle})");
    }
}

/// `atan2` of the integer, fixed-point and CORDIC backends is a coarse
/// approximation, off by a little over 0.07 radians: the bound only finds a wrong
/// quadrant, a wrong branch or a wrong term.
#[test]
fn atan2_in_every_quadrant() {
    const COARSE: f64 = 0.075;
    for degrees in -179..=179 {
        let angle = f64::from(degrees).to_radians();
        for radius in [1.0, 100.0] {
            let (y, x) = (num(radius * angle.sin()), num(radius * angle.cos()));
            close(
                "atan2",
                val(Math::atan2(y, x)),
                val(y).atan2(val(x)),
                COARSE,
            );
        }
    }
    // The axes. On the negative x axis +pi and -pi are the same direction, and
    // the backends do not agree which one it is.
    for r in [0.5, 1.0, 1000.0] {
        close(
            "atan2(0, r)",
            val(Math::atan2(num(0.0), num(r))),
            0.0,
            0.003,
        );
        let up = val(Math::atan2(num(r), num(0.0)));
        close("atan2(r, 0)", up, FRAC_PI_2, 0.003);
        let down = val(Math::atan2(num(-r), num(0.0)));
        close("atan2(-r, 0)", down, -FRAC_PI_2, 0.003);
        let left = val(Math::atan2(num(0.0), num(-r)));
        close("|atan2(0, -r)|", left.abs(), PI, 0.003);
    }
    if ACTIVE.atan2_origin {
        assert_eq!(val(Math::atan2(num(0.0), num(0.0))), 0.0);
    }
}

/// Documented for `cordic-math`; the integer backend gives the same. Under
/// `fixed-point` only `ln` does, see `i16f16::ln_of_zero_and_below`.
#[cfg(all(
    any(feature = "cordic-math", feature = "integer-math"),
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
#[test]
fn logarithms_of_zero_and_below() {
    for x in [0.0, -1.0, -1000.0] {
        assert_eq!(val(Math::ln(num(x))), -100.0, "ln({x})");
        assert_eq!(val(Math::log10(num(x))), -100.0, "log10({x})");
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
mod integer {
    use super::*;

    /// Powers that the type can hold are documented as exact. These are so large
    /// that the relative error of the general formula would show.
    #[test]
    fn large_reciprocal_powers_are_exact() {
        for (x, y, want) in [
            (1, -2000, 1_000_000_000),  // 0.001^-2 = 1 000 000
            (2, -2000, 250_000_000),    // 0.002^-2 = 250 000
            (10, -3000, 1_000_000_000), // 0.01^-3 = 1 000 000
        ] {
            assert_eq!(Math::pow(x, y), want, "pow({x}, {y})");
        }
    }

    /// Every other power is documented as rounded to nearest.
    #[test]
    fn inexact_powers_are_rounded_to_nearest() {
        for (x, y, want) in [
            (7000, 500, 2646),     // 2.645 75
            (5000, 500, 2236),     // 2.236 07
            (7000, -1000, 143),    // 0.142 86
            (3000, -1000, 333),    // 0.333 33
            (1_500_000, -1000, 1), // 0.000 67
        ] {
            assert_eq!(Math::pow(x, y), want, "pow({x}, {y})");
        }
    }

    /// The series for `ln` ends after s^7 / 7 with s < 1/3. What follows adds
    /// less than 1.3e-5, so the result is off by hardly more than its rounding.
    #[test]
    fn ln_is_rounded_to_nearest() {
        for x in (1..200_000).chain((200_000..i32::MAX).step_by(9_999_991)) {
            let want = (f64::from(x) / 1000.0).ln() * 1000.0;
            let got = f64::from(Math::ln(x));
            assert!((got - want).abs() <= 0.52, "ln({x}) = {got}, not {want}");
        }
    }

    /// The cosine is exactly -0.010 here, the first one outside the band of
    /// ±100, so the sign is that of the quotient.
    #[test]
    fn tan_at_the_edge_of_the_band() {
        assert_eq!(Math::cos(1581), -10);
        assert_eq!(Math::tan(1581), -100_000);
        assert_eq!(Math::tan(-1581), 100_000);
    }

    #[test]
    fn to_degrees_saturates() {
        assert_eq!(Math::to_degrees(i32::MAX), i32::MAX);
        assert_eq!(Math::to_degrees(i32::MIN), i32::MIN);
    }
}

#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
mod cordic_f32 {
    use super::*;

    /// "NaN in gives NaN out", also for one of two arguments.
    #[test]
    fn pow_of_nan() {
        for (x, y) in [(2.0, f32::NAN), (f32::NAN, 0.5), (f32::NAN, 0.0)] {
            assert!(Math::pow(x, y).is_nan(), "pow({x}, {y})");
        }
    }

    /// Only a power above the `f32` range is infinite, and only one below about
    /// 1e-38 is zero.
    #[test]
    fn pow_at_the_ends_of_the_f32_range() {
        for y in [127.5f32, -125.5] {
            let want = f64::from(y).exp2();
            close(
                "pow(2, y)",
                f64::from(Math::pow(2.0, y)),
                want,
                want * 1.0e-5,
            );
        }
    }

    /// "Every function takes any finite `f32`", subnormal ones included.
    #[test]
    fn subnormal_numbers() {
        let x = f32::from_bits(1 << 9); // 2^-140
        assert_eq!(f64::from(Math::sqrt(x)), (-70f64).exp2());
        let want = -140.0 * core::f64::consts::LN_2;
        close("ln(2^-140)", f64::from(Math::ln(x)), want, 1.0e-4);
    }
}

#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
mod no_backend {
    use super::*;

    /// As `std`: +0, not -0.
    #[test]
    fn log10_of_one_is_positive_zero() {
        assert_eq!(Math::log10(1.0).to_bits(), 0);
    }

    /// Documented: 2.3e-7, relative, and absolute where the result is below 1.
    /// The error is largest around 1, where nothing hides that of the series.
    #[test]
    fn ln_keeps_its_documented_accuracy() {
        for bits in (0x3e80_0000u32..0x4080_0000).step_by(101) {
            let x = f32::from_bits(bits); // 0.25 to 4
            let want = f64::from(x).ln();
            let allowed = 2.3e-7 * want.abs().max(1.0);
            close("ln", f64::from(Math::ln(x)), want, allowed);
        }
    }

    /// Documented: NaN in gives NaN out, whatever the other argument is.
    #[test]
    fn atan2_with_nan() {
        for other in [0.0, 1.0, -1.0, f32::INFINITY] {
            assert!(Math::atan2(f32::NAN, other).is_nan(), "atan2(NaN, {other})");
            assert!(Math::atan2(other, f32::NAN).is_nan(), "atan2({other}, NaN)");
        }
    }

    /// Only angles beyond 4096 are documented to lose accuracy to a first
    /// reduction by a rounded 2 pi, so 4096 itself does not.
    #[test]
    fn sine_and_cosine_of_4096() {
        for x in [4096.0f32, -4096.0] {
            let t = f64::from(x);
            close("sin", f64::from(Math::sin(x)), t.sin(), 1.0e-6);
            close("cos", f64::from(Math::cos(x)), t.cos(), 1.0e-6);
        }
    }

    /// Documented: with a NaN, `min` and `max` return their second argument.
    #[test]
    fn min_and_max_with_nan() {
        assert_eq!(Math::min(f32::NAN, 1.0), 1.0);
        assert_eq!(Math::max(f32::NAN, 1.0), 1.0);
        assert!(Math::min(1.0, f32::NAN).is_nan());
        assert!(Math::max(1.0, f32::NAN).is_nan());
    }
}

/// The `I16F16` methods of the public backends. `Math` does not reach them under
/// `cordic-math`, where `Number` is `f32`.
#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
mod i16f16 {
    use super::{close, FRAC_PI_2, PI};
    use core::fmt::Debug;
    use core::ops::{Add, Div};
    use embedded_charts::math::{traits::MathBackend, FixedPointBackend};

    const STEP: f64 = 1.0 / 65_536.0;
    const MAX: f64 = i32::MAX as f64 * STEP;

    /// What the tests need of `I16F16`. The type is not named, so that the file
    /// also compiles in a crate that does not depend on `fixed`, as the one of
    /// `scripts/backend_outside_tests.sh`.
    trait Fixed: Copy + PartialEq + Debug + From<i16> + Into<f64> + Add<Output = Self> {
        fn from_bits(bits: i32) -> Self;
    }

    impl<T> Fixed for T
    where
        T: Copy + PartialEq + Debug + From<i16> + Into<f64>,
        T: Add<Output = T> + Div<i32, Output = T>,
    {
        fn from_bits(bits: i32) -> T {
            let [high, low] = [(bits >> 8) & 0xff, bits & 0xff].map(|b| T::from(b as i16));
            T::from((bits >> 16) as i16) + high / 256 + low / 256 / 256
        }
    }

    /// Nearest value of the type; all arguments here are in its range.
    fn fx<T: Fixed>(v: f64) -> T {
        T::from_bits((v / STEP).round() as i32)
    }

    fn val<T: Fixed>(x: T) -> f64 {
        x.into()
    }

    /// A check of one backend, given its name.
    #[cfg(feature = "cordic-math")]
    type Check<T> = fn(&str, &dyn MathBackend<T>);

    /// `FixedPointBackend` has one number type only, which decides `T`.
    #[cfg(feature = "cordic-math")]
    fn on_both<T>(check: Check<T>, fixed: &dyn MathBackend<T>, cordic: &dyn MathBackend<T>) {
        check("fixed", fixed);
        check("cordic", cordic);
    }

    macro_rules! on_every_backend {
        ($($test:ident => $check:ident,)*) => {$(
            #[test]
            fn $test() {
                #[cfg(feature = "cordic-math")]
                on_both($check, &FixedPointBackend, &embedded_charts::math::CordicBackend);
                #[cfg(not(feature = "cordic-math"))]
                $check("fixed", &FixedPointBackend);
            }
        )*};
    }

    on_every_backend! {
        simple_functions_are_exact => check_simple_functions_are_exact,
        square_roots => check_square_roots,
        logarithms => check_logarithms,
        ln_of_zero_and_below => check_ln_of_zero_and_below,
        sine_cosine_and_tangent => check_sine_cosine_and_tangent,
        tan_at_the_edge_of_the_band => check_tan_at_the_edge_of_the_band,
        degrees_and_radians => check_degrees_and_radians,
        atan2 => check_atan2,
        integer_powers_are_exact => check_integer_powers_are_exact,
        other_powers => check_other_powers,
        inexact_powers_are_rounded_to_nearest => check_inexact_powers_are_rounded_to_nearest,
    }

    fn check_simple_functions_are_exact<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        let values = [
            -32_768.0, -1000.25, -2.0, -0.5, 0.0, 0.5, 1.0, 2.75, 1000.25, 32_767.0,
        ];
        for (i, &low) in values.iter().enumerate() {
            let a: T = fx(low);
            assert_eq!(val(math.floor(a)), low.floor(), "{name} floor({low})");
            assert_eq!(val(math.ceil(a)), low.ceil(), "{name} ceil({low})");
            let abs = low.abs().min(MAX);
            assert_eq!(val(math.abs(a)), abs, "{name} abs({low})");
            for &high in &values[i..] {
                let b: T = fx(high);
                for (x, y) in [(a, b), (b, a)] {
                    assert_eq!(math.min(x, y), a, "{name} min({x:?}, {y:?})");
                    assert_eq!(math.max(x, y), b, "{name} max({x:?}, {y:?})");
                }
            }
        }
    }

    fn check_square_roots<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        for x in [0.0, STEP, 0.25, 1.0, 2.0, 144.0, 1000.5, 32_767.0] {
            close(name, val(math.sqrt(fx(x))), x.sqrt(), STEP);
        }
        assert_eq!(val(math.sqrt(fx(-4.0))), 0.0, "{name}");
    }

    fn check_logarithms<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        for bits in (1..70_000)
            .step_by(13)
            .chain((1..i32::MAX).step_by(999_983))
        {
            let x = T::from_bits(bits);
            let want = val(x).ln();
            close(name, val(math.ln(x)), want, 1.3e-4);
            close(name, val(math.log10(x)), want / 10f64.ln(), 1.3e-4);
        }
    }

    /// `log10` is not checked: under `fixed-point` it is -100 / ln(10) there,
    /// while the other backends give -100.
    fn check_ln_of_zero_and_below<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        for x in [0.0, -STEP, -5.0] {
            assert_eq!(val(math.ln(fx(x))), -100.0, "{name} ln({x})");
        }
    }

    fn check_sine_cosine_and_tangent<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        // Documented for the two backends.
        let trig = if name == "fixed" { 2.0e-5 } else { 4.0e-4 };
        for i in -1440..=1440 {
            let x: T = fx((f64::from(i) / 2.0).to_radians());
            let t = val(x);
            close(name, val(math.sin(x)), t.sin(), trig);
            close(name, val(math.cos(x)), t.cos(), trig);
            let cos = t.cos().abs();
            if cos > 0.02 {
                let want = t.tan();
                let allowed = trig * (1.0 + want.abs()) / (cos - trig) + STEP;
                close(name, val(math.tan(x)), want, allowed);
            }
        }
        // The value just short of a right angle.
        let right: T = T::from_bits((FRAC_PI_2 / STEP) as i32);
        assert_eq!(val(math.tan(right)), 100.0, "{name}");
        assert_eq!(val(math.tan(fx(-val(right)))), -100.0, "{name}");
    }

    /// Outside the band, documented as a cosine below 0.001, the result is the
    /// quotient. 66 steps, or 0.001007, is the first such cosine.
    fn check_tan_at_the_edge_of_the_band<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        let right = (FRAC_PI_2 / STEP) as i32;
        let mut found = 0;
        for bits in right - 200..right {
            let x = T::from_bits(bits);
            if val(math.cos(x)) == 66.0 * STEP {
                found += 1;
                let want = val(math.sin(x)) / (66.0 * STEP);
                close(name, val(math.tan(x)), want, STEP);
            }
        }
        assert!(found > 0, "{name}: no such cosine");
    }

    /// The Taylor polynomial is documented as off by less than 1e-7, and the
    /// result is rounded to nearest: half a step more.
    #[test]
    fn fixed_point_sine_is_rounded_to_nearest() {
        fn check<T: Fixed>(math: &dyn MathBackend<T>) {
            let limit = STEP / 2.0 + 2.0e-7;
            let half_turn = (PI / STEP) as i32;
            for bits in (-half_turn..=half_turn).step_by(7) {
                let x = T::from_bits(bits);
                close("sin", val(math.sin(x)), val(x).sin(), limit);
                close("cos", val(math.cos(x)), val(x).cos(), limit);
            }
        }
        check(&FixedPointBackend);
    }

    fn check_degrees_and_radians<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        for degrees in [-32_768.0, -180.0, -1.0, 0.0, 1.0, 90.0, 360.0, 30_000.0f64] {
            let want = degrees.to_radians();
            let got = val(math.to_radians(fx(degrees)));
            close(name, got, want, want.abs() * 1.0e-5 + 2.0 * STEP);
        }
        for radians in [-500.0, -PI, -1.0, 0.0, 1.0, PI, 500.0] {
            let x: T = fx(radians);
            let want = val(x).to_degrees();
            let got = val(math.to_degrees(x));
            close(name, got, want, want.abs() * 1.0e-5 + 2.0 * STEP);
        }
        // 34 377 degrees do not fit.
        assert_eq!(val(math.to_degrees(fx(600.0))), MAX, "{name}");
        assert_eq!(val(math.to_degrees(fx(-600.0))), -32_768.0, "{name}");
    }

    /// Coarse, as `super::atan2_in_every_quadrant`.
    fn check_atan2<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        for degrees in -180..=180 {
            let a = f64::from(degrees).to_radians();
            for r in [1.0, 100.0, 30_000.0] {
                let (y, x): (T, T) = (fx(r * a.sin()), fx(r * a.cos()));
                let got = val(math.atan2(y, x));
                let want = val(y).atan2(val(x));
                // Either end of the turn on the negative x axis.
                let error = (got - want).abs();
                let error = error.min((error - 2.0 * PI).abs());
                assert!(
                    error <= 0.075,
                    "{name} atan2({y:?}, {x:?}) = {got}, not {want}"
                );
            }
        }
        // The quotient does not fit, but the direction is plain.
        for (y, x) in [(1.0, STEP), (1.0, -STEP), (-1.0, STEP), (-1.0, -STEP)] {
            let got = val(math.atan2(fx(y * 30_000.0), fx(x)));
            close(name, got, y * FRAC_PI_2, 1.0e-4);
        }
        let zero = fx(0.0);
        for (y, want) in [(1.0, FRAC_PI_2), (-1.0, -FRAC_PI_2), (0.0, 0.0)] {
            close(name, val(math.atan2(fx(y), zero)), want, 1.0e-4);
        }
    }

    /// Documented: exact for integer powers the type can hold.
    fn check_integer_powers_are_exact<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        for (x, y, want) in [
            (3.0, 0.0, 1.0),
            (2.0, 14.0, 16_384.0),
            (10.0, 4.0, 10_000.0),
            (181.0, 2.0, 32_761.0),
            (1.5, 3.0, 3.375),
            (2.0, -3.0, 0.125),
            (0.25, -7.0, 16_384.0),
            (-2.0, 3.0, -8.0),
            (-2.0, 4.0, 16.0),
            (-2.0, 15.0, -32_768.0),
            (-0.5, -3.0, -8.0),
            (0.0, 2.0, 0.0),
            (0.0, 0.5, 0.0),
        ] {
            assert_eq!(val(math.pow(fx(x), fx(y))), want, "{name} pow({x}, {y})");
        }
    }

    /// Documented: otherwise within one step plus 0.00001 % up to an exponent
    /// of 8, 0 without a real result, and saturating.
    fn check_other_powers<T: Fixed>(name: &str, math: &dyn MathBackend<T>) {
        for x in [0.01, 0.1, 0.7, 1.1, 3.0, 7.0, 10.0, 100.0, 1000.0] {
            for eighths in -64..=64 {
                let (x, y): (T, T) = (fx(x), fx(f64::from(eighths) / 8.0));
                let want = val(x).powf(val(y)).min(MAX);
                close(name, val(math.pow(x, y)), want, STEP + want * 1.0e-7);
            }
        }
        for y in [-1.5, -0.5, 0.5, 2.5] {
            assert_eq!(val(math.pow(fx(-2.0), fx(y))), 0.0, "{name} pow(-2, {y})");
        }
        for (x, y, want) in [
            (0.0, -1.0, MAX),
            (0.0, -0.5, MAX),
            (STEP, -1.0, MAX),
            (STEP, -2.0, MAX),
            (1000.0, 2.0, MAX),
            (1000.0, 20.5, MAX),
            (-1000.0, 3.0, -32_768.0),
            (1000.0, -20.5, 0.0),
        ] {
            assert_eq!(val(math.pow(fx(x), fx(y))), want, "{name} pow({x}, {y})");
        }
    }

    /// Powers that are not exact are documented as rounded to nearest.
    fn check_inexact_powers_are_rounded_to_nearest<T: Fixed>(
        name: &str,
        math: &dyn MathBackend<T>,
    ) {
        for i in 2..200 {
            let x = f64::from(i);
            for y in [0.5, -0.5, -1.0] {
                let got = val(math.pow(fx(x), fx(y))) / STEP;
                // The error before the rounding is far below 0.01 steps here.
                let want = x.powf(y) / STEP;
                assert!(
                    (got - want).abs() <= 0.51,
                    "{name} pow({x}, {y}): {got} {want}"
                );
            }
        }
    }
}
