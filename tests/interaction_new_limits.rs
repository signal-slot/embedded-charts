//! `DataViewport::new` turns any bounds into finite, ordered ones.
//!
//! The rule is the one of `DataBounds`: a NaN limit is ignored and reversed
//! bounds are never produced. `new` cannot return an error, so it repairs
//! what `FloatBounds::new` would reject. Everything here is plain `f32`
//! arithmetic, so it runs for every math backend.
#![cfg(feature = "interaction")]

use embedded_charts::data::{FloatBounds, Point2D};
use embedded_charts::interaction::{find_nearest_point, DataViewport};
use embedded_graphics::{prelude::*, primitives::Rectangle};

const NAN: f32 = f32::NAN;
const INF: f32 = f32::INFINITY;
const MAX: f32 = f32::MAX;
const MIN: f32 = f32::MIN;

/// Built field by field: `FloatBounds::new` would refuse some of these.
fn raw(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> FloatBounds {
    FloatBounds {
        min_x,
        max_x,
        min_y,
        max_y,
    }
}

fn bits(b: FloatBounds) -> [u32; 4] {
    [b.min_x, b.max_x, b.min_y, b.max_y].map(f32::to_bits)
}

/// Check that `min..max` on either axis gives `expected` and leaves the other
/// axis alone.
#[track_caller]
fn assert_axis(min: f32, max: f32, expected: (f32, f32)) {
    let x = DataViewport::new(raw(min, max, -1.0, 2.0));
    let y = DataViewport::new(raw(-1.0, 2.0, min, max));
    let want_x = raw(expected.0, expected.1, -1.0, 2.0);
    let want_y = raw(-1.0, 2.0, expected.0, expected.1);
    for (viewport, want) in [(x, want_x), (y, want_y)] {
        assert_eq!(viewport.full_bounds(), want, "full bounds of {min}..{max}");
        assert_eq!(viewport.visible(), want, "window of {min}..{max}");
    }
}

#[test]
fn a_nan_limit_is_ignored() {
    assert_axis(NAN, 10.0, (10.0, 10.0));
    assert_axis(3.0, NAN, (3.0, 3.0));
    assert_axis(NAN, NAN, (0.0, 0.0));
}

#[test]
fn an_infinite_limit_stops_at_the_f32_limits() {
    assert_axis(-INF, 10.0, (MIN, 10.0));
    assert_axis(0.0, INF, (0.0, MAX));
    assert_axis(-INF, INF, (MIN, MAX));
    assert_axis(INF, INF, (MAX, MAX));
    assert_axis(-INF, -INF, (MIN, MIN));
    assert_axis(INF, NAN, (MAX, MAX));
    assert_axis(NAN, -INF, (MIN, MIN));
}

#[test]
fn reversed_limits_collapse_to_the_centre() {
    assert_axis(10.0, 0.0, (5.0, 5.0));
    assert_axis(-2.0, -6.0, (-4.0, -4.0));
    assert_axis(MAX, MIN, (0.0, 0.0));
    assert_axis(INF, -INF, (0.0, 0.0));
    assert_axis(MAX, 3.0e38, (MAX * 0.5 + 1.5e38, MAX * 0.5 + 1.5e38));
}

#[test]
fn valid_limits_are_kept_bit_for_bit() {
    let tiny = f32::from_bits(1);
    for (min, max) in [
        (0.0, 10.0),
        (-5.5, 0.1),
        (5.0, 5.0),
        (-0.0, 0.0),
        (0.0, -0.0),
        (0.0, tiny),
        (-tiny, tiny),
        (tiny, f32::MIN_POSITIVE),
        (1.7e9, 1.7e9 + 1024.0),
        (2.0e38, 3.0e38),
        (MAX, MAX),
        (0.0, MAX),
        (MIN, MAX),
    ] {
        let given = raw(min, max, min, max);
        let viewport = DataViewport::new(given);
        assert_eq!(bits(viewport.full_bounds()), bits(given), "{min}..{max}");
        assert_eq!(bits(viewport.visible()), bits(given), "{min}..{max}");
    }
}

#[test]
fn every_pair_of_special_values_stays_finite_and_ordered() {
    let values = [
        NAN,
        -INF,
        INF,
        MIN,
        MAX,
        -3.0e38,
        3.0e38,
        -1.0,
        -0.0,
        0.0,
        f32::from_bits(1),
        f32::MIN_POSITIVE,
        10.0,
    ];
    let screen = Rectangle::new(Point::zero(), Size::new(101, 101));
    let check = |v: &DataViewport, what: &str| {
        for b in [v.full_bounds(), v.visible()] {
            assert!(
                [b.min_x, b.max_x, b.min_y, b.max_y]
                    .iter()
                    .all(|l| l.is_finite())
                    && b.min_x <= b.max_x
                    && b.min_y <= b.max_y,
                "{what}: {b:?}"
            );
        }
        assert!(v.zoom_level().is_finite(), "{what}: zoom level");
    };
    for min in values {
        for max in values {
            let what = format!("{min}..{max}");
            let mut v = DataViewport::new(raw(min, max, min, max));
            check(&v, &what);
            v.set_zoom_limits(2.0, 8.0);
            check(&v, &what);
            v.zoom(2.0, Point2D::new(1.0, 1.0));
            v.zoom_at_screen(0.5, Point::new(3, 4), screen);
            v.pan(MAX, -1.0);
            v.pan_screen(i32::MIN, i32::MAX, screen);
            check(&v, &what);
            v.reset();
            check(&v, &what);
            let _ = v.data_to_screen(Point2D::new(1.0, 1.0), screen);
            let _ = v.screen_to_data(Point::new(50, 50), screen);
        }
    }
}

#[test]
fn a_point_on_the_remaining_limit_can_be_hit() {
    let viewport = DataViewport::new(raw(NAN, 4.0, 0.0, 8.0));
    let points = [Point2D::new(2.0, 4.0), Point2D::new(4.0, 4.0)];
    let screen = Rectangle::new(Point::zero(), Size::new(101, 101));
    let hit = find_nearest_point(&[&points[..]], &viewport, screen, Point::new(50, 50), 0);
    assert_eq!(hit.map(|h| h.point_index), Some(1));
}
