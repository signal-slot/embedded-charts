//! Robustness (no-panic) tests for the line chart.
#![cfg(feature = "line")]

mod robustness_support;

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        line::LineChart,
        traits::{Chart, ChartBuilder, Margins},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use robustness_support::*;

fn draw_default(pts: &[Point2D], viewport: Rectangle) {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for p in pts {
        let _ = data.push(*p);
    }
    let c = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .margins(Margins::all(10))
        .build()
        .unwrap();
    let mut t = RecordingTarget::<Rgb565>::new();
    let _ = c.draw(&data, c.config(), viewport, &mut t);
}

/// `Margins::apply_to` overflowed `i32` for a viewport at the i32 limits.
#[test]
fn regression_viewport_at_i32_max_with_margins() {
    let pts = [Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0)];
    for (x, y) in [(i32::MAX, i32::MAX), (i32::MAX - 5, 0)] {
        draw_default(&pts, Rectangle::new(Point::new(x, y), Size::new(100, 100)));
    }
}

fn draw_with(
    pts: &[(f32, f32)],
    viewport: Rectangle,
    f: impl FnOnce(
        embedded_charts::chart::line::LineChartBuilder<Rgb565>,
    ) -> embedded_charts::chart::line::LineChartBuilder<Rgb565>,
) {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in pts {
        let _ = data.push(Point2D::new(*x, *y));
    }
    let c = f(LineChart::builder().line_color(Rgb565::BLUE))
        .build()
        .unwrap();
    let mut t = RecordingTarget::<Rgb565>::new();
    let _ = c.draw(&data, c.config(), viewport, &mut t);
}

fn vp() -> Rectangle {
    Rectangle::new(Point::new(0, 0), Size::new(200, 100))
}

/// Strokes wider than embedded-graphics can square in `i32` overflowed
/// (the builder clamps to 10, but `LineChartStyle::line_width` is public).
#[test]
fn regression_huge_line_width() {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for p in [(0.0, 0.0), (1.0, 1.0), (2.0, 0.5)] {
        data.push(Point2D::new(p.0, p.1)).unwrap();
    }
    for w in [255, 1000, 46_341, u32::MAX] {
        let mut c = LineChart::<Rgb565>::builder().build().unwrap();
        let mut style = c.style().clone();
        style.line_width = w;
        c.set_style(style);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = c.draw(
            &data,
            c.config(),
            Rectangle::new(Point::zero(), Size::new(600, 400)),
            &mut t,
        );
    }
}

/// Marker sizes near `u32::MAX` overflowed the marker corner arithmetic.
#[test]
fn regression_huge_marker() {
    use embedded_charts::chart::line::{MarkerShape, MarkerStyle};
    for shape in [
        MarkerShape::Circle,
        MarkerShape::Square,
        MarkerShape::Diamond,
        MarkerShape::Triangle,
    ] {
        draw_with(&[(0.0, 0.0), (1.0, 1.0)], vp(), |b| {
            b.with_markers(MarkerStyle {
                shape,
                size: u32::MAX,
                color: Rgb565::RED,
                visible: true,
            })
        });
    }
}

/// Margins larger than the viewport left a zero-sized plot area whose
/// baseline was above its top (`clamp` with min > max).
#[test]
fn regression_area_fill_with_margins_larger_than_viewport() {
    for (w, h) in [(0, 0), (1, 1), (100, 15), (100, 20), (100, 21), (15, 100)] {
        draw_with(
            &[(0.0, 0.0), (1.0, 1.0), (2.0, 3.0)],
            Rectangle::new(Point::zero(), Size::new(w, h)),
            |b| b.fill_area(Rgb565::GREEN),
        );
    }
}

/// Non-finite and `f32::MAX` data put screen points at the `i32` limits, and
/// the area fill walked every column between them.
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
#[test]
fn regression_extreme_data_area_fill() {
    let pts = [
        (f32::MIN, f32::MAX),
        (f32::MAX, f32::MIN),
        (f32::NAN, 1.0),
        (1.0, f32::INFINITY),
        (f32::NEG_INFINITY, 0.0),
    ];
    for smooth in [false, true] {
        for line_width in [1, 3] {
            draw_with(&pts, vp(), |b| {
                b.fill_area(Rgb565::GREEN)
                    .smooth(smooth)
                    .smooth_subdivisions(if smooth { u32::MAX } else { 4 })
                    .line_width(line_width)
            });
        }
        draw_with(&pts, vp(), |b| b.smooth(smooth).line_width(10));
        draw_with(&pts[..2], vp(), |b| b.smooth(smooth));
        // Fixed axes far from the data put points at the `i32` limits.
        draw_with(&[(1e30, 1e30), (-1e30, 5.0), (3.0, -1e30)], vp(), |b| {
            b.smooth(smooth)
                .with_x_axis(LinearAxis::new(
                    0.0,
                    10.0,
                    AxisOrientation::Horizontal,
                    AxisPosition::Bottom,
                ))
                .with_y_axis(LinearAxis::new(
                    0.0,
                    10.0,
                    AxisOrientation::Vertical,
                    AxisPosition::Left,
                ))
        });
    }
}

/// A viewport far beyond any display draws nothing instead of overflowing.
#[test]
fn regression_enormous_viewport() {
    for vp in [
        Rectangle::new(
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
        ),
        Rectangle::new(Point::new(0, 0), Size::new(u32::MAX, 100)),
        Rectangle::new(Point::new(-1_000_000, 0), Size::new(2_000_000, 100)),
    ] {
        draw_with(&[(0.0, 0.0), (1.0, 1.0)], vp, |b| {
            b.fill_area(Rgb565::GREEN)
        });
    }
}
