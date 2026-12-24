//! A 128x64 display that counts the pixels that were written.

use core::convert::Infallible;

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::Rgb565,
    primitives::Rectangle,
    Pixel,
};

const WIDTH: i64 = 128;
const HEIGHT: i64 = 64;

pub struct Display {
    lit: [bool; (WIDTH * HEIGHT) as usize],
}

impl Display {
    pub fn new() -> Self {
        Self {
            lit: [false; (WIDTH * HEIGHT) as usize],
        }
    }

    pub fn lit(&self) -> u32 {
        self.lit.iter().filter(|&&p| p).count() as u32
    }

    fn set(&mut self, x: i64, y: i64) {
        if (0..WIDTH).contains(&x) && (0..HEIGHT).contains(&y) {
            self.lit[(y * WIDTH + x) as usize] = true;
        }
    }
}

impl OriginDimensions for Display {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            self.set(p.x.into(), p.y.into());
        }
        Ok(())
    }

    // Clips first: the default sends a wrong line billions of pixels long pixel
    // by pixel. In i64, because `Rectangle::intersection` itself overflows for a
    // rectangle at the end of i32.
    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        let (left, top) = (i64::from(area.top_left.x), i64::from(area.top_left.y));
        let right = (left + i64::from(area.size.width)).min(WIDTH);
        let bottom = (top + i64::from(area.size.height)).min(HEIGHT);
        for y in top.max(0)..bottom {
            for x in left.max(0)..right {
                self.set(x, y);
            }
        }
        Ok(())
    }
}
