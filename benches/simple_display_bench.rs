//! Small smoke benchmark of the OLED and TFT renderers
//!
//! Both renderers draw plain `embedded-graphics` lines straight through to the
//! display; `begin_batch`/`end_batch` buffer nothing.

use criterion::{criterion_group, criterion_main, Criterion};
use embedded_charts::render::{OLEDRenderer, OptimizedRenderer, TFTRenderer};
use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
};
use std::hint::black_box;

fn bench_oled_renderer(c: &mut Criterion) {
    c.bench_function("oled_renderer_50_vertical_lines", |b| {
        b.iter(|| {
            let mut display = MockDisplay::<BinaryColor>::new();
            display.set_allow_overdraw(true);
            let mut renderer = OLEDRenderer::new(display);

            renderer.begin_batch();
            // Draw 50 vertical lines
            for x in 0..50 {
                renderer
                    .draw_line_optimized(Point::new(x, 0), Point::new(x, 63), BinaryColor::On, 1)
                    .ok();
            }
            renderer.end_batch();
            black_box(renderer);
        });
    });
}

fn bench_tft_renderer(c: &mut Criterion) {
    c.bench_function("tft_renderer_50_horizontal_lines", |b| {
        b.iter(|| {
            let mut display = MockDisplay::<Rgb565>::new();
            display.set_allow_overdraw(true);
            let mut renderer = TFTRenderer::new(display);

            renderer.begin_batch();
            // Draw 50 horizontal lines
            for y in 0..50 {
                renderer
                    .draw_line_optimized(Point::new(0, y), Point::new(63, y), Rgb565::BLUE, 1)
                    .ok();
            }
            renderer.end_batch();
            black_box(renderer);
        });
    });
}

criterion_group! {
    name = simple_display_benches;
    config = Criterion::default()
        .sample_size(20);
    targets =
        bench_oled_renderer,
        bench_tft_renderer
}

criterion_main!(simple_display_benches);
