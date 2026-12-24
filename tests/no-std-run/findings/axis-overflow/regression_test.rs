//! Regression tests for the 11 calls of this finding. Cargo does not compile
//! this file here: copy it to `tests/axis_overflow.rs` once the fix is in.
//! Each test states the result, not only that nothing panics.

use embedded_charts::axes::{
    traits::{Axis, AxisRenderer},
    AxisOrientation, AxisPosition, DefaultAxisRenderer, LinearAxis,
};
use embedded_charts::style::LineStyle;
use embedded_graphics::{
    draw_target::DrawTarget, geometry::OriginDimensions, pixelcolor::Rgb565, prelude::*,
    primitives::Rectangle,
};

/// A 128x64 display that only counts what would be visible.
#[derive(Default)]
struct Display {
    visible: u64,
}

impl OriginDimensions for Display {
    fn size(&self) -> Size {
        Size::new(128, 64)
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let visible = |p: Point| (0..128).contains(&p.x) && (0..64).contains(&p.y);
        self.visible += pixels.into_iter().filter(|p| visible(p.0)).count() as u64;
        Ok(())
    }

    // In i64: `Rectangle::intersection` overflows at the end of i32.
    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        let span = |start: i32, size: u32, end: i64| {
            let from = i64::from(start).max(0);
            ((i64::from(start) + i64::from(size)).min(end) - from).max(0) as u64
        };
        self.visible += span(area.top_left.x, area.size.width, 128)
            * span(area.top_left.y, area.size.height, 64);
        Ok(())
    }
}

fn axis(min: f32, max: f32, o: AxisOrientation) -> LinearAxis<f32, Rgb565> {
    let position = match o {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    LinearAxis::new(min, max, o, position)
        .show_ticks(false)
        .show_labels(false)
}

fn horizontal() -> LinearAxis<f32, Rgb565> {
    axis(0.0, 10.0, AxisOrientation::Horizontal)
}

fn vertical() -> LinearAxis<f32, Rgb565> {
    axis(0.0, 10.0, AxisOrientation::Vertical)
}

fn view(left: i32, top: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(left, top), Size::new(width, height))
}

fn assert_draws_nothing(draw: impl FnOnce(&mut Display) -> bool) {
    let mut display = Display::default();
    assert!(draw(&mut display));
    assert_eq!(display.visible, 0);
}

fn tick(x: i32, y: i32, o: AxisOrientation) {
    assert_draws_nothing(|d| {
        DefaultAxisRenderer::<Rgb565>::new()
            .draw_tick(Point::new(x, y), 1, o, &LineStyle::solid(Rgb565::WHITE), d)
            .is_ok()
    });
}

fn label(at: i32) {
    assert_draws_nothing(|d| {
        DefaultAxisRenderer::<Rgb565>::new()
            .draw_label("0", Point::new(at, at), d)
            .is_ok()
    });
}

#[test]
fn call_01_value_far_below_stays_below() {
    assert!(vertical().transform_value(-1e12, view(0, 0, 128, 64)) > 63);
}

#[test]
fn call_02_value_far_above_stays_right() {
    assert!(horizontal().transform_value(1e12, view(1, 0, 128, 64)) > 128);
}

#[test]
fn call_03_empty_range_at_the_end_of_i32() {
    let axis = axis(1.0, 1.0, AxisOrientation::Horizontal);
    assert_eq!(axis.transform_value(1.0, view(i32::MAX, 0, 2, 2)), i32::MAX);
}

#[test]
fn call_04_inverse_of_a_coordinate_far_left_is_negative() {
    let value = horizontal().inverse_transform(i32::MIN, view(1, 0, 128, 64));
    assert!((value + 169_093_200.0).abs() <= 200.0, "{value}");
}

#[test]
fn call_05_axis_below_the_end_of_i32() {
    assert_draws_nothing(|d| horizontal().draw(view(0, i32::MAX, 1, 2), d).is_ok());
}

#[test]
fn call_06_axis_right_of_the_end_of_i32() {
    assert_draws_nothing(|d| horizontal().draw(view(i32::MAX, 0, 128, 64), d).is_ok());
}

#[test]
fn call_07_vertical_axis_below_the_end_of_i32() {
    assert_draws_nothing(|d| vertical().draw(view(0, i32::MAX, 128, 64), d).is_ok());
}

#[test]
fn call_08_tick_downward_from_the_end_of_i32() {
    tick(5, i32::MAX, AxisOrientation::Horizontal);
}

#[test]
fn call_09_tick_leftward_from_the_start_of_i32() {
    tick(i32::MIN, 5, AxisOrientation::Vertical);
}

#[test]
fn call_10_label_at_the_end_of_i32() {
    label(i32::MAX);
}

#[test]
fn call_11_label_at_the_start_of_i32() {
    label(i32::MIN);
}
