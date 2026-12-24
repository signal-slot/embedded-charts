//! The frame buffer that every case draws into.

use core::convert::Infallible;
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
};

/// Frame width in pixels.
pub const WIDTH: u32 = 128;
/// Frame height in pixels.
pub const HEIGHT: u32 = 64;

/// 128x64 Rgb565 pixels, row by row. Pixels outside are dropped one by one:
/// `fill_solid` is the default of the trait and does not clip, as in a simple
/// display driver.
pub struct Frame([u16; (WIDTH * HEIGHT) as usize]);

impl Frame {
    /// A black frame.
    #[must_use]
    pub const fn new() -> Self {
        Self([0; (WIDTH * HEIGHT) as usize])
    }

    /// Makes every pixel black.
    pub fn reset(&mut self) {
        self.0.fill(0);
    }

    /// FNV-1a (32 bits) over the raw pixel values, a whole pixel per step.
    #[must_use]
    pub fn sum(&self) -> u32 {
        self.0.iter().fold(0x811C_9DC5, |h, &p| {
            (h ^ u32::from(p)).wrapping_mul(0x0100_0193)
        })
    }

    /// Number of pixels that are not black.
    #[must_use]
    pub fn lit(&self) -> u32 {
        self.0.iter().map(|&p| u32::from(p != 0)).sum()
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            let (Ok(x), Ok(y)) = (u32::try_from(p.x), u32::try_from(p.y)) else {
                continue;
            };
            if x < WIDTH && y < HEIGHT {
                self.0[(y * WIDTH + x) as usize] = RawU16::from(color).into_inner();
            }
        }
        Ok(())
    }
}
