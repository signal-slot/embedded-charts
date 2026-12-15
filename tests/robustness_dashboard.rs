//! Robustness properties for the dashboard grid and chart layout
//! (`src/dashboard/**`, `src/layout.rs`). The dashboard is always built, so the
//! file has no chart feature gate. Layout works on integers only, so nothing
//! here needs a float backend except the zoom values of `Viewport`, which are
//! plain `f32` arguments and legal under every backend.

mod robustness_support;

use embedded_charts::chart::traits::Margins;
use embedded_charts::dashboard::{
    DashboardLayout, GridLayout, GridPosition, LayoutPreset, SimpleDashboard,
};
use embedded_charts::layout::{ChartLayout, ComponentPositioning, LegendPosition, Viewport};
use embedded_graphics::{geometry::Point, geometry::Size, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

fn any_u32() -> impl Strategy<Value = u32> {
    prop_oneof![
        2 => Just(0u32),
        2 => Just(1u32),
        2 => Just(u32::MAX),
        2 => Just(u32::MAX / 2),
        2 => Just(i32::MAX as u32 + 1),
        4 => 0u32..64,
        4 => 0u32..4096,
        2 => any::<u32>(),
    ]
}

fn any_u8() -> impl Strategy<Value = u8> {
    prop_oneof![2 => Just(0u8), 2 => Just(1u8), 2 => Just(u8::MAX), 4 => 0u8..8, 2 => any::<u8>()]
}

fn any_size() -> impl Strategy<Value = Size> {
    (any_u32(), any_u32()).prop_map(|(w, h)| Size::new(w, h))
}

fn any_margins() -> impl Strategy<Value = Margins> {
    (any_u32(), any_u32(), any_u32(), any_u32()).prop_map(|(top, right, bottom, left)| Margins {
        top,
        right,
        bottom,
        left,
    })
}

fn any_position() -> impl Strategy<Value = Point> {
    (
        prop_oneof![Just(i32::MIN), Just(i32::MAX), -1000i32..1000, any::<i32>()],
        prop_oneof![Just(i32::MIN), Just(i32::MAX), -1000i32..1000, any::<i32>()],
    )
        .prop_map(|(x, y)| Point::new(x, y))
}

fn grid(rows: u8, cols: u8) -> GridLayout {
    let mut g = GridLayout::new(1, 1);
    // `new` clamps to 1; the fields are public so 0 can still be set.
    g.rows = rows;
    g.cols = cols;
    g
}

fn contains(outer: &Rectangle, inner: &Rectangle) -> bool {
    if inner.size.width == 0 || inner.size.height == 0 {
        return true;
    }
    let (ox, oy) = (outer.top_left.x as i64, outer.top_left.y as i64);
    let (ix, iy) = (inner.top_left.x as i64, inner.top_left.y as i64);
    ix >= ox
        && iy >= oy
        && ix + inner.size.width as i64 <= ox + outer.size.width as i64
        && iy + inner.size.height as i64 <= oy + outer.size.height as i64
}

// ---- plain regression cases ------------------------------------------------

#[test]
fn regression_grid_spacing_overflow() {
    let g = GridLayout::new(2, 255);
    let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
    let _ = g.calculate_cell_viewport(vp, GridPosition::new(0, 0), u32::MAX);
}

#[test]
fn regression_grid_cell_position_overflow() {
    let g = GridLayout::new(255, 255);
    let vp = Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(u32::MAX, u32::MAX));
    let _ = g.calculate_cell_viewport(vp, GridPosition::with_span(255, 255, 255, 255), 1000);
}

#[test]
fn regression_grid_zero_rows_cols() {
    let g = grid(0, 0);
    let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
    let _ = g.calculate_cell_viewport(vp, GridPosition::new(0, 0), 5);
}

#[test]
fn regression_margins_extreme_origin() {
    let area = Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(10, 10));
    let _ = ChartLayout::new(area).with_margins(Margins::all(u32::MAX));
}

#[test]
fn regression_layout_title_extreme_origin() {
    let area = Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(100, 100));
    let _ = ChartLayout::new(area).with_title(50);
}

#[test]
fn regression_distribute_overflow() {
    let c = Rectangle::new(Point::zero(), Size::new(u32::MAX, u32::MAX));
    let sizes = [Size::new(u32::MAX, u32::MAX), Size::new(u32::MAX, 1)];
    let _ = ComponentPositioning::distribute_horizontal(&sizes, c, u32::MAX);
    let _ = ComponentPositioning::distribute_vertical(&sizes, c, u32::MAX);
}

#[test]
fn regression_center_huge_component() {
    let c = Rectangle::new(Point::new(i32::MAX, i32::MIN), Size::new(u32::MAX, u32::MAX));
    let _ = ComponentPositioning::center_in_container(Size::new(u32::MAX, u32::MAX), c);
}

#[test]
fn regression_viewport_transform_extreme() {
    let vp = Viewport::new(Rectangle::new(
        Point::new(i32::MAX, i32::MAX),
        Size::new(u32::MAX, u32::MAX),
    ))
    .with_offset(Point::new(i32::MAX, i32::MAX));
    let bounds = Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(10, 10));
    let _ = vp.transform_point(Point::new(i32::MIN, i32::MIN), bounds);
    let _ = vp.transform_point(Point::new(i32::MAX, i32::MAX), bounds);
}

