//! Error bar behaviour that no other test checks: empty data, the order of the
//! bounds, a constant range, a single NaN coordinate and which point centres
//! count as inside the viewport.
//!
//! The renderer uses plain `f32` arithmetic, so the pixels below are the same
//! for every math backend. Strokes are 1 pixel wide.
#![cfg(feature = "error-bars")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_charts::error::ChartError;
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::BinaryColor, prelude::*, primitives::Rectangle,
};

fn square(min: f32, max: f32) -> DataBounds<f32, f32> {
    DataBounds {
        min_x: min,
        max_x: max,
        min_y: min,
        max_y: max,
    }
}

fn renderer(margins: u32, cap_width: u32) -> ErrorBarRenderer<BinaryColor> {
    ErrorBarRenderer::builder()
        .color(BinaryColor::On)
        .line_width(1)
        .cap_width(cap_width)
        .margins(Margins::all(margins))
        .build()
}

fn one(x: f32, y: f32, error: ErrorValue) -> ErrorBarData<8> {
    let mut data = ErrorBarData::new();
    data.push(ErrorPoint::new(Point2D::new(x, y), error))
        .unwrap();
    data
}

fn draw(
    renderer: &ErrorBarRenderer<BinaryColor>,
    data: &ErrorBarData<8>,
    viewport: Rectangle,
    bounds: DataBounds<f32, f32>,
) -> MockDisplay<BinaryColor> {
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    renderer
        .draw_with_bounds(data, viewport, &bounds, &mut display)
        .unwrap();
    display
}

#[test]
fn new_data_is_empty_and_cannot_be_drawn() {
    let data = ErrorBarData::<8>::new();
    assert!(data.is_empty());

    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    let mut display = MockDisplay::new();
    assert_eq!(
        renderer(10, 5).draw_with_bounds(&data, viewport, &square(0.0, 10.0), &mut display),
        Err(ChartError::InsufficientData)
    );
}

#[test]
fn bounds_are_min_x_max_x_min_y_max_y_of_all_points() {
    let mut data = one(5.0, 5.0, ErrorValue::symmetric(0.0));
    data.push(ErrorPoint::new(
        Point2D::new(1.0, 1.0),
        ErrorValue::symmetric(0.0),
    ))
    .unwrap();
    let b = data.bounds().unwrap();
    assert_eq!((b.min_x, b.max_x, b.min_y, b.max_y), (1.0, 5.0, 1.0, 5.0));
}

#[test]
fn constant_range_is_drawn_in_the_middle_of_the_plot_area() {
    // Margins 10 leave pixels 10..=53; half of 43 is truncated to 21.
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    let data = one(3.0, 3.0, ErrorValue::symmetric(0.0));
    let display = draw(&renderer(10, 0), &data, viewport, square(3.0, 3.0));
    assert_eq!(
        display.affected_area(),
        Rectangle::new(Point::new(31, 32), Size::new(1, 1))
    );
}

#[test]
fn point_with_one_nan_coordinate_is_not_drawn() {
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    for (x, y) in [(f32::NAN, 5.0), (5.0, f32::NAN)] {
        let data = one(x, y, ErrorValue::symmetric(1.0).with_x(1.0));
        let display = draw(&renderer(10, 5), &data, viewport, square(0.0, 10.0));
        assert_eq!(display.affected_area().size, Size::zero(), "({x}, {y})");
    }
}

/// A 41x41 viewport away from the display origin: with margins 0 and bounds
/// 0..10 one data unit is 4 pixels and the viewport covers pixels 10..=50.
fn offset_viewport() -> Rectangle {
    Rectangle::new(Point::new(10, 10), Size::new(41, 41))
}

#[test]
fn points_on_the_viewport_edges_are_drawn() {
    for (x, y, pixel) in [
        (0.0, 5.0, Point::new(10, 30)),
        (10.0, 5.0, Point::new(50, 30)),
        (5.0, 0.0, Point::new(30, 50)),
        (5.0, 10.0, Point::new(30, 10)),
    ] {
        let data = one(x, y, ErrorValue::symmetric(0.0));
        let display = draw(&renderer(0, 0), &data, offset_viewport(), square(0.0, 10.0));
        assert_eq!(
            display.get_pixel(pixel),
            Some(BinaryColor::On),
            "({x}, {y})"
        );
    }
}

#[test]
fn points_centred_outside_the_viewport_are_not_drawn() {
    // Each centre is 4 pixels outside. The whiskers (1 pixel each way) and the
    // caps (1 pixel each side) stay outside too: whether a longer whisker of
    // such a point should reach into the viewport is deliberately not tested.
    let error = ErrorValue::symmetric(0.25).with_x(0.25);
    for (x, y) in [(-1.0, 5.0), (11.0, 5.0), (5.0, -1.0), (5.0, 11.0)] {
        let data = one(x, y, error);
        let display = draw(&renderer(0, 3), &data, offset_viewport(), square(0.0, 10.0));
        assert_eq!(display.affected_area().size, Size::zero(), "({x}, {y})");
    }
}
