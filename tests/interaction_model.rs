//! Minimal `DataViewport` sequences found by comparing random zooms, drags and
//! pixel mappings with an exact model. The expected values are the exact ones.
#![cfg(feature = "interaction")]

use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::point::Point2D;
use embedded_charts::interaction::DataViewport;
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn view(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> DataViewport {
    DataViewport::new(FloatBounds::new(min_x, max_x, min_y, max_y).unwrap())
}

fn plot(width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(0, 0), Size::new(width, height))
}

/// Whether `got` is `want` within a millionth of `scale`.
fn near(got: f32, want: f32, scale: f32) -> bool {
    (got as f64 - want as f64).abs() <= scale as f64 * 1.0e-6
}

fn assert_x(view: &DataViewport, min: f32, max: f32) {
    let (v, full) = (view.visible(), view.full_bounds());
    let scale = full.max_x.abs().max(full.min_x.abs());
    assert!(
        near(v.min_x, min, scale) && near(v.max_x, max, scale),
        "x {:e}..{:e} is not {min:e}..{max:e}",
        v.min_x,
        v.max_x
    );
}

fn assert_y(view: &DataViewport, min: f32, max: f32) {
    let v = view.visible();
    assert!(
        near(v.min_y, min, 10.0) && near(v.max_y, max, 10.0),
        "y {}..{} is not {min}..{max}",
        v.min_y,
        v.max_y
    );
}

// Zooming around an anchor far outside the window.

#[test]
fn zoom_goes_to_the_end_nearest_to_a_far_anchor() {
    let mut v = view(-3.0e38, 0.0, 0.0, 10.0);
    v.zoom(1.4, Point2D::new(3.0e38, 0.0));
    assert_x(&v, -3.0e38 / 1.4, 0.0);
}

#[test]
fn zoom_around_an_anchor_that_overflows_when_counted_in_windows() {
    let mut v = view(0.0, 0.1, 0.0, 10.0);
    v.zoom(2.0, Point2D::new(3.0e38, 0.0));
    assert_x(&v, 0.05, 0.1);
}

#[test]
fn zoom_that_the_limits_forbid_does_not_move_towards_a_far_anchor() {
    let mut v = view(0.0, 10.0, 0.0, 10.0).with_zoom_limits(4.0, 4.0);
    let before = v.visible();
    v.zoom(2.0, Point2D::new(1.0e9, 5.0));
    assert_eq!(v.visible(), before);
}

#[test]
fn zoom_at_maximum_zoom_does_not_move_towards_a_far_anchor() {
    for anchor in [1.0e3, 1.0e5, 1.0e6, -1.0e6] {
        for i in 0..200 {
            let mut v = view(0.0, 10.0, 0.0, 10.0);
            v.zoom(100.0, Point2D::new(2.0 + 0.03 * i as f32, 5.0));
            let before = v.visible();
            v.zoom(2.0, Point2D::new(anchor, 5.0));
            assert_x(&v, before.min_x, before.max_x);
        }
    }
}

// Pointers over data beyond `f32`.

#[test]
fn zoom_at_a_pixel_beyond_f32_zooms_both_axes() {
    let mut v = view(0.0, 1.0e38, 0.0, 10.0);
    v.zoom_at_screen(2.0, Point::new(5, 0), plot(2, 2));
    assert_x(&v, 0.5e38, 1.0e38);
    assert_y(&v, 5.0, 10.0);
}

#[test]
fn a_plot_one_pixel_wide_shows_the_middle_of_a_very_wide_range() {
    let mut v = view(-2.0e38, 3.0e38, 0.0, 10.0);
    let data = v.screen_to_data(Point::new(0, 0), plot(1, 2));
    assert!(near(data.x, 0.5e38, 3.0e38), "{data:?}");
    v.zoom_at_screen(2.0, Point::new(0, 0), plot(1, 2));
    assert_y(&v, 5.0, 10.0);
}

#[test]
fn a_pixel_beyond_f32_maps_back_to_itself() {
    let v = view(1.0e38, 2.0e38, 0.0, 10.0);
    let at = Point::new(-5, 0);
    let data = v.screen_to_data(at, plot(2, 2));
    assert!(data.x.is_finite(), "{data:?}");
    assert_eq!(v.data_to_screen(data, plot(2, 2)), at);
}

// Drags over very wide and very narrow ranges.

#[test]
fn a_vertical_drag_works_beside_a_range_wider_than_f32() {
    let mut v = view(-2.0e38, 2.0e38, 0.0, 10.0);
    v.zoom(2.0, Point2D::new(0.0, 5.0));
    v.pan_screen(0, 1, plot(11, 11));
    assert_x(&v, -2.0e38, 2.0e38);
    assert_y(&v, 3.0, 8.0);
}

#[test]
fn a_drag_moves_a_subnormal_range() {
    let mut v = view(0.0, 1.0e-42, 0.0, 10.0);
    v.zoom(2.0, Point2D::new(0.0, 0.0));
    v.pan_screen(-10_000, 0, plot(20_001, 2));
    assert!(v.visible().min_x > 2.0e-43, "{:?}", v.visible());
}

// Pixels beyond 2^24 and at the `i32` limits.

#[test]
fn the_maximum_is_on_the_top_row_of_a_very_high_plot() {
    let v = view(0.0, 10.0, 0.0, 10.0);
    let at = v.data_to_screen(Point2D::new(0.0, 10.0), plot(2, 16_777_220));
    assert_eq!(at, Point::new(0, 0));
}

#[test]
fn a_very_distant_point_stops_at_the_i32_limits() {
    let v = view(0.0, 10.0, 0.0, 10.0);
    let screen = Rectangle::new(Point::new(100, -100), Size::new(11, 11));
    let at = v.data_to_screen(Point2D::new(-1.0e30, -1.0e30), screen);
    assert_eq!(at, Point::new(i32::MIN, i32::MAX));
}

// The pixel correction next to `f32::MAX`.

#[test]
fn the_pixel_correction_keeps_the_zoom_at_f32_max() {
    let mut v = view(0.0, f32::MAX, 0.0, 10.0);
    v.zoom_at_screen(10.0, Point::new(3, 0), plot(4, 2));
    v.zoom_at_screen(0.2, Point::new(1, 0), plot(4, 2));
    let x = v.visible();
    assert!(
        near(x.max_x - x.min_x, 0.5 * f32::MAX, f32::MAX),
        "{:e}..{:e}",
        x.min_x,
        x.max_x
    );
}
