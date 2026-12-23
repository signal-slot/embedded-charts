//! Grid positions and spans outside the grid stay inside the panel: the
//! single-cell functions clip, `GridLayout::calculate_viewports` reports an
//! error. Integer geometry only, so this holds under every math backend.

use embedded_charts::dashboard::{GridLayout, GridPosition, SimpleDashboard};
use embedded_charts::error::ChartError;
use embedded_graphics::{geometry::Point, geometry::Size, primitives::Rectangle};

/// (rows, cols)
const GRIDS: [(u8, u8); 3] = [(1, 1), (2, 2), (3, 2)];
const VALUES: [u8; 9] = [0, 1, 2, 3, 4, 5, 127, 254, 255];
const SPACINGS: [u32; 3] = [0, 4, 10];

fn total() -> Rectangle {
    Rectangle::new(Point::new(10, 20), Size::new(200, 100))
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// `GridPosition::with_span` raises a zero span to one, so set the fields.
fn position(row: u8, col: u8, row_span: u8, col_span: u8) -> GridPosition {
    let mut p = GridPosition::new(row, col);
    p.row_span = row_span;
    p.col_span = col_span;
    p
}

fn positions() -> impl Iterator<Item = GridPosition> {
    VALUES.into_iter().flat_map(|row| {
        VALUES.into_iter().flat_map(move |col| {
            VALUES.into_iter().flat_map(move |row_span| {
                VALUES
                    .into_iter()
                    .map(move |col_span| position(row, col, row_span, col_span))
            })
        })
    })
}

fn fits(rows: u8, cols: u8, p: GridPosition) -> bool {
    p.row < rows
        && p.col < cols
        && u32::from(p.row) + u32::from(p.row_span) <= u32::from(rows)
        && u32::from(p.col) + u32::from(p.col_span) <= u32::from(cols)
}

/// Offset and length of a span along one axis of `total()`.
fn axis(length: u32, cells: u8, spacing: u32, start: u8, span: u8) -> (i32, u32) {
    let cells = u32::from(cells);
    let start = u32::from(start);
    let cell = (length - spacing * (cells - 1)) / cells;
    let span = u32::from(span).min(cells - start);
    let size = cell * span + spacing * span.saturating_sub(1);
    ((start * (cell + spacing)) as i32, size)
}

fn expected(rows: u8, cols: u8, spacing: u32, p: GridPosition) -> Rectangle {
    if p.row >= rows || p.col >= cols {
        return Rectangle::new(total().top_left, Size::zero());
    }
    let (x, width) = axis(200, cols, spacing, p.col, p.col_span);
    let (y, height) = axis(100, rows, spacing, p.row, p.row_span);
    rect(10 + x, 20 + y, width, height)
}

fn inside_total(r: Rectangle) -> bool {
    let t = total();
    let right = |r: Rectangle| i64::from(r.top_left.x) + i64::from(r.size.width);
    let bottom = |r: Rectangle| i64::from(r.top_left.y) + i64::from(r.size.height);
    r.top_left.x >= t.top_left.x
        && r.top_left.y >= t.top_left.y
        && right(r) <= right(t)
        && bottom(r) <= bottom(t)
}

#[test]
fn audit_cases() {
    let grid = GridLayout::new(2, 2);
    let cell = |p| grid.calculate_cell_viewport(total(), p, 10);
    let nothing = rect(10, 20, 0, 0);

    assert_eq!(cell(GridPosition::new(5, 5)), nothing);
    assert_eq!(
        cell(GridPosition::with_span(1, 1, 3, 3)),
        rect(115, 75, 95, 45)
    );
    assert_eq!(
        SimpleDashboard::new(2, 2, 10).get_viewport(GridPosition::new(5, 5), total()),
        nothing
    );
    assert_eq!(
        grid.calculate_viewports::<4>(total(), &[GridPosition::new(2, 0)], 10),
        Err(ChartError::InvalidConfiguration)
    );
}

#[test]
fn single_cell_functions_clip_to_the_grid() {
    for (rows, cols) in GRIDS {
        for spacing in SPACINGS {
            let grid = GridLayout::new(rows, cols);
            let dashboard = SimpleDashboard::new(rows, cols, spacing);
            for p in positions() {
                let want = expected(rows, cols, spacing, p);
                let got = grid.calculate_cell_viewport(total(), p, spacing);
                assert_eq!(got, want, "{rows}x{cols}, spacing {spacing}, {p:?}");
                assert_eq!(dashboard.get_viewport(p, total()), want);
                assert!(inside_total(got), "{got:?} from {p:?}");
            }
        }
    }
}

#[test]
fn calculate_viewports_rejects_what_does_not_fit_the_grid() {
    for (rows, cols) in GRIDS {
        for spacing in SPACINGS {
            let grid = GridLayout::new(rows, cols);
            for p in positions() {
                let got = grid.calculate_viewports::<1>(total(), &[p], spacing);
                let got = got.map(|v| v[0]);
                let want = if fits(rows, cols, p) {
                    Ok(expected(rows, cols, spacing, p))
                } else {
                    Err(ChartError::InvalidConfiguration)
                };
                assert_eq!(got, want, "{rows}x{cols}, spacing {spacing}, {p:?}");
            }
        }
    }
}

#[test]
fn one_bad_position_is_reported_before_a_full_output() {
    let grid = GridLayout::new(2, 2);
    let inside = GridPosition::new(0, 0);
    let outside = GridPosition::new(0, 2);
    for positions in [[outside, inside, inside], [inside, inside, outside]] {
        for result in [
            grid.calculate_viewports::<4>(total(), &positions, 4)
                .map(|v| v.len()),
            grid.calculate_viewports::<1>(total(), &positions, 4)
                .map(|v| v.len()),
        ] {
            assert_eq!(result, Err(ChartError::InvalidConfiguration));
        }
    }
    assert_eq!(
        grid.calculate_viewports::<1>(total(), &[inside, inside], 4),
        Err(ChartError::MemoryFull)
    );
}

#[test]
fn zero_rows_or_columns_count_as_one() {
    let mut grid = GridLayout::new(1, 1);
    // `new` clamps to 1; the fields are public so 0 can still be set.
    grid.rows = 0;
    grid.cols = 0;
    let spanning = GridPosition::with_span(0, 0, 3, 3);
    assert_eq!(grid.calculate_cell_viewport(total(), spanning, 4), total());
    assert_eq!(
        grid.calculate_viewports::<1>(total(), &[spanning], 4),
        Err(ChartError::InvalidConfiguration)
    );
    let only = grid.calculate_viewports::<1>(total(), &[GridPosition::new(0, 0)], 4);
    assert_eq!(only.map(|v| v[0]), Ok(total()));
}

#[test]
fn extreme_grids_viewports_and_spacings() {
    let huge = rect(i32::MAX, i32::MIN, u32::MAX, u32::MAX);
    let grid = GridLayout::new(255, 255);
    for spacing in [0, 1, u32::MAX] {
        for p in [
            position(255, 0, 1, 1),
            position(0, 255, 255, 255),
            position(255, 255, 0, 0),
        ] {
            assert_eq!(
                grid.calculate_cell_viewport(huge, p, spacing),
                Rectangle::new(huge.top_left, Size::zero())
            );
            assert_eq!(
                grid.calculate_viewports::<1>(huge, &[p], spacing),
                Err(ChartError::InvalidConfiguration)
            );
        }
        // A span cut at the last row and column is the same as one that ends
        // there.
        assert_eq!(
            grid.calculate_cell_viewport(huge, position(254, 253, 255, 255), spacing),
            grid.calculate_cell_viewport(huge, position(254, 253, 1, 2), spacing)
        );
    }
}
