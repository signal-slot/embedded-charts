//! Benchmarks of the generic host fallback in `platform`
//!
//! On the host, `platform::GenericPlatform` is what these functions are; no
//! target-specific code is measured. `std_sqrt` and `std_sin` run the same
//! inputs through the standard library for reference.

use criterion::{criterion_group, criterion_main, Criterion};
use embedded_charts::data::Point2D;
use embedded_charts::platform::{self, PlatformOptimized};
use std::hint::black_box;

const GROUP: &str = "generic_host_fallback";

fn benchmark_sqrt(c: &mut Criterion) {
    let values: Vec<f32> = (1..100).map(|i| i as f32).collect();

    c.benchmark_group(GROUP).bench_function("fast_sqrt", |b| {
        b.iter(|| {
            for &val in &values {
                black_box(platform::GenericPlatform::fast_sqrt(black_box(val)));
            }
        })
    });

    c.bench_function("std_sqrt", |b| {
        b.iter(|| {
            for &val in &values {
                black_box(black_box(val).sqrt());
            }
        })
    });
}

fn benchmark_trig(c: &mut Criterion) {
    let angles: Vec<f32> = (0..360).map(|i| (i as f32).to_radians()).collect();

    c.benchmark_group(GROUP).bench_function("fast_sin", |b| {
        b.iter(|| {
            for &angle in &angles {
                black_box(platform::GenericPlatform::fast_sin(black_box(angle)));
            }
        })
    });

    c.bench_function("std_sin", |b| {
        b.iter(|| {
            for &angle in &angles {
                black_box(black_box(angle).sin());
            }
        })
    });
}

fn benchmark_line_drawing(c: &mut Criterion) {
    let start = Point2D { x: 0.0, y: 0.0 };
    let end = Point2D { x: 100.0, y: 75.0 };

    c.benchmark_group(GROUP)
        .bench_function("draw_line_100x75", |b| {
            b.iter(|| {
                platform::GenericPlatform::draw_line_optimized(
                    black_box(start),
                    black_box(end),
                    |x, y| {
                        black_box((x, y));
                    },
                );
            })
        });
}

fn benchmark_rect_filling(c: &mut Criterion) {
    let top_left = Point2D { x: 0.0, y: 0.0 };
    let mut group = c.benchmark_group(GROUP);

    for (name, side) in [("fill_rect_16x16", 16), ("fill_rect_64x64", 64)] {
        group.bench_function(name, |b| {
            b.iter(|| {
                platform::GenericPlatform::fill_rect_optimized(
                    black_box(top_left),
                    black_box(side),
                    black_box(side),
                    |x, y| {
                        black_box((x, y));
                    },
                );
            })
        });
    }

    group.finish();
}

criterion_group!(
    benches,
    benchmark_sqrt,
    benchmark_trig,
    benchmark_line_drawing,
    benchmark_rect_filling
);
criterion_main!(benches);
