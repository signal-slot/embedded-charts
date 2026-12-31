//! Robustness properties for two interpolation helpers:
//! `TimestampedPoint::interpolate` (feature `animations`) and
//! `ColorInterpolation::gradient` (feature `color-support`).
//!
//! Nothing here draws, so there is no viewport assertion: every property asserts
//! "no panic" plus what the doc comments promise.
//!
//! Neither helper depends on the math backend, so only the features are gated.

mod robustness_support;

#[cfg(feature = "animations")]
mod timestamped_point {
    use super::robustness_support::adversarial_f32;
    use embedded_charts::data::{Interpolatable, TimestampedPoint};
    use proptest::prelude::*;

    /// Any factor, with the ends of 0.0 to 1.0 and what lies around them.
    fn factor() -> impl Strategy<Value = f32> {
        prop_oneof![
            1 => Just(f32::NAN),
            1 => Just(f32::INFINITY),
            1 => Just(f32::NEG_INFINITY),
            1 => Just(f32::MAX),
            1 => Just(f32::MIN),
            1 => Just(-1.0f32),
            2 => Just(0.0f32),
            1 => Just(-0.0f32),
            2 => Just(1.0f32),
            1 => Just(1.0f32 + f32::EPSILON),
            1 => Just(2.0f32),
            4 => 0.0f32..=1.0,
            4 => adversarial_f32(),
        ]
    }

    /// The two ends of one coordinate, often equal.
    fn ends() -> impl Strategy<Value = (f32, f32)> {
        prop_oneof![
            3 => (adversarial_f32(), adversarial_f32()),
            1 => adversarial_f32().prop_map(|v| (v, v)),
            1 => Just((f32::MIN, f32::MAX)),
            1 => Just((f32::MAX, f32::MIN)),
        ]
    }

    fn interpolate(timestamp: (f32, f32), value: (f32, f32), t: f32) -> [f32; 2] {
        let from = TimestampedPoint::new(timestamp.0, value.0);
        let to = TimestampedPoint::new(timestamp.1, value.1);
        let point = from.interpolate(&to, t);
        [point.timestamp, point.value]
    }

    proptest! {
        /// No input panics, and each coordinate keeps the documented promises.
        #[test]
        fn any_input(timestamp in ends(), value in ends(), t in factor()) {
            let got = interpolate(timestamp, value, t);
            for (got, (a, b)) in got.into_iter().zip([timestamp, value]) {
                if t == 0.0 {
                    prop_assert_eq!(got.to_bits(), a.to_bits());
                } else if t == 1.0 {
                    prop_assert_eq!(got.to_bits(), b.to_bits());
                } else if t.is_nan() {
                    prop_assert!(got.is_nan(), "{}", got);
                } else if t > 0.0 && t < 1.0 && a.is_finite() && b.is_finite() {
                    prop_assert!(
                        got >= a.min(b) && got <= a.max(b),
                        "from {:e} to {:e} at {:e} gave {:e}", a, b, t, got
                    );
                }
            }
        }

        /// Moderate ends: 0 is the start, 1 the end, and every factor, also one
        /// outside 0.0 to 1.0, follows the straight line through them.
        #[test]
        fn moderate_input(
            timestamp in (-1.0e6f32..1.0e6, -1.0e6f32..1.0e6),
            value in (-1.0e6f32..1.0e6, -1.0e6f32..1.0e6),
            t in prop_oneof![Just(0.0f32), Just(1.0f32), 0.0f32..=1.0, -4.0f32..4.0],
        ) {
            let got = interpolate(timestamp, value, t);
            for (got, (a, b)) in got.into_iter().zip([timestamp, value]) {
                let (a64, b64) = (f64::from(a), f64::from(b));
                let line = a64 + (b64 - a64) * f64::from(t);
                prop_assert!(
                    (f64::from(got) - line).abs() <= 2.0,
                    "from {} to {} at {} gave {}", a, b, t, got
                );
                if t == 0.0 {
                    prop_assert_eq!(got, a);
                }
                if t == 1.0 {
                    prop_assert_eq!(got, b);
                }
                if (0.0..=1.0).contains(&t) {
                    prop_assert!(got >= a.min(b) && got <= a.max(b), "{}", got);
                }
            }
        }
    }
}

#[cfg(feature = "color-support")]
mod gradient {
    use embedded_charts::style::ColorInterpolation;
    use embedded_graphics::pixelcolor::{raw::RawU16, Rgb565, RgbColor};
    use proptest::collection::vec;
    use proptest::prelude::*;

    /// The documented limit on the number of entries.
    const CAPACITY: usize = 256;

    fn colour() -> impl Strategy<Value = Rgb565> {
        any::<u16>().prop_map(|v| Rgb565::from(RawU16::new(v)))
    }

    /// 0, 1, 2 and many colours, also more than the result holds.
    fn colours() -> impl Strategy<Value = Vec<Rgb565>> {
        prop_oneof![
            1 => Just(Vec::new()),
            2 => vec(colour(), 1),
            2 => vec(colour(), 2),
            3 => vec(colour(), 3..16),
            1 => vec(colour(), 250..600),
            // All the same colour.
            2 => (colour(), 1usize..600).prop_map(|(c, n)| vec![c; n]),
        ]
    }

    fn steps() -> impl Strategy<Value = usize> {
        prop_oneof![
            Just(0usize),
            Just(1),
            Just(2),
            Just(3),
            Just(CAPACITY - 1),
            Just(CAPACITY),
            Just(CAPACITY + 1),
            Just(usize::MAX),
            0usize..600,
            any::<usize>(),
        ]
    }

    fn channels(c: Rgb565) -> [u8; 3] {
        [c.r(), c.g(), c.b()]
    }

    fn check(colours: &[Rgb565], steps: usize) {
        let got = <Rgb565 as ColorInterpolation<Rgb565>>::gradient(colours, steps);

        let (Some(&first), Some(&last)) = (colours.first(), colours.last()) else {
            assert!(got.is_empty());
            return;
        };
        assert_eq!(got.len(), steps.min(CAPACITY));
        if got.is_empty() {
            return;
        }
        assert_eq!(got[0], first);
        if got.len() > 1 {
            assert_eq!(got[got.len() - 1], last);
        }

        // No entry leaves the range of the colours, channel by channel. So
        // equal colours give that colour, and two give entries between them.
        for &entry in &got {
            for (i, value) in channels(entry).into_iter().enumerate() {
                let all = colours.iter().map(|&c| channels(c)[i]);
                let low = all.clone().min().unwrap();
                let high = all.max().unwrap();
                assert!((low..=high).contains(&value), "{entry:?} of {colours:?}");
            }
        }
    }

    #[test]
    fn small_and_full_sizes() {
        let lists: [&[Rgb565]; 6] = [
            &[],
            &[Rgb565::RED],
            &[Rgb565::BLACK, Rgb565::WHITE],
            &[Rgb565::WHITE, Rgb565::BLACK],
            &[Rgb565::GREEN, Rgb565::GREEN],
            &[Rgb565::BLUE; 300],
        ];
        for colours in lists {
            for steps in [0, 1, 2, 3, 255, 256, 257, usize::MAX] {
                check(colours, steps);
            }
        }
    }

    proptest! {
        #[test]
        fn any_colours_and_steps(colours in colours(), steps in steps()) {
            check(&colours, steps);
        }
    }
}
