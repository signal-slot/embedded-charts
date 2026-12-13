//! Core traits for axis implementations.

use crate::axes::{AxisOrientation, AxisPosition};
use crate::error::ChartResult;
use crate::math::{floor_f32, Math, Number, NumericConversion};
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
}

/// A "nice" step (1, 2, 5 or 10 times a power of ten) for `value`, whose
/// decade is taken from `log_input` (normally `|value|` as a [`Number`]).
///
/// Only the decade (`log10`, `floor`, `pow`) goes through the math backend;
/// the rest is done in `f32`, so the fixed-point and integer backends cannot
/// overflow and the integer backend's scaled `Number` is never multiplied or
/// divided by another `Number`. With an `f32` `Number` the operations are the
/// same as before, so results do not change.
pub(crate) fn nice_decade_step(log_input: Number, value: f32) -> f32 {
    let magnitude = Math::floor(Math::log10(log_input));
    let scale = f32::from_number(Math::pow(10.0f32.to_number(), magnitude));
    let normalized = value / scale;

    let nice_normalized = if normalized <= 1.0 {
        1.0
    } else if normalized <= 2.0 {
        2.0
    } else if normalized <= 5.0 {
        5.0
    } else {
        10.0
    };

    if magnitude >= 0.0f32.to_number() && magnitude <= 10.0f32.to_number() {
        nice_normalized * scale
    } else {
        // Fallback for extreme magnitudes to prevent overflow
        nice_normalized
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
        nice_decade_step(Math::abs(range.to_number()), range)
    }

    fn format(&self) -> heapless::String<16> {
        // Simple formatting for no_std
        let self_num = self.to_number();
        let fract_part = self_num - Math::floor(self_num);
        let zero = 0.0f32.to_number();

        if fract_part == zero {
            // Integer formatting
            let int_val = *self as i32;
            let mut result = heapless::String::new();
            if int_val == 0 {
                let _ = result.push('0');
            } else {
                // `unsigned_abs`: `abs` overflows for values that saturate
                // to i32::MIN.
                let mut val = int_val.unsigned_abs();
                let mut digits = heapless::Vec::<u8, 16>::new();
                while val > 0 {
                    let _ = digits.push((val % 10) as u8 + b'0');
                    val /= 10;
                }
                if int_val < 0 {
                    let _ = result.push('-');
                }
                for &digit in digits.iter().rev() {
                    let _ = result.push(digit as char);
                }
            }
            result
        } else {
            // For floating point, just show as integer for simplicity in no_std
            let int_val = *self as i32;
            let mut result = heapless::String::new();
            if int_val == 0 {
                let _ = result.push('0');
            } else {
                // `unsigned_abs`: `abs` overflows for values that saturate
                // to i32::MIN.
                let mut val = int_val.unsigned_abs();
                let mut digits = heapless::Vec::<u8, 16>::new();
                while val > 0 {
                    let _ = digits.push((val % 10) as u8 + b'0');
                    val /= 10;
                }
                if int_val < 0 {
                    let _ = result.push('-');
                }
                for &digit in digits.iter().rev() {
                    let _ = result.push(digit as char);
                }
            }
            result
        }
    }
}

impl AxisValue for i32 {
    fn to_f32(self) -> f32 {
        self as f32
    }

    fn from_f32(value: f32) -> Self {
        // Rounded in f32: going through `Number` would saturate under the
        // fixed-point backend and lose the fraction under integer-math.
        floor_f32(value + 0.5) as i32
    }

    fn nice_step(range: Self) -> Self {
        let range_f32 = range.unsigned_abs() as f32;
        let result = nice_decade_step(range_f32.to_number(), range_f32);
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
        assert_eq!((-3.0e9f32).format().as_str(), "-2147483648");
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
