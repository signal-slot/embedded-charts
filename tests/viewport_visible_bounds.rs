//! `Viewport::visible_data_bounds` as the inverse of `Viewport::transform_point`.

use embedded_charts::layout::Viewport;
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// A viewport with the zoom assigned directly, so `with_zoom` cannot clamp it.
fn viewport(area: Rectangle, zoom: f32, offset: Point) -> Viewport {
    let mut viewport = Viewport::new(area).with_offset(offset);
    viewport.zoom = zoom;
    viewport
}

/// The result for a 200x100 area over 400x200 data, both at the origin.
fn visible(zoom: f32, x: i32, y: i32) -> Rectangle {
    viewport(rect(0, 0, 200, 100), zoom, Point::new(x, y)).visible_data_bounds(rect(0, 0, 400, 200))
}

/// The result lies inside `full` or on its edge.
fn assert_within(result: Rectangle, full: Rectangle) {
    let axis = |start: i32, size: u32, full_start: i32, full_size: u32| {
        assert!(start >= full_start, "{result:?} starts before {full:?}");
        assert!(
            i64::from(start) + i64::from(size) <= i64::from(full_start) + i64::from(full_size),
            "{result:?} ends after {full:?}"
        );
    };
    axis(
        result.top_left.x,
        result.size.width,
        full.top_left.x,
        full.size.width,
    );
    axis(
        result.top_left.y,
        result.size.height,
        full.top_left.y,
        full.size.height,
    );
}

#[test]
fn zoom_one_without_offset_is_the_full_bounds() {
    assert_eq!(visible(1.0, 0, 0), rect(0, 0, 400, 200));

    for (area, full) in [
        (rect(10, 20, 320, 240), rect(-100, -50, 7, 13)),
        (rect(0, 0, 1, 1), rect(5, 5, 1_000_000, 3)),
        (rect(0, 0, 3, 7), rect(0, 0, u32::MAX, u32::MAX)),
        (
            rect(0, 0, u32::MAX, u32::MAX),
            rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX),
        ),
        (
            rect(i32::MAX, i32::MIN, 49, 103),
            rect(i32::MAX, i32::MIN, u32::MAX, 997),
        ),
    ] {
        assert_eq!(Viewport::new(area).visible_data_bounds(full), full);
    }
}

#[test]
fn zoom_two_shows_the_first_half() {
    assert_eq!(visible(2.0, 0, 0), rect(0, 0, 200, 100));
}

#[test]
fn a_negative_offset_shows_a_later_part() {
    assert_eq!(visible(2.0, -100, -20), rect(100, 20, 200, 100));
}

#[test]
fn a_positive_offset_cuts_off_the_end() {
    assert_eq!(visible(1.0, 50, 25), rect(0, 0, 300, 150));
}

#[test]
fn zoom_one_half() {
    assert_eq!(visible(0.5, 0, 0), rect(0, 0, 400, 200));
    assert_eq!(visible(0.5, 150, 80), rect(0, 0, 200, 80));
    assert_eq!(visible(0.5, -50, -10), rect(200, 40, 200, 160));
}

#[test]
fn non_zero_area_and_data_origins() {
    let viewport = Viewport::new(rect(10, 20, 200, 100))
        .with_zoom(2.0)
        .with_offset(Point::new(-100, -20));
    assert_eq!(
        viewport.visible_data_bounds(rect(-100, -50, 400, 200)),
        rect(0, -30, 200, 100)
    );
}

#[test]
fn fractional_edges_round_up() {
    // 3 * d is in -(-1)..101 for d in 1..34.
    let viewport = viewport(rect(0, 0, 100, 100), 3.0, Point::new(-1, -1));
    assert_eq!(
        viewport.visible_data_bounds(rect(0, 0, 100, 100)),
        rect(1, 1, 33, 33)
    );
}

#[test]
fn a_zero_size_area_shows_nothing() {
    let full = rect(-100, -50, 400, 200);
    for area in [rect(0, 0, 0, 0), rect(0, 0, 0, 100), rect(0, 0, 200, 0)] {
        let result = Viewport::new(area).visible_data_bounds(full);
        assert_eq!(result.size, Size::zero(), "{area:?}");
        assert_within(result, full);
    }

    // Also when one data axis has no size.
    let result = Viewport::new(rect(0, 0, 0, 100)).visible_data_bounds(rect(3, 4, 0, 200));
    assert_eq!(result, rect(3, 4, 0, 0));
}

#[test]
fn a_view_panned_off_the_data_shows_nothing() {
    let full = rect(-100, -50, 400, 200);
    let area = rect(0, 0, 200, 100);
    for offset in [
        Point::new(200, 0),
        Point::new(0, 100),
        Point::new(-200, 0),
        Point::new(0, -100),
        Point::new(10_000, -10_000),
    ] {
        let result = Viewport::new(area)
            .with_offset(offset)
            .visible_data_bounds(full);
        assert_eq!(result.size, Size::zero(), "{offset:?}");
        assert_within(result, full);
    }
}

#[test]
fn a_zoom_with_no_data_coordinate_in_view_shows_nothing() {
    // One data step is 10_000 px, so no coordinate falls in 50..150.
    let full = rect(0, 0, 10, 10);
    let result =
        viewport(rect(0, 0, 100, 100), 1000.0, Point::new(-50, 0)).visible_data_bounds(full);
    assert_eq!(result.size, Size::zero());
    assert_within(result, full);

    // Without an offset the first coordinate stays in view.
    let result = viewport(rect(0, 0, 100, 100), 1000.0, Point::zero()).visible_data_bounds(full);
    assert_eq!(result, rect(0, 0, 1, 1));
}

#[test]
fn a_zero_size_data_axis_is_returned_unchanged() {
    let viewport = Viewport::new(rect(0, 0, 200, 100))
        .with_zoom(2.0)
        .with_offset(Point::new(-100, -20));

    assert_eq!(
        viewport.visible_data_bounds(rect(7, 0, 0, 200)),
        rect(7, 20, 0, 100)
    );
    assert_eq!(
        viewport.visible_data_bounds(rect(0, 7, 400, 0)),
        rect(100, 7, 200, 0)
    );
    assert_eq!(
        viewport.visible_data_bounds(rect(7, 8, 0, 0)),
        rect(7, 8, 0, 0)
    );

    // The other axis can still have nothing in view.
    let panned = viewport.with_offset(Point::new(0, -1000));
    assert_eq!(
        panned.visible_data_bounds(rect(7, 0, 0, 200)).size,
        Size::zero()
    );
}

#[test]
fn an_unusable_zoom_returns_the_full_bounds() {
    let full = rect(-100, -50, 400, 200);
    for zoom in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -0.0, -2.0] {
        for area in [rect(0, 0, 200, 100), rect(0, 0, 0, 0)] {
            for offset in [Point::zero(), Point::new(-5000, 5000)] {
                let result = viewport(area, zoom, offset).visible_data_bounds(full);
                assert_eq!(result, full, "zoom {zoom}, {area:?}, {offset:?}");
            }
        }
    }
}

#[test]
fn extreme_values_do_not_panic() {
    let coordinates = [i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX];
    let sizes = [0, 1, 2, i32::MAX as u32, u32::MAX - 1, u32::MAX];
    let zooms = [
        f32::from_bits(1),
        f32::MIN_POSITIVE,
        0.1,
        1.0,
        10.0,
        f32::MAX,
    ];

    for position in coordinates {
        for offset in coordinates {
            for area_size in sizes {
                for data_size in sizes {
                    for zoom in zooms {
                        let full = rect(position, position, data_size, data_size);
                        let area = rect(position, position, area_size, area_size);
                        let result = viewport(area, zoom, Point::new(offset, offset))
                            .visible_data_bounds(full);
                        assert_within(result, full);
                    }
                }
            }
        }
    }
}

#[test]
fn extreme_offsets_and_sizes_have_the_expected_result() {
    let full = rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX);
    let area = rect(0, 0, 100, 100);

    // Panned past either end: empty, at that edge of the data.
    let result = viewport(area, 1.0, Point::new(i32::MIN, i32::MIN)).visible_data_bounds(full);
    assert_eq!(result, rect(i32::MAX, i32::MAX, 0, 0));
    let result = viewport(area, 1.0, Point::new(i32::MAX, i32::MAX)).visible_data_bounds(full);
    assert_eq!(result, rect(i32::MIN, i32::MIN, 0, 0));

    // A vanishing zoom shows everything.
    let result = viewport(area, f32::from_bits(1), Point::zero()).visible_data_bounds(full);
    assert_eq!(result, full);
}

#[test]
fn coordinates_beyond_i32_are_not_visible() {
    // The visible offsets 50..100 are all past i32::MAX.
    let full = rect(i32::MAX - 10, 0, 100, 100);
    let result = viewport(rect(0, 0, 100, 100), 1.0, Point::new(-50, 0)).visible_data_bounds(full);
    assert_eq!(result.top_left, Point::new(i32::MAX, 0));
    assert_eq!(result.size, Size::zero());
}

/// Check every data coordinate of one axis in both directions, with 1 px of
/// tolerance. The other axis is fixed so that its coordinate 0 stays in view.
/// Returns how many coordinates were inside and outside the result.
fn check_axis(vertical: bool, area_size: u32, data_size: u32, zoom: f32, pan: i32) -> (u32, u32) {
    let along = |a: i32, b: i32| {
        if vertical {
            Point::new(b, a)
        } else {
            Point::new(a, b)
        }
    };
    let pick = |p: Point| if vertical { p.y } else { p.x };
    let length = |s: Size| if vertical { s.height } else { s.width };

    let (area_start, data_start) = (13, -41);
    let extent = |a: u32, b: u32| {
        if vertical {
            Size::new(b, a)
        } else {
            Size::new(a, b)
        }
    };
    let area = Rectangle::new(along(area_start, 5), extent(area_size, 50));
    let full = Rectangle::new(along(data_start, 9), extent(data_size, 10));
    let viewport = viewport(area, zoom, along(pan, 0));
    let result = viewport.visible_data_bounds(full);
    assert_within(result, full);

    let size = area_size as i32;
    let start = pick(result.top_left);
    let end = start + length(result.size) as i32;
    let (mut inside, mut outside) = (0, 0);
    for d in 0..data_size as i32 {
        let coordinate = data_start + d;
        let screen = viewport.transform_point(along(coordinate, 9), full);
        let pixel = pick(screen) - area_start;
        if coordinate >= start && coordinate < end {
            inside += 1;
            assert!(
                (-1..=size).contains(&pixel),
                "inside but off screen: d {d}, pixel {pixel}, S {area_size}, D {data_size}, \
                 zoom {zoom}, pan {pan}, {result:?}"
            );
        } else {
            outside += 1;
            assert!(
                !(1..size - 1).contains(&pixel),
                "outside but on screen: d {d}, pixel {pixel}, S {area_size}, D {data_size}, \
                 zoom {zoom}, pan {pan}, {result:?}"
            );
        }
    }
    (inside, outside)
}

#[test]
fn result_matches_transform_point() {
    let (mut inside, mut outside) = (0, 0);
    for area_size in [1, 7, 100, 135, 320] {
        for data_size in [1, 13, 100, 240, 997, 20_000] {
            for zoom in [0.1, 0.33, 0.5, 1.0, 1.1, 1.7, 2.0, 3.3, 7.0, 10.0] {
                for pan in [-1000, -317, -100, -33, -7, -1, 0, 1, 33, 99, 150] {
                    for vertical in [false, true] {
                        let counts = check_axis(vertical, area_size, data_size, zoom, pan);
                        inside += counts.0;
                        outside += counts.1;
                    }
                }
            }
        }
    }
    assert!(inside > 0 && outside > 0);
}
