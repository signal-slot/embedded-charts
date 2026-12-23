//! Color utilities and palettes for charts.

use embedded_graphics::prelude::*;
use heapless::Vec;

/// Color palette for charts
#[derive(Debug, Clone)]
pub struct ColorPalette<C: PixelColor, const N: usize> {
    colors: Vec<C, N>,
    current_index: usize,
}

impl<C: PixelColor, const N: usize> ColorPalette<C, N> {
    /// Create a new empty color palette
    pub fn new() -> Self {
        Self {
            colors: Vec::new(),
            current_index: 0,
        }
    }

    /// Create a palette from a slice of colors
    pub fn from_colors(colors: &[C]) -> Result<Self, crate::error::DataError> {
        let mut palette = Self::new();
        for &color in colors {
            palette.add_color(color)?;
        }
        Ok(palette)
    }

    /// Add a color to the palette
    pub fn add_color(&mut self, color: C) -> Result<(), crate::error::DataError> {
        self.colors
            .push(color)
            .map_err(|_| crate::error::DataError::BufferFull)
    }

    /// Get the next color in the palette (cycles through)
    pub fn next_color(&mut self) -> Option<C> {
        if self.colors.is_empty() {
            return None;
        }

        let color = self.colors[self.current_index];
        self.current_index = (self.current_index + 1) % self.colors.len();
        Some(color)
    }

    /// Get a color by index
    pub fn get_color(&self, index: usize) -> Option<C> {
        self.colors.get(index).copied()
    }

    /// Get the number of colors in the palette
    pub fn len(&self) -> usize {
        self.colors.len()
    }

    /// Check if the palette is empty
    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }

    /// Reset the color index to the beginning
    pub fn reset(&mut self) {
        self.current_index = 0;
    }

    /// Get all colors as a slice
    pub fn as_slice(&self) -> &[C] {
        &self.colors
    }
}

impl<C: PixelColor, const N: usize> Default for ColorPalette<C, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// Predefined color palettes for RGB565
#[cfg(feature = "color-support")]
pub mod rgb565_palettes {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    /// Default color palette with modern, vibrant colors
    pub fn default_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::new(59 >> 3, 130 >> 2, 246 >> 3),  // Modern blue
            Rgb565::new(239 >> 3, 68 >> 2, 68 >> 3),   // Modern red
            Rgb565::new(34 >> 3, 197 >> 2, 94 >> 3),   // Emerald green
            Rgb565::new(245 >> 3, 158 >> 2, 11 >> 3),  // Amber
            Rgb565::new(147 >> 3, 51 >> 2, 234 >> 3),  // Purple
            Rgb565::new(6 >> 3, 182 >> 2, 212 >> 3),   // Cyan
            Rgb565::new(251 >> 3, 113 >> 2, 133 >> 3), // Rose
            Rgb565::new(168 >> 3, 85 >> 2, 247 >> 3),  // Violet
        ])
        .unwrap()
    }

    /// Professional color palette with sophisticated colors
    pub fn professional_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::new(30 >> 3, 58 >> 2, 138 >> 3),  // Navy blue
            Rgb565::new(185 >> 3, 28 >> 2, 28 >> 3),  // Dark red
            Rgb565::new(21 >> 3, 128 >> 2, 61 >> 3),  // Forest green
            Rgb565::new(217 >> 3, 119 >> 2, 6 >> 3),  // Orange
            Rgb565::new(88 >> 3, 28 >> 2, 135 >> 3),  // Indigo
            Rgb565::new(14 >> 3, 116 >> 2, 144 >> 3), // Teal
            Rgb565::new(120 >> 3, 53 >> 2, 15 >> 3),  // Brown
            Rgb565::new(75 >> 3, 85 >> 2, 99 >> 3),   // Slate gray
        ])
        .unwrap()
    }

    /// Pastel color palette for gentle, soothing appearance
    pub fn pastel_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::new(147 >> 3, 197 >> 2, 253 >> 3), // Sky blue
            Rgb565::new(252 >> 3, 165 >> 2, 165 >> 3), // Light pink
            Rgb565::new(167 >> 3, 243 >> 2, 208 >> 3), // Mint green
            Rgb565::new(254 >> 3, 215 >> 2, 170 >> 3), // Peach
            Rgb565::new(196 >> 3, 181 >> 2, 253 >> 3), // Lavender
            Rgb565::new(165 >> 3, 243 >> 2, 252 >> 3), // Light cyan
            Rgb565::new(254 >> 3, 202 >> 2, 202 >> 3), // Light coral
            Rgb565::new(253 >> 3, 230 >> 2, 138 >> 3), // Light yellow
        ])
        .unwrap()
    }

    /// Vibrant color palette for energetic designs
    pub fn vibrant_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::new(236 >> 3, 72 >> 2, 153 >> 3),  // Hot pink
            Rgb565::new(14 >> 3, 165 >> 2, 233 >> 3),  // Sky blue
            Rgb565::new(16 >> 3, 185 >> 2, 129 >> 3),  // Teal green
            Rgb565::new(245 >> 3, 101 >> 2, 101 >> 3), // Coral
            Rgb565::new(168 >> 3, 85 >> 2, 247 >> 3),  // Electric purple
            Rgb565::new(251 >> 3, 191 >> 2, 36 >> 3),  // Bright yellow
            Rgb565::new(220 >> 3, 38 >> 2, 127 >> 3),  // Deep pink
            Rgb565::new(6 >> 3, 182 >> 2, 212 >> 3),   // Bright cyan
        ])
        .unwrap()
    }

    /// Nature-inspired color palette with earth tones
    pub fn nature_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::new(34 >> 3, 139 >> 2, 34 >> 3),  // Forest green
            Rgb565::new(139 >> 3, 69 >> 2, 19 >> 3),  // Saddle brown
            Rgb565::new(107 >> 3, 142 >> 2, 35 >> 3), // Olive green
            Rgb565::new(218 >> 3, 165 >> 2, 32 >> 3), // Goldenrod
            Rgb565::new(72 >> 3, 187 >> 2, 120 >> 3), // Medium sea green
            Rgb565::new(160 >> 3, 82 >> 2, 45 >> 3),  // Sienna
            Rgb565::new(85 >> 3, 107 >> 2, 47 >> 3),  // Dark olive green
            Rgb565::new(205 >> 3, 133 >> 2, 63 >> 3), // Peru
        ])
        .unwrap()
    }

    /// Ocean-inspired color palette with blue tones
    pub fn ocean_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::new(30 >> 3, 144 >> 2, 255 >> 3),  // Dodger blue
            Rgb565::new(0 >> 3, 191 >> 2, 255 >> 3),   // Deep sky blue
            Rgb565::new(72 >> 3, 209 >> 2, 204 >> 3),  // Medium turquoise
            Rgb565::new(32 >> 3, 178 >> 2, 170 >> 3),  // Light sea green
            Rgb565::new(95 >> 3, 158 >> 2, 160 >> 3),  // Cadet blue
            Rgb565::new(70 >> 3, 130 >> 2, 180 >> 3),  // Steel blue
            Rgb565::new(123 >> 3, 104 >> 2, 238 >> 3), // Medium slate blue
            Rgb565::new(25 >> 3, 25 >> 2, 112 >> 3),   // Midnight blue
        ])
        .unwrap()
    }

    /// Sunset-inspired color palette with warm tones
    pub fn sunset_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::new(255 >> 3, 99 >> 2, 71 >> 3),  // Tomato
            Rgb565::new(255 >> 3, 165 >> 2, 0 >> 3),  // Orange
            Rgb565::new(255 >> 3, 215 >> 2, 0 >> 3),  // Gold
            Rgb565::new(255 >> 3, 20 >> 2, 147 >> 3), // Deep pink
            Rgb565::new(255 >> 3, 140 >> 2, 0 >> 3),  // Dark orange
            Rgb565::new(220 >> 3, 20 >> 2, 60 >> 3),  // Crimson
            Rgb565::new(255 >> 3, 69 >> 2, 0 >> 3),   // Red orange
            Rgb565::new(178 >> 3, 34 >> 2, 34 >> 3),  // Fire brick
        ])
        .unwrap()
    }

    /// Cyberpunk-inspired color palette with neon colors
    pub fn cyberpunk_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::new(0 >> 3, 255 >> 2, 255 >> 3),  // Cyan
            Rgb565::new(255 >> 3, 0 >> 2, 255 >> 3),  // Magenta
            Rgb565::new(0 >> 3, 255 >> 2, 127 >> 3),  // Spring green
            Rgb565::new(255 >> 3, 255 >> 2, 0 >> 3),  // Yellow
            Rgb565::new(50 >> 3, 205 >> 2, 50 >> 3),  // Lime green
            Rgb565::new(255 >> 3, 165 >> 2, 0 >> 3),  // Orange
            Rgb565::new(255 >> 3, 69 >> 2, 0 >> 3),   // Red orange
            Rgb565::new(138 >> 3, 43 >> 2, 226 >> 3), // Blue violet
        ])
        .unwrap()
    }

    /// High contrast palette for accessibility
    pub fn high_contrast_palette() -> ColorPalette<Rgb565, 6> {
        ColorPalette::from_colors(&[
            Rgb565::BLACK,
            Rgb565::WHITE,
            Rgb565::new(255 >> 3, 0 >> 2, 0 >> 3),   // Pure red
            Rgb565::new(0 >> 3, 0 >> 2, 255 >> 3),   // Pure blue
            Rgb565::new(0 >> 3, 255 >> 2, 0 >> 3),   // Pure green
            Rgb565::new(255 >> 3, 255 >> 2, 0 >> 3), // Pure yellow
        ])
        .unwrap()
    }

    /// Monochrome palette using different shades of gray
    pub fn monochrome_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::BLACK,
            Rgb565::new(32 >> 3, 32 >> 2, 32 >> 3), // Very dark gray
            Rgb565::new(64 >> 3, 64 >> 2, 64 >> 3), // Dark gray
            Rgb565::new(96 >> 3, 96 >> 2, 96 >> 3), // Medium dark gray
            Rgb565::new(128 >> 3, 128 >> 2, 128 >> 3), // Gray
            Rgb565::new(160 >> 3, 160 >> 2, 160 >> 3), // Medium light gray
            Rgb565::new(192 >> 3, 192 >> 2, 192 >> 3), // Light gray
            Rgb565::WHITE,
        ])
        .unwrap()
    }

    /// Minimal palette with subtle, sophisticated colors
    pub fn minimal_palette() -> ColorPalette<Rgb565, 6> {
        ColorPalette::from_colors(&[
            Rgb565::new(55 >> 3, 65 >> 2, 81 >> 3),    // Slate gray
            Rgb565::new(107 >> 3, 114 >> 2, 128 >> 3), // Slate gray
            Rgb565::new(148 >> 3, 163 >> 2, 184 >> 3), // Light slate gray
            Rgb565::new(99 >> 3, 102 >> 2, 241 >> 3),  // Indigo
            Rgb565::new(16 >> 3, 185 >> 2, 129 >> 3),  // Emerald
            Rgb565::new(239 >> 3, 68 >> 2, 68 >> 3),   // Red
        ])
        .unwrap()
    }

    /// Retro palette with vintage-inspired colors
    pub fn retro_palette() -> ColorPalette<Rgb565, 8> {
        ColorPalette::from_colors(&[
            Rgb565::new(205 >> 3, 92 >> 2, 92 >> 3),   // Indian red
            Rgb565::new(218 >> 3, 165 >> 2, 32 >> 3),  // Goldenrod
            Rgb565::new(107 >> 3, 142 >> 2, 35 >> 3),  // Olive drab
            Rgb565::new(160 >> 3, 82 >> 2, 45 >> 3),   // Sienna
            Rgb565::new(188 >> 3, 143 >> 2, 143 >> 3), // Rosy brown
            Rgb565::new(222 >> 3, 184 >> 2, 135 >> 3), // Burlywood
            Rgb565::new(139 >> 3, 69 >> 2, 19 >> 3),   // Saddle brown
            Rgb565::new(205 >> 3, 133 >> 2, 63 >> 3),  // Peru
        ])
        .unwrap()
    }
}

/// Color interpolation utilities
pub trait ColorInterpolation<C: PixelColor> {
    /// Interpolate between two colors
    ///
    /// # Arguments
    /// * `from` - Starting color
    /// * `to` - Ending color
    /// * `t` - Interpolation factor (0.0 = from, 1.0 = to)
    ///
    /// `t` is clamped to `0.0..=1.0`, so infinities give one of the two colors.
    /// A NaN `t` gives `from`.
    fn interpolate(from: C, to: C, t: f32) -> C;

    /// Create a gradient between multiple colors
    ///
    /// Returns `min(steps, 256)` entries, sampled evenly over the whole colour
    /// range. With two or more entries the first is the first colour and the
    /// last is the last colour; a single entry is the first colour. No entries
    /// are returned if `colors` is empty or `steps` is 0.
    ///
    /// # Arguments
    /// * `colors` - Array of colors to interpolate between
    /// * `steps` - Number of steps in the gradient, limited to 256
    fn gradient(colors: &[C], steps: usize) -> Vec<C, 256>;
}

/// RGB565 color interpolation implementation
#[cfg(feature = "color-support")]
impl ColorInterpolation<embedded_graphics::pixelcolor::Rgb565>
    for embedded_graphics::pixelcolor::Rgb565
{
    fn interpolate(from: Self, to: Self, t: f32) -> Self {
        // `clamp` keeps NaN, and the casts below would turn it into black.
        if t.is_nan() {
            return from;
        }
        let t = t.clamp(0.0, 1.0);

        // Extract RGB components
        let from_r = (from.into_storage() >> 11) & 0x1F;
        let from_g = (from.into_storage() >> 5) & 0x3F;
        let from_b = from.into_storage() & 0x1F;

        let to_r = (to.into_storage() >> 11) & 0x1F;
        let to_g = (to.into_storage() >> 5) & 0x3F;
        let to_b = to.into_storage() & 0x1F;

        // Interpolate each component
        let r = (from_r as f32 + (to_r as f32 - from_r as f32) * t) as u16;
        let g = (from_g as f32 + (to_g as f32 - from_g as f32) * t) as u16;
        let b = (from_b as f32 + (to_b as f32 - from_b as f32) * t) as u16;

        // Combine back into RGB565
        Self::new((r & 0x1F) as u8, (g & 0x3F) as u8, (b & 0x1F) as u8)
    }

    fn gradient(colors: &[Self], steps: usize) -> Vec<Self, 256> {
        let mut result = Vec::new();

        if colors.is_empty() || steps == 0 {
            return result;
        }

        let len = steps.min(256);

        if colors.len() == 1 || len == 1 {
            for _ in 0..len {
                let _ = result.push(colors[0]);
            }
            return result;
        }

        // Entry `i` sits at `i * segments / last` on the colour list. `u64`
        // keeps the product from overflowing on 32-bit targets.
        let segments = (colors.len() - 1) as u64;
        let last = (len - 1) as u64;

        for i in 0..=last {
            let position = i * segments;
            // The final entry is the end of the last segment (`t` = 1).
            let segment = (position / last).min(segments - 1);
            let t = (position - segment * last) as f32 / last as f32;

            let segment = segment as usize;
            let color = Self::interpolate(colors[segment], colors[segment + 1], t);
            let _ = result.push(color);
        }

        result
    }
}

/// Color utility functions
pub struct ColorUtils;

impl ColorUtils {
    /// Convert a hex color string to RGB565 (basic implementation)
    ///
    /// The string must be `#` followed by exactly six ASCII hex digits, upper
    /// or lower case. Anything else returns `None`.
    #[cfg(feature = "color-support")]
    pub fn from_hex(hex: &str) -> Option<embedded_graphics::pixelcolor::Rgb565> {
        let digits = hex.strip_prefix('#')?.as_bytes();
        // All-ASCII input keeps the slices below on character boundaries, and
        // rules out the sign that `from_str_radix` would accept.
        if digits.len() != 6 || !digits.iter().all(u8::is_ascii_hexdigit) {
            return None;
        }

        let r = u8::from_str_radix(&hex[1..3], 16).ok()?;
        let g = u8::from_str_radix(&hex[3..5], 16).ok()?;
        let b = u8::from_str_radix(&hex[5..7], 16).ok()?;

        Some(embedded_graphics::pixelcolor::Rgb565::new(
            r >> 3,
            g >> 2,
            b >> 3,
        ))
    }

    /// Get a contrasting color (black or white) for the given color
    ///
    /// Returns [`Rgb565::BLACK`] or [`Rgb565::WHITE`], whichever has the higher
    /// WCAG contrast ratio against `color`. That is black when the relative
    /// luminance `L` of `color` satisfies `(L + 0.05)^2 > 1.05 * 0.05` (`L`
    /// above about 0.179), and white otherwise. `L` is computed from linear
    /// channel values, with 31 (red, blue) and 63 (green) as full brightness.
    ///
    /// No `Rgb565` colour has the same ratio against black and white, so there
    /// is no tie to break.
    ///
    /// Only integer arithmetic is used: the result does not depend on the math
    /// backend.
    ///
    /// [`Rgb565::BLACK`]: embedded_graphics::pixelcolor::RgbColor::BLACK
    /// [`Rgb565::WHITE`]: embedded_graphics::pixelcolor::RgbColor::WHITE
    #[cfg(feature = "color-support")]
    pub fn contrasting_color(
        color: embedded_graphics::pixelcolor::Rgb565,
    ) -> embedded_graphics::pixelcolor::Rgb565 {
        // Relative luminance in units of 1 / (65535 * 10000). The largest sum
        // is 655_350_000, so it fits in `u32`.
        let luminance = 2126 * u32::from(LINEAR_5[usize::from(color.r())])
            + 7152 * u32::from(LINEAR_6[usize::from(color.g())])
            + 722 * u32::from(LINEAR_5[usize::from(color.b())]);

        if luminance > BLACK_ABOVE {
            embedded_graphics::pixelcolor::Rgb565::BLACK
        } else {
            embedded_graphics::pixelcolor::Rgb565::WHITE
        }
    }
}

/// Linear-light value (65535 = full) of each 5-bit sRGB channel level.
#[cfg(feature = "color-support")]
const LINEAR_5: [u16; 32] = [
    0, 164, 352, 625, 992, 1461, 2040, 2734, 3550, 4492, 5565, 6775, 8127, 9623, 11269, 13069,
    15026, 17143, 19426, 21877, 24499, 27295, 30270, 33426, 36766, 40292, 44009, 47918, 52022,
    56325, 60828, 65535,
];

/// Linear-light value (65535 = full) of each 6-bit sRGB channel level.
#[cfg(feature = "color-support")]
const LINEAR_6: [u16; 64] = [
    0, 81, 161, 244, 345, 466, 609, 776, 965, 1180, 1420, 1687, 1980, 2301, 2651, 3030, 3439, 3879,
    4349, 4851, 5386, 5953, 6554, 7189, 7858, 8562, 9302, 10078, 10890, 11739, 12626, 13551, 14513,
    15515, 16556, 17636, 18757, 19918, 21120, 22363, 23648, 24974, 26344, 27756, 29211, 30710,
    32253, 33840, 35471, 37148, 38870, 40638, 42452, 44312, 46219, 48173, 50174, 52223, 54320,
    56465, 58659, 60901, 63193, 65535,
];

/// Luminance above which black contrasts more than white.
///
/// The exact limit, `sqrt(1.05 * 0.05) - 0.05`, is 117_392_049 in these units.
/// The table entries are rounded, so the value used here lies between the
/// largest sum of any `Rgb565` colour below the exact limit (117_387_366) and
/// the smallest sum of any colour above it (117_388_432).
#[cfg(feature = "color-support")]
const BLACK_ABOVE: u32 = 117_388_000;

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "color-support")]
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    fn test_color_palette_creation() {
        use embedded_graphics::pixelcolor::BinaryColor;
        let mut palette: ColorPalette<BinaryColor, 5> = ColorPalette::new();
        assert!(palette.is_empty());

        palette.add_color(BinaryColor::On).unwrap();
        palette.add_color(BinaryColor::Off).unwrap();

        assert_eq!(palette.len(), 2);
        assert!(!palette.is_empty());
    }

    #[test]
    fn test_color_palette_cycling() {
        use embedded_graphics::pixelcolor::BinaryColor;
        let mut palette: ColorPalette<BinaryColor, 3> = ColorPalette::new();
        palette.add_color(BinaryColor::On).unwrap();
        palette.add_color(BinaryColor::Off).unwrap();
        palette.add_color(BinaryColor::On).unwrap();

        assert_eq!(palette.next_color(), Some(BinaryColor::On));
        assert_eq!(palette.next_color(), Some(BinaryColor::Off));
        assert_eq!(palette.next_color(), Some(BinaryColor::On));
        assert_eq!(palette.next_color(), Some(BinaryColor::On)); // Should cycle back
    }

    #[cfg(feature = "color-support")]
    #[test]
    fn test_rgb565_interpolation() {
        let from = Rgb565::BLACK;
        let to = Rgb565::WHITE;

        let mid = Rgb565::interpolate(from, to, 0.5);
        // The exact value depends on the RGB565 representation
        assert_ne!(mid, from);
        assert_ne!(mid, to);

        let same_as_from = Rgb565::interpolate(from, to, 0.0);
        assert_eq!(same_as_from, from);

        let same_as_to = Rgb565::interpolate(from, to, 1.0);
        assert_eq!(same_as_to, to);
    }

    #[cfg(feature = "color-support")]
    #[test]
    fn test_default_palette() {
        let palette = rgb565_palettes::default_palette();
        assert_eq!(palette.len(), 8);
        // Test that it contains the expected modern blue and red colors
        assert_eq!(
            palette.get_color(0),
            Some(Rgb565::new(59 >> 3, 130 >> 2, 246 >> 3))
        ); // Modern blue
        assert_eq!(
            palette.get_color(1),
            Some(Rgb565::new(239 >> 3, 68 >> 2, 68 >> 3))
        ); // Modern red
    }

    #[cfg(feature = "color-support")]
    #[test]
    fn test_contrasting_color() {
        let black_contrast = ColorUtils::contrasting_color(Rgb565::BLACK);
        assert_eq!(black_contrast, Rgb565::WHITE);

        let white_contrast = ColorUtils::contrasting_color(Rgb565::WHITE);
        assert_eq!(white_contrast, Rgb565::BLACK);
    }
}
