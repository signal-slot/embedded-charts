//! The frame buffer that chart scenarios draw into.
//!
//! # The `band` feature
//!
//! The full frame needs 16 KiB of RAM, all that a small Cortex-M0
//! microcontroller has. With the `band` feature (off by default)
//! [`FrameBuffer`] stores only a band of 2 rows and the row it starts at. It
//! still reports a size of 128x64 and drops the pixels outside its band, so a
//! scenario draws the same as into the full frame.
//!
//! The runner calls a drawing scenario once per band, from top to bottom, feeds
//! the rows of all bands into one checksum, adds up the lit pixels and reports
//! `ok` only if every call succeeded. The printed line is therefore the one of
//! the full frame, provided that the scenario draws the same picture every time
//! it is called: a drawing scenario must not keep state between calls. Data
//! scenarios run once.
//!
//! [`FrameBuffer::pixels`], [`FrameBuffer::sum`] and [`FrameBuffer::lit`] then
//! cover the stored band only, which for a new frame is the top one.
//! `tests/band.rs` compares the output of both builds.
//!
//! The library's own unit tests call scenarios directly and look at the whole
//! picture, so under `cfg(test)` the frame is complete even with the feature.

use crate::hash::Fnv1a;
use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{
        raw::{RawData, RawU16},
        Rgb565,
    },
    Pixel,
};

/// Frame buffer width in pixels.
pub const FB_WIDTH: usize = 128;
/// Frame buffer height in pixels.
pub const FB_HEIGHT: usize = 64;

/// Number of rows a [`FrameBuffer`] stores.
#[cfg(not(all(feature = "band", not(test))))]
pub(crate) const STORED_ROWS: usize = FB_HEIGHT;
/// Number of rows a [`FrameBuffer`] stores.
#[cfg(all(feature = "band", not(test)))]
pub(crate) const STORED_ROWS: usize = 2;

// The bands must cover the frame exactly.
const _: () = assert!(FB_HEIGHT / STORED_ROWS * STORED_ROWS == FB_HEIGHT);
#[cfg(all(feature = "band", not(test)))]
const _: () = assert!(core::mem::size_of::<FrameBuffer>() < 1024);

/// 128x64 Rgb565 pixels, row by row (16 KiB). Pixels outside are dropped.
///
/// With the `band` feature only a band of rows is stored (see the
/// [module documentation](self)) and pixels outside the band are dropped too.
pub struct FrameBuffer {
    pixels: [u16; FB_WIDTH * STORED_ROWS],
    /// The frame row that the first stored row shows.
    #[cfg(all(feature = "band", not(test)))]
    start: usize,
}

impl FrameBuffer {
    /// A black frame (usable in a `static`).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pixels: [0; FB_WIDTH * STORED_ROWS],
            #[cfg(all(feature = "band", not(test)))]
            start: 0,
        }
    }

    /// Makes every pixel black.
    pub fn reset(&mut self) {
        self.pixels.fill(0);
    }

    /// Makes every pixel black and stores the rows from `start` on. Without
    /// the `band` feature there is one band, the whole frame, at row 0.
    pub(crate) fn move_to(&mut self, start: usize) {
        #[cfg(all(feature = "band", not(test)))]
        {
            self.start = start;
        }
        debug_assert_eq!(start, self.start());
        self.reset();
    }

    fn start(&self) -> usize {
        #[cfg(all(feature = "band", not(test)))]
        let start = self.start;
        #[cfg(not(all(feature = "band", not(test))))]
        let start = 0;
        start
    }

    /// The raw Rgb565 values, row by row (of the stored rows).
    #[must_use]
    pub fn pixels(&self) -> &[u16] {
        &self.pixels
    }

    /// FNV-1a over the raw pixel values, row by row, low byte first.
    #[must_use]
    pub fn sum(&self) -> u32 {
        let mut h = Fnv1a::new();
        self.add_to(&mut h);
        h.value()
    }

    /// Feeds the stored pixels into `h`, as [`FrameBuffer::sum`] does.
    pub(crate) fn add_to(&self, h: &mut Fnv1a) {
        for p in &self.pixels {
            h.bytes(&p.to_le_bytes());
        }
    }

    /// Number of pixels that are not black.
    #[must_use]
    pub fn lit(&self) -> u32 {
        self.pixels.iter().map(|&p| u32::from(p != 0)).sum()
    }
}

impl Default for FrameBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(FB_WIDTH as u32, FB_HEIGHT as u32)
    }
}

impl DrawTarget for FrameBuffer {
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
            // The stored rows end at or above FB_HEIGHT.
            let Some(row) = y.checked_sub(self.start()) else {
                continue;
            };
            if x < FB_WIDTH && row < STORED_ROWS {
                self.pixels[row * FB_WIDTH + x] = RawU16::from(color).into_inner();
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{geometry::Point, pixelcolor::RgbColor};

    #[test]
    fn pixels_are_stored_row_by_row_and_clipped() {
        let mut fb = FrameBuffer::new();
        let empty = fb.sum();
        fb.draw_iter([
            Pixel(Point::new(1, 0), Rgb565::RED),
            Pixel(Point::new(127, 63), Rgb565::WHITE),
            Pixel(Point::new(-1, 0), Rgb565::WHITE),
            Pixel(Point::new(128, 0), Rgb565::WHITE),
            Pixel(Point::new(0, 64), Rgb565::WHITE),
            Pixel(Point::new(0, -1), Rgb565::WHITE),
        ])
        .unwrap();
        assert_eq!(fb.pixels()[1], 0xF800);
        assert_eq!(fb.pixels()[FB_WIDTH * FB_HEIGHT - 1], 0xFFFF);
        assert_eq!(fb.lit(), 2);
        assert_ne!(fb.sum(), empty);
        fb.reset();
        assert_eq!((fb.lit(), fb.sum()), (0, empty));
    }

    #[test]
    fn sum_sees_colour_and_position() {
        let sum = |x, color| {
            let mut fb = FrameBuffer::new();
            fb.draw_iter([Pixel(Point::new(x, 0), color)]).unwrap();
            fb.sum()
        };
        assert_ne!(sum(0, Rgb565::RED), sum(0, Rgb565::BLUE));
        assert_ne!(sum(0, Rgb565::RED), sum(1, Rgb565::RED));
    }
}
