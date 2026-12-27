//! The 128x64 one-bit frame of the `tests/stack-usage*` images, and FNV-1a.

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

const W: usize = 128;
const H: usize = 64;

/// The whole frame.
pub const AREA: Rectangle = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));

/// One bit per pixel, row-major.
pub struct Frame([u8; W * H / 8]);

impl Frame {
    pub const fn new() -> Self {
        Self([0; W * H / 8])
    }

    pub fn clear(&mut self) {
        self.0.fill(0);
    }

    /// Changes one pixel, for the self-test.
    pub fn flip_first(&mut self) {
        self.0[0] ^= 1;
    }

    pub fn sum(&self) -> u32 {
        let mut sum = Sum::new();
        self.0.iter().for_each(|b| sum.byte(*b));
        sum.0
    }

    pub fn lit(&self) -> u32 {
        self.0.iter().map(|b| b.count_ones()).sum()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        AREA.size
    }
}

impl DrawTarget for Frame {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if AREA.contains(p) {
                let i = p.y as usize * W + p.x as usize;
                let mask = 1u8 << (i % 8);
                if c.is_on() {
                    self.0[i / 8] |= mask;
                } else {
                    self.0[i / 8] &= !mask;
                }
            }
        }
        Ok(())
    }
}

/// FNV-1a.
pub struct Sum(pub u32);

impl Sum {
    pub const fn new() -> Self {
        Self(0x811C_9DC5)
    }

    fn byte(&mut self, b: u8) {
        self.0 = (self.0 ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }

    pub fn u32(&mut self, v: u32) {
        v.to_le_bytes().iter().for_each(|b| self.byte(*b));
    }

    pub fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
}
