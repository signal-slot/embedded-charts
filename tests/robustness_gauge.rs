//! Robustness properties for the gauge chart (docs/ROBUSTNESS.md, "Gauge").
//!
//! Every test draws into the in-memory [`RecordingTarget`] and asserts that
//! nothing panics; debug builds count an integer overflow as a panic.
//!
//! The gauge takes `f32` values, ranges and angles under every math backend,
//! so the NaN / infinity / `f32::MAX` cases run under all of them; no test
//! here needs a float-only gate.
#![cfg(feature = "gauge")]

mod robustness_support;

use embedded_charts::prelude::*;
use embedded_graphics::{draw_target::DrawTargetExt, pixelcolor::Rgb565};
use robustness_support::*;

/// A one-point gauge series holding `value`.
fn series(value: f32) -> StaticDataSeries<Point2D, 1> {
    let mut data = StaticDataSeries::new();
    let _ = data.push(Point2D::new(0.0, value));
    data
}

/// Regression: the centre was `top_left + margin + width as i32 / 2` in `i32`
/// through `Margins::apply_to`, which overflowed for a viewport wider than
/// `i32::MAX` and for margins whose sum exceeds `u32::MAX`.
#[test]
fn centre_does_not_overflow_for_huge_viewport_or_margins() {
    let chart = GaugeChart::<Rgb565>::builder().radius(20).build().unwrap();
    let data = series(50.0);

    let wide = Rectangle::new(
        Point::new(i32::MIN, i32::MIN),
        Size::new(i32::MAX as u32 + 101, i32::MAX as u32 + 101),
    );
    let mut t = RecordingTarget::<Rgb565>::new();
    chart.draw(&data, chart.config(), wide, &mut t).unwrap();

    let mut config = chart.config().clone();
    config.margins = Margins::new(1, u32::MAX, u32::MAX, 1);
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    let mut t = RecordingTarget::<Rgb565>::new();
    chart.draw(&data, &config, viewport, &mut t).unwrap();
    // No room is left inside the margins: the gauge sits at their corner.
    assert!(t.pixels() > 0);
}

/// Regression: the needle end was `center + offset` in `i32`, and
/// embedded-graphics' `Line` and `Circle` double their coordinates in `i32`,
/// so a centre at the `i32` limits overflowed. The arcs are still drawn
/// there; the needle and the hub are left out.
#[test]
fn needle_and_hub_survive_centre_at_i32_limits() {
    let data = series(50.0);
    for shape in [NeedleShape::Line, NeedleShape::Arrow] {
        let chart = GaugeChart::<Rgb565>::builder()
            .radius(20)
            .needle_style(shape, Rgb565::BLUE, 0.8, 2)
            .build()
            .unwrap();
        for corner in [
            Point::new(i32::MAX - 5, i32::MAX - 5),
            Point::new(i32::MAX, i32::MIN),
            Point::new(i32::MIN, i32::MAX),
            Point::new(i32::MIN, i32::MIN),
            Point::new(i32::MAX / 2, i32::MAX / 2),
            Point::new(i32::MAX / 4, i32::MAX / 4),
        ] {
            for size in [0, 1, 40] {
                let viewport = Rectangle::new(corner, Size::new(size, size));
                let mut t = RecordingTarget::<Rgb565>::new();
                chart.draw(&data, chart.config(), viewport, &mut t).unwrap();
            }
        }
    }
}

/// Regression: embedded-graphics' thick line squares `2 * width * length` in
/// `i32`, so a needle of 800 px with width 30 (and any longer or wider one)
/// overflowed. The stroke width is now limited to what the line's length
/// allows, and the needle length to 16384 px.
#[test]
fn long_and_wide_needles_do_not_overflow() {
    let window = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(320, 240));
    let draw = |radius: u32, width: u32, shape: NeedleShape, value: f32| {
        let chart = GaugeChart::<Rgb565>::builder()
            .gauge_type(GaugeType::FullCircle)
            .radius(radius)
            .needle_style(shape, Rgb565::BLUE, 0.8, width)
            .build()
            .unwrap();
        let mut t = RecordingTarget::<Rgb565>::with_allowed(window);
        chart
            .draw(
                &series(value),
                chart.config(),
                viewport,
                &mut t.clipped(&window),
            )
            .unwrap();
        t.assert_inside();
    };

    // The smallest realistic case that used to panic.
    draw(1000, 30, NeedleShape::Line, 12.5);
    // A zero-length needle is stroked as a 1 px line.
    draw(0, 23_170, NeedleShape::Line, 0.0);
    draw(0, u32::MAX, NeedleShape::Arrow, 0.0);
    draw(u32::MAX, u32::MAX, NeedleShape::Arrow, 37.0);
    draw(u32::MAX, 1, NeedleShape::Pointer, 37.0);

    // Lengths and widths on both sides of the limit, in several directions.
    let widths = [
        0, 1, 2, 3, 5, 8, 13, 30, 100, 1000, 1820, 5000, 23_169, 23_170, 46_341,
    ];
    for radius in (1..=30_000u32).step_by(487) {
        for width in widths {
            for value in [0.0, 12.5, 37.0, 50.0, 87.5] {
                draw(radius, width, NeedleShape::Arrow, value);
            }
        }
    }
}

/// Regression: the background was filled as the whole viewport rectangle,
/// and embedded-graphics adds a rectangle's size to its corner in `i32`, so
/// a viewport reaching past `i32::MAX` overflowed. Only the part on the
/// target is filled now.
#[test]
fn background_fill_survives_extreme_viewports() {
    let chart = GaugeChart::<Rgb565>::builder().radius(20).build().unwrap();
    let mut config = chart.config().clone();
    config.background_color = Some(Rgb565::WHITE);
    let data = series(50.0);
    let window = Rectangle::new(Point::new(10, 20), Size::new(30, 40));
    let window_pixels = 30 * 40;

    // (viewport, whether it covers the window)
    let cases = [
        (Point::new(i32::MAX, i32::MAX), Size::new(3, 3), false),
        (Point::new(i32::MAX - 5, 0), Size::new(100, 100), false),
        (Point::new(0, 0), Size::new(u32::MAX, u32::MAX), true),
        (
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
            true,
        ),
        (Point::new(i32::MIN, i32::MIN), Size::new(1, 1), false),
        (
            Point::new(-5, -5),
            Size::new(i32::MAX as u32 + 10, 100),
            true,
        ),
        (Point::new(0, 0), Size::new(0, 0), false),
    ];
    for (top_left, size, covers) in cases {
        let viewport = Rectangle::new(top_left, size);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(window);
        chart
            .draw(&data, &config, viewport, &mut t.clipped(&window))
            .unwrap();
        t.assert_inside();
        if covers {
            assert!(t.pixels() >= window_pixels, "{viewport:?}");
        }
    }
}
