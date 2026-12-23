//! A panel over cells of zero width (or height) is itself zero wide (or high),
//! whatever its span, so it cannot cover only the gaps between the cells.
//! Integer geometry only, so this holds under every math backend.

use embedded_charts::dashboard::{GridLayout, GridPosition, SimpleDashboard};
use embedded_graphics::{geometry::Point, geometry::Size, primitives::Rectangle};

fn total(width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(10, 20), Size::new(width, height))
}

/// The rectangle from `GridLayout` and from `SimpleDashboard`, which must agree.
fn cell(rows: u8, cols: u8, spacing: u32, area: Rectangle, position: GridPosition) -> Rectangle {
    let grid = GridLayout::new(rows, cols).calculate_cell_viewport(area, position, spacing);
    let dashboard = SimpleDashboard::new(rows, cols, spacing).get_viewport(position, area);
    assert_eq!(grid, dashboard);
    grid
}

#[test]
fn column_span_over_zero_width_cells_is_zero_wide() {
    // (width, spacing): the spacing alone exceeds the width, or it fits and
    // leaves less than one pixel per cell.
    for (width, spacing) in [(50, 100), (5, 1), (3, 1), (50, u32::MAX)] {
        for col in 0..4 {
            for col_span in [1, 2, 4, 255] {
                let position = GridPosition::with_span(0, col, 1, col_span);
                let got = cell(1, 4, spacing, total(width, 20), position);
                assert_eq!(
                    got.size,
                    Size::new(0, 20),
                    "width {width}, spacing {spacing}, {position:?}"
                );
            }
        }
    }
}

#[test]
fn row_span_over_zero_height_cells_is_zero_high() {
    for (height, spacing) in [(50, 100), (5, 1), (3, 1), (50, u32::MAX)] {
        for row in 0..4 {
            for row_span in [1, 2, 4, 255] {
                let position = GridPosition::with_span(row, 0, row_span, 1);
                let got = cell(4, 1, spacing, total(20, height), position);
                assert_eq!(
                    got.size,
                    Size::new(20, 0),
                    "height {height}, spacing {spacing}, {position:?}"
                );
            }
        }
    }
}

#[test]
fn span_in_both_directions_over_empty_cells_is_empty() {
    let position = GridPosition::with_span(0, 0, 2, 2);
    let got = cell(4, 4, 100, total(50, 50), position);
    assert_eq!(got, Rectangle::new(Point::new(10, 20), Size::zero()));
}

#[test]
fn all_viewports_of_impossible_fit_are_empty() {
    let area = total(50, 50);
    let positions = [GridPosition::with_span(0, 0, 2, 2)];
    let grid = GridLayout::new(4, 4)
        .calculate_viewports::<1>(area, &positions, 100)
        .unwrap();
    assert_eq!(grid[0].size, Size::zero());
}

#[test]
fn fitting_layout_keeps_its_spans() {
    // Control: cells of exactly one pixel, and larger ones.
    let position = GridPosition::with_span(0, 1, 2, 3);
    assert_eq!(
        cell(2, 4, 10, total(34, 12), position),
        Rectangle::new(Point::new(21, 20), Size::new(23, 12))
    );
    assert_eq!(
        cell(2, 4, 10, total(230, 110), position),
        Rectangle::new(Point::new(70, 20), Size::new(170, 110))
    );
}
