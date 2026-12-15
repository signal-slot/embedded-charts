//! Exact behaviour of `interaction`: viewport zoom/pan, coordinate transforms
//! and nearest-point hit testing. Drawing is covered by
//! `interaction_draw_calls.rs`. These pins guard later stack-use cuts.
//!
//! All values are dyadic (exactly representable in `f32`) so the comparisons
//! are exact.

#![cfg(feature = "interaction")]

use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::point::Point2D;
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::interaction::{
    find_nearest_point, DataViewport, HighlightShape, HighlightStyle, HitResult, PointSeriesSet,
    DEFAULT_MAX_ZOOM, DEFAULT_MIN_ZOOM,
};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

fn bounds(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> FloatBounds {
    FloatBounds::new(min_x, max_x, min_y, max_y).unwrap()
}

fn b(v: &DataViewport) -> (f32, f32, f32, f32) {
    let r = v.visible();
    (r.min_x, r.max_x, r.min_y, r.max_y)
}

/// 0..128 on both axes.
fn vp128() -> DataViewport {
    DataViewport::new(bounds(0.0, 128.0, 0.0, 128.0))
}

/// 129x129 pixels at (10, 20): pixel spans of 128, so one pixel = one unit.
fn screen() -> Rectangle {
    Rectangle::new(Point::new(10, 20), Size::new(129, 129))
}

#[test]
fn new_shows_everything() {
    let v = vp128();
    assert_eq!(b(&v), (0.0, 128.0, 0.0, 128.0));
    assert_eq!(v.full_bounds(), bounds(0.0, 128.0, 0.0, 128.0));
    assert_eq!(v.zoom_level(), 1.0);
    assert_eq!(v.zoom_limits(), (DEFAULT_MIN_ZOOM, DEFAULT_MAX_ZOOM));
    assert_eq!((DEFAULT_MIN_ZOOM, DEFAULT_MAX_ZOOM), (1.0, 100.0));
}

#[test]
fn zoom_limits_builder_and_sanitising() {
    let v = vp128().with_zoom_limits(2.0, 8.0);
    assert_eq!(v.zoom_limits(), (2.0, 8.0));
    // min_zoom 2 re-clamps the window around its centre.
    assert_eq!(b(&v), (32.0, 96.0, 32.0, 96.0));
    assert_eq!(v.zoom_level(), 2.0);

    // min below 1 is raised to 1; max below min is raised to min.
    assert_eq!(
        vp128().with_zoom_limits(0.5, 0.25).zoom_limits(),
        (1.0, 1.0)
    );
    assert_eq!(vp128().with_zoom_limits(3.0, 2.0).zoom_limits(), (3.0, 3.0));
    // Non-finite limits keep the previous value.
    let v = vp128().with_zoom_limits(f32::NAN, f32::INFINITY);
    assert_eq!(v.zoom_limits(), (1.0, 100.0));
    let v = vp128()
        .with_zoom_limits(2.0, 4.0)
        .with_zoom_limits(f32::NAN, f32::NAN);
    assert_eq!(v.zoom_limits(), (2.0, 4.0));
}

#[test]
fn set_zoom_limits_reclamps_window() {
    let mut v = vp128();
    v.zoom(8.0, Point2D::new(64.0, 64.0));
    assert_eq!(b(&v), (56.0, 72.0, 56.0, 72.0));
    v.set_zoom_limits(1.0, 4.0);
    assert_eq!(b(&v), (48.0, 80.0, 48.0, 80.0));
    assert_eq!(v.zoom_level(), 4.0);
}

#[test]
fn zoom_in_keeps_anchor_fraction() {
    let mut v = vp128();
    v.zoom(2.0, Point2D::new(32.0, 96.0));
    // Anchor at 1/4 of x and 3/4 of y stays there.
    assert_eq!(b(&v), (16.0, 80.0, 48.0, 112.0));
    assert_eq!(v.zoom_level(), 2.0);
    v.zoom(2.0, Point2D::new(32.0, 64.0));
    assert_eq!(b(&v), (24.0, 56.0, 56.0, 88.0));
    assert_eq!(v.zoom_level(), 4.0);
}

#[test]
fn zoom_out_and_clamp_to_full_bounds() {
    let mut v = vp128();
    v.zoom(4.0, Point2D::new(64.0, 64.0));
    assert_eq!(b(&v), (48.0, 80.0, 48.0, 80.0));
    v.zoom(0.5, Point2D::new(64.0, 64.0));
    assert_eq!(b(&v), (32.0, 96.0, 32.0, 96.0));
    // Zooming out past the full bounds is limited by min zoom.
    v.zoom(0.0625, Point2D::new(64.0, 64.0));
    assert_eq!(b(&v), (0.0, 128.0, 0.0, 128.0));
    // Anchor near the edge: shifted back inside.
    let mut v = vp128();
    v.zoom(4.0, Point2D::new(0.0, 128.0));
    assert_eq!(b(&v), (0.0, 32.0, 96.0, 128.0));
}

#[test]
fn zoom_clamped_to_max_zoom() {
    let mut v = vp128().with_zoom_limits(1.0, 4.0);
    v.zoom(64.0, Point2D::new(64.0, 64.0));
    assert_eq!(b(&v), (48.0, 80.0, 48.0, 80.0));
    assert_eq!(v.zoom_level(), 4.0);
    let mut v = vp128();
    v.zoom(1024.0, Point2D::new(64.0, 64.0));
    // Window is full / 100 = 1.28 wide; the level is within f32 rounding of 100.
    assert!((v.zoom_level() - 100.0).abs() < 1e-3);
}

#[test]
fn zoom_ignores_bad_input() {
    let mut v = vp128();
    v.zoom(2.0, Point2D::new(64.0, 64.0));
    let before = v;
    v.zoom(0.0, Point2D::new(64.0, 64.0));
    v.zoom(-2.0, Point2D::new(64.0, 64.0));
    v.zoom(f32::NAN, Point2D::new(64.0, 64.0));
    v.zoom(f32::INFINITY, Point2D::new(64.0, 64.0));
    v.zoom(2.0, Point2D::new(f32::NAN, 64.0));
    v.zoom(2.0, Point2D::new(64.0, f32::INFINITY));
    assert_eq!(v, before);
}

#[test]
fn pan_moves_and_clamps() {
    let mut v = vp128();
    v.zoom(4.0, Point2D::new(64.0, 64.0));
    v.pan(8.0, -16.0);
    assert_eq!(b(&v), (56.0, 88.0, 32.0, 64.0));
    v.pan(1000.0, 1000.0);
    assert_eq!(b(&v), (96.0, 128.0, 96.0, 128.0));
    v.pan(-1000.0, -1000.0);
    assert_eq!(b(&v), (0.0, 32.0, 0.0, 32.0));
    // At full zoom out, panning does nothing.
    let mut v = vp128();
    v.pan(10.0, 10.0);
    assert_eq!(b(&v), (0.0, 128.0, 0.0, 128.0));
    // Non-finite deltas are ignored.
    let mut v = vp128();
    v.zoom(2.0, Point2D::new(64.0, 64.0));
    let before = v;
    v.pan(f32::NAN, 1.0);
    v.pan(1.0, f32::INFINITY);
    assert_eq!(v, before);
}

#[test]
fn pan_screen_follows_pointer() {
    let mut v = vp128();
    v.zoom(4.0, Point2D::new(64.0, 64.0));
    // 32 units over 128 px: 0.25 unit per pixel.
    v.pan_screen(8, 8, screen());
    // Drag right -> smaller X; drag down -> larger Y.
    assert_eq!(b(&v), (46.0, 78.0, 50.0, 82.0));
    v.pan_screen(-8, -8, screen());
    assert_eq!(b(&v), (48.0, 80.0, 48.0, 80.0));
    // A one-pixel-wide screen has no span: no movement.
    let before = v;
    v.pan_screen(5, 5, Rectangle::new(Point::zero(), Size::new(1, 1)));
    assert_eq!(v, before);
}

#[test]
fn reset_restores_full_or_min_zoom() {
    let mut v = vp128();
    v.zoom(8.0, Point2D::new(10.0, 10.0));
    v.reset();
    assert_eq!(b(&v), (0.0, 128.0, 0.0, 128.0));
    let mut v = vp128().with_zoom_limits(2.0, 8.0);
    v.zoom(8.0, Point2D::new(10.0, 10.0));
    v.reset();
    assert_eq!(b(&v), (32.0, 96.0, 32.0, 96.0));
}

#[test]
fn contains_includes_edges() {
    let mut v = vp128();
    v.zoom(4.0, Point2D::new(64.0, 64.0));
    assert!(v.contains(Point2D::new(48.0, 48.0)));
    assert!(v.contains(Point2D::new(80.0, 80.0)));
    assert!(v.contains(Point2D::new(64.0, 50.0)));
    assert!(!v.contains(Point2D::new(47.9, 64.0)));
    assert!(!v.contains(Point2D::new(64.0, 80.5)));
    assert!(!v.contains(Point2D::new(f32::NAN, 64.0)));
}

#[test]
fn data_to_screen_mapping() {
    let v = vp128();
    let s = screen();
    assert_eq!(
        v.data_to_screen(Point2D::new(0.0, 0.0), s),
        Point::new(10, 148)
    );
    assert_eq!(
        v.data_to_screen(Point2D::new(128.0, 128.0), s),
        Point::new(138, 20)
    );
    assert_eq!(
        v.data_to_screen(Point2D::new(64.0, 64.0), s),
        Point::new(74, 84)
    );
    // Floors toward -inf.
    assert_eq!(
        v.data_to_screen(Point2D::new(0.5, 0.5), s),
        Point::new(10, 148)
    );
    assert_eq!(
        v.data_to_screen(Point2D::new(1.75, 1.25), s),
        Point::new(11, 147)
    );
    // Outside the window maps outside the screen.
    assert_eq!(
        v.data_to_screen(Point2D::new(-4.0, 132.0), s),
        Point::new(6, 16)
    );
    assert_eq!(
        v.data_to_screen(Point2D::new(-0.5, 0.0), s),
        Point::new(9, 148)
    );

    // Zoomed: 32 units over 128 px = 4 px per unit.
    let mut z = vp128();
    z.zoom(4.0, Point2D::new(64.0, 64.0));
    assert_eq!(
        z.data_to_screen(Point2D::new(48.0, 48.0), s),
        Point::new(10, 148)
    );
    assert_eq!(
        z.data_to_screen(Point2D::new(50.0, 79.0), s),
        Point::new(18, 24)
    );
}

#[test]
fn data_to_screen_degenerate() {
    // Zero-sized screen: spans clamp to 0 so everything lands on the origin.
    let v = vp128();
    let s = Rectangle::new(Point::new(5, 7), Size::new(0, 0));
    assert_eq!(
        v.data_to_screen(Point2D::new(64.0, 64.0), s),
        Point::new(5, 7)
    );
    // Degenerate data range: normalised position 0.5.
    let v = DataViewport::new(bounds(3.0, 3.0, 0.0, 128.0));
    assert_eq!(
        v.data_to_screen(Point2D::new(3.0, 0.0), screen()),
        Point::new(74, 148)
    );
    assert_eq!(v.zoom_level(), 1.0);
}

#[test]
fn screen_to_data_inverts() {
    let v = vp128();
    let s = screen();
    assert_eq!(
        v.screen_to_data(Point::new(10, 148), s),
        Point2D::new(0.0, 0.0)
    );
    assert_eq!(
        v.screen_to_data(Point::new(138, 20), s),
        Point2D::new(128.0, 128.0)
    );
    assert_eq!(
        v.screen_to_data(Point::new(74, 84), s),
        Point2D::new(64.0, 64.0)
    );
    // Not clamped.
    assert_eq!(
        v.screen_to_data(Point::new(0, 158), s),
        Point2D::new(-10.0, -10.0)
    );
    let mut z = vp128();
    z.zoom(4.0, Point2D::new(64.0, 64.0));
    assert_eq!(
        z.screen_to_data(Point::new(18, 24), s),
        Point2D::new(50.0, 79.0)
    );
    for px in [(10, 148), (42, 100), (138, 20), (77, 33)] {
        let p = Point::new(px.0, px.1);
        let d = z.screen_to_data(p, s);
        assert_eq!(z.data_to_screen(d, s), p);
    }
    // No pixel span: centre of the window.
    let tiny = Rectangle::new(Point::new(3, 3), Size::new(1, 1));
    assert_eq!(
        v.screen_to_data(Point::new(3, 3), tiny),
        Point2D::new(64.0, 64.0)
    );
}

#[test]
fn zoom_at_screen_uses_screen_anchor() {
    let mut v = vp128();
    v.zoom_at_screen(2.0, Point::new(42, 52), screen());
    // Pixel (42, 52) is data (32, 96).
    assert_eq!(b(&v), (16.0, 80.0, 48.0, 112.0));
}

#[test]
fn degenerate_full_bounds() {
    let mut v = DataViewport::new(bounds(5.0, 5.0, 0.0, 128.0));
    v.zoom(2.0, Point2D::new(5.0, 64.0));
    assert_eq!(b(&v), (5.0, 5.0, 32.0, 96.0));
    assert_eq!(v.zoom_level(), 1.0);
}

// ---- hit testing ----

fn hit(
    series_index: usize,
    point_index: usize,
    p: (f32, f32),
    sp: (i32, i32),
    d: u32,
) -> HitResult {
    HitResult {
        series_index,
        point_index,
        point: Point2D::new(p.0, p.1),
        screen_point: Point::new(sp.0, sp.1),
        distance_sq: d,
    }
}

#[test]
fn nearest_in_array_of_slices() {
    let a = [
        Point2D::new(0.0, 0.0),
        Point2D::new(64.0, 64.0),
        Point2D::new(100.0, 100.0),
    ];
    let c = [Point2D::new(66.0, 64.0), Point2D::new(10.0, 120.0)];
    let set: [&[Point2D]; 2] = [&a, &c];
    let v = vp128();
    let s = screen();
    // Query exactly on a[1] -> screen (74, 84).
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(74, 84), 10),
        Some(hit(0, 1, (64.0, 64.0), (74, 84), 0))
    );
    // Query 1px right of a[1]: c[0] at (76, 84) is 1px away too? dx=2 -> a wins.
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(75, 84), 10),
        Some(hit(0, 1, (64.0, 64.0), (74, 84), 1))
    );
    // Closer to c[0].
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(77, 85), 10),
        Some(hit(1, 0, (66.0, 64.0), (76, 84), 2))
    );
    // Dyadic query on third point of series 0 with an offset of (3, 4).
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(113, 52), 5),
        Some(hit(0, 2, (100.0, 100.0), (110, 48), 25))
    );
}

#[test]
fn hit_distance_threshold_is_inclusive() {
    let a = [Point2D::new(64.0, 64.0)];
    let set: [&[Point2D]; 1] = [&a];
    let v = vp128();
    let s = screen();
    // Distance 5 exactly (3, 4).
    assert!(find_nearest_point(&set, &v, s, Point::new(77, 88), 5).is_some());
    assert_eq!(find_nearest_point(&set, &v, s, Point::new(77, 88), 4), None);
    // Zero threshold only matches exact pixel.
    assert!(find_nearest_point(&set, &v, s, Point::new(74, 84), 0).is_some());
    assert_eq!(find_nearest_point(&set, &v, s, Point::new(75, 84), 0), None);
}

#[test]
fn ties_go_to_lowest_series_then_point() {
    let p = Point2D::new(64.0, 64.0);
    let a = [Point2D::new(0.0, 0.0), p, p];
    let c = [p];
    let set: [&[Point2D]; 2] = [&a, &c];
    let v = vp128();
    let s = screen();
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(74, 84), 3),
        Some(hit(0, 1, (64.0, 64.0), (74, 84), 0))
    );
    // Equidistant points (one pixel either side): the first one wins.
    let a = [Point2D::new(63.0, 64.0), Point2D::new(65.0, 64.0)];
    let set: [&[Point2D]; 1] = [&a];
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(74, 84), 3),
        Some(hit(0, 0, (63.0, 64.0), (73, 84), 1))
    );
    let c = [Point2D::new(65.0, 64.0)];
    let set: [&[Point2D]; 2] = [&c, &a];
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(74, 84), 3),
        Some(hit(0, 0, (65.0, 64.0), (75, 84), 1))
    );
}

#[test]
fn invisible_and_nan_points_are_ignored() {
    let mut v = vp128();
    v.zoom(4.0, Point2D::new(64.0, 64.0)); // window 48..80
    let a = [
        Point2D::new(10.0, 10.0),
        Point2D::new(f32::NAN, 60.0),
        Point2D::new(60.0, f32::NAN),
        Point2D::new(56.0, 56.0),
    ];
    let set: [&[Point2D]; 1] = [&a];
    let s = screen();
    // (56, 56): 8 units * 4 px = 32 px from the corner.
    let expected = hit(0, 3, (56.0, 56.0), (42, 116), 0);
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(42, 116), 1000),
        Some(expected)
    );
    // Query at where (10, 10) would sit in an unzoomed view: still no match
    // for the invisible point.
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(-30, 300), 2),
        None
    );
}

#[test]
fn empty_inputs_miss() {
    let v = vp128();
    let s = screen();
    let none: [&[Point2D]; 0] = [];
    assert_eq!(
        find_nearest_point(&none, &v, s, Point::new(0, 0), 100),
        None
    );
    let empty: [Point2D; 0] = [];
    let set: [&[Point2D]; 2] = [&empty, &empty];
    assert_eq!(
        find_nearest_point(&set, &v, s, Point::new(0, 0), 1000),
        None
    );
    let series = StaticDataSeries::<Point2D, 4>::new();
    assert_eq!(
        find_nearest_point(&series, &v, s, Point::new(0, 0), 1000),
        None
    );
}

#[test]
fn static_series_set() {
    let mut series = StaticDataSeries::<Point2D, 8>::new();
    series.push(Point2D::new(0.0, 0.0)).unwrap();
    series.push(Point2D::new(64.0, 64.0)).unwrap();
    series.push(Point2D::new(128.0, 128.0)).unwrap();
    assert_eq!(series.series_count(), 1);
    assert_eq!(series.series_points(0).len(), 3);
    assert!(series.series_points(1).is_empty());
    let v = vp128();
    let s = screen();
    assert_eq!(
        find_nearest_point(&series, &v, s, Point::new(136, 22), 4),
        Some(hit(0, 2, (128.0, 128.0), (138, 20), 8))
    );
    assert_eq!(
        find_nearest_point(&series, &v, s, Point::new(10, 148), 0),
        Some(hit(0, 0, (0.0, 0.0), (10, 148), 0))
    );
}

#[test]
fn array_and_slice_set_accessors() {
    let a = [Point2D::new(1.0, 2.0)];
    let set: [&[Point2D]; 3] = [&a, &a, &[]];
    assert_eq!(PointSeriesSet::series_count(&set), 3);
    assert_eq!(set.series_points(0), &a[..]);
    assert!(set.series_points(2).is_empty());
    assert!(set.series_points(3).is_empty());
    let sl: &[&[Point2D]] = &set;
    assert_eq!(sl.series_count(), 3);
    assert_eq!(sl.series_points(1), &a[..]);
    assert!(sl.series_points(9).is_empty());
    // Works through the unsized slice form too.
    let v = vp128();
    assert_eq!(
        find_nearest_point(sl, &v, screen(), Point::new(11, 146), 3).map(|h| (
            h.series_index,
            h.point_index,
            h.distance_sq
        )),
        Some((0, 0, 0))
    );
}

#[test]
fn large_distance_saturates_to_u32_max() {
    let a = [Point2D::new(0.0, 0.0)];
    let set: [&[Point2D]; 1] = [&a];
    let v = vp128();
    let r =
        find_nearest_point(&set, &v, screen(), Point::new(i32::MAX, i32::MIN), u32::MAX).unwrap();
    assert_eq!(r.distance_sq, u32::MAX);
    // A query 70000 px away has d_sq > u32::MAX / 2 but fits exactly.
    let r = find_nearest_point(&set, &v, screen(), Point::new(10 + 40000, 148), 40000).unwrap();
    assert_eq!(r.distance_sq, 1_600_000_000);
}

#[test]
fn highlight_style_constructors() {
    let c = HighlightStyle::crosshair(BinaryColor::On, 5);
    assert_eq!(c.shape, HighlightShape::Crosshair);
    assert_eq!(c.color, BinaryColor::On);
    assert_eq!(c.size, 5);
    let q = HighlightStyle::square(BinaryColor::Off, 0);
    assert_eq!(q.shape, HighlightShape::Square);
    assert_eq!(q.color, BinaryColor::Off);
    assert_eq!(q.size, 0);
    assert_ne!(c, HighlightStyle::square(BinaryColor::On, 5));
    assert_eq!(c, HighlightStyle::crosshair(BinaryColor::On, 5));
}
