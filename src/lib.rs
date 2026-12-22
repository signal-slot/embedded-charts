//! # Embedded Charts
//!
//! A production-ready, no_std graph framework for embedded systems using embedded-graphics.
//!
//! This library provides comprehensive chart types (line, bar, pie, scatter, gauge), axes, grids,
//! legends, real-time data streaming capabilities, and customizable styling while maintaining
//! memory efficiency and performance suitable for resource-constrained environments.
//!
//! ## Features
//!
//! - **Memory Efficient**: Static allocation with compile-time bounds, no heap usage
//! - **Performance Optimized**: Designed for real-time rendering on embedded systems
//! - **Flexible**: Plugin-like architecture for custom chart types
//! - **Easy to Use**: Fluent builder API with sensible defaults
//! - **std/no_std Compatible**: Full compatibility with both desktop and embedded environments
//! - **Rich Chart Types**: Line, bar, pie, gauge, and scatter charts with professional styling
//! - **Real-time Animation**: Streaming data with smooth transitions and configurable easing
//! - **Professional Styling**: Built-in themes, color palettes, and typography support
//!
//! ## Chart Types
//!
//! ### Line Charts
//! Multi-series line charts with markers, area filling, and smooth curves:
//! ```rust,no_run
//! # #[cfg(feature = "line")]
//! # {
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = LineChart::builder()
//!     .line_color(Rgb565::BLUE)
//!     .line_width(2)
//!     .with_markers(MarkerStyle {
//!         shape: MarkerShape::Circle,
//!         size: 6,
//!         color: Rgb565::RED,
//!         visible: true,
//!     })
//!     .build()?;
//! # Ok(())
//! # }
//! # }
//! ```
//!
//! ### Bar Charts
//! Vertical and horizontal bar charts with stacking support:
//! ```rust,no_run
//! # #[cfg(feature = "bar")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = BarChart::builder()
//!     .orientation(BarOrientation::Vertical)
//!     .bar_width(BarWidth::Fixed(20))
//!     .colors(&[Rgb565::GREEN])
//!     .build()?;
//! Ok(())
//! # }
//! ```
//!
//! ### Pie Charts
//! Full circle pie charts with professional styling:
//! ```rust,no_run
//! # #[cfg(feature = "pie")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = PieChart::builder()
//!     .radius(80)
//!     .colors(&[Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN])
//!     .with_title("Market Share")
//!     .build()?;
//! Ok(())
//! # }
//! ```
//!
//! ### Donut Charts
//! Pie charts with hollow centers for improved information density:
//! ```rust,no_run
//! # #[cfg(feature = "pie")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! // Balanced donut chart (50% inner radius)
//! let chart = PieChart::builder()
//!     .radius(80)
//!     .donut(40) // Inner radius of 40 pixels
//!     .colors(&[Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN])
//!     .with_title("Storage Usage")
//!     .build()?;
//! Ok(())
//! # }
//! ```
//!
//! #### Donut Chart Best Practices for Embedded Systems
//!
//! **Optimal Inner Radius Ratios:**
//! - **Thin donut (20-30% inner)**: Emphasizes data segments, good for detailed analysis
//! - **Balanced donut (40-60% inner)**: Best overall readability and visual balance
//! - **Thick donut (70-80% inner)**: Maximizes center space for additional content
//!
//! **Memory Considerations:**
//! - Donut charts use the same memory footprint as regular pie charts
//! - Center area can display totals, units, or status without additional memory cost
//! - Smaller outer radius improves performance on resource-constrained systems
//!
//! **Display Size Guidelines:**
//! - Small displays (≤128px): Use 50% inner radius with 60px outer radius
//! - Medium displays (240px): Use 40-60% inner radius with 80px outer radius  
//! - Large displays (≥480px): Use any ratio with 100px+ outer radius for clarity
//!
//! ### Gauge Charts
//! Semicircle gauges with threshold zones and custom indicators:
//! ```rust,no_run
//! # #[cfg(feature = "gauge")]
//! # fn test() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = GaugeChart::builder()
//!     .gauge_type(GaugeType::Semicircle)
//!     .value_range(0.0, 100.0)
//!     .add_threshold_zone(70.0, 100.0, Rgb565::RED)
//!     .build()?;
//! Ok(())
//! # }
//! ```
//!
//! ## Data Management
//!
//! ### Static Data Series
//! Fixed-capacity data storage for predictable memory usage:
//! ```rust
//! use embedded_charts::prelude::*;
//!
//! // Create a series with capacity for 256 points
//! let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
//! series.push(Point2D::new(0.0, 10.0))?;
//! series.push(Point2D::new(1.0, 20.0))?;
//!
//! // Create from tuples using the macro
//! let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
//! # Ok::<(), embedded_charts::error::DataError>(())
//! ```
//!
//! ### Multi-Series Data
//! Container for multiple data series with automatic color assignment:
//! ```rust
//! use embedded_charts::prelude::*;
//!
//! // Container for 8 series, 256 points each
//! let mut multi_series: MultiSeries<Point2D, 8, 256> = MultiSeries::new();
//!
//! let temp_data = data_points![(0.0, 22.5), (1.0, 23.1), (2.0, 24.2)];
//! let humidity_data = data_points![(0.0, 65.0), (1.0, 68.0), (2.0, 72.0)];
//!
//! multi_series.add_series(temp_data)?;
//! multi_series.add_series(humidity_data)?;
//! # Ok::<(), embedded_charts::error::DataError>(())
//! ```
//!
//! ## Professional Styling
//!
//! ### Themes and Color Palettes
//! Built-in themes optimized for different display types:
//! ```rust,no_run
//! # #[cfg(feature = "color-support")]
//! # {
//! use embedded_charts::prelude::*;
//! use embedded_charts::style::rgb565_palettes;
//!
//! // Professional color palettes
//! let colors = rgb565_palettes::professional_palette();
//! let nature_colors = rgb565_palettes::nature_palette();
//! let ocean_colors = rgb565_palettes::ocean_palette();
//!
//! // Complete themes
//! let light_theme: Theme<Rgb565> = Theme::light();
//! let dark_theme: Theme<Rgb565> = Theme::dark();
//! let cyberpunk_theme: Theme<Rgb565> = Theme::cyberpunk();
//! # }
//! ```
//!
//! ### Chart Configuration
//! Fluent configuration with the `chart_config!` macro:
//! ```rust
//! use embedded_charts::chart_config;
//! use embedded_charts::prelude::*;
//!
//! let config = chart_config! {
//!     title: "Temperature Monitor",
//!     background: Rgb565::WHITE,
//!     margins: Margins::all(10),
//!     grid: true,
//! };
//! ```
//!
//! ## Real-time Animation
//!
//! ### Streaming Data (requires "animations" feature)
//! ```rust,no_run
//! # #[cfg(all(feature = "animations", feature = "line"))]
//! # {
//! use embedded_charts::data::SlidingWindowSeries;
//! use embedded_charts::prelude::*;
//!
//! // Sliding window for real-time data
//! let mut streaming_data: SlidingWindowSeries<Point2D, 100> =
//!     SlidingWindowSeries::new();
//!
//! // Add data points (automatically removes old ones)
//! let timestamp = 1.0;
//! let value = 25.0;
//! streaming_data.push(Point2D::new(timestamp, value));
//!
//! // Create a chart for rendering
//! let chart: LineChart<Rgb565> = LineChart::builder().build()?;
//! let config: ChartConfig<Rgb565> = ChartConfig::default();
//! let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
//! // chart.draw(&streaming_data, &config, viewport, &mut display)?;
//! # }
//! # Ok::<(), embedded_charts::error::ChartError>(())
//! ```
//!
//! ## System Optimization
//!
//! ### Feature Configuration
//!
//! Math backends (`floating-point`, `libm-math`, `fixed-point`, `cordic-math`,
//! `integer-math`) are selected at compile time. Enabling several is allowed, because
//! cargo unifies features across a dependency graph; the highest-precedence one wins:
//! `floating-point` > `libm-math` > `fixed-point` > `cordic-math` > `integer-math`.
//! The `std` and `no_std` features enable `floating-point`, so to use another backend
//! disable default features and don't enable `std`/`no_std`. With no backend enabled,
//! a plain `f32` fallback is used. See [`config::math_backend`] for the active one.
//!
//! The crate is `no_std` whenever the `std` feature is off, so every backend builds
//! for bare-metal targets. The `no_std` feature is only an alias that enables
//! `floating-point`; it is not needed to get a `no_std` build. On an FPU-less MCU,
//! pick a non-default backend like this (do not enable `std` or `no_std`):
//!
//! ```toml
//! [dependencies]
//! embedded-charts = { version = "0.4", default-features = false, features = ["basic-charts", "fixed-point"] }
//! ```
//!
//! Items that need `alloc` (boxed custom scales) are available only with the
//! `alloc` or `std` feature. The error types implement `core::error::Error` without
//! any feature.
//!
//! Choose the appropriate feature set for your target system's capabilities:
//!
//! ```toml
//! # Minimal configuration - Integer math only
//! [dependencies]
//! embedded-charts = {
//!     version = "0.4",
//!     default-features = false,
//!     features = ["integer-math"]
//! }
//!
//! # Balanced configuration - Fixed-point math with color support
//! [dependencies]
//! embedded-charts = {
//!     version = "0.4",
//!     default-features = false,
//!     features = ["fixed-point", "color-support"]
//! }
//!
//! # Full-featured configuration - All features enabled
//! [dependencies]
//! embedded-charts = {
//!     version = "0.4",
//!     default-features = false,
//!     features = ["floating-point", "animations", "color-support"]
//! }
//! ```
//!
//! ### Heap Allocation (`alloc` feature)
//! The crate needs no heap allocator by default on `no_std` targets: without the
//! `alloc` feature it never references the `alloc` crate, so binaries link without
//! a `#[global_allocator]`. The optional `alloc` feature (enabled by `std`) adds the
//! few heap-backed APIs, such as `AxisScale::Custom(Box<dyn ScaleTransform>)`.
//!
//! ### no_std Usage
//! Complete example for embedded systems:
//! ```rust
//! # #[cfg(all(feature = "line", feature = "floating-point"))]
//! # fn main() {
//! // In firmware the crate root would start with `#![no_std]`.
//! use embedded_charts::prelude::*;
//! use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
//!
//! fn render_sensor_chart() -> Result<(), embedded_charts::error::ChartError> {
//!     // Create data series with static allocation
//!     let mut sensor_data: StaticDataSeries<Point2D, 64> = StaticDataSeries::new();
//!     let _ = sensor_data.push(Point2D::new(0.0, 22.5));
//!     let _ = sensor_data.push(Point2D::new(1.0, 23.1));
//!
//!     // Create minimal chart for small displays
//!     let _chart = LineChart::builder()
//!         .line_color(Rgb565::BLUE)
//!         .build()?;
//!
//!     // Render to embedded display
//!     let _viewport = Rectangle::new(Point::zero(), Size::new(128, 64));
//!     // chart.draw(&sensor_data, chart.config(), _viewport, &mut display)?;
//!     Ok(())
//! }
//!
//! assert!(render_sensor_chart().is_ok());
//! # }
//! # #[cfg(not(all(feature = "line", feature = "floating-point")))]
//! # fn main() {}
//! ```
//!
//! ## Complete Example
//!
//! Professional multi-series chart:
//! ```rust
//! # #[cfg(all(feature = "line", feature = "floating-point"))]
//! # fn main() -> Result<(), embedded_charts::error::ChartError> {
//! use embedded_charts::prelude::*;
//! use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
//!
//! // Create sample data
//! let temp_data = data_points![(0.0, 22.5), (1.0, 23.1), (2.0, 24.2), (3.0, 23.8)];
//! let humidity_data = data_points![(0.0, 65.0), (1.0, 68.0), (2.0, 72.0), (3.0, 70.0)];
//!
//! // Create multi-series container
//! let mut multi_series: MultiSeries<Point2D, 8, 256> = MultiSeries::new();
//! multi_series.add_series(temp_data)?;
//! multi_series.add_series(humidity_data)?;
//!
//! // Create a simple line chart
//! let chart = LineChart::builder()
//!     .line_color(Rgb565::BLUE)
//!     .build()?;
//!
//! // Configure the chart
//! let config: ChartConfig<Rgb565> = ChartConfig::default();
//!
//! // Render to display
//! let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
//! // chart.draw(&multi_series, &config, viewport, &mut display)?;
//! # let _ = (chart, config, viewport);
//! # Ok(())
//! # }
//! # #[cfg(not(all(feature = "line", feature = "floating-point")))]
//! # fn main() {}
//! ```
//!
//! ## Module Organization
//!
//! - [`chart`] - Chart implementations (line, curve, bar, stacked, pie, gauge, scatter, heatmap, box plot, error bars)
//! - [`data`] - Data series and point management
//! - [`fluent`] - Fluent API for easy chart creation
//! - [`style`] - Styling, themes, and color palettes
//! - [`axes`] - Axis configuration and rendering
//! - [`grid`] - Grid system for chart backgrounds
//! - [`legend`] - Legend positioning and styling
//! - `animation` - Real-time animations and transitions (feature-gated)
//! - [`render`] - Low-level rendering primitives
//! - [`layout`] - Chart layout and positioning
//! - [`dashboard`] - Dashboard layouts that combine several charts
//! - [`platform`] - Platform-specific optimizations
//! - `interaction` - Viewport zoom/pan and nearest-point hit testing (feature `interaction`)
//! - [`time`] - Time abstraction for animations
//! - [`math`] - Mathematical operations abstraction
//! - [`error`] - Error types and handling
//! - [`prelude`] - Convenient re-exports for common usage
//!
//! The [`prelude`] lists the commonly used items; the full API reference is on
//! [docs.rs](https://docs.rs/embedded-charts).

#![cfg_attr(not(any(feature = "std", test)), no_std)]
#![deny(missing_docs)]
#![deny(unsafe_code)]

// Conditional std imports
#[cfg(feature = "std")]
extern crate std;

// Heap allocation is optional: only the `alloc` feature (enabled by `std`)
// references the `alloc` crate, so no_std builds need no global allocator.
#[cfg(feature = "alloc")]
extern crate alloc;

// Math abstraction layer - always available
pub mod math;

// Core modules
pub mod chart;
pub mod data;
pub mod fluent;
pub mod layout;
pub mod render;
pub mod style;

// Grid system
pub mod grid;

// Optional modules based on features
#[cfg(feature = "animations")]
pub mod animation;

// Time abstraction layer
pub mod time;

pub mod axes;

pub mod legend;

// Fixed-capacity sliding window and its stats. Internal: `MemoryStats` is
// public as `data::streaming::MemoryStats`. Only `animations` code uses it.
#[cfg(feature = "animations")]
pub(crate) mod memory;

// Platform-specific optimizations
pub mod platform;

// Dashboard layout system
pub mod dashboard;

// Convenience re-exports
pub mod prelude;

// Error types
pub mod error;

/// Viewport zoom/pan and nearest-point hit testing
#[cfg(feature = "interaction")]
pub mod interaction;

// Re-export commonly used types
pub use embedded_graphics;
pub use heapless;

/// The math backend lives only at `embedded_charts::math::Math`; the crate
/// root no longer re-exports it.
///
/// ```compile_fail,E0432
/// use embedded_charts::Math;
/// ```
///
/// ```
/// use embedded_charts::math::Math;
/// ```
const _ROOT_MATH_REEXPORT_REMOVED: () = ();

/// Current version of the library
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Library configuration and feature detection
pub mod config {
    /// Check if std is available
    pub const fn has_std() -> bool {
        cfg!(feature = "std")
    }

    /// Check if the `floating-point` (micromath) backend is the active math backend
    pub const fn has_floating_point() -> bool {
        cfg!(feature = "floating-point")
    }

    /// Check if the fixed-point backend is the active math backend
    /// (i.e. `fixed-point` is enabled and no higher-precedence backend is)
    pub const fn has_fixed_point() -> bool {
        cfg!(all(
            feature = "fixed-point",
            not(any(feature = "floating-point", feature = "libm-math"))
        ))
    }

    /// Check if the integer-only backend is the active math backend
    /// (i.e. `integer-math` is enabled and no higher-precedence backend is)
    pub const fn has_integer_math() -> bool {
        cfg!(all(
            feature = "integer-math",
            not(any(
                feature = "floating-point",
                feature = "libm-math",
                feature = "fixed-point",
                feature = "cordic-math"
            ))
        ))
    }

    /// Check if animations are available
    pub const fn has_animations() -> bool {
        cfg!(feature = "animations")
    }

    /// Get the math backend name
    pub const fn math_backend() -> &'static str {
        #[cfg(feature = "floating-point")]
        return "floating-point";

        #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
        return "libm";

        #[cfg(all(
            feature = "fixed-point",
            not(any(feature = "floating-point", feature = "libm-math"))
        ))]
        return "fixed-point";

        #[cfg(all(
            feature = "cordic-math",
            not(any(
                feature = "floating-point",
                feature = "libm-math",
                feature = "fixed-point"
            ))
        ))]
        return "cordic";

        #[cfg(all(
            feature = "integer-math",
            not(any(
                feature = "floating-point",
                feature = "libm-math",
                feature = "fixed-point",
                feature = "cordic-math"
            ))
        ))]
        return "integer";

        #[cfg(not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math",
            feature = "integer-math"
        )))]
        return "default-floating-point";
    }
}

/// Compiles the Rust examples of `README.md` as doctests, when the features
/// that they use are enabled (`cargo test --doc --all-features`).
#[cfg(all(
    doctest,
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "animations",
    feature = "heatmap",
    feature = "interaction"
))]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
