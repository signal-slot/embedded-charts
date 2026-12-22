//! No-alloc link guard (issue #50): the colour/theme API.
//!
//! Builds a palette and theme from `black_box` inputs to style a
//! line chart drawn on the shared Rgb565 null target.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{NullTarget, H, W};
use core::hint::black_box;
use embedded_charts::chart::traits::{Chart, ChartBuilder};
use embedded_charts::chart::LineChart;
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::style::colors::{rgb565_palettes, ColorPalette};
use embedded_charts::style::themes::Theme;
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let n = black_box(6u8);
    let mut acc: u32 = 0;

    let r = black_box(200u8) >> 3;
    let mut palette: ColorPalette<Rgb565, 8> = ColorPalette::new();
    let _ = palette.add_color(Rgb565::new(r, black_box(20), black_box(5)));
    let _ = palette.add_color(Rgb565::new(black_box(3), black_box(40), r));
    let _ = palette.next_color();
    acc = acc.wrapping_add(palette.len() as u32 + palette.get_color(1).map_or(0, |c| c.r() as u32));
    palette.reset();
    let mk_pro: fn() -> ColorPalette<Rgb565, 8> = black_box(rgb565_palettes::professional_palette);
    let mk_ocean: fn() -> ColorPalette<Rgb565, 8> = black_box(rgb565_palettes::ocean_palette);
    let (pro, ocean) = (mk_pro(), mk_ocean());
    let pick = if black_box(n) > 3 { pro } else { ocean };
    let line_color = pick.get_color(black_box(0)).unwrap_or(Rgb565::BLACK);

    let mk_theme: fn() -> Theme<Rgb565> = black_box(match black_box(n) % 4 {
        0 => Theme::light,
        1 => Theme::dark,
        2 => Theme::vibrant,
        _ => Theme::cyberpunk,
    });
    let theme = mk_theme();

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..n {
        let _ = data.push(Point2D::new(f32::from(i), f32::from(i * i)));
    }

    let mut target = NullTarget::new();
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));
    if let Ok(chart) = LineChart::builder()
        .line_color(if black_box(n) > 2 {
            theme.primary
        } else {
            line_color
        })
        .background_color(theme.background)
        .build()
    {
        let _ = chart.draw(
            black_box(&data),
            chart.config(),
            viewport,
            black_box(&mut target),
        );
    }

    acc = acc.wrapping_add(target.checksum());
    black_box(acc);
    loop {
        core::hint::spin_loop();
    }
}
