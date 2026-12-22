//! The automatic dashboard layouts report panels that do not fit the grid
//! instead of returning fewer rectangles than asked for. Integer geometry
//! only, so this holds under every math backend.

use embedded_charts::dashboard::{
    DashboardLayout, GridLayout, GridPosition, SimpleDashboard, MAX_DASHBOARD_CHARTS,
};
use embedded_charts::error::ChartError;
use embedded_graphics::{geometry::Point, geometry::Size, primitives::Rectangle};
use heapless::Vec;

fn total() -> Rectangle {
    Rectangle::new(Point::new(3, -7), Size::new(317, 241))
}

fn grid(rows: u8, cols: u8) -> GridLayout {
    let mut g = GridLayout::new(1, 1);
    // `new` clamps to 1; the fields are public so 0 can still be set.
    g.rows = rows;
    g.cols = cols;
    g
}

/// The first `count` cells of the grid in row-major order.
fn cells(rows: u8, cols: u8, spacing: u32, count: usize) -> Vec<Rectangle, MAX_DASHBOARD_CHARTS> {
    let g = GridLayout::new(rows, cols);
    let cols = usize::from(cols.max(1));
    (0..count)
        .map(|i| {
            let position = GridPosition::new((i / cols) as u8, (i % cols) as u8);
            g.calculate_cell_viewport(total(), position, spacing)
        })
        .collect()
}

#[test]
fn simple_dashboard_fewer_and_exact_fill_cells_in_order() {
    let dashboard = SimpleDashboard::new(2, 3, 4);
    for count in [0, 1, 5, 6] {
        let got = dashboard.get_all_viewports::<MAX_DASHBOARD_CHARTS>(total(), count);
        assert_eq!(got, Ok(cells(2, 3, 4, count)), "{count} panels");
    }
}

#[test]
fn simple_dashboard_rejects_more_panels_than_cells() {
    let dashboard = SimpleDashboard::new(2, 2, 4);
    for count in [5, 6, MAX_DASHBOARD_CHARTS + 1, usize::MAX] {
        let got = dashboard.get_all_viewports::<MAX_DASHBOARD_CHARTS>(total(), count);
        assert_eq!(got, Err(ChartError::InvalidConfiguration), "{count} panels");
    }
}

#[test]
fn layout_fewer_and_exact_fill_cells_in_order() {
    let layout = DashboardLayout::Grid(GridLayout::new(2, 3));
    for count in [0, 1, 5, 6] {
        let got = layout.calculate_viewports(total(), count, 4);
        assert_eq!(got, Ok(cells(2, 3, 4, count)), "{count} panels");
    }
}

#[test]
fn layout_rejects_more_panels_than_cells() {
    let layout = DashboardLayout::Grid(GridLayout::new(2, 2));
    for count in [5, 6, MAX_DASHBOARD_CHARTS + 1, usize::MAX] {
        let got = layout.calculate_viewports(total(), count, 4);
        assert_eq!(got, Err(ChartError::InvalidConfiguration), "{count} panels");
    }
}

#[test]
fn zero_rows_or_columns_count_as_one() {
    for (rows, cols) in [(0, 0), (0, 3), (3, 0)] {
        let layout = DashboardLayout::Grid(grid(rows, cols));
        let fit = usize::from(rows.max(1)) * usize::from(cols.max(1));
        for count in [0, fit - 1, fit] {
            let got = layout.calculate_viewports(total(), count, 4);
            assert_eq!(
                got,
                Ok(cells(rows, cols, 4, count)),
                "{rows}x{cols}, {count} panels"
            );
        }
        assert_eq!(
            layout.calculate_viewports(total(), fit + 1, 4),
            Err(ChartError::InvalidConfiguration),
            "{rows}x{cols}"
        );
    }
    // `SimpleDashboard` clamps in its constructor.
    let dashboard = SimpleDashboard::new(0, 0, 4);
    assert_eq!(
        dashboard.get_all_viewports::<4>(total(), 1),
        Ok(Vec::from_slice(&[total()]).unwrap())
    );
    assert_eq!(
        dashboard.get_all_viewports::<4>(total(), 2),
        Err(ChartError::InvalidConfiguration)
    );
}

#[test]
fn output_too_small_is_memory_full_only_when_the_grid_has_room() {
    let dashboard = SimpleDashboard::new(3, 3, 2);
    assert_eq!(
        dashboard.get_all_viewports::<4>(total(), 9),
        Err(ChartError::MemoryFull)
    );
    // Too many for the grid and for the output: the grid is reported.
    assert_eq!(
        dashboard.get_all_viewports::<4>(total(), 10),
        Err(ChartError::InvalidConfiguration)
    );

    let layout = DashboardLayout::Grid(GridLayout::new(5, 5));
    assert_eq!(
        layout.calculate_viewports(total(), MAX_DASHBOARD_CHARTS + 1, 0),
        Err(ChartError::MemoryFull)
    );
    assert_eq!(
        layout.calculate_viewports(total(), 26, 0),
        Err(ChartError::InvalidConfiguration)
    );
}
