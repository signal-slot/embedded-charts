//! Error bars without a plot area, and with finite values so large that a sum
//! or difference of them overflows `f32`.
#![cfg(feature = "error-bars")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::BinaryColor, prelude::*, primitives::Rectangle,
};

fn bounds(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> DataBounds<f32, f32> {
    DataBounds {
        min_x,
        max_x,
        min_y,
        max_y,
    }
}

/// Draws one point into a `width` x `height` viewport at the origin.
fn draw(
    (x, y, error): (f32, f32, ErrorValue),
    margins: Margins,
    (width, height): (u32, u32),
    bounds: Option<DataBounds<f32, f32>>,
) -> MockDisplay<BinaryColor> {
    let mut data = ErrorBarData::<1>::new();
    data.push(ErrorPoint::new(Point2D::new(x, y), error))
        .unwrap();
    let renderer = ErrorBarRenderer::builder()
        .color(BinaryColor::On)
        .cap_width(3)
        .margins(margins)
        .build();
    let viewport = Rectangle::new(Point::zero(), Size::new(width, height));
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    match bounds {
        Some(b) => renderer.draw_with_bounds(&data, viewport, &b, &mut display),
        None => renderer.draw(&data, viewport, &mut display),
    }
    .unwrap();
    display
}

/// Rows of column `x` that are drawn.
fn rows(display: &MockDisplay<BinaryColor>, x: i32) -> Vec<i32> {
    (0..64)
        .filter(|&y| display.get_pixel(Point::new(x, y)).is_some())
        .collect()
}

#[test]
fn margins_that_leave_no_plot_area_draw_nothing() {
    let point = (5.0, 5.0, ErrorValue::symmetric(2.0).with_x(2.0));
    let b = bounds(0.0, 10.0, 0.0, 10.0);
    for (margins, size) in [
        (Margins::all(10), (15, 15)),
        (Margins::all(10), (20, 40)),
        (Margins::all(10), (40, 20)),
        (Margins::new(8, 0, 24, 5), (40, 21)),
    ] {
        for bounds in [Some(b), None] {
            let display = draw(point, margins, size, bounds);
            assert_eq!(
                display.affected_area().size,
                Size::zero(),
                "{margins:?}, {size:?}"
            );
        }
    }
}

#[test]
fn whisker_end_past_f32_max_is_placed_by_its_value() {
    // The plot area is rows 10..=53. The upper end is 3.41e38: 0.3 pixels past
    // the largest f32, so it belongs on the first row of the plot, with a cap.
    let error = ErrorValue::asymmetric(1e38, 1e36);
    for sign in [1.0, -1.0] {
        let error = if sign > 0.0 {
            error
        } else {
            ErrorValue::asymmetric(error.y_plus, error.y_minus)
        };
        let display = draw(
            (0.0, sign * 3.4e38, error),
            Margins::all(10),
            (64, 64),
            None,
        );
        let expected: Vec<i32> = (10..=53).collect();
        assert_eq!(rows(&display, 31), expected, "sign {sign}: whisker");
        assert_eq!(rows(&display, 30), [10, 53], "sign {sign}: caps");
    }
}

#[test]
fn value_further_than_f32_max_from_the_lower_bound_is_placed_by_its_value() {
    // The span is finite, `1e35 - min_y` is not. The value is 0.01 pixels past
    // the upper bound: row 0.
    let point = (5.0, 1e35, ErrorValue::symmetric(0.0));
    let b = bounds(0.0, 10.0, -f32::MAX, 0.0);
    let display = draw(point, Margins::all(0), (41, 41), Some(b));
    assert_eq!(
        display.affected_area(),
        Rectangle::new(Point::new(19, 0), Size::new(3, 1))
    );
}

#[test]
fn infinite_extent_still_runs_to_the_viewport_edge_without_a_cap() {
    let error = ErrorValue::asymmetric(0.0, f32::INFINITY);
    let b = bounds(0.0, 10.0, 0.0, 10.0);
    let display = draw((5.0, 5.0, error), Margins::all(10), (64, 64), Some(b));
    let column = display.affected_area().center().x;
    assert_eq!(rows(&display, column).first(), Some(&0));
    assert_eq!(display.get_pixel(Point::new(column - 1, 0)), None);
}

/// Three finite terms are added up for an end. Even where their sum is 1.5 times
/// the widest range, the end has its place, here in the margin, and its cap.
#[test]
fn an_end_past_f32_max_in_the_margin_keeps_its_place() {
    let error = ErrorValue::asymmetric(0.0, f32::MAX);
    let b = bounds(0.0, 10.0, -f32::MAX, f32::MAX);
    let display = draw((5.0, f32::MAX, error), Margins::all(20), (61, 61), Some(b));
    // The plot area is rows 20..=40: the value is on row 20, its end 10 above.
    let column = display.affected_area().center().x;
    assert_eq!(rows(&display, column), (10..=20).collect::<Vec<_>>());
    assert_eq!(rows(&display, column - 1), [10, 20]);
}
