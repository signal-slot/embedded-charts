//! Gradient fills and advanced styling for no_std environments
//!
//! This module provides gradient rendering capabilities that work efficiently
//! on embedded systems without heap allocation.

use crate::error::ChartError;
use embedded_graphics::prelude::*;
use heapless::Vec;

/// Maximum number of gradient stops supported
pub const MAX_GRADIENT_STOPS: usize = 8;

/// A color stop in a gradient
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradientStop<C: PixelColor> {
    /// Position along the gradient (0.0 to 1.0)
    pub position: f32,
    /// Color at this position
    pub color: C,
}

impl<C: PixelColor> GradientStop<C> {
    /// Create a new gradient stop
    pub const fn new(position: f32, color: C) -> Self {
        Self { position, color }
    }
}

/// Direction of a linear gradient
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GradientDirection {
    /// Horizontal gradient (left to right)
    Horizontal,
    /// Vertical gradient (top to bottom)
    Vertical,
    /// Diagonal gradient (top-left to bottom-right)
    Diagonal,
    /// Reverse diagonal gradient (top-right to bottom-left)
    ReverseDiagonal,
}

/// Linear gradient definition
#[derive(Debug, Clone)]
pub struct LinearGradient<C: PixelColor, const N: usize = MAX_GRADIENT_STOPS> {
    /// Gradient stops (must have at least 2)
    stops: Vec<GradientStop<C>, N>,
    /// Direction of the gradient
    direction: GradientDirection,
}

impl<C: PixelColor, const N: usize> LinearGradient<C, N> {
    /// Create a new linear gradient
    pub fn new(direction: GradientDirection) -> Self {
        Self {
            stops: Vec::new(),
            direction,
        }
    }

    /// Create a simple two-color gradient
    pub fn simple(start: C, end: C, direction: GradientDirection) -> Result<Self, ChartError> {
        let mut gradient = Self::new(direction);
        gradient.add_stop(0.0, start)?;
        gradient.add_stop(1.0, end)?;
        Ok(gradient)
    }

    /// Add a color stop to the gradient
    ///
    /// Stops may be added in any order; they are kept sorted by position. A
    /// stop at an already used position is placed after the existing one.
    /// Looked up before such a shared position, the colors run towards the
    /// stop added there first; at it, that stop's color applies; after it,
    /// the colors run from the stop added there last. If all stops share one
    /// position, this gives the first stop's color up to and including it
    /// and the last stop's color after it.
    ///
    /// # Errors
    ///
    /// [`ChartError::InvalidConfiguration`] if `position` is not within
    /// 0.0..=1.0 (NaN included), and [`ChartError::MemoryFull`] if the
    /// gradient already holds `N` stops.
    pub fn add_stop(&mut self, position: f32, color: C) -> Result<(), ChartError> {
        if !(0.0..=1.0).contains(&position) {
            return Err(ChartError::InvalidConfiguration);
        }

        let stop = GradientStop::new(position, color);

        // Insert in sorted order by position
        let insert_pos = self
            .stops
            .iter()
            .position(|s| s.position > position)
            .unwrap_or(self.stops.len());

        self.stops
            .insert(insert_pos, stop)
            .map_err(|_| ChartError::MemoryFull)?;

        Ok(())
    }

    /// Get the color of the stop nearest to a position (0.0 to 1.0)
    ///
    /// This does not blend: between two stops it returns one of their two
    /// colors, and exactly half way it returns the one with the higher
    /// position. For a blended color use
    /// `GradientInterpolation::interpolated_color_at` (feature
    /// `color-support`, `Rgb565`).
    ///
    /// The position is clamped to 0.0..=1.0, and NaN gives the first stop's
    /// color. Returns `None` if the gradient has fewer than two stops.
    pub fn color_at(&self, position: f32) -> Option<C> {
        if self.stops.len() < 2 {
            return None;
        }
        if position.is_nan() {
            return Some(self.stops[0].color);
        }

        let position = position.clamp(0.0, 1.0);
        let last = &self.stops[self.stops.len() - 1];
        if position > last.position {
            return Some(last.color);
        }

        // Find the two stops to interpolate between
        let mut lower_stop = &self.stops[0];
        let mut upper_stop = &self.stops[self.stops.len() - 1];

        for i in 0..self.stops.len() - 1 {
            if position >= self.stops[i].position && position <= self.stops[i + 1].position {
                lower_stop = &self.stops[i];
                upper_stop = &self.stops[i + 1];
                break;
            }
        }

        if lower_stop.position == upper_stop.position {
            Some(lower_stop.color)
        } else {
            // Simple linear interpolation for now
            // More sophisticated color interpolation requires the color-support feature
            let t = (position - lower_stop.position) / (upper_stop.position - lower_stop.position);
            if t < 0.5 {
                Some(lower_stop.color)
            } else {
                Some(upper_stop.color)
            }
        }
    }

    /// Get the gradient direction
    pub fn direction(&self) -> GradientDirection {
        self.direction
    }

    /// Get the number of stops
    pub fn stop_count(&self) -> usize {
        self.stops.len()
    }

    /// Check if the gradient is valid (has at least 2 stops)
    pub fn is_valid(&self) -> bool {
        self.stops.len() >= 2
    }
}

/// Extension trait for color interpolation with gradients
#[cfg(feature = "color-support")]
pub trait GradientInterpolation<C: PixelColor> {
    /// Get the color at a position (0.0 to 1.0), blended between the two
    /// surrounding stops
    ///
    /// The position is clamped to 0.0..=1.0, and NaN gives the first stop's
    /// color. Returns `None` if the gradient has fewer than two stops.
    fn interpolated_color_at(&self, position: f32) -> Option<C>;
}

#[cfg(feature = "color-support")]
impl<const N: usize> GradientInterpolation<embedded_graphics::pixelcolor::Rgb565>
    for LinearGradient<embedded_graphics::pixelcolor::Rgb565, N>
{
    fn interpolated_color_at(
        &self,
        position: f32,
    ) -> Option<embedded_graphics::pixelcolor::Rgb565> {
        use crate::style::ColorInterpolation;
        use embedded_graphics::pixelcolor::Rgb565;

        if self.stops.len() < 2 {
            return None;
        }
        if position.is_nan() {
            return Some(self.stops[0].color);
        }

        let position = position.clamp(0.0, 1.0);
        let last = &self.stops[self.stops.len() - 1];
        if position > last.position {
            return Some(last.color);
        }

        // Find the two stops to interpolate between
        let mut lower_stop = &self.stops[0];
        let mut upper_stop = &self.stops[self.stops.len() - 1];

        for i in 0..self.stops.len() - 1 {
            if position >= self.stops[i].position && position <= self.stops[i + 1].position {
                lower_stop = &self.stops[i];
                upper_stop = &self.stops[i + 1];
                break;
            }
        }

        if lower_stop.position == upper_stop.position {
            Some(lower_stop.color)
        } else {
            let t = (position - lower_stop.position) / (upper_stop.position - lower_stop.position);
            Some(Rgb565::interpolate(lower_stop.color, upper_stop.color, t))
        }
    }
}

/// Extension trait for radial gradient interpolation
#[cfg(feature = "color-support")]
pub trait RadialGradientInterpolation<C: PixelColor> {
    /// Get the color at a distance from the center (0.0 to 1.0), blended
    /// between the two surrounding stops
    ///
    /// The distance is clamped to 0.0..=1.0, and NaN gives the first stop's
    /// color. Returns `None` if the gradient has fewer than two stops.
    fn interpolated_color_at_distance(&self, distance: f32) -> Option<C>;
}

#[cfg(feature = "color-support")]
impl<const N: usize> RadialGradientInterpolation<embedded_graphics::pixelcolor::Rgb565>
    for RadialGradient<embedded_graphics::pixelcolor::Rgb565, N>
{
    fn interpolated_color_at_distance(
        &self,
        distance: f32,
    ) -> Option<embedded_graphics::pixelcolor::Rgb565> {
        use crate::style::ColorInterpolation;
        use embedded_graphics::pixelcolor::Rgb565;

        if self.stops.len() < 2 {
            return None;
        }
        if distance.is_nan() {
            return Some(self.stops[0].color);
        }

        let distance = distance.clamp(0.0, 1.0);
        let last = &self.stops[self.stops.len() - 1];
        if distance > last.position {
            return Some(last.color);
        }

        // Find stops to interpolate between
        let mut lower_stop = &self.stops[0];
        let mut upper_stop = &self.stops[self.stops.len() - 1];

        for i in 0..self.stops.len() - 1 {
            if distance >= self.stops[i].position && distance <= self.stops[i + 1].position {
                lower_stop = &self.stops[i];
                upper_stop = &self.stops[i + 1];
                break;
            }
        }

        if lower_stop.position == upper_stop.position {
            Some(lower_stop.color)
        } else {
            let t = (distance - lower_stop.position) / (upper_stop.position - lower_stop.position);
            Some(Rgb565::interpolate(lower_stop.color, upper_stop.color, t))
        }
    }
}

/// Radial gradient definition
#[derive(Debug, Clone)]
pub struct RadialGradient<C: PixelColor, const N: usize = MAX_GRADIENT_STOPS> {
    /// Center point, in percent of the filled rectangle (see `new`)
    center: Point,
    /// Gradient stops
    stops: Vec<GradientStop<C>, N>,
}

impl<C: PixelColor, const N: usize> RadialGradient<C, N> {
    /// Create a new radial gradient
    ///
    /// `center` is in percent of the width and height of the rectangle being
    /// filled, measured from its top left corner, not in pixels:
    /// `Point::new(50, 50)` is the middle. The offset is cut to whole pixels
    /// (towards zero). Values outside 0..=100 are not rejected; they place the
    /// center further out in the same proportion.
    pub fn new(center: Point) -> Self {
        Self {
            center,
            stops: Vec::new(),
        }
    }

    /// Create a simple two-color radial gradient
    ///
    /// `center` is in percent of the width and height of the rectangle being
    /// filled, measured from its top left corner, not in pixels:
    /// `Point::new(50, 50)` is the middle. The offset is cut to whole pixels
    /// (towards zero). Values outside 0..=100 are not rejected; they place the
    /// center further out in the same proportion.
    pub fn simple(inner: C, outer: C, center: Point) -> Result<Self, ChartError> {
        let mut gradient = Self::new(center);
        gradient.add_stop(0.0, inner)?;
        gradient.add_stop(1.0, outer)?;
        Ok(gradient)
    }

    /// Add a color stop
    ///
    /// Stops may be added in any order; they are kept sorted by position. A
    /// stop at an already used position is placed after the existing one.
    /// Looked up before such a shared position, the colors run towards the
    /// stop added there first; at it, that stop's color applies; after it,
    /// the colors run from the stop added there last. If all stops share one
    /// position, this gives the first stop's color up to and including it
    /// and the last stop's color after it.
    ///
    /// # Errors
    ///
    /// [`ChartError::InvalidConfiguration`] if `position` is not within
    /// 0.0..=1.0 (NaN included), and [`ChartError::MemoryFull`] if the
    /// gradient already holds `N` stops.
    pub fn add_stop(&mut self, position: f32, color: C) -> Result<(), ChartError> {
        if !(0.0..=1.0).contains(&position) {
            return Err(ChartError::InvalidConfiguration);
        }

        let stop = GradientStop::new(position, color);

        // Insert in sorted order
        let insert_pos = self
            .stops
            .iter()
            .position(|s| s.position > position)
            .unwrap_or(self.stops.len());

        self.stops
            .insert(insert_pos, stop)
            .map_err(|_| ChartError::MemoryFull)?;

        Ok(())
    }

    /// Get the color of the stop nearest to a distance from the center (0.0
    /// to 1.0)
    ///
    /// This does not blend: between two stops it returns one of their two
    /// colors. Exactly half way it returns the one with the higher position
    /// with the `color-support` feature and the lower one without it. For a
    /// blended color use
    /// `RadialGradientInterpolation::interpolated_color_at_distance` (feature
    /// `color-support`, `Rgb565`).
    ///
    /// The distance is clamped to 0.0..=1.0, and NaN gives the first stop's
    /// color. Returns `None` if the gradient has fewer than two stops.
    pub fn color_at_distance(&self, distance: f32) -> Option<C> {
        if self.stops.len() < 2 {
            return None;
        }
        if distance.is_nan() {
            return Some(self.stops[0].color);
        }

        let distance = distance.clamp(0.0, 1.0);
        let last = &self.stops[self.stops.len() - 1];
        if distance > last.position {
            return Some(last.color);
        }

        // Find stops to interpolate between
        let mut lower_stop = &self.stops[0];
        let mut upper_stop = &self.stops[self.stops.len() - 1];

        for i in 0..self.stops.len() - 1 {
            if distance >= self.stops[i].position && distance <= self.stops[i + 1].position {
                lower_stop = &self.stops[i];
                upper_stop = &self.stops[i + 1];
                break;
            }
        }

        #[cfg(feature = "color-support")]
        {
            if lower_stop.position == upper_stop.position {
                Some(lower_stop.color)
            } else {
                // Simple nearest-neighbor interpolation for generic colors
                let t =
                    (distance - lower_stop.position) / (upper_stop.position - lower_stop.position);
                if t < 0.5 {
                    Some(lower_stop.color)
                } else {
                    Some(upper_stop.color)
                }
            }
        }

        #[cfg(not(feature = "color-support"))]
        {
            let mid = (lower_stop.position + upper_stop.position) / 2.0;
            if distance <= mid {
                Some(lower_stop.color)
            } else {
                Some(upper_stop.color)
            }
        }
    }

    /// Get the center point, in percent of the filled rectangle's width and
    /// height from its top left corner (see [`RadialGradient::new`])
    pub fn center(&self) -> Point {
        self.center
    }

    /// Check if the gradient is valid
    pub fn is_valid(&self) -> bool {
        self.stops.len() >= 2
    }
}

/// Pattern fill types for advanced styling
///
/// Patterns are anchored at the origin and repeat regularly in every
/// direction, negative coordinates included. A `spacing` or `size` of 0 is
/// treated as 1. A `width` of 0 draws no lines, a `width` of at least
/// `spacing` covers everything, and a `radius` of 0 leaves one pixel per dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PatternType {
    /// Horizontal lines
    HorizontalLines {
        /// Spacing between lines in pixels
        spacing: u32,
        /// Width of each line in pixels
        width: u32,
    },
    /// Vertical lines
    VerticalLines {
        /// Spacing between lines in pixels
        spacing: u32,
        /// Width of each line in pixels
        width: u32,
    },
    /// Diagonal lines
    DiagonalLines {
        /// Spacing between lines in pixels
        spacing: u32,
        /// Width of each line in pixels
        width: u32,
    },
    /// Dots
    Dots {
        /// Spacing between dot centers in pixels
        spacing: u32,
        /// Radius of each dot in pixels
        radius: u32,
    },
    /// Checkerboard
    Checkerboard {
        /// Size of each square in pixels
        size: u32,
    },
    /// Cross hatch
    CrossHatch {
        /// Spacing between lines in pixels
        spacing: u32,
        /// Width of each line in pixels
        width: u32,
    },
}

/// Pattern fill definition
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct PatternFill<C: PixelColor> {
    /// Foreground color (pattern color)
    pub foreground: C,
    /// Background color
    pub background: C,
    /// Pattern type
    pub pattern: PatternType,
}

impl<C: PixelColor> PatternFill<C> {
    /// Create a new pattern fill
    pub const fn new(foreground: C, background: C, pattern: PatternType) -> Self {
        Self {
            foreground,
            background,
            pattern,
        }
    }

    /// Check if a pixel at the given position should use foreground color
    ///
    /// See [`PatternType`] for negative coordinates and zero parameters.
    pub fn is_foreground(&self, x: i32, y: i32) -> bool {
        match self.pattern {
            PatternType::HorizontalLines { spacing, width } => wrap(y, spacing) < width,
            PatternType::VerticalLines { spacing, width } => wrap(x, spacing) < width,
            PatternType::DiagonalLines { spacing, width } => {
                // (x + y) mod spacing, without forming a sum that can overflow
                let a = wrap(x, spacing);
                let b = wrap(y, spacing);
                let room = spacing.max(1) - b;
                let sum = if a >= room { a - room } else { a + b };
                sum < width
            }
            PatternType::Dots { spacing, radius } => {
                let center = spacing.max(1) / 2;
                let dx = u64::from(wrap(x, spacing).abs_diff(center));
                let dy = u64::from(wrap(y, spacing).abs_diff(center));
                // dx and dy are at most 2^31, so neither side overflows u64
                let radius = u64::from(radius);
                dx * dx + dy * dy <= radius * radius
            }
            PatternType::Checkerboard { size } => {
                is_even_square(x, size) == is_even_square(y, size)
            }
            PatternType::CrossHatch { spacing, width } => {
                wrap(y, spacing) < width || wrap(x, spacing) < width
            }
        }
    }

    /// Get the color at a specific position
    pub fn color_at(&self, x: i32, y: i32) -> C {
        if self.is_foreground(x, y) {
            self.foreground
        } else {
            self.background
        }
    }
}

/// Euclidean remainder of `v` by `spacing` (0 counts as 1), in `u32` only so
/// that targets without 64-bit division hardware pay nothing extra per pixel
fn wrap(v: i32, spacing: u32) -> u32 {
    let n = spacing.max(1);
    if v >= 0 {
        v as u32 % n
    } else {
        // !v is -v - 1, which is non-negative
        n - 1 - (!v as u32 % n)
    }
}

/// Whether the Euclidean quotient of `v` by `size` (0 counts as 1) is even
fn is_even_square(v: i32, size: u32) -> bool {
    let n = size.max(1);
    if v >= 0 {
        (v as u32 / n).is_multiple_of(2)
    } else {
        // the quotient is -(!v / n) - 1
        !(!v as u32 / n).is_multiple_of(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    fn test_linear_gradient_simple() {
        let gradient: LinearGradient<Rgb565, 8> =
            LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, GradientDirection::Horizontal)
                .unwrap();

        assert!(gradient.is_valid());
        assert_eq!(gradient.stop_count(), 2);
    }

    #[test]
    fn test_gradient_color_at() {
        let mut gradient: LinearGradient<Rgb565, 4> =
            LinearGradient::new(GradientDirection::Horizontal);
        gradient.add_stop(0.0, Rgb565::RED).unwrap();
        gradient.add_stop(1.0, Rgb565::BLUE).unwrap();

        // Test edge colors
        assert_eq!(gradient.color_at(0.0), Some(Rgb565::RED));
        assert_eq!(gradient.color_at(1.0), Some(Rgb565::BLUE));
    }

    #[test]
    fn test_pattern_fill() {
        let pattern = PatternFill::new(
            Rgb565::BLACK,
            Rgb565::WHITE,
            PatternType::Checkerboard { size: 10 },
        );

        assert_eq!(pattern.color_at(0, 0), Rgb565::BLACK);
        assert_eq!(pattern.color_at(10, 0), Rgb565::WHITE);
        assert_eq!(pattern.color_at(0, 10), Rgb565::WHITE);
        assert_eq!(pattern.color_at(10, 10), Rgb565::BLACK);
    }
}
