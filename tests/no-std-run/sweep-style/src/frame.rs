//! The frame that the cases draw into, and their checksum.

use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{
        raw::{RawData, RawU16},
        Rgb565,
    },
    primitives::Rectangle,
    Pixel,
};

/// Frame width in pixels.
pub const WIDTH: usize = 128;
/// Frame height in pixels.
pub const HEIGHT: usize = 64;

/// The colour of an untouched frame. No case draws with it, so black tick
/// labels and white backgrounds both show.
const UNTOUCHED: u16 = 0x0821;

/// 128x64 Rgb565 pixels. Pixels outside are dropped.
pub struct Frame([u16; WIDTH * HEIGHT]);

impl Frame {
    #[must_use]
    pub const fn new() -> Self {
        Self([UNTOUCHED; WIDTH * HEIGHT])
    }

    pub fn reset(&mut self) {
        self.0.fill(UNTOUCHED);
    }

    /// The number of lit pixels: those that differ from an untouched frame.
    #[must_use]
    pub fn lit(&self) -> usize {
        self.0.iter().filter(|&&p| p != UNTOUCHED).count()
    }

    /// Adds every pixel to `sum`, row by row.
    pub fn add_to(&self, sum: &mut Sum) {
        for p in &self.0 {
            sum.bytes(&p.to_le_bytes());
        }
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
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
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

/// FNV-1a over the values and pixels of a case, in the order they are added.
pub struct Sum(u32);

impl Sum {
    #[must_use]
    pub const fn new() -> Self {
        Self(0x811C_9DC5)
    }

    #[must_use]
    pub const fn value(&self) -> u32 {
        self.0
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }

    /// Adds the bits, so nothing is rounded away and no difference tolerated.
    pub fn f32(&mut self, v: f32) {
        self.bytes(&v.to_bits().to_le_bytes());
    }

    pub fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    /// As 64 bits: the size of a `usize` differs between host and target.
    pub fn usize(&mut self, v: usize) {
        self.bytes(&(v as u64).to_le_bytes());
    }

    pub fn bool(&mut self, v: bool) {
        self.bytes(&[u8::from(v)]);
    }

    /// Adds the length too, so that neighbouring texts cannot run together.
    pub fn text(&mut self, v: &str) {
        self.usize(v.len());
        self.bytes(v.as_bytes());
    }

    pub fn point(&mut self, p: Point) {
        self.i32(p.x);
        self.i32(p.y);
    }

    pub fn rect(&mut self, r: Rectangle) {
        self.point(r.top_left);
        self.u32(r.size.width);
        self.u32(r.size.height);
    }
}

impl Default for Sum {
    fn default() -> Self {
        Self::new()
    }
}
