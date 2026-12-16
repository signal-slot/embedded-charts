//! Guard binary: a line chart and a bar chart built only through
//! `embedded_charts::prelude::*` (plus embedded-graphics and `common`), drawn
//! into the 1-bit framebuffer with black_box inputs and no global allocator
//! (issue #50). Pins that the narrowed prelude is enough for an
//! allocator-free program.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{FrameBuffer, H, W};
use core::hint::black_box;
use embedded_charts::prelude::*;
use embedded_graphics::{geometry::Size, primitives::Rectangle};

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut fb = FrameBuffer::new();
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..black_box(8u8) {
        let _ = data.push(Point2D::new(f32::from(i), black_box(f32::from(i * 3 % 11))));
    }
    let data = black_box(data);

    // Line chart.
    if let Ok(chart) = LineChart::builder()
        .line_color(black_box(BinaryColor::On))
        .line_width(black_box(1))
        .build()
    {
        let _ = chart.draw(&data, chart.config(), viewport, black_box(&mut fb));
    }

    // Bar chart.
    if let Ok(chart) = BarChart::builder()
        .orientation(black_box(BarOrientation::Vertical))
        .bar_width(BarWidth::Fixed(black_box(4)))
        .build()
    {
        let _ = chart.draw(&data, chart.config(), viewport, black_box(&mut fb));
    }

    black_box(&fb.pixels);
    loop {
        core::hint::spin_loop();
    }
}
