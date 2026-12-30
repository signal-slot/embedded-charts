//! Edge cases of the heatmap's value scale and stepwise colour lookup that a
//! mutation check of the once-per-draw value range found untested.
//!
//! The heatmap uses only `f32` arithmetic of its own, so the results are the
//! same for every math backend.
#![cfg(feature = "heatmap")]

use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

type Chart = HeatmapChart<Rgb565, 4>;

/// Of several stops at position 0, the one added last wins, also for the
/// arguments that count as 0.
#[test]
fn color_at_takes_an_argument_below_the_ramp_or_nan_as_zero() {
    let ramp = ColorRamp::<Rgb565, 4>::new()
        .with_stop(0.0, Rgb565::RED)
        .and_then(|r| r.with_stop(0.0, Rgb565::GREEN))
        .and_then(|r| r.with_stop(1.0, Rgb565::BLUE))
        .unwrap();
    for t in [0.0, -0.0, -1.0, f32::NEG_INFINITY, f32::NAN] {
        assert_eq!(ramp.color_at(t), Some(Rgb565::GREEN), "t = {t}");
    }
}

#[test]
fn color_at_changes_colour_at_the_stop_and_not_before() {
    let ramp =
        ColorRamp::<Rgb565, 4>::from_colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE]).unwrap();
    let below = |v: f32| f32::from_bits(v.to_bits() - 1);
    assert_eq!(ramp.color_at(below(0.5)), Some(Rgb565::RED));
    assert_eq!(ramp.color_at(0.5), Some(Rgb565::GREEN));
    assert_eq!(ramp.color_at(below(1.0)), Some(Rgb565::GREEN));
    assert_eq!(ramp.color_at(1.0), Some(Rgb565::BLUE));
}

/// -0.0 - 0.0 is -0.0, which the clamp turns into +0.0.
#[test]
fn normalize_returns_no_negative_zero() {
    assert_eq!(
        Chart::normalize(-0.0, 0.0, 1.0).to_bits(),
        0.0_f32.to_bits()
    );
}

/// Only a range with `max <= min` is flat, however small the difference is.
#[test]
fn a_range_as_small_as_f32_allows_is_not_flat() {
    let tiny = f32::from_bits(1);
    assert_eq!(Chart::normalize(0.0, 0.0, tiny), 0.0);
    assert_eq!(Chart::normalize(tiny, 0.0, tiny), 1.0);

    let ramp = ColorRamp::from_colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE]).unwrap();
    let chart = Chart::builder().ramp(ramp).build().unwrap();
    let mut display = MockDisplay::new();
    chart
        .draw(
            &HeatmapData::from_rows([[0.0, tiny]]),
            Rectangle::new(Point::zero(), Size::new(2, 1)),
            &mut display,
        )
        .unwrap();
    display.assert_pattern(&["RB"]);
}
