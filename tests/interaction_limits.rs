//! `DataViewport` with bounds near the `f32` limit.
#![cfg(feature = "interaction")]

use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::point::Point2D;
use embedded_charts::interaction::DataViewport;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// The same bounds in both directions.
fn square(min: f32, max: f32) -> DataViewport {
    DataViewport::new(FloatBounds::new(min, max, min, max).unwrap())
}

/// Pixel spans of 100.
fn screen() -> Rectangle {
    Rectangle::new(Point::new(0, 0), Size::new(101, 101))
}

fn close(got: f32, want: f32) -> bool {
    let difference = got - want;
    let allowed = if want < 0.0 { -want } else { want } * 1.0e-5;
    difference <= allowed && difference >= -allowed
}

fn assert_window(view: &DataViewport, min: f32, max: f32) {
    let v = view.visible();
    assert!(
        close(v.min_x, min) && close(v.max_x, max) && close(v.min_y, min) && close(v.max_y, max),
        "{v:?} is not {min:e}..{max:e}"
    );
}

#[test]
fn set_zoom_limits_keeps_the_centre() {
    let mut view = square(2.0e38, 3.0e38);
    view.set_zoom_limits(4.0, 200.0);
    assert_window(&view, 2.375e38, 2.625e38);
}

#[test]
fn with_zoom_limits_keeps_the_centre() {
    let view = square(2.0e38, 3.0e38).with_zoom_limits(4.0, 200.0);
    assert_window(&view, 2.375e38, 2.625e38);
}

#[test]
fn reset_centres_the_window() {
    let mut view = square(2.0e38, 3.0e38).with_zoom_limits(4.0, 200.0);
    view.pan(1.0e38, 1.0e38);
    view.reset();
    assert_window(&view, 2.375e38, 2.625e38);
}

#[test]
fn a_drag_beyond_f32_ends_at_the_bounds() {
    let mut view = square(0.0, 3.0e38);
    view.zoom(1.5, Point2D::new(0.0, 0.0));
    assert_window(&view, 0.0, 2.0e38);

    // Towards the upper bounds, back to the lower ones and up again.
    view.pan_screen(-1000, 1000, screen());
    assert_window(&view, 1.0e38, 3.0e38);
    view.pan_screen(1000, -1000, screen());
    assert_window(&view, 0.0, 2.0e38);
    view.pan_screen(-1000, 1000, screen());
    assert_window(&view, 1.0e38, 3.0e38);
}

#[test]
fn a_point_outside_the_window_maps_outside_the_screen() {
    let view = square(-1.5e38, 1.5e38);
    let at = view.data_to_screen(Point2D::new(3.0e38, 3.0e38), screen());
    assert!(
        (149..=151).contains(&at.x) && (-51..=-49).contains(&at.y),
        "{at:?}"
    );
}

#[test]
fn a_pixel_outside_the_screen_has_a_finite_value() {
    let view = square(-1.5e38, 1.5e38);
    let value = view.screen_to_data(Point::new(131, -31), screen());
    assert!(
        close(value.x, 2.43e38) && close(value.y, 2.43e38),
        "{value:?}"
    );
    assert_eq!(view.data_to_screen(value, screen()), Point::new(131, -31));
}

#[test]
fn a_pixel_of_a_range_wider_than_f32_has_a_value() {
    let view = square(-3.0e38, 3.0e38);
    // Column 75 and row 25 are both three quarters of the way up.
    let value = view.screen_to_data(Point::new(75, 25), screen());
    assert!(
        close(value.x, 1.5e38) && close(value.y, 1.5e38),
        "{value:?}"
    );
}

#[test]
fn zoom_around_an_anchor_far_above_the_window() {
    let mut view = square(-1.5e38, 1.5e38);
    view.zoom(2.0, Point2D::new(3.0e38, 3.0e38));
    assert_window(&view, 0.0, 1.5e38);
}

#[test]
fn zoom_at_a_pixel_far_outside_the_screen_goes_towards_it() {
    let mut view = square(-1.5e38, 1.5e38);
    view.zoom_at_screen(2.0, Point::new(131, -31), screen());
    assert_window(&view, 0.0, 1.5e38);
}

#[test]
fn a_small_zoom_in_at_a_far_pixel_goes_towards_it() {
    for factor in [1.0, 1.01, 1.05, 1.1] {
        let mut view = square(-1.5e38, 1.5e38);
        view.zoom(4.0, Point2D::new(0.0, 0.0));
        // The data there is 3.375e38 on both axes.
        view.zoom_at_screen(factor, Point::new(500, -400), screen());
        // The anchor stays put and the window shrinks towards it.
        let anchor = 3.375e38_f32;
        // Divided term by term: `anchor + 3.75e37` does not fit in `f32`.
        let low = anchor - anchor / factor - 3.75e37 / factor;
        assert_window(&view, low, low + 7.5e37 / factor);
    }
}

#[test]
fn zoom_around_an_anchor_beyond_any_fraction_of_the_window() {
    // In a window 0.5 wide the anchor's position does not fit in `f32`.
    let mut view = square(0.0, 1.0);
    view.zoom(2.0, Point2D::new(0.0, 0.0));
    view.zoom(2.0, Point2D::new(3.0e38, 3.0e38));
    assert_window(&view, 0.75, 1.0);
}
