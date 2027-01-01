//! Axis system for embedded graphics charts.
//!
//! This module provides a comprehensive axis system including linear axes,
//! automatic tick generation, and configurable styling. The axis system
//! integrates seamlessly with existing chart types while maintaining
//! no_std compatibility and memory efficiency.
//!
//! # Stability
//!
//! The axis configuration structs and the scale enums are
//! `#[non_exhaustive]`, so fields and variants can be added in a minor
//! release. Outside this crate, build structs through their constructors and
//! `with_*` methods, and give `match` expressions a wildcard arm.
//!
//! A struct literal does not compile:
//!
//! ```compile_fail,E0639
//! use embedded_charts::axes::ScaleConfig;
//!
//! let _config = ScaleConfig {
//!     min: 0.0,
//!     max: 10.0,
//!     include_zero: false,
//!     nice_bounds: true,
//! };
//! ```
//!
//! The constructor and `with_*` methods do:
//!
//! ```
//! use embedded_charts::axes::ScaleConfig;
//!
//! let config = ScaleConfig::new(0.0, 10.0)
//!     .with_include_zero(false);
//! assert_eq!(config.max, 10.0);
//! ```
//!
//! The same holds for `RangeCalculationConfig`:
//!
//! ```compile_fail
//! use embedded_charts::axes::RangeCalculationConfig;
//!
//! let _config = RangeCalculationConfig {
//!     target_tick_count: 5,
//!     zero_threshold: 0.3,
//!     negative_margin: 1.1,
//!     far_from_zero_margin: 0.9,
//! };
//! ```
//!
//! ```
//! use embedded_charts::axes::RangeCalculationConfig;
//!
//! let config = RangeCalculationConfig::new().with_target_tick_count(7);
//! assert_eq!(config.target_tick_count, 7);
//! ```
//!
//! An exhaustive `match` on a `#[non_exhaustive]` enum does not compile:
//!
//! ```compile_fail
//! use embedded_charts::axes::AxisScaleType;
//!
//! fn name(scale: AxisScaleType) -> &'static str {
//!     match scale {
//!         AxisScaleType::Linear => "linear",
//!         AxisScaleType::Log10 => "log10",
//!         AxisScaleType::LogE => "loge",
//!         AxisScaleType::LogBase(_) => "log",
//!         AxisScaleType::Custom => "custom",
//!     }
//! }
//! ```
//!
//! With a wildcard arm it does:
//!
//! ```
//! use embedded_charts::axes::AxisScaleType;
//!
//! fn name(scale: AxisScaleType) -> &'static str {
//!     match scale {
//!         AxisScaleType::Linear => "linear",
//!         AxisScaleType::Log10 => "log10",
//!         AxisScaleType::LogE => "loge",
//!         AxisScaleType::LogBase(_) => "log",
//!         AxisScaleType::Custom => "custom",
//!         _ => "other",
//!     }
//! }
//! assert_eq!(name(AxisScaleType::Linear), "linear");
//! ```

pub mod builder;
pub mod linear;
pub mod range;
pub mod scale;
pub mod style;
pub mod ticks;
pub mod traits;

pub use builder::presets;
pub use builder::*;
pub use linear::*;
pub use range::*;
pub use scale::*;
pub use style::*;
pub use ticks::*;
pub use traits::*;

/// Axis orientation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisOrientation {
    /// Horizontal axis (X-axis)
    Horizontal,
    /// Vertical axis (Y-axis)
    Vertical,
}

/// Axis position relative to the chart area
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisPosition {
    /// Bottom of the chart (for X-axis)
    Bottom,
    /// Top of the chart (for X-axis)
    Top,
    /// Left of the chart (for Y-axis)
    Left,
    /// Right of the chart (for Y-axis)
    Right,
}

/// Common axis configuration
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct AxisConfig<T> {
    /// Minimum value of the axis
    pub min: T,
    /// Maximum value of the axis
    pub max: T,
    /// Axis orientation
    pub orientation: AxisOrientation,
    /// Axis position
    pub position: AxisPosition,
    /// Whether to show the axis line
    pub show_line: bool,
    /// Whether to show tick marks
    pub show_ticks: bool,
    /// Whether to show labels
    pub show_labels: bool,
    /// Whether to show grid lines
    pub show_grid: bool,
}

impl<T> AxisConfig<T>
where
    T: Copy + PartialOrd,
{
    /// Create a new axis configuration
    pub fn new(min: T, max: T, orientation: AxisOrientation, position: AxisPosition) -> Self {
        Self {
            min,
            max,
            orientation,
            position,
            show_line: true,
            show_ticks: true,
            show_labels: true,
            show_grid: false,
        }
    }

    /// Set whether to show the axis line
    pub fn with_show_line(mut self, show: bool) -> Self {
        self.show_line = show;
        self
    }

    /// Set whether to show tick marks
    pub fn with_show_ticks(mut self, show: bool) -> Self {
        self.show_ticks = show;
        self
    }

    /// Set whether to show labels
    pub fn with_show_labels(mut self, show: bool) -> Self {
        self.show_labels = show;
        self
    }

    /// Set whether to show grid lines
    pub fn with_show_grid(mut self, show: bool) -> Self {
        self.show_grid = show;
        self
    }

    /// Get the range of the axis
    pub fn range(&self) -> (T, T) {
        (self.min, self.max)
    }

    /// Check if the axis is horizontal
    pub fn is_horizontal(&self) -> bool {
        self.orientation == AxisOrientation::Horizontal
    }

    /// Check if the axis is vertical
    pub fn is_vertical(&self) -> bool {
        self.orientation == AxisOrientation::Vertical
    }
}

impl<T> Default for AxisConfig<T>
where
    T: Default + Copy + PartialOrd,
{
    fn default() -> Self {
        Self {
            min: T::default(),
            max: T::default(),
            orientation: AxisOrientation::Horizontal,
            position: AxisPosition::Bottom,
            show_line: true,
            show_ticks: true,
            show_labels: true,
            show_grid: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_axis_config_creation() {
        let config = AxisConfig::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
        assert_eq!(config.min, 0.0);
        assert_eq!(config.max, 10.0);
        assert!(config.is_horizontal());
        assert!(!config.is_vertical());
    }

    #[test]
    fn test_axis_config_range() {
        let config = AxisConfig::new(5, 15, AxisOrientation::Vertical, AxisPosition::Left);
        assert_eq!(config.range(), (5, 15));
    }
}
