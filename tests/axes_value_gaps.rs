//! Values of the axis range, scale, tick and linear-axis code that no other
//! test noticed when they were changed.
//!
//! The expected values are documented or plain arithmetic.

use embedded_charts::axes::range::{
    calculate_nice_range, calculate_nice_ranges_separate_config, presets, RangeCalculationConfig,
};
use embedded_charts::axes::scale::{CustomScale, LogarithmicScale, ScaleConfig, ScaleTransform};
use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, AxisStyle, CustomTickGenerator, LinearAxis,
    LinearTickGenerator, LogTickGenerator, TickGenerator,
};
use embedded_charts::data::{bounds::calculate_bounds, DataBounds, Point2D};
use embedded_charts::style::LineStyle;
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

/// Relative tolerance (absolute below 1) for values that go through a maths
/// backend or through `f32` arithmetic.
const TOLERANCE: f32 = 1e-4;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= TOLERANCE * a.abs().max(b.abs()).max(1.0)
}

fn assert_range(got: (f32, f32), want: (f32, f32)) {
    assert!(
        close(got.0, want.0) && close(got.1, want.1),
        "got {got:?}, want {want:?}"
    );
}

fn range(min: f32, max: f32) -> (f32, f32) {
    calculate_nice_range(min, max, RangeCalculationConfig::default())
}

fn fields(c: RangeCalculationConfig) -> (usize, f32, f32, f32) {
    (
        c.target_tick_count,
        c.zero_threshold,
        c.negative_margin,
        c.far_from_zero_margin,
    )
}

#[test]
fn r1_each_setter_sets_its_own_field() {
    let config = RangeCalculationConfig::new()
        .with_target_tick_count(9)
        .with_zero_threshold(0.7)
        .with_negative_margin(1.5)
        .with_far_from_zero_margin(0.5);
    assert_eq!(fields(config), (9, 0.7, 1.5, 0.5));
}

#[test]
fn r2_equal_values_get_twenty_percent() {
    assert_range(range(5.0, 5.0), (0.0, 6.0));
    assert_range(range(-5.0, -5.0), (-6.0, 0.0));
}

// Also the survey's n1: the same input takes other code without `std`.
#[test]
fn r4_far_from_zero_minimum_is_rounded_down() {
    assert_range(range(100.0, 150.0), (90.0, 150.0));
}

// Float maths only. Without it `calculate_nice_range` takes the magnitude of
// the step as 1, so these maxima come out as 90, 120, 190 and 350.
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
#[test]
fn r5_step_is_1_2_5_10_times_the_decade() {
    assert_range(range(0.0, 90.0), (0.0, 100.0));
    assert_range(range(0.0, 120.0), (0.0, 150.0));
    assert_range(range(0.0, 190.0), (0.0, 200.0));
    assert_range(range(0.0, 350.0), (0.0, 400.0));
}

#[test]
fn r6_separate_configs_apply_to_their_own_axis() {
    let bounds: DataBounds<f32, f32> =
        calculate_bounds([Point2D::new(0.0, 0.0), Point2D::new(9.0, 35.0)].into_iter()).unwrap();
    let (x, y) = calculate_nice_ranges_separate_config(
        &bounds,
        RangeCalculationConfig::new().with_target_tick_count(2),
        RangeCalculationConfig::default(),
    );
    assert_range(x, (0.0, 10.0));
    assert_range(y, (0.0, 40.0));

    // The ranges above are the same with the two configurations swapped.
    // Nine target ticks give a step of 1, so this x range is not.
    let (x, y) = calculate_nice_ranges_separate_config(
        &bounds,
        RangeCalculationConfig::new().with_target_tick_count(9),
        RangeCalculationConfig::default(),
    );
    assert_range(x, (0.0, 9.0));
    assert_range(y, (0.0, 40.0));
}

#[test]
fn r7_time_series_and_percentage_presets() {
    assert_eq!(fields(presets::time_series()), (6, 0.0, 1.1, 0.9));
    assert_eq!(fields(presets::percentage()), (5, 1.0, 1.0, 1.0));
}

fn log_scale(min: f32, max: f32, base: f32) -> LogarithmicScale {
    LogarithmicScale::new(ScaleConfig::new(min, max), base).unwrap()
}

fn assert_values(got: &[f32], want: &[f32]) {
    assert!(
        got.len() == want.len() && got.iter().zip(want).all(|(a, b)| close(*a, *b)),
        "got {got:?}, want {want:?}"
    );
}

fn assert_scale_ticks(min: f32, max: f32, base: f32, want: &[f32]) {
    let ticks = log_scale(min, max, base).get_ticks(5).unwrap();
    assert_values(&ticks, want);
}

#[test]
fn s1_log_transform_with_a_minimum_other_than_one() {
    let got = log_scale(10.0, 1000.0, 10.0).transform(100.0).unwrap();
    assert!(close(got, 0.5), "{got}");
}

#[test]
fn s2_log10_ticks_include_intermediates_up_to_the_maximum() {
    assert_scale_ticks(
        1.0,
        50.0,
        10.0,
        &[
            1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 20.0, 30.0, 40.0, 50.0,
        ],
    );
}

#[test]
fn s3_log10_ticks_stay_inside_the_domain() {
    assert_scale_ticks(
        10.5,
        95.0,
        10.0,
        &[20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0],
    );
    assert_scale_ticks(5.0, 20.0, 10.0, &[5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 20.0]);
}

#[test]
fn s4_log10_has_no_intermediates_from_1000() {
    assert_scale_ticks(1000.0, 10000.0, 10.0, &[1000.0, 10000.0]);
}

#[test]
fn s5_other_bases_have_their_powers_only() {
    assert_scale_ticks(1.0, 8.0, 2.0, &[1.0, 2.0, 4.0, 8.0]);
    // 101 must not be rounded to a power of ten.
    assert_scale_ticks(1.0, 1000.0, 101.0, &[1.0, 101.0]);
}

#[test]
fn s6_log10_labels_1000_as_a_number() {
    let scale = log_scale(1.0, 1000.0, 10.0);
    assert_eq!(scale.format_value(1000.0).as_str(), "1000");
}

#[test]
fn s7_natural_log_labels() {
    let scale = LogarithmicScale::natural(ScaleConfig::new(0.1, 5000.0)).unwrap();
    assert_eq!(scale.format_value(2000.0).as_str(), "2000");
    assert_eq!(scale.format_value(2.5).as_str(), "2.5");
    assert_eq!(scale.format_value(0.25).as_str(), "0.25");
}

#[test]
fn s8_custom_scale_formats_and_debugs() {
    let scale = CustomScale::new(ScaleConfig::new(0.0, 1.0), Ok, Ok);
    assert_eq!(scale.format_value(1.5).as_str(), "1.50");
    assert!(format!("{scale:?}").starts_with("CustomScale"));
}

#[test]
fn t8_custom_generator_respects_max_ticks() {
    let generator = CustomTickGenerator::new()
        .add_major_tick(0.0f32, "a")
        .add_major_tick(1.0, "b")
        .add_major_tick(2.0, "c");
    assert_eq!(generator.generate_ticks(0.0, 2.0, 2).len(), 2);
}

// Used by t11 and t12 only, so it has the same gate.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]
fn log_labels(generator: LogTickGenerator, min: f32, max: f32) -> Vec<String> {
    generator
        .generate_ticks(min, max, 32)
        .iter()
        .map(|tick| tick.label.as_ref().unwrap().to_string())
        .collect()
}

#[test]
fn t9_with_minor_ticks_keeps_the_base() {
    let generator = LogTickGenerator::with_base(2.0).with_minor_ticks();
    assert_eq!(generator.generate_ticks(1.0, 8.0, 32).len(), 4);
}

#[test]
fn t10_log_generator_reaches_the_maximum() {
    let generator = LogTickGenerator::with_base(2.0);
    assert_eq!(generator.generate_ticks(1.0, 64.0, 32).len(), 7);
}

// t11 and t12 need a maths backend. Without one the generator's powers of ten
// are inexact: 10^4 comes out just below 10 000 and is labelled "9k", and 10^2
// comes out above 100 and is dropped.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]
#[test]
fn t11_log_generator_labels() {
    assert_eq!(
        log_labels(LogTickGenerator::new(), 1.0, 10_000.0),
        ["1", "10", "100", "1k", "10k"]
    );
    // Not on the fixed-point and CORDIC backends: 100 000 saturates at 32 768
    // there and is labelled "32k".
    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        not(any(feature = "fixed-point", feature = "cordic-math"))
    ))]
    assert_eq!(
        log_labels(LogTickGenerator::new(), 1.0, 100_000.0),
        ["1", "10", "100", "1k", "10k", "100k"]
    );
}

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]
#[test]
fn t12_log_generator_does_not_skip_the_first_decade() {
    assert_eq!(
        log_labels(LogTickGenerator::new(), 8.0, 100.0),
        ["10", "100"]
    );
}

const VIEWPORT: Rectangle = Rectangle::new(Point::new(20, 14), Size::new(31, 21));

fn axis(orientation: AxisOrientation, position: AxisPosition) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 10.0, orientation, position)
        .with_tick_generator(LinearTickGenerator::new(3))
}

fn horizontal_axis() -> LinearAxis<f32, Rgb565> {
    axis(AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn grid_pixels(axis: LinearAxis<f32, Rgb565>) -> usize {
    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    axis.draw_grid_lines(VIEWPORT, VIEWPORT, &mut display)
        .unwrap();
    display
        .bounding_box()
        .points()
        .filter(|&p| display.get_pixel(p).is_some())
        .count()
}

#[test]
fn l3_no_grid_lines_unless_enabled() {
    let style = AxisStyle::new().with_grid_lines(LineStyle::solid(Rgb565::GREEN));
    let styled = horizontal_axis().with_style(style);
    assert_eq!(grid_pixels(styled.clone()), 0);
    assert_eq!(grid_pixels(styled.clone().show_grid(false)), 0);
    assert!(grid_pixels(styled.show_grid(true)) > 0);
}

#[test]
fn l5_vertical_transform_and_inverse() {
    let axis = axis(AxisOrientation::Vertical, AxisPosition::Left);
    assert_eq!(axis.transform_value(10.0, VIEWPORT), 14);
    assert_eq!(axis.transform_value(0.0, VIEWPORT), 34);
    let top = axis.inverse_transform(14, VIEWPORT);
    assert!(close(top, 10.0), "{top}");
    let low = axis.inverse_transform(29, VIEWPORT);
    assert!(close(low, 2.5), "{low}");
}

#[test]
fn l6_style_returns_the_style_that_was_set() {
    let axis = horizontal_axis().with_style(AxisStyle::new().with_label_offset(23));
    assert_eq!(axis.style().label_offset, 23);
}
