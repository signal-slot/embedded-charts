//! An image that only draws one line chart: its size, and the stack that the
//! draw call takes with a line width of 1 and of 6.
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

#[cfg(not(target_os = "none"))]
fn main() {
    eprintln!("cost: build it for thumbv6m-none-eabi");
}
