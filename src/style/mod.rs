//! Styling system for charts.
//!
//! This module provides comprehensive styling capabilities for charts including
//! color palettes, themes, line styles, and fill styles. All styling is designed
//! to work efficiently on embedded systems with limited resources.
//!
//! ## Color System
//!
//! ### Color Palettes
//! Pre-defined color palettes optimized for different display types. The
//! pre-defined palettes need the `color-support` feature; without it, only the
//! custom palette part of this example runs.
//! ```rust
//! use embedded_charts::prelude::*;
//! #[cfg(feature = "color-support")]
//! use embedded_charts::style::rgb565_palettes;
//!
//! // Professional color palette (when color-support feature is enabled)
//! #[cfg(feature = "color-support")]
//! let colors = rgb565_palettes::professional_palette();
//!
//! // Nature-inspired palette
//! #[cfg(feature = "color-support")]
//! let nature_colors = rgb565_palettes::nature_palette();
//!
//! // Ocean-themed palette
//! #[cfg(feature = "color-support")]
//! let ocean_colors = rgb565_palettes::ocean_palette();
//!
//! // Custom palette
//! let mut custom_palette: ColorPalette<Rgb565, 8> = ColorPalette::new();
//! custom_palette.add_color(Rgb565::BLUE)?;
//! custom_palette.add_color(Rgb565::RED)?;
//! custom_palette.add_color(Rgb565::GREEN)?;
//! # Ok::<(), embedded_charts::error::ChartError>(())
//! ```
//!
//! ### Color Utilities
//! Advanced color manipulation and interpolation. The calls in this example
//! need the `color-support` feature; without it, they are left out.
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::style::{ColorInterpolation, ColorUtils};
//!
//! // Color interpolation for gradients (if color-support feature enabled)
//! let start_color = Rgb565::BLUE;
//! let end_color = Rgb565::RED;
//! #[cfg(feature = "color-support")]
//! let interpolated = Rgb565::interpolate(start_color, end_color, 0.5);
//!
//! // Color contrasting
//! #[cfg(feature = "color-support")]
//! let contrasting = ColorUtils::contrasting_color(Rgb565::BLUE);
//! ```
//!
//! ## Theme System
//!
//! Complete styling themes for different use cases. No chart takes a [`Theme`]
//! by itself: pass its colors to the chart and its config.
//! ```rust
//! use embedded_charts::prelude::*;
//!
//! // Light theme for bright displays
//! let light_theme: Theme<Rgb565> = Theme::light();
//!
//! // Dark theme for OLED displays
//! let dark_theme: Theme<Rgb565> = Theme::dark();
//!
//! // Vibrant theme for colorful displays
//! let vibrant_theme: Theme<Rgb565> = Theme::vibrant();
//!
//! // Cyberpunk theme for modern aesthetics
//! let cyberpunk_theme: Theme<Rgb565> = Theme::cyberpunk();
//!
//! // Theme provides colors for chart styling
//! let bg_color = dark_theme.background;
//! let text_color = dark_theme.text;
//! ```
//!
//! ### Custom Themes
//! Create custom themes for specific requirements:
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! // Use predefined themes or access theme colors
//! let custom_bg = Rgb565::BLACK;
//! let custom_text = Rgb565::WHITE;
//! let custom_grid = Rgb565::new(8, 8, 8);
//! let custom_primary = Rgb565::CYAN;
//! let custom_secondary = Rgb565::MAGENTA;
//! ```
//!
//! ## Line Styling
//!
//! Comprehensive line styling options:
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::style::{LineCap, LineJoin};
//!
//! // Solid line style
//! let solid_line = LineStyle::solid(Rgb565::BLUE)
//!     .width(2)
//!     .cap(LineCap::Round)
//!     .join(LineJoin::Round);
//!
//! // Dashed line style
//! let dashed_line = LineStyle::dashed(Rgb565::RED)
//!     .width(1)
//!     .cap(LineCap::Square)
//!     .join(LineJoin::Miter);
//!
//! // Dotted line style
//! let dotted_line = LineStyle::dotted(Rgb565::GREEN)
//!     .width(1)
//!     .cap(LineCap::Round)
//!     .join(LineJoin::Round);
//! ```
//!
//! ### Line Patterns
//! Available line patterns:
//! - `LinePattern::Solid` - Continuous line
//! - `LinePattern::Dashed` - Dashed line
//! - `LinePattern::Dotted` - Dotted line
//! - `LinePattern::DashDot` - Dashes and dots in turn
//! - `LinePattern::Custom` - Not implemented, drawn solid
//!
//! See [`LinePattern`] for the dash lengths.
//!
//! ### Line Caps and Joins
//! Line ending and connection styles. They are stored in [`LineStyle`], but no
//! chart or renderer of this crate reads them:
//! - `LineCap::Butt` - Square end, flush with line
//! - `LineCap::Round` - Rounded end
//! - `LineCap::Square` - Square end, extended beyond line
//! - `LineJoin::Miter` - Sharp corner
//! - `LineJoin::Round` - Rounded corner
//! - `LineJoin::Bevel` - Beveled corner
//!
//! ## Fill Styles
//!
//! Area filling options for charts:
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::style::FillPattern;
//!
//! // Solid fill using convenience method
//! let solid_fill = FillStyle::solid(Rgb565::BLUE);
//!
//! // Different color fill
//! let red_fill = FillStyle::solid(Rgb565::RED);
//!
//! // Manual construction
//! let green_fill = FillStyle {
//!     pattern: FillPattern::Solid(Rgb565::GREEN),
//! };
//! ```
//!
//! ## Border Styles
//!
//! Customizable border styling. The corner radius has no effect: the charts of
//! this crate draw square corners.
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let line_style = LineStyle::solid(Rgb565::BLACK).width(2);
//! let border_style = BorderStyle::rounded(line_style, 5);
//! ```
//!
//! ## Chart Titles
//!
//! The chart config has no font, size or alignment setting for the title. `PieChart`
//! draws it centred at the top, in a fixed 6x10 pixel black font, so give
//! it a light background. This example needs the `pie` feature (on by default):
//! ```rust
//! # fn main() -> Result<(), embedded_charts::error::ChartError> {
//! # #[cfg(feature = "pie")]
//! # {
//! use embedded_charts::prelude::*;
//! use embedded_charts::{chart_config, data_points};
//! use embedded_graphics::{mock_display::MockDisplay, primitives::Rectangle};
//! # use embedded_graphics::primitives::PointsIter;
//!
//! let mut display = MockDisplay::<Rgb565>::new();
//! # display.set_allow_overdraw(true);
//! # display.set_allow_out_of_bounds_drawing(true);
//! let area = Rectangle::new(Point::zero(), Size::new(64, 64));
//! let chart = PieChart::new(area.center(), 15);
//! let config = chart_config! {
//!     title: "My Chart",
//!     background: Rgb565::CSS_WHITE,
//! };
//! chart.draw(&data_points![(0.0, 40.0), (1.0, 60.0)], &config, area, &mut display)?;
//! # // Black pixels are the title; other non-white ones are the slices.
//! # let has = |f: fn(Rgb565) -> bool| area.points().any(|p| display.get_pixel(p).is_some_and(f));
//! # assert!(has(|c| c == Rgb565::BLACK));
//! # assert!(has(|c| c != Rgb565::BLACK && c != Rgb565::CSS_WHITE));
//! # }
//! # Ok(())
//! # }
//! ```
//!
//! ## Color Palettes
//!
//! ### Built-in Palettes
//! - `professional_palette()` - Professional business colors
//! - `pastel_palette()` - Soft, muted colors
//! - `vibrant_palette()` - Bright, energetic colors
//! - `nature_palette()` - Earth and nature tones
//! - `ocean_palette()` - Blue and aqua tones
//! - `sunset_palette()` - Warm orange and red tones
//! - `cyberpunk_palette()` - Neon and electric colors
//! - `minimal_palette()` - Slate greys with indigo, emerald and red accents
//! - `retro_palette()` - Vintage-inspired colors
//!
//! ### Palette Usage
//! ```rust
//! use embedded_charts::prelude::*;
//!
//! // Example with a simple palette
//! let mut palette: ColorPalette<Rgb565, 8> = ColorPalette::new();
//! palette.add_color(Rgb565::BLUE)?;
//! palette.add_color(Rgb565::RED)?;
//! palette.add_color(Rgb565::GREEN)?;
//!
//! let primary_color = palette.get_color(0).unwrap_or(Rgb565::WHITE);
//! let secondary_color = palette.get_color(1).unwrap_or(Rgb565::WHITE);
//!
//! // Cycle through colors
//! for i in 0..3 {
//!     let color = palette.get_color(i % palette.len()).unwrap_or(Rgb565::WHITE);
//!     // Apply color to series...
//! }
//! # Ok::<(), embedded_charts::error::ChartError>(())
//! ```
//!
//! ## Performance Considerations
//!
//! - **Memory Efficient**: All styling uses minimal memory footprint
//! - **Compile-time Optimization**: Many style calculations are done at compile time
//! - **Feature Gating**: Advanced styling features can be disabled to save space
//! - **Display Optimization**: Styles are optimized for different display types
//!
//! ## Display-Specific Optimizations
//!
//! ### Displays with two colors
//! - [`TwoColorPreset`] gives settings with which chart data can be seen
//!
//! ### OLED Displays
//! - Use dark themes to save power
//! - Avoid large filled areas
//! - Use high contrast colors
//!
//! ### E-Paper Displays
//! - Use monochrome or limited color palettes
//! - Optimize for slow refresh rates
//! - Use high contrast patterns
//!
//! ### TFT Displays
//! - Take advantage of full color range
//! - Use vibrant themes for better visibility
//! - Optimize for fast refresh rates

pub mod colors;
pub mod fonts;
pub mod gradient;
pub mod line;
pub mod themes;
mod two_color;

pub use colors::*;
pub use fonts::*;
pub use gradient::*;
pub use line::*;
pub use themes::*;
pub use two_color::TwoColorPreset;
