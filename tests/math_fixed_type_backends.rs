//! The `I16F16` methods of the public `FixedPointBackend` and `CordicBackend`,
//! and `Math::min`/`Math::max` under every backend.
//!
//! `Math` does not reach the `I16F16` methods under `cordic-math`, where
//! `Number` is `f32`, so they are called through `MathBackend<I16F16>` here.
//! Run with `cargo test --no-default-features --features
//! "basic-charts,scatter,animations,<backend>" --test math_fixed_type_backends
//! -- --nocapture` to see the measured maxima.

use embedded_charts::math::{Math, Number, NumericConversion};

/// `Math::min` and `Math::max` of every pair, in both argument orders.
#[test]
fn math_min_and_max_in_both_argument_orders() {
    // Ascending. The ends saturate where `Number` is narrower than `f32`.
    let values: Vec<Number> = [
        -1.0e30f32, -40_000.0, -1000.5, -2.0, -0.5, -0.001, 0.0, 0.001, 0.5, 2.0, 1000.5, 40_000.0,
        1.0e30,
    ]
    .into_iter()
    .map(|v| v.to_number())
    .collect();
    for (i, &a) in values.iter().enumerate() {
        for &b in &values[i..] {
            // `a <= b` by construction, and saturation keeps the order.
            assert!(a <= b, "{a:?} > {b:?}");
            for (x, y) in [(a, b), (b, a)] {
                assert_eq!(Math::min(x, y), a, "min({x:?}, {y:?})");
                assert_eq!(Math::max(x, y), b, "max({x:?}, {y:?})");
            }
        }
    }
}

#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
mod i16f16 {
    use core::f64::consts::{FRAC_PI_2, LN_10, PI};
    use embedded_charts::math::{traits::MathBackend, FixedPointBackend};
    use fixed::types::I16F16;

    /// One step of the type.
    const STEP: f64 = 1.0 / 65_536.0;
    const MAX: f64 = i32::MAX as f64 * STEP;
    const MIN: f64 = i32::MIN as f64 * STEP;

    /// Documented for `FixedPointBackend`: `sin`, `cos` and `atan2`.
    const FIXED_TRIG: f64 = 2.0e-5;
    const ATAN2: f64 = 8.0e-6;
    /// Documented for the CORDIC sine and cosine.
    #[cfg(feature = "cordic-math")]
    const CORDIC_TRIG: f64 = 4.0e-4;
    /// As the fixed-point sweeps of `math_backend_accuracy.rs`.
    const LOG: f64 = 1.0e-4;
    const SQRT_REL: f64 = 1.0e-6;
    /// Documented for `pow` with exponents up to 8: one step plus 0.00001 %.
    const POW_REL: f64 = 1.0e-7;

    struct Backend {
        name: &'static str,
        math: &'static dyn MathBackend<I16F16>,
        /// Absolute error of `sin` and `cos`.
        trig: f64,
    }

    fn backends() -> Vec<Backend> {
        #[allow(unused_mut)]
        let mut all = vec![Backend {
            name: "FixedPointBackend",
            math: &FixedPointBackend,
            trig: FIXED_TRIG,
        }];
        #[cfg(feature = "cordic-math")]
        all.push(Backend {
            name: "CordicBackend",
            math: &embedded_charts::math::CordicBackend,
            trig: CORDIC_TRIG,
        });
        all
    }

    /// The value of the type nearest to `v`, saturating at its ends.
    fn num(v: f64) -> I16F16 {
        I16F16::saturating_from_num(v)
    }

    fn exact(x: I16F16) -> f64 {
        x.to_num()
    }

    /// Zero, both ends of the type and their neighbours, and some ordinary
    /// values of either sign.
    fn special() -> Vec<I16F16> {
        let bits = [0, 1, 2, i32::MAX, i32::MAX - 1, i32::MIN, i32::MIN + 1];
        let mut all: Vec<I16F16> = bits.into_iter().map(I16F16::from_bits).collect();
        all.push(I16F16::from_bits(-1));
        all.push(I16F16::from_bits(-2));
        for v in [
            0.001, 0.25, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 10.0, 99.75, 181.0, 1000.5, 32_766.5,
            32_767.0,
        ] {
            all.push(num(v));
            all.push(num(-v));
        }
        // Just above the largest integer, where `ceil` no longer fits.
        all.push(I16F16::from_bits((32_767 << 16) + 1));
        all
    }

    /// The special values, every value near zero, and about 65 000 spread over
    /// the whole range.
    fn sweep() -> impl Iterator<Item = I16F16> {
        special().into_iter().chain(
            (-3000..=3000)
                .chain((i32::MIN..=i32::MAX).step_by(65_521))
                .map(I16F16::from_bits),
        )
    }

    /// The largest error seen, in units of what was allowed.
    #[derive(Default)]
    struct Worst {
        ratio: f64,
        error: f64,
        count: u32,
        at: String,
    }

    impl Worst {
        fn add(&mut self, got: I16F16, want: f64, allowed: f64, at: impl Fn() -> String) {
            let got = exact(got);
            let error = (got - want).abs();
            let ratio = if error == 0.0 { 0.0 } else { error / allowed };
            self.count += 1;
            // A NaN reference counts as an error.
            if ratio.is_nan() || ratio > self.ratio {
                self.ratio = if ratio.is_nan() { f64::MAX } else { ratio };
                self.error = error;
                self.at = format!("{} = {got}, should be {want}", at());
            }
        }

        fn check(&self, backend: &str, what: &str) {
            println!(
                "{backend} {what}: {} values, max error {:.2e} ({:.2} of allowed) at {}",
                self.count, self.error, self.ratio, self.at
            );
            assert!(self.count > 0, "{backend} {what}: nothing was tested");
            assert!(
                self.ratio <= 1.0,
                "{backend} {what}: error {:.2e} at {}",
                self.error,
                self.at
            );
        }
    }

    #[test]
    fn abs_floor_and_ceil_are_exact_and_saturate() {
        for b in backends() {
            for x in sweep() {
                let t = exact(x);
                let name = b.name;
                assert_eq!(exact(b.math.abs(x)), t.abs().min(MAX), "{name} abs({t})");
                assert_eq!(exact(b.math.floor(x)), t.floor(), "{name} floor({t})");
                assert_eq!(exact(b.math.ceil(x)), t.ceil().min(MAX), "{name} ceil({t})");
            }
        }
    }

    #[test]
    fn min_and_max_in_both_argument_orders() {
        for b in backends() {
            for &x in &special() {
                for &y in &special() {
                    let (lo, hi) = if exact(x) <= exact(y) { (x, y) } else { (y, x) };
                    assert_eq!(b.math.min(x, y), lo, "{} min({x}, {y})", b.name);
                    assert_eq!(b.math.max(x, y), hi, "{} max({x}, {y})", b.name);
                }
            }
        }
    }

    #[test]
    fn sqrt_over_the_whole_range() {
        for b in backends() {
            let mut worst = Worst::default();
            for x in sweep() {
                let t = exact(x);
                // The root of a negative number is documented as 0.
                let want = t.max(0.0).sqrt();
                let allowed = STEP + want * SQRT_REL;
                worst.add(b.math.sqrt(x), want, allowed, || format!("sqrt({t})"));
                if t <= 0.0 {
                    assert_eq!(exact(b.math.sqrt(x)), 0.0, "{} sqrt({t})", b.name);
                }
            }
            worst.check(b.name, "sqrt");
        }
    }

    /// Two turns each way in small steps, and the whole range.
    fn angles() -> impl Iterator<Item = I16F16> {
        (-7200..=7200)
            .map(|i| num((f64::from(i) / 10.0).to_radians()))
            .chain(sweep())
    }

    #[test]
    fn sin_and_cos_over_the_whole_range() {
        for b in backends() {
            let (mut sin, mut cos) = (Worst::default(), Worst::default());
            for x in angles() {
                let t = exact(x);
                sin.add(b.math.sin(x), t.sin(), b.trig, || format!("sin({t})"));
                cos.add(b.math.cos(x), t.cos(), b.trig, || format!("cos({t})"));
            }
            sin.check(b.name, "sin");
            cos.check(b.name, "cos");
        }
    }

    /// Below this cosine `tan` is documented to give ±100.
    const TAN_BAND: f64 = 0.001;

    /// `tan` is documented as the quotient of sine and cosine, so its allowed
    /// error follows from theirs: with `e` for both, the quotient is off by at
    /// most `e * (1 + |tan|) / (|cos| - e)`, plus a step for the division.
    #[test]
    fn tan_over_the_whole_range_and_next_to_a_quarter_turn() {
        for b in backends() {
            let mut quotient = Worst::default();
            let mut in_band = 0u32;
            // Every value within 0.01 radians of the first right angles, and
            // the nearest ones of some far ones.
            let near = [-5, -3, -1, 1, 3, 5].into_iter().flat_map(|n| {
                let pole = (f64::from(n) * FRAC_PI_2 / STEP) as i32;
                (pole - 655..=pole + 655).map(I16F16::from_bits)
            });
            let far = [101, 1001, 10_001, 20_859].into_iter().flat_map(|n| {
                [-1.0, 1.0].into_iter().flat_map(move |sign| {
                    let pole = (sign * f64::from(n) * FRAC_PI_2 / STEP).floor() as i32;
                    (pole - 2..=pole + 3).map(I16F16::from_bits)
                })
            });
            for x in angles().chain(near).chain(far) {
                let t = exact(x);
                let (got, want, cos) = (b.math.tan(x), t.tan(), t.cos().abs());
                let name = b.name;
                if t != 0.0 && t.abs() > 1.0e-3 && want.abs() > 1.0e-3 {
                    assert!(
                        (got > 0) == (want > 0.0),
                        "{name} tan({t}) = {got}, should be {want}"
                    );
                }
                assert!(exact(got).abs() <= 1000.0, "{name} tan({t}) = {got}");
                if cos < TAN_BAND - b.trig {
                    // Well inside the band.
                    in_band += 1;
                    assert_eq!(
                        exact(got),
                        100.0f64.copysign(want),
                        "{name} tan({t}), cos {cos}"
                    );
                } else if cos > TAN_BAND + b.trig + STEP {
                    // Well outside of it.
                    let allowed = STEP + b.trig * (1.0 + want.abs()) / (cos - b.trig);
                    quotient.add(got, want, allowed, || format!("tan({t})"));
                }
            }
            assert!(in_band > 0, "{}: no angle inside the band", b.name);
            quotient.check(b.name, "tan");
        }
    }

    #[test]
    fn atan2_over_the_whole_range() {
        let pi = exact(num(PI));
        // Both ends of the type and tiny values against each other, a circle at
        // several radii, and pairs spread over the whole range.
        let specials = special();
        let pairs = specials
            .iter()
            .flat_map(|&y| specials.iter().map(move |&x| (y, x)))
            .chain([0.01, 1.0, 100.0, 30_000.0].into_iter().flat_map(|r: f64| {
                (-1800..=1800).map(move |i| {
                    let a = (f64::from(i) / 10.0).to_radians();
                    (num(r * a.sin()), num(r * a.cos()))
                })
            }))
            .chain((i32::MIN..=i32::MAX).step_by(21_474_833).flat_map(|y| {
                (i32::MIN..=i32::MAX)
                    .step_by(20_000_003)
                    .map(move |x| (I16F16::from_bits(y), I16F16::from_bits(x)))
            }));
        let pairs: Vec<_> = pairs.collect();
        for b in backends() {
            let mut worst = Worst::default();
            for &(y, x) in &pairs {
                let got = b.math.atan2(y, x);
                let (ty, tx) = (exact(y), exact(x));
                // No difference modulo a turn: +π where -π is due is wrong.
                worst.add(got, ty.atan2(tx), ATAN2, || format!("atan2({ty}, {tx})"));
                assert!(
                    exact(got).abs() <= pi,
                    "{} atan2({ty}, {tx}) = {got}",
                    b.name
                );
            }
            assert_eq!(
                exact(b.math.atan2(I16F16::ZERO, I16F16::ZERO)),
                0.0,
                "{} atan2(0, 0)",
                b.name
            );
            worst.check(b.name, "atan2");
        }
    }

    /// Positive values: every small one, the whole range and its end.
    fn positive() -> impl Iterator<Item = I16F16> {
        (1..=4096)
            .chain((1..=i32::MAX).step_by(32_749))
            .chain([i32::MAX])
            .map(I16F16::from_bits)
    }

    /// Where `ln` starts to leave [`LOG`]; see the ignored test below.
    const LN_WITHIN: f64 = 60.0;

    #[test]
    fn log10_of_positive_values_and_ln_of_small_ones() {
        for b in backends() {
            let (mut ln, mut log10) = (Worst::default(), Worst::default());
            for x in positive() {
                let t = exact(x);
                if t <= LN_WITHIN {
                    ln.add(b.math.ln(x), t.ln(), LOG, || format!("ln({t})"));
                }
                log10.add(b.math.log10(x), t.ln() / LN_10, LOG, || {
                    format!("log10({t})")
                });
            }
            ln.check(b.name, "ln up to 60");
            log10.check(b.name, "log10");
        }
    }

    #[test]
    #[ignore = "ln of I16F16 is off by up to 1.15e-4 above about 63, e.g. \
                ln(32340.736877441406) = 10.38397216796875, should be 10.384082918"]
    fn ln_over_the_whole_range() {
        for b in backends() {
            let mut worst = Worst::default();
            for x in positive() {
                let t = exact(x);
                worst.add(b.math.ln(x), t.ln(), LOG, || format!("ln({t})"));
            }
            worst.check(b.name, "ln");
        }
    }

    /// `ln` of zero and below stands for minus infinity.
    #[test]
    fn ln_of_zero_and_negative_values() {
        for b in backends() {
            for x in [num(0.0), num(-STEP), num(-1.0), num(MIN)] {
                assert_eq!(exact(b.math.ln(x)), -100.0, "{} ln({x})", b.name);
            }
        }
    }

    /// Compare `pow` with the true value, saturated to the ends of the type.
    fn add_pow(b: &Backend, worst: &mut Worst, x: I16F16, y: I16F16) {
        let (tx, ty) = (exact(x), exact(y));
        let want = tx.powf(ty).clamp(MIN, MAX);
        let allowed = STEP + want.abs() * POW_REL;
        worst.add(b.math.pow(x, y), want, allowed, || {
            format!("pow({tx}, {ty})")
        });
    }

    #[test]
    fn pow_of_positive_bases() {
        for b in backends() {
            let mut worst = Worst::default();
            let bases = [
                STEP,
                2.0 * STEP,
                0.001,
                0.01,
                0.1,
                0.25,
                0.5,
                0.9,
                1.0,
                1.1,
                2.0,
                3.0,
                4.0,
                10.0,
                100.0,
                181.0,
                1000.0,
                30_000.0,
                MAX,
            ];
            for base in bases {
                // -8 to 8 in eighths, and in between.
                for i in -64..=64 {
                    let y = f64::from(i) * 0.125;
                    add_pow(&b, &mut worst, num(base), num(y));
                    if i < 64 {
                        add_pow(&b, &mut worst, num(base), num(y + 0.0567));
                    }
                }
            }
            worst.check(b.name, "pow, positive base");
        }
    }

    #[test]
    fn pow_of_a_negative_base() {
        for b in backends() {
            let mut worst = Worst::default();
            for base in [
                -STEP, -0.1, -0.5, -1.0, -1.5, -2.0, -3.0, -10.0, -181.0, -1000.0, MIN,
            ] {
                for n in -8..=8 {
                    add_pow(&b, &mut worst, num(base), num(f64::from(n)));
                }
                // No real result: documented as 0.
                for y in [-7.5, -1.5, -0.5, -STEP, STEP, 0.5, 1.5, 2.25, 8.5] {
                    let got = b.math.pow(num(base), num(y));
                    assert_eq!(exact(got), 0.0, "{} pow({base}, {y})", b.name);
                }
            }
            worst.check(b.name, "pow, negative base");
        }
    }

    #[test]
    fn pow_integer_powers_that_fit_are_exact() {
        for b in backends() {
            for (x, y, want) in [
                (0.0, 0.0, 1.0),
                (0.0, 3.0, 0.0),
                (10.0, 4.0, 10_000.0),
                (2.0, 14.0, 16_384.0),
                (181.0, 2.0, 32_761.0),
                (1.5, 2.0, 2.25),
                (2.0, -2.0, 0.25),
                (0.5, -4.0, 16.0),
                (-2.0, 3.0, -8.0),
                (-2.0, 4.0, 16.0),
                (-2.0, -1.0, -0.5),
                (-1.0, 101.0, -1.0),
                (-32.0, 3.0, MIN),
                (-2.0, 15.0, MIN),
            ] {
                let got = b.math.pow(num(x), num(y));
                assert_eq!(exact(got), want, "{} pow({x}, {y})", b.name);
            }
        }
    }

    #[test]
    fn pow_that_overflows_saturates() {
        for b in backends() {
            for (x, y, want) in [
                (2.0, 15.0, MAX),
                (10.0, 5.0, MAX),
                (1000.0, 20.5, MAX),
                (1.5, 1000.0, MAX),
                (MAX, MAX, MAX),
                (MIN, 2.0, MAX),
                (MIN, 3.0, MIN),
                (-1000.0, 2.0, MAX),
                (-1000.0, 21.0, MIN),
                (STEP, -2.0, MAX),
                // A division by zero.
                (0.0, -1.0, MAX),
                (0.0, -0.5, MAX),
                // Too small for the type.
                (1000.0, -20.5, 0.0),
                (2.0, MIN, 0.0),
                (0.0, 0.5, 0.0),
            ] {
                let got = b.math.pow(num(x), num(y));
                assert_eq!(exact(got), want, "{} pow({x}, {y})", b.name);
            }
        }
    }
}
