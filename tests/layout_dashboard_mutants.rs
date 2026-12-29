//! Gaps that mutation testing of `src/layout.rs` and `src/dashboard/` found:
//! the smallest valid chart area, zero rows, columns and spans, the default
//! grid, cells beyond the coordinate range, and the flexible layout.
//!
//! Integer geometry only, so this holds under every maths backend.

use embedded_charts::dashboard::{DashboardLayout, GridLayout, GridPosition};
use embedded_charts::error::{ChartError, LayoutError};
use embedded_charts::layout::ChartLayout;
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

#[test]
fn a_chart_area_needs_10_pixels_in_both_directions() {
    let validate = |width, height| ChartLayout::new(rect(0, 0, width, height)).validate();
    assert!(validate(10, 10).is_ok());
    for (width, height) in [(9, 10), (10, 9), (9, 100), (100, 9)] {
        assert!(
            matches!(validate(width, height), Err(LayoutError::InsufficientSpace)),
            "{width}x{height}"
        );
    }
}

#[test]
fn a_span_of_zero_becomes_one() {
    assert_eq!(GridPosition::with_span(1, 2, 0, 0), GridPosition::new(1, 2));
    // 210 x 110 pixels in 2 x 2 cells of 100 x 50, 10 pixels apart.
    let cell = GridLayout::new(2, 2).calculate_cell_viewport(
        rect(0, 0, 210, 110),
        GridPosition::with_span(1, 1, 0, 0),
        10,
    );
    assert_eq!(cell, rect(110, 60, 100, 50));
}

#[test]
fn a_new_grid_has_at_least_one_row_and_column() {
    for (rows, cols, expected) in [(0, 0, (1, 1)), (0, 3, (1, 3)), (3, 0, (3, 1))] {
        let grid = GridLayout::new(rows, cols);
        assert_eq!((grid.rows, grid.cols), expected, "new({rows}, {cols})");
    }
}

#[test]
fn the_default_grid_has_four_quadrants() {
    let cells = DashboardLayout::Grid(GridLayout::default())
        .calculate_viewports(rect(0, 0, 210, 110), 4, 10)
        .unwrap();
    assert_eq!(
        cells.as_slice(),
        [
            rect(0, 0, 100, 50),
            rect(110, 0, 100, 50),
            rect(0, 60, 100, 50),
            rect(110, 60, 100, 50),
        ]
    );
}

#[test]
fn cells_beyond_the_coordinate_range_stay_at_its_end() {
    // Columns are 100 wide and rows 50 high, so the second ones would start
    // past `i32::MAX`.
    let total = rect(i32::MAX - 20, i32::MAX - 10, 200, 100);
    let cell = GridLayout::new(2, 2).calculate_cell_viewport(total, GridPosition::new(1, 1), 0);
    assert_eq!(cell.top_left, Point::new(i32::MAX, i32::MAX));
}

#[test]
fn the_flexible_layout_is_an_invalid_configuration() {
    for panels in [0, 1, 100] {
        assert_eq!(
            DashboardLayout::Flexible.calculate_viewports(rect(0, 0, 200, 100), panels, 4),
            Err(ChartError::InvalidConfiguration)
        );
    }
}
