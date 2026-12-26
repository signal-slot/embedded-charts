//! A display that remembers which pixels were written, and how to look at them.

use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::Rgb565,
    Pixel,
};

/// Display width.
pub const WIDTH: i32 = 320;
/// Display height.
pub const HEIGHT: i32 = 240;

/// A 320x240 Rgb565 display. A pixel nothing has drawn on is `None`.
pub struct Canvas {
    pixels: Vec<Option<Rgb565>>,
}

impl Canvas {
    /// An untouched display.
    #[must_use]
    pub fn new() -> Self {
        Self {
            pixels: vec![None; (WIDTH * HEIGHT) as usize],
        }
    }

    /// The colour last written at `(x, y)`.
    #[must_use]
    pub fn get(&self, x: i32, y: i32) -> Option<Rgb565> {
        if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
            self.pixels[(y * WIDTH + x) as usize]
        } else {
            None
        }
    }

    /// All pixels of `color` in the columns `x0..=x1`.
    pub fn of_color(&self, color: Rgb565, x0: i32, x1: i32) -> impl Iterator<Item = Point> + '_ {
        (0..HEIGHT)
            .flat_map(move |y| (x0..=x1).map(move |x| Point::new(x, y)))
            .filter(move |p| self.get(p.x, p.y) == Some(color))
    }

    /// First and last row that has `color` in the columns `x0..=x1`.
    #[must_use]
    pub fn rows(&self, color: Rgb565, x0: i32, x1: i32) -> Option<(i32, i32)> {
        self.of_color(color, x0, x1).fold(None, |r, p| match r {
            None => Some((p.y, p.y)),
            Some((a, b)) => Some((a.min(p.y), b.max(p.y))),
        })
    }
}

impl Default for Canvas {
    fn default() -> Self {
        Self::new()
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if (0..WIDTH).contains(&p.x) && (0..HEIGHT).contains(&p.y) {
                self.pixels[(p.y * WIDTH + p.x) as usize] = Some(color);
            }
        }
        Ok(())
    }
}
