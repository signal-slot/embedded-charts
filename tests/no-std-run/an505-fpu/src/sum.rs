//! Checksums and the frame buffer.

use core::convert::Infallible;
use embedded_charts::data::Point2D;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::RawData,
    Pixel,
};

/// FNV-1a (32 bits) over the results of a case, in the order they are added.
pub struct Sum {
    hash: u32,
    count: u32,
}

impl Sum {
    pub const fn new() -> Self {
        Self {
            hash: 0x811C_9DC5,
            count: 0,
        }
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.hash = (self.hash ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        self.count += 1;
    }

    /// By its bits, so 0.0 and -0.0 differ. Every NaN counts as `f32::NAN`:
    /// Rust does not specify the sign and payload of a computed one.
    pub fn f32(&mut self, v: f32) {
        let v = if v.is_nan() { f32::NAN } else { v };
        self.bytes(&v.to_bits().to_le_bytes());
    }

    pub fn f32s(&mut self, values: &[f32]) {
        for &v in values {
            self.f32(v);
        }
    }

    pub fn point(&mut self, p: Point2D) {
        self.f32s(&[p.x, p.y]);
    }

    /// Adds the points and returns how many there were.
    pub fn points(&mut self, points: impl Iterator<Item = Point2D>) -> usize {
        points.map(|p| self.point(p)).count()
    }

    pub fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }

    /// As 64 bits: the size of `usize` differs between host and image.
    pub fn usize(&mut self, v: usize) {
        self.bytes(&(v as u64).to_le_bytes());
    }

    /// The checksum.
    pub const fn value(&self) -> u32 {
        self.hash
    }

    /// How many values were added.
    pub const fn count(&self) -> u32 {
        self.count
    }
}

const WIDTH: usize = 128;
const HEIGHT: usize = 64;

/// 128x64 Rgb565 pixels, row by row. Pixels outside are dropped.
pub struct Frame([u16; WIDTH * HEIGHT]);

impl Frame {
    /// A black frame.
    pub const fn new() -> Self {
        Self([0; WIDTH * HEIGHT])
    }

    pub fn add_to(&self, sum: &mut Sum) {
        for p in &self.0 {
            sum.bytes(&p.to_le_bytes());
        }
    }

    /// Number of pixels that are not black.
    pub fn lit(&self) -> usize {
        self.0.iter().filter(|&&p| p != 0).count()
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

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, color) in pixels {
            let (Ok(x), Ok(y)) = (usize::try_from(p.x), usize::try_from(p.y)) else {
                continue;
            };
            if x < WIDTH && y < HEIGHT {
                self.0[y * WIDTH + x] = RawU16::from(color).into_inner();
            }
        }
        Ok(())
    }
}
