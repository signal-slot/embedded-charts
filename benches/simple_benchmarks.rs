//! Simple performance benchmarks for embedded-charts
//!
//! Basic benchmarks to establish performance baseline

use criterion::{criterion_group, criterion_main, Bencher, Criterion};
use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        BarChart, BarOrientation, BarWidth, LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries, DataPoint},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::hint::black_box;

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

/// Create test data
fn create_test_data(size: usize) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for i in 0..size.min(256) {
        let x = (i as f32 / size as f32) * 50.0;
        let y = (x * 0.1).sin() * 20.0 + 30.0;
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

/// Benchmark line chart rendering
fn bench_line_chart(c: &mut Criterion) {
    c.bench_function("line_chart_render", |b| {
        let data = create_test_data(100);
        let config = ChartConfig::<Rgb565>::default();
        let viewport = Rectangle::new(Point::zero(), TFT);

        let chart = LineChart::builder()
            .line_color(Rgb565::BLUE)
            .line_width(2)
            .build()
            .unwrap();

        bench_draw(b, TFT, |display| {
            chart
                .draw(
                    black_box(&data),
                    black_box(&config),
                    black_box(viewport),
                    display,
                )
                .unwrap();
        });
    });
}

/// Benchmark bar chart rendering
fn bench_bar_chart(c: &mut Criterion) {
    c.bench_function("bar_chart_render", |b| {
        let data = create_test_data(20);
        let config = ChartConfig::<Rgb565>::default();
        let viewport = Rectangle::new(Point::zero(), TFT);

        let chart = BarChart::builder()
            .orientation(BarOrientation::Vertical)
            .bar_width(BarWidth::Fixed(10))
            .colors(&[Rgb565::BLUE])
            .build()
            .unwrap();

        bench_draw(b, TFT, |display| {
            chart
                .draw(
                    black_box(&data),
                    black_box(&config),
                    black_box(viewport),
                    display,
                )
                .unwrap();
        });
    });
}

/// Benchmark data series operations
fn bench_data_operations(c: &mut Criterion) {
    c.bench_function("data_series_push", |b| {
        b.iter(|| {
            let mut series = StaticDataSeries::<Point2D, 256>::new();
            for i in 0..100 {
                series.push(Point2D::new(i as f32, (i * 2) as f32)).unwrap();
            }
            black_box(series);
        });
    });

    c.bench_function("data_series_iteration", |b| {
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..100 {
            series.push(Point2D::new(i as f32, (i * 2) as f32)).unwrap();
        }

        b.iter(|| {
            let sum: f32 = series.iter().map(|p| p.x() + p.y()).sum();
            black_box(sum);
        });
    });

    c.bench_function("data_series_bounds", |b| {
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        for i in 0..100 {
            let x = i as f32;
            let y = (x * 0.1).sin() * 50.0 + 50.0;
            series.push(Point2D::new(x, y)).unwrap();
        }

        b.iter(|| {
            let bounds = series.bounds().unwrap();
            black_box(bounds);
        });
    });
}

/// Benchmark interpolation
#[cfg(feature = "smooth-curves")]
fn bench_interpolation(c: &mut Criterion) {
    use embedded_charts::math::interpolation::{
        CurveInterpolator, InterpolationConfig, InterpolationType,
    };

    c.bench_function("cubic_spline_interpolation", |b| {
        let points = vec![
            Point2D::new(0.0, 10.0),
            Point2D::new(1.0, 20.0),
            Point2D::new(2.0, 5.0),
            Point2D::new(3.0, 25.0),
            Point2D::new(4.0, 15.0),
        ];

        let config = InterpolationConfig::new(InterpolationType::CubicSpline)
            .with_subdivisions(10)
            .with_tension(0.5)
            .with_closed(false);

        b.iter(|| {
            let interpolated = CurveInterpolator::interpolate(&points, &config).unwrap();
            black_box(interpolated);
        });
    });
}

#[cfg(feature = "smooth-curves")]
criterion_group!(
    benches,
    bench_line_chart,
    bench_bar_chart,
    bench_data_operations,
    bench_interpolation
);

#[cfg(not(feature = "smooth-curves"))]
criterion_group!(
    benches,
    bench_line_chart,
    bench_bar_chart,
    bench_data_operations
);

criterion_main!(benches);
