//! `DataViewport` where only rounding or a rare branch decides: anchors far
//! outside the window, windows a few `f32` steps wide or resting on a zoom
//! limit, drags of subnormal ranges and pixels beyond `i32`.
//!
//! The expected windows are the exact results, worked out from the window
//! before the last call; the code may be a few `f32` steps off. The section at
//! the end pins today's rounding instead, where the documentation leaves it
//! open: update those values when the rounding changes on purpose.
#![cfg(feature = "interaction")]

use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::point::Point2D;
use embedded_charts::interaction::DataViewport;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// A view of `min..max` on X; Y is 0..100 and stays out of the way.
fn view(min: f32, max: f32) -> DataViewport {
    DataViewport::new(FloatBounds::new(min, max, 0.0, 100.0).unwrap())
}

fn at_x(x: f32) -> Point2D {
    Point2D::new(x, 50.0)
}

/// A plot area `width` pixels wide and 11 high.
fn plot(width: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(width, 11))
}

fn window(view: &DataViewport) -> (f32, f32) {
    let v = view.visible();
    (v.min_x, v.max_x)
}

/// The distance from `x` to the next larger `f32` magnitude.
fn step(x: f32) -> f64 {
    let x = x.abs();
    f32::from_bits(x.to_bits() + 1) as f64 - x as f64
}

/// The window is `min..max`, each edge within three `f32` steps.
#[track_caller]
fn assert_window(view: &DataViewport, min: f32, max: f32) {
    let got = window(view);
    let slack = 3.0 * step(if min.abs() > max.abs() { min } else { max });
    assert!(
        (got.0 as f64 - min as f64).abs() <= slack && (got.1 as f64 - max as f64).abs() <= slack,
        "{got:?} is not {min:?}..{max:?}"
    );
}

// Anchors outside the window: it moves towards them by their share of the way.

#[test]
fn zoom_out_away_from_an_anchor_further_off_than_f32_max() {
    let mut v = view(0.0, 3.0e38);
    v.zoom_at_screen(10.0, Point::new(2, 5), plot(11));
    assert_window(&v, 0.54e38, 0.84e38);
    // 3.54e38 from the anchor to the left edge becomes 3.54e38 / 0.9.
    v.zoom(0.9, at_x(-3.0e38));
    assert_window(&v, 0.933_333_3e38, 1.266_666_7e38);
}

#[test]
fn a_deep_zoom_towards_an_edge_of_the_full_range_ends_beside_it() {
    let mut v = view(65_536.0, 66_560.0).with_zoom_limits(4.0, 10.0);
    v.zoom_at_screen(1.0001, Point::new(60, 5), plot(101));
    assert_window(&v, 65_920.0, 66_176.0);
    // At most 10 times: 256 wide becomes 102.4, the 384 to the anchor 153.6.
    v.zoom(3.9, at_x(65_536.0));
    assert_window(&v, 65_689.6, 65_792.0);
}

#[test]
fn zoom_by_one_does_not_move_the_window() {
    // Not by a single step for an anchor on the left.
    let mut v = view(0.0, 3.4e38).with_zoom_limits(4.0, 4.0);
    let before = window(&v);
    v.zoom(1.0, at_x(-1.0e38));
    assert_eq!(window(&v), before);

    // At the minimum zoom, after `zoom_at_screen` moved an edge by a few steps.
    let mut v = view(-1.0e8, -9.9e7).with_zoom_limits(4.0, 100.0);
    v.zoom_at_screen(1.0001, Point::new(99, 5), plot(101));
    let before = window(&v);
    v.zoom(1.0, at_x(1000.0));
    assert_window(&v, before.0, before.1);

    // The same at the maximum zoom.
    let mut v = view(15.968_75, 16.031_25);
    v.zoom_at_screen(100.0, Point::new(37, 5), plot(101));
    let before = window(&v);
    v.zoom(1.0, at_x(1.0e6));
    assert_window(&v, before.0, before.1);
}

/// Zooming in on a window that is as narrow as `f32` allows, or narrower than
/// the limit by rounding, must not send it to a far anchor.
#[test]
fn zoom_in_at_the_precision_limit_stays_beside_the_window() {
    let mut v = view(262_143.88, 262_144.38);
    v.zoom(3.0, at_x(262_144.06));
    let before = window(&v);
    v.zoom(100.0, at_x(3.0e38));
    // 4 steps of 1/32, inside or next to the window it came from.
    let after = window(&v);
    assert_eq!(after.1 - after.0, 0.125);
    assert!(
        after.0 >= before.0 && after.1 <= before.1 + 0.031_25,
        "{before:?} became {after:?}"
    );
}

/// The share of the way is tiny, but the way is 1e49 windows long.
#[test]
fn the_smallest_zoom_goes_all_the_way_to_a_very_far_anchor() {
    let mut v = view(0.0, 1.0e-40).with_zoom_limits(4.0, 1.0e9);
    v.zoom(1.0001, at_x(3.9063e-41));
    assert!(v.visible().min_x > 3.0e-41);
    v.zoom(1.000_000_1, at_x(-1.0e9));
    assert_window(&v, 0.0, 2.5e-41);
}

#[test]
fn zoom_out_at_the_minimum_zoom_does_not_go_to_a_far_anchor() {
    let mut v = view(1.0e6, 1_003_600.0).with_zoom_limits(1.5, 100.0);
    v.pan(2400.0, 0.0);
    v.zoom(1.0001, at_x(1.0e9));
    v.zoom(0.9999, at_x(-1.0e6));
    assert_window(&v, 1_001_200.0, 1_003_600.0);
}

#[test]
fn zoom_out_of_a_subnormal_range_reaches_the_minimum_zoom() {
    let mut v = view(0.0, 1.0e-38).with_zoom_limits(4.0, 100.0);
    v.zoom_at_screen(1.001, Point::new(1, 5), plot(11));
    v.zoom(0.1, at_x(-1.0e38));
    assert_window(&v, 7.5e-39, 1.0e-38);
}

// Drags and small moves.

#[test]
fn a_drag_of_a_subnormal_range_follows_the_pointer() {
    let mut v = view(0.0, 1.0e-42);
    v.zoom(2.0, at_x(0.0));
    v.pan_screen(-50, 0, plot(101));
    assert_window(&v, 2.5e-43, 7.5e-43);
}

/// A window that rounding left off the zoom limit is put back on it by a drag,
/// so that its width does not wander.
#[test]
fn a_drag_restores_the_width_at_a_zoom_limit() {
    // A window of a few thousand steps.
    let mut v = view(16_384.0, 16_400.0).with_zoom_limits(2.0, 10.0);
    v.pan(-80.0, 0.0);
    v.pan_screen(9, 0, plot(11));
    v.zoom_at_screen(1.001, Point::new(8, 5), plot(11));
    v.pan_screen(-6, 0, plot(11));
    assert_window(&v, 16_388.8, 16_396.8);

    // A window of a few steps.
    let mut v = view(0.0, 1.0e-42).with_zoom_limits(2.0, 1.0e9);
    v.zoom_at_screen(2.0, Point::new(60, 5), plot(101));
    v.zoom_at_screen(1.0e9, Point::new(35, 5), plot(101));
    let before = window(&v);
    v.pan_screen(-3, 0, plot(101));
    let after = window(&v);
    assert_eq!(after.1 - after.0, before.1 - before.0);
    // The next zoom is not taken for one from the limit either.
    v.zoom(0.5, at_x(0.0));
    assert_window(&v, 9.78e-43, 9.9e-43);
}

/// "A delta too small for `f32` to show moves the window by one step."
#[test]
fn a_tiny_pan_moves_an_almost_full_window_by_one_step() {
    let mut v = view(-1000.0, 1000.0);
    v.zoom_at_screen(1.000_000_1, Point::new(4, 5), plot(11));
    let (min, max) = window(&v);
    assert!(min > -1000.0 && max < 1000.0, "{min}..{max}");
    v.pan(-2.0e-6, 0.0);
    let one = step(999.0) as f32;
    assert_eq!(window(&v), (min - one, max - one));
}

/// "Only a window resting on a full bound, or a zero delta, does not move."
#[test]
fn a_pan_against_a_full_bound_changes_nothing() {
    let mut v = view(0.0, 1.0e38).with_zoom_limits(2.0, 4.0);
    v.zoom(2.0, at_x(-3.0e38));
    assert_eq!(v.visible().min_x, 0.0);
    let before = window(&v);
    v.pan(-2.5e28, 0.0);
    assert_eq!(window(&v), before);
}

// Pixels.

/// `zoom_at_screen` is `zoom` around the data under the pointer. Where no
/// `f32` is drawn on the pointer's pixel there is nothing to keep on it.
#[test]
fn zoom_at_a_pixel_without_a_value_is_a_plain_zoom() {
    let (min, max) = (1.7e9, 1_700_003_600.0);
    let screen = Rectangle::new(Point::zero(), Size::new(101, 101));
    let mut without_value = (0, 0);
    for i in 0..=100 {
        let at = Point::new(i, i);
        let mut v = DataViewport::new(FloatBounds::new(min, max, min, max).unwrap());
        let data = v.screen_to_data(at, screen);
        let drawn = v.data_to_screen(data, screen);
        let mut plain = v;
        plain.zoom(1.5, data);
        v.zoom_at_screen(1.5, at, screen);
        let (got, plain) = (v.visible(), plain.visible());
        if drawn.x != at.x {
            without_value.0 += 1;
            assert_eq!((got.min_x, got.max_x), (plain.min_x, plain.max_x), "{at:?}");
        }
        if drawn.y != at.y {
            without_value.1 += 1;
            assert_eq!((got.min_y, got.max_y), (plain.min_y, plain.max_y), "{at:?}");
        }
    }
    assert!(without_value.0 > 50 && without_value.1 > 50);
}

/// "`data_to_screen` maps the result back to `at`."
#[track_caller]
fn assert_round_trip(view: &DataViewport, columns: impl Iterator<Item = i32>, screen: Rectangle) {
    for x in columns {
        let at = Point::new(x, 5);
        let data = view.screen_to_data(at, screen);
        assert_eq!(view.data_to_screen(data, screen), at, "{data:?}");
    }
}

#[test]
fn every_pixel_maps_back_to_itself_when_the_edges_add_up_to_infinity() {
    for width in [101, 240, 317] {
        assert_round_trip(&view(1.5e38, 3.0e38), 0..width as i32, plot(width));
    }
}

/// Three representable steps: a third of the way is on the first of them.
#[test]
fn data_of_the_smallest_range_is_drawn_in_proportion() {
    let tiny = |n: u32| f32::from_bits(n);
    let v = view(0.0, tiny(3));
    for (n, x) in [(0, 0), (1, 100), (2, 200), (3, 300)] {
        let at = v.data_to_screen(Point2D::new(tiny(n), 0.0), plot(301));
        assert!((at.x - x).abs() <= 1, "{n} steps at {at:?}");
    }
}

/// A plot area far to the left brings positions beyond 2^31 pixels back into
/// `i32`: only the position on screen stops at its limits.
#[test]
fn an_offset_beyond_i32_is_not_cut_before_the_plot_position_is_added() {
    let v = view(0.0, 1.0);
    let screen = Rectangle::new(Point::new(-2_000_000_000, 0), Size::new(1025, 11));
    // 3 * 2^20 windows of 1024 pixels.
    let at = v.data_to_screen(Point2D::new(3_145_728.0, 0.0), screen);
    assert_eq!(at.x, (3_221_225_472_i64 - 2_000_000_000) as i32);
}

// Pins of the rounding, which the documentation leaves open.

#[test]
fn pinned_rounding() {
    // Half of the way exactly: counted from the window, not from the anchor.
    let mut v = view(0.0, 1.0e-38).with_zoom_limits(4.0, 10.0);
    v.zoom(2.0, at_x(0.0));
    assert_eq!(window(&v), (1.875e-39, 3.125e-39));

    // A window that can only grow does so towards the anchor.
    let mut v = view(0.0, 1.0e-42);
    v.zoom_at_screen(100.0, Point::new(3, 5), plot(11));
    v.zoom(3.3, at_x(0.0));
    assert_eq!(window(&v), (2.97e-43, 3.07e-43));

    // The search for a value on the pixel doubles its steps.
    let mut v = view(0.0, 10.0);
    v.zoom(1.5, at_x(10.0));
    v.zoom_at_screen(0.8, Point::new(5, 5), plot(11));
    assert_eq!(window(&v), (1.666_667_3, 10.0));

    // One step of zoom out at the maximum zoom.
    let mut v = view(0.0, 100.0);
    v.zoom_at_screen(100.0, Point::new(41, 5), plot(101));
    v.zoom(0.999_999_94, at_x(3.0e38));
    assert_eq!(window(&v), (40.589_993, 41.589_996));

    // More pixels than `f32` can count.
    let mut v = view(0.0, 10.0).with_zoom_limits(1.5, 4.0);
    v.zoom_at_screen(0.7, Point::new(9_154_023, 5), plot(16_777_217));
    assert_eq!(window(&v), (1.666_666_3, 8.333_333));
}
