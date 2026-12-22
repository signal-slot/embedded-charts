//! Memory footprint table and benchmarks of data handling
//!
//! Type sizes are compile-time constants, so they are not timed: they are
//! printed once, as a table, when the benchmark starts. The sizes are those of
//! the host the benchmark runs on (pointer-sized fields differ on a 32-bit
//! target) and they count the value itself, not the stack used to draw it.
//!
//! The timed benchmarks run library code on data: filling and pushing into
//! series, and aggregation.

use criterion::{criterion_group, criterion_main, Criterion};
#[cfg(feature = "gauge")]
use embedded_charts::chart::GaugeChart;
#[cfg(feature = "scatter")]
use embedded_charts::chart::ScatterChart;
use embedded_charts::data::aggregation::{AggregationConfig, AggregationStrategy, DataAggregation};
#[cfg(feature = "animations")]
use embedded_charts::data::SlidingWindowSeries;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::{BinaryColor, Rgb565};
use std::hint::black_box;
use std::mem::size_of;

fn row(name: &str, bytes: usize) {
    println!("  {name:<58} {bytes:>7}");
}

/// Print the size table. Takes a `Criterion` only so that it can be a target of
/// the group; it measures nothing.
fn print_size_table(_: &mut Criterion) {
    println!("\nSizes in bytes (size_of on this host)");

    println!("Charts:");
    row(
        "LineChart<BinaryColor>",
        size_of::<LineChart<BinaryColor>>(),
    );
    // Markers, area fill and title are fields of this one type, so turning
    // them on does not change its size.
    row("LineChart<Rgb565>", size_of::<LineChart<Rgb565>>());
    row("CurveChart<Rgb565>", size_of::<CurveChart<Rgb565>>());
    row("BarChart<Rgb565>", size_of::<BarChart<Rgb565>>());
    #[cfg(feature = "pie")]
    row("PieChart<Rgb565>", size_of::<PieChart<Rgb565>>());
    #[cfg(feature = "gauge")]
    row("GaugeChart<Rgb565>", size_of::<GaugeChart<Rgb565>>());
    #[cfg(feature = "scatter")]
    row("ScatterChart<Rgb565>", size_of::<ScatterChart<Rgb565>>());

    println!("Data:");
    row("Point2D", size_of::<Point2D>());
    row("DataBounds<f32, f32>", size_of::<DataBounds<f32, f32>>());
    row(
        "StaticDataSeries<Point2D, 32>",
        size_of::<StaticDataSeries<Point2D, 32>>(),
    );
    row(
        "StaticDataSeries<Point2D, 128>",
        size_of::<StaticDataSeries<Point2D, 128>>(),
    );
    row(
        "StaticDataSeries<Point2D, 256>",
        size_of::<StaticDataSeries<Point2D, 256>>(),
    );
    row(
        "StaticDataSeries<Point2D, 1024>",
        size_of::<StaticDataSeries<Point2D, 1024>>(),
    );
    #[cfg(feature = "animations")]
    row(
        "SlidingWindowSeries<Point2D, 256>",
        size_of::<SlidingWindowSeries<Point2D, 256>>(),
    );

    println!("Configuration:");
    row("ChartConfig<Rgb565>", size_of::<ChartConfig<Rgb565>>());
    row("Margins", size_of::<Margins>());

    println!("Data plus chart:");
    row(
        "StaticDataSeries<Point2D, 32> + LineChart<BinaryColor>",
        size_of::<StaticDataSeries<Point2D, 32>>() + size_of::<LineChart<BinaryColor>>(),
    );
    row(
        "StaticDataSeries<Point2D, 128> + LineChart<Rgb565>",
        size_of::<StaticDataSeries<Point2D, 128>>() + size_of::<LineChart<Rgb565>>(),
    );
    row(
        "3 x StaticDataSeries<Point2D, 256> + CurveChart<Rgb565>",
        3 * size_of::<StaticDataSeries<Point2D, 256>>() + size_of::<CurveChart<Rgb565>>(),
    );
    println!();
}

/// Push `N` points into an empty series.
fn fill_series<const N: usize>() -> StaticDataSeries<Point2D, N> {
    let mut series = StaticDataSeries::new();
    for i in 0..black_box(N) {
        let v = black_box(i as f32);
        series.push(Point2D::new(v, v)).unwrap();
    }
    series
}

/// Benchmark filling a series and, with `animations`, a full sliding window
fn bench_data_series(c: &mut Criterion) {
    let mut group = c.benchmark_group("data_series");

    group.bench_function("fill_32", |b| {
        b.iter(|| {
            black_box(&fill_series::<32>());
        });
    });

    group.bench_function("fill_256", |b| {
        b.iter(|| {
            black_box(&fill_series::<256>());
        });
    });

    // One whole turn of a full window: a single push is too short to time.
    #[cfg(feature = "animations")]
    group.bench_function("sliding_window_256_pushes_when_full", |b| {
        let mut window = SlidingWindowSeries::<Point2D, 256>::new();
        for i in 0..256 {
            window.push(Point2D::new(i as f32, i as f32));
        }

        b.iter(|| {
            for i in 0..256 {
                let v = black_box(i as f32);
                window.push(Point2D::new(v, v));
            }
            black_box(&window);
        });
    });

    group.finish();
}

/// Benchmark the library's aggregation
fn bench_aggregation(c: &mut Criterion) {
    let mut group = c.benchmark_group("aggregation");

    group.bench_function("mean_1024_points_target_128", |b| {
        let mut source = StaticDataSeries::<Point2D, 1024>::new();
        for i in 0..1024 {
            source
                .push(Point2D::new(i as f32, (i as f32 * 0.01).sin() * 100.0))
                .unwrap();
        }
        let config = AggregationConfig::new()
            .with_strategy(AggregationStrategy::Mean)
            .with_target_points(128);

        b.iter(|| {
            // Preserved endpoints come on top of the target, so the output
            // needs more than 128 slots.
            let aggregated: StaticDataSeries<Point2D, 256> =
                black_box(&source).aggregate(black_box(&config)).unwrap();
            black_box(&aggregated);
        });
    });

    group.finish();
}

criterion_group!(
    memory_benches,
    print_size_table,
    bench_data_series,
    bench_aggregation,
);

criterion_main!(memory_benches);
