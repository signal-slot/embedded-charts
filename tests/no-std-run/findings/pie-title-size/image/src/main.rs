//! One pie without a title, built with the public builder and drawn with the
//! chart's own config, as a user of the library would write it. `check.sh`
//! looks for the title's text code in this image. It is never run.
#![no_std]
#![no_main]

use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::geometry::OriginDimensions;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::Pixel;

/// A display that the optimiser cannot see into.
struct Display;

impl OriginDimensions for Display {
    fn size(&self) -> Size {
        black_box(Size::new(128, 64))
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for pixel in pixels {
            black_box(pixel);
        }
        Ok(())
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

#[cortex_m_rt::entry]
fn main() -> ! {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    let _ = data.push(Point2D::new(black_box(1.0), black_box(30.0)));
    let viewport = Rectangle::new(Point::zero(), Size::new(128, 64));
    let builder =
        PieChart::builder()
            .radius(28)
            .colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE]);
    #[cfg(feature = "title")]
    let builder = builder.with_title("Sales");
    if let Ok(chart) = builder.build() {
        let _ = chart.draw(
            black_box(&data),
            chart.config(),
            black_box(viewport),
            &mut Display,
        );
    }
    loop {
        core::hint::spin_loop();
    }
}
