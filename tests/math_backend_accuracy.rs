//! How far `Math` is from the true value, under whichever backend is active.
//!
//! Every function is compared with `f64` maths over a sweep of arguments; the
//! reference uses the argument the backend really received, so the rounding of
//! `to_number` is not counted as an error of the function. Run one backend with
//! `cargo test --no-default-features --features "basic-charts,scatter,animations,<backend>"
//! --test math_backend_accuracy -- --nocapture` to see the measured maxima.

// The no-backend fallback has only stubs for most of these functions.
#![cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]

use embedded_charts::math::{Math, Number, NumericConversion};

/// What the active backend promises.
struct Limits {
    name: &'static str,
    /// Largest magnitude `Number` holds that these tests use.
    range: f64,
    /// Absolute error of `sin` and `cos`.
    trig: f64,
    /// Relative error of `pow`, on top of [`Limits::unit`].
    pow_rel: f64,
    /// Relative error of `sqrt`, on top of [`Limits::unit`].
    sqrt_rel: f64,
    /// Absolute error of `ln` and `log10`.
    log: f64,
    /// Absolute rounding error of a result: the resolution of `Number`.
    unit: f64,
}

/// micromath: fast approximations.
#[cfg(feature = "floating-point")]
const LIMITS: Limits = Limits {
    name: "floating-point",
    range: 1.0e9,
    trig: 0.002,
    pow_rel: 0.02,
    sqrt_rel: 0.07,
    log: 0.002,
    unit: 1.0e-6,
};

#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
const LIMITS: Limits = Limits {
    name: "libm-math",
    range: 1.0e9,
    trig: 1.0e-6,
    pow_rel: 1.0e-6,
    sqrt_rel: 1.0e-6,
    log: 2.0e-6,
    unit: 1.0e-6,
};

#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
const LIMITS: Limits = Limits {
    name: "fixed-point",
    range: 32_767.0,
    trig: 2.0e-5,
    pow_rel: 1.0e-6,
    sqrt_rel: 1.0e-6,
    log: 1.0e-4,
    unit: 1.6e-5,
};

#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
const LIMITS: Limits = Limits {
    name: "cordic-math",
    range: 1.0e9,
    trig: 4.0e-4,
    pow_rel: 1.0e-6,
    sqrt_rel: 1.0e-6,
    log: 2.0e-6,
    unit: 1.0e-6,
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
const LIMITS: Limits = Limits {
    name: "integer-math",
    range: 2_147_483.0,
    trig: 0.001,
    pow_rel: 1.0e-6,
    sqrt_rel: 1.0e-6,
    log: 0.001,
    unit: 0.001,
};

fn num(v: f64) -> Number {
    (v as f32).to_number()
}

/// The exact value of a `Number` (`f32::from_number` would round it).
fn exact(n: Number) -> f64 {
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    return n.to_num();
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    return f64::from(n) / 1000.0;
    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        all(feature = "cordic-math", not(feature = "fixed-point"))
    ))]
    f64::from(n)
}

/// The largest error seen in a sweep, in units of what was allowed.
#[derive(Default)]
struct Worst {
    ratio: f64,
    error: f64,
    at: String,
}

impl Worst {
    fn add(&mut self, got: f64, want: f64, allowed: f64, at: impl Fn() -> String) {
        let error = (got - want).abs();
        let ratio = error / allowed;
        // A NaN result counts as an error.
        if ratio.is_nan() || ratio > self.ratio {
            *self = Worst {
                ratio: if ratio.is_nan() { f64::MAX } else { ratio },
                error,
                at: format!("{} = {got}, should be {want}", at()),
            };
        }
    }
}

/// Print every maximum, then fail if one is over its limit.
fn check(results: &[(&str, Worst)]) {
    for (what, worst) in results {
        println!(
            "{} {what}: max error {:.2e} at {}",
            LIMITS.name, worst.error, worst.at
        );
    }
    for (what, worst) in results {
        assert!(
            worst.ratio <= 1.0,
            "{} {what}: error {:.2e} at {}",
            LIMITS.name,
            worst.error,
            worst.at
        );
    }
}

/// `values` that the active `Number` can hold.
fn in_range(values: &[f64]) -> impl Iterator<Item = f64> + '_ {
    values
        .iter()
        .copied()
        .filter(|v| v.abs() <= LIMITS.range * 1.000_001)
}

#[test]
fn sin_and_cos_are_close_all_around_the_circle() {
    let (mut sin, mut cos) = (Worst::default(), Worst::default());
    // Two turns each way, in steps of 0.1 degrees.
    for i in -7200..=7200 {
        let x = num((f64::from(i) / 10.0).to_radians());
        let t = exact(x);
        sin.add(exact(Math::sin(x)), t.sin(), LIMITS.trig, || {
            format!("sin({t})")
        });
        cos.add(exact(Math::cos(x)), t.cos(), LIMITS.trig, || {
            format!("cos({t})")
        });
    }
    check(&[("sin", sin), ("cos", cos)]);
}

/// Whole turns must not add up to an error. micromath loses accuracy here and
/// is not ours to fix.
#[cfg(not(feature = "floating-point"))]
#[test]
fn sin_and_cos_are_close_for_large_angles() {
    let (mut sin, mut cos) = (Worst::default(), Worst::default());
    for base in in_range(&[1.0e3, 3.0e4, 1.0e5, 2.0e6, 1.6e7]) {
        for i in 0..200 {
            for sign in [-1.0, 1.0] {
                let x = num(sign * (base + f64::from(i) * 0.37));
                let t = exact(x);
                let allowed = LIMITS.trig + 1.0e-3;
                sin.add(exact(Math::sin(x)), t.sin(), allowed, || {
                    format!("sin({t})")
                });
                cos.add(exact(Math::cos(x)), t.cos(), allowed, || {
                    format!("cos({t})")
                });
            }
        }
    }
    check(&[("sin, large angles", sin), ("cos, large angles", cos)]);
}

#[test]
fn quarter_turns() {
    use core::f64::consts::{FRAC_PI_2, PI};
    // An angle is itself rounded to the resolution of `Number`.
    let allowed = LIMITS.trig + LIMITS.unit;
    for (angle, sin, cos) in [
        (0.0, 0.0, 1.0),
        (FRAC_PI_2, 1.0, 0.0),
        (PI, 0.0, -1.0),
        (-FRAC_PI_2, -1.0, 0.0),
        (-PI, 0.0, -1.0),
        (3.0 * FRAC_PI_2, -1.0, 0.0),
    ] {
        let x = num(angle);
        let (s, c) = (exact(Math::sin(x)), exact(Math::cos(x)));
        assert!((s - sin).abs() <= allowed, "sin({angle}) = {s}");
        assert!((c - cos).abs() <= allowed, "cos({angle}) = {c}");
    }
}

/// The audit's gauge needle: centre (160, 120), radius 100, computed as the
/// gauge does it.
#[test]
fn needle_tip_is_within_a_pixel() {
    let radius = 100.0f32.to_number();
    for degrees in 0..=360 {
        let angle = f64::from(degrees).to_radians();
        let a = num(angle);
        let tip = |unit: Number| {
            (f32::from_number(radius) * f32::from_number(unit)) as i32 // rounds as the gauge does
        };
        let (x, y) = (160 + tip(Math::cos(a)), 120 + tip(Math::sin(a)));
        let (tx, ty) = (160.0 + 100.0 * angle.cos(), 120.0 + 100.0 * angle.sin());
        assert!(
            (f64::from(x) - tx).abs() <= 1.2 && (f64::from(y) - ty).abs() <= 1.2,
            "{degrees} degrees: tip at ({x}, {y}), should be ({tx:.1}, {ty:.1})"
        );
    }
}

/// The same needle, really drawn: its far end at 90 and 180 degrees is within a
/// pixel of where it belongs.
#[cfg(feature = "gauge")]
#[test]
fn drawn_needle_ends_where_it_should() {
    use embedded_charts::chart::{
        traits::{Chart, ChartConfig},
        GaugeChart, GaugeType, NeedleShape,
    };
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

    /// Remembers the needle pixel farthest from the centre.
    struct FarEnd(Point);
    impl OriginDimensions for FarEnd {
        fn size(&self) -> Size {
            Size::new(320, 240)
        }
    }
    impl DrawTarget for FarEnd {
        type Color = Rgb565;
        type Error = core::convert::Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), Self::Error> {
            let from_centre = |p: Point| (p.x - 160).pow(2) + (p.y - 120).pow(2);
            for Pixel(p, c) in pixels {
                if c == Rgb565::BLUE && from_centre(p) > from_centre(self.0) {
                    self.0 = p;
                }
            }
            Ok(())
        }
    }

    let chart = GaugeChart::<Rgb565>::builder()
        .gauge_type(GaugeType::FullCircle)
        .radius(100)
        .needle_style(NeedleShape::Line, Rgb565::BLUE, 1.0, 1)
        .build()
        .unwrap();
    for (value, x, y) in [(25.0, 160, 220), (50.0, 60, 120)] {
        let mut data = StaticDataSeries::<Point2D, 1>::new();
        data.push(Point2D::new(0.0, value)).unwrap();
        let mut end = FarEnd(Point::new(160, 120));
        let area = Rectangle::new(Point::zero(), end.size());
        chart
            .draw(&data, &ChartConfig::default(), area, &mut end)
            .unwrap();
        assert!(
            (end.0.x - x).abs() <= 1 && (end.0.y - y).abs() <= 1,
            "needle for {value} ends at {:?}, should be ({x}, {y})",
            end.0
        );
    }
}

/// Twelve pie slices of 30 degrees: each edge direction must be right.
#[test]
fn thirty_degree_slices_are_thirty_degrees() {
    let direction = |i: i32| {
        let a = num(f64::from(i * 30).to_radians());
        exact(Math::sin(a)).atan2(exact(Math::cos(a))).to_degrees()
    };
    for i in 0..12 {
        let sweep = (direction(i + 1) - direction(i)).rem_euclid(360.0);
        assert!((sweep - 30.0).abs() < 0.3, "slice {i} spans {sweep}");
    }
}

#[test]
fn pow_handles_fractional_exponents() {
    let mut worst = Worst::default();
    let bases = [
        0.01, 0.1, 0.25, 0.5, 0.9, 1.0, 1.1, 2.0, 3.0, 4.0, 10.0, 100.0, 1000.0, 30_000.0, 1.0e6,
    ];
    for base in in_range(&bases) {
        for i in -40..=40 {
            let (x, y) = (num(base), num(f64::from(i) * 0.125));
            let (tx, ty) = (exact(x), exact(y));
            let want = tx.powf(ty);
            // Results the type cannot hold are tested below; micromath's error
            // grows with the size of the exponent.
            if want > LIMITS.range {
                continue;
            }
            let allowed = LIMITS.unit + want * LIMITS.pow_rel * (1.0 + (ty * tx.ln()).abs());
            worst.add(exact(Math::pow(x, y)), want, allowed, || {
                format!("pow({tx}, {ty})")
            });
        }
    }
    check(&[("pow", worst)]);
}

#[test]
fn pow_known_values() {
    for (x, y, want) in [
        (4.0, 0.5, 2.0),
        (2.0, -0.5, core::f64::consts::FRAC_1_SQRT_2),
        (2.0, 0.5, core::f64::consts::SQRT_2),
        (9.0, 1.5, 27.0),
        (100.0, -0.5, 0.1),
    ] {
        let got = exact(Math::pow(num(x), num(y)));
        let allowed = LIMITS.unit + want * LIMITS.pow_rel * 4.0;
        assert!((got - want).abs() <= allowed, "pow({x}, {y}) = {got}");
    }
}

/// Integer powers that `Number` can hold are exact, not just close.
#[test]
fn integer_powers_are_exact() {
    for (x, y, want) in [
        (10.0, 0.0, 1.0),
        (10.0, 1.0, 10.0),
        (10.0, 2.0, 100.0),
        (10.0, 3.0, 1000.0),
        (10.0, 4.0, 10_000.0),
        (2.0, 14.0, 16_384.0),
        (181.0, 2.0, 32_761.0),
        (1.5, 2.0, 2.25),
        (0.5, 3.0, 0.125),
        (2.0, -2.0, 0.25),
        (0.5, -4.0, 16.0),
        (-2.0, 3.0, -8.0),
        (-2.0, 4.0, 16.0),
        (-2.0, -1.0, -0.5),
        (-1.0, 101.0, -1.0),
        (0.0, 3.0, 0.0),
    ] {
        assert_eq!(exact(Math::pow(num(x), num(y))), want, "pow({x}, {y})");
    }
}

/// Neither rounding in a long multiplication chain nor in the reciprocal of a
/// small power may show in the result.
#[test]
fn integer_powers_that_do_not_fit_exactly_are_close() {
    let mut worst = Worst::default();
    for (x, y) in [
        (1.01, 100.0),
        (1.1, 40.0),
        (0.9, -60.0),
        (0.1, -4.0),
        (0.02, -2.0),
        (0.003, -1.0),
        (0.9, 20.0),
        (10.0, -1.0),
        (10.0, -3.0),
    ] {
        let (x, y) = (num(x), num(y));
        let want = exact(x).powf(exact(y));
        let allowed = LIMITS.unit + want * (LIMITS.pow_rel * 10.0);
        worst.add(exact(Math::pow(x, y)), want, allowed, || {
            format!("pow({}, {})", exact(x), exact(y))
        });
    }
    check(&[("pow, integer exponents", worst)]);
}

/// The documented results outside the domain; micromath and libm follow IEEE
/// 754 instead.
#[cfg(not(any(feature = "floating-point", feature = "libm-math")))]
#[test]
fn pow_outside_its_domain() {
    // A negative base with a fractional exponent has no real result.
    for (x, y) in [(-4.0, 0.5), (-2.0, 1.5), (-2.0, -0.5)] {
        assert_eq!(exact(Math::pow(num(x), num(y))), 0.0, "pow({x}, {y})");
    }
    assert_eq!(exact(Math::pow(num(0.0), num(0.5))), 0.0);
    // Too large, or a division by zero: the largest value.
    let top = LIMITS.range * 0.999;
    assert!(exact(Math::pow(num(0.0), num(-0.5))) >= top);
    assert!(exact(Math::pow(num(0.0), num(-1.0))) >= top);
    assert!(exact(Math::pow(num(1000.0), num(20.5))) >= top);
    assert!(exact(Math::pow(num(-1000.0), num(21.0))) <= -top);
    // Too small: zero.
    assert_eq!(exact(Math::pow(num(1000.0), num(-20.5))), 0.0);
}

#[test]
fn abs_floor_ceil_sqrt_over_the_whole_range() {
    let values = [
        0.0,
        0.25,
        1.0,
        1.5,
        2.5,
        99.75,
        1000.5,
        32_000.5,
        32_766.5,
        40_000.0,
        40_000.5,
        65_536.0,
        100_000.0,
        1_000_000.5,
        2_000_000.0,
        1.0e9,
    ];
    let mut sqrt = Worst::default();
    for v in in_range(&values) {
        for x in [num(v), num(-v)] {
            let t = exact(x);
            assert_eq!(exact(Math::abs(x)), t.abs(), "abs({t})");
            assert_eq!(exact(Math::floor(x)), t.floor(), "floor({t})");
            assert_eq!(exact(Math::ceil(x)), t.ceil(), "ceil({t})");
        }
        let x = num(v);
        let want = exact(x).sqrt();
        let allowed = LIMITS.unit + want * LIMITS.sqrt_rel;
        sqrt.add(exact(Math::sqrt(x)), want, allowed, || {
            format!("sqrt({})", exact(x))
        });
    }
    check(&[("sqrt", sqrt)]);
}

#[test]
fn logarithms_over_the_whole_range() {
    let (mut ln, mut log10) = (Worst::default(), Worst::default());
    for decade in -3..=9 {
        for m in [1.0, 1.3, 2.0, 3.7, 5.0, 9.9] {
            let v = m * 10f64.powi(decade);
            if v > LIMITS.range {
                continue;
            }
            let x = num(v);
            let t = exact(x);
            ln.add(exact(Math::ln(x)), t.ln(), LIMITS.log, || {
                format!("ln({t})")
            });
            log10.add(exact(Math::log10(x)), t.log10(), LIMITS.log, || {
                format!("log10({t})")
            });
        }
    }
    check(&[("ln", ln), ("log10", log10)]);
}

/// `Number` is `f32` under `cordic-math`: large and tiny values are held, so
/// the functions must work on them.
#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
#[test]
fn cordic_f32_functions_do_not_saturate() {
    assert_eq!(Math::abs(-40_000.0), 40_000.0);
    assert_eq!(Math::abs(f32::MIN), f32::MAX);
    assert_eq!(Math::floor(-1.0e-6), -1.0);
    assert_eq!(Math::ceil(1.0e-6), 1.0);
    assert_eq!(Math::floor(f32::INFINITY), f32::INFINITY);
    assert_eq!(Math::sqrt(1.0e10), 1.0e5);
    assert_eq!(Math::sqrt(f32::INFINITY), f32::INFINITY);
    assert_eq!(Math::sqrt(-4.0), 0.0);
    assert!((Math::sqrt(1.0e-10) - 1.0e-5).abs() < 1.0e-11);
    assert_eq!(Math::pow(10.0, 9.0), 1.0e9);
    assert_eq!(Math::pow(2.0, -20.0), 1.0 / 1_048_576.0);
    assert_eq!(Math::pow(-1.0, 1.0e9), 1.0);
    assert_eq!(Math::pow(10.0, 60.5), f32::INFINITY);
    // Exact decades, so that `floor(log10(x))` is the decade.
    for k in -6..=10 {
        assert_eq!(Math::log10(10f32.powi(k)), k as f32);
    }
    // The ratio decides the angle, not whether both values fit I16F16.
    for (y, x) in [(1.0e6, 4.0e6), (1.0e-6, 4.0e-6), (-3.0e9, 3.0e10)] {
        let (got, want) = (Math::atan2(y, x), (y as f64 / x as f64).atan() as f32);
        assert!((got - want).abs() < 1.0e-3, "atan2({y}, {x}) = {got}");
    }
    for f in [Math::abs, Math::floor, Math::ceil, Math::sqrt, Math::ln] {
        assert!(f(f32::NAN).is_nan());
    }
    assert!(Math::pow(f32::NAN, 2.0).is_nan() && Math::sin(f32::NAN).is_nan());
}
