//! Math backend implementations for different numeric types and feature configurations.

use super::traits::MathBackend;

/// Floating-point backend using micromath
#[cfg(feature = "floating-point")]
pub struct FloatingPointBackend;

#[cfg(feature = "floating-point")]
impl MathBackend<f32> for FloatingPointBackend {
    #[inline]
    fn sqrt(&self, x: f32) -> f32 {
        micromath::F32Ext::sqrt(x)
    }

    #[inline]
    fn abs(&self, x: f32) -> f32 {
        if x < 0.0 {
            -x
        } else {
            x
        }
    }

    #[inline]
    fn min(&self, a: f32, b: f32) -> f32 {
        if a < b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn max(&self, a: f32, b: f32) -> f32 {
        if a > b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn floor(&self, x: f32) -> f32 {
        micromath::F32Ext::floor(x)
    }

    #[inline]
    fn ceil(&self, x: f32) -> f32 {
        micromath::F32Ext::ceil(x)
    }

    #[inline]
    fn pow(&self, x: f32, y: f32) -> f32 {
        micromath::F32Ext::powf(x, y)
    }

    #[inline]
    fn ln(&self, x: f32) -> f32 {
        micromath::F32Ext::ln(x)
    }

    #[inline]
    fn log10(&self, x: f32) -> f32 {
        micromath::F32Ext::log10(x)
    }

    #[inline]
    fn sin(&self, x: f32) -> f32 {
        micromath::F32Ext::sin(x)
    }

    #[inline]
    fn cos(&self, x: f32) -> f32 {
        micromath::F32Ext::cos(x)
    }

    #[inline]
    fn tan(&self, x: f32) -> f32 {
        micromath::F32Ext::tan(x)
    }

    #[inline]
    fn to_radians(&self, degrees: f32) -> f32 {
        degrees * (core::f32::consts::PI / 180.0)
    }

    #[inline]
    fn to_degrees(&self, radians: f32) -> f32 {
        radians * (180.0 / core::f32::consts::PI)
    }

    #[inline]
    fn atan2(&self, y: f32, x: f32) -> f32 {
        micromath::F32Ext::atan2(y, x)
    }
}

/// Libm backend for floating-point operations
#[cfg(feature = "libm-math")]
pub struct LibmBackend;

#[cfg(feature = "libm-math")]
impl MathBackend<f32> for LibmBackend {
    #[inline]
    fn sqrt(&self, x: f32) -> f32 {
        libm::sqrtf(x)
    }

    #[inline]
    fn abs(&self, x: f32) -> f32 {
        libm::fabsf(x)
    }

    #[inline]
    fn min(&self, a: f32, b: f32) -> f32 {
        libm::fminf(a, b)
    }

    #[inline]
    fn max(&self, a: f32, b: f32) -> f32 {
        libm::fmaxf(a, b)
    }

    #[inline]
    fn floor(&self, x: f32) -> f32 {
        libm::floorf(x)
    }

    #[inline]
    fn ceil(&self, x: f32) -> f32 {
        libm::ceilf(x)
    }

    #[inline]
    fn pow(&self, x: f32, y: f32) -> f32 {
        libm::powf(x, y)
    }

    #[inline]
    fn ln(&self, x: f32) -> f32 {
        libm::logf(x)
    }

    #[inline]
    fn log10(&self, x: f32) -> f32 {
        libm::log10f(x)
    }

    #[inline]
    fn sin(&self, x: f32) -> f32 {
        libm::sinf(x)
    }

    #[inline]
    fn cos(&self, x: f32) -> f32 {
        libm::cosf(x)
    }

    #[inline]
    fn tan(&self, x: f32) -> f32 {
        libm::tanf(x)
    }

    #[inline]
    fn to_radians(&self, degrees: f32) -> f32 {
        degrees * (core::f32::consts::PI / 180.0)
    }

    #[inline]
    fn to_degrees(&self, radians: f32) -> f32 {
        radians * (180.0 / core::f32::consts::PI)
    }

    #[inline]
    fn atan2(&self, y: f32, x: f32) -> f32 {
        libm::atan2f(y, x)
    }
}

/// Fixed-point backend using the fixed crate
#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
pub struct FixedPointBackend;

#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
impl MathBackend<fixed::types::I16F16> for FixedPointBackend {
    #[inline]
    fn sqrt(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        if x <= fixed::types::I16F16::ZERO {
            return fixed::types::I16F16::ZERO;
        }

        // sqrt(bits / 2^16) * 2^16 = sqrt(bits * 2^16): an exact integer square
        // root on the raw bits, so neither tiny nor large inputs can divide by
        // zero or overflow (the old Newton iteration started at x / 2, which is
        // zero for the smallest values).
        let scaled = (x.to_bits() as u64) << fixed::types::I16F16::FRAC_NBITS;
        fixed::types::I16F16::from_bits(isqrt_u64(scaled) as i32)
    }

    #[inline]
    fn abs(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // `abs` overflows for the most negative value.
        x.saturating_abs()
    }

    #[inline]
    fn min(&self, a: fixed::types::I16F16, b: fixed::types::I16F16) -> fixed::types::I16F16 {
        if a < b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn max(&self, a: fixed::types::I16F16, b: fixed::types::I16F16) -> fixed::types::I16F16 {
        if a > b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn floor(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        x.floor()
    }

    #[inline]
    fn ceil(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // `ceil` overflows above the largest integer value.
        x.saturating_ceil()
    }

    #[inline]
    fn pow(&self, x: fixed::types::I16F16, y: fixed::types::I16F16) -> fixed::types::I16F16 {
        // Integer power by squaring. I16F16 only holds about ±32768, so the
        // products saturate instead of overflowing (which panics in debug
        // builds); the fractional part of `y` is ignored.
        type F = fixed::types::I16F16;
        if y == F::ZERO {
            return F::ONE;
        }

        let y_int: i32 = y.to_num();
        if y_int < 0 {
            // x^-n = 1 / x^n. A result too small to represent divides to
            // +/-infinity, which saturates to the largest value.
            let positive = self.pow(x, y.saturating_neg());
            return F::ONE
                .checked_div(positive)
                .unwrap_or(if positive.is_negative() {
                    F::MIN
                } else {
                    F::MAX
                });
        }

        let mut result = F::ONE;
        let mut base = x;
        let mut exp = y_int as u32;

        while exp > 0 {
            if exp & 1 == 1 {
                result = result.saturating_mul(base);
            }
            exp >>= 1;
            if exp > 0 {
                base = base.saturating_mul(base);
            }
        }
        result
    }

    #[inline]
    fn ln(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        type F = fixed::types::I16F16;
        if x <= F::ZERO {
            return F::from_num(-100.0); // Approximate -infinity
        }

        // Range reduction: x = m * 2^k with m in [1, 2), so
        // ln(x) = k * ln(2) + ln(m). |k| <= 16, so nothing overflows.
        let bits = x.to_bits();
        let msb = 31 - bits.leading_zeros() as i32;
        let k = msb - F::FRAC_NBITS as i32;
        let m = F::from_bits(if k >= 0 { bits >> k } else { bits << -k });

        // ln(m) = 2 * atanh(s) = 2 * (s + s^3/3 + s^5/5 + s^7/7 + ...)
        // with s = (m - 1) / (m + 1) in [0, 1/3).
        let s = (m - F::ONE) / (m + F::ONE);
        let s2 = s * s;
        let series = F::ONE + s2 * (F::ONE / 3 + s2 * (F::ONE / 5 + s2 / 7));
        let ln_m = s * series * 2;

        F::LN_2 * k + ln_m
    }

    #[inline]
    fn log10(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // log10(x) = ln(x) / ln(10)
        let ln_x = self.ln(x);
        let ln_10 = fixed::types::I16F16::from_num(core::f32::consts::LN_10); // ln(10)
        ln_x / ln_10
    }

    #[inline]
    fn sin(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        fixed::types::I16F16::from_bits(round_shift(sin_q30(angle_q28(x)), 14) as i32)
    }

    #[inline]
    fn cos(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        let quarter_ahead = angle_q28(x) + FRAC_PI_2_Q28;
        fixed::types::I16F16::from_bits(round_shift(sin_q30(quarter_ahead), 14) as i32)
    }

    #[inline]
    fn tan(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // tan(x) = sin(x) / cos(x)
        let sin_x = self.sin(x);
        let cos_x = self.cos(x);

        if cos_x.abs() < fixed::types::I16F16::from_num(0.001) {
            // Avoid division by zero
            if sin_x >= fixed::types::I16F16::ZERO {
                fixed::types::I16F16::from_num(100.0) // Approximate +infinity
            } else {
                fixed::types::I16F16::from_num(-100.0) // Approximate -infinity
            }
        } else {
            sin_x / cos_x
        }
    }

    #[inline]
    fn to_radians(&self, degrees: fixed::types::I16F16) -> fixed::types::I16F16 {
        // degrees * π / 180 on the raw bits in i64, saturating: the I16F16
        // product overflows above about 10430 degrees.
        let pi = fixed::types::I16F16::from_num(core::f32::consts::PI);
        let bits = degrees.to_bits() as i64 * pi.to_bits() as i64 / (180 << 16);
        fixed::types::I16F16::from_bits(saturate_bits_i32(bits))
    }

    #[inline]
    fn to_degrees(&self, radians: fixed::types::I16F16) -> fixed::types::I16F16 {
        // radians * 180 / π on the raw bits in i64, saturating.
        let pi = fixed::types::I16F16::from_num(core::f32::consts::PI);
        let bits = radians.to_bits() as i64 * (180 << 16) / pi.to_bits() as i64;
        fixed::types::I16F16::from_bits(saturate_bits_i32(bits))
    }

    #[inline]
    fn atan2(&self, y: fixed::types::I16F16, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // Implement atan2 using atan approximation
        let zero = fixed::types::I16F16::ZERO;
        let pi = fixed::types::I16F16::from_num(core::f32::consts::PI);
        let pi_2 = pi / 2;

        if x == zero {
            if y > zero {
                return pi_2;
            } else if y < zero {
                return -pi_2;
            } else {
                return zero; // undefined, but return 0
            }
        }

        // Use atan(y/x) and adjust for quadrant. A ratio too large for I16F16
        // means |y/x| is effectively infinite: atan is ±π/2.
        let atan_ratio = match y.checked_div(x) {
            Some(ratio) => self.atan_approx(ratio),
            None if y.is_negative() != x.is_negative() => -pi_2,
            None => pi_2,
        };

        if x > zero {
            atan_ratio
        } else if y >= zero {
            atan_ratio + pi
        } else {
            atan_ratio - pi
        }
    }
}

#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
impl FixedPointBackend {
    /// Approximate atan using polynomial approximation
    #[allow(clippy::only_used_in_recursion)]
    fn atan_approx(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        let abs_x = x.saturating_abs();
        let pi_4 = fixed::types::I16F16::from_num(core::f32::consts::FRAC_PI_4); // π/4

        // For |x| <= 1, use: atan(x) ≈ x - x³/3 + x⁵/5 - x⁷/7
        if abs_x <= fixed::types::I16F16::ONE {
            let x2 = x * x;
            let x3 = x2 * x;
            let x5 = x3 * x2;
            let x7 = x5 * x2;

            x - x3 / 3 + x5 / 5 - x7 / 7
        } else {
            // For |x| > 1, use: atan(x) = π/2 - atan(1/x)
            let inv_x = fixed::types::I16F16::ONE / x;
            let atan_inv = self.atan_approx(inv_x);

            if x > fixed::types::I16F16::ZERO {
                pi_4 * 2 - atan_inv
            } else {
                -pi_4 * 2 - atan_inv
            }
        }
    }
}

/// An `I16F16` angle in radians with 28 fraction bits, as [`sin_q30`] takes it.
#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
#[inline]
fn angle_q28(x: fixed::types::I16F16) -> i64 {
    (x.to_bits() as i64) << 12
}

/// π/2 with 28 fraction bits.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
const FRAC_PI_2_Q28: i64 = 421_657_428;

/// Reduce an angle with 28 fraction bits to about [-π, π] by whole turns.
///
/// A turn is off by less than 3e-10, so even 2.7 million of them (an angle of
/// 2^24) add up to less than 0.001 radians.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn wrap_angle_q28(angle: i64) -> i64 {
    const TAU: i64 = 1_686_629_713;
    if angle.abs() <= 2 * FRAC_PI_2_Q28 {
        return angle;
    }
    let turn = angle % TAU;
    if turn > TAU / 2 {
        turn - TAU
    } else if turn < -TAU / 2 {
        turn + TAU
    } else {
        turn
    }
}

/// Sine of an angle in radians with 28 fraction bits; the result has 30.
///
/// The angle is folded into [0, π/2], where the Taylor polynomial up to x^11
/// is off by less than 1e-7.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn sin_q30(angle: i64) -> i64 {
    // (-1)^n / (2n + 1)! with 30 fraction bits, highest power first.
    const TAYLOR: [i32; 6] = [-27, 2_959, -213_044, 8_947_849, -178_956_971, 1 << 30];

    let angle = wrap_angle_q28(angle);
    let mut a = angle.abs();
    if a > FRAC_PI_2_Q28 {
        a = 2 * FRAC_PI_2_Q28 - a; // sin(π - a) = sin(a)
    }
    let square = (a * a) >> 28;
    let sine = (a * polynomial_q30(square, 28, &TAYLOR)) >> 28;
    if angle < 0 {
        -sine
    } else {
        sine
    }
}

/// Evaluate a polynomial whose coefficients (highest power first) have 30
/// fraction bits at `x`, which has `x_bits`. `|x|` and every partial result
/// must be below 4.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn polynomial_q30(x: i64, x_bits: u32, coefficients: &[i32]) -> i64 {
    coefficients
        .iter()
        .fold(0, |sum, &c| ((sum * x) >> x_bits) + c as i64)
}

/// `x / 2^bits` rounded to nearest, halves away from zero.
#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
#[inline]
fn round_shift(x: i64, bits: u32) -> i64 {
    let magnitude = (x.abs() + (1 << (bits - 1))) >> bits;
    if x < 0 {
        -magnitude
    } else {
        magnitude
    }
}

/// Clamp raw I16F16 bits held in an `i64` to the `i32` range.
#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
#[inline]
fn saturate_bits_i32(bits: i64) -> i32 {
    bits.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Integer square root: the largest `r` with `r * r <= n`.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn isqrt_u64(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    // Newton iteration from a power of two at or above the root; it
    // decreases monotonically to floor(sqrt(n)).
    let mut x = 1u64 << (64 - n.leading_zeros()).div_ceil(2);
    loop {
        let y = (x + n / x) / 2;
        if y >= x {
            return x;
        }
        x = y;
    }
}

/// Integer-only backend for the most constrained environments
#[cfg(feature = "integer-math")]
pub struct IntegerBackend;

/// Scale of [`crate::math::Number`] under the integer backend: a `Number`
/// of 1000 is 1.0.
#[cfg(feature = "integer-math")]
const INTEGER_SCALE: i32 = 1000;

/// Natural log of a `Number` scaled by 1000 (`x / 1000`), in millionths;
/// `None` for `x <= 0`.
#[cfg(feature = "integer-math")]
fn integer_ln_micro(x: i32) -> Option<i64> {
    if x <= 0 {
        return None;
    }

    // Raw x = m * 2^k with m in [1, 2), so
    // ln(x / 1000) = k * ln(2) + ln(m) - ln(1000).
    const MICRO: i64 = 1_000_000;
    const LN_2_MICRO: i64 = 693_147;
    const LN_1000_MICRO: i64 = 6_907_755;
    let k = 31 - x.leading_zeros() as i64;
    let m = ((x as i64) * MICRO) >> k;

    // ln(m) = 2 * (s + s^3/3 + s^5/5 + s^7/7 + ...), s = (m - 1) / (m + 1)
    let s = (m - MICRO) * MICRO / (m + MICRO);
    let s2 = s * s / MICRO;
    let series = MICRO + s2 * (MICRO / 3 + s2 * (MICRO / 5 + s2 / 7) / MICRO) / MICRO;
    let ln_m = 2 * s * series / MICRO;

    Some(k * LN_2_MICRO + ln_m - LN_1000_MICRO)
}

/// `a / b` rounded to nearest, halves away from zero (`b > 0`).
#[cfg(feature = "integer-math")]
#[inline]
fn round_div(a: i64, b: i64) -> i64 {
    (a + a.signum() * (b / 2)) / b
}

/// Clamp an `i64` to the `i32` range, keeping it as `i64`.
#[cfg(feature = "integer-math")]
#[inline]
fn saturate_i32(x: i64) -> i64 {
    x.clamp(i32::MIN as i64, i32::MAX as i64)
}

#[cfg(feature = "integer-math")]
impl MathBackend<i32> for IntegerBackend {
    #[inline]
    fn sqrt(&self, x: i32) -> i32 {
        if x <= 0 {
            return 0;
        }

        // x is scaled by 1000, so sqrt(x / 1000) * 1000 = sqrt(x * 1000).
        // At most sqrt(i32::MAX * 1000) < 1.5e6, so the result fits an i32.
        let scaled = x as u64 * INTEGER_SCALE as u64;
        isqrt_u64(scaled).min(i32::MAX as u64) as i32
    }

    #[inline]
    fn abs(&self, x: i32) -> i32 {
        // `abs` overflows for i32::MIN.
        x.saturating_abs()
    }

    #[inline]
    fn min(&self, a: i32, b: i32) -> i32 {
        if a < b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn max(&self, a: i32, b: i32) -> i32 {
        if a > b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn floor(&self, x: i32) -> i32 {
        // Numbers are scaled by 1000 (see `NumericConversion`), so round down
        // to a multiple of 1000.
        x.div_euclid(INTEGER_SCALE).saturating_mul(INTEGER_SCALE)
    }

    #[inline]
    fn ceil(&self, x: i32) -> i32 {
        let floor = self.floor(x);
        if floor == x {
            floor
        } else {
            floor.saturating_add(INTEGER_SCALE)
        }
    }

    #[inline]
    fn pow(&self, x: i32, y: i32) -> i32 {
        // x and y are scaled by 1000; the fractional part of y is ignored
        // (truncated toward zero). Products are formed in i64 and saturate
        // to the i32 range.
        let scale = INTEGER_SCALE as i64;
        let n = y / INTEGER_SCALE;
        if n == 0 {
            return INTEGER_SCALE;
        }

        let mut result = scale;
        let mut base = x as i64;
        let mut exp = n.unsigned_abs();
        while exp > 0 {
            if exp & 1 == 1 {
                result = saturate_i32(result * base / scale);
            }
            exp >>= 1;
            if exp > 0 {
                base = saturate_i32(base * base / scale);
            }
        }

        if n < 0 {
            // x^-n = 1 / x^n; too small a power divides to +/-infinity,
            // which saturates.
            if result == 0 {
                return i32::MAX;
            }
            return saturate_i32(scale * scale / result) as i32;
        }
        result as i32
    }

    #[inline]
    fn ln(&self, x: i32) -> i32 {
        // ln of a number scaled by 1000, result scaled by 1000.
        match integer_ln_micro(x) {
            Some(ln_micro) => round_div(ln_micro, 1000) as i32,
            None => -100 * INTEGER_SCALE, // Approximate -infinity
        }
    }

    #[inline]
    fn log10(&self, x: i32) -> i32 {
        // log10(x) = ln(x) / ln(10), rounded once from the millionths
        match integer_ln_micro(x) {
            Some(ln_micro) => round_div(ln_micro * 1000, 2_302_585) as i32,
            None => -100 * INTEGER_SCALE, // Approximate -infinity
        }
    }

    #[inline]
    fn sin(&self, x: i32) -> i32 {
        // Very rough integer sine approximation using lookup table
        // Input is assumed to be in milliradians (radians * 1000)
        let pi_1000 = 3142; // π * 1000
        let two_pi_1000 = 6284; // 2π * 1000

        // Normalize to [0, 2π)
        let mut angle = x % two_pi_1000;
        if angle < 0 {
            angle += two_pi_1000;
        }

        // Simple piecewise linear approximation
        if angle <= pi_1000 / 2 {
            // First quadrant: sin increases from 0 to 1
            (angle * 1000) / (pi_1000 / 2)
        } else if angle <= pi_1000 {
            // Second quadrant: sin decreases from 1 to 0
            ((pi_1000 - angle) * 1000) / (pi_1000 / 2)
        } else if angle <= 3 * pi_1000 / 2 {
            // Third quadrant: sin decreases from 0 to -1
            -((angle - pi_1000) * 1000) / (pi_1000 / 2)
        } else {
            // Fourth quadrant: sin increases from -1 to 0
            -((two_pi_1000 - angle) * 1000) / (pi_1000 / 2)
        }
    }

    #[inline]
    fn cos(&self, x: i32) -> i32 {
        // cos(x) = sin(x + π/2). `sin` reduces modulo 2π anyway; reducing
        // first keeps the sum in range.
        let pi_2_1000 = 1571; // π/2 * 1000
        self.sin(x % 6284 + pi_2_1000)
    }

    #[inline]
    fn tan(&self, x: i32) -> i32 {
        let sin_x = self.sin(x);
        let cos_x = self.cos(x);

        if cos_x.abs() < 10 {
            // Avoid division by very small numbers
            if sin_x >= 0 {
                100000 // Large positive number
            } else {
                -100000 // Large negative number
            }
        } else {
            (sin_x * 1000) / cos_x
        }
    }

    #[inline]
    fn to_radians(&self, degrees: i32) -> i32 {
        // Convert degrees to milliradians (i64 so the product cannot overflow)
        ((degrees as i64 * 3142) / (180 * 1000)) as i32
    }

    #[inline]
    fn to_degrees(&self, radians: i32) -> i32 {
        // Convert milliradians to degrees (i64, saturating to the i32 range)
        saturate_i32((radians as i64 * 180 * 1000) / 3142) as i32
    }

    #[inline]
    fn atan2(&self, y: i32, x: i32) -> i32 {
        // Integer atan2 implementation
        // Returns angle in milliradians (radians * 1000)
        let pi_1000 = 3142; // π * 1000
        let pi_2_1000 = 1571; // π/2 * 1000

        if x == 0 {
            if y > 0 {
                return pi_2_1000;
            } else if y < 0 {
                return -pi_2_1000;
            } else {
                return 0; // undefined, but return 0
            }
        }

        // Simple quadrant-based approximation (i64 so nothing overflows;
        // the angle is at most π/2 * 1000)
        let abs_y = (y as i64).abs();
        let abs_x = (x as i64).abs();

        // Use a simple lookup table approach for basic angles
        let angle = if abs_x >= abs_y {
            // More horizontal than vertical
            ((abs_y * pi_2_1000 as i64) / abs_x / 2) as i32 // Rough approximation
        } else {
            // More vertical than horizontal
            pi_2_1000 - ((abs_x * pi_2_1000 as i64) / abs_y / 2) as i32
        };

        // Adjust for quadrant
        if x > 0 && y >= 0 {
            angle // First quadrant
        } else if x <= 0 && y > 0 {
            pi_1000 - angle // Second quadrant
        } else if x < 0 && y <= 0 {
            -pi_1000 + angle // Third quadrant
        } else {
            -angle // Fourth quadrant
        }
    }
}

/// CORDIC backend for trigonometric functions
#[cfg(feature = "cordic-math")]
pub struct CordicBackend;

#[cfg(feature = "cordic-math")]
impl MathBackend<fixed::types::I16F16> for CordicBackend {
    #[inline]
    fn sqrt(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // Use the fixed-point backend for non-trig functions
        let fixed_backend = FixedPointBackend;
        fixed_backend.sqrt(x)
    }

    #[inline]
    fn abs(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // `abs` overflows for the most negative value.
        x.saturating_abs()
    }

    #[inline]
    fn min(&self, a: fixed::types::I16F16, b: fixed::types::I16F16) -> fixed::types::I16F16 {
        if a < b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn max(&self, a: fixed::types::I16F16, b: fixed::types::I16F16) -> fixed::types::I16F16 {
        if a > b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn floor(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        x.floor()
    }

    #[inline]
    fn ceil(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // `ceil` overflows above the largest integer value.
        x.saturating_ceil()
    }

    #[inline]
    fn pow(&self, x: fixed::types::I16F16, y: fixed::types::I16F16) -> fixed::types::I16F16 {
        let fixed_backend = FixedPointBackend;
        fixed_backend.pow(x, y)
    }

    #[inline]
    fn ln(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        let fixed_backend = FixedPointBackend;
        fixed_backend.ln(x)
    }

    #[inline]
    fn log10(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        let fixed_backend = FixedPointBackend;
        fixed_backend.log10(x)
    }

    #[inline]
    fn sin(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // Use CORDIC for trigonometric functions, on the angle normalized
        // to [-π, π]
        cordic_sin_cos(angle_q28(x)).0
    }

    #[inline]
    fn cos(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        cordic_sin_cos(angle_q28(x)).1
    }

    #[inline]
    fn tan(&self, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        let sin_x = self.sin(x);
        let cos_x = self.cos(x);

        if cos_x.abs() < fixed::types::I16F16::from_num(0.001) {
            if sin_x >= fixed::types::I16F16::ZERO {
                fixed::types::I16F16::from_num(100.0)
            } else {
                fixed::types::I16F16::from_num(-100.0)
            }
        } else {
            sin_x / cos_x
        }
    }

    #[inline]
    fn to_radians(&self, degrees: fixed::types::I16F16) -> fixed::types::I16F16 {
        FixedPointBackend.to_radians(degrees)
    }

    #[inline]
    fn to_degrees(&self, radians: fixed::types::I16F16) -> fixed::types::I16F16 {
        FixedPointBackend.to_degrees(radians)
    }

    #[inline]
    fn atan2(&self, y: fixed::types::I16F16, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        // Use the fixed-point backend for atan2
        let fixed_backend = FixedPointBackend;
        fixed_backend.atan2(y, x)
    }
}

/// CORDIC sine and cosine of an angle in radians with 28 fraction bits.
#[cfg(feature = "cordic-math")]
fn cordic_sin_cos(angle: i64) -> (fixed::types::I16F16, fixed::types::I16F16) {
    let wrapped = wrap_angle_q28(angle) >> 12;
    cordic::sin_cos(fixed::types::I16F16::from_bits(wrapped as i32))
}

/// `f32` adapter for the CORDIC backend.
///
/// With `cordic-math` as the active backend, [`crate::math::Number`] is `f32`;
/// these operations convert to `I16F16` (saturating), run the CORDIC/fixed-point
/// implementation above and convert back.
#[cfg(feature = "cordic-math")]
impl MathBackend<f32> for CordicBackend {
    #[inline]
    fn sqrt(&self, x: f32) -> f32 {
        cordic_f32_unary(x, |v| MathBackend::sqrt(self, v))
    }

    #[inline]
    fn abs(&self, x: f32) -> f32 {
        cordic_f32_unary(x, |v| MathBackend::abs(self, v))
    }

    #[inline]
    fn min(&self, a: f32, b: f32) -> f32 {
        if a < b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn max(&self, a: f32, b: f32) -> f32 {
        if a > b {
            a
        } else {
            b
        }
    }

    #[inline]
    fn floor(&self, x: f32) -> f32 {
        cordic_f32_unary(x, |v| MathBackend::floor(self, v))
    }

    #[inline]
    fn ceil(&self, x: f32) -> f32 {
        cordic_f32_unary(x, |v| MathBackend::ceil(self, v))
    }

    #[inline]
    fn pow(&self, x: f32, y: f32) -> f32 {
        cordic_f32_binary(x, y, |a, b| MathBackend::pow(self, a, b))
    }

    #[inline]
    fn ln(&self, x: f32) -> f32 {
        cordic_f32_unary(x, |v| MathBackend::ln(self, v))
    }

    #[inline]
    fn log10(&self, x: f32) -> f32 {
        cordic_f32_unary(x, |v| MathBackend::log10(self, v))
    }

    #[inline]
    fn sin(&self, x: f32) -> f32 {
        cordic_f32_unary(x, |v| MathBackend::sin(self, v))
    }

    #[inline]
    fn cos(&self, x: f32) -> f32 {
        cordic_f32_unary(x, |v| MathBackend::cos(self, v))
    }

    #[inline]
    fn tan(&self, x: f32) -> f32 {
        cordic_f32_unary(x, |v| MathBackend::tan(self, v))
    }

    #[inline]
    fn to_radians(&self, degrees: f32) -> f32 {
        degrees * (core::f32::consts::PI / 180.0)
    }

    #[inline]
    fn to_degrees(&self, radians: f32) -> f32 {
        radians * (180.0 / core::f32::consts::PI)
    }

    #[inline]
    fn atan2(&self, y: f32, x: f32) -> f32 {
        cordic_f32_binary(y, x, |a, b| MathBackend::atan2(self, a, b))
    }
}

#[cfg(feature = "cordic-math")]
#[inline]
fn cordic_f32_unary(x: f32, f: impl FnOnce(fixed::types::I16F16) -> fixed::types::I16F16) -> f32 {
    // `saturating_from_num` panics on NaN; NaN in gives NaN out, as with f32.
    if x.is_nan() {
        return f32::NAN;
    }
    f(fixed::types::I16F16::saturating_from_num(x)).to_num::<f32>()
}

#[cfg(feature = "cordic-math")]
#[inline]
fn cordic_f32_binary(
    a: f32,
    b: f32,
    f: impl FnOnce(fixed::types::I16F16, fixed::types::I16F16) -> fixed::types::I16F16,
) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    f(
        fixed::types::I16F16::saturating_from_num(a),
        fixed::types::I16F16::saturating_from_num(b),
    )
    .to_num::<f32>()
}

// Default backend selection with priority order
#[cfg(feature = "floating-point")]
pub use self::FloatingPointBackend as DefaultBackend;

#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
pub use self::LibmBackend as DefaultBackend;

#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
pub use self::FixedPointBackend as DefaultBackend;

#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
pub use self::CordicBackend as DefaultBackend;

#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
pub use self::IntegerBackend as DefaultBackend;

#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
use super::f32ops::F32Ops;

/// Core-only trigonometry for [`FallbackBackend`]: range reduction followed
/// by the short polynomials of the Cephes `sinf`, `cosf` and `atanf`.
#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
mod fallback_trig {
    use super::F32Ops;
    use core::f32::consts::{FRAC_2_PI, FRAC_PI_2, FRAC_PI_4, PI, TAU};

    // pi/2 in three parts. The first two are short enough that their products
    // with the quadrant number are exact.
    const PIO2_HI: f32 = 1.570_312_5;
    const PIO2_MID: f32 = 4.837_513e-4;
    const PIO2_LO: f32 = 7.549_79e-8;

    /// `(quadrant, sin(r), cos(r))` for `x = k * pi/2 + r` with `|r|` at most
    /// about pi/4 and `quadrant = k mod 4`.
    pub(super) fn reduced_sin_cos(x: f32) -> (i32, f32, f32) {
        // Keeps the quadrant number small. `inf % TAU` is NaN.
        let x = if x.abs() > 4096.0 { x % TAU } else { x };
        let k = F32Ops::round(x * FRAC_2_PI);
        let r = ((x - k * PIO2_HI) - k * PIO2_MID) - k * PIO2_LO;
        let r2 = r * r;
        let sin = r + r * r2 * (-0.166_666_55 + r2 * (0.008_332_161 - r2 * 0.000_195_152_96));
        let cos = 1.0 - 0.5 * r2
            + r2 * r2 * (0.041_666_646 + r2 * (-0.001_388_731_6 + r2 * 0.000_024_433_157));
        // NaN casts to 0; `sin` and `cos` are NaN then anyway.
        (k as i32 & 3, sin, cos)
    }

    /// `atan(z)` for `z` in `0..=1`.
    fn atan_unit(z: f32) -> f32 {
        // Above tan(pi/8), use atan(z) = pi/4 + atan((z - 1) / (z + 1)).
        let (base, t) = if z > 0.414_213_57 {
            (FRAC_PI_4, (z - 1.0) / (z + 1.0))
        } else {
            (0.0, z)
        };
        let t2 = t * t;
        let poly = -0.333_329_5 + t2 * (0.199_777_11 + t2 * (-0.138_776_85 + t2 * 0.080_537_45));
        base + (t + t * t2 * poly)
    }

    pub(super) fn atan2(y: f32, x: f32) -> f32 {
        if x.is_nan() || y.is_nan() {
            return f32::NAN;
        }
        let (ax, ay) = (x.abs(), y.abs());
        let steep = ay > ax;
        let (long, short) = if steep { (ay, ax) } else { (ax, ay) };
        let z = if long == 0.0 {
            0.0
        } else if short == long {
            // Also covers two infinities.
            1.0
        } else {
            short / long
        };
        let mut angle = atan_unit(z);
        if steep {
            angle = FRAC_PI_2 - angle;
        }
        // The sign bit, so that signed zeros land where `std` puts them.
        if x.is_sign_negative() {
            angle = PI - angle;
        }
        if y.is_sign_negative() {
            -angle
        } else {
            angle
        }
    }
}

// Final fallback for when no features are explicitly enabled
#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
/// `f32` backend used when no math backend feature is enabled.
///
/// It needs `core` only, with no external dependency. `floor` and `ceil` are
/// exact. Largest errors measured against `std` on an x86_64 host:
///
/// | function | inputs | error |
/// |---|---|---|
/// | `sin`, `cos` | within +-100 radians | 1e-7 absolute |
/// | `atan2` | all quadrants | 3e-7 absolute |
/// | `tan` | within +-100 radians | 3.2e-7 relative (absolute where `\|tan\| < 1`) |
/// | `sqrt` | zero and up | 9e-8 relative |
/// | `ln`, `log10` | above zero | 2.3e-7 relative (absolute where `\|result\| < 1`) |
/// | `pow` | x in 0.01..=20, y in -4..=4 | 1.8e-6 relative |
///
/// The error of `pow` grows with `\|y * ln(x)\|`. It returns infinity once
/// `y * ln(x)` passes 88 and zero below -87.
///
/// Angles beyond +-4096 radians are first reduced by the `f32` value of 2 pi,
/// so the error of `sin`, `cos` and `tan` there grows with the angle, to
/// about 3e-8 radians per radian.
///
/// Inputs outside a function's domain:
/// - `sqrt` of a negative number is 0.
/// - `ln` and `log10` give negative infinity for zero and NaN for negative
///   numbers, like the `floating-point` and `libm-math` backends.
/// - `pow` of a negative base is NaN unless the exponent is an integer below
///   2^23 in magnitude.
/// - `sin`, `cos` and `tan` of an infinite angle are NaN.
/// - NaN inputs give NaN, except `pow(x, 0)`, which is 1, and `min` and
///   `max`, which return their second argument.
pub struct FallbackBackend;

#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
impl MathBackend<f32> for FallbackBackend {
    fn sqrt(&self, x: f32) -> f32 {
        if x <= 0.0 {
            0.0
        } else if x < f32::MIN_POSITIVE {
            // Subnormals are too small for the initial guess: scale by 2^24.
            F32Ops::sqrt(x * 16_777_216.0) / 4096.0
        } else {
            F32Ops::sqrt(x)
        }
    }
    fn abs(&self, x: f32) -> f32 {
        if x < 0.0 {
            -x
        } else {
            x
        }
    }
    fn min(&self, a: f32, b: f32) -> f32 {
        if a < b {
            a
        } else {
            b
        }
    }
    fn max(&self, a: f32, b: f32) -> f32 {
        if a > b {
            a
        } else {
            b
        }
    }
    fn floor(&self, x: f32) -> f32 {
        F32Ops::floor(x)
    }
    fn ceil(&self, x: f32) -> f32 {
        F32Ops::ceil(x)
    }
    fn pow(&self, x: f32, y: f32) -> f32 {
        // `powf` reads 0^NaN as 0^negative.
        if x == 0.0 && y.is_nan() {
            return y;
        }
        F32Ops::powf(x, y)
    }
    fn ln(&self, x: f32) -> f32 {
        F32Ops::log(x, core::f32::consts::E)
    }
    fn log10(&self, x: f32) -> f32 {
        let log = F32Ops::log10(x);
        // The division by ln(10) can land one step off a whole number, which
        // would make `floor` read 1e9 as decade 8.
        let whole = F32Ops::round(log);
        if (log - whole).abs() <= whole.abs() * f32::EPSILON {
            whole
        } else {
            log
        }
    }
    fn sin(&self, x: f32) -> f32 {
        let (quadrant, s, c) = fallback_trig::reduced_sin_cos(x);
        match quadrant {
            0 => s,
            1 => c,
            2 => -s,
            _ => -c,
        }
    }
    fn cos(&self, x: f32) -> f32 {
        let (quadrant, s, c) = fallback_trig::reduced_sin_cos(x);
        match quadrant {
            0 => c,
            1 => -s,
            2 => -c,
            _ => s,
        }
    }
    fn tan(&self, x: f32) -> f32 {
        let (quadrant, s, c) = fallback_trig::reduced_sin_cos(x);
        if quadrant % 2 == 0 {
            s / c
        } else {
            -c / s
        }
    }
    fn atan2(&self, y: f32, x: f32) -> f32 {
        fallback_trig::atan2(y, x)
    }
    fn to_radians(&self, degrees: f32) -> f32 {
        degrees * 0.017453292
    } // Simple approximation
    fn to_degrees(&self, radians: f32) -> f32 {
        radians * 57.29578
    } // Simple approximation
}

#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
pub use self::FallbackBackend as DefaultBackend;
