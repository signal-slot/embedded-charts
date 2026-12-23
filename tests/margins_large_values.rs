//! `Margins::apply_to` with margins above `i32::MAX`, negative corners and
//! margins larger than the area.

use embedded_charts::chart::traits::Margins;
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

#[test]
fn a_left_margin_above_i32_max_is_added_in_full() {
    let inner = Margins::new(0, 0, 0, 3_000_000_000).apply_to(rect(i32::MIN, 0, u32::MAX, 30));
    assert_eq!(inner, rect(852_516_352, 0, u32::MAX - 3_000_000_000, 30));
}

#[test]
fn a_top_margin_above_i32_max_is_added_in_full() {
    let inner = Margins::new(3_000_000_000, 0, 0, 0).apply_to(rect(0, i32::MIN, 30, u32::MAX));
    assert_eq!(inner, rect(0, 852_516_352, 30, u32::MAX - 3_000_000_000));
}

#[test]
fn ordinary_margins_on_negative_corners() {
    let margins = Margins::new(5, 10, 15, 20);
    assert_eq!(
        margins.apply_to(rect(-100, -50, 200, 100)),
        rect(-80, -45, 170, 80)
    );
    assert_eq!(margins.apply_to(rect(-3, -2, 40, 30)), rect(17, 3, 10, 10));
}

#[test]
fn margins_larger_than_the_area_leave_no_size() {
    assert_eq!(
        Margins::all(50).apply_to(rect(-10, 20, 30, 40)),
        rect(40, 70, 0, 0)
    );
    assert_eq!(
        Margins::new(0, 20, 0, 20).apply_to(rect(0, 0, 30, 40)),
        rect(20, 0, 0, 40)
    );
    assert_eq!(
        Margins::new(30, 0, 30, 0).apply_to(rect(0, 0, 30, 40)),
        rect(0, 30, 30, 0)
    );
}

#[test]
fn u32_max_margins() {
    let margins = Margins::all(u32::MAX);
    // `i32::MIN + u32::MAX` is exactly `i32::MAX`.
    assert_eq!(
        margins.apply_to(rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX)),
        rect(i32::MAX, i32::MAX, 0, 0)
    );
    // Anything further saturates.
    for corner in [i32::MIN + 1, -1, 0, i32::MAX] {
        assert_eq!(
            margins.apply_to(rect(corner, corner, 100, 100)),
            rect(i32::MAX, i32::MAX, 0, 0),
            "corner {corner}"
        );
    }
}
