//! A one-bit frame buffer, a checksum and a random number generator.

use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

const WIDTH: usize = 128;
const HEIGHT: usize = 64;
/// The whole display.
pub const VIEWPORT: Rectangle =
    Rectangle::new(Point::zero(), Size::new(WIDTH as u32, HEIGHT as u32));

/// FNV-1a.
#[derive(Clone, Copy)]
pub struct Sum(pub u32);

impl Sum {
    pub const fn new() -> Self {
        Self(0x811c_9dc5)
    }

    pub fn add(&mut self, word: u32) {
        for byte in word.to_le_bytes() {
            self.0 = (self.0 ^ u32::from(byte)).wrapping_mul(0x0100_0193);
        }
    }

    /// Adds every bit of `v`, except that all NaNs count as the same value: Rust
    /// does not specify the bits of a computed NaN.
    pub fn add_f32(&mut self, v: f32) {
        self.add(if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() });
    }
}

impl Default for Sum {
    fn default() -> Self {
        Self::new()
    }
}

/// 128x64 pixels, one bit each: 1 KiB.
pub struct Frame {
    bits: [u32; WIDTH * HEIGHT / 32],
}

impl Frame {
    /// An empty frame.
    pub const fn new() -> Self {
        Self {
            bits: [0; WIDTH * HEIGHT / 32],
        }
    }

    pub fn clear(&mut self) {
        self.bits.fill(0);
    }

    pub fn sum(&self) -> u32 {
        let mut sum = Sum::new();
        self.bits.iter().for_each(|&w| sum.add(w));
        sum.0
    }

    pub fn lit(&self) -> u32 {
        self.bits.iter().map(|w| w.count_ones()).sum()
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        VIEWPORT.size
    }
}

impl DrawTarget for Frame {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            if VIEWPORT.contains(p) {
                let i = p.y as usize * WIDTH + p.x as usize;
                let mask = 1 << (i % 32);
                if color.is_on() {
                    self.bits[i / 32] |= mask;
                } else {
                    self.bits[i / 32] &= !mask;
                }
            }
        }
        Ok(())
    }
}

/// xorshift32.
pub struct Rng(u32);

impl Rng {
    /// A generator of its own for every `case`.
    pub fn new(case: u32) -> Self {
        let mut rng = Self(case.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995 | 1);
        rng.next();
        rng.next();
        rng
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// 0 to `n - 1`.
    pub fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 8) % n
    }
}
