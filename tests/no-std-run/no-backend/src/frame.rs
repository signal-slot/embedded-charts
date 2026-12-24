//! A 160x120 RGB565 frame in memory.

use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{
        raw::{RawData, RawU16},
        Rgb565,
    },
    Pixel,
};

const WIDTH: usize = 160;
const HEIGHT: usize = 120;

/// The frame. Pixels outside it are dropped.
pub struct Frame {
    pixels: [u16; WIDTH * HEIGHT],
}

impl Frame {
    /// A black frame.
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self {
            pixels: [0; WIDTH * HEIGHT],
        }
    }

    /// Makes every pixel black.
    pub fn clear(&mut self) {
        self.pixels.fill(0);
    }

    /// FNV-1a over the pixels, row by row, low byte first.
    pub fn sum(&self) -> u32 {
        let mut sum = 0x811c_9dc5_u32;
        for byte in self.pixels.iter().flat_map(|p| p.to_le_bytes()) {
            sum = (sum ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
        sum
    }

    /// The number of pixels that are not black.
    pub fn lit(&self) -> usize {
        self.pixels.iter().filter(|&&p| p != 0).count()
    }

    /// Changes the lowest bit of the first pixel (for selftest.sh).
    pub fn corrupt(&mut self) {
        self.pixels[0] ^= 1;
    }

    fn set(&mut self, point: Point, color: Rgb565) {
        let (Ok(x), Ok(y)) = (usize::try_from(point.x), usize::try_from(point.y)) else {
            return;
        };
        if x < WIDTH && y < HEIGHT {
            self.pixels[y * WIDTH + x] = RawU16::from(color).into_inner();
        }
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(point, color) in pixels {
            self.set(point, color);
        }
        Ok(())
    }
}
