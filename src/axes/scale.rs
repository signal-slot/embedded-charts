//! Axis scale implementations for different transformation types

use crate::error::{ChartError, ChartResult};
use core::fmt::Debug;

// `Box` is only needed for the heap-allocated custom scale variant
#[cfg(feature = "alloc")]
use alloc::boxed::Box;

// Import math traits based on feature flags. Unused in builds where the
// inherent `f32` methods are already available (e.g. test builds).
#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use crate::math::f32ops::F32Ops;

/// `value` as `3.0e38`, for values whose plain form is too long or shows none
/// of their digits.
fn short_exponent(value: f32) -> heapless::String<16> {
    let mut s = heapless::String::new();
    let _ = write!(s, "{value:.1e}");
    s
}

/// `value` with `decimals` places, in exponent form if `exponent_form`.
fn write_places(
    value: f32,
    decimals: usize,
    exponent_form: bool,
) -> Result<heapless::String<16>, core::fmt::Error> {
    let mut text = heapless::String::new();
    if exponent_form {
        write!(text, "{value:.decimals$e}")?;
    } else {
        write!(text, "{value:.decimals$}")?;
    }
    Ok(text)
}

/// `value`, 1000 or more in magnitude, in thousands with `decimals` places (at
/// least 1): 16384200 is `16384.20`.
///
/// The digits are those of `value` itself. `value / 1000.0` is rounded to an
/// `f32`, and from the second place on its error can show.
fn write_thousands(value: f32, decimals: usize) -> Result<heapless::String<16>, core::fmt::Error> {
    // The cast only drops the fraction, so the exponent is exact
    let whole = value.abs() as u64;
    let (mut exponent, mut next) = (3, 10_000u64);
    // No label has room for more than 18
    while whole >= next && exponent < 18 {
        // Times ten, without the code of a 64-bit multiplication
        next = (next << 3) + (next << 1);
        exponent += 1;
    }
    // Exponent form rounds to a number of digits, also left of the point
    let precision = exponent - 3 + decimals;
    let mut exact = heapless::String::<24>::new();
    write!(exact, "{value:.precision$e}")?;

    let mut text = heapless::String::new();
    let mut push = |byte: u8| text.push(byte as char).map_err(|_| core::fmt::Error);
    let mut bytes = exact.bytes();
    let mut digits = heapless::Vec::<u8, 24>::new();
    for byte in bytes.by_ref().take_while(|&byte| byte != b'e') {
        match byte {
            b'-' => push(byte)?,
            b'.' => {}
            _ => digits.push(byte).map_err(|_| core::fmt::Error)?,
        }
    }
    // Rounding can raise the exponent, as from 9999.96 to 1.0000e4
    let exponent = bytes.fold(0, |n, digit| n * 10 + usize::from(digit - b'0'));
    // The point moves from after the first digit to before the thousands.
    // After a rounding up, the digits end one place early, on a zero.
    let mut digits = digits.iter().copied();
    for _ in 0..exponent - 2 {
        push(digits.next().unwrap_or(b'0'))?;
    }
    push(b'.')?;
    for _ in 0..decimals {
        push(digits.next().unwrap_or(b'0'))?;
    }
    Ok(text)
}

/// `number` without up to `spare` of the zeros at the end of its places, and
/// then `suffix`: `2.50` is written as `2.5` and, with `spare` 2, `3.00` as
/// `3`.
fn trim_places(
    number: &str,
    mut spare: usize,
    suffix: &str,
) -> Result<heapless::String<16>, core::fmt::Error> {
    // The number ends before the `e`, if there is one
    let bytes = number.as_bytes();
    let exponent_at = bytes.iter().position(|&b| b == b'e').unwrap_or(bytes.len());
    let mut end = exponent_at;
    while spare > 0 && bytes[end - 1] == b'0' {
        end -= 1;
        spare -= 1;
    }
    if bytes[end - 1] == b'.' {
        end -= 1;
    }

    let mut s = heapless::String::new();
    for &byte in bytes[..end]
        .iter()
        .chain(&bytes[exponent_at..])
        .chain(suffix.as_bytes())
    {
        // The text is ASCII
        s.push(byte as char).map_err(|_| core::fmt::Error)?;
    }
    Ok(s)
}

/// The exponent of `value` in exponent form: 0 for 2.5, -3 for 0.004 and 2
/// for 250. Not below -45 or above `most`; `value` must be positive.
fn exponent_of(mut value: f32, most: i32) -> i32 {
    let mut exponent = 0;
    while value < 1.0 && exponent > -45 {
        value *= 10.0;
        exponent -= 1;
    }
    while value >= 10.0 && exponent < most {
        value /= 10.0;
        exponent += 1;
    }
    exponent
}

/// Trait for axis scale transformations
pub trait ScaleTransform: Debug {
    /// Transform a data value to normalized coordinates [0, 1]
    fn transform(&self, value: f32) -> ChartResult<f32>;

    /// Inverse transform from normalized coordinates [0, 1] to data value
    fn inverse(&self, normalized: f32) -> ChartResult<f32>;

    /// Get tick values for this scale, at most 16
    ///
    /// What `count` means depends on the scale. [`LinearScale`] and
    /// [`CustomScale`] return `count` evenly spaced ticks, or 16 if `count` is
    /// larger, without rounding them to round numbers. A `count` of 0 gives no
    /// ticks, and 1 gives the middle of the range. [`LogarithmicScale`] ignores
    /// `count`.
    fn get_ticks(&self, count: usize) -> ChartResult<heapless::Vec<f32, 16>>;

    /// Format a value for display on this scale
    fn format_value(&self, value: f32) -> heapless::String<16>;
}

/// Configuration for axis scales
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct ScaleConfig {
    /// Minimum value of the scale domain
    pub min: f32,
    /// Maximum value of the scale domain
    pub max: f32,
    /// Whether a [`LinearScale`] widens its limits to include zero: a `min`
    /// above zero or a `max` below zero becomes zero.
    ///
    /// It has no effect on the other scales. A logarithmic scale cannot contain
    /// zero, and a [`CustomScale`] maps values with its own functions.
    pub include_zero: bool,
    /// Stored only: no scale reads it, so it does not round or pad `min` and
    /// `max`
    pub nice_bounds: bool,
}

impl Default for ScaleConfig {
    fn default() -> Self {
        Self {
            min: 0.0,
            max: 100.0,
            include_zero: false,
            nice_bounds: true,
        }
    }
}

impl ScaleConfig {
    /// Create a scale configuration for the domain `min..max`
    ///
    /// `include_zero` is `false` and `nice_bounds` is `true`, as in `Default`.
    pub fn new(min: f32, max: f32) -> Self {
        Self {
            min,
            max,
            ..Self::default()
        }
    }

    /// Set [`include_zero`](Self::include_zero), which only [`LinearScale`]
    /// reads
    pub fn with_include_zero(mut self, include_zero: bool) -> Self {
        self.include_zero = include_zero;
        self
    }

    /// Set [`nice_bounds`](Self::nice_bounds), which no scale reads
    pub fn with_nice_bounds(mut self, nice_bounds: bool) -> Self {
        self.nice_bounds = nice_bounds;
        self
    }
}

/// Rejects limits that are not finite numbers or give an empty range.
fn check_limits(config: &ScaleConfig) -> ChartResult<()> {
    // NaN compares false either way, so `min >= max` alone would let it pass.
    if !config.min.is_finite() || !config.max.is_finite() || config.min >= config.max {
        return Err(ChartError::InvalidRange);
    }
    Ok(())
}

/// The point `t` (0 to 1) of the way from `min` to `max`, without `max - min`,
/// which can overflow.
fn between(min: f32, max: f32, t: f32) -> f32 {
    min * (1.0 - t) + max * t
}

/// Linear scale transformation
#[derive(Debug, Clone)]
pub struct LinearScale {
    config: ScaleConfig,
    range: f32,
}

impl LinearScale {
    /// Create a new linear scale
    ///
    /// With [`include_zero`](ScaleConfig::include_zero), the limits are widened
    /// to include zero, and the scale works with these limits throughout. The
    /// limits as given are checked first.
    ///
    /// # Errors
    ///
    /// `InvalidRange` if a limit is NaN or infinite, or if `min` is not below
    /// `max`.
    pub fn new(mut config: ScaleConfig) -> ChartResult<Self> {
        check_limits(&config)?;

        // Compared, so that a limit of -0.0 keeps its sign
        if config.include_zero {
            if config.min > 0.0 {
                config.min = 0.0;
            }
            if config.max < 0.0 {
                config.max = 0.0;
            }
        }

        // Infinite if the limits are more than `f32::MAX` apart
        let range = config.max - config.min;
        Ok(Self { config, range })
    }
}

impl ScaleTransform for LinearScale {
    fn transform(&self, value: f32) -> ChartResult<f32> {
        if value.is_nan() || value.is_infinite() {
            return Err(ChartError::InvalidData);
        }

        let min = self.config.min;
        let normalized = if self.range.is_finite() {
            (value - min) / self.range
        } else {
            // Halve the operands so that the differences stay finite
            (value * 0.5 - min * 0.5) / (self.config.max * 0.5 - min * 0.5)
        };
        Ok(normalized.clamp(0.0, 1.0))
    }

    fn inverse(&self, normalized: f32) -> ChartResult<f32> {
        if !(0.0..=1.0).contains(&normalized) {
            return Err(ChartError::InvalidRange);
        }

        // Rounding can miss `max`, on either side
        if normalized == 1.0 {
            return Ok(self.config.max);
        }

        let value = self.config.min + normalized * self.range;
        let value = if value.is_finite() {
            value
        } else {
            between(self.config.min, self.config.max, normalized)
        };
        Ok(value.min(self.config.max))
    }

    /// Evenly spaced ticks from `min` to `max`
    ///
    /// Returns `count` ticks, but at most 16. From two ticks on, they are
    /// spread over the whole range: the first one is `min` and the last one is
    /// exactly `max`. A `count` of 1 gives the middle of the range instead, and
    /// 0 gives no ticks. No tick is outside the limits.
    fn get_ticks(&self, count: usize) -> ChartResult<heapless::Vec<f32, 16>> {
        let mut ticks = heapless::Vec::new();

        if count == 0 {
            return Ok(ticks);
        }

        if count == 1 {
            let middle = (self.config.min + self.config.max) / 2.0;
            let _ = ticks.push(if middle.is_finite() {
                middle
            } else {
                between(self.config.min, self.config.max, 0.5)
            });
            return Ok(ticks);
        }

        // The step must use the number of ticks that fit, not the number asked
        // for, or they would stop short of `max`.
        let count = count.min(ticks.capacity());
        let step = self.range / (count - 1) as f32;
        for i in 0..count - 1 {
            let mut tick = self.config.min + (i as f32) * step;
            if !tick.is_finite() {
                let t = i as f32 / (count - 1) as f32;
                tick = between(self.config.min, self.config.max, t);
            }
            // A step rounded up can pass `max`
            let _ = ticks.push(tick.min(self.config.max));
        }
        // Not computed from the step, which can miss `max` by rounding
        let _ = ticks.push(self.config.max);

        Ok(ticks)
    }

    /// The usual forms are `1.5k` from 1000, `25` from 1, `0.25` from 0.01
    /// and `2.5e-3` below. On a narrow scale, the values between its limits
    /// (or just beside them) get more places, so that up to 16 evenly spaced
    /// ticks read differently: on 2..3 the value 2.5 is `2.5` and not `2`.
    /// Zeros that the usual form does not have are left out, so 2 stays `2`.
    ///
    /// Ticks can still share a label where they are fewer than 20 `f32` steps
    /// apart, and from about 1e15, where the plain form is too long and the
    /// label is like `4.2e37`.
    fn format_value(&self, value: f32) -> heapless::String<16> {
        let mut s = heapless::String::new();
        if value == 0.0 {
            let _ = s.push('0');
            return s;
        }
        if !value.is_finite() {
            let _ = write!(s, "{value}");
            return s;
        }

        // Places that tell apart two values a sixteenth of the range apart.
        // The last tick of `get_ticks` can pass `max` by rounding.
        // (An infinite range counts as a wide one.)
        let sixteenth = self.range / 16.0;
        let (low, high) = (self.config.min - sixteenth, self.config.max + sixteenth);
        let places = if value >= low && value <= high {
            -exponent_of(sixteenth, 3)
        } else {
            // Not a tick of this scale: the usual form
            -3
        };
        let magnitude = value.abs();
        // (places of the usual form, places for this range)
        let (least, places, exponent_form, suffix) = if magnitude >= 1000.0 {
            (1, places + 3, false, "k")
        } else if magnitude >= 1.0 {
            (0, places, false, "")
        } else if magnitude >= 0.01 {
            (2, places, false, "")
        } else {
            (1, places + exponent_of(magnitude, 0), true, "")
        };
        let places = places.clamp(least, 9) as usize;
        let number = if magnitude >= 1000.0 {
            write_thousands(value, places)
        } else {
            write_places(value, places, exponent_form)
        };
        // Too long for the label: the short form
        number
            .and_then(|number| trim_places(&number, places - least as usize, suffix))
            .unwrap_or_else(|_| short_exponent(value))
    }
}

/// Logarithmic scale transformation
///
/// It cannot contain zero, so [`ScaleConfig::include_zero`] has no effect on it.
///
/// Limits may be as small as `f32` allows. But with the `fixed-point`,
/// `integer-math` and `cordic-math` backends, or with none, powers below
/// `f32::MIN_POSITIVE` (about 1.2e-38) round to zero: `inverse` then returns
/// `min`. `get_ticks` does not use the backend and has its ticks there too.
#[derive(Debug, Clone)]
pub struct LogarithmicScale {
    config: ScaleConfig,
    base: f32,
    log_min: f32,
    #[allow(dead_code)]
    log_max: f32,
    log_range: f32,
}

impl LogarithmicScale {
    /// Create a new logarithmic scale with specified base
    ///
    /// # Errors
    ///
    /// - `InvalidRange` if a limit is NaN, infinite, zero or negative, or if
    ///   `min` is not below `max`
    /// - `InvalidConfiguration` if `base` is NaN, infinite, zero, negative or 1
    pub fn new(config: ScaleConfig, base: f32) -> ChartResult<Self> {
        check_limits(&config)?;

        if config.min <= 0.0 {
            return Err(ChartError::InvalidRange);
        }

        if !base.is_finite() || base <= 0.0 || base == 1.0 {
            return Err(ChartError::InvalidConfiguration);
        }

        #[cfg(feature = "std")]
        let (log_min, log_max) = (config.min.log(base), config.max.log(base));

        #[cfg(not(feature = "std"))]
        let (log_min, log_max) = (config.min.log(base), config.max.log(base));
        let log_range = log_max - log_min;

        Ok(Self {
            config,
            base,
            log_min,
            log_max,
            log_range,
        })
    }

    /// Create a logarithmic scale with base 10
    pub fn base10(config: ScaleConfig) -> ChartResult<Self> {
        Self::new(config, 10.0)
    }

    /// Create a logarithmic scale with base e (natural logarithm)
    pub fn natural(config: ScaleConfig) -> ChartResult<Self> {
        Self::new(config, core::f32::consts::E)
    }

    /// Whether the logarithms of the limits differ, in the right order. For
    /// limits a few `f32` steps apart they can be equal, or swapped by the
    /// error of an approximate logarithm. So short a range is linear.
    fn log_resolves_range(&self) -> bool {
        if self.base > 1.0 {
            self.log_range > 0.0
        } else {
            self.log_range < 0.0
        }
    }
}

impl ScaleTransform for LogarithmicScale {
    fn transform(&self, value: f32) -> ChartResult<f32> {
        if value <= 0.0 {
            return Err(ChartError::InvalidData);
        }

        if value.is_nan() || value.is_infinite() {
            return Err(ChartError::InvalidData);
        }

        if !self.log_resolves_range() {
            let (min, max) = (self.config.min, self.config.max);
            return Ok(((value - min) / (max - min)).clamp(0.0, 1.0));
        }

        #[cfg(feature = "std")]
        let log_value = value.log(self.base);

        #[cfg(not(feature = "std"))]
        let log_value = value.log(self.base);
        let normalized = (log_value - self.log_min) / self.log_range;
        Ok(normalized.clamp(0.0, 1.0))
    }

    fn inverse(&self, normalized: f32) -> ChartResult<f32> {
        if !(0.0..=1.0).contains(&normalized) {
            return Err(ChartError::InvalidRange);
        }

        let (min, max) = (self.config.min, self.config.max);
        if !self.log_resolves_range() {
            return Ok((min + normalized * (max - min)).min(max));
        }

        let log_value = self.log_min + normalized * self.log_range;
        #[cfg(feature = "std")]
        let result = self.base.powf(log_value);

        #[cfg(not(feature = "std"))]
        let result = self.base.powf(log_value);

        // The power is rounded: it can lie outside the limits, and near the ends
        // of the `f32` range it can be infinite or zero.
        Ok(result.clamp(min, max))
    }

    /// The powers of the base inside the limits, in ascending order
    ///
    /// With more than 16 powers, only every second, third, ... one is
    /// returned, evenly over the whole range. A base-10 scale also gets the
    /// ticks at 2 to 9 times each power, also of a power below `min`, but only
    /// if all of them fit in 16. `count` is not used: there can be fewer or
    /// more ticks than it asks for, never more than 16, and none if nothing of
    /// the above is inside the limits.
    fn get_ticks(&self, _count: usize) -> ChartResult<heapless::Vec<f32, 16>> {
        let powers = LogPowers::new(self.base, self.config.min, self.config.max);
        if self.base == 10.0 {
            if let Some(ticks) = powers.with_multiples() {
                return Ok(ticks);
            }
        }
        Ok(powers.thinned(16).collect())
    }

    fn format_value(&self, value: f32) -> heapless::String<16> {
        let mut s = heapless::String::new();

        // For base 10, use scientific notation for round powers
        let base10 = self.base == 10.0;
        if base10 && value < 1000.0 {
            let log_value = value.log10();
            if (log_value - log_value.round()).abs() < 0.01 {
                // Adding 0.0 turns the -0.0 of a value just below 1 into 0.0
                let _ = write!(s, "10^{:.0}", log_value.round() + 0.0);
                return s;
            }
        }

        // One decimal shows nothing of a value below 0.095, two decimals
        // nothing of one below 0.0095
        let magnitude = value.abs();
        let written = if value != 0.0 && magnitude < 0.0095 {
            Err(core::fmt::Error)
        } else if value >= 1000.0 {
            write!(s, "{value:.0}")
        } else if value >= 1.0 || (base10 && !(value != 0.0 && magnitude < 0.095)) {
            write!(s, "{value:.1}")
        } else {
            write!(s, "{value:.2}")
        };
        if written.is_err() {
            return short_exponent(value);
        }

        s
    }
}

/// The whole powers of a base inside a range: the positions of logarithmic
/// ticks.
///
/// Powers are multiplied out as [`Wide`] numbers, not taken from the maths
/// backend. So every backend gives the same ticks, and powers of ten are the
/// `f32` nearest to them.
pub(crate) struct LogPowers {
    /// The base, above 1, and its reciprocal for negative exponents. A base
    /// below 1 has the same powers as its reciprocal, so the two are swapped.
    bases: [Wide; 2],
    min: f32,
    max: f32,
    /// Lowest and highest exponent in the range; `first > last` if none is
    first: i32,
    last: i32,
}

impl LogPowers {
    /// `base` must be positive and not 1, and `0 < min <= max`.
    pub(crate) fn new(base: f32, min: f32, max: f32) -> Self {
        let (wide, reciprocal) = (Wide::new(base), Wide::new(base).reciprocal());
        let (base, inverse) = if base < 1.0 {
            (reciprocal, wide)
        } else {
            (wide, reciprocal)
        };
        let max = max.min(f32::MAX);
        let mut powers = Self {
            bases: [base, inverse],
            min,
            max,
            // One further out each, for a limit that is itself a power
            first: Self::exponent_below(base, min) - 1,
            last: Self::exponent_below(base, max) + 1,
        };
        while powers.first <= powers.last && powers.tick(powers.first, 1).is_none() {
            powers.first += 1;
        }
        while powers.first <= powers.last && powers.tick(powers.last, 1).is_none() {
            powers.last -= 1;
        }
        powers
    }

    /// The exponent of the highest power up to `value`, or one less.
    fn exponent_below(base: Wide, value: f32) -> i32 {
        // Below 1, the powers that take `value` up to 1 are counted
        let (mut product, limit) = if value < 1.0 {
            (Wide::new(value), Wide::ONE)
        } else {
            (Wide::ONE, Wide::new(value))
        };
        let mut exponent = 0;
        let (mut power, mut n) = (base, 1);
        // Multiplies by base, base^2, base^4, ... and starts again when one is
        // too much, until `base` itself is
        loop {
            let next = product.times(power);
            if next <= limit {
                product = next;
                exponent += n;
                power = power.times(power);
                n *= 2;
            } else if n > 1 {
                (power, n) = (base, 1);
            } else {
                break;
            }
        }
        if value < 1.0 {
            -exponent - 1
        } else {
            exponent
        }
    }

    /// `factor` times the power `exponent`, if that is inside the range.
    /// `factor` must be below 32.
    ///
    /// A limit such as `E.powi(3)` can miss the power it stands for by a
    /// rounding error, which grows with the exponent. The limit is the tick
    /// then.
    fn tick(&self, exponent: i32, factor: u8) -> Option<f32> {
        debug_assert!((1..32).contains(&factor));
        let mut power = Wide::ONE;
        let mut square = self.bases[usize::from(exponent < 0)];
        let mut rest = exponent.unsigned_abs();
        while rest > 0 {
            if rest & 1 == 1 {
                power = power.times(square);
            }
            square = square.times(square);
            rest >>= 1;
        }

        let value = power
            .times(Wide {
                exponent: -59,
                mantissa: u64::from(factor) << 59,
            })
            .to_f32();
        let slack = ((exponent.unsigned_abs() + 1) as f32 * f32::EPSILON).min(1e-5);
        let inside = value.clamp(self.min, self.max);
        ((value - inside).abs() <= inside * slack).then_some(inside)
    }

    /// At most `limit` powers, evenly spread: every power if they fit,
    /// otherwise those whose exponent is a multiple of 2, 3, ...
    pub(crate) fn thinned(&self, limit: usize) -> impl Iterator<Item = f32> + '_ {
        let stride = self.stride(limit);
        let start = self.first + (-self.first).rem_euclid(stride as i32);
        let mut previous = 0.0;
        (start..=self.last)
            .step_by(stride as usize)
            .filter_map(|exponent| self.tick(exponent, 1))
            // Powers of a base close to 1 can round to the same `f32`
            .filter(move |&tick| core::mem::replace(&mut previous, tick) < tick)
    }

    /// Distance between the exponents of [`thinned`](Self::thinned): 1 if
    /// at most `limit` powers are in the range.
    fn stride(&self, limit: usize) -> u32 {
        if self.first > self.last {
            return 1; // No power at all, so none is left out
        }
        // The exponents of a base close to 1 can be more than `i32::MAX` apart
        self.last.abs_diff(self.first) / limit.clamp(1, 32) as u32 + 1
    }

    /// The whole multiples of every power that are below the next power and
    /// inside the range, in ascending order: 2, 3, ... 9, 20, 30, ... for
    /// base 10. Also those of the power below the range.
    ///
    /// Nothing if [`thinned`](Self::thinned) leaves out powers for this
    /// `limit`, for base 2 and for bases above 32.
    pub(crate) fn multiples(&self, limit: usize) -> impl Iterator<Item = f32> + '_ {
        let base = self.bases[0];
        let wanted = self.stride(limit) == 1 && base <= Wide::THIRTY_TWO;
        let exponents = Self::exponent_below(base, self.min)..=self.last;
        // `take(0)` ends at once, however many exponents there are
        let (count, highest) = if wanted {
            // The whole part. A base such as `1000f32.powf(1.0 / 3.0)` can miss
            // its whole number by a rounding error: its tenth multiple is the
            // next power, not a tick beside it
            let end = base.times(Wide::JUST_BELOW_ONE);
            // Below 1, for a base close to 1, the shift is by all 64 bits
            let whole = end.mantissa.checked_shr(-end.exponent as u32);
            (usize::MAX, whole.unwrap_or(0) as u8)
        } else {
            (0, 0)
        };
        exponents.take(count).flat_map(move |exponent| {
            (2..=highest).filter_map(move |factor| self.tick(exponent, factor))
        })
    }

    /// Every power with its multiples from 2 to 9, for base 10. `None` if they
    /// are more than 16.
    fn with_multiples(&self) -> Option<heapless::Vec<f32, 16>> {
        let mut ticks = heapless::Vec::new();
        // The multiples of a power below the range can be inside it
        for exponent in Self::exponent_below(self.bases[0], self.min)..=self.last {
            for tick in (1..10).filter_map(|factor| self.tick(exponent, factor)) {
                if ticks.last().is_none_or(|&last| last < tick) {
                    ticks.push(tick).ok()?;
                }
            }
        }
        Some(ticks)
    }
}

/// A positive number, `mantissa * 2^exponent`.
///
/// 64 bits keep the error of a power far below half a step of `f32`, and take
/// less code than the arithmetic of `f64` on chips without it.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Wide {
    // First, as numbers are compared by their exponent, then their mantissa
    exponent: i32,
    /// The highest bit is set
    mantissa: u64,
}

impl Wide {
    const ONE: Self = Self {
        exponent: -63,
        mantissa: 1 << 63,
    };
    const THIRTY_TWO: Self = Self {
        exponent: -58,
        mantissa: 1 << 63,
    };
    /// `1 - 1e-5`
    const JUST_BELOW_ONE: Self = Self {
        exponent: -64,
        mantissa: u64::MAX - u64::MAX / 100_000,
    };

    /// `value` must be positive and finite.
    #[inline(never)]
    fn new(value: f32) -> Self {
        let bits = value.to_bits();
        // Subnormal numbers have no hidden bit
        let (mantissa, exponent) = match bits >> 23 {
            0 => (bits, -149),
            field => (bits & 0x7f_ffff | 0x80_0000, field as i32 - 150),
        };
        // The product sets the highest bit
        Self::ONE.times(Self {
            exponent: exponent - 40,
            mantissa: u64::from(mantissa) << 40,
        })
    }

    /// `1 / value`, rounded down.
    fn reciprocal(self) -> Self {
        let (divisor, exponent) = ((self.mantissa >> 40) as i32, self.exponent + 40);
        // Long division of 2^23, bit by bit until the highest one is set
        let (mut mantissa, mut exponent) = (0u64, -exponent - 22);
        let mut rest = 0x80_0000;
        while mantissa >> 63 == 0 {
            // A negative difference has the highest bit set
            let less = rest - divisor;
            let fits = less >= 0;
            if fits {
                rest = less;
            }
            mantissa = mantissa << 1 | u64::from(fits);
            rest <<= 1;
            exponent -= 1;
        }
        Self { exponent, mantissa }
    }

    /// The product, rounded down. The highest bit of one of the two may be
    /// missing.
    #[inline(never)]
    fn times(self, other: Self) -> Self {
        let (a, b) = (self.mantissa >> 32, self.mantissa & 0xffff_ffff);
        let (c, d) = (other.mantissa >> 32, other.mantissa & 0xffff_ffff);
        // The upper half; `b * d` is too small to matter
        let mut mantissa = a * c + ((a * d) >> 32) + ((b * c) >> 32);
        let mut exponent = self.exponent + other.exponent + 64;
        while mantissa >> 63 == 0 {
            mantissa <<= 1;
            exponent -= 1;
        }
        Self { exponent, mantissa }
    }

    /// The nearest `f32`: 0 or infinite outside its range.
    fn to_f32(self) -> f32 {
        // 32 bits, the last one set if any bit below it is
        let bits = (self.mantissa >> 32) as u32 | u32::from(self.mantissa as u32 != 0);
        // As the exponent is stored in an `f32`; below 1 for subnormal numbers
        let field = self.exponent + 190;
        let dropped = 8 + (1 - field).max(0);
        if field > 254 {
            return f32::INFINITY;
        }
        if dropped > 32 {
            return 0.0;
        }
        // One bit more than is kept, to round to the nearest, or to even
        let half = bits >> (dropped - 1);
        let below = u32::from(bits & ((1 << (dropped - 1)) - 1) != 0);
        let rounded = (half >> 1) + (half & (half >> 1 | below) & 1);
        // A carry goes into the exponent, where it belongs
        f32::from_bits(((field.max(1) as u32 - 1) << 23) + rounded)
    }
}

/// Custom scale with user-defined transformation functions
pub struct CustomScale<F, I>
where
    F: Fn(f32) -> ChartResult<f32>,
    I: Fn(f32) -> ChartResult<f32>,
{
    config: ScaleConfig,
    transform_fn: F,
    inverse_fn: I,
}

impl<F, I> core::fmt::Debug for CustomScale<F, I>
where
    F: Fn(f32) -> ChartResult<f32>,
    I: Fn(f32) -> ChartResult<f32>,
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("CustomScale")
            .field("config", &self.config)
            .field("transform_fn", &"<function>")
            .field("inverse_fn", &"<function>")
            .finish()
    }
}

impl<F, I> CustomScale<F, I>
where
    F: Fn(f32) -> ChartResult<f32>,
    I: Fn(f32) -> ChartResult<f32>,
{
    /// Create a new custom scale with user-defined functions
    ///
    /// The limits are not checked here. `transform` and `inverse` only call
    /// the functions, but `get_ticks` uses the limits: it returns
    /// `InvalidRange` for limits that [`LinearScale::new`] refuses.
    /// [`ScaleConfig::include_zero`] has no effect on a custom scale.
    pub fn new(config: ScaleConfig, transform_fn: F, inverse_fn: I) -> Self {
        Self {
            config,
            transform_fn,
            inverse_fn,
        }
    }
}

impl<F, I> ScaleTransform for CustomScale<F, I>
where
    F: Fn(f32) -> ChartResult<f32>,
    I: Fn(f32) -> ChartResult<f32>,
{
    fn transform(&self, value: f32) -> ChartResult<f32> {
        (self.transform_fn)(value)
    }

    fn inverse(&self, normalized: f32) -> ChartResult<f32> {
        (self.inverse_fn)(normalized)
    }

    fn get_ticks(&self, count: usize) -> ChartResult<heapless::Vec<f32, 16>> {
        // For custom scales, use linear tick generation in the domain
        LinearScale::new(self.config.with_include_zero(false))?.get_ticks(count)
    }

    fn format_value(&self, value: f32) -> heapless::String<16> {
        // Use default formatting for custom scales
        let mut s = heapless::String::new();
        // Two decimals show nothing of a smaller value
        let too_small = value != 0.0 && value.abs() < 0.0095;
        if too_small || write!(s, "{value:.2}").is_err() {
            return short_exponent(value);
        }
        s
    }
}

/// Enumeration of available scale types
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub enum AxisScaleType {
    /// Linear scale (default)
    #[default]
    Linear,
    /// Logarithmic scale with base 10
    Log10,
    /// Logarithmic scale with base e
    LogE,
    /// Logarithmic scale with custom base
    LogBase(f32),
    /// Custom scale (requires transformation functions)
    Custom,
}

/// Main axis scale container
#[derive(Debug)]
#[non_exhaustive]
pub enum AxisScale {
    /// Linear scale transformation
    Linear(LinearScale),
    /// Logarithmic scale transformation
    Logarithmic(LogarithmicScale),
    /// Custom scale with user-defined transformation
    ///
    /// Requires the `alloc` feature (enabled by `std`).
    #[cfg(feature = "alloc")]
    Custom(Box<dyn ScaleTransform>),
}

impl AxisScale {
    /// Create a new axis scale of the specified type
    ///
    /// # Errors
    ///
    /// The errors of [`LinearScale::new`] or [`LogarithmicScale::new`].
    /// `InvalidConfiguration` for [`AxisScaleType::Custom`]: with the `alloc`
    /// feature, build `AxisScale::Custom` from a boxed [`ScaleTransform`]
    /// instead.
    pub fn new(scale_type: AxisScaleType, config: ScaleConfig) -> ChartResult<Self> {
        match scale_type {
            AxisScaleType::Linear => Ok(Self::Linear(LinearScale::new(config)?)),
            AxisScaleType::Log10 => Ok(Self::Logarithmic(LogarithmicScale::base10(config)?)),
            AxisScaleType::LogE => Ok(Self::Logarithmic(LogarithmicScale::natural(config)?)),
            AxisScaleType::LogBase(base) => {
                Ok(Self::Logarithmic(LogarithmicScale::new(config, base)?))
            }
            AxisScaleType::Custom => Err(ChartError::InvalidConfiguration),
        }
    }

    /// Transform a value using this scale
    pub fn transform(&self, value: f32) -> ChartResult<f32> {
        match self {
            Self::Linear(scale) => scale.transform(value),
            Self::Logarithmic(scale) => scale.transform(value),
            #[cfg(feature = "alloc")]
            Self::Custom(scale) => scale.transform(value),
        }
    }

    /// Inverse transform a normalized value
    pub fn inverse(&self, normalized: f32) -> ChartResult<f32> {
        match self {
            Self::Linear(scale) => scale.inverse(normalized),
            Self::Logarithmic(scale) => scale.inverse(normalized),
            #[cfg(feature = "alloc")]
            Self::Custom(scale) => scale.inverse(normalized),
        }
    }

    /// Get tick values for this scale
    pub fn get_ticks(&self, count: usize) -> ChartResult<heapless::Vec<f32, 16>> {
        match self {
            Self::Linear(scale) => scale.get_ticks(count),
            Self::Logarithmic(scale) => scale.get_ticks(count),
            #[cfg(feature = "alloc")]
            Self::Custom(scale) => scale.get_ticks(count),
        }
    }

    /// Format a value for display
    pub fn format_value(&self, value: f32) -> heapless::String<16> {
        match self {
            Self::Linear(scale) => scale.format_value(value),
            Self::Logarithmic(scale) => scale.format_value(value),
            #[cfg(feature = "alloc")]
            Self::Custom(scale) => scale.format_value(value),
        }
    }
}

// Helper for write! macro in no_std
use core::fmt::Write;

#[cfg(test)]
mod tests {
    use super::*;

    /// The product of two `f32` is exact in `f64`, so its conversion shows the
    /// right rounding: to even, to subnormal numbers, to 0 and to infinity.
    #[test]
    fn wide_numbers_round_like_f64() {
        let mut seed = 1u64;
        let mut random = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as u32
        };
        for i in 0..200_000 {
            // Few bits in every second pair, for products between two `f32`
            let mask = if i % 2 == 0 { !0 } else { !0 << 11 };
            let mut positive = || f32::from_bits((random() & mask) % 0x7f7f_ffff + 1);
            let (a, b) = (positive(), positive());
            let (wide, exact) = (Wide::new(a), f64::from(a));
            let product = wide.times(Wide::new(b)).to_f32();
            assert_eq!(product, (exact * f64::from(b)) as f32, "{a:e} * {b:e}");
            assert_eq!(wide.to_f32(), a);
            let reciprocal = wide.reciprocal().to_f32();
            assert_eq!(reciprocal, (1.0 / exact) as f32, "1 / {a:e}");
        }
    }

    #[test]
    fn multiples_end_below_the_base() {
        let count = |base: f32| LogPowers::new(base, 1.0, 1.0).multiples(32).count();
        // The multiples are outside of 1..1, but all of them are tried
        for base in [1.000_001, 0.999_999, 1.5, 2.0, 31.5, 32.0, 33.0] {
            assert_eq!(count(base), 0, "{base}");
        }
        let highest = |base: f32| {
            let powers = LogPowers::new(base, 1.0, base);
            powers.multiples(32).last()
        };
        for (base, last) in [(3.0, 2.0), (3.000_000_2, 2.0), (3.5, 3.0), (32.0, 31.0)] {
            assert_eq!(highest(base), Some(last), "{base}");
        }
        assert_eq!(highest(32.000_004), None);
    }

    #[test]
    fn test_linear_scale() {
        let config = ScaleConfig {
            min: 0.0,
            max: 100.0,
            ..Default::default()
        };

        let scale = LinearScale::new(config).unwrap();

        // Test transform
        assert_eq!(scale.transform(0.0).unwrap(), 0.0);
        assert_eq!(scale.transform(50.0).unwrap(), 0.5);
        assert_eq!(scale.transform(100.0).unwrap(), 1.0);

        // Test inverse
        assert_eq!(scale.inverse(0.0).unwrap(), 0.0);
        assert_eq!(scale.inverse(0.5).unwrap(), 50.0);
        assert_eq!(scale.inverse(1.0).unwrap(), 100.0);

        // Test ticks
        let ticks = scale.get_ticks(5).unwrap();
        assert_eq!(ticks.len(), 5);
        assert_eq!(ticks[0], 0.0);
        assert_eq!(ticks[4], 100.0);
    }

    #[test]
    fn test_logarithmic_scale() {
        let config = ScaleConfig {
            min: 1.0,
            max: 1000.0,
            ..Default::default()
        };

        let scale = LogarithmicScale::base10(config).unwrap();

        // Test transform
        assert!((scale.transform(1.0).unwrap() - 0.0).abs() < 0.001);
        assert!((scale.transform(10.0).unwrap() - 0.333).abs() < 0.01);
        assert!((scale.transform(100.0).unwrap() - 0.667).abs() < 0.01);
        assert!((scale.transform(1000.0).unwrap() - 1.0).abs() < 0.001);

        // Test error for non-positive values
        assert!(scale.transform(0.0).is_err());
        assert!(scale.transform(-1.0).is_err());
    }
}
