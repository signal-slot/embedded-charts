//! Layout at its limits: components that fill a container exactly, and visible
//! bounds of data that lies far from the origin.

use embedded_charts::error::LayoutError;
use embedded_charts::layout::{ComponentPositioning, Viewport};
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

#[test]
fn distribute_horizontal_accepts_an_exact_fit() {
    let items = [Size::new(20, 50); 2];
    let positions =
        ComponentPositioning::distribute_horizontal(&items, rect(0, 0, 50, 50), 10).unwrap();
    assert_eq!(&positions[..], [Point::new(0, 0), Point::new(30, 0)]);
}

#[test]
fn distribute_horizontal_rejects_one_pixel_too_many() {
    let container = rect(0, 0, 50, 50);
    let (item, wider) = (Size::new(20, 50), Size::new(21, 50));
    for (items, spacing) in [([wider, item], 10), ([item, wider], 10), ([item, item], 11)] {
        assert!(
            matches!(
                ComponentPositioning::distribute_horizontal(&items, container, spacing),
                Err(LayoutError::InsufficientSpace)
            ),
            "{items:?} with spacing {spacing}"
        );
    }
}

#[test]
fn distribute_vertical_accepts_an_exact_fit() {
    let items = [Size::new(50, 20); 2];
    let positions =
        ComponentPositioning::distribute_vertical(&items, rect(0, 0, 50, 50), 10).unwrap();
    assert_eq!(&positions[..], [Point::new(0, 0), Point::new(0, 30)]);
}

#[test]
fn distribute_vertical_rejects_one_pixel_too_many() {
    let container = rect(0, 0, 50, 50);
    let (item, taller) = (Size::new(50, 20), Size::new(50, 21));
    for (items, spacing) in [
        ([taller, item], 10),
        ([item, taller], 10),
        ([item, item], 11),
    ] {
        assert!(
            matches!(
                ComponentPositioning::distribute_vertical(&items, container, spacing),
                Err(LayoutError::InsufficientSpace)
            ),
            "{items:?} with spacing {spacing}"
        );
    }
}

/// A 100x100 area at zoom 2, panned so that the right half of the data is in view.
fn right_half(full_data_bounds: Rectangle) -> Rectangle {
    Viewport::new(rect(0, 0, 100, 100))
        .with_zoom(2.0)
        .with_offset(Point::new(-100, 0))
        .visible_data_bounds(full_data_bounds)
}

#[test]
fn visible_data_bounds_with_a_large_data_origin() {
    assert_eq!(
        right_half(rect(100_000, 0, 100_000, 100)),
        rect(150_000, 0, 50_000, 50)
    );
}

#[test]
fn visible_data_bounds_with_a_large_negative_data_origin() {
    assert_eq!(
        right_half(rect(-200_000, -300_000, 100_000, 100)),
        rect(-150_000, -300_000, 50_000, 50)
    );
}
