//! The no-backend fallback must give real `f32` results: with none of
//! `floating-point`, `libm-math`, `fixed-point`, `integer-math` or
//! `cordic-math` enabled, `Math` is compared with the `std` functions.
//!
//! The whole file is empty when any backend is enabled.
//!
//! Run with
//! `cargo test --no-default-features --features line,pie --test no_backend_math`.

#![cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
)))]

use embedded_charts::math::Math;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// Absolute error allowed for `sin`, `cos` and `atan2`: a few `f32` steps,
/// far inside the 0.001 the charts need. The measured errors in the rustdoc of
/// `FallbackBackend` are below it.
const TRIG_TOL: f32 = 5.0e-7;

/// `count + 1` evenly spaced values from `lo` to `hi`.
fn range(lo: f32, hi: f32, count: u32) -> impl Iterator<Item = f32> {
    (0..=count).map(move |i| lo + (hi - lo) * (i as f32 / count as f32))
}

#[track_caller]
fn close(name: &str, input: impl core::fmt::Debug, got: f32, want: f32, tol: f32) {
    assert!(
        (got - want).abs() <= tol,
        "{name}({input:?}) = {got}, std gives {want} (tolerance {tol})"
    );
}

#[test]
fn floor_and_ceil_are_exact() {
    for x in range(-1000.0, 1000.0, 16_000)
        .chain([-1.5, -0.5, -0.0, 0.5, 8_388_607.5, -8_388_607.5])
        .chain([1.0e10, -1.0e10, f32::MAX, f32::MIN])
    {
        assert_eq!(Math::floor(x), x.floor(), "floor({x})");
        assert_eq!(Math::ceil(x), x.ceil(), "ceil({x})");
    }
    for x in [f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(Math::floor(x), x);
        assert_eq!(Math::ceil(x), x);
    }
}

#[test]
fn sqrt_matches_std() {
    for x in range(0.0, 10.0, 10_000)
        .chain(range(10.0, 1.0e6, 10_000))
        .chain([1.0e-45, 1.0e-40, f32::MIN_POSITIVE, 1.0e30, f32::MAX])
    {
        close("sqrt", x, Math::sqrt(x), x.sqrt(), x.sqrt() * 2.0e-7);
    }
    assert_eq!(Math::sqrt(f32::INFINITY), f32::INFINITY);
    for x in [-1.0e-45, -1.0, -4.0, f32::MIN, f32::NEG_INFINITY] {
        assert_eq!(Math::sqrt(x), 0.0, "sqrt({x})");
    }
}

#[test]
fn pow_matches_std() {
    for x in range(0.01, 20.0, 200) {
        for y in range(-4.0, 4.0, 64) {
            let want = x.powf(y);
            close("pow", (x, y), Math::pow(x, y), want, want * 3.0e-6);
        }
    }
    // Negative bases are defined for integer exponents only.
    for y in -5..=5 {
        let want = (-1.5f32).powi(y);
        let got = Math::pow(-1.5, y as f32);
        close("pow", (-1.5, y), got, want, want.abs() * 3.0e-6);
    }
    assert!(Math::pow(-8.0, 0.5).is_nan());
    assert_eq!(Math::pow(2.0, 0.0), 1.0);
    assert_eq!(Math::pow(0.0, 2.0), 0.0);
}

#[test]
fn logarithms_match_std() {
    for x in range(0.001, 10.0, 10_000)
        .chain(range(10.0, 1.0e6, 10_000))
        .chain([1.0e-45, 1.0e-40, f32::MIN_POSITIVE, 1.0e30, f32::MAX])
    {
        let ln = x.ln();
        close("ln", x, Math::ln(x), ln, 4.0e-7 * ln.abs().max(1.0));
        let log = x.log10();
        close("log10", x, Math::log10(x), log, 4.0e-7 * log.abs().max(1.0));
    }
    // As the floating-point and libm backends do.
    for x in [0.0, -0.0] {
        assert_eq!(Math::ln(x), f32::NEG_INFINITY);
        assert_eq!(Math::log10(x), f32::NEG_INFINITY);
    }
    for x in [-1.0, f32::NEG_INFINITY] {
        assert!(Math::ln(x).is_nan());
        assert!(Math::log10(x).is_nan());
    }
}

/// Axis and tick code takes `floor(log10(x))`, so powers of ten must not
/// read one decade low.
#[test]
fn powers_of_ten_keep_their_decade() {
    for k in -37i32..=38 {
        let x: f32 = format!("1e{k}").parse().unwrap();
        assert_eq!(Math::floor(Math::log10(x)), k as f32, "decade of {x}");
    }
    for k in -6i32..=9 {
        let want = format!("1e{k}").parse::<f32>().unwrap();
        close(
            "pow",
            (10.0, k),
            Math::pow(10.0, k as f32),
            want,
            want * 2.0e-6,
        );
    }
}

#[test]
fn sin_and_cos_match_std() {
    for x in range(-100.0, 100.0, 400_000).chain([0.0, FRAC_PI_4, FRAC_PI_2, PI, -PI]) {
        close("sin", x, Math::sin(x), x.sin(), TRIG_TOL);
        close("cos", x, Math::cos(x), x.cos(), TRIG_TOL);
    }
}

#[test]
fn tan_matches_std() {
    for x in range(-100.0, 100.0, 400_000) {
        // Relative, since tan is unbounded next to its poles.
        let want = x.tan();
        close("tan", x, Math::tan(x), want, 1.0e-6 * want.abs().max(1.0));
    }
}

#[test]
fn atan2_matches_std() {
    // Around the circle at several radii.
    for radius in [1.0e-30f32, 0.5, 1.0, 100.0, 1.0e30] {
        for a in range(-PI, PI, 20_000) {
            let (y, x) = (radius * a.sin(), radius * a.cos());
            close("atan2", (y, x), Math::atan2(y, x), y.atan2(x), TRIG_TOL);
        }
    }
    // Axes, signed zeros and infinities.
    let special = [0.0, -0.0, 1.0, -1.0, f32::INFINITY, f32::NEG_INFINITY];
    for y in special {
        for x in special {
            let got = Math::atan2(y, x);
            close("atan2", (y, x), got, y.atan2(x), TRIG_TOL);
            assert_eq!(got.is_sign_negative(), y.is_sign_negative(), "{y} {x}");
        }
    }
}

#[test]
fn huge_and_non_finite_angles() {
    // An f32 this large cannot tell neighbouring turns apart, so only the
    // range is checked.
    for x in [1.0e4, -1.0e7, 1.0e10, -1.0e30, f32::MAX, f32::MIN] {
        assert!(Math::sin(x).abs() <= 1.0, "sin({x}) = {}", Math::sin(x));
        assert!(Math::cos(x).abs() <= 1.0, "cos({x}) = {}", Math::cos(x));
        let _ = Math::tan(x);
    }
    for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(Math::sin(x).is_nan());
        assert!(Math::cos(x).is_nan());
        assert!(Math::tan(x).is_nan());
    }
}

#[test]
fn nan_gives_nan() {
    let n = f32::NAN;
    for got in [
        Math::sqrt(n),
        Math::floor(n),
        Math::ceil(n),
        Math::pow(n, 2.0),
        Math::pow(2.0, n),
        Math::pow(0.0, n),
        Math::ln(n),
        Math::log10(n),
        Math::atan2(n, 1.0),
        Math::atan2(1.0, n),
    ] {
        assert!(got.is_nan(), "{got}");
    }
}

#[cfg(feature = "pie")]
mod pie {
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartBuilder},
            PieChart,
        },
        data::{point::Point2D, series::StaticDataSeries},
    };
    use embedded_graphics::{
        mock_display::MockDisplay,
        pixelcolor::{Rgb565, RgbColor},
        prelude::*,
        primitives::Rectangle,
    };

    #[test]
    fn equal_values_give_equal_slices() {
        let mut s = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..3 {
            s.push(Point2D::new(i as f32, 1.0)).unwrap();
        }
        let colors = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];
        let chart = PieChart::<Rgb565>::builder()
            .radius(20)
            .colors(&colors)
            .build()
            .unwrap();
        let mut d = MockDisplay::<Rgb565>::new();
        d.set_allow_overdraw(true);
        d.set_allow_out_of_bounds_drawing(true);
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
        chart.draw(&s, chart.config(), viewport, &mut d).unwrap();

        let counts = colors.map(|color| {
            Rectangle::new(Point::zero(), Size::new(64, 64))
                .points()
                .filter(|p| d.get_pixel(*p) == Some(color))
                .count()
        });
        let min = *counts.iter().min().unwrap();
        let max = *counts.iter().max().unwrap();
        assert!(min > 0, "slices: {counts:?}");
        assert!((max - min) * 100 <= min * 5, "slices: {counts:?}");
    }
}
