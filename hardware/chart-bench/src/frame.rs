//! Draw targets: the 1bpp frame buffer of the FRDM-MCXA153 and a null panel.

use crate::hash::Fnv1a;
use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{BinaryColor, Rgb565},
    primitives::Rectangle,
    Pixel,
};

/// What [`run_command`](crate::run_command) needs from a board's target
/// besides drawing.
pub trait BenchTarget: DrawTarget {
    /// Called before every draw, outside the timing and the checksum: a frame
    /// buffer clears itself; a panel may clear `viewport` or do nothing.
    fn prepare(&mut self, viewport: Rectangle);

    /// FNV-1a of the frame after the last draw, if the target keeps a frame.
    fn fnv(&self) -> Option<u32>;

    /// Pixels set after the last draw, if the target keeps a frame.
    fn lit(&self) -> Option<u32>;
}

/// Frame buffer width in pixels.
pub const FB_WIDTH: usize = 128;
/// Frame buffer height in pixels.
pub const FB_HEIGHT: usize = 64;

/// 128x64, one bit per pixel, row-major, as an SSD1306 driver keeps it:
/// pixel `i = y * 128 + x` is bit `i % 8` of byte `i / 8`.
pub struct FrameBuffer {
    bits: [u8; FB_WIDTH * FB_HEIGHT / 8],
}

impl FrameBuffer {
    /// A cleared frame (usable in a `static`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bits: [0; FB_WIDTH * FB_HEIGHT / 8],
        }
    }

    /// Clears every pixel.
    pub fn clear_all(&mut self) {
        self.bits = [0; FB_WIDTH * FB_HEIGHT / 8];
    }

    /// The frame bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8; FB_WIDTH * FB_HEIGHT / 8] {
        &self.bits
    }

    /// FNV-1a 32 over the bytes, in order.
    #[must_use]
    pub fn fnv(&self) -> u32 {
        let mut h = Fnv1a::new();
        h.bytes(&self.bits);
        h.value()
    }

    /// Number of pixels set.
    #[must_use]
    pub fn lit(&self) -> u32 {
        self.bits.iter().map(|b| b.count_ones()).sum()
    }
}

impl Default for FrameBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl OriginDimensions for FrameBuffer {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "the frame is a few hundred pixels wide"
    )]
    fn size(&self) -> Size {
        Size::new(FB_WIDTH as u32, FB_HEIGHT as u32)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = BinaryColor;
    type Error = Infallible;

    #[allow(
        clippy::cast_sign_loss,
        reason = "x and y are checked non-negative first"
    )]
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < FB_WIDTH && (p.y as usize) < FB_HEIGHT {
                let i = p.y as usize * FB_WIDTH + p.x as usize;
                let mask = 1u8 << (i % 8);
                if c.is_on() {
                    self.bits[i / 8] |= mask;
                } else {
                    self.bits[i / 8] &= !mask;
                }
            }
        }
        Ok(())
    }
}

impl BenchTarget for FrameBuffer {
    fn prepare(&mut self, _viewport: Rectangle) {
        self.clear_all();
    }

    fn fnv(&self) -> Option<u32> {
        Some(FrameBuffer::fnv(self))
    }

    fn lit(&self) -> Option<u32> {
        Some(FrameBuffer::lit(self))
    }
}

/// A 320x240 Rgb565 target that discards every pixel: stands in for the
/// `M5Stack` Core Basic panel when its draw stream is checksummed on the host.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullTarget;

impl OriginDimensions for NullTarget {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for NullTarget {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        pixels.into_iter().for_each(drop);
        Ok(())
    }
}

impl BenchTarget for NullTarget {
    fn prepare(&mut self, _viewport: Rectangle) {}

    fn fnv(&self) -> Option<u32> {
        None
    }

    fn lit(&self) -> Option<u32> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::geometry::Point;

    #[test]
    fn layout_is_row_major_lsb_first() {
        let mut fb = FrameBuffer::new();
        fb.draw_iter([
            Pixel(Point::new(0, 0), BinaryColor::On),
            Pixel(Point::new(9, 0), BinaryColor::On),
            Pixel(Point::new(0, 1), BinaryColor::On),
            Pixel(Point::new(127, 63), BinaryColor::On),
            Pixel(Point::new(-1, 0), BinaryColor::On),
            Pixel(Point::new(128, 0), BinaryColor::On),
        ])
        .unwrap();
        let b = fb.bytes();
        assert_eq!(b[0], 0x01);
        assert_eq!(b[1], 0x02);
        assert_eq!(b[16], 0x01);
        assert_eq!(b[1023], 0x80);
        assert_eq!(fb.lit(), 4);
        fb.draw_iter([Pixel(Point::new(9, 0), BinaryColor::Off)])
            .unwrap();
        assert_eq!(fb.bytes()[1], 0);
        assert_eq!(fb.lit(), 3);
    }
}
