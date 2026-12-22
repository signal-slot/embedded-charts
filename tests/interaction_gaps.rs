//! Zoom, pan and highlight behaviour of `interaction` that the other tests did
//! not notice being broken.

#![cfg(feature = "interaction")]

use embedded_charts::data::{bounds::FloatBounds, point::Point2D};
use embedded_charts::interaction::*;
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

/// `f32` values are 1 apart just below this and 2 apart just above it.
const P24: f32 = 16_777_216.0;

/// A Unix timestamp; `f32` values are 128 apart here.
const T: f32 = 1.7e9;

fn vp(x0: f32, x1: f32, y0: f32, y1: f32) -> DataViewport {
    DataViewport::new(FloatBounds::new(x0, x1, y0, y1).unwrap())
}

fn sq(lo: f32, hi: f32) -> DataViewport {
    vp(lo, hi, lo, hi)
}

fn vp128() -> DataViewport {
    sq(0.0, 128.0)
}

/// The centre of [`vp128`].
fn c() -> Point2D {
    Point2D::new(64.0, 64.0)
}

fn plot(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(w, h))
}

/// `(min_x, max_x, min_y, max_y)` of the visible window.
fn b(v: &DataViewport) -> (f32, f32, f32, f32) {
    let w = v.visible();
    (w.min_x, w.max_x, w.min_y, w.max_y)
}

/// The visible `(width, height)`.
fn size(v: &DataViewport) -> (f32, f32) {
    let w = v.visible();
    (w.max_x - w.min_x, w.max_y - w.min_y)
}

/// A square viewport zoomed `z` times around its centre.
fn zoomed(lo: f32, hi: f32, z: f32) -> DataViewport {
    let mut v = sq(lo, hi);
    let m = lo + (hi - lo) * 0.5;
    v.zoom(z, Point2D::new(m, m));
    v
}

/// Broken: changing the zoom limits moves or resizes a chart that already
/// respects them.
#[test]
fn new_zoom_limits_keep_a_window_already_within_them() {
    let mut v = vp128();
    v.zoom(2.0, c());
    v.set_zoom_limits(1.0, 50.0);
    assert_eq!(b(&v), (32.0, 96.0, 32.0, 96.0));
}

/// Broken: a pinch of factor 1 (no movement) changes the chart.
#[test]
fn zoom_by_one_changes_nothing() {
    let mut v = vp128();
    v.zoom(4.0, c());
    let before = v;
    v.zoom(1.0, c());
    assert_eq!(v, before);
}

/// Broken: zooming out on large values shows a wrong range, not twice the
/// range seen before.
#[test]
fn zoom_out_on_coarse_data_doubles_the_window() {
    let mut v = zoomed(P24, P24 + 4096.0, 4.0);
    v.zoom(0.5, Point2D::new(P24 + 2048.0, P24 + 2048.0));
    assert_eq!(size(&v), (2048.0, 2048.0));
}

/// Broken: the first small zoom out from the deepest zoom on timestamps jumps
/// far instead of taking two `f32` steps.
#[test]
fn tiny_zoom_out_at_the_deepest_zoom_is_a_small_step() {
    let mut v = vp(T, T + 100_000.0, 0.0, 10.0).with_zoom_limits(1.0, 1.0e9);
    let a = Point2D::new(T + 50_000.0, 5.0);
    v.zoom(1.0e9, a);
    let (w, _) = size(&v);
    v.zoom(0.99, a);
    let (n, _) = size(&v);
    assert_eq!(n - w, 256.0);
}

/// Broken: on a plot one pixel wide, dragging no longer scrolls vertically.
#[test]
fn pan_screen_on_a_one_pixel_wide_plot_pans_y() {
    let mut v = vp128();
    v.zoom(4.0, c());
    v.pan_screen(0, 8, plot(1, 129));
    assert_eq!(b(&v), (48.0, 80.0, 50.0, 82.0));
}

/// Broken: on a plot one pixel high, dragging no longer scrolls horizontally.
#[test]
fn pan_screen_on_a_one_pixel_high_plot_pans_x() {
    let mut v = vp128();
    v.zoom(4.0, c());
    v.pan_screen(8, 0, plot(129, 1));
    assert_eq!(b(&v), (46.0, 78.0, 48.0, 80.0));
}

/// Broken: an application that redraws only `highlight_bounds` leaves parts of
/// the marker on screen, or clears too much.
#[test]
fn highlight_bounds_is_the_box_around_the_marker() {
    let hit = HitResult {
        series_index: 0,
        point_index: 0,
        point: Point2D::new(0.0, 0.0),
        screen_point: Point::new(10, 10),
        distance_sq: 0,
    };
    for (size, corner, side) in [(3, 7, 7), (5, 5, 11)] {
        let style = HighlightStyle::crosshair(BinaryColor::On, size);
        assert_eq!(
            highlight_bounds(&hit, &style),
            Rectangle::new(Point::new(corner, corner), Size::new(side, side)),
            "size {size}"
        );
    }
}

/// Broken: touching a one-pixel plot reports a value at the edge of the window
/// or outside it instead of its middle.
#[test]
fn screen_to_data_on_a_one_pixel_plot_is_the_window_centre() {
    let mut v = vp128();
    v.zoom(4.0, c());
    let at = Point::new(3, 3);
    assert_eq!(
        v.screen_to_data(at, Rectangle::new(at, Size::new(1, 1))),
        c()
    );
}

/// Broken: zooming at a screen position scrolls the chart past the start of
/// the data.
#[test]
fn zoom_at_screen_stays_inside_the_full_bounds() {
    let mut v = sq(-P24, -P24 + 64.0);
    v.zoom_at_screen(1.01, Point::new(20, 20), plot(101, 101));
    let w = v.visible();
    assert!(w.min_x >= -P24 && w.min_y >= -P24, "{w:?}");
}

/// Broken: zooming all the way out leaves a sliver of the data off screen.
#[test]
fn zoom_out_at_screen_returns_to_the_full_bounds() {
    for (mut v, at) in [
        (zoomed(48.0, 80.0, 1.7), Point::new(50, 50)),
        (zoomed(-P24 - 64.0, -P24 + 64.0, 2.0), Point::new(45, 45)),
    ] {
        v.zoom_at_screen(0.5, at, plot(101, 101));
        assert_eq!(v.visible(), v.full_bounds());
    }
}

/// Broken: the data under the finger slips to the neighbouring pixel while
/// zooming.
#[test]
fn zoom_at_screen_keeps_the_data_on_its_pixel() {
    for (factor, at) in [(6.07, Point::new(20, 20)), (4.0, Point::new(5, 5))] {
        let mut v = zoomed(1.0e6, 1_000_064.0, 4.0);
        let d = v.screen_to_data(at, plot(101, 101));
        v.zoom_at_screen(factor, at, plot(101, 101));
        assert_eq!(v.data_to_screen(d, plot(101, 101)), at, "factor {factor}");
    }
}

/// Broken: the chart stops zooming in long before `f32` requires it.
#[test]
fn deepest_zoom_is_reached() {
    let mut v = sq(0.0, 10.0).with_zoom_limits(1.0, 1.0e9);
    v.zoom(1.0e9, Point2D::new(5.0, 5.0));
    // Four `f32` steps of 4.77e-7 at 5.
    let (w, h) = size(&v);
    assert!(w <= 4.0 * 4.77e-7 && h <= 4.0 * 4.77e-7, "{w} x {h}");
}

/// Broken: the application hangs when the user scrolls a deeply zoomed chart.
#[test]
fn pan_returns_at_the_deepest_zoom() {
    let mut v = vp(48.0, 80.0, -6_689_579.0, -6_566_906.0).with_zoom_limits(1.0, 1.0e9);
    v.zoom(1.0e9, Point2D::new(64.0, -6_628_242.5));

    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        v.pan(0.000_003_814_697_3, 0.5);
        done.send(()).unwrap();
    });
    // Far longer than a busy machine needs, so only a hang fails.
    finished
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("pan did not return");
}
