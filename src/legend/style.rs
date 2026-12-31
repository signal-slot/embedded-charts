//! Legend styling configuration.

use embedded_graphics::prelude::*;

/// Complete legend styling configuration
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct LegendStyle<C: PixelColor> {
    /// Text styling
    pub text: TextStyle<C>,
    /// Symbol styling
    pub symbol: SymbolStyle<C>,
    /// Background styling
    pub background: BackgroundStyle<C>,
    /// Spacing configuration
    pub spacing: SpacingStyle,
}

/// Text styling for legend labels
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct TextStyle<C: PixelColor> {
    /// Text color
    pub color: C,
    /// Font size (in pixels)
    ///
    /// Has no effect: the renderers always draw the 6x10 pixel font.
    pub font_size: u32,
    /// Line height (in pixels)
    pub line_height: u32,
    /// Width of one character cell in the layout.
    ///
    /// The renderers draw a 6 px wide font: a smaller value counts as 6, a
    /// larger one leaves extra room after the label.
    ///
    /// In a vertical legend it changes only the calculated size, not the drawing.
    pub char_width: u32,
    /// Maximum text width (for layout calculations)
    ///
    /// Has no effect: labels are not cut, and no size or layout reads it.
    pub max_text_width: u32,
    /// Text alignment
    ///
    /// Has no effect: the renderers always draw labels left-aligned.
    pub alignment: TextAlignment,
}

/// Symbol styling for legend entries
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SymbolStyle<C: PixelColor> {
    /// Default symbol size
    ///
    /// Has no effect: no renderer reads it.
    pub size: u32,
    /// Symbol border width
    ///
    /// Has no effect: no renderer reads it.
    pub border_width: u32,
    /// Default symbol color (used as fallback)
    ///
    /// Has no effect: symbols take the color of their entry type.
    pub default_color: C,
    /// Symbol rendering quality
    ///
    /// Has no effect: no renderer reads it.
    pub quality: SymbolQuality,
}

/// Background styling for the legend
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct BackgroundStyle<C: PixelColor> {
    /// Background color (None for transparent)
    pub color: Option<C>,
    /// Border color (None for no border)
    pub border_color: Option<C>,
    /// Border width
    pub border_width: u32,
    /// Corner radius for rounded backgrounds.
    ///
    /// Stored but not applied: the renderers of this crate draw square corners.
    pub corner_radius: u32,
    /// Background opacity (0-255, 255 = opaque).
    ///
    /// Stored but not applied: the renderers of this crate draw the background
    /// and border opaque.
    pub opacity: u8,
}

/// Spacing configuration for legend layout
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SpacingStyle {
    /// Width of the area the symbol is drawn in; symbols shrink to fit it.
    ///
    /// Values below 4 count as 4. The renderers draw in at most 256 px of it.
    pub symbol_width: u32,
    /// Gap between the symbol area and the label; 0 counts as 1.
    ///
    /// The label starts `symbol_width + symbol_text_gap` from the left of its
    /// entry. The default pair (20, 8) is the exception: its label starts at
    /// 25 px, and the other 3 px are free space after it.
    pub symbol_text_gap: u32,
    /// Spacing between legend entries
    pub entry_spacing: u32,
    /// Padding around the entire legend
    ///
    /// Has no effect: no renderer or size calculation reads it.
    pub padding: Padding,
    /// Margins outside the legend
    ///
    /// Has no effect: no renderer or size calculation reads it.
    pub margins: Margins,
}

/// Text alignment options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlignment {
    /// Left-aligned text
    #[default]
    Left,
    /// Center-aligned text
    Center,
    /// Right-aligned text
    Right,
}

/// Symbol rendering quality options
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SymbolQuality {
    /// Fast rendering with basic shapes
    Fast,
    /// Standard quality with anti-aliasing where possible
    #[default]
    Standard,
    /// High quality with smooth curves (may be slower)
    High,
}

/// Padding configuration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Padding {
    /// Top padding
    pub top: u32,
    /// Right padding
    pub right: u32,
    /// Bottom padding
    pub bottom: u32,
    /// Left padding
    pub left: u32,
}

/// Margins configuration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Margins {
    /// Top margin
    pub top: u32,
    /// Right margin
    pub right: u32,
    /// Bottom margin
    pub bottom: u32,
    /// Left margin
    pub left: u32,
}

impl<C: PixelColor> LegendStyle<C> {
    /// Create a new legend style with default values
    pub fn new() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            text: TextStyle::new(),
            symbol: SymbolStyle::new(),
            background: BackgroundStyle::new(),
            spacing: SpacingStyle::new(),
        }
    }

    /// Create a minimal style for small displays
    pub fn minimal() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            text: TextStyle::minimal(),
            symbol: SymbolStyle::minimal(),
            background: BackgroundStyle::minimal(),
            spacing: SpacingStyle::minimal(),
        }
    }

    /// Create a professional style
    pub fn professional() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            text: TextStyle::professional(),
            symbol: SymbolStyle::professional(),
            background: BackgroundStyle::professional(),
            spacing: SpacingStyle::professional(),
        }
    }

    /// Create a compact style for space-constrained environments
    pub fn compact() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            text: TextStyle::compact(),
            symbol: SymbolStyle::compact(),
            background: BackgroundStyle::compact(),
            spacing: SpacingStyle::compact(),
        }
    }
}

impl<C: PixelColor> TextStyle<C> {
    /// Create a new text style with default values
    pub fn new() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            color: C::from(embedded_graphics::pixelcolor::Rgb565::BLACK),
            font_size: 12,
            line_height: 16,
            char_width: 6,
            max_text_width: 120,
            alignment: TextAlignment::Left,
        }
    }

    /// Create a minimal text style
    pub fn minimal() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            color: C::from(embedded_graphics::pixelcolor::Rgb565::BLACK),
            font_size: 8,
            line_height: 10,
            char_width: 4,
            max_text_width: 60,
            alignment: TextAlignment::Left,
        }
    }

    /// Create a professional text style
    pub fn professional() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            color: C::from(embedded_graphics::pixelcolor::Rgb565::new(8, 16, 8)), // Dark gray
            font_size: 14,
            line_height: 18,
            char_width: 7,
            max_text_width: 150,
            alignment: TextAlignment::Left,
        }
    }

    /// Create a compact text style
    pub fn compact() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            color: C::from(embedded_graphics::pixelcolor::Rgb565::BLACK),
            font_size: 10,
            line_height: 12,
            char_width: 5,
            max_text_width: 80,
            alignment: TextAlignment::Left,
        }
    }
}

impl<C: PixelColor> SymbolStyle<C> {
    /// Create a new symbol style with default values
    pub fn new() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            size: 16,
            border_width: 1,
            default_color: C::from(embedded_graphics::pixelcolor::Rgb565::BLUE),
            quality: SymbolQuality::Standard,
        }
    }

    /// Create a minimal symbol style
    pub fn minimal() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            size: 8,
            border_width: 0,
            default_color: C::from(embedded_graphics::pixelcolor::Rgb565::BLUE),
            quality: SymbolQuality::Fast,
        }
    }

    /// Create a professional symbol style
    pub fn professional() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            size: 20,
            border_width: 2,
            default_color: C::from(embedded_graphics::pixelcolor::Rgb565::new(14, 28, 14)), // Neutral grey
            quality: SymbolQuality::High,
        }
    }

    /// Create a compact symbol style
    pub fn compact() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            size: 12,
            border_width: 1,
            default_color: C::from(embedded_graphics::pixelcolor::Rgb565::BLUE),
            quality: SymbolQuality::Standard,
        }
    }
}

impl<C: PixelColor> BackgroundStyle<C> {
    /// Create a new background style with default values
    ///
    /// `corner_radius` and `opacity` are stored but not applied by the renderers
    /// of this crate.
    pub fn new() -> Self {
        Self {
            color: None, // Transparent by default
            border_color: None,
            border_width: 0,
            corner_radius: 0,
            opacity: 255,
        }
    }

    /// Create a minimal background style
    ///
    /// `corner_radius` and `opacity` are stored but not applied by the renderers
    /// of this crate.
    pub fn minimal() -> Self {
        Self {
            color: None,
            border_color: None,
            border_width: 0,
            corner_radius: 0,
            opacity: 255,
        }
    }

    /// Create a professional background style
    ///
    /// `corner_radius` and `opacity` are stored but not applied by the renderers
    /// of this crate.
    pub fn professional() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            color: Some(C::from(embedded_graphics::pixelcolor::Rgb565::new(
                31, 63, 31,
            ))), // White
            border_color: Some(C::from(embedded_graphics::pixelcolor::Rgb565::new(
                16, 32, 16,
            ))), // Gray
            border_width: 1,
            corner_radius: 4,
            opacity: 240,
        }
    }

    /// Create a compact background style
    ///
    /// `corner_radius` and `opacity` are stored but not applied by the renderers
    /// of this crate.
    pub fn compact() -> Self {
        Self {
            color: None,
            border_color: None,
            border_width: 0,
            corner_radius: 0,
            opacity: 255,
        }
    }
}

impl SpacingStyle {
    /// Create a new spacing style with default values
    pub fn new() -> Self {
        Self {
            symbol_width: 20,
            symbol_text_gap: 8,
            entry_spacing: 4,
            padding: Padding::all(8),
            margins: Margins::all(4),
        }
    }

    /// Create a minimal spacing style
    pub fn minimal() -> Self {
        Self {
            symbol_width: 12,
            symbol_text_gap: 4,
            entry_spacing: 2,
            padding: Padding::all(2),
            margins: Margins::all(1),
        }
    }

    /// Create a professional spacing style
    pub fn professional() -> Self {
        Self {
            symbol_width: 24,
            symbol_text_gap: 12,
            entry_spacing: 8,
            padding: Padding::all(12),
            margins: Margins::all(8),
        }
    }

    /// Create a compact spacing style
    pub fn compact() -> Self {
        Self {
            symbol_width: 16,
            symbol_text_gap: 6,
            entry_spacing: 3,
            padding: Padding::all(4),
            margins: Margins::all(2),
        }
    }
}

impl Padding {
    /// Create uniform padding
    pub const fn all(value: u32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// Create symmetric padding
    pub const fn symmetric(horizontal: u32, vertical: u32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    /// Create custom padding
    pub const fn new(top: u32, right: u32, bottom: u32, left: u32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// Get total horizontal padding, saturating at `u32::MAX`
    pub const fn horizontal(&self) -> u32 {
        self.left.saturating_add(self.right)
    }

    /// Get total vertical padding, saturating at `u32::MAX`
    pub const fn vertical(&self) -> u32 {
        self.top.saturating_add(self.bottom)
    }
}

impl Margins {
    /// Create uniform margins
    pub const fn all(value: u32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// Create symmetric margins
    pub const fn symmetric(horizontal: u32, vertical: u32) -> Self {
        Self {
            top: vertical,
            right: horizontal,
            bottom: vertical,
            left: horizontal,
        }
    }

    /// Create custom margins
    pub const fn new(top: u32, right: u32, bottom: u32, left: u32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }

    /// Get total horizontal margins, saturating at `u32::MAX`
    pub const fn horizontal(&self) -> u32 {
        self.left.saturating_add(self.right)
    }

    /// Get total vertical margins, saturating at `u32::MAX`
    pub const fn vertical(&self) -> u32 {
        self.top.saturating_add(self.bottom)
    }
}

// Default implementations
impl<C: PixelColor> LegendStyle<C> {
    /// Set the text
    #[must_use]
    pub fn with_text(mut self, text: TextStyle<C>) -> Self {
        self.text = text;
        self
    }

    /// Set the symbol
    #[must_use]
    pub fn with_symbol(mut self, symbol: SymbolStyle<C>) -> Self {
        self.symbol = symbol;
        self
    }

    /// Set the background
    #[must_use]
    pub fn with_background(mut self, background: BackgroundStyle<C>) -> Self {
        self.background = background;
        self
    }

    /// Set the spacing
    #[must_use]
    pub fn with_spacing(mut self, spacing: SpacingStyle) -> Self {
        self.spacing = spacing;
        self
    }
}

impl<C: PixelColor> TextStyle<C> {
    /// Set the color
    #[must_use]
    pub fn with_color(mut self, color: C) -> Self {
        self.color = color;
        self
    }

    /// Set the font size
    ///
    /// Has no effect: the renderers always draw the 6x10 pixel font.
    #[must_use]
    pub fn with_font_size(mut self, font_size: u32) -> Self {
        self.font_size = font_size;
        self
    }

    /// Set the line height
    #[must_use]
    pub fn with_line_height(mut self, line_height: u32) -> Self {
        self.line_height = line_height;
        self
    }

    /// Set the char width
    ///
    /// In a vertical legend it changes only the calculated size, not the drawing.
    #[must_use]
    pub fn with_char_width(mut self, char_width: u32) -> Self {
        self.char_width = char_width;
        self
    }

    /// Set the max text width
    ///
    /// Has no effect: labels are not cut, and no size or layout reads it.
    #[must_use]
    pub fn with_max_text_width(mut self, max_text_width: u32) -> Self {
        self.max_text_width = max_text_width;
        self
    }

    /// Set the alignment
    ///
    /// Has no effect: the renderers always draw labels left-aligned.
    #[must_use]
    pub fn with_alignment(mut self, alignment: TextAlignment) -> Self {
        self.alignment = alignment;
        self
    }
}

impl<C: PixelColor> SymbolStyle<C> {
    /// Set the size
    ///
    /// Has no effect: no renderer reads it.
    #[must_use]
    pub fn with_size(mut self, size: u32) -> Self {
        self.size = size;
        self
    }

    /// Set the border width
    ///
    /// Has no effect: no renderer reads it.
    #[must_use]
    pub fn with_border_width(mut self, border_width: u32) -> Self {
        self.border_width = border_width;
        self
    }

    /// Set the default color
    ///
    /// Has no effect: symbols take the color of their entry type.
    #[must_use]
    pub fn with_default_color(mut self, default_color: C) -> Self {
        self.default_color = default_color;
        self
    }

    /// Set the quality
    ///
    /// Has no effect: no renderer reads it.
    #[must_use]
    pub fn with_quality(mut self, quality: SymbolQuality) -> Self {
        self.quality = quality;
        self
    }
}

impl<C: PixelColor> BackgroundStyle<C> {
    /// Set the color
    #[must_use]
    pub fn with_color(mut self, color: Option<C>) -> Self {
        self.color = color;
        self
    }

    /// Set the border color
    #[must_use]
    pub fn with_border_color(mut self, border_color: Option<C>) -> Self {
        self.border_color = border_color;
        self
    }

    /// Set the border width
    #[must_use]
    pub fn with_border_width(mut self, border_width: u32) -> Self {
        self.border_width = border_width;
        self
    }

    /// Set the corner radius
    ///
    /// The value is stored but not applied by the renderers of this crate.
    #[must_use]
    pub fn with_corner_radius(mut self, corner_radius: u32) -> Self {
        self.corner_radius = corner_radius;
        self
    }

    /// Set the opacity
    ///
    /// The value is stored but not applied by the renderers of this crate.
    #[must_use]
    pub fn with_opacity(mut self, opacity: u8) -> Self {
        self.opacity = opacity;
        self
    }
}

impl SpacingStyle {
    /// Set the symbol width
    #[must_use]
    pub fn with_symbol_width(mut self, symbol_width: u32) -> Self {
        self.symbol_width = symbol_width;
        self
    }

    /// Set the symbol text gap
    #[must_use]
    pub fn with_symbol_text_gap(mut self, symbol_text_gap: u32) -> Self {
        self.symbol_text_gap = symbol_text_gap;
        self
    }

    /// Set the entry spacing
    #[must_use]
    pub fn with_entry_spacing(mut self, entry_spacing: u32) -> Self {
        self.entry_spacing = entry_spacing;
        self
    }

    /// Set the padding
    ///
    /// Has no effect: no renderer or size calculation reads it.
    #[must_use]
    pub fn with_padding(mut self, padding: Padding) -> Self {
        self.padding = padding;
        self
    }

    /// Set the margins
    ///
    /// Has no effect: no renderer or size calculation reads it.
    #[must_use]
    pub fn with_margins(mut self, margins: Margins) -> Self {
        self.margins = margins;
        self
    }
}

impl<C: PixelColor> Default for LegendStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor> Default for TextStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor> Default for SymbolStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor> Default for BackgroundStyle<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for SpacingStyle {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for Padding {
    fn default() -> Self {
        Self::all(4)
    }
}

impl Default for Margins {
    fn default() -> Self {
        Self::all(2)
    }
}
