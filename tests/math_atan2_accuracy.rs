//! How far `Math::atan2` is from the true angle, under whichever backend is
//! active.
//!
//! The reference is `f64::atan2` of the values the backend really received. The
//! errors are plain differences, not differences modulo a whole turn: a result
//! of +π where -π is due counts as wrong. The one exception is micromath
//! (`floating-point`), which is not ours to change and answers +π for a tiny
//! negative y with a negative x. Run one backend with
//! `cargo test --no-default-features --features "basic-charts,scatter,animations,<backend>"
//! --test math_atan2_accuracy -- --nocapture` to see the measured maxima.

// The no-backend fallback has only a stub.
#![cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]

use embedded_charts::math::{Math, Number};

/// Name of the active backend and the largest error it promises, in radians.
#[cfg(feature = "floating-point")]
const LIMIT: (&str, f64) = ("floating-point", 0.004);

#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
const LIMIT: (&str, f64) = ("libm-math", 1.0e-6);

// One step of I16F16 is 0.000015.
#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
const LIMIT: (&str, f64) = ("fixed-point", 1.0e-5);

#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
const LIMIT: (&str, f64) = ("cordic-math", 3.0e-7);

// The result is rounded to thousandths, which alone is up to 0.0005.
#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
const LIMIT: (&str, f64) = ("integer-math", 0.000_501);

/// The exact value of a `Number`.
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

/// The `Number` nearest to `v`, saturating at the ends of the type.
fn num(v: f64) -> Number {
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    return Number::saturating_from_num(v);
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    return (v * 1000.0).round() as i32;
    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        all(feature = "cordic-math", not(feature = "fixed-point"))
    ))]
    {
        v as f32
    }
}

/// Positive magnitudes from the smallest to the largest the type holds, with
/// the most negative value's magnitude where it has one more.
fn magnitudes() -> Vec<f64> {
    #[allow(unused_mut)]
    let mut values = vec![0.001, 0.002, 0.003, 0.5, 1.0, 1.5, 3.0, 100.0, 1000.0];
    // micromath and libm are not ours to change; these are the values far from
    // the ends of `f32`, where the quotient y / x is still a normal number.
    #[cfg(any(feature = "floating-point", feature = "libm-math"))]
    values.extend([1.0e-18, 1.0e-9, 1.0e9, 1.0e18]);
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    values.extend([1.0 / 65536.0, 2.0 / 65536.0, 32_767.0, 32_768.0]);
    #[cfg(all(
        feature = "cordic-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point"
        ))
    ))]
    values.extend(
        [
            f32::from_bits(1), // the smallest subnormal
            f32::from_bits(5),
            f32::MIN_POSITIVE,
            1.0e-30,
            1.0e-6,
            40_000.0,
            1.0e30,
            f32::MAX,
        ]
        .map(f64::from),
    );
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    values.extend([2_147_483.647, 2_147_483.648]);
    values
}

/// The largest error seen over the given `(y, x)` pairs.
fn check(what: &str, points: impl Iterator<Item = (Number, Number)>) {
    let (mut worst, mut at) = (0.0, String::new());
    for (y, x) in points {
        let got = exact(Math::atan2(y, x));
        let (y, x) = (exact(y), exact(x));
        let want = y.atan2(x);
        #[allow(unused_mut)]
        let mut error = (got - want).abs();
        #[cfg(feature = "floating-point")]
        if error > core::f64::consts::PI {
            error = 2.0 * core::f64::consts::PI - error;
        }
        // micromath gives NaN at the origin, pinned below.
        #[cfg(feature = "floating-point")]
        if y == 0.0 && x == 0.0 {
            continue;
        }
        // A NaN result counts as an error.
        if error > worst || error.is_nan() {
            worst = error;
            at = format!("atan2({y:e}, {x:e}) = {got}, should be {want}");
        }
        if error.is_nan() {
            break;
        }
    }
    println!("{} {what}: max error {worst:.3e} at {at}", LIMIT.0);
    assert!(
        worst <= LIMIT.1,
        "{} {what}: error {worst:.3e} at {at}",
        LIMIT.0
    );
}

#[test]
fn all_around_the_circle() {
    // Every 0.01 degrees at several radii.
    check(
        "circle",
        [1.0, 3.0, 100.0, 10_000.0].into_iter().flat_map(|r: f64| {
            (-18_000..=18_000).map(move |i| {
                let a = (f64::from(i) / 100.0).to_radians();
                (num(r * a.sin()), num(r * a.cos()))
            })
        }),
    );
}

#[test]
fn on_the_axes() {
    check(
        "axes",
        magnitudes().into_iter().flat_map(|v| {
            let zero = num(0.0);
            [
                (zero, num(v)),
                (zero, num(-v)),
                (num(v), zero),
                (num(-v), zero),
            ]
        }),
    );
}

#[test]
fn at_the_origin_the_angle_is_as_documented() {
    let got = exact(Math::atan2(num(0.0), num(0.0)));
    #[cfg(feature = "floating-point")]
    assert!(got.is_nan(), "{got}");
    #[cfg(not(feature = "floating-point"))]
    assert_eq!(got, 0.0);
}

/// Every pair of magnitudes in every quadrant: tiny values, values at the ends
/// of the type, and y and x many orders of magnitude apart.
#[test]
fn very_different_magnitudes() {
    let values: Vec<f64> = magnitudes().into_iter().flat_map(|v| [v, -v]).collect();
    check(
        "magnitudes",
        values
            .iter()
            .flat_map(|&y| values.iter().map(move |&x| (num(y), num(x)))),
    );
}

/// The smallest inputs have few distinct ratios; take all of them.
#[test]
fn every_small_input() {
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    let step = 1.0 / 65536.0;
    #[cfg(not(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    )))]
    let step = 0.001;
    check(
        "small inputs",
        (-200..=200).flat_map(|y| {
            (-200..=200).map(move |x| (num(f64::from(y) * step), num(f64::from(x) * step)))
        }),
    );
}

/// Infinities behave as in IEEE 754, and NaN stays NaN.
#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
#[test]
fn cordic_non_finite_inputs() {
    let inf = f32::INFINITY;
    for y in [-inf, -1.0, 0.0, 1.0, inf] {
        for x in [-inf, -1.0, 0.0, 1.0, inf] {
            let (got, want) = (Math::atan2(y, x), f64::from(y).atan2(f64::from(x)) as f32);
            assert!((got - want).abs() < 3.0e-7, "atan2({y}, {x}) = {got}");
        }
    }
    assert!(Math::atan2(f32::NAN, 1.0).is_nan() && Math::atan2(1.0, f32::NAN).is_nan());
}
