//! Private `f32` helpers that work without `std`.
//!
//! `f32::floor`, `sqrt`, `log` and friends are inherent methods of `std` only.
//! This trait provides them on bare-metal targets for every math backend:
//! micromath with `floating-point`, libm with `libm-math`, and a small
//! core-only approximation otherwise. With `std` the inherent methods win.

#![allow(dead_code)]

/// `f32` operations that `core` does not provide.
pub(crate) trait F32Ops: Sized {
    fn floor(self) -> Self;
    fn ceil(self) -> Self;
    fn round(self) -> Self;
    fn sqrt(self) -> Self;
    fn log(self, base: Self) -> Self;
    fn log10(self) -> Self;
    fn powf(self, n: Self) -> Self;
}

#[cfg(feature = "floating-point")]
impl F32Ops for f32 {
    fn floor(self) -> f32 {
        micromath::F32Ext::floor(self)
    }
    fn ceil(self) -> f32 {
        micromath::F32Ext::ceil(self)
    }
    fn round(self) -> f32 {
        micromath::F32Ext::round(self)
    }
    fn sqrt(self) -> f32 {
        micromath::F32Ext::sqrt(self)
    }
    fn log(self, base: f32) -> f32 {
        micromath::F32Ext::log(self, base)
    }
    fn log10(self) -> f32 {
        micromath::F32Ext::log10(self)
    }
    fn powf(self, n: f32) -> f32 {
        micromath::F32Ext::powf(self, n)
    }
}

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
impl F32Ops for f32 {
    fn floor(self) -> f32 {
        libm::floorf(self)
    }
    fn ceil(self) -> f32 {
        libm::ceilf(self)
    }
    fn round(self) -> f32 {
        libm::roundf(self)
    }
    fn sqrt(self) -> f32 {
        libm::sqrtf(self)
    }
    fn log(self, base: f32) -> f32 {
        libm::logf(self) / libm::logf(base)
    }
    fn log10(self) -> f32 {
        libm::log10f(self)
    }
    fn powf(self, n: f32) -> f32 {
        libm::powf(self, n)
    }
}

#[cfg(not(any(feature = "floating-point", feature = "libm-math")))]
mod fallback {
    use super::F32Ops;

    const LN_2: f32 = core::f32::consts::LN_2;
    // Beyond 2^23 every f32 is already an integer.
    const INT_LIMIT: f32 = 8_388_608.0;

    pub(super) fn ln(x: f32) -> f32 {
        if x.is_nan() || x < 0.0 {
            return f32::NAN;
        }
        if x == 0.0 {
            return f32::NEG_INFINITY;
        }
        if x.is_infinite() {
            return x;
        }
        // x = m * 2^e with m in [sqrt(0.5), sqrt(2))
        let bits = x.to_bits();
        let mut e = ((bits >> 23) & 0xff) as i32 - 127;
        if e == -127 {
            // subnormal: scale up
            return ln(x * 16_777_216.0) - 24.0 * LN_2;
        }
        let mut m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
        if m > core::f32::consts::SQRT_2 {
            m *= 0.5;
            e += 1;
        }
        // ln(m) = 2 atanh(s), s = (m-1)/(m+1)
        let s = (m - 1.0) / (m + 1.0);
        let s2 = s * s;
        let series = 2.0 * s * (1.0 + s2 * (1.0 / 3.0 + s2 * (0.2 + s2 * (1.0 / 7.0 + s2 / 9.0))));
        series + e as f32 * LN_2
    }

    /// `e^x`. Results below `f32::MIN_POSITIVE` (`x` under about -87.3365),
    /// which std returns as subnormals, are 0.
    pub(super) fn exp(x: f32) -> f32 {
        if x.is_nan() {
            return x;
        }
        // Anything above ln(f32::MAX), about 88.72, overflows below.
        if x > 89.0 {
            return f32::INFINITY;
        }
        // ln(f32::MIN_POSITIVE): from here up `2^k` below is a normal number.
        if x < -87.336_55 {
            return 0.0;
        }
        let k = F32Ops::round(x / LN_2);
        let r = x - k * LN_2;
        let p = 1.0
            + r * (1.0
                + r * (0.5 + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r / 720.0)))));
        // k is -126..=128 here. 2^128 is not an f32, so apply it in two steps.
        let ki = k as i32;
        if ki > 127 {
            return p * 2.0 * f32::from_bits(254 << 23);
        }
        p * f32::from_bits(((ki + 127) as u32) << 23)
    }

    impl F32Ops for f32 {
        fn floor(self) -> f32 {
            if self.is_nan() || self.abs() >= INT_LIMIT {
                return self;
            }
            let t = self as i32 as f32;
            if t > self {
                t - 1.0
            } else {
                t
            }
        }
        fn ceil(self) -> f32 {
            if self.is_nan() || self.abs() >= INT_LIMIT {
                return self;
            }
            let t = self as i32 as f32;
            if t < self {
                t + 1.0
            } else {
                t
            }
        }
        fn round(self) -> f32 {
            if self.is_nan() || self.abs() >= INT_LIMIT {
                return self;
            }
            // Compare the fraction: `x + 0.5` itself can round up to the next
            // integer. Halfway cases go away from zero.
            let magnitude = self.abs();
            let mut t = F32Ops::floor(magnitude);
            if magnitude - t >= 0.5 {
                t += 1.0;
            }
            if self < 0.0 {
                -t
            } else {
                t
            }
        }
        fn sqrt(self) -> f32 {
            if self.is_nan() || self < 0.0 {
                return f32::NAN;
            }
            if self == 0.0 || self.is_infinite() {
                return self;
            }
            if self < f32::MIN_POSITIVE {
                // Subnormals are too small for the initial guess: scale by 2^24.
                return F32Ops::sqrt(self * 16_777_216.0) / 4096.0;
            }
            // Bit-trick initial guess, then Newton iterations.
            let mut y = f32::from_bits((self.to_bits() >> 1) + 0x1fbd_1df5);
            for _ in 0..4 {
                y = 0.5 * (y + self / y);
            }
            y
        }
        fn log(self, base: f32) -> f32 {
            ln(self) / ln(base)
        }
        fn log10(self) -> f32 {
            ln(self) / core::f32::consts::LN_10
        }
        fn powf(self, n: f32) -> f32 {
            if n == 0.0 || self == 1.0 {
                return 1.0;
            }
            // Only integral exponents are defined for negative bases. `floor`
            // leaves infinities and everything from 2^23 up unchanged.
            if self < 0.0 && n != F32Ops::floor(n) {
                return f32::NAN;
            }
            // ln(0) = -inf, so a zero base gives 0, inf or (for NaN) NaN.
            // Only -1 can be 1 here, and 1 to an infinite power is 1.
            let base = self.abs();
            let magnitude = if base == 1.0 { 1.0 } else { exp(n * ln(base)) };
            // Odd integers keep the sign of the base, -0.0 included. From 2^24
            // up every f32 is even.
            let odd = n.abs() < 2.0 * INT_LIMIT && n == F32Ops::floor(n) && (n as i32) & 1 != 0;
            if odd && self.is_sign_negative() {
                -magnitude
            } else {
                magnitude
            }
        }
    }
}

/// Tests that hold for the helpers of every build (micromath is approximate,
/// hence the 1 %).
#[cfg(test)]
mod tests {
    use super::F32Ops;

    #[track_caller]
    fn assert_within_one_percent(got: f32, expected: f32) {
        assert!(
            (got - expected).abs() <= expected.abs() * 0.01,
            "{got} instead of {expected}"
        );
    }

    #[test]
    fn ordinary_values() {
        assert_within_one_percent(F32Ops::floor(-2.5f32), -3.0);
        assert_within_one_percent(F32Ops::ceil(2.5f32), 3.0);
        assert_within_one_percent(F32Ops::round(6.6f32), 7.0);
        assert_within_one_percent(F32Ops::sqrt(16.0f32), 4.0);
        assert_within_one_percent(F32Ops::log(8.0f32, 2.0), 3.0);
        assert_within_one_percent(F32Ops::log10(1000.0f32), 3.0);
        assert_within_one_percent(F32Ops::powf(2.0f32, 5.0), 32.0);
    }
}

#[cfg(all(test, not(any(feature = "floating-point", feature = "libm-math"))))]
mod fallback_tests {
    extern crate std;

    use super::fallback::{exp, ln};
    use super::F32Ops;

    /// Every 10007th positive finite `f32`, subnormals included, and the
    /// largest one.
    fn positive_values() -> impl Iterator<Item = f32> {
        (1..f32::MAX.to_bits())
            .step_by(10_007)
            .map(f32::from_bits)
            .chain([f32::MAX])
    }

    #[track_caller]
    fn assert_relative(got: f32, expected: f64, tolerance: f64, input: (f32, f32)) {
        assert!(
            (f64::from(got) - expected).abs() <= expected.abs() * tolerance,
            "{input:?}: {got:e} instead of {expected:e}"
        );
    }

    #[test]
    fn sqrt_matches_f64_within_2e_7() {
        for x in positive_values() {
            assert_relative(F32Ops::sqrt(x), f64::from(x).sqrt(), 2e-7, (x, 0.0));
        }
    }

    #[test]
    fn ln_matches_f64_within_3e_7() {
        // The result is smallest, and relative errors show most, next to 1.
        let near_one =
            (-2000i32..=2000).map(|i| f32::from_bits(1.0f32.to_bits().wrapping_add_signed(i)));
        for x in positive_values().chain(near_one) {
            assert_relative(ln(x), f64::from(x).ln(), 3e-7, (x, 0.0));
        }
    }

    #[test]
    fn exp_matches_f64_within_5e_6() {
        // From the lower cut-off to just under ln(f32::MAX) = 88.7228.
        for i in -87_000..=88_722 {
            let x = i as f32 / 1000.0;
            assert_relative(exp(x), f64::from(x).exp(), 5e-6, (x, 0.0));
        }
    }

    #[test]
    fn powf_matches_f64_within_2e_5() {
        // The error grows with |y ln x|, so the results cover the whole range.
        for x in positive_values().step_by(97) {
            for i in -40..=40 {
                let y = i as f32 * 0.37;
                let expected = f64::from(x).powf(f64::from(y));
                if (2e-38..=3.4e38).contains(&expected) {
                    assert_relative(F32Ops::powf(x, y), expected, 2e-5, (x, y));
                }
            }
        }
    }

    #[test]
    fn sqrt_and_ln_of_zero_and_negative_numbers() {
        assert_eq!(F32Ops::sqrt(0.0), 0.0);
        assert!(F32Ops::sqrt(-1.0).is_nan());
        assert_eq!(ln(0.0), f32::NEG_INFINITY);
        assert!(ln(-1.0).is_nan());
    }

    #[test]
    fn powf_of_a_negative_base() {
        let close = |x: f32, y: f32, expected: f64| {
            assert_relative(F32Ops::powf(x, y), expected, 1e-6, (x, y));
        };
        close(-2.0, 2.0, 4.0);
        close(-2.0, 3.0, -8.0);
        close(-2.0, -1.0, -0.5);
        close(-2.0, -2.0, 0.25);
        assert!(F32Ops::powf(-8.0, 1.0 / 3.0).is_nan());
        assert!(F32Ops::powf(-2.0, -0.5).is_nan());
    }

    #[test]
    fn exp_at_the_ends_of_its_range() {
        // The last f32 below ln(f32::MAX) is finite, the next one is not.
        let last = f32::from_bits(0x42b1_7217);
        assert_relative(exp(last), f64::from(last).exp(), 5e-6, (last, 0.0));
        assert_eq!(exp(88.73), f32::INFINITY);
        assert_eq!(exp(1.0e30), f32::INFINITY);
        assert_eq!(exp(f32::INFINITY), f32::INFINITY);
        // Below the smallest subnormal the result is zero.
        assert_eq!(exp(-104.0), 0.0);
        assert_eq!(exp(-1.0e30), 0.0);
        assert_eq!(exp(f32::NEG_INFINITY), 0.0);
        assert!(exp(f32::NAN).is_nan());
    }

    /// `got` is what std returns: the same NaN, zero or infinity, sign
    /// included, or a finite value within 2e-5.
    #[track_caller]
    fn assert_like_std(x: f32, y: f32) {
        let got = F32Ops::powf(x, y);
        let std = f32::powf(x, y);
        let same = if std.is_nan() {
            got.is_nan()
        } else if std == 0.0 || std.is_infinite() {
            got.to_bits() == std.to_bits()
        } else {
            (got - std).abs() <= std.abs() * 2e-5
        };
        assert!(same, "powf({x:?}, {y:?}) = {got:?}, std gives {std:?}");
    }

    #[test]
    fn exp_keeps_every_normal_result() {
        // Each f32 from -87 down to the last one with a normal result.
        let mut x = -87.0f32;
        while f64::from(x).exp() >= f64::from(f32::MIN_POSITIVE) {
            assert_relative(exp(x), f64::from(x).exp(), 5e-6, (x, 0.0));
            x = f32::from_bits(x.to_bits() + 1);
        }
        assert!(x < -87.336);
    }

    #[test]
    fn exp_returns_zero_for_subnormal_results() {
        // std returns subnormals from here down to about -103.97.
        for x in [-87.336_56, -88.0, -100.0, -103.0] {
            assert!(f32::exp(x) > 0.0 && f32::exp(x) < f32::MIN_POSITIVE);
            assert_eq!(exp(x), 0.0, "exp({x})");
        }
    }

    #[test]
    fn powf_of_a_negative_base_with_a_huge_or_infinite_exponent() {
        // Around 2^23, where `floor` stops looking, and 2^24, from where on
        // every f32 is even.
        let exponents = [
            8_388_607.0,
            8_388_608.0,
            8_388_609.0,
            1.0e7,
            16_777_214.0,
            16_777_215.0,
            16_777_216.0,
            16_777_218.0,
            1.0e30,
            f32::MAX,
            f32::INFINITY,
        ];
        let next_to_one = [f32::from_bits(0x3f7f_ffff), f32::from_bits(0x3f80_0001)];
        for y in exponents {
            for x in [-1.0, -0.5, -2.0, f32::NEG_INFINITY] {
                assert_like_std(x, y);
                assert_like_std(x, -y);
            }
        }
        // Finite results other than 1: (1 - 2^-24)^(2^23) is about e^-0.5.
        for x in next_to_one {
            for y in [8_388_608.0, 8_388_609.0] {
                assert_like_std(-x, y);
                assert_like_std(-x, -y);
            }
        }
    }

    #[test]
    fn powf_of_a_signed_zero() {
        for x in [0.0, -0.0] {
            for y in [
                1.0,
                2.0,
                3.0,
                0.5,
                2.5,
                8_388_609.0,
                16_777_215.0,
                16_777_216.0,
                f32::INFINITY,
                f32::NAN,
            ] {
                assert_like_std(x, y);
                assert_like_std(x, -y);
            }
        }
    }

    #[test]
    fn powf_of_one_is_one() {
        for y in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.5, -3.0] {
            assert_eq!(F32Ops::powf(1.0, y), 1.0, "powf(1, {y})");
            assert_like_std(1.0, y);
        }
    }

    #[test]
    fn powf_of_special_values_matches_std() {
        let values = [
            0.0,
            0.5,
            1.0,
            2.0,
            3.0,
            8_388_607.0,
            8_388_608.0,
            8_388_609.0,
            16_777_215.0,
            16_777_216.0,
            f32::INFINITY,
            f32::NAN,
        ];
        for x in values.iter().flat_map(|&v| [v, -v]) {
            for y in values.iter().flat_map(|&v| [v, -v]) {
                // Known difference: std gives +inf or +0 for (-inf)^y with a
                // finite fraction y, this helper NaN.
                if x == f32::NEG_INFINITY && y.is_finite() && y != F32Ops::floor(y) {
                    continue;
                }
                assert_like_std(x, y);
            }
        }
    }

    #[test]
    fn non_finite_and_large_values_pass_through() {
        for v in [
            f32::INFINITY,
            f32::NEG_INFINITY,
            8_388_608.0,
            -1.0e10,
            3.0e38,
        ] {
            assert_eq!(F32Ops::floor(v), v);
            assert_eq!(F32Ops::ceil(v), v);
            assert_eq!(F32Ops::round(v), v);
        }
        assert!(F32Ops::floor(f32::NAN).is_nan());
        assert!(F32Ops::ceil(f32::NAN).is_nan());
        assert!(F32Ops::round(f32::NAN).is_nan());
    }

    #[test]
    fn small_values_are_rounded() {
        assert_eq!(F32Ops::floor(-1.5), -2.0);
        assert_eq!(F32Ops::ceil(1.5), 2.0);
        assert_eq!(F32Ops::round(2.5), 3.0);
        assert_eq!(F32Ops::round(-2.5), -3.0);
    }

    #[test]
    fn round_just_below_a_half_goes_to_zero() {
        // The largest f32 below 0.5: adding 0.5 to it rounds up to 1.0.
        assert_eq!(F32Ops::round(0.499_999_97), 0.0);
        assert_eq!(F32Ops::round(-0.499_999_97), 0.0);
        assert_eq!(F32Ops::round(0.5), 1.0);
        assert_eq!(F32Ops::round(-0.5), -1.0);
        // Odd integer whose sum with 0.5 is not representable.
        assert_eq!(F32Ops::round(8_388_607.5), 8_388_608.0);
        assert_eq!(F32Ops::round(-8_388_607.5), -8_388_608.0);
    }

    #[test]
    fn powf_reaches_the_top_of_the_f32_range() {
        let near_max = F32Ops::powf(10.0, 38.4);
        assert!((near_max / 2.511_886_4e38 - 1.0).abs() < 1e-4, "{near_max}");
        assert_eq!(F32Ops::powf(10.0, 39.0), f32::INFINITY);
    }

    #[test]
    fn sqrt_of_a_subnormal() {
        for x in [f32::from_bits(1), 1.0e-45, 1.0e-40, f32::MIN_POSITIVE / 2.0] {
            // Reference: squaring in f64 cannot underflow.
            let y = f64::from(F32Ops::sqrt(x));
            assert!(
                (y * y / f64::from(x) - 1.0).abs() < 1e-6,
                "sqrt({x:e}) = {y:e}"
            );
        }
    }
}
