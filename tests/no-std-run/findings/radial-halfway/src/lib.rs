//! Draws a radial-gradient rectangle and prints what came out. check.sh builds
//! this with and without `color-support` and compares the lines. See README.md.
//! No allocator, no `std`.
#![no_std]

use core::convert::Infallible;
use core::fmt::{self, Write};
use core::hint::black_box;

use embedded_charts::render::ChartRenderer;
use embedded_charts::style::{FillStyle, RadialGradient};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
    Pixel,
};

/// The drawn rectangles: the smallest case, and one of 8000 pixels.
const SIZES: [(usize, usize); 2] = [(8, 6), (100, 80)];
const WIDTH: usize = 100;
const HEIGHT: usize = 80;

/// One character per pixel: `.` not drawn, `W` white, `B` blue, `?` other.
struct Frame {
    pixels: [[u8; WIDTH]; HEIGHT],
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
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            let (x, y) = (p.x as usize, p.y as usize);
            if x < WIDTH && y < HEIGHT {
                self.pixels[y][x] = letter(Some(color));
            }
        }
        Ok(())
    }
}

fn letter(color: Option<Rgb565>) -> u8 {
    match color {
        Some(Rgb565::WHITE) => b'W',
        Some(Rgb565::BLUE) => b'B',
        _ => b'?',
    }
}

/// Writes the whole report. The last line is `end`.
pub fn report(out: &mut impl Write) -> fmt::Result {
    writeln!(
        out,
        "backend={}",
        core::any::type_name_of_val(&embedded_charts::math::Math::backend())
    )?;
    writeln!(
        out,
        "color-support={}",
        if cfg!(feature = "color-support") {
            "yes"
        } else {
            "no"
        }
    )?;

    let Ok(gradient) =
        RadialGradient::<Rgb565>::simple(Rgb565::WHITE, Rgb565::BLUE, Point::new(0, 0))
    else {
        return Err(fmt::Error);
    };
    // The method itself, so that no square root is involved.
    let half = letter(gradient.color_at_distance(black_box(0.5)));
    writeln!(out, "call color_at_distance(0.5)={}", half as char)?;

    let fill = FillStyle::radial_gradient(gradient);
    for (width, height) in SIZES {
        let mut frame = Frame {
            pixels: [[b'.'; WIDTH]; HEIGHT],
        };
        let rect = Rectangle::new(Point::zero(), Size::new(width as u32, height as u32));
        if ChartRenderer::draw_filled_rectangle(black_box(rect), &fill, &mut frame).is_err() {
            return Err(fmt::Error);
        }
        for (y, row) in frame.pixels.iter().take(height).enumerate() {
            let row = core::str::from_utf8(&row[..width]).map_err(|_| fmt::Error)?;
            writeln!(out, "row {width}x{height} {y} {row}")?;
        }
    }
    writeln!(out, "end")
}
