//! Places of values on axes that reach past `i32`, on very long axes, and in
//! ranges without a width.

use embedded_charts::axes::{Axis, AxisOrientation, AxisPosition, LinearAxis};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

fn axis(min: f32, max: f32, vertical: bool) -> LinearAxis<f32, Rgb565> {
    if vertical {
        LinearAxis::new(min, max, AxisOrientation::Vertical, AxisPosition::Left)
    } else {
        LinearAxis::new(min, max, AxisOrientation::Horizontal, AxisPosition::Bottom)
    }
}

#[test]
fn a_viewport_past_the_end_of_i32_does_not_move_the_values() {
    let y = axis(0.0, 2.0, true);
    // Rows top..top + 79, the last six past i32::MAX
    let top = i32::MAX - 73;
    let area = rect(0, top, 101, 79);
    assert_eq!(y.transform_value(2.0, area), top);
    assert_eq!(y.transform_value(1.0, area), top + 39);
    assert_eq!(y.transform_value(0.0, area), i32::MAX);
}

#[test]
fn the_largest_value_is_on_the_last_pixel_of_a_very_long_axis() {
    let width = (1 << 25) - 1;
    let area = rect(0, 0, width, 51);
    let x = axis(0.0, 2.0, false);
    assert_eq!(x.transform_value(2.0, area), width as i32 - 1);
}

#[test]
fn a_range_without_a_width_is_on_the_middle_pixel() {
    for size in [1, 2, 99, 100, 101] {
        let area = rect(0, 0, size, size);
        let middle = (size as i32 - 1) / 2;
        assert_eq!(axis(5.0, 5.0, false).transform_value(5.0, area), middle);
        assert_eq!(
            axis(5.0, 5.0, true).transform_value(5.0, area),
            size as i32 / 2
        );
    }
}

#[test]
fn limits_more_than_f32_max_apart_spread_the_values() {
    // The width of the range is not finite: every value was on one edge
    let area = rect(0, 0, 101, 101);
    let x = axis(-2.0e38, 2.0e38, false);
    let y = axis(-2.0e38, 2.0e38, true);
    for (value, place) in [
        (-2.0e38, 0),
        (-1.0e38, 25),
        (0.0, 50),
        (1.0e38, 75),
        (2.0e38, 100),
    ] {
        assert_eq!(x.transform_value(value, area), place, "{value:e}");
        assert_eq!(y.transform_value(value, area), 100 - place, "{value:e}");
    }
}

#[test]
fn ordinary_places_stay() {
    let area = rect(10, 20, 101, 51);
    let x = axis(0.0, 10.0, false);
    let y = axis(0.0, 10.0, true);
    assert_eq!(x.transform_value(0.0, area), 10);
    assert_eq!(x.transform_value(2.5, area), 35);
    assert_eq!(x.transform_value(10.0, area), 110);
    assert_eq!(y.transform_value(0.0, area), 70);
    assert_eq!(y.transform_value(2.5, area), 58);
    assert_eq!(y.transform_value(10.0, area), 20);
    // Values outside the limits are placed outside the plot
    assert_eq!(x.transform_value(-1.0, area), 0);
    assert_eq!(x.transform_value(11.0, area), 120);
    assert_eq!(y.transform_value(-1.0, area), 75);
    assert_eq!(y.transform_value(11.0, area), 15);
    assert_eq!(y.transform_value(f32::MAX, area), i32::MIN);
    assert_eq!(y.transform_value(f32::MIN, area), i32::MAX);
}

#[test]
fn places_past_the_ends_of_i32_are_cut() {
    let last = i32::MAX - 5;
    let x = axis(0.0, 2.0, false);
    let y = axis(0.0, 2.0, true);
    assert_eq!(x.transform_value(2.0, rect(last, 0, 101, 51)), i32::MAX);
    // Below the limits, on both sides
    let first = i32::MIN + 5;
    assert_eq!(x.transform_value(-1.0, rect(first, 0, 101, 51)), i32::MIN);
    assert_eq!(y.transform_value(-1.0, rect(0, last, 51, 101)), i32::MAX);
    // The middle of a range without a width
    let (x, y) = (axis(5.0, 5.0, false), axis(5.0, 5.0, true));
    assert_eq!(x.transform_value(5.0, rect(last, 0, 101, 51)), i32::MAX);
    assert_eq!(y.transform_value(5.0, rect(0, last, 51, 101)), i32::MAX);
}

/// Nothing is drawn in an empty viewport, but the place is still near it.
#[test]
fn an_empty_viewport_has_its_values_at_its_corner() {
    for vertical in [false, true] {
        for value in [0.0, 1.0, 2.0] {
            let place = axis(0.0, 2.0, vertical).transform_value(value, rect(7, 7, 0, 0));
            assert!((6..=8).contains(&place), "{value}: {place}");
        }
    }
}
