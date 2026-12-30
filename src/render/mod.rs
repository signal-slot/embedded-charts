//! Rendering module for embedded charts
//!
//! This module provides rendering functionality including:
//! - Base rendering operations
//! - Display-specific optimizations
//! - Performance optimizations for embedded systems

mod base;
pub(crate) mod glyph_fill;
pub mod optimized;
pub(crate) mod span_target;

#[cfg(feature = "anti-aliasing")]
pub mod aa;

// Re-export the text module from base
pub use base::text;

// Re-export base rendering functionality
pub use base::{ChartRenderer, ClippingRenderer, EnhancedChartRenderer, PrimitiveRenderer};

#[cfg(feature = "animations")]
pub use base::AnimationFrameRenderer;

// Re-export optimized rendering
pub use optimized::{DisplayType, EPaperRenderer, OLEDRenderer, OptimizedRenderer, TFTRenderer};
