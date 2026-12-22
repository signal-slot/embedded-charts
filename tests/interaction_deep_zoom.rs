//! `DataViewport` where `f32` is coarse: deep zoom never collapses the window,
//! `pan` still moves and `zoom_level` stays finite.

#![cfg(feature = "interaction")]

use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::point::Point2D;
use embedded_charts::interaction::DataViewport;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// A Unix timestamp; `f32` values are 128 apart here.
const T: f32 = 1.7e9;

fn bounds(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> FloatBounds {
    FloatBounds::new(min_x, max_x, min_y, max_y).unwrap()
}

/// Timestamps over 1000 seconds on X, an ordinary range on Y.
fn timestamps() -> DataViewport {
    DataViewport::new(bounds(T, T + 1000.0, 0.0, 10.0))
}

fn plot() -> Rectangle {
    Rectangle::new(Point::new(10, 20), Size::new(101, 101))
}

/// The window has a size, lies inside the full bounds and `zoom_level` is the
/// finite zoom it really has.
#[track_caller]
fn assert_open(v: &DataViewport) {
    let (w, f) = (v.visible(), v.full_bounds());
    assert!(w.min_x < w.max_x && w.min_y < w.max_y, "collapsed: {w:?}");
    assert!(w.min_x >= f.min_x && w.max_x <= f.max_x, "{w:?} outside");
    assert!(w.min_y >= f.min_y && w.max_y <= f.max_y, "{w:?} outside");
    let z = v.zoom_level();
    assert!(z.is_finite(), "zoom_level {z}");
    assert_eq!(z, (f.max_x - f.min_x) / (w.max_x - w.min_x));
}

#[test]
fn deep_zoom_on_timestamps_keeps_a_window() {
    let mut v = timestamps();
    v.zoom(100.0, Point2D::new(T + 500.0, 5.0));
    assert_open(&v);
    // Zoomed as far as `f32` allows, and it says how far.
    assert!(
        v.zoom_level() > 1.0 && v.zoom_level() < 100.0,
        "{}",
        v.zoom_level()
    );
    // The other axis is not limited by the coarse one.
    let w = v.visible();
    assert!((w.max_y - w.min_y - 0.1).abs() < 1e-5, "{w:?}");

    // Asking for more changes nothing further.
    let at_limit = v.visible();
    v.zoom(100.0, Point2D::new(T + 500.0, 5.0));
    let w = v.visible();
    assert_eq!((w.min_x, w.max_x), (at_limit.min_x, at_limit.max_x));
}

#[test]
fn deep_zoom_on_a_coarse_y_axis_keeps_a_window() {
    let mut v = DataViewport::new(bounds(0.0, 10.0, T, T + 1000.0));
    v.zoom(100.0, Point2D::new(5.0, T + 500.0));
    assert_open(&v);
}

#[test]
fn zoom_at_screen_and_limits_keep_a_window() {
    for column in [0, 1, 33, 50, 99, 100] {
        let mut v = timestamps();
        for _ in 0..50 {
            v.zoom_at_screen(1.7, Point::new(10 + column, 40), plot());
            assert_open(&v);
        }
        v.set_zoom_limits(50.0, 80.0);
        assert_open(&v);
        v.reset();
        assert_open(&v);
    }
}

#[test]
fn every_magnitude_keeps_a_window() {
    for start in [-3.0e38, -T, -1.0e8, -16_777_216.0, 1.0e6, 1.0e8, T, 3.0e38] {
        let size = if start < 0.0 { -start } else { start };
        // From a few `f32` steps to many.
        for relative in [2.0e-7, 1.0e-6, 1.0e-5, 1.0e-3] {
            let full = bounds(start, start + size * relative, -1.0, 1.0);
            for part in [0.0, 0.3, 1.0] {
                let mut v = DataViewport::new(full).with_zoom_limits(1.0, 1.0e9);
                let anchor = Point2D::new(start + size * relative * part, 0.0);
                for _ in 0..12 {
                    v.zoom(7.0, anchor);
                    assert_open(&v);
                    v.pan(1.0, 0.0);
                    assert_open(&v);
                    v.pan(-size, 0.0);
                    assert_open(&v);
                }
            }
        }
    }
}

#[test]
fn panning_a_fine_window_to_coarse_values_keeps_a_window() {
    // A window 1 wide is fine near 100 and has no size near 1e9.
    let mut v = DataViewport::new(bounds(0.0, 1.0e9, 0.0, 10.0)).with_zoom_limits(1.0, 1.0e9);
    v.zoom(1.0e9, Point2D::new(100.0, 5.0));
    assert_open(&v);
    v.pan(9.0e8, 0.0);
    assert_open(&v);
    assert!(v.visible().min_x >= 9.0e8);
}

#[test]
fn small_pans_move_one_step_in_the_asked_direction() {
    let mut v = timestamps();
    v.zoom(100.0, Point2D::new(T + 500.0, 5.0));

    for dx in [10.0, -10.0, 1.0e-30, -1.0e-30] {
        let before = v.visible();
        v.pan(dx, 0.0);
        let after = v.visible();
        if dx > 0.0 {
            assert!(
                after.min_x > before.min_x && after.max_x > before.max_x,
                "{dx}"
            );
        } else {
            assert!(
                after.min_x < before.min_x && after.max_x < before.max_x,
                "{dx}"
            );
        }
        assert_eq!(after.max_x - after.min_x, before.max_x - before.min_x);
        assert_open(&v);
    }

    // Zero does not move, and the bounds stop the window.
    let before = v.visible();
    v.pan(0.0, 0.0);
    v.pan(-0.0, -0.0);
    assert_eq!(v.visible(), before);
    for _ in 0..20 {
        v.pan(1.0, 0.0);
    }
    assert_eq!(v.visible().max_x, v.full_bounds().max_x);
    for _ in 0..20 {
        v.pan(-1.0, 0.0);
    }
    assert_eq!(v.visible().min_x, v.full_bounds().min_x);
}

#[test]
fn a_one_pixel_drag_moves_the_window() {
    let mut v = timestamps();
    v.zoom(100.0, Point2D::new(T + 500.0, 5.0));
    let before = v.visible();
    v.pan_screen(-1, 0, plot());
    assert!(v.visible().min_x > before.min_x);
    v.pan_screen(1, 0, plot());
    assert_eq!(v.visible().min_x, before.min_x);
}

#[test]
fn small_zoom_out_factors_leave_the_limit() {
    for factor in [0.99, 0.9, 0.8] {
        let mut v = timestamps();
        v.zoom(100.0, Point2D::new(T + 500.0, 5.0));
        for _ in 0..40 {
            v.zoom(factor, Point2D::new(T + 500.0, 5.0));
            assert_open(&v);
        }
        assert_eq!(v.zoom_level(), 1.0, "{factor}");
    }
}

#[test]
fn zoom_level_is_finite_for_huge_ranges() {
    let mut v = DataViewport::new(bounds(-3.0e38, 3.0e38, -3.0e38, 3.0e38));
    assert_eq!(v.zoom_level(), 1.0);
    v.zoom(2.0, Point2D::new(0.0, 0.0));
    // The width does not fit an `f32`: the window stays, and it says so.
    assert_eq!(v.visible(), v.full_bounds());
    assert_eq!(v.zoom_level(), 1.0);
    v.set_zoom_limits(4.0, 8.0);
    assert_eq!(v.zoom_level(), 1.0);
}

#[test]
fn subtracting_an_offset_gives_the_full_zoom() {
    let mut v = DataViewport::new(bounds(0.0, 1000.0, 0.0, 10.0));
    v.zoom(100.0, Point2D::new(500.0, 5.0));
    assert!((v.zoom_level() - 100.0).abs() < 1e-3);
}
