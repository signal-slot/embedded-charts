//! The one-direction grid presets draw one direction, also with both axes.

#![cfg(feature = "line")]

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    grid::{builder::presets, GridStyle, GridSystem, GridVisibility},
};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

/// The side of the mock display. The viewport is one less, because the axis grid
/// lines include its far edge.
const SIZE: i32 = 64;

/// The pixels the grid draws when it is given an x and a y axis.
fn draw_with_both_axes(grid: &GridSystem<Rgb565>) -> MockDisplay<Rgb565> {
    let x: LinearAxis<f32, Rgb565> = LinearAxis::new(
        0.0,
        100.0,
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    let y: LinearAxis<f32, Rgb565> =
        LinearAxis::new(0.0, 100.0, AxisOrientation::Vertical, AxisPosition::Left);
    let mut display = MockDisplay::new();
    // The two directions cross.
    display.set_allow_overdraw(true);
    let viewport = Rectangle::new(Point::zero(), Size::new_equal(SIZE as u32 - 1));
    grid.draw_with_axes(viewport, Some(&x), Some(&y), &mut display)
        .unwrap();
    display
}

/// Assert that the picture is two or more full lines of one direction and no
/// other pixel. `point` maps a line and a place along it to the display.
fn assert_only_lines(display: &MockDisplay<Rgb565>, point: impl Fn(i32, i32) -> Point) {
    let lit = |line, along| display.get_pixel(point(line, along)).is_some();
    let mut lines = 0;
    for line in 0..SIZE {
        let count = (0..SIZE).filter(|&along| lit(line, along)).count();
        assert!(
            count == 0 || count == SIZE as usize,
            "line {line} has {count} pixels, so the other direction is drawn"
        );
        lines += usize::from(count > 0);
    }
    assert!(lines >= 2, "{lines} lines");
}

/// The preset keeps the professional style, apart from the other direction.
fn assert_professional_with(grid: &GridSystem<Rgb565>, visibility: GridVisibility) {
    let expected = GridStyle::<Rgb565>::professional();
    assert_eq!(grid.style().visibility, visibility);
    assert_eq!(
        grid.style().major.line.line_style.color,
        expected.major.line.line_style.color
    );
    assert_eq!(grid.style().minor.enabled, expected.minor.enabled);
}

#[test]
fn horizontal_only_grid_draws_only_horizontal_lines() {
    let grid = presets::horizontal_only_grid();
    assert_only_lines(&draw_with_both_axes(&grid), |y, x| Point::new(x, y));
    assert_professional_with(&grid, GridVisibility::horizontal_only());
}

#[test]
fn vertical_only_grid_draws_only_vertical_lines() {
    let grid = presets::vertical_only_grid();
    assert_only_lines(&draw_with_both_axes(&grid), Point::new);
    assert_professional_with(&grid, GridVisibility::vertical_only());
}
