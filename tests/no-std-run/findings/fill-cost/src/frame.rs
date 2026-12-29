//! A frame buffer of up to 1024x64 pixels in RGB565.

use core::convert::Infallible;

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{raw::RawU16, Rgb565, RgbColor},
    prelude::RawData,
    Pixel,
};

pub const WIDTH: u32 = 1024;
pub const HEIGHT: u32 = 64;

pub struct Frame {
    pixels: [u16; (WIDTH * HEIGHT) as usize],
    size: Size,
    /// Pixels that the chart asked for, repeated and hidden ones included.
    pub written: u32,
}

impl Frame {
    pub const fn new() -> Self {
        Self {
            pixels: [0; (WIDTH * HEIGHT) as usize],
            // All zero, so that a static frame takes no flash.
            size: Size::new(0, 0),
            written: 0,
        }
    }

    /// Clears the frame and sets its size, at most `WIDTH` x `HEIGHT`.
    pub fn reset(&mut self, size: Size) {
        assert!(size.width <= WIDTH && size.height <= HEIGHT);
        self.size = size;
        self.written = 0;
        self.used_mut().fill(0);
    }

    fn used(&self) -> &[u16] {
        &self.pixels[..(self.size.width * self.size.height) as usize]
    }

    fn used_mut(&mut self) -> &mut [u16] {
        &mut self.pixels[..(self.size.width * self.size.height) as usize]
    }

    pub fn count(&self, color: Rgb565) -> usize {
        let raw = RawU16::from(color).into_inner();
        self.used().iter().filter(|p| **p == raw).count()
    }

    /// Pixels that are not black.
    pub fn lit(&self) -> usize {
        self.used().len() - self.count(Rgb565::BLACK)
    }

    /// FNV-1a over the pixels.
    pub fn checksum(&self) -> u32 {
        self.used().iter().fold(0x811c_9dc5, |h, p| {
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
        self.size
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
            self.written += 1;
            if (0..self.size.width as i32).contains(&p.x)
                && (0..self.size.height as i32).contains(&p.y)
            {
                let i = p.y as u32 * self.size.width + p.x as u32;
                self.pixels[i as usize] = RawU16::from(color).into_inner();
            }
        }
        Ok(())
    }
}
