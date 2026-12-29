//! A small image for its size: one line chart, no text output.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use core::{hint::black_box, ptr::addr_of_mut};
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::BinaryColor;
use stack_frames::{
    frame::{Frame, VIEWPORT},
    platform,
};

static mut FRAME: Frame = Frame::new();

#[cfg_attr(all(target_arch = "arm", target_os = "none"), cortex_m_rt::entry)]
#[cfg_attr(all(target_arch = "riscv32", target_os = "none"), riscv_rt::entry)]
fn main() -> ! {
    // SAFETY: `main` runs once, and nothing else uses the frame.
    let frame = unsafe { &mut *addr_of_mut!(FRAME) };
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in black_box([(0.0, 3.0), (1.0, 7.5), (2.5, 5.25), (4.0, 12.0)]) {
        let _ = data.push(Point2D::new(x, y));
    }
    let drawn = LineChart::builder()
        .line_color(BinaryColor::On)
        .build()
        .and_then(|chart| chart.draw(&data, chart.config(), VIEWPORT, frame));
    platform::exit(drawn.is_ok() && frame.lit() > 0)
}
