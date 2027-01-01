//! Math backend implementations for different numeric types and feature configurations.

use super::traits::MathBackend;

/// Floating-point backend using micromath
///
/// `atan2` is within 0.003 radians (measured 0.0028). Unlike IEEE 754,
/// `atan2(0, 0)` is NaN, and a tiny negative `y` with a negative `x` can give +π
/// rather than -π.
///
/// `to_radians` and `to_degrees` are within 1.5 units in the last place (measured
/// 0.63 and 1.42).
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
///
/// `atan2` is within 0.0000003 radians (measured 0.00000024). `atan2(0, 0)` is
/// 0; signed zeros and infinities follow IEEE 754.
///
/// `to_radians` and `to_degrees` are within 1.5 units in the last place (measured
/// 0.63 and 1.42).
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
///
/// Values are `I16F16`: steps of 1/65536 between -32768 and just under 32768.
/// A number outside that range cannot be held, so `to_number` saturates and
/// `abs`, `floor` or `sqrt` of 40000 work on 32767.99998. Results saturate the
/// same way.
///
/// - `sin` and `cos` are within 0.00002 over the whole range.
/// - `pow` is exact for integer powers the type can hold and otherwise within
///   one step plus 0.00001 % for exponents up to 8. A negative base takes only
///   integer exponents: with a fractional one the result is 0, as for `sqrt` of
///   a negative number. Zero to a negative power is the largest value.
/// - `atan2` is within 0.000008 radians (half a step, measured 0.0000077) for
///   every pair of values the type holds, and in [-π, π] as rounded to the type.
///   `atan2(0, 0)` is 0, and `atan2(0, x)` of a negative `x` is +π.
/// - `tan` is the quotient of sine and cosine. Where the cosine is below 0.001,
///   next to a right angle, it is +100 or -100 instead, with the sign of the true
///   tangent for every angle the type holds. Just outside that band the quotient
///   is larger, but never above 1000 in magnitude.
/// - `to_radians` and `to_degrees` are rounded to nearest: within 0.51 steps
///   (0.000008) of the exact product for every value the type holds. Above about
///   571.9 radians the degrees do not fit and saturate.
/// - `ln` and `log10` give -100 for zero and below.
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
        fixed::types::I16F16::from_bits(scaled_pow::<{ 1 << 16 }>(x.to_bits(), y.to_bits()))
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
        if x <= fixed::types::I16F16::ZERO {
            return fixed::types::I16F16::from_num(-100.0); // Approximate -infinity
        }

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
            if i16f16_tan_is_positive(x) {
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
        fixed::types::I16F16::from_bits(raw_to_radians(degrees.to_bits()))
    }

    #[inline]
    fn to_degrees(&self, radians: fixed::types::I16F16) -> fixed::types::I16F16 {
        fixed::types::I16F16::from_bits(raw_to_degrees(radians.to_bits()))
    }

    #[inline]
    fn atan2(&self, y: fixed::types::I16F16, x: fixed::types::I16F16) -> fixed::types::I16F16 {
        let angle = atan2_q30(
            y.is_negative(),
            y.to_bits().unsigned_abs().into(),
            x.is_negative(),
            x.to_bits().unsigned_abs().into(),
        );
        fixed::types::I16F16::from_bits(round_shift(angle, 14) as i32)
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

/// The angle of the point `(x, y)` in radians with 30 fraction bits, from the
/// signs and magnitudes of the two; the magnitudes, in any common unit, are at
/// most 2^31. In [-π, π], 0 at the origin, and within 3e-8 of the true angle.
///
/// The angle is reduced to the first octant, where the polynomial of
/// Abramowitz and Stegun 4.4.49 gives the arctangent of the smaller magnitude
/// over the larger one.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn atan2_q30(y_negative: bool, y: u64, x_negative: bool, x: u64) -> i64 {
    // atan(z) / z as a polynomial in z^2, 30 fraction bits, highest power first.
    const ATAN: [i32; 9] = [
        3_077_587,
        -17_357_827,
        46_073_844,
        -80_841_657,
        114_420_758,
        -152_566_899,
        214_679_138,
        -357_911_904,
        1 << 30,
    ];
    const PI_Q30: i64 = 3_373_259_426;

    let (small, large) = if y <= x { (y, x) } else { (x, y) };
    if large == 0 {
        return 0;
    }
    let z = ((small << 30) / large) as i64;
    let mut angle = (z * polynomial_q30((z * z) >> 30, 30, &ATAN)) >> 30;
    if y > x {
        angle = PI_Q30 / 2 - angle;
    }
    if x_negative {
        angle = PI_Q30 - angle;
    }
    if y_negative {
        -angle
    } else {
        angle
    }
}

/// 2/π with 63 fraction bits.
#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
const TWO_OVER_PI_Q63: u64 = 5_871_781_006_564_002_453;

/// Whether the tangent of an angle is positive: it is where an even number of
/// quarter turns fits into a positive angle, and odd in the angle.
///
/// The angle is `magnitude` in some unit, negated if `negative`, and
/// `factor / 2^shift` is the number of quarter turns in one unit. The factor is
/// so precise that no value of a `Number` type falls on the wrong side of a
/// right angle (of `f32`: below 2^24).
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn tan_is_positive(negative: bool, magnitude: u64, factor: u64, shift: u32) -> bool {
    let quarter_turns = (magnitude as u128 * factor as u128) >> shift;
    negative == (quarter_turns & 1 == 1)
}

/// [`tan_is_positive`] for an `I16F16` angle.
#[cfg(any(feature = "fixed-point", feature = "cordic-math"))]
#[inline]
fn i16f16_tan_is_positive(x: fixed::types::I16F16) -> bool {
    let magnitude = x.to_bits().unsigned_abs().into();
    tan_is_positive(x.is_negative(), magnitude, TWO_OVER_PI_Q63, 63 + 16)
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
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[inline]
fn round_shift(x: i64, bits: u32) -> i64 {
    let magnitude = (x.abs() + (1 << (bits - 1))) >> bits;
    if x < 0 {
        -magnitude
    } else {
        magnitude
    }
}

/// Degrees to radians for a value held as an integer of any scale: the result
/// has the scale of the argument, rounded to nearest. It always fits.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[inline]
fn raw_to_radians(degrees: i32) -> i32 {
    // π/180 with 37 fraction bits is below 2^32, so the product is below 2^63.
    const RADIANS_PER_DEGREE_Q37: i64 = 2_398_762_259;
    round_shift(degrees as i64 * RADIANS_PER_DEGREE_Q37, 37) as i32
}

/// Radians to degrees for a value held as an integer of any scale: the result
/// has the scale of the argument, rounded to nearest and saturating.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[inline]
fn raw_to_degrees(radians: i32) -> i32 {
    // 180/π with 31 fraction bits is below 2^37. Beyond 2^26 the result
    // saturates anyway, and up to there the product is below 2^63.
    const DEGREES_PER_RADIAN_Q31: i64 = 123_041_749_604;
    const LIMIT: i64 = 1 << 26;
    let radians = (radians as i64).clamp(-LIMIT, LIMIT);
    round_shift(radians * DEGREES_PER_RADIAN_Q31, 31).clamp(i32::MIN as i64, i32::MAX as i64) as i32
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

/// Base-2 logarithm of `x > 0`, rounded down to 26 fraction bits.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn log2_q26(x: u32) -> i64 {
    let zeros = x.leading_zeros();
    // x = m * 2^(31 - zeros) with m in [1, 2), held with 31 fraction bits.
    // Squaring m doubles its logarithm, which yields one bit at a time.
    let mut m = x << zeros;
    let mut log = 31 - zeros as i64;
    for _ in 0..26 {
        let square = m as u64 * m as u64;
        let carry = (square >> 63) as u32;
        m = (square >> (31 + carry)) as u32;
        log = (log << 1) | carry as i64;
    }
    log
}

/// `2^f` for a fraction `f` in [0, 1) with 26 fraction bits; the result, in
/// [1, 2), has 30.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn exp2_fraction_q30(f: i64) -> i64 {
    // ln(2)^n / n! with 30 fraction bits, highest power first.
    const TAYLOR: [i32; 10] = [
        109,
        1_419,
        16_377,
        165_394,
        1_431_680,
        10_327_387,
        59_597_083,
        257_941_248,
        744_261_118,
        1 << 30,
    ];
    polynomial_q30(f, 26, &TAYLOR)
}

/// `x^y` for numbers held as integers scaled by `SCALE`, saturating to the
/// `i32` range.
///
/// Integer powers that the type can hold are exact. Every other power of a
/// positive base is `2^(y * log2(x))`, with a relative error of about
/// `2e-8 * (1 + |y|)` before rounding to nearest. A negative base takes only
/// integer exponents; with a fractional one the result is 0. A zero base with
/// a negative exponent gives the largest value.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn scaled_pow<const SCALE: i64>(x: i32, y: i32) -> i32 {
    // Magnitudes are capped here, so that `i32::MIN` can still be reached.
    const CAP: i64 = 1 << 31;

    let scale = SCALE as i32;
    if y == 0 {
        return scale;
    }
    let is_integer = y % scale == 0;
    if x < 0 && !is_integer {
        return 0;
    }
    if x == 0 {
        return if y < 0 { i32::MAX } else { 0 };
    }

    let base = x.unsigned_abs();
    let exact = if is_integer {
        exact_scaled_pow::<SCALE>(base, y / scale)
    } else {
        None
    };
    let magnitude = exact.unwrap_or_else(|| {
        // Both factors are below 2^31.
        let log = y as i64 * (log2_q26(base) - log2_q26(scale as u32)) / SCALE;
        let mantissa = exp2_fraction_q30(log & ((1 << 26) - 1)) * SCALE;
        // The value is mantissa * 2^(log >> 26 - 30).
        let shift = 30 - (log >> 26);
        if shift < 1 {
            CAP
        } else if shift > 62 {
            0
        } else {
            ((mantissa + (1 << (shift - 1))) >> shift).min(CAP)
        }
    });

    let odd = (y / scale) % 2 != 0;
    let signed = if x < 0 && odd { -magnitude } else { magnitude };
    signed.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `base^n` by squaring, or `None` if a product does not fit the scaled type
/// exactly.
#[cfg(any(
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn exact_scaled_pow<const SCALE: i64>(base: u32, n: i32) -> Option<i64> {
    let multiply = |a: i64, b: i64| {
        let product = a * b;
        (product % SCALE == 0 && product <= SCALE << 31).then_some(product / SCALE)
    };

    let mut base = base as i64;
    if n < 0 {
        // x^-n = (1 / x)^n
        if SCALE * SCALE % base != 0 {
            return None;
        }
        base = SCALE * SCALE / base;
        if base > 1 << 31 {
            return None;
        }
    }
    let mut exp = n.unsigned_abs();
    let mut result = SCALE;
    loop {
        if exp & 1 == 1 {
            result = multiply(result, base)?;
        }
        exp >>= 1;
        if exp == 0 {
            return Some(result);
        }
        base = multiply(base, base)?;
    }
}

/// Integer-only backend for the most constrained environments
///
/// Values are `i32` thousandths: steps of 0.001 between about -2 147 483 and
/// 2 147 483. Results outside that range saturate.
///
/// - `sin` and `cos` take milliradians and are within one step (0.001).
/// - `pow` is exact for integer powers the type can hold and otherwise within
///   one step plus 0.00001 % for exponents up to 8. A negative base takes only
///   integer exponents: with a fractional one the result is 0, as for `sqrt` of
///   a negative number. Zero to a negative power is the largest value.
/// - `atan2` gives milliradians and is within 0.000501 radians (half a step
///   from the rounding) for every pair of `i32`, `i32::MIN` included. Only the
///   ratio of `y` to `x` matters, so the arguments need no particular unit.
///   `atan2(0, 0)` is 0, and `atan2(0, x)` of a negative `x` is +3142.
/// - `tan` takes milliradians and is the quotient of sine and cosine, never above
///   100 (`100000`) in magnitude. Where the cosine is below 0.01, next to a right
///   angle, it is +100 or -100, with the sign of the true tangent for every `i32`
///   angle.
/// - `to_radians` and `to_degrees` are rounded to nearest: within 0.51 steps
///   (0.00051) of the exact product for every `i32`. Above about 37 480 radians
///   the degrees do not fit and saturate. One step of an angle in radians is
///   0.057 degrees.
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

/// A `Number` in milliradians as an angle with 28 fraction bits.
#[cfg(feature = "integer-math")]
#[inline]
fn integer_angle_q28(x: i32) -> i64 {
    ((x as i64) << 28) / INTEGER_SCALE as i64
}

/// A value with 30 fraction bits as a `Number` scaled by 1000.
#[cfg(feature = "integer-math")]
#[inline]
fn integer_from_q30(x: i64) -> i32 {
    round_div(x * INTEGER_SCALE as i64, 1 << 30) as i32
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
        scaled_pow::<{ INTEGER_SCALE as i64 }>(x, y)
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
        // Angles are in milliradians: radians * 1000.
        integer_from_q30(sin_q30(integer_angle_q28(x)))
    }

    #[inline]
    fn cos(&self, x: i32) -> i32 {
        // cos(x) = sin(x + π/2)
        integer_from_q30(sin_q30(integer_angle_q28(x) + FRAC_PI_2_Q28))
    }

    #[inline]
    fn tan(&self, x: i32) -> i32 {
        // 2 / (1000 π) with 72 fraction bits: quarter turns per milliradian.
        const QUARTER_TURNS_Q72: u64 = 3_006_351_875_360_769_256;

        let sin_x = self.sin(x);
        let cos_x = self.cos(x);

        if cos_x.abs() < 10 {
            // Avoid division by very small numbers
            if tan_is_positive(x < 0, x.unsigned_abs().into(), QUARTER_TURNS_Q72, 72) {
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
        raw_to_radians(degrees)
    }

    #[inline]
    fn to_degrees(&self, radians: i32) -> i32 {
        raw_to_degrees(radians)
    }

    #[inline]
    fn atan2(&self, y: i32, x: i32) -> i32 {
        // The result is in milliradians: radians * 1000.
        integer_from_q30(atan2_q30(
            y < 0,
            y.unsigned_abs().into(),
            x < 0,
            x.unsigned_abs().into(),
        ))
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
        let (sin_x, cos_x) = cordic_sin_cos(angle_q28(x));
        cordic_tan(sin_x, cos_x, i16f16_tan_is_positive(x))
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

/// Tangent from sine and cosine, ±100 where the cosine is about zero; there
/// `positive`, the sign of the true tangent, decides which.
#[cfg(feature = "cordic-math")]
fn cordic_tan(
    sin_x: fixed::types::I16F16,
    cos_x: fixed::types::I16F16,
    positive: bool,
) -> fixed::types::I16F16 {
    if cos_x.abs() < fixed::types::I16F16::from_num(0.001) {
        if positive {
            fixed::types::I16F16::from_num(100.0)
        } else {
            fixed::types::I16F16::from_num(-100.0)
        }
    } else {
        sin_x / cos_x
    }
}

/// CORDIC sine and cosine of an angle in radians with 28 fraction bits.
#[cfg(feature = "cordic-math")]
fn cordic_sin_cos(angle: i64) -> (fixed::types::I16F16, fixed::types::I16F16) {
    let wrapped = round_shift(wrap_angle_q28(angle), 12);
    cordic::sin_cos(fixed::types::I16F16::from_bits(wrapped as i32))
}

/// `f32` operations of the CORDIC backend.
///
/// With `cordic-math` as the active backend, [`crate::math::Number`] is `f32`.
/// Nothing saturates at the `I16F16` range: every function takes any finite
/// `f32`.
///
/// - `sin` and `cos` run CORDIC in `I16F16` on the angle reduced to one turn and
///   are within 0.0004. Above 2^24 radians neighbouring `f32` values are more
///   than one radian apart, so the result has no meaning there.
/// - `tan` is their quotient. Where the cosine is below 0.001, next to a right
///   angle, it is +100 or -100 instead, with the sign of the true tangent for
///   angles below 2^24 radians. Just outside that band the quotient is larger,
///   but never above 1000 in magnitude.
/// - `pow`, `sqrt`, `ln` and `log10` are within a few units in the last place
///   for moderate exponents. A power below about 1e-38 gives 0 and one above
///   the `f32` range gives infinity.
/// - `sqrt` of a negative number is 0, as is `pow` of a negative base with a
///   fractional exponent; `ln` and `log10` give -100 for zero and below.
/// - `atan2` is within 0.0000003 radians (measured 0.00000016, the resolution of
///   `f32` near π) for any pair of `f32`, subnormals included, and treats
///   infinities as IEEE 754 does. It does not tell -0 from 0: `atan2(±0, ±0)` is
///   0, and `atan2(±0, x)` of a negative `x` is +π. It uses no CORDIC.
/// - `to_radians` and `to_degrees` are within 1.5 units in the last place
///   (measured 0.63 and 1.42).
/// - NaN in gives NaN out, except for `min` and `max`, which return their
///   second argument if either argument is NaN: a NaN first argument is
///   dropped, a NaN second argument is returned.
#[cfg(feature = "cordic-math")]
impl MathBackend<f32> for CordicBackend {
    #[inline]
    fn sqrt(&self, x: f32) -> f32 {
        if x <= 0.0 {
            return 0.0;
        }
        if !x.is_finite() {
            return x;
        }
        // x = mantissa * 2^exponent with an even exponent; 30 more bits make
        // the integer root more precise than an f32.
        let (mut mantissa, mut exponent) = f32_parts(x);
        if exponent % 2 != 0 {
            mantissa <<= 1;
            exponent -= 1;
        }
        let root = isqrt_u64((mantissa as u64) << 30);
        root as f32 * f32_exp2(exponent / 2 - 15)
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
        super::floor_f32(x)
    }

    #[inline]
    fn ceil(&self, x: f32) -> f32 {
        -super::floor_f32(-x)
    }

    #[inline]
    fn pow(&self, x: f32, y: f32) -> f32 {
        if x.is_nan() || y.is_nan() {
            return f32::NAN;
        }
        if y == 0.0 {
            return 1.0;
        }
        if y == super::floor_f32(y) {
            // Integer power by squaring. From 2^24 on every f32 is even, and
            // so is the cap.
            let mut exp = (y.abs() as u32).min(1 << 30);
            let (mut result, mut base) = (1.0, x);
            while exp > 0 {
                if exp & 1 == 1 {
                    result *= base;
                }
                base *= base;
                exp >>= 1;
            }
            return if y < 0.0 { 1.0 / result } else { result };
        }
        if x <= 0.0 {
            return if x == 0.0 && y < 0.0 {
                f32::INFINITY
            } else {
                0.0
            };
        }

        // x^y = 2^(y * log2(x)). The product is at most 128 * f32::MAX; the
        // cast saturates.
        let log = (y * f32_log2_q26(x) as f32) as i64;
        let exponent = log >> 26;
        if exponent > 127 {
            f32::INFINITY
        } else if exponent < -126 {
            0.0
        } else {
            let mantissa = exp2_fraction_q30(log & ((1 << 26) - 1));
            mantissa as f32 * f32_exp2(-30) * f32_exp2(exponent as i32)
        }
    }

    #[inline]
    fn ln(&self, x: f32) -> f32 {
        const LN_2_Q30: i64 = 744_261_118;
        cordic_f32_log(x, LN_2_Q30)
    }

    #[inline]
    fn log10(&self, x: f32) -> f32 {
        const LOG10_2_Q30: i64 = 323_228_497;
        cordic_f32_log(x, LOG10_2_Q30)
    }

    #[inline]
    fn sin(&self, x: f32) -> f32 {
        cordic_f32_trig(x, |sin_x, _| sin_x)
    }

    #[inline]
    fn cos(&self, x: f32) -> f32 {
        cordic_f32_trig(x, |_, cos_x| cos_x)
    }

    #[inline]
    fn tan(&self, x: f32) -> f32 {
        cordic_f32_trig(x, |sin_x, cos_x| {
            // |x| = mantissa * 2^exponent
            let (mantissa, exponent) = f32_parts(x.abs());
            let shift = (63 - exponent).clamp(0, 127) as u32;
            let positive = tan_is_positive(x < 0.0, mantissa.into(), TWO_OVER_PI_Q63, shift);
            cordic_tan(sin_x, cos_x, positive)
        })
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
        if y.is_nan() || x.is_nan() {
            return f32::NAN;
        }
        // Only the ratio matters. Take both magnitudes as integers in the same
        // unit, the larger one in [2^30, 2^31); of the smaller one, bits below
        // that unit are dropped. No value saturates, and no sign is lost with
        // them.
        let (y_abs, x_abs) = (y.abs(), x.abs());
        let (y_magnitude, x_magnitude) = if y_abs.is_infinite() || x_abs.is_infinite() {
            // As in IEEE 754: an infinity is 1 next to a finite 0.
            (y_abs.is_infinite() as u64, x_abs.is_infinite() as u64)
        } else {
            let top = f32_parts(y_abs.max(x_abs)).1;
            let magnitude = |v: f32| {
                let (mantissa, exponent) = f32_parts(v);
                // A subnormal `top` shifts its mantissa up all the same.
                let shift = exponent - top + 7;
                if shift >= 0 {
                    (mantissa as u64) << shift
                } else {
                    (mantissa as u64) >> (-shift).min(63)
                }
            };
            (magnitude(y_abs), magnitude(x_abs))
        };
        let angle = atan2_q30(y < 0.0, y_magnitude, x < 0.0, x_magnitude);
        angle as f32 * f32_exp2(-30)
    }
}

/// A function of the CORDIC sine and cosine of an `f32` angle.
#[cfg(feature = "cordic-math")]
fn cordic_f32_trig(
    x: f32,
    f: impl FnOnce(fixed::types::I16F16, fixed::types::I16F16) -> fixed::types::I16F16,
) -> f32 {
    if x.is_nan() {
        return f32::NAN;
    }
    // Exact for every f32 that has a meaningful sine; the cast saturates, and
    // `max` keeps the value negatable.
    let angle = ((x * (1u32 << 28) as f32) as i64).max(-i64::MAX);
    let (sin_x, cos_x) = cordic_sin_cos(angle);
    f(sin_x, cos_x).to_num()
}

/// `factor * log2(x)`, `factor` having 30 fraction bits; -100 for `x <= 0`.
#[cfg(feature = "cordic-math")]
fn cordic_f32_log(x: f32, factor: i64) -> f32 {
    if x <= 0.0 {
        return -100.0; // Approximate -infinity
    }
    if !x.is_finite() {
        return x;
    }
    // |log2(x)| < 150, so the product stays below 2^63 for factors up to
    // ln(2). Rounding only once makes the logarithm of a power of ten exact.
    (f32_log2_q26(x) * factor) as f32 * f32_exp2(-56)
}

/// Base-2 logarithm of a positive, finite `f32`, with 26 fraction bits.
#[cfg(feature = "cordic-math")]
fn f32_log2_q26(x: f32) -> i64 {
    let (mantissa, exponent) = f32_parts(x);
    log2_q26(mantissa) + ((exponent as i64) << 26)
}

/// `(m, e)` with `x = m * 2^e` for a positive, finite `f32`.
#[cfg(feature = "cordic-math")]
fn f32_parts(x: f32) -> (u32, i32) {
    let bits = x.to_bits();
    let fraction = bits & 0x007f_ffff;
    match (bits >> 23) as i32 {
        0 => (fraction, -149), // subnormal
        exponent => (fraction | 0x0080_0000, exponent - 150),
    }
}

/// `2^e` for `e` in -126..=127.
#[cfg(feature = "cordic-math")]
#[inline]
fn f32_exp2(e: i32) -> f32 {
    f32::from_bits(((e + 127) as u32) << 23)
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
