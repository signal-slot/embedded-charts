//! A heatmap must not paint a missing or very large value in the colour of the
//! minimum: NaN cells stay undrawn, fixed ranges must be finite and
//! `normalize` copes with a `max - min` that overflows `f32`.
#![cfg(feature = "heatmap")]

use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_charts::error::ChartError;
use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

type Chart = HeatmapChart<Rgb565, 4>;

fn ramp() -> ColorRamp<Rgb565, 4> {
    ColorRamp::from_colors(&[Rgb565::BLUE, Rgb565::RED]).unwrap()
}

fn render<const C: usize, const R: usize>(
    chart: &Chart,
    cells: [[f32; C]; R],
) -> MockDisplay<Rgb565> {
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    let vp = Rectangle::new(Point::zero(), Size::new(4 * C as u32, 4 * R as u32));
    chart
        .draw(&HeatmapData::from_rows(cells), vp, &mut display)
        .unwrap();
    display
}

/// Every pixel of the 4x4 cell at column `col` of the first row.
fn cell_pixels(display: &MockDisplay<Rgb565>, col: i32) -> Vec<Option<Rgb565>> {
    (0..4)
        .flat_map(|y| (0..4).map(move |x| Point::new(col * 4 + x, y)))
        .map(|p| display.get_pixel(p))
        .collect()
}

#[test]
fn nan_cell_is_left_undrawn() {
    let chart = Chart::builder().ramp(ramp()).build().unwrap();
    let display = render(&chart, [[0.0, f32::NAN, 1.0]]);
    assert_eq!(cell_pixels(&display, 0), [Some(Rgb565::BLUE); 16]);
    assert_eq!(cell_pixels(&display, 1), [None; 16]);
    assert_eq!(cell_pixels(&display, 2), [Some(Rgb565::RED); 16]);
}

#[test]
fn nan_cell_shows_the_background_and_has_no_border() {
    let chart = Chart::builder()
        .ramp(ramp())
        .value_range(0.0, 1.0)
        .background(Rgb565::GREEN)
        .cell_border(Rgb565::WHITE, 1)
        .build()
        .unwrap();
    let display = render(&chart, [[0.0, f32::NAN]]);
    assert_eq!(cell_pixels(&display, 1), [Some(Rgb565::GREEN); 16]);
    assert_eq!(display.get_pixel(Point::new(0, 0)), Some(Rgb565::WHITE));
}

#[test]
fn all_nan_grid_with_fixed_range_draws_no_cell() {
    let chart = Chart::builder()
        .ramp(ramp())
        .value_range(0.0, 1.0)
        .build()
        .unwrap();
    let display = render(&chart, [[f32::NAN, f32::NAN]]);
    assert_eq!(display.affected_area().size, Size::zero());
}

#[test]
fn all_nan_grid_with_automatic_range_is_an_error() {
    let chart = Chart::builder().ramp(ramp()).build().unwrap();
    let data = HeatmapData::from_rows([[f32::NAN, f32::NAN]]);
    let vp = Rectangle::new(Point::zero(), Size::new(8, 4));
    let result = chart.draw(&data, vp, &mut MockDisplay::new());
    assert_eq!(result, Err(ChartError::InvalidConfiguration));
}

#[test]
fn infinite_cells_keep_the_end_colours() {
    let chart = Chart::builder().ramp(ramp()).build().unwrap();
    let display = render(&chart, [[0.0, f32::INFINITY, f32::NEG_INFINITY, 1.0]]);
    assert_eq!(cell_pixels(&display, 1), [Some(Rgb565::RED); 16]);
    assert_eq!(cell_pixels(&display, 2), [Some(Rgb565::BLUE); 16]);
}

#[test]
fn non_finite_value_range_is_rejected() {
    for (lo, hi) in [
        (0.0, f32::INFINITY),
        (f32::NEG_INFINITY, 0.0),
        (f32::NEG_INFINITY, f32::INFINITY),
        (f32::INFINITY, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NEG_INFINITY),
        (f32::NAN, 1.0),
        (0.0, f32::NAN),
    ] {
        let result = Chart::builder().ramp(ramp()).value_range(lo, hi).build();
        assert_eq!(result.err(), Some(ChartError::InvalidRange), "{lo} {hi}");
    }
    let widest = Chart::builder()
        .ramp(ramp())
        .value_range(-f32::MAX, f32::MAX)
        .build();
    assert!(widest.is_ok());
}

#[test]
fn normalize_handles_an_overflowing_span() {
    let n = |v| BinaryChart::normalize(v, -f32::MAX, f32::MAX);
    assert_eq!(n(f32::MAX), 1.0);
    assert_eq!(n(f32::MAX / 2.0), 0.75);
    assert_eq!(n(0.0), 0.5);
    assert_eq!(n(-f32::MAX / 2.0), 0.25);
    assert_eq!(n(-f32::MAX), 0.0);
    assert_eq!(n(f32::INFINITY), 1.0);
    assert_eq!(n(f32::NEG_INFINITY), 0.0);
    assert_eq!(n(f32::NAN), 0.0);
}

type BinaryChart = HeatmapChart<BinaryColor, 4>;

#[test]
fn min_and_max_use_the_finite_values_only() {
    let data = HeatmapData::from_rows([
        [f32::NEG_INFINITY, f32::NAN, 3.0],
        [-2.0, f32::INFINITY, 7.0],
    ]);
    assert_eq!(data.min(), Some(-2.0));
    assert_eq!(data.max(), Some(7.0));
}

const NO_FINITE_VALUE: [[f32; 3]; 1] = [[f32::INFINITY, f32::NAN, f32::NEG_INFINITY]];

#[test]
fn min_and_max_are_none_without_a_finite_value() {
    let data = HeatmapData::from_rows(NO_FINITE_VALUE);
    assert_eq!(data.min(), None);
    assert_eq!(data.max(), None);
    let empty = HeatmapData::<0, 0>::new();
    assert_eq!(empty.min(), None);
    assert_eq!(empty.max(), None);
}

#[test]
fn automatic_range_without_a_finite_value_is_an_error() {
    let chart = Chart::builder().ramp(ramp()).build().unwrap();
    let data = HeatmapData::from_rows(NO_FINITE_VALUE);
    let vp = Rectangle::new(Point::zero(), Size::new(12, 4));
    let result = chart.draw(&data, vp, &mut MockDisplay::new());
    assert_eq!(result, Err(ChartError::InvalidConfiguration));
}

#[test]
fn automatic_range_is_not_needed_when_no_cell_fits() {
    let chart = Chart::builder().ramp(ramp()).build().unwrap();
    let data = HeatmapData::from_rows(NO_FINITE_VALUE);
    let vp = Rectangle::new(Point::zero(), Size::new(2, 4));
    let mut display = MockDisplay::new();
    assert_eq!(chart.draw(&data, vp, &mut display), Ok(()));
    assert_eq!(display.affected_area().size, Size::zero());
}

#[test]
fn fixed_range_draws_a_grid_without_a_finite_value() {
    let chart = Chart::builder()
        .ramp(ramp())
        .value_range(0.0, 1.0)
        .build()
        .unwrap();
    let display = render(&chart, NO_FINITE_VALUE);
    assert_eq!(cell_pixels(&display, 0), [Some(Rgb565::RED); 16]);
    assert_eq!(cell_pixels(&display, 1), [None; 16]);
    assert_eq!(cell_pixels(&display, 2), [Some(Rgb565::BLUE); 16]);
}

#[test]
fn normalize_maps_nan_by_the_kind_of_range() {
    assert_eq!(BinaryChart::normalize(f32::NAN, 0.0, 1.0), 0.0);
    for (min, max) in [(1.0, 1.0), (2.0, 1.0), (f32::NAN, 1.0), (0.0, f32::NAN)] {
        assert_eq!(BinaryChart::normalize(f32::NAN, min, max), 0.5);
    }
}
