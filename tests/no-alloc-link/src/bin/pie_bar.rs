//! No-alloc link guard (issue #50): pie, donut, bar (both orientations) and
//! animated bar charts drawn on the Rgb565 null target.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{NullTarget, H, W};
use core::hint::black_box;
use embedded_charts::chart::{
    bar::{AnimatedBarChart, BarChart, BarOrientation, BarWidth},
    pie::PieChart,
    traits::{AnimatedChart, Chart, ChartBuilder},
};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    geometry::Size, pixelcolor::Rgb565, prelude::Point, primitives::Rectangle,
};

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut target = NullTarget::new();
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    let n = black_box(6u8);
    for i in 0..n {
        let _ = data.push(Point2D::new(f32::from(i), black_box(f32::from(i * 3 + 1))));
    }
    let data = black_box(data);

    // Pie.
    if let Ok(chart) = PieChart::<Rgb565>::builder()
        .center(Point::new(black_box(32), black_box(24)))
        .radius(black_box(20))
        .build()
    {
        let _ = chart.draw(&data, chart.config(), viewport, &mut target);
    }

    // Donut.
    if let Ok(chart) = PieChart::<Rgb565>::builder()
        .center(Point::new(black_box(32), black_box(24)))
        .radius(black_box(20))
        .donut(black_box(8))
        .build()
    {
        let _ = chart.draw(&data, chart.config(), viewport, &mut target);
    }

    // Bar, both orientations and width modes.
    for (orientation, width) in [
        (BarOrientation::Vertical, BarWidth::Fixed(black_box(4))),
        (
            BarOrientation::Horizontal,
            BarWidth::Percentage(black_box(0.7)),
        ),
        (BarOrientation::Vertical, BarWidth::Auto),
    ] {
        if let Ok(chart) = BarChart::<Rgb565>::builder()
            .orientation(black_box(orientation))
            .bar_width(black_box(width))
            .build()
        {
            let _ = chart.draw(&data, chart.config(), viewport, &mut target);
        }
    }

    // Animated bar.
    if let Ok(chart) = AnimatedBarChart::<Rgb565>::builder()
        .orientation(black_box(BarOrientation::Vertical))
        .build()
    {
        let _ = chart.draw(&data, chart.config(), viewport, &mut target);
        let _ = chart.draw_animated(&data, chart.config(), viewport, &mut target, black_box(50));
    }

    black_box(target.checksum());
    loop {
        core::hint::spin_loop();
    }
}
