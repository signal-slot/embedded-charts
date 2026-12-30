//! Gaps that mutation testing of `src/dashboard/` found: spans that end past
//! 255, and spacings too large to fit in the dashboard.
//!
//! The dashboard is always built and its geometry is integer only, so this
//! holds under every math backend.

use embedded_charts::dashboard::{GridLayout, GridPosition};
use embedded_charts::error::ChartError;
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// In the largest grid, `row + row_span` and `col + col_span` do not fit in a
/// `u8`. Such a span still reaches past the grid.
#[test]
fn a_span_ending_past_255_does_not_fit_the_largest_grid() {
    let grid = GridLayout::new(255, 255);
    let total = rect(0, 0, 510, 510);
    for position in [
        GridPosition::with_span(1, 0, 255, 1),
        GridPosition::with_span(0, 1, 1, 255),
    ] {
        assert_eq!(
            grid.calculate_viewports::<1>(total, &[position], 0),
            Err(ChartError::InvalidConfiguration),
            "{position:?}"
        );
    }
}

/// The empty cells of a spacing that does not fit stay `spacing` apart, also
/// when their distance from the first one alone exceeds `i32::MAX`.
#[test]
fn empty_cells_stay_the_spacing_apart_from_a_negative_origin() {
    let grid = GridLayout::new(2, 2);
    let total = rect(i32::MIN, i32::MIN, 200, 100);
    let cell = grid.calculate_cell_viewport(total, GridPosition::new(1, 1), 3_000_000_000);
    // `i32::MIN` + 3_000_000_000
    assert_eq!(cell, rect(852_516_352, 852_516_352, 0, 0));
}

/// Two gaps of 2^31 pixels add up to 2^32, which leaves no room for the cells.
#[test]
fn a_total_spacing_above_u32_leaves_the_cells_empty() {
    let total = rect(0, 0, 90, 60);
    for (rows, cols, size) in [(1, 3, Size::new(0, 60)), (3, 1, Size::new(90, 0))] {
        let cell = GridLayout::new(rows, cols).calculate_cell_viewport(
            total,
            GridPosition::new(0, 0),
            1 << 31,
        );
        assert_eq!(cell, Rectangle::new(Point::zero(), size), "{rows}x{cols}");
    }
}
