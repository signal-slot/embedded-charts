//! Heatmap paths that no other test ran. Expected values come from the
//! documentation of `ColorRamp`, `HeatmapData` and `HeatmapChartBuilder`.

#![cfg(feature = "heatmap")]

use embedded_charts::chart::{ColorRamp, HeatmapChartBuilder, HeatmapData};
use embedded_charts::error::ChartError;
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

#[test]
fn with_stop_keeps_stops_sorted_and_clamps_the_position() {
    let ramp = ColorRamp::<Rgb565, 4>::new()
        .with_stop(2.0, Rgb565::RED)
        .and_then(|r| r.with_stop(-1.0, Rgb565::BLUE))
        .and_then(|r| r.with_stop(0.5, Rgb565::GREEN))
        .unwrap();
    assert_eq!(
        ramp.stops(),
        &[
            (0.0, Rgb565::BLUE),
            (0.5, Rgb565::GREEN),
            (1.0, Rgb565::RED)
        ]
    );
}

#[test]
fn with_stop_reports_a_full_ramp() {
    let ramp = ColorRamp::<Rgb565, 1>::new()
        .with_stop(0.0, Rgb565::RED)
        .unwrap();
    assert_eq!(
        ramp.with_stop(1.0, Rgb565::BLUE),
        Err(ChartError::MemoryFull)
    );
}

#[test]
fn from_colors_with_one_colour_puts_it_at_the_start() {
    let one = ColorRamp::<Rgb565, 2>::from_colors(&[Rgb565::RED]).unwrap();
    assert_eq!(one.stops(), &[(0.0, Rgb565::RED)]);
}

#[test]
fn default_ramp_and_data_are_the_new_ones() {
    let ramp = ColorRamp::<Rgb565, 3>::default();
    assert!(ramp.is_empty());
    assert_eq!(ramp.color_at(0.5), None);
    let data = HeatmapData::<2, 3>::default();
    assert_eq!(data, HeatmapData::<2, 3>::new());
    assert_eq!((data.min(), data.max()), (Some(0.0), Some(0.0)));
}

#[test]
fn default_builder_still_needs_a_ramp() {
    assert!(matches!(
        HeatmapChartBuilder::<Rgb565, 2>::default().build(),
        Err(ChartError::InvalidConfiguration)
    ));
}
