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
use embedded_graphics::pixelcolor::Rgb565;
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
