//! Accuracy and range of `Point2D::distance_to`.
//!
//! The backends that take a square root (`floating-point`, `libm-math`) must
//! give the Euclidean distance for every pair of finite points, including
//! those whose squared deltas overflow or underflow `f32`. The other backends
//! give the documented Manhattan distance; for them only the absence of panics
//! on special values is checked here. Public API only; no allocation.

use embedded_charts::data::Point2D;

fn distance(from: (f32, f32), to: (f32, f32)) -> f32 {
    Point2D::new(from.0, from.1).distance_to(&Point2D::new(to.0, to.1))
}

const SPECIAL: [f32; 9] = [
    f32::NAN,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::MAX,
    f32::MIN,
    f32::MIN_POSITIVE,
    0.0,
    -0.0,
    1.0,
];

#[test]
fn special_values_do_not_panic() {
    for ax in SPECIAL {
        for ay in SPECIAL {
            for bx in SPECIAL {
                for by in SPECIAL {
                    let d = distance((ax, ay), (bx, by));
                    assert!(d.is_nan() || d >= 0.0, "negative distance {d}");
                }
            }
        }
    }
}

#[cfg(any(feature = "floating-point", feature = "libm-math"))]
mod euclidean {
    use super::{distance, SPECIAL};

    /// The relative error each square root promises.
    #[cfg(feature = "floating-point")]
    const TOLERANCE: f64 = 0.001;
    #[cfg(not(feature = "floating-point"))]
    const TOLERANCE: f64 = 2e-7;

    const SAMPLES: u32 = 400_000;

    /// Deterministic xorshift generator.
    struct Rng(u32);

    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 17;
            self.0 ^= self.0 << 5;
            self.0
        }

        /// A finite `f32` of either sign with a binary exponent in
        /// `exponent - 12 ..= exponent`.
        fn float(&mut self, exponent: i32) -> f32 {
            let bits = self.next();
            let e = (exponent - (self.next() % 13) as i32 + 127) as u32;
            f32::from_bits((bits & 0x807f_ffff) | (e << 23))
        }
    }

    /// Check one pair and return the relative error against `f64` arithmetic.
    fn check(a: (f32, f32), b: (f32, f32)) -> f64 {
        let got = distance(a, b);
        let larger = (a.0 - b.0).abs().max((a.1 - b.1).abs());
        assert!(
            got >= larger,
            "{a:?}-{b:?}: {got} is below the larger delta {larger}"
        );
        assert_eq!(got, distance(b, a), "{a:?}-{b:?}: not symmetric");
        let exact = (f64::from(a.0) - f64::from(b.0)).hypot(f64::from(a.1) - f64::from(b.1));
        if exact == 0.0 {
            assert_eq!(got, 0.0, "{a:?}-{b:?}");
            return 0.0;
        }
        let error = (f64::from(got) - exact).abs() / exact;
        assert!(
            error <= TOLERANCE,
            "{a:?}-{b:?}: {got} instead of {exact}, relative error {error:e}"
        );
        error
    }

    #[test]
    fn large_random_sample() {
        let mut rng = Rng(0x9e37_79b9);
        let mut worst = 0.0f64;
        for i in 0..SAMPLES {
            // Every magnitude whose squares may or may not fit in `f32`.
            let exponent = (i % 236) as i32 - 110;
            let a = (rng.float(exponent), rng.float(exponent));
            let b = (rng.float(exponent), rng.float(exponent));
            worst = worst.max(check(a, b));
        }
        println!("maximum relative error, random points: {worst:e}");
    }

    #[test]
    fn every_delta_ratio() {
        // The error of a scaled square root depends on the ratio of the deltas.
        let mut worst = 0.0f64;
        for i in 0..=SAMPLES {
            let ratio = i as f32 / SAMPLES as f32;
            worst = worst.max(check((0.0, 0.0), (1.0, ratio)));
            worst = worst.max(check((0.0, 0.0), (-ratio * 7.0, 7.0)));
        }
        println!("maximum relative error, ratio sweep: {worst:e}");
    }

    #[test]
    fn a_point_is_at_distance_zero_from_itself() {
        for x in SPECIAL {
            for y in SPECIAL {
                if x.is_nan() || y.is_nan() {
                    continue;
                }
                let d = distance((x, y), (x, y));
                assert_eq!(d.to_bits(), 0.0f32.to_bits(), "({x}, {y}): {d}");
            }
        }
        assert_eq!(distance((3.0, 4.0), (3.0, 4.0)), 0.0);
        assert_eq!(distance((0.0, -0.0), (-0.0, 0.0)), 0.0);
    }

    #[test]
    fn squares_that_overflow_or_underflow() {
        check((0.0, 0.0), (3e20, 4e20));
        check((-3e20, 0.0), (0.0, -4e20));
        check((0.0, 0.0), (2e38, 2e38));
        check((0.0, 0.0), (3e-30, 4e-30));
        check((1e-22, 0.0), (0.0, 1e-22));
        assert_eq!(distance((0.0, 0.0), (f32::MAX, 0.0)), f32::MAX);
        assert_eq!(distance((0.0, f32::MAX), (0.0, 0.0)), f32::MAX);
        assert_eq!(distance((0.0, 0.0), (f32::MAX, 1.0)), f32::MAX);
    }

    #[test]
    fn distance_beyond_f32_is_infinite() {
        assert_eq!(distance((0.0, 0.0), (3e38, 3e38)), f32::INFINITY);
        // Here a delta itself is already out of range.
        assert_eq!(distance((f32::MIN, 0.0), (f32::MAX, 0.0)), f32::INFINITY);
    }

    #[test]
    fn infinite_and_nan_inputs() {
        const INF: f32 = f32::INFINITY;
        const NAN: f32 = f32::NAN;
        // An infinite delta wins, even over a NaN in the other axis.
        assert_eq!(distance((INF, 0.0), (0.0, 0.0)), INF);
        assert_eq!(distance((0.0, 0.0), (0.0, -INF)), INF);
        assert_eq!(distance((INF, 0.0), (-INF, 0.0)), INF);
        assert_eq!(distance((INF, NAN), (0.0, 0.0)), INF);
        assert_eq!(distance((0.0, 0.0), (NAN, -INF)), INF);
        // Otherwise NaN, also for `inf - inf` between unequal points.
        assert!(distance((NAN, 0.0), (0.0, 0.0)).is_nan());
        assert!(distance((0.0, 0.0), (0.0, NAN)).is_nan());
        assert!(distance((NAN, NAN), (NAN, NAN)).is_nan());
        assert!(distance((INF, 0.0), (INF, 3.0)).is_nan());
    }
}
