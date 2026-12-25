//! The frame buffer that chart scenarios draw into.

use crate::hash::Fnv1a;
use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{
        raw::{RawData, RawU16},
        Rgb565,
    },
    Pixel,
};

/// Frame buffer width in pixels.
pub const FB_WIDTH: usize = 128;
/// Frame buffer height in pixels.
pub const FB_HEIGHT: usize = 64;

/// 128x64 Rgb565 pixels, row by row (16 KiB). Pixels outside are dropped.
pub struct FrameBuffer {
    pixels: [u16; FB_WIDTH * FB_HEIGHT],
}

impl FrameBuffer {
    /// A black frame (usable in a `static`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pixels: [0; FB_WIDTH * FB_HEIGHT],
        }
    }

    /// Makes every pixel black.
    pub fn reset(&mut self) {
        self.pixels.fill(0);
    }

    /// The raw Rgb565 values, row by row.
    #[must_use]
    pub fn pixels(&self) -> &[u16] {
        &self.pixels
    }

    /// FNV-1a over the raw pixel values, row by row, low byte first.
    #[must_use]
    pub fn sum(&self) -> u32 {
        let mut h = Fnv1a::new();
        for p in &self.pixels {
            h.bytes(&p.to_le_bytes());
        }
        h.value()
    }

    /// Number of pixels that are not black.
    #[must_use]
    pub fn lit(&self) -> u32 {
        self.pixels.iter().map(|&p| u32::from(p != 0)).sum()
    }
}

impl Default for FrameBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(FB_WIDTH as u32, FB_HEIGHT as u32)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            let (Ok(x), Ok(y)) = (usize::try_from(p.x), usize::try_from(p.y)) else {
                continue;
            };
            if x < FB_WIDTH && y < FB_HEIGHT {
                self.pixels[y * FB_WIDTH + x] = RawU16::from(color).into_inner();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{geometry::Point, pixelcolor::RgbColor};

    #[test]
    fn pixels_are_stored_row_by_row_and_clipped() {
        let mut fb = FrameBuffer::new();
        let empty = fb.sum();
        fb.draw_iter([
            Pixel(Point::new(1, 0), Rgb565::RED),
            Pixel(Point::new(127, 63), Rgb565::WHITE),
            Pixel(Point::new(-1, 0), Rgb565::WHITE),
            Pixel(Point::new(128, 0), Rgb565::WHITE),
            Pixel(Point::new(0, 64), Rgb565::WHITE),
            Pixel(Point::new(0, -1), Rgb565::WHITE),
        ])
        .unwrap();
        assert_eq!(fb.pixels()[1], 0xF800);
        assert_eq!(fb.pixels()[FB_WIDTH * FB_HEIGHT - 1], 0xFFFF);
        assert_eq!(fb.lit(), 2);
        assert_ne!(fb.sum(), empty);
        fb.reset();
        assert_eq!((fb.lit(), fb.sum()), (0, empty));
    }

    #[test]
    fn sum_sees_colour_and_position() {
        let sum = |x, color| {
            let mut fb = FrameBuffer::new();
            fb.draw_iter([Pixel(Point::new(x, 0), color)]).unwrap();
            fb.sum()
        };
        assert_ne!(sum(0, Rgb565::RED), sum(0, Rgb565::BLUE));
        assert_ne!(sum(0, Rgb565::RED), sum(1, Rgb565::RED));
    }
}
