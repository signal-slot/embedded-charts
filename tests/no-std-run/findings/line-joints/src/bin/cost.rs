//! An image that only draws one line chart: its size, and the stack that the
//! draw call takes with a line width of 1 and of 6. On the host it counts what
//! the same two charts ask of the display.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod target {
    use core::{
        hint::black_box,
        ptr::{addr_of, addr_of_mut},
    };

    use cortex_m_semihosting::{debug, hio};
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        LineChart,
    };
    use embedded_charts::data::Point2D;
    use embedded_graphics::{
        geometry::{OriginDimensions, Point},
        pixelcolor::{Rgb565, RgbColor},
        primitives::Rectangle,
    };
    use line_joints::{Frame, Series};

    static mut FRAME: Frame = Frame::new();

    // From cortex-m-rt's link.x; only the addresses mean something.
    extern "C" {
        static _stack_end: u32;
        static _stack_start: u32;
    }

    const PAINT: u32 = 0xC5C5_C5C5;

    #[inline(never)]
    fn draw(chart: &LineChart<Rgb565>, series: &Series, frame: &mut Frame) -> bool {
        let viewport = Rectangle::new(Point::zero(), frame.size());
        chart.draw(series, chart.config(), viewport, frame).is_ok()
    }

    /// Bytes of stack below the caller's frame that one draw call uses.
    #[inline(never)]
    fn stack_of(chart: &LineChart<Rgb565>, series: &Series, frame: &mut Frame) -> Option<u32> {
        let begin = cortex_m::register::msp::read();
        let mut p = addr_of!(_stack_end).cast_mut();
        while (p as u32) < begin - 64 {
            // SAFETY: aligned RAM below the stack pointer, clear of this
            // function's calls; nothing uses it, and no interrupt is enabled.
            unsafe {
                p.write_volatile(PAINT);
                p = p.add(1);
            }
        }
        let drawn = draw(black_box(chart), black_box(series), frame);
        let mut p = addr_of!(_stack_end);
        // SAFETY: aligned reads inside the stack region.
        while p < addr_of!(_stack_start) && unsafe { p.read_volatile() } == PAINT {
            p = p.wrapping_add(1);
        }
        drawn.then(|| begin - p as u32)
    }

    fn exit(success: bool) -> ! {
        debug::exit(if success {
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
        let mut series = Series::new();
        for (x, y) in black_box([(0.0, 0.0), (50.0, 100.0), (100.0, 0.0)]) {
            let _ = series.push(Point2D::new(x, y));
        }
        // SAFETY: `main` runs once, and nothing else uses the frame.
        let frame = unsafe { &mut *addr_of_mut!(FRAME) };
        let Ok(mut out) = hio::hstdout() else {
            exit(false)
        };
        for width in [1, 6] {
            let Ok(chart) = LineChart::builder()
                .line_color(Rgb565::RED)
                .line_width(black_box(width))
                .build()
            else {
                exit(false)
            };
            let Some(stack) = stack_of(&chart, &series, frame) else {
                exit(false)
            };
            // Five decimal digits, without the code of `core::fmt`.
            let mut text = *b"stack 00000\n";
            let mut rest = stack;
            for digit in text[6..11].iter_mut().rev() {
                *digit += (rest % 10) as u8;
                rest /= 10;
            }
            if out.write_all(&text).is_err() {
                exit(false);
            }
        }
        exit(true)
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        exit(false)
    }

    #[cortex_m_rt::exception]
    unsafe fn HardFault(_: &cortex_m_rt::ExceptionFrame) -> ! {
        exit(false)
    }
}

/// Counts the calls of a display, and the pixels in them.
#[cfg(not(target_os = "none"))]
#[derive(Default)]
struct Counter {
    calls: usize,
    pixels: usize,
}

#[cfg(not(target_os = "none"))]
mod host {
    use core::convert::Infallible;

    use embedded_graphics::{
        draw_target::DrawTarget,
        geometry::{OriginDimensions, Size},
        pixelcolor::Rgb565,
        primitives::Rectangle,
        Pixel,
    };
    use line_joints::SIDE;

    use super::Counter;

    impl OriginDimensions for Counter {
        fn size(&self) -> Size {
            Size::new(SIDE as u32, SIDE as u32)
        }
    }

    impl DrawTarget for Counter {
        type Color = Rgb565;
        type Error = Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            self.calls += 1;
            self.pixels += pixels.into_iter().count();
            Ok(())
        }

        fn fill_contiguous<I>(&mut self, area: &Rectangle, _: I) -> Result<(), Infallible>
        where
            I: IntoIterator<Item = Rgb565>,
        {
            self.fill_solid(area, Rgb565::default())
        }

        fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Infallible> {
            self.calls += 1;
            self.pixels += (area.size.width * area.size.height) as usize;
            Ok(())
        }

        fn clear(&mut self, _: Rgb565) -> Result<(), Infallible> {
            self.fill_solid(
                &Rectangle::new(Default::default(), self.size()),
                Rgb565::default(),
            )
        }
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        LineChart,
    };
    use embedded_charts::data::Point2D;
    use embedded_graphics::{
        geometry::{OriginDimensions, Point},
        pixelcolor::{Rgb565, RgbColor},
        primitives::Rectangle,
    };

    let mut series = line_joints::Series::new();
    for (x, y) in [(0.0, 0.0), (50.0, 100.0), (100.0, 0.0)] {
        series.push(Point2D::new(x, y)).unwrap();
    }
    for width in [1, 6] {
        let chart = LineChart::builder()
            .line_color(Rgb565::RED)
            .line_width(width)
            .build()
            .unwrap();
        let mut counter = Counter::default();
        let viewport = Rectangle::new(Point::zero(), counter.size());
        chart
            .draw(&series, chart.config(), viewport, &mut counter)
            .unwrap();
        println!("calls {} pixels {}", counter.calls, counter.pixels);
    }
}
