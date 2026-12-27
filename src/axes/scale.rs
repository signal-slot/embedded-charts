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

/// Trait for axis scale transformations
pub trait ScaleTransform: Debug {
    /// Transform a data value to normalized coordinates [0, 1]
    fn transform(&self, value: f32) -> ChartResult<f32>;

    /// Inverse transform from normalized coordinates [0, 1] to data value
    fn inverse(&self, normalized: f32) -> ChartResult<f32>;

    /// Get nice tick values for this scale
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
    /// Whether to include zero in the scale
    pub include_zero: bool,
    /// Whether to add padding to the scale bounds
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

    /// Set whether to include zero in the scale
    pub fn with_include_zero(mut self, include_zero: bool) -> Self {
        self.include_zero = include_zero;
        self
    }

    /// Set whether to round the scale bounds to nice values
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
    /// # Errors
    ///
    /// `InvalidRange` if a limit is NaN or infinite, or if `min` is not below
    /// `max`.
    pub fn new(config: ScaleConfig) -> ChartResult<Self> {
        check_limits(&config)?;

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

        let value = self.config.min + normalized * self.range;
        if value.is_finite() {
            Ok(value)
        } else {
            Ok(between(self.config.min, self.config.max, normalized))
        }
    }

    /// Evenly spaced ticks from `min` to `max`
    ///
    /// Returns `count` ticks, but at most 16, which are spread over the whole
    /// range. The first one is `min`, the last one is exactly `max`, and none
    /// is outside the limits. A `count` of 1 gives the middle of the range.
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

    fn format_value(&self, value: f32) -> heapless::String<16> {
        let mut s = heapless::String::new();

        // Simple formatting logic
        if value == 0.0 {
            let _ = write!(s, "0");
        } else if value.is_finite() && value.abs() >= 1000.0 {
            if write!(s, "{:.1}k", value / 1000.0).is_err() {
                // Too long for the label
                return short_exponent(value);
            }
        } else if value.abs() >= 1.0 {
            let _ = write!(s, "{value:.0}");
        } else if value.abs() >= 0.01 {
            let _ = write!(s, "{value:.2}");
        } else {
            let _ = write!(s, "{value:.1e}");
        }

        s
    }
}

/// Logarithmic scale transformation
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

        let log_value = self.log_min + normalized * self.log_range;
        #[cfg(feature = "std")]
        let result = self.base.powf(log_value);

        #[cfg(not(feature = "std"))]
        let result = self.base.powf(log_value);

        // Near the ends of the `f32` range the power can round to infinity or
        // zero, which no logarithmic scale contains.
        if result > 0.0 && result.is_finite() {
            Ok(result)
        } else {
            Ok(result.clamp(self.config.min, self.config.max))
        }
    }

    /// The powers of the base inside the limits, in ascending order
    ///
    /// With more than 16 powers, only every second, third, ... one is
    /// returned, evenly over the whole range. A base-10 scale also gets the
    /// ticks at 2 to 9 times each power, but only if all of them fit. `count`
    /// is not used.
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
                let _ = write!(s, "10^{:.0}", log_value.round());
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
/// Powers are multiplied out in `f64`, not taken from the maths backend. So
/// every backend gives the same ticks, and powers of ten are the `f32` nearest
/// to them.
struct LogPowers {
    /// Above 1; a base below 1 has the same powers as its reciprocal
    base: f64,
    min: f32,
    max: f32,
    /// Lowest and highest exponent in the range; `first > last` if none is
    first: i32,
    last: i32,
}

impl LogPowers {
    /// `base` must be positive and not 1, and `0 < min <= max`.
    fn new(base: f32, min: f32, max: f32) -> Self {
        let base = f64::from(base);
        let base = if base < 1.0 { 1.0 / base } else { base };
        let max = max.min(f32::MAX);
        let mut powers = Self {
            base,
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
    fn exponent_below(base: f64, value: f32) -> i32 {
        let value = f64::from(value);
        let mut rest = if value < 1.0 { 1.0 / value } else { value };
        let mut exponent = 0;
        while base <= rest {
            // The highest of base, base^2, base^4, ... that fits
            let (mut power, mut n) = (base, 1);
            while power * power <= rest {
                power *= power;
                n *= 2;
            }
            rest /= power;
            exponent += n;
        }
        if value < 1.0 {
            -exponent - 1
        } else {
            exponent
        }
    }

    /// `factor` times the power `exponent`, if that is inside the range.
    ///
    /// A limit such as `E.powi(3)` can miss the power it stands for by a
    /// rounding error, which grows with the exponent. The limit is the tick
    /// then.
    fn tick(&self, exponent: i32, factor: u8) -> Option<f32> {
        let mut power = 1.0;
        let mut square = self.base;
        let mut rest = exponent.unsigned_abs();
        while rest > 0 {
            if rest & 1 == 1 {
                power *= square;
            }
            square *= square;
            rest >>= 1;
        }
        if exponent < 0 {
            power = 1.0 / power;
        }

        let value = (power * f64::from(factor)) as f32;
        let slack = ((exponent.unsigned_abs() + 1) as f32 * f32::EPSILON).min(1e-5);
        let inside = value.clamp(self.min, self.max);
        ((value - inside).abs() <= inside * slack).then_some(inside)
    }

    /// At most `limit` powers, evenly spread: every power if they fit,
    /// otherwise those whose exponent is a multiple of 2, 3, ...
    fn thinned(&self, limit: usize) -> impl Iterator<Item = f32> + '_ {
        // The exponents of a base close to 1 can be more than `i32::MAX` apart
        let stride = self.last.abs_diff(self.first) / limit.clamp(1, 32) as u32 + 1;
        let start = self.first + (-self.first).rem_euclid(stride as i32);
        let mut previous = 0.0;
        (start..=self.last)
            .step_by(stride as usize)
            .filter_map(|exponent| self.tick(exponent, 1))
            // Powers of a base close to 1 can round to the same `f32`
            .filter(move |&tick| core::mem::replace(&mut previous, tick) < tick)
    }

    /// Every power with its multiples from 2 to 9, for base 10. `None` if they
    /// are more than 16.
    fn with_multiples(&self) -> Option<heapless::Vec<f32, 16>> {
        let mut ticks = heapless::Vec::new();
        // The multiples of a power below the range can be inside it
        for exponent in Self::exponent_below(self.base, self.min)..=self.last {
            for tick in (1..10).filter_map(|factor| self.tick(exponent, factor)) {
                if ticks.last().is_none_or(|&last| last < tick) {
                    ticks.push(tick).ok()?;
                }
            }
        }
        Some(ticks)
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
        LinearScale::new(self.config)?.get_ticks(count)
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
