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

/// `tan` near a right angle. Not under micromath, which is not ours to change.
#[cfg(not(feature = "floating-point"))]
mod tan_near_a_right_angle {
    use super::*;
    use core::f64::consts::FRAC_PI_2;

    /// The largest magnitude `tan` is documented to return.
    #[cfg(feature = "libm-math")]
    const BOUND: f64 = f64::INFINITY;
    #[cfg(all(feature = "fixed-point", not(feature = "libm-math")))]
    const BOUND: f64 = 1000.0;
    #[cfg(all(
        feature = "cordic-math",
        not(any(feature = "libm-math", feature = "fixed-point"))
    ))]
    const BOUND: f64 = 1000.0;
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    const BOUND: f64 = 100.0;

    /// Count the wrong signs and the results over the bound.
    fn check(what: &str, angles: impl Iterator<Item = Number>) {
        let (mut total, mut wrong, mut over, mut first) = (0u32, 0u32, 0u32, String::new());
        for x in angles {
            let (got, want) = (exact(Math::tan(x)), exact(x).tan());
            total += 1;
            let bad_sign = got == 0.0 || (got > 0.0) != (want > 0.0);
            let bad_size = got.abs() > BOUND;
            wrong += u32::from(bad_sign);
            over += u32::from(bad_size);
            if (bad_sign || bad_size) && first.is_empty() {
                first = format!("tan({}) = {got}, should be {want:.1}", exact(x));
            }
        }
        println!(
            "{} tan, {what}: {wrong} wrong signs, {over} over the bound of {total}; {first}",
            LIMIT.0
        );
        assert!(total > 0 && wrong == 0 && over == 0, "{what}: {first}");
    }

    /// The values of `Number` on both sides of `angle`, `steps` on each.
    fn around(angle: f64, steps: i32) -> impl Iterator<Item = Number> {
        (1 - steps..=steps).map(move |i| {
            #[cfg(all(feature = "fixed-point", not(feature = "libm-math")))]
            return Number::from_bits((angle * 65536.0).floor() as i32 + i);
            #[cfg(all(
                feature = "integer-math",
                not(any(
                    feature = "libm-math",
                    feature = "fixed-point",
                    feature = "cordic-math"
                ))
            ))]
            return (angle * 1000.0).floor() as i32 + i;
            #[cfg(any(
                feature = "libm-math",
                all(feature = "cordic-math", not(feature = "fixed-point"))
            ))]
            {
                // `nearest` may lie on either side of `angle`.
                let nearest = angle.abs() as f32;
                let below = nearest.to_bits() - u32::from(f64::from(nearest) > angle.abs());
                let magnitude = f32::from_bits((below as i64 + i64::from(i)) as u32);
                if angle < 0.0 {
                    -magnitude
                } else {
                    magnitude
                }
            }
        })
    }

    #[test]
    fn at_90_and_270_degrees() {
        // Every value within 0.02 radians under fixed-point and integer-math,
        // the 2000 nearest on each side for the f32 backends.
        #[cfg(all(feature = "fixed-point", not(feature = "libm-math")))]
        let steps = 1311;
        #[cfg(all(
            feature = "integer-math",
            not(any(
                feature = "libm-math",
                feature = "fixed-point",
                feature = "cordic-math"
            ))
        ))]
        let steps = 20;
        #[cfg(any(
            feature = "libm-math",
            all(feature = "cordic-math", not(feature = "fixed-point"))
        ))]
        let steps = 2000;
        check(
            "90 and 270 degrees",
            [1.0, 3.0, -1.0, -3.0]
                .into_iter()
                .flat_map(|n| around(n * FRAC_PI_2, steps)),
        );
    }

    /// The nearest values on each side of every right angle the type reaches.
    /// For `f32`, of every 101st one below 2^24, above which neighbouring values
    /// are more than a radian apart.
    #[test]
    fn at_every_right_angle() {
        #[cfg(all(feature = "fixed-point", not(feature = "libm-math")))]
        let (range, stride) = (32_767.0, 1);
        #[cfg(all(
            feature = "integer-math",
            not(any(
                feature = "libm-math",
                feature = "fixed-point",
                feature = "cordic-math"
            ))
        ))]
        let (range, stride) = (2_147_483.0, 1);
        #[cfg(any(
            feature = "libm-math",
            all(feature = "cordic-math", not(feature = "fixed-point"))
        ))]
        let (range, stride) = (16_000_000.0, 101);
        let poles = (range / FRAC_PI_2) as u64 / 2;
        check(
            "every right angle",
            (0..poles).step_by(stride).flat_map(|k| {
                let pole = (2 * k + 1) as f64 * FRAC_PI_2;
                around(pole, 1).chain(around(-pole, 1))
            }),
        );
    }

    /// The `I16F16` `tan` of `CordicBackend`, which `Math` does not reach when
    /// `Number` is `f32`.
    #[cfg(feature = "cordic-math")]
    #[test]
    fn cordic_i16f16() {
        use embedded_charts::math::{traits::MathBackend, CordicBackend};
        use fixed::types::I16F16;

        for k in 0..10_000 {
            let pole = f64::from(2 * k + 1) * FRAC_PI_2;
            for sign in [-1.0, 1.0] {
                let below = (sign * pole * 65536.0).floor() as i32;
                for x in [below, below + 1].map(I16F16::from_bits) {
                    let got: I16F16 = MathBackend::<I16F16>::tan(&CordicBackend, x);
                    let want = x.to_num::<f64>().tan();
                    assert!((got > 0) == (want > 0.0), "tan({x}) = {got}");
                }
            }
        }
    }
}
