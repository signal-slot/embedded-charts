//! Values returned by the axis ranges, scales, tick generators and linear axis
//! that no other test checked. The names (`r1`, `s1`, ...) group them by file:
//! `range.rs`, `scale.rs`, `ticks.rs` and `linear.rs`.

use embedded_charts::axes::range::{
    calculate_nice_range, calculate_nice_ranges_separate_config, presets, RangeCalculationConfig,
};
use embedded_charts::axes::scale::{CustomScale, LogarithmicScale, ScaleConfig, ScaleTransform};
use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, AxisStyle, CustomTickGenerator, LinearAxis,
    LinearTickGenerator, LogTickGenerator, TickGenerator,
};
use embedded_charts::data::bounds::calculate_bounds;
use embedded_charts::data::Point2D;
use embedded_charts::style::LineStyle;
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

/// Float values are compared with a relative tolerance of 1e-4 (absolute below
/// 1), so that every maths backend can meet them.
fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-4 * a.abs().max(b.abs()).max(1.0)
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
fn r1_builders_set_their_field() {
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

#[test]
fn r4_far_from_zero_minimum_is_rounded_down_in_its_decade() {
    assert_range(range(100.0, 150.0), (90.0, 150.0));
}

// Only the floating-point backends find the decade of the step; the others
// leave these maxima as they are.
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
    let points = [Point2D::new(0.0f32, 0.0f32), Point2D::new(9.0, 35.0)];
    let bounds = calculate_bounds(points.into_iter()).unwrap();
    let default = RangeCalculationConfig::default();
    for (x_ticks, x_max) in [(2, 10.0), (9, 9.0)] {
        let x_config = RangeCalculationConfig::new().with_target_tick_count(x_ticks);
        let (x, y) = calculate_nice_ranges_separate_config(&bounds, x_config, default);
        assert_range(x, (0.0, x_max));
        assert_range(y, (0.0, 40.0));
    }
}

#[test]
fn r7_time_series_and_percentage_presets() {
    assert_eq!(fields(presets::time_series()), (6, 0.0, 1.1, 0.9));
    assert_eq!(fields(presets::percentage()), (5, 1.0, 1.0, 1.0));
}

fn log10(min: f32, max: f32) -> LogarithmicScale {
    LogarithmicScale::base10(ScaleConfig::new(min, max)).unwrap()
}

fn assert_ticks(got: &[f32], want: &[f32]) {
    assert!(
        got.len() == want.len() && got.iter().zip(want).all(|(a, b)| close(*a, *b)),
        "got {got:?}, want {want:?}"
    );
}

#[test]
fn s1_log_transform_of_a_minimum_other_than_one() {
    assert!(close(log10(10.0, 1000.0).transform(100.0).unwrap(), 0.5));
}

#[test]
fn s2_log10_ticks_include_intermediates_up_to_the_maximum() {
    assert_ticks(
        &log10(1.0, 50.0).get_ticks(5).unwrap(),
        &[1., 2., 3., 4., 5., 6., 7., 8., 9., 10., 20., 30., 40., 50.],
    );
}

#[test]
fn s3_log10_ticks_stay_inside_the_domain() {
    assert_ticks(
        &log10(10.5, 95.0).get_ticks(5).unwrap(),
        &[20., 30., 40., 50., 60., 70., 80., 90.],
    );
    assert_ticks(
        &log10(5.0, 20.0).get_ticks(5).unwrap(),
        &[5., 6., 7., 8., 9., 10., 20.],
    );
}

#[test]
fn s4_log10_intermediates_from_1000_need_room_for_all() {
    assert_ticks(
        &log10(1000.0, 10000.0).get_ticks(5).unwrap(),
        &[
            1000., 2000., 3000., 4000., 5000., 6000., 7000., 8000., 9000., 10000.,
        ],
    );
    assert_ticks(
        &log10(1000.0, 100_000.0).get_ticks(5).unwrap(),
        &[1000., 10_000., 100_000.],
    );
}

#[test]
fn s5_other_bases_have_powers_only_and_are_not_rounded_to_powers_of_ten() {
    let scale = LogarithmicScale::new(ScaleConfig::new(1.0, 1000.0), 101.0).unwrap();
    assert_ticks(&scale.get_ticks(5).unwrap(), &[1.0, 101.0]);
    let scale = LogarithmicScale::new(ScaleConfig::new(1.0, 8.0), 2.0).unwrap();
    assert_ticks(&scale.get_ticks(5).unwrap(), &[1.0, 2.0, 4.0, 8.0]);
}

#[test]
fn s6_log10_labels_1000_as_a_number() {
    assert_eq!(log10(1.0, 1000.0).format_value(1000.0).as_str(), "1000");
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

// Without a maths backend the generator's powers of ten are inexact (10^4 is
// labelled "9k" and 10^2 can be dropped), so `t11` and `t12` need one.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]
fn log_labels(min: f32, max: f32) -> Vec<String> {
    LogTickGenerator::new()
        .generate_ticks(min, max, 32)
        .iter()
        .map(|tick| tick.label.as_ref().unwrap().to_string())
        .collect()
}

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]
#[test]
fn t11_log_generator_labels() {
    assert_eq!(log_labels(1.0, 10_000.0), ["1", "10", "100", "1k", "10k"]);
    // `fixed-point`, which CORDIC computes through, stops at 32768.
    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "integer-math"
    ))]
    assert_eq!(
        log_labels(1.0, 100_000.0),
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
    assert_eq!(log_labels(8.0, 100.0), ["10", "100"]);
}

const VIEWPORT: Rectangle = Rectangle::new(Point::new(20, 14), Size::new(31, 21));

fn axis(orientation: AxisOrientation, position: AxisPosition) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 10.0, orientation, position)
        .with_tick_generator(LinearTickGenerator::new(3))
}

fn display() -> MockDisplay<Rgb565> {
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    display
}

#[test]
fn l3_no_grid_unless_enabled() {
    let style = AxisStyle::new().with_grid_lines(LineStyle::solid(Rgb565::GREEN));
    let axis = axis(AxisOrientation::Horizontal, AxisPosition::Bottom).with_style(style);

    let mut got = display();
    axis.draw_grid_lines(VIEWPORT, VIEWPORT, &mut got).unwrap();
    got.assert_eq(&display());

    // The same call draws once the grid is enabled, so the check above can fail.
    let mut got = display();
    axis.show_grid(true)
        .draw_grid_lines(VIEWPORT, VIEWPORT, &mut got)
        .unwrap();
    assert!(got.affected_area().size != Size::zero());
}

#[test]
fn l5_vertical_transform_and_inverse() {
    let axis = axis(AxisOrientation::Vertical, AxisPosition::Left);
    assert_eq!(axis.transform_value(10.0, VIEWPORT), 14);
    assert_eq!(axis.transform_value(0.0, VIEWPORT), 34);
    assert!(close(axis.inverse_transform(14, VIEWPORT), 10.0));
    assert!(close(axis.inverse_transform(29, VIEWPORT), 2.5));
}

#[test]
fn l6_style_returns_the_configured_style() {
    let mut style = AxisStyle::<Rgb565>::new();
    style.label_offset = 23;
    let axis = axis(AxisOrientation::Horizontal, AxisPosition::Bottom).with_style(style);
    assert_eq!(axis.style().label_offset, 23);
}
