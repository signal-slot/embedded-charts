//! Links embedded-charts for a bare-metal target with NO global allocator.
//! If the library ever references `alloc` again this fails at link time
//! ("no global memory allocator found but one is required"). See issue #50.
#![no_std]
#![no_main]

use core::hint::black_box;
use cortex_m_rt::entry;
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

const W: u32 = 64;
const H: u32 = 48;

struct FrameBuffer {
    pixels: [BinaryColor; (W * H) as usize],
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < W && (p.y as u32) < H {
                self.pixels[(p.y as u32 * W + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

#[entry]
fn main() -> ! {
    let mut fb = FrameBuffer {
        pixels: [BinaryColor::Off; (W * H) as usize],
    };

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..8u8 {
        let _ = data.push(Point2D::new(f32::from(i), f32::from(i * i)));
    }

    if let Ok(chart) = LineChart::builder()
        .line_color(BinaryColor::On)
        .build()
    {
        let viewport = Rectangle::new(Point::zero(), Size::new(W, H));
        let _ = chart.draw(
            black_box(&data),
            chart.config(),
            viewport,
            black_box(&mut fb),
        );
    }
    black_box(&fb);

    loop {
        cortex_m::asm::nop();
    }
}
