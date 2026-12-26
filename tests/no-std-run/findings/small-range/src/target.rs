//! A draw target that keeps every write, in order.

use core::convert::Infallible;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

#[derive(Default)]
pub struct Log(pub Vec<(Rectangle, Rgb565)>);

impl Log {
    /// The writes in `color`, in the order they were made.
    pub fn of(&self, color: Rgb565) -> impl Iterator<Item = Rectangle> + '_ {
        self.0.iter().filter(move |w| w.1 == color).map(|w| w.0)
    }

    /// First and last row written in `color` in column `x`.
    pub fn rows(&self, color: Rgb565, x: i32) -> Option<(i32, i32)> {
        self.of(color)
            .filter(|r| x >= r.top_left.x && x < r.top_left.x + r.size.width as i32)
            .fold(None, |span, r| {
                let (a, b) = (r.top_left.y, r.top_left.y + r.size.height as i32 - 1);
                Some(span.map_or((a, b), |(lo, hi): (i32, i32)| (lo.min(a), hi.max(b))))
            })
    }
}

impl DrawTarget for Log {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            self.0.push((Rectangle::new(p, Size::new(1, 1)), c));
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        if area.size.width > 0 && area.size.height > 0 {
            self.0.push((*area, color));
        }
        Ok(())
    }
}

impl OriginDimensions for Log {
    fn size(&self) -> Size {
        Size::new(1000, 1000)
    }
}
