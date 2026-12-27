//! A frame buffer of 80x54 pixels in RGB565.

use core::convert::Infallible;

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::RawData,
    Pixel,
};

const WIDTH: i32 = 80;
const HEIGHT: i32 = 54;

pub struct Frame([u16; (WIDTH * HEIGHT) as usize]);

impl Frame {
    /// A black frame.
    pub const fn new() -> Self {
        Self([0; (WIDTH * HEIGHT) as usize])
    }

    pub fn clear(&mut self) {
        self.0.fill(0);
    }

    /// The pixel in column `x` and row `y`, which must be in the frame.
    pub fn at(&self, x: i32, y: i32) -> Rgb565 {
        RawU16::new(self.0[(y * WIDTH + x) as usize]).into()
    }

    pub fn count(&self, color: Rgb565) -> usize {
        let raw = RawU16::from(color).into_inner();
        self.0.iter().filter(|p| **p == raw).count()
    }

    /// FNV-1a over the pixels.
    pub fn checksum(&self) -> u32 {
        self.0.iter().fold(0x811c_9dc5, |h, p| {
            (h ^ u32::from(*p)).wrapping_mul(0x0100_0193)
        })
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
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
        for Pixel(p, color) in pixels {
            if (0..WIDTH).contains(&p.x) && (0..HEIGHT).contains(&p.y) {
                self.0[(p.y * WIDTH + p.x) as usize] = RawU16::from(color).into_inner();
            }
        }
        Ok(())
    }
}
