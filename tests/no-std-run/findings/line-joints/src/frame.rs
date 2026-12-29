//! A frame buffer of 121x121 pixels in RGB565.

use core::convert::Infallible;

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::RawData,
    Pixel,
};

/// Width and height.
pub const SIDE: i32 = 121;

pub struct Frame([u16; (SIDE * SIDE) as usize]);

impl Frame {
    /// A black frame.
    pub const fn new() -> Self {
        Self([0; (SIDE * SIDE) as usize])
    }

    pub fn clear(&mut self) {
        self.0.fill(0);
    }

    /// The pixel in column `x` and row `y`, which must be in the frame.
    pub fn at(&self, x: i32, y: i32) -> Rgb565 {
        RawU16::new(self.0[(y * SIDE + x) as usize]).into()
    }

    /// Pixels that are not black.
    pub fn lit(&self) -> usize {
        self.0.iter().filter(|p| **p != 0).count()
    }

    /// FNV-1a over the bytes of the pixels.
    pub fn checksum(&self) -> u32 {
        let bytes = self.0.iter().flat_map(|p| p.to_le_bytes());
        bytes.fold(0x811c_9dc5, |h, byte| {
            (h ^ u32::from(byte)).wrapping_mul(0x0100_0193)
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
        Size::new(SIDE as u32, SIDE as u32)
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
            if (0..SIDE).contains(&p.x) && (0..SIDE).contains(&p.y) {
                self.0[(p.y * SIDE + p.x) as usize] = RawU16::from(color).into_inner();
            }
        }
        Ok(())
    }
}
