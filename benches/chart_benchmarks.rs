//! Comprehensive benchmarking suite for embedded-charts
//!
//! This benchmark suite measures performance across different chart types,
//! data sizes, and rendering scenarios to track optimization progress.

use criterion::{criterion_group, criterion_main, Bencher, BenchmarkId, Criterion};
use embedded_charts::animation::{ChartAnimator, EasingFunction};
#[cfg(feature = "gauge")]
use embedded_charts::chart::{GaugeChart, GaugeType};
#[cfg(feature = "scatter")]
use embedded_charts::chart::{PointShape, ScatterChart};
use embedded_charts::data::series::MultiSeries;
#[cfg(feature = "animations")]
use embedded_charts::data::series::SlidingWindowSeries;
use embedded_charts::layout::Viewport;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::{BinaryColor, Gray8, Rgb565};
use embedded_graphics::prelude::*;
use std::hint::black_box;

const OLED: Size = Size::new(128, 64);
const EPAPER: Size = Size::new(200, 200);
const TFT: Size = Size::new(320, 240);

/// Heap frame buffer. A pixel is `None` until something is drawn there, so a
/// draw that lands nowhere on the display can be told apart from a real one.
struct FrameBuffer<C> {
    size: Size,
    px: std::vec::Vec<Option<C>>,
}

impl<C: PixelColor> OriginDimensions for FrameBuffer<C> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<C: PixelColor> DrawTarget for FrameBuffer<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, c) in pixels {
            if self.bounding_box().contains(p) {
                let i = (p.y as u32 * self.size.width + p.x as u32) as usize;
                self.px[i] = Some(c);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: C) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        if area.is_zero_sized() {
            return Ok(());
        }
        let x0 = area.top_left.x as usize;
        let x1 = x0 + area.size.width as usize;
        for y in area.rows() {
            let row = y as usize * self.size.width as usize;
            self.px[row + x0..row + x1].fill(Some(color));
        }
        Ok(())
    }
}

/// Draws once into a blank `size` frame buffer and panics if no pixel of the
/// display was written. Returns the buffer.
fn checked_draw<C: PixelColor>(
    size: Size,
    draw: &mut impl FnMut(&mut FrameBuffer<C>),
) -> FrameBuffer<C> {
    let mut display = FrameBuffer {
        size,
        px: std::vec![None; (size.width * size.height) as usize],
    };
    draw(&mut display);
    assert!(
        display.px.iter().any(Option::is_some),
        "the benchmark draws nothing on the display"
    );
    display
}

/// Checks `draw` with [`checked_draw`], then times it on the same buffer.
fn bench_draw<C: PixelColor>(
    b: &mut Bencher,
    size: Size,
    mut draw: impl FnMut(&mut FrameBuffer<C>),
) {
    let mut display = checked_draw(size, &mut draw);
    b.iter(|| {
        draw(&mut display);
        black_box(&display);
    });
}

/// Generate test data of specified size for line charts
fn generate_line_data(size: usize) -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();
    for i in 0..size.min(256) {
        let x = i as f32;
        let y = (x * 0.1).sin() * 50.0 + 100.0;
        series.push(Point2D::new(x, y)).unwrap();
    }
    series
}

/// Generate test data of specified size for other charts
fn generate_test_data(size: usize) -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();
    for i in 0..size.min(256) {
        let x = i as f32;
        let y = (x * 0.1).sin() * 50.0 + 100.0;
        series.push(Point2D::new(x, y)).unwrap();
    }
    series
}

/// Benchmark line chart rendering with different data sizes
fn bench_line_chart_rendering(c: &mut Criterion) {
    let mut group = c.benchmark_group("line_chart_rendering");

    for size in &[10, 50, 256] {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let data = generate_line_data(size);
            let chart = LineChart::builder()
                .line_color(Rgb565::BLUE)
                .line_width(2)
                .build()
                .unwrap();

            let viewport = Rectangle::new(Point::new(80, 80), Size::new(160, 80));
            bench_draw(b, TFT, |display| {
                chart
                    .draw(&data, &ChartConfig::default(), viewport, display)
                    .unwrap();
            });
        });
    }

    group.finish();
}

/// Benchmark smooth curve rendering with different subdivision levels
fn bench_curve_rendering(c: &mut Criterion) {
    let mut group = c.benchmark_group("curve_rendering");
    // The curve holds at most 256 points: 15 segments * 16 subdivisions + 1 = 241.
    let data = generate_line_data(16);

    for subdivisions in &[2, 4, 8, 16] {
        group.bench_with_input(
            BenchmarkId::from_parameter(subdivisions),
            subdivisions,
            |b, &subdivisions| {
                let chart = CurveChart::builder()
                    .line_color(Rgb565::RED)
                    .interpolation_type(InterpolationType::CubicSpline)
                    .subdivisions(subdivisions)
                    .build()
                    .unwrap();

                let viewport = Rectangle::new(Point::new(80, 80), Size::new(160, 80));
                bench_draw(b, TFT, |display| {
                    chart
                        .draw(&data, &ChartConfig::default(), viewport, display)
                        .unwrap();
                });
            },
        );
    }

    group.finish();
}

/// Benchmark bar chart rendering against the number of bars
///
/// Narrow fixed-width bars in a display-wide viewport, so that all 100 bars
/// fit: `BarWidth::Auto` keeps bars at least 5 pixels wide and leaves out those
/// that do not fit.
fn bench_bar_chart_rendering(c: &mut Criterion) {
    const BAR_WIDTH: u32 = 2;
    let mut group = c.benchmark_group("bar_chart_bar_count");

    let config: ChartConfig<Rgb565> = ChartConfig::default();
    let chart: BarChart<Rgb565> = BarChart::builder()
        .bar_width(BarWidth::Fixed(BAR_WIDTH))
        .spacing(1)
        .build()
        .unwrap();
    let viewport = Rectangle::new(Point::new(0, 80), Size::new(TFT.width, 80));

    for size in &[5, 10, 20, 50, 100] {
        let data = generate_test_data(*size);
        let mut draw = |display: &mut FrameBuffer<Rgb565>| {
            chart.draw(&data, &config, viewport, display).unwrap();
        };
        assert_bar_count(
            &checked_draw(TFT, &mut draw),
            config.margins.apply_to(viewport),
            BAR_WIDTH,
            *size,
        );

        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, _| {
            bench_draw(b, TFT, &mut draw);
        });
    }

    group.finish();
}

/// Panics unless `display` shows `expected` separate vertical bars, each
/// `width` pixels wide. Every bar is at least one pixel high and stands on the
/// bottom row of `plot`, so the painted runs of that row are the bars.
fn assert_bar_count(display: &FrameBuffer<Rgb565>, plot: Rectangle, width: u32, expected: usize) {
    let bottom = plot.bottom_right().expect("the plot area is empty").y as usize;
    let start = bottom * display.size.width as usize;
    let row = &display.px[start..start + display.size.width as usize];
    let runs: std::vec::Vec<usize> = row
        .split(Option::is_none)
        .map(<[_]>::len)
        .filter(|&len| len > 0)
        .collect();
    assert!(
        runs.len() == expected && runs.iter().all(|&len| len == width as usize),
        "bar benchmark: expected {expected} bars {width} px wide, drawn widths are {runs:?}"
    );
}

/// DrawTarget that only counts calls, to show draw-call counts in bench output.
#[cfg(feature = "pie")]
#[derive(Default)]
struct CountingTarget {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_contiguous_calls: usize,
    fill_solid_calls: usize,
}

#[cfg(feature = "pie")]
impl OriginDimensions for CountingTarget {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

#[cfg(feature = "pie")]
impl DrawTarget for CountingTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.draw_iter_calls += 1;
        self.draw_iter_pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, _area: &Rectangle, _colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.fill_contiguous_calls += 1;
        Ok(())
    }

    fn fill_solid(&mut self, _area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        self.fill_solid_calls += 1;
        Ok(())
    }
}

/// Benchmark pie chart rendering
fn bench_pie_chart_rendering(c: &mut Criterion) {
    #[cfg(feature = "pie")]
    {
        // Report draw-call counts once, before timing.
        {
            let data = generate_test_data(5);
            let chart: PieChart<Rgb565> = PieChart::builder().radius(50).build().unwrap();
            let mut t = CountingTarget::default();
            let viewport = Rectangle::new(Point::new(80, 80), Size::new(160, 80));
            chart
                .draw(&data, &ChartConfig::default(), viewport, &mut t)
                .unwrap();
            eprintln!(
                "pie draw calls (5 slices, radius 50): draw_iter calls={} pixels={}, fill_contiguous calls={}, fill_solid calls={}",
                t.draw_iter_calls, t.draw_iter_pixels, t.fill_contiguous_calls, t.fill_solid_calls
            );
        }

        let mut group = c.benchmark_group("pie_chart_rendering");

        for slices in &[3, 5, 8, 12, 16] {
            group.bench_with_input(BenchmarkId::from_parameter(slices), slices, |b, &slices| {
                let data = generate_test_data(slices);
                let chart: PieChart<Rgb565> = PieChart::builder().radius(100).build().unwrap();

                let viewport = Rectangle::new(Point::new(80, 80), Size::new(160, 80));
                bench_draw(b, TFT, |display| {
                    chart
                        .draw(&data, &ChartConfig::default(), viewport, display)
                        .unwrap();
                });
            });
        }

        group.finish();
    }
    #[cfg(not(feature = "pie"))]
    {
        let _ = c; // Suppress unused warning
    }
}

/// Benchmark scatter chart rendering
fn bench_scatter_chart_rendering(c: &mut Criterion) {
    #[cfg(feature = "scatter")]
    {
        let mut group = c.benchmark_group("scatter_chart_rendering");

        for size in &[20, 50, 100, 200, 256] {
            group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
                let data = generate_test_data(size);
                let chart: ScatterChart<Rgb565> = ScatterChart::builder()
                    .point_size(4)
                    .point_shape(PointShape::Circle)
                    .build()
                    .unwrap();

                let viewport = Rectangle::new(Point::new(80, 80), Size::new(160, 80));
                bench_draw(b, TFT, |display| {
                    chart
                        .draw(&data, &ChartConfig::default(), viewport, display)
                        .unwrap();
                });
            });
        }

        group.finish();
    }
    #[cfg(not(feature = "scatter"))]
    {
        let _ = c; // Suppress unused warning
    }
}

/// Benchmark gauge chart rendering
fn bench_gauge_chart_rendering(c: &mut Criterion) {
    #[cfg(feature = "gauge")]
    {
        let mut group = c.benchmark_group("gauge_chart_rendering");

        let chart: GaugeChart<Rgb565> = GaugeChart::builder()
            .radius(80)
            .gauge_type(GaugeType::ThreeQuarter)
            .build()
            .unwrap();

        group.bench_function("single_gauge", |b| {
            let mut gauge_data = StaticDataSeries::<Point2D, 1>::new();
            gauge_data.push(Point2D::new(0.0, 75.0)).unwrap();

            let viewport = Rectangle::new(Point::new(80, 80), Size::new(120, 120));
            bench_draw(b, TFT, |display| {
                chart
                    .draw(&gauge_data, &ChartConfig::default(), viewport, display)
                    .unwrap();
            });
        });

        group.finish();
    }
    #[cfg(not(feature = "gauge"))]
    {
        let _ = c; // Suppress unused warning
    }
}

/// Benchmark animation frame updates
fn bench_animation_updates(c: &mut Criterion) {
    let mut group = c.benchmark_group("animation_updates");

    // One frame of a transition between two 50-point series.
    let animator = ChartAnimator::new(
        generate_test_data(50),
        generate_random_data(50, 50.0, 150.0),
        EasingFunction::EaseInOut,
    );

    group.bench_function("series_step_50_points", |b| {
        let mut frame = StaticDataSeries::new();
        b.iter(|| {
            assert!(animator.value_into(black_box(50), &mut frame));
            black_box(&frame);
        });
    });

    group.finish();
}

/// Benchmark memory allocation patterns
fn bench_memory_patterns(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_patterns");

    // Benchmark data series operations
    group.bench_function("series_push_1024", |b| {
        b.iter(|| {
            let mut series = StaticDataSeries::<Point2D, 1024>::new();
            for i in 0..1024 {
                series.push(Point2D::new(i as f32, i as f32)).unwrap();
            }
            black_box(series);
        });
    });

    group.bench_function("series_clear_refill", |b| {
        let mut series = generate_test_data(256);
        b.iter(|| {
            series.clear();
            for i in 0..256 {
                series.push(Point2D::new(i as f32, i as f32)).unwrap();
            }
            black_box(&series);
        });
    });

    group.finish();
}

/// Benchmark coordinate transformation
fn bench_coordinate_transform(c: &mut Criterion) {
    let mut group = c.benchmark_group("coordinate_transform");

    let data_bounds = Rectangle::new(Point::new(-100, -100), Size::new(200, 200));
    let viewport = Viewport::new(Rectangle::new(Point::new(80, 80), Size::new(160, 80)));

    group.bench_function("transform_point", |b| {
        let point = Point::new(50, 50);
        b.iter(|| black_box(viewport).transform_point(black_box(point), black_box(data_bounds)));
    });

    group.bench_function("transform_batch_100", |b| {
        let points: std::vec::Vec<Point> = (0..100)
            .map(|i| Point::new(i - 50, (i * 7) % 100 - 50))
            .collect();

        b.iter(|| {
            let transformed: std::vec::Vec<Point> = black_box(&points)
                .iter()
                .map(|p| black_box(viewport).transform_point(*p, black_box(data_bounds)))
                .collect();
            black_box(transformed);
        });
    });

    group.finish();
}

#[cfg(feature = "smooth-curves")]
mod interp {
    use criterion::{BenchmarkId, Criterion, Throughput};
    use embedded_charts::{
        data::point::Point2D,
        math::interpolation::{CurveInterpolator, InterpolationConfig, InterpolationType},
    };
    use std::hint::black_box;

    /// Create test points for interpolation
    fn create_test_points(size: usize) -> Vec<Point2D> {
        (0..size)
            .map(|i| {
                let x = i as f32;
                let y = (x * 0.2).sin() * 30.0 + 50.0 + (x * 0.05).cos() * 10.0;
                Point2D::new(x, y)
            })
            .collect()
    }

    /// Benchmark different interpolation types
    pub fn bench_interpolation_types(c: &mut Criterion) {
        let mut group = c.benchmark_group("interpolation_types");
        let points = create_test_points(10);

        // Linear interpolation
        group.bench_function("linear", |b| {
            let config = InterpolationConfig::new(InterpolationType::Linear)
                .with_subdivisions(10)
                .with_tension(0.5)
                .with_closed(false);

            b.iter(|| {
                let interpolated = CurveInterpolator::interpolate(&points, &config).unwrap();
                black_box(interpolated);
            });
        });

        // Cubic spline interpolation
        group.bench_function("cubic_spline", |b| {
            let config = InterpolationConfig::new(InterpolationType::CubicSpline)
                .with_subdivisions(10)
                .with_tension(0.5)
                .with_closed(false);

            b.iter(|| {
                let interpolated = CurveInterpolator::interpolate(&points, &config).unwrap();
                black_box(interpolated);
            });
        });

        // Catmull-Rom interpolation
        group.bench_function("catmull_rom", |b| {
            let config = InterpolationConfig::new(InterpolationType::CatmullRom)
                .with_subdivisions(10)
                .with_tension(0.5)
                .with_closed(false);

            b.iter(|| {
                let interpolated = CurveInterpolator::interpolate(&points, &config).unwrap();
                black_box(interpolated);
            });
        });

        // Bezier interpolation
        group.bench_function("bezier", |b| {
            let config = InterpolationConfig::new(InterpolationType::Bezier)
                .with_subdivisions(10)
                .with_tension(0.5)
                .with_closed(false);

            b.iter(|| {
                let interpolated = CurveInterpolator::interpolate(&points, &config).unwrap();
                black_box(interpolated);
            });
        });

        group.finish();
    }

    /// Benchmark scaling with input size
    pub fn bench_input_size_scaling(c: &mut Criterion) {
        let mut group = c.benchmark_group("input_size_scaling");
        let config = InterpolationConfig::new(InterpolationType::CubicSpline)
            .with_subdivisions(10)
            .with_tension(0.5)
            .with_closed(false);

        // 10 points is `interpolation_types/cubic_spline`.
        for size in [5, 20, 50] {
            group.throughput(Throughput::Elements(size as u64));
            group.bench_with_input(BenchmarkId::from_parameter(size), &size, |b, &size| {
                let points = create_test_points(size);

                b.iter(|| {
                    let interpolated = CurveInterpolator::interpolate(&points, &config).unwrap();
                    black_box(interpolated);
                });
            });
        }

        group.finish();
    }
}

/// Benchmark MultiSeries operations
fn bench_multi_series(c: &mut Criterion) {
    let mut group = c.benchmark_group("multi_series");

    // Adding series
    group.bench_function("add_series", |b| {
        b.iter(|| {
            let mut multi = MultiSeries::<Point2D, 8, 256>::new();
            for series_idx in 0..4 {
                let mut series = StaticDataSeries::<Point2D, 256>::new();
                for i in 0..50 {
                    series
                        .push(Point2D::new(i as f32, (i + series_idx * 10) as f32))
                        .unwrap();
                }
                multi.add_series(series).unwrap();
            }
            black_box(multi);
        });
    });

    // Combined bounds calculation
    group.bench_function("combined_bounds", |b| {
        let mut multi = MultiSeries::<Point2D, 8, 256>::new();
        for series_idx in 0..4 {
            let mut series = StaticDataSeries::<Point2D, 256>::new();
            for i in 0..100 {
                series
                    .push(Point2D::new(i as f32, (i + series_idx * 20) as f32))
                    .unwrap();
            }
            multi.add_series(series).unwrap();
        }

        b.iter(|| {
            let bounds = multi.combined_bounds().unwrap();
            black_box(bounds);
        });
    });

    // Iteration over all series
    group.bench_function("iterate_all_series", |b| {
        let mut multi = MultiSeries::<Point2D, 8, 256>::new();
        for series_idx in 0..4 {
            let mut series = StaticDataSeries::<Point2D, 256>::new();
            for i in 0..50 {
                series
                    .push(Point2D::new(i as f32, (i + series_idx * 10) as f32))
                    .unwrap();
            }
            multi.add_series(series).unwrap();
        }

        b.iter(|| {
            let sum: f32 = multi
                .iter_series()
                .flat_map(|series| series.iter_ref())
                .map(|p| p.x() + p.y())
                .sum();
            black_box(sum);
        });
    });

    group.finish();
}

#[cfg(feature = "animations")]
fn bench_sliding_window(c: &mut Criterion) {
    let mut group = c.benchmark_group("sliding_window");

    // Push and slide operations
    group.bench_function("push_with_slide", |b| {
        let mut window = SlidingWindowSeries::<Point2D, 100>::new();
        for i in 0..100 {
            window.push(Point2D::new(i as f32, i as f32));
        }

        b.iter(|| {
            // Push new point, sliding out the oldest
            window.push(Point2D::new(101.0, 101.0));
            black_box(&window);
        });
    });

    // Window iteration
    group.bench_function("iterate_window", |b| {
        let mut window = SlidingWindowSeries::<Point2D, 100>::new();
        for i in 0..100 {
            window.push(Point2D::new(i as f32, i as f32));
        }

        b.iter(|| {
            let sum: f32 = window.iter().map(|p| p.x() + p.y()).sum();
            black_box(sum);
        });
    });

    // Note: SlidingWindowSeries doesn't have a bounds() method
    // This would need to be calculated manually by iterating through the window

    group.finish();
}

// ---- Platform scenarios (merged from the former platform_benchmarks target) ----

/// Simulate different display types and their rendering characteristics
mod display_profiles {
    use super::*;

    /// OLED display profile (128x64, monochrome)
    pub fn bench_oled_rendering(c: &mut Criterion) {
        let mut group = c.benchmark_group("oled_display");

        let data = generate_platform_sine_data(32);
        let chart = LineChart::builder()
            .line_color(BinaryColor::On)
            .line_width(1)
            .build()
            .unwrap();

        group.bench_function("128x64_monochrome", |b| {
            let viewport = Rectangle::new(Point::zero(), OLED);
            bench_draw(b, OLED, |display| {
                chart
                    .draw(&data, &ChartConfig::default(), viewport, display)
                    .unwrap();
            });
        });

        group.finish();
    }

    /// E-Paper display profile (200x200, grayscale)
    pub fn bench_epaper_rendering(c: &mut Criterion) {
        let mut group = c.benchmark_group("epaper_display");

        let data = generate_platform_sine_data(50);
        let chart = LineChart::builder()
            .line_color(Gray8::new(0))
            .line_width(2)
            .build()
            .unwrap();

        group.bench_function("200x200_grayscale", |b| {
            let viewport = Rectangle::new(Point::new(80, 80), Size::new(120, 120));
            bench_draw(b, EPAPER, |display| {
                chart
                    .draw(&data, &ChartConfig::default(), viewport, display)
                    .unwrap();
            });
        });

        group.finish();
    }

    /// TFT display profile (320x240, RGB565)
    pub fn bench_tft_rendering(c: &mut Criterion) {
        let mut group = c.benchmark_group("tft_display");

        let data = generate_platform_sine_data(100);
        let chart = LineChart::builder()
            .line_color(Rgb565::BLUE)
            .line_width(2)
            .build()
            .unwrap();

        group.bench_function("320x240_rgb565", |b| {
            let viewport = Rectangle::new(Point::new(80, 80), Size::new(160, 80));
            bench_draw(b, TFT, |display| {
                chart
                    .draw(&data, &ChartConfig::default(), viewport, display)
                    .unwrap();
            });
        });

        group.finish();
    }
}

/// Memory-constrained scenarios
fn bench_memory_constrained(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_constrained");

    // A small monochrome line chart
    group.bench_function("line_chart_32_points", |b| {
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..32 {
            data.push(Point2D::new(i as f32, (i as f32).sin() * 10.0))
                .unwrap();
        }

        let chart = LineChart::builder()
            .line_color(BinaryColor::On)
            .line_width(1)
            .build()
            .unwrap();

        let viewport = Rectangle::new(Point::new(80, 80), Size::new(48, 24));
        bench_draw(b, TFT, |display| {
            chart
                .draw(&data, &ChartConfig::default(), viewport, display)
                .unwrap();
        });
    });

    // Two series drawn over each other
    group.bench_function("two_line_charts_64_points", |b| {
        let mut series1 = StaticDataSeries::<Point2D, 256>::new();
        let mut series2 = StaticDataSeries::<Point2D, 256>::new();

        for i in 0..64 {
            series1
                .push(Point2D::new(i as f32, (i as f32 * 0.1).sin() * 20.0))
                .unwrap();
            series2
                .push(Point2D::new(i as f32, (i as f32 * 0.1).cos() * 20.0))
                .unwrap();
        }

        let viewport = Rectangle::new(Point::new(80, 80), Size::new(100, 60));
        let draw_one = |series: &StaticDataSeries<Point2D, 256>, display: &mut FrameBuffer<_>| {
            let chart = LineChart::builder()
                .line_color(Rgb565::BLUE)
                .build()
                .unwrap();
            chart
                .draw(series, &ChartConfig::default(), viewport, display)
                .unwrap();
        };
        // Each chart on its own buffer, so one cannot hide the other drawing nothing.
        for series in [&series1, &series2] {
            checked_draw(TFT, &mut |display| draw_one(series, display));
        }

        bench_draw(b, TFT, |display| {
            draw_one(&series1, display);
            draw_one(&series2, display);
        });
    });

    group.finish();
}

/// Real-time streaming scenarios
fn bench_streaming_scenarios(c: &mut Criterion) {
    let mut group = c.benchmark_group("streaming");

    // Simulate ECG-like data streaming
    group.bench_function("ecg_streaming_update", |b| {
        let mut buffer = StaticDataSeries::<Point2D, 256>::new();

        // Pre-fill with data
        for i in 0..256 {
            let value = generate_ecg_sample(i);
            buffer.push(Point2D::new(i as f32, value)).unwrap();
        }

        let chart = LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(1)
            .build()
            .unwrap();

        let mut sample_index = 256;

        let viewport = Rectangle::new(Point::new(60, 60), Size::new(200, 120));

        bench_draw(b, TFT, |display| {
            // Simulate sliding window by clearing and refilling
            buffer.clear();
            for i in 0..256 {
                let idx = sample_index + i - 255;
                let value = generate_ecg_sample(idx);
                buffer.push(Point2D::new(idx as f32, value)).unwrap();
            }
            sample_index += 1;

            chart
                .draw(&buffer, &ChartConfig::default(), viewport, display)
                .unwrap();
        });
    });

    group.finish();
}

/// Dashboard rendering with multiple charts
fn bench_dashboard_rendering(c: &mut Criterion) {
    let mut group = c.benchmark_group("dashboard");

    group.bench_function("3_chart_dashboard", |b| {
        // Prepare data for 3 different charts (line, bar, pie)
        let line_data = generate_platform_sine_data(50);
        let bar_data = generate_random_data(10, 0.0, 100.0);
        let pie_data = generate_pie_data(5);

        let line_chart = LineChart::builder()
            .line_color(Rgb565::BLUE)
            .build()
            .unwrap();

        let bar_chart = BarChart::builder()
            .bar_width(BarWidth::Auto)
            .build()
            .unwrap();

        let pie_chart = PieChart::builder().radius(35).build().unwrap();

        // Three 160x80 sections stacked down the display
        let viewports = [
            Rectangle::new(Point::new(80, 0), Size::new(160, 80)),
            Rectangle::new(Point::new(80, 80), Size::new(160, 80)),
            Rectangle::new(Point::new(80, 160), Size::new(160, 80)),
        ];
        let draw_line = |display: &mut FrameBuffer<Rgb565>| {
            line_chart
                .draw(&line_data, &ChartConfig::default(), viewports[0], display)
                .unwrap();
        };
        let draw_bar = |display: &mut FrameBuffer<Rgb565>| {
            bar_chart
                .draw(&bar_data, &ChartConfig::default(), viewports[1], display)
                .unwrap();
        };
        let draw_pie = |display: &mut FrameBuffer<Rgb565>| {
            pie_chart
                .draw(&pie_data, &ChartConfig::default(), viewports[2], display)
                .unwrap();
        };
        // Each chart on its own buffer, so one cannot hide another drawing nothing.
        checked_draw(TFT, &mut { draw_line });
        checked_draw(TFT, &mut { draw_bar });
        checked_draw(TFT, &mut { draw_pie });

        bench_draw(b, TFT, |display| {
            draw_line(display);
            draw_bar(display);
            draw_pie(display);
        });
    });

    group.finish();
}

// Helper functions
fn generate_platform_sine_data(size: usize) -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();
    for i in 0..size.min(256) {
        let x = i as f32;
        let y = (x * 0.1).sin() * 50.0 + 100.0;
        series.push(Point2D::new(x, y)).unwrap();
    }
    series
}

fn generate_random_data(size: usize, min: f32, max: f32) -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();
    for i in 0..size.min(256) {
        let value = min + (max - min) * ((i * 37 + 11) % 100) as f32 / 100.0;
        series.push(Point2D::new(i as f32, value)).unwrap();
    }
    series
}

fn generate_pie_data(slices: usize) -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();
    let total = 100.0;
    let slice_value = total / slices as f32;

    for i in 0..slices.min(256) {
        series.push(Point2D::new(i as f32, slice_value)).unwrap();
    }
    series
}

fn generate_ecg_sample(index: usize) -> f32 {
    let t = (index % 100) as f32 / 100.0;
    if t < 0.1 {
        0.0
    } else if t < 0.15 {
        40.0 * (t - 0.1) / 0.05
    } else if t < 0.2 {
        40.0 - 80.0 * (t - 0.15) / 0.05
    } else if t < 0.25 {
        -40.0 + 50.0 * (t - 0.2) / 0.05
    } else if t < 0.3 {
        10.0 - 10.0 * (t - 0.25) / 0.05
    } else {
        0.0
    }
}

criterion_group!(
    benches,
    bench_line_chart_rendering,
    bench_curve_rendering,
    bench_bar_chart_rendering,
    bench_pie_chart_rendering,
    bench_scatter_chart_rendering,
    bench_gauge_chart_rendering,
    bench_animation_updates,
    bench_memory_patterns,
    bench_coordinate_transform,
    bench_multi_series,
    display_profiles::bench_oled_rendering,
    display_profiles::bench_epaper_rendering,
    display_profiles::bench_tft_rendering,
    bench_memory_constrained,
    bench_streaming_scenarios,
    bench_dashboard_rendering,
);

#[cfg(feature = "animations")]
criterion_group!(sliding_benches, bench_sliding_window);

#[cfg(feature = "smooth-curves")]
criterion_group!(
    interp_benches,
    interp::bench_interpolation_types,
    interp::bench_input_size_scaling
);

#[cfg(all(feature = "animations", feature = "smooth-curves"))]
criterion_main!(benches, sliding_benches, interp_benches);
#[cfg(all(feature = "animations", not(feature = "smooth-curves")))]
criterion_main!(benches, sliding_benches);
#[cfg(all(not(feature = "animations"), feature = "smooth-curves"))]
criterion_main!(benches, interp_benches);
#[cfg(not(any(feature = "animations", feature = "smooth-curves")))]
criterion_main!(benches);
