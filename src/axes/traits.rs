//! Core traits for axis implementations.

use crate::axes::{AxisOrientation, AxisPosition};
use crate::error::ChartResult;
use crate::math::floor_f32;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// Core trait for all axis types
pub trait Axis<T, C: PixelColor> {
    /// The tick generator type for this axis
    type TickGenerator: TickGenerator<T>;
    /// The style type for this axis
    type Style;

    /// Get the minimum value of the axis
    fn min(&self) -> T;

    /// Get the maximum value of the axis
    fn max(&self) -> T;

    /// Get the axis orientation
    fn orientation(&self) -> AxisOrientation;

    /// Get the axis position
    fn position(&self) -> AxisPosition;

    /// Transform a data value to screen coordinate
    ///
    /// # Arguments
    /// * `value` - The data value to transform
    /// * `viewport` - The available drawing area
    fn transform_value(&self, value: T, viewport: Rectangle) -> i32;

    /// Transform a screen coordinate back to data value
    ///
    /// # Arguments
    /// * `coordinate` - The screen coordinate
    /// * `viewport` - The available drawing area
    fn inverse_transform(&self, coordinate: i32, viewport: Rectangle) -> T;

    /// Get the tick generator for this axis
    fn tick_generator(&self) -> &Self::TickGenerator;

    /// Get the style configuration
    fn style(&self) -> &Self::Style;

    /// Draw the axis to the target
    ///
    /// # Arguments
    /// * `viewport` - The area to draw the axis in
    /// * `target` - The display target to draw to
    fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;

    /// Calculate the space required for this axis (labels, ticks, etc.)
    fn required_space(&self) -> u32;
}

/// Trait for generating tick marks and labels
pub trait TickGenerator<T> {
    /// Generate tick positions for the given range
    ///
    /// # Arguments
    /// * `min` - Minimum value of the range
    /// * `max` - Maximum value of the range
    /// * `max_ticks` - Maximum number of ticks to generate
    fn generate_ticks(&self, min: T, max: T, max_ticks: usize) -> heapless::Vec<Tick<T>, 32>;

    /// Get the preferred number of ticks
    fn preferred_tick_count(&self) -> usize;

    /// Set the preferred number of ticks
    fn set_preferred_tick_count(&mut self, count: usize);

    /// The ticks of [`generate_ticks`](Self::generate_ticks), in the same
    /// order, as `(value, is_major)` pairs without their labels, for grids.
    /// Not public API: implement `generate_ticks`.
    // `Sized` keeps `dyn TickGenerator` possible.
    #[doc(hidden)]
    fn __tick_values(&self, min: T, max: T, max_ticks: usize) -> impl Iterator<Item = (T, bool)>
    where
        Self: Sized,
    {
        self.generate_ticks(min, max, max_ticks)
            .into_iter()
            .map(|tick| (tick.value, tick.is_major))
    }
}

/// Trait for rendering axis components
pub trait AxisRenderer<C: PixelColor> {
    /// Draw the main axis line
    ///
    /// # Arguments
    /// * `start` - Start point of the axis line
    /// * `end` - End point of the axis line
    /// * `style` - Line style to use
    /// * `target` - The display target to draw to
    fn draw_axis_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;

    /// Draw a tick mark
    ///
    /// # Arguments
    /// * `position` - Position of the tick mark
    /// * `length` - Length of the tick mark
    /// * `orientation` - Orientation of the axis
    /// * `style` - Line style to use
    /// * `target` - The display target to draw to
    fn draw_tick<D>(
        &self,
        position: Point,
        length: u32,
        orientation: AxisOrientation,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;

    /// Draw a grid line
    ///
    /// # Arguments
    /// * `start` - Start point of the grid line
    /// * `end` - End point of the grid line
    /// * `style` - Line style to use
    /// * `target` - The display target to draw to
    fn draw_grid_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &crate::style::LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;

    /// Draw a label
    ///
    /// # Arguments
    /// * `text` - The text to draw
    /// * `position` - Position to draw the label
    /// * `target` - The display target to draw to
    fn draw_label<D>(&self, text: &str, position: Point, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>;
}

/// Represents a single tick mark on an axis
#[derive(Debug, Clone, PartialEq)]
pub struct Tick<T> {
    /// The value at this tick position
    pub value: T,
    /// Whether this is a major tick (with label) or minor tick
    pub is_major: bool,
    /// Optional label for this tick
    pub label: Option<heapless::String<16>>,
}

impl<T> Tick<T> {
    /// Create a new major tick with a label
    pub fn major(value: T, label: &str) -> Self {
        Self {
            value,
            is_major: true,
            label: heapless::String::try_from(label).ok(),
        }
    }

    /// Create a new minor tick without a label
    pub fn minor(value: T) -> Self {
        Self {
            value,
            is_major: false,
            label: None,
        }
    }

    /// Create a new major tick without a label
    pub fn major_unlabeled(value: T) -> Self {
        Self {
            value,
            is_major: true,
            label: None,
        }
    }
}

/// Trait for types that can be used as axis values
pub trait AxisValue: Copy + PartialOrd + core::fmt::Display {
    /// Convert to f32 for calculations
    fn to_f32(self) -> f32;

    /// Create from f32
    fn from_f32(value: f32) -> Self;

    /// Get a nice step size for this value type
    fn nice_step(range: Self) -> Self;

    /// Format this value for display
    fn format(&self) -> heapless::String<16>;

    /// The value itself if the type holds whole numbers only. `f32` cannot
    /// tell neighbouring ones apart from 2^24 on. Not part of the public API.
    #[doc(hidden)]
    fn whole_value(self) -> Option<i32> {
        None
    }

    /// The inverse of [`whole_value`](Self::whole_value). Not part of the
    /// public API.
    #[doc(hidden)]
    fn from_whole_value(_value: i32) -> Option<Self> {
        None
    }

    /// Whether [`format`](Self::format) writes the plain number, so that tick
    /// labels need not find that out by formatting twice. Not part of the
    /// public API.
    #[doc(hidden)]
    const PLAIN_NUMBER: bool = false;
}

/// `to - from`, rounded only once for whole numbers.
pub(crate) fn distance<T: AxisValue>(from: T, to: T) -> f32 {
    match (from.whole_value(), to.whole_value()) {
        (Some(from), Some(to)) => {
            let distance = to.abs_diff(from) as f32;
            if to < from {
                -distance
            } else {
                distance
            }
        }
        _ => to.to_f32() - from.to_f32(),
    }
}

/// The powers of ten that `f32` has, `10^0` to `10^38`; exact up to `10^10`.
static POWERS_OF_TEN: [f32; 39] = {
    let mut powers = [1.0; 39];
    let mut exponent = 0;
    while exponent < powers.len() {
        powers[exponent] = power_by_squaring(exponent);
        exponent += 1;
    }
    powers
};

/// `10^exponent`, only to build [`POWERS_OF_TEN`]. From `10^18` on some
/// results are one `f32` step off the nearest one, and nice steps and labels
/// depend on them.
const fn power_by_squaring(exponent: usize) -> f32 {
    let mut result = 1.0f32;
    let mut square = 10.0f32;
    let mut rest = exponent;
    while rest > 0 {
        if rest & 1 == 1 {
            result *= square;
        }
        square *= square;
        rest >>= 1;
    }
    result
}

/// `10^exponent` for an exponent from 0, the same on every math backend.
/// Infinity from `10^39`, which `f32` does not have.
fn power_of_ten(exponent: i32) -> f32 {
    POWERS_OF_TEN
        .get(exponent as usize)
        .copied()
        .unwrap_or(f32::INFINITY)
}

/// Split a positive finite value into `(normalized, exponent)` with
/// `value = normalized * 10^exponent` and `normalized` in `1.0..10.0` (up to
/// rounding).
fn decade(value: f32) -> (f32, i32) {
    // The powers of ten end at 1e38, so a value below 1e-38 is raised first
    let (value, raised) = if value < 1.0e-38 {
        (value * 1.0e8, 8)
    } else {
        (value, 0)
    };
    let (normalized, exponent) = decade_from_1e38(value);
    (normalized, exponent - raised)
}

/// [`decade`] for values from `1e-38`.
fn decade_from_1e38(value: f32) -> (f32, i32) {
    let mut exponent = 0;
    while exponent < 38 && value >= power_of_ten(exponent + 1) {
        exponent += 1;
    }
    // Only below 1: a product just below 1 would lower an exponent that the
    // first loop found
    while value < 1.0 && exponent > -38 && value * power_of_ten(-exponent) < 1.0 {
        exponent -= 1;
    }
    if exponent < 0 {
        (value * power_of_ten(-exponent), exponent)
    } else {
        (value / power_of_ten(exponent), exponent)
    }
}

/// A "nice" step (1, 2, 5 or 10 times a power of ten) for `value`, in the
/// decade of `|value|`. 1 for zero and for values that are not finite.
///
/// At the ends of `f32` the step is the nearest one that `f32` has: `2e38`
/// for values above that, and a whole number of `f32` steps (about `1.4e-45`)
/// below `1e-38`.
///
/// Uses `f32` only, so every math backend gives the same step, including for
/// steps below 1, which the integer backend's `Number` cannot hold.
pub(crate) fn nice_decade_step(value: f32) -> f32 {
    if value == 0.0 || !value.is_finite() {
        return 1.0;
    }
    let magnitude = value.abs();
    let (normalized, exponent) = decade(magnitude);
    if value < 0.0 {
        // `decade` can put a power of ten, rounded in `f32`, one decade low,
        // as `normalized` of about 10. Positive input then takes 10 times that
        // decade's power, so the same step is the power of ten of `|value|`.
        // It can be one `f32` step above `|value|`. Up to 1e10 the powers are
        // exact and need no such care; 1e39 is not finite.
        if !(-11..10).contains(&exponent) && (-38..38).contains(&exponent) {
            let next = decade_step(10.0, exponent);
            if magnitude.to_bits() + 1 >= next.to_bits() {
                return next;
            }
        }
        return decade_step(1.0, exponent);
    }

    // The tolerance keeps a range such as 0.1..0.9, whose f32 width is not
    // exactly 0.8, from falling into the next larger step.
    let nice_normalized = if normalized <= 1.0001 {
        1.0
    } else if normalized <= 2.0002 {
        2.0
    } else if normalized <= 5.0005 {
        5.0
    } else {
        10.0
    };
    decade_step(nice_normalized, exponent)
}

/// `nice_normalized` (1, 2, 5 or 10) times `10^exponent`, within the ends of
/// `f32` as [`nice_decade_step`] describes.
fn decade_step(nice_normalized: f32, exponent: i32) -> f32 {
    if exponent < -38 {
        // 10^39 and up are not finite: divide in two parts
        nice_normalized / 1.0e38 / power_of_ten(-38 - exponent)
    } else if exponent < 0 {
        // A division by the exact power gives the f32 nearest to the decimal
        nice_normalized / power_of_ten(-exponent)
    } else {
        let power = power_of_ten(exponent);
        let step = nice_normalized * power;
        if step.is_finite() {
            step
        } else {
            // 5e38 and 1e39 are not finite
            2.0 * power
        }
    }
}

/// Most decimals a label can have; `10^9` is the largest power of ten in `u32`.
const MAX_DECIMALS: i32 = 9;

/// The digits of `fraction` (in `0.0..1.0`) after the point, read as an
/// integer and rounded: `fraction * scale`, 250 for 0.25 and a `scale` of
/// 1000. `scale` is at most 10^9.
///
/// Exact, in integers: `f32` cannot hold the product from 2^24 on, so
/// neighbouring ticks with seven or more decimals got equal digits.
fn fraction_digits(fraction: f32, scale: u32) -> u32 {
    let bits = fraction.to_bits();
    let exponent = (bits >> 23) & 0xff;
    let mantissa = (bits & 0x7f_ffff) | if exponent == 0 { 0 } else { 0x80_0000 };
    // fraction = mantissa / 2^shift; the product is below 2^54
    let shift = 150 - exponent.clamp(1, 126);
    if shift > 54 {
        return 0;
    }
    let product = u64::from(mantissa) * u64::from(scale);
    ((product + (1 << (shift - 1))) >> shift) as u32
}

/// `value` rounded to `decimals` (0..=9) places. The integer part saturates
/// to the `i32` range.
fn format_fixed(value: f32, decimals: i32) -> heapless::String<16> {
    format_digits(value, decimals, false)
}

/// [`format_fixed`], with `trim` without the zeros at the end of the decimals.
fn format_digits(value: f32, decimals: i32, trim: bool) -> heapless::String<16> {
    let magnitude = value.abs();
    let scale = power_of_ten(decimals) as u32;
    let mut integer = (value as i32).unsigned_abs();
    let mut fraction = fraction_digits(magnitude - floor_f32(magnitude), scale);
    if fraction >= scale {
        fraction -= scale;
        integer = integer.saturating_add(1);
    }

    let negative = value < 0.0 && (integer > 0 || fraction > 0);
    let mut places = decimals as usize;
    while trim && places > 0 && fraction % 10 == 0 {
        fraction /= 10;
        places -= 1;
    }
    let mut reversed = Digits::new();
    push_digits(&mut reversed, fraction, places);
    push_digits(&mut reversed, integer, places + 1);
    write_digits(negative, &reversed, places)
}

/// The digits of a number from the last to the first.
type Digits = heapless::Vec<u8, 24>;

/// Append the digits of `number`, with zeros up to a total length of `least`.
fn push_digits(reversed: &mut Digits, mut number: u32, least: usize) {
    while number > 0 || reversed.len() < least {
        let _ = reversed.push((number % 10) as u8 + b'0');
        number /= 10;
    }
}

/// The digits as a number with `places` of them after the point.
fn write_digits(negative: bool, reversed: &[u8], places: usize) -> heapless::String<16> {
    let mut result = heapless::String::new();
    if negative {
        let _ = result.push('-');
    }
    for (index, &digit) in reversed.iter().enumerate().rev() {
        let _ = result.push(digit as char);
        if index == places && places > 0 {
            let _ = result.push('.');
        }
    }
    result
}

/// Append `e` and the exponent.
fn push_exponent(result: &mut heapless::String<16>, exponent: i32) {
    let _ = result.push('e');
    let _ = result.push_str(format_fixed(exponent as f32, 0).as_str());
}

/// Limit for [`format_significant`]: at most six significant digits.
const SIX_DIGITS: f32 = 99_999.5;

/// Limit for [`format_significant`]: at most two significant digits.
const TWO_DIGITS: f32 = 9.95;

/// `value` without trailing zeros. Decimals are added until the digits, read
/// as an integer, reach `limit`. The integer part is always written in full.
fn format_trimmed(value: f32, limit: f32) -> heapless::String<16> {
    let mut decimals = 0;
    while decimals < MAX_DECIMALS && value.abs() * power_of_ten(decimals) < limit {
        decimals += 1;
    }
    format_digits(value, decimals, true)
}

/// `value` as `1e11` or `-2.5e-7`, for magnitudes that do not fit a plain
/// decimal label. `value` must be finite and not zero.
fn format_scientific(value: f32, limit: f32) -> heapless::String<16> {
    let (mantissa, mut exponent) = decade(value.abs());
    let digits = format_trimmed(mantissa, limit);
    let mut digits = digits.as_str();
    if digits == "10" {
        // Rounded up to the next decade
        digits = "1";
        exponent += 1;
    }
    let mut result = heapless::String::new();
    if value < 0.0 {
        let _ = result.push('-');
    }
    let _ = result.push_str(digits);
    push_exponent(&mut result, exponent);
    result
}

/// `value` as a plain number, or as `1e11` outside `1e-6..2^31`.
fn format_significant(value: f32, limit: f32) -> heapless::String<16> {
    let magnitude = value.abs();
    if !magnitude.is_finite() {
        let text = if value.is_nan() {
            "NaN"
        } else if value > 0.0 {
            "inf"
        } else {
            "-inf"
        };
        return heapless::String::try_from(text).unwrap_or_default();
    }
    if magnitude >= 2_147_483_648.0 || (magnitude > 0.0 && magnitude < 1.0e-6) {
        format_scientific(value, limit)
    } else {
        format_trimmed(value, limit)
    }
}

/// `value` with at most two significant digits below 10: `0.05`, `2.5e-7`,
/// `3e38`. For labels of logarithmic axes, whose ticks are far apart and carry
/// the rounding errors of the math backend.
pub(crate) fn format_short(value: f32) -> heapless::String<16> {
    format_significant(value, TWO_DIGITS)
}

/// Below this, `f32` holds every whole number. Ticks with a larger number are
/// closer together than neighbouring `f32` values, or as close.
pub(crate) const EXACT_NUMBERS: u32 = 1 << 24;

/// Number of a tick that is not at its multiple of the step. No tick that is
/// labelled by its number has this one.
pub(crate) const NO_NUMBER: i32 = i32::MIN;

/// A nice step in decimal: `digit / 10^decimals`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StepDigits {
    /// 1, 2 or 5; 0 if the step is not a nice one, because the axis type
    /// holds only a value beside it (0.25 for 0.2 in quarters)
    digit: u32,
    /// 2 for 0.05, 0 for 5 and -3 for 5000
    decimals: i32,
}

impl StepDigits {
    /// `step` must be positive and finite.
    pub(crate) fn new(step: f32) -> Self {
        let (normalized, exponent) = decade(step);
        // f32 can hold a step just beside its decimal value: 0.99999994
        let digit = (normalized + 0.5) as u32;
        // Far enough for the rounding of `decade`
        if (normalized - digit as f32).abs() > 2.0e-5 {
            return Self {
                digit: 0,
                decimals: -exponent,
            };
        }
        if digit >= 10 {
            Self {
                digit: 1,
                decimals: -exponent - 1,
            }
        } else {
            Self {
                digit,
                decimals: -exponent,
            }
        }
    }

    /// Label of the tick `value`, which is `number` steps from zero.
    ///
    /// The digits come from the number of the tick, so the label is exact
    /// where `f32` is not: `1700001000`, not `1700001024`, and neighbouring
    /// ticks never share a label. All labels of an axis line up (`0.0`,
    /// `0.5`, `1.0`). Values from 2^31 and steps with more than nine decimals
    /// are written in exponent form: `3.454605e9`.
    ///
    /// A tick without a number, or of a step that is not nice, is labelled
    /// with its value.
    ///
    /// Only labels that read like the plain number are changed; a type with
    /// its own [`AxisValue::format`] (a unit, a percentage) keeps its text.
    pub(crate) fn tick_label<T: AxisValue>(self, value: T, number: i32) -> heapless::String<16> {
        if T::PLAIN_NUMBER {
            return if value.whole_value().is_some() {
                // Always exact
                value.format()
            } else {
                self.number_label(value.to_f32(), number)
            };
        }
        let label = value.format();
        let value = value.to_f32();
        if label == value.format() {
            self.number_label(value, number)
        } else {
            label
        }
    }

    /// [`tick_label`](Self::tick_label) for a plain number.
    fn number_label(self, value: f32, number: i32) -> heapless::String<16> {
        // At most about 2^24 * 19 steps of at most 5, so this does not overflow
        let units = number.unsigned_abs().saturating_mul(self.digit);
        let mut reversed = Digits::new();
        let numbered = self.digit != 0 && number != NO_NUMBER;
        let exponent_form = value.abs() >= 2_147_483_648.0 || self.decimals > MAX_DECIMALS;
        if exponent_form && !numbered {
            return value.format();
        }
        if units != 0 && exponent_form {
            // The point follows the first digit, and zeros at the end are
            // left out
            push_digits(&mut reversed, units, 1);
            let first = reversed.len() - 1;
            let zeros = reversed.iter().take_while(|&&digit| digit == b'0').count();
            let mut result = write_digits(number < 0, &reversed[zeros..], first - zeros);
            push_exponent(&mut result, first as i32 - self.decimals);
            return result;
        }
        // Zero on an axis with tiny steps is `0`
        let places = if self.decimals > MAX_DECIMALS {
            0
        } else {
            self.decimals.max(0)
        };
        if !numbered || number.unsigned_abs() >= EXACT_NUMBERS {
            // The tick is not at its multiple but at the f32 beside it
            return format_fixed(value, places);
        }
        if units != 0 {
            // The zeros of 5000
            push_digits(&mut reversed, 0, (-self.decimals).max(0) as usize);
        }
        push_digits(&mut reversed, units, places as usize + 1);
        write_digits(number < 0, &reversed, places as usize)
    }
}

impl AxisValue for f32 {
    fn to_f32(self) -> f32 {
        self
    }

    fn from_f32(value: f32) -> Self {
        value
    }

    fn nice_step(range: Self) -> Self {
        nice_decade_step(range)
    }

    /// At most six significant digits without trailing zeros: `0.5`, `2.75`,
    /// `100`. The integer part is written in full up to the `i32` range;
    /// larger magnitudes, and those below `1e-6`, are written as `1e11`. A
    /// value that is not finite is written as `NaN`, `inf` or `-inf`.
    fn format(&self) -> heapless::String<16> {
        format_significant(*self, SIX_DIGITS)
    }

    const PLAIN_NUMBER: bool = true;
}

impl AxisValue for i32 {
    fn to_f32(self) -> f32 {
        self as f32
    }

    fn from_f32(value: f32) -> Self {
        // Rounded in f32: going through `Number` would saturate under the
        // fixed-point backend and lose the fraction under integer-math.
        // To the nearest whole number, halves up. Not `floor(value + 0.5)`:
        // that sum is rounded itself, which moved odd values from 2^23 on
        // and the largest value below 0.5 one up.
        let floor = floor_f32(value);
        let nearest = if value - floor >= 0.5 {
            floor + 1.0
        } else {
            floor
        };
        nearest as i32
    }

    fn whole_value(self) -> Option<i32> {
        Some(self)
    }

    fn from_whole_value(value: i32) -> Option<Self> {
        Some(value)
    }

    const PLAIN_NUMBER: bool = true;

    fn nice_step(range: Self) -> Self {
        let result = nice_decade_step(range.unsigned_abs() as f32);
        floor_f32(result + 0.5) as i32
    }

    fn format(&self) -> heapless::String<16> {
        let mut result = heapless::String::new();
        if *self == 0 {
            let _ = result.push('0');
        } else {
            // `unsigned_abs`: `abs` overflows for i32::MIN.
            let mut val = self.unsigned_abs();
            let mut digits = heapless::Vec::<u8, 16>::new();
            while val > 0 {
                let _ = digits.push((val % 10) as u8 + b'0');
                val /= 10;
            }
            if *self < 0 {
                let _ = result.push('-');
            }
            for &digit in digits.iter().rev() {
                let _ = result.push(digit as char);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tick_creation() {
        let major_tick = Tick::major(5.0, "5.0");
        assert!(major_tick.is_major);
        assert_eq!(major_tick.value, 5.0);
        assert!(major_tick.label.is_some());

        let minor_tick = Tick::minor(2.5);
        assert!(!minor_tick.is_major);
        assert_eq!(minor_tick.value, 2.5);
        assert!(minor_tick.label.is_none());
    }

    #[test]
    fn test_axis_value_f32() {
        let value = core::f32::consts::PI;
        assert_eq!(value.to_f32(), core::f32::consts::PI);
        assert_eq!(f32::from_f32(core::f32::consts::PI), core::f32::consts::PI);

        let step = f32::nice_step(7.3);
        assert!(step > 0.0);
    }

    #[test]
    fn test_axis_value_i32() {
        let value = 42i32;
        assert_eq!(value.to_f32(), 42.0);
        assert_eq!(i32::from_f32(42.7), 43);

        let step = i32::nice_step(73);
        assert!(step > 0);
    }

    #[test]
    fn test_axis_value_extremes_do_not_panic() {
        assert_eq!(i32::MIN.format().as_str(), "-2147483648");
        assert_eq!(i32::MAX.format().as_str(), "2147483647");
        assert_eq!((-42i32).format().as_str(), "-42");
        assert_eq!((-3.0e9f32).format().as_str(), "-3e9");
        assert_eq!((-42.0f32).format().as_str(), "-42");

        for &v in &[
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1.0e30,
            -1.0e30,
            0.0,
        ] {
            let _ = v.format();
            let _ = f32::nice_step(v);
            let _ = i32::from_f32(v);
        }
        for &v in &[i32::MIN, i32::MAX, 0, 1, -1] {
            assert!(i32::nice_step(v) >= 0);
        }
    }
}
