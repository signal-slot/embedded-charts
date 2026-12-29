//! The smallest firmware that draws one filled, smoothed line chart: only its
//! size matters.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_os = "none")]
mod target {
    use core::{hint::black_box, ptr::addr_of_mut};

    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        LineChart,
    };
    use embedded_graphics::{
        geometry::{OriginDimensions, Point},
        pixelcolor::{Rgb565, RgbColor},
        primitives::Rectangle,
    };
    use smooth_fill_holes::{load, Frame, Series, STEP};

    static mut FRAME: Frame = Frame::new();

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let mut series = Series::new();
        load(black_box(&STEP), &mut series);
        // SAFETY: `main` runs once, and nothing else uses the frame.
        let frame = unsafe { &mut *addr_of_mut!(FRAME) };
        let viewport = Rectangle::new(Point::zero(), frame.size());
        if let Ok(chart) = LineChart::builder()
            .smooth(true)
            .line_color(Rgb565::RED)
            .fill_area(Rgb565::BLUE)
            .build()
        {
            let _ = black_box(chart.draw(&series, chart.config(), viewport, frame));
        }
        loop {
            cortex_m::asm::nop();
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        loop {
            cortex_m::asm::nop();
        }
    }
}

#[cfg(not(target_os = "none"))]
fn main() {
    eprintln!("size: build it for thumbv6m-none-eabi");
}
