//! Benchmarks of the display renderers and of a line chart draw
//!
//! Each benchmark times one workload on an in-memory `MockDisplay`; none of
//! them is a comparison between implementations, and no display is refreshed.
//! The time includes creating the display.
//!
//! The renderers in `render` draw straight through to the display with
//! `embedded-graphics` primitives, and `begin_batch`/`end_batch` buffer nothing.

use criterion::{criterion_group, criterion_main, Criterion};
use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    render::{EPaperRenderer, OLEDRenderer, OptimizedRenderer, TFTRenderer},
};
use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};
use std::hint::black_box;

/// Create test data
fn create_test_data(size: usize) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for i in 0..size.min(256) {
        let x = (i as f32 * 0.5).min(60.0); // Keep within MockDisplay bounds
        let y = ((i as f32 * 0.1).sin() * 20.0 + 30.0).clamp(0.0, 60.0);
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

/// Benchmark the OLED renderer
fn bench_oled_renderer(c: &mut Criterion) {
    let mut group = c.benchmark_group("oled_renderer");

    group.bench_function("10_vertical_lines", |b| {
        b.iter(|| {
            let mut display = MockDisplay::<BinaryColor>::new();
            display.set_allow_overdraw(true);
            let mut renderer = OLEDRenderer::new(display);

            renderer.begin_batch();
            for x in 10..20 {
                renderer
                    .draw_line_optimized(
                        Point::new(x * 3, 10),
                        Point::new(x * 3, 50),
                        BinaryColor::On,
                        1,
                    )
                    .ok();
            }
            renderer.end_batch();
            black_box(renderer);
        });
    });

    group.finish();
}

/// Benchmark the TFT renderer
fn bench_tft_renderer(c: &mut Criterion) {
    let mut group = c.benchmark_group("tft_renderer");

    let data = create_test_data(100);

    // 99 short segments between consecutive data points, in pixel coordinates
    group.bench_function("99_segments_stroke_2", |b| {
        b.iter(|| {
            let mut display = MockDisplay::<Rgb565>::new();
            display.set_allow_overdraw(true);
            let mut renderer = TFTRenderer::new(display);

            renderer.begin_batch();
            for pair in black_box(data.as_slice()).windows(2) {
                renderer
                    .draw_line_optimized(
                        Point::new(pair[0].x as i32, pair[0].y as i32),
                        Point::new(pair[1].x as i32, pair[1].y as i32),
                        Rgb565::BLUE,
                        2,
                    )
                    .ok();
            }
            renderer.end_batch();
            black_box(renderer);
        });
    });

    // Common in bar charts
    group.bench_function("12_horizontal_lines", |b| {
        b.iter(|| {
            let mut display = MockDisplay::<Rgb565>::new();
            display.set_allow_overdraw(true);
            let mut renderer = TFTRenderer::new(display);

            renderer.begin_batch();
            for y in (0..60).step_by(5) {
                renderer
                    .draw_line_optimized(Point::new(5, y), Point::new(60, y), Rgb565::RED, 1)
                    .ok();
            }
            renderer.end_batch();
            black_box(renderer);
        });
    });

    group.finish();
}

/// Benchmark the E-Paper renderer
fn bench_epaper_renderer(c: &mut Criterion) {
    let mut group = c.benchmark_group("epaper_renderer");

    // Two filled rectangles in one batch, which tracks the touched region
    group.bench_function("2_filled_rects_20x20", |b| {
        b.iter(|| {
            let mut display = MockDisplay::<BinaryColor>::new();
            display.set_allow_overdraw(true);
            let mut renderer = EPaperRenderer::new(display);

            renderer.begin_batch();
            renderer
                .draw_filled_rect_optimized(
                    Rectangle::new(Point::new(10, 10), Size::new(20, 20)),
                    BinaryColor::On,
                )
                .ok();
            renderer
                .draw_filled_rect_optimized(
                    Rectangle::new(Point::new(35, 35), Size::new(20, 20)),
                    BinaryColor::Off,
                )
                .ok();
            renderer.end_batch();

            black_box(renderer);
        });
    });

    group.finish();
}

/// Benchmark a line chart draw
fn bench_line_chart(c: &mut Criterion) {
    let mut group = c.benchmark_group("line_chart_mock_display");

    let data = create_test_data(200);
    let config = ChartConfig::<Rgb565>::default();
    let viewport = Rectangle::new(Point::new(5, 5), Size::new(54, 54));
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .build()
        .unwrap();

    group.bench_function("draw_200_points_width_2", |b| {
        b.iter(|| {
            let mut display = MockDisplay::<Rgb565>::new();
            display.set_allow_out_of_bounds_drawing(true);
            display.set_allow_overdraw(true);
            chart
                .draw(
                    black_box(&data),
                    black_box(&config),
                    black_box(viewport),
                    &mut display,
                )
                .unwrap();
            black_box(&display);
        });
    });

    group.finish();
}

criterion_group! {
    name = display_optimization_benches;
    config = Criterion::default()
        .sample_size(50)
        .measurement_time(std::time::Duration::from_secs(5));
    targets =
        bench_oled_renderer,
        bench_tft_renderer,
        bench_epaper_renderer,
        bench_line_chart
}

criterion_main!(display_optimization_benches);
