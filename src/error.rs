//! Error types and result handling for the embedded graphics chart library.
//!
//! This module provides comprehensive error handling for all chart operations while maintaining
//! compatibility with both `std` and `no_std` environments. All error types implement the
//! necessary traits for proper error propagation and debugging.
//!
//! # Error Categories
//!
//! The library uses a hierarchical error system with specific error types for different
//! operation categories:
//!
//! - [`ChartError`] - Main error type for high-level chart operations
//! - [`DataError`] - Errors related to data management and processing
//! - [`RenderError`] - Errors during rendering and drawing operations
//! - [`LayoutError`] - Errors in chart layout and positioning
//!
//! # Error Handling Patterns
//!
//! ## Basic Error Handling
//! ```rust
//! use embedded_charts::error::DataError;
//! use embedded_charts::prelude::*;
//!
//! let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
//! match data.push(Point2D::new(0.0, 10.0)) {
//!     Ok(()) => println!("Data added successfully"),
//!     Err(DataError::BufferFull) => println!("Data series is full"),
//!     Err(e) => println!("Other error: {}", e),
//! }
//! ```
//!
//! ## Using Result Types
//! ```rust
//! # #[cfg(feature = "line")]
//! # {
//! use embedded_charts::prelude::*;
//! use embedded_charts::error::ChartResult;
//!
//! fn create_chart() -> ChartResult<LineChart<embedded_graphics::pixelcolor::Rgb565>> {
//!     LineChart::builder()
//!         .line_color(embedded_graphics::pixelcolor::Rgb565::BLUE)
//!         .build()
//! }
//! # }
//! ```
//!
//! ## Error Propagation
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::error::{ChartResult, DataError};
//!
//! fn process_data() -> ChartResult<()> {
//!     let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
//!     data.push(Point2D::new(0.0, 10.0))?; // Automatically converts DataError to ChartError
//!     Ok(())
//! }
//! ```
//!
//! # no_std Compatibility
//!
//! All error types are designed to work in `no_std` environments:
//! - No heap allocation for error messages
//! - All error enums are `#[non_exhaustive]`: a `match` on one needs a wildcard arm
//! - Implement `core::fmt::Display` instead of `std::fmt::Display`
//! - Implement `core::error::Error` (the same trait as `std::error::Error`), so no `std` feature is needed
//!
//! # Memory Efficiency
//!
//! Error types are designed for minimal memory usage:
//! - All error types are `Copy` and carry no context data
//! - No dynamic string allocation
//! - `DataError`, `LayoutError` and `RenderError` are at most one byte
//!
//! # Stability
//!
//! Every public error enum is `#[non_exhaustive]`, so new variants can be added in a minor
//! release. The doctests below pin that policy (see `docs/POLICY.md`): each `compile_fail`
//! block is an exhaustive `match` without a wildcard arm, which cannot compile outside this
//! crate while the attribute is present. The passing block next to it is the same `match`
//! plus a `_ =>` arm, so the failure can only come from the missing wildcard.
//!
//! `ChartError`, without a wildcard arm:
//! ```compile_fail
//! use embedded_charts::error::{ChartError};
//! fn name(e: ChartError) -> &'static str {
//!     match e {
//!         ChartError::InsufficientData => "InsufficientData",
//!         ChartError::InvalidRange => "InvalidRange",
//!         ChartError::InvalidData => "InvalidData",
//!         ChartError::MemoryFull => "MemoryFull",
//!         ChartError::RenderingError => "RenderingError",
//!         ChartError::InvalidConfiguration => "InvalidConfiguration",
//!         ChartError::DataError(_) => "DataError",
//!     }
//! }
//! assert!(!name(ChartError::InsufficientData).is_empty());
//! ```
//!
//! `ChartError`, with a wildcard arm:
//! ```rust
//! use embedded_charts::error::{ChartError};
//! fn name(e: ChartError) -> &'static str {
//!     match e {
//!         ChartError::InsufficientData => "InsufficientData",
//!         ChartError::InvalidRange => "InvalidRange",
//!         ChartError::InvalidData => "InvalidData",
//!         ChartError::MemoryFull => "MemoryFull",
//!         ChartError::RenderingError => "RenderingError",
//!         ChartError::InvalidConfiguration => "InvalidConfiguration",
//!         ChartError::DataError(_) => "DataError",
//!         _ => "other",
//!     }
//! }
//! assert!(!name(ChartError::InsufficientData).is_empty());
//! ```
//!
//! `DataError`, without a wildcard arm:
//! ```compile_fail
//! use embedded_charts::error::{DataError};
//! fn name(e: DataError) -> &'static str {
//!     match e {
//!         DataError::InvalidDataPoint => "InvalidDataPoint",
//!         DataError::BufferFull => "BufferFull",
//!         DataError::InsufficientData => "InsufficientData",
//!     }
//! }
//! assert!(!name(DataError::InvalidDataPoint).is_empty());
//! ```
//!
//! `DataError`, with a wildcard arm:
//! ```rust
//! use embedded_charts::error::{DataError};
//! fn name(e: DataError) -> &'static str {
//!     match e {
//!         DataError::InvalidDataPoint => "InvalidDataPoint",
//!         DataError::BufferFull => "BufferFull",
//!         DataError::InsufficientData => "InsufficientData",
//!         _ => "other",
//!     }
//! }
//! assert!(!name(DataError::InvalidDataPoint).is_empty());
//! ```
//!
//! `LayoutError`, without a wildcard arm:
//! ```compile_fail
//! use embedded_charts::error::{LayoutError};
//! fn name(e: LayoutError) -> &'static str {
//!     match e {
//!         LayoutError::InsufficientSpace => "InsufficientSpace",
//!     }
//! }
//! assert!(!name(LayoutError::InsufficientSpace).is_empty());
//! ```
//!
//! `LayoutError`, with a wildcard arm:
//! ```rust
//! use embedded_charts::error::{LayoutError};
//! fn name(e: LayoutError) -> &'static str {
//!     match e {
//!         LayoutError::InsufficientSpace => "InsufficientSpace",
//!         _ => "other",
//!     }
//! }
//! assert!(!name(LayoutError::InsufficientSpace).is_empty());
//! ```
//!
//! `RenderError`, without a wildcard arm:
//! ```compile_fail
//! use embedded_charts::error::{RenderError};
//! fn name(e: RenderError) -> &'static str {
//!     match e {
//!         RenderError::DrawingFailed => "DrawingFailed",
//!         RenderError::TextRenderingFailed => "TextRenderingFailed",
//!     }
//! }
//! assert!(!name(RenderError::DrawingFailed).is_empty());
//! ```
//!
//! `RenderError`, with a wildcard arm:
//! ```rust
//! use embedded_charts::error::{RenderError};
//! fn name(e: RenderError) -> &'static str {
//!     match e {
//!         RenderError::DrawingFailed => "DrawingFailed",
//!         RenderError::TextRenderingFailed => "TextRenderingFailed",
//!         _ => "other",
//!     }
//! }
//! assert!(!name(RenderError::DrawingFailed).is_empty());
//! ```

#[cfg(feature = "std")]
extern crate std;

/// Main error type for chart operations.
///
/// This is the primary error type returned by most chart operations. It encompasses
/// all possible error conditions that can occur during chart creation, configuration,
/// and rendering.
///
/// # Error Variants
///
/// - **Data-related errors**: Issues with data series, points, or bounds
/// - **Rendering errors**: Problems during drawing operations
/// - **Configuration errors**: Invalid chart or component configuration
/// - **Memory errors**: Buffer overflow or allocation failures
///
/// # Examples
///
/// ```rust,no_run
/// use embedded_charts::prelude::*;
/// use embedded_charts::error::ChartError;
///
/// // Example function that might return a ChartError
/// fn render_chart() -> Result<(), ChartError> {
///     // This would be actual chart rendering logic
///     Err(ChartError::InsufficientData)
/// }
///
/// match render_chart() {
///     Ok(()) => println!("Chart rendered successfully"),
///     Err(ChartError::InsufficientData) => println!("Not enough data to render"),
///     Err(ChartError::MemoryFull) => println!("Out of memory"),
///     Err(e) => println!("Other error: {}", e),
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChartError {
    /// Insufficient data to render the chart.
    ///
    /// This error occurs when a chart requires a minimum number of data points
    /// but the provided data series doesn't meet that requirement.
    InsufficientData,
    /// Invalid range specified for axis or data.
    ///
    /// Returned when axis ranges are invalid (e.g., min > max) or when
    /// data values fall outside expected ranges.
    InvalidRange,
    /// Invalid data provided.
    ///
    /// Generic error for data that doesn't meet the chart's requirements,
    /// such as NaN values, infinite values, or malformed data points.
    InvalidData,
    /// Memory allocation failed or buffer is full.
    ///
    /// Occurs when static buffers reach capacity or when memory allocation
    /// fails in `std` environments.
    MemoryFull,
    /// Error occurred during rendering.
    ///
    /// Generic rendering error for issues during the drawing process.
    RenderingError,
    /// Invalid configuration provided.
    ///
    /// Returned when chart configuration contains invalid or conflicting settings,
    /// for example an axis builder without a range, a legend with too many entries
    /// or a label that does not fit its buffer.
    InvalidConfiguration,
    /// Data error occurred.
    ///
    /// Specific data-related error with detailed error information.
    DataError(DataError),
}

/// Error type for data operations.
///
/// This error type covers all data-related operations including data series
/// management, data point validation, and data processing operations.
///
/// # Common Scenarios
///
/// - Adding data to a full buffer
/// - Processing invalid data points
/// - Computing bounds or statistics without enough data
///
/// # Examples
///
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_charts::error::DataError;
///
/// let mut series = StaticDataSeries::<Point2D, 10>::new();
///
/// // Fill the series to capacity
/// for i in 0..10 {
///     series.push(Point2D::new(i as f32, i as f32)).unwrap();
/// }
///
/// // This will return a BufferFull error
/// match series.push(Point2D::new(10.0, 10.0)) {
///     Err(DataError::BufferFull) => println!("Series is full"),
///     _ => unreachable!(),
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DataError {
    /// Invalid data point provided.
    ///
    /// Occurs when a data point contains invalid values such as
    /// NaN, infinity, or values outside acceptable ranges.
    InvalidDataPoint,
    /// Buffer capacity exceeded.
    ///
    /// Occurs when trying to add data to a full static buffer.
    BufferFull,
    /// Insufficient data to perform operation.
    ///
    /// Returned when an operation requires a minimum amount of data
    /// that isn't available.
    InsufficientData,
}

/// Error type for layout operations.
///
/// This error type covers chart layout calculations, component positioning,
/// and space allocation operations.
///
/// # Common Scenarios
///
/// - Insufficient space for chart components
///
/// # Examples
///
/// ```rust,no_run
/// use embedded_charts::prelude::*;
/// use embedded_charts::error::LayoutError;
/// use embedded_graphics::prelude::*;
///
/// // Example function that might return a LayoutError
/// fn check_layout_error() -> Result<(), LayoutError> {
///     // This would be actual layout calculation logic
///     Err(LayoutError::InsufficientSpace)
/// }
///
/// match check_layout_error() {
///     Ok(()) => println!("Layout calculated successfully"),
///     Err(LayoutError::InsufficientSpace) => println!("Viewport too small"),
///     Err(e) => println!("Layout error: {}", e),
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LayoutError {
    /// Insufficient space for layout.
    ///
    /// Occurs when the available viewport is too small to accommodate
    /// the chart and its components with the current configuration.
    InsufficientSpace,
}

/// Error type for rendering operations.
///
/// This error type covers low-level rendering operations including drawing
/// primitives, text rendering, and color operations.
///
/// # Common Scenarios
///
/// - Drawing operation failures
/// - Text rendering issues
///
/// # Examples
///
/// ```rust,no_run
/// use embedded_charts::prelude::*;
/// use embedded_charts::error::RenderError;
///
/// // Example function that might return a RenderError
/// fn draw_something() -> Result<(), RenderError> {
///     // This would be actual rendering logic
///     Err(RenderError::DrawingFailed)
/// }
///
/// match draw_something() {
///     Ok(()) => println!("Drawing completed successfully"),
///     Err(RenderError::DrawingFailed) => println!("Failed to draw"),
///     Err(RenderError::TextRenderingFailed) => println!("Failed to draw text"),
///     Err(e) => println!("Render error: {}", e),
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RenderError {
    /// Drawing operation failed.
    ///
    /// Generic error for drawing operations that fail due to
    /// display driver issues or invalid drawing parameters.
    DrawingFailed,
    /// Text rendering failed.
    ///
    /// Occurs when text cannot be rendered, typically due to
    /// font issues, invalid characters, or display limitations.
    TextRenderingFailed,
}

impl From<DataError> for ChartError {
    fn from(error: DataError) -> Self {
        ChartError::DataError(error)
    }
}

/// Lossy: every `LayoutError` becomes [`ChartError::InvalidConfiguration`].
impl From<LayoutError> for ChartError {
    fn from(_error: LayoutError) -> Self {
        ChartError::InvalidConfiguration
    }
}

/// Lossy: every `RenderError` becomes [`ChartError::RenderingError`].
impl From<RenderError> for ChartError {
    fn from(_error: RenderError) -> Self {
        ChartError::RenderingError
    }
}

/// Result type for chart operations
pub type ChartResult<T> = Result<T, ChartError>;

/// Result type for data operations
pub type DataResult<T> = Result<T, DataError>;

/// Result type for layout operations
pub type LayoutResult<T> = Result<T, LayoutError>;

/// Result type for rendering operations
pub type RenderResult<T> = Result<T, RenderError>;

// Implement core::error::Error for the error types (stable since Rust 1.81, no std needed)
impl core::error::Error for ChartError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            ChartError::DataError(err) => Some(err),
            _ => None,
        }
    }
}

impl core::error::Error for DataError {}

impl core::error::Error for LayoutError {}

impl core::error::Error for RenderError {}

// Implement Display trait for error types
impl core::fmt::Display for ChartError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ChartError::InsufficientData => write!(f, "Insufficient data to render the chart"),
            ChartError::InvalidRange => write!(f, "Invalid range specified for axis or data"),
            ChartError::InvalidData => write!(f, "Invalid data provided"),
            ChartError::MemoryFull => write!(f, "Memory allocation failed or buffer is full"),
            ChartError::RenderingError => write!(f, "Error occurred during rendering"),
            ChartError::InvalidConfiguration => write!(f, "Invalid configuration provided"),
            ChartError::DataError(err) => write!(f, "Data error: {err}"),
        }
    }
}

impl core::fmt::Display for DataError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DataError::InvalidDataPoint => write!(f, "Invalid data point provided"),
            DataError::BufferFull => write!(f, "Buffer capacity exceeded"),
            DataError::InsufficientData => write!(f, "Insufficient data to perform operation"),
        }
    }
}

impl core::fmt::Display for LayoutError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            LayoutError::InsufficientSpace => write!(f, "Insufficient space for layout"),
        }
    }
}

impl core::fmt::Display for RenderError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            RenderError::DrawingFailed => write!(f, "Drawing operation failed"),
            RenderError::TextRenderingFailed => write!(f, "Text rendering failed"),
        }
    }
}
