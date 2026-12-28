//! The drawing target, checksum and random inputs that the programs share.
#![no_std]

pub mod cases;

use core::{
    convert::Infallible,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

pub const WIDTH: usize = 128;
pub const HEIGHT: usize = 64;

/// 128x64 pixels whose top left corner is anywhere.
pub struct Frame {
    pub corner: Point,
    pixels: [u16; WIDTH * HEIGHT],
}

impl Frame {
    pub const fn new() -> Self {
        Self {
            corner: Point::zero(),
            pixels: [0; WIDTH * HEIGHT],
        }
    }

    pub fn reset(&mut self, corner: Point) {
        self.corner = corner;
        self.pixels.fill(0);
    }

    pub fn lit(&self) -> u32 {
        self.pixels.iter().filter(|&&p| p != 0).count() as u32
    }

    pub fn sum(&self) -> u32 {
        let mut sum = Sum::new();
        for &p in &self.pixels {
            sum.add(p.into());
        }
        sum.0
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl Dimensions for Frame {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(self.corner, Size::new(WIDTH as u32, HEIGHT as u32))
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            let x = p.x.wrapping_sub(self.corner.x) as u32 as usize;
            let y = p.y.wrapping_sub(self.corner.y) as u32 as usize;
            if x < WIDTH && y < HEIGHT {
                self.pixels[y * WIDTH + x] = RawU16::from(color).into_inner();
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        let area = area.intersection(&self.bounding_box());
        let color = RawU16::from(color).into_inner();
        for y in area.rows() {
            let first =
                (y - self.corner.y) as usize * WIDTH + (area.top_left.x - self.corner.x) as usize;
            self.pixels[first..first + area.size.width as usize].fill(color);
        }
        Ok(())
    }
}

/// A frame that also adds every call it gets to a checksum: two libraries with
/// the same sum sent a display the same calls with the same pixels in the same
/// order, not only the same picture.
pub struct Calls<'a> {
    pub frame: &'a mut Frame,
    pub sum: &'a mut Sum,
}

impl Dimensions for Calls<'_> {
    fn bounding_box(&self) -> Rectangle {
        self.frame.bounding_box()
    }
}

impl DrawTarget for Calls<'_> {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.sum.add(0xD1);
        let sum = &mut *self.sum;
        self.frame.draw_iter(pixels.into_iter().inspect(|pixel| {
            sum.point(pixel.0);
            sum.add(RawU16::from(pixel.1).into_inner().into());
        }))
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        self.sum.add(0xF5);
        self.sum.point(area.top_left);
        self.sum.add(area.size.width);
        self.sum.add(area.size.height);
        self.sum.add(RawU16::from(color).into_inner().into());
        self.frame.fill_solid(area, color)
    }
}

/// FNV-1a over 32-bit words.
pub struct Sum(pub u32);

/// How many NaNs with a sign bit [`Sum::nan_f32`] saw. The processors give a
/// computed NaN different signs, so this is printed apart from the checksum.
pub static NEGATIVE_NANS: AtomicU32 = AtomicU32::new(0);

impl Sum {
    pub const fn new() -> Self {
        Self(0x811C_9DC5)
    }

    pub fn add(&mut self, word: u32) {
        self.0 = (self.0 ^ word).wrapping_mul(0x0100_0193);
        // Plain FNV over words never moves the high bits down.
        self.0 ^= self.0 >> 15;
    }

    /// The bits, so that no difference is rounded away.
    pub fn f32(&mut self, v: f32) {
        self.add(v.to_bits());
    }

    /// The bits of a number, but a NaN without its sign.
    pub fn nan_f32(&mut self, v: f32) {
        if v.is_nan() && v.is_sign_negative() {
            NEGATIVE_NANS.store(NEGATIVE_NANS.load(Relaxed) + 1, Relaxed);
        }
        self.f32(if v.is_nan() { v.abs() } else { v });
    }

    pub fn point(&mut self, p: Point) {
        self.add(p.x as u32);
        self.add(p.y as u32);
    }
}

impl Default for Sum {
    fn default() -> Self {
        Self::new()
    }
}

/// xorshift32: the same numbers on every processor.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        let mut h = seed.wrapping_mul(0x9E37_79B9) ^ 0x5EED_CA5E;
        h = (h ^ (h >> 16)).wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
        Self(h.max(1))
    }

    pub fn bits(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// From `lo` to `hi`, both included.
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        let count = u64::from(hi.abs_diff(lo)) + 1;
        (i64::from(lo) + ((u64::from(self.bits()) * count) >> 32) as i64) as i32
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.int(0, items.len() as i32 - 1) as usize]
    }

    pub fn one_in(&mut self, n: i32) -> bool {
        self.int(1, n) == 1
    }
}
