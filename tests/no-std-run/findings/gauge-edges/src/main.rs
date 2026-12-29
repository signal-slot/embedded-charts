//! Counts what a gauge costs. The host program prints the window set-ups of
//! several gauges; the image (thumbv6m-none-eabi, for its flash size) draws
//! one gauge on QEMU and prints the instructions that took.
//!
//! A window set-up is one `fill_solid` or `fill_contiguous` call, or one pixel
//! of a `draw_iter` call. The display only counts and takes no time.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use core::hint::black_box;

use embedded_charts::chart::traits::{Chart, ChartConfig};
use embedded_charts::chart::{GaugeChart, GaugeType};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Counts window set-ups on a display that just holds the gauge.
struct Counter {
    side: u32,
    windows: u32,
    pixels: u32,
}

impl OriginDimensions for Counter {
    fn size(&self) -> Size {
        Size::new(self.side, self.side)
    }
}

impl DrawTarget for Counter {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        let n = pixels.into_iter().count() as u32;
        self.windows += n;
        self.pixels += n;
        Ok(())
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        _: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        self.windows += 1;
        self.pixels += colors.into_iter().count() as u32;
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        self.windows += 1;
        self.pixels += area.size.width * area.size.height;
        Ok(())
    }
}

/// Draws the gauge with its default zones and needle; `None` if that fails.
fn draw(kind: GaugeType, radius: u32) -> Option<Counter> {
    let chart = GaugeChart::<Rgb565>::builder()
        .gauge_type(black_box(kind))
        .radius(black_box(radius))
        .build()
        .ok()?;
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(black_box(Point2D::new(0.0, 65.0))).ok()?;
    let mut display = Counter {
        side: 2 * radius + 40,
        windows: 0,
        pixels: 0,
    };
    let view = display.bounding_box();
    chart
        .draw(&data, &ChartConfig::default(), view, &mut display)
        .ok()?;
    Some(display)
}

#[cfg(not(target_os = "none"))]
fn main() {
    use GaugeType::{FullCircle, Semicircle, ThreeQuarter};
    for (name, kind) in [
        ("semicircle", Semicircle),
        ("three-quarter", ThreeQuarter),
        ("full-circle", FullCircle),
    ] {
        for radius in [20, 28, 40, 60, 80, 100, 110, 150, 230, 500] {
            let c = draw(kind, radius).expect("the gauge draws");
            println!("{name} r{radius} windows={} pixels={}", c.windows, c.pixels);
        }
    }
}

#[cfg(target_os = "none")]
mod image {
    use super::*;
    use cortex_m::peripheral::syst::SystClkSource;
    use cortex_m_semihosting::{debug, hio};

    fn print(text: &str) {
        if let Ok(mut out) = hio::hstdout() {
            let _ = out.write_all(text.as_bytes());
        }
    }

    /// No `core::fmt`, which would add to the flash size.
    fn print_number(mut value: u32) {
        let mut text = [b'0'; 10];
        for digit in text.iter_mut().rev() {
            *digit = b'0' + (value % 10) as u8;
            value /= 10;
        }
        print(core::str::from_utf8(&text).unwrap_or("?"));
    }

    fn stop(ok: bool) -> ! {
        debug::exit(if ok {
            debug::EXIT_SUCCESS
        } else {
            debug::EXIT_FAILURE
        });
        loop {
            cortex_m::asm::nop();
        }
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let Some(mut core) = cortex_m::Peripherals::take() else {
            stop(false)
        };
        core.SYST.set_clock_source(SystClkSource::Core);
        core.SYST.set_reload(0x00ff_ffff);
        core.SYST.clear_current();
        core.SYST.enable_counter();
        for radius in [28, 100] {
            let start = cortex_m::peripheral::SYST::get_current();
            let drawn = draw(GaugeType::Semicircle, radius);
            let end = cortex_m::peripheral::SYST::get_current();
            let Some(display) = drawn else { stop(false) };
            print("radius=");
            print_number(radius);
            print(" windows=");
            print_number(display.windows);
            print(" ticks=");
            print_number(start.wrapping_sub(end) & 0x00ff_ffff);
            print("\n");
        }
        print("END\n");
        stop(true)
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        print("PANIC\n");
        stop(false)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        print("HARDFAULT\n");
        stop(false)
    }
}
