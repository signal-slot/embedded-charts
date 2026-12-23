//! Grid-based layout system for dashboards

use embedded_graphics::{prelude::*, primitives::Rectangle};
use heapless::Vec;

/// Position in a grid layout
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct GridPosition {
    /// Row index (0-based)
    pub row: u8,
    /// Column index (0-based)
    pub col: u8,
    /// Number of rows this panel spans
    pub row_span: u8,
    /// Number of columns this panel spans  
    pub col_span: u8,
}

impl GridPosition {
    /// Create a new grid position with single cell
    pub fn new(row: u8, col: u8) -> Self {
        Self {
            row,
            col,
            row_span: 1,
            col_span: 1,
        }
    }

    /// Create a position that spans multiple cells
    pub fn with_span(row: u8, col: u8, row_span: u8, col_span: u8) -> Self {
        Self {
            row,
            col,
            row_span: row_span.max(1),
            col_span: col_span.max(1),
        }
    }
}

fn sat_i32(v: i64) -> i32 {
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn sat_u32(v: u64) -> u32 {
    v.min(u64::from(u32::MAX)) as u32
}

/// Grid-based layout for arranging charts
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct GridLayout {
    /// Number of rows in the grid
    pub rows: u8,
    /// Number of columns in the grid
    pub cols: u8,
}

impl GridLayout {
    /// Create a new grid layout
    pub fn new(rows: u8, cols: u8) -> Self {
        Self {
            rows: rows.max(1),
            cols: cols.max(1),
        }
    }

    /// Calculate the viewport for a specific grid position
    ///
    /// A span that reaches past the grid is cut at the last row and column. A
    /// position whose `row` or `col` is outside the grid gives a zero-size
    /// rectangle at the top left of `total_viewport`, whatever its span. A
    /// span of zero (only possible by setting the field) gives a zero height
    /// or width at the cell's origin. Zero `rows` or `cols` count as one.
    ///
    /// Where the cells are less than 1 px wide, the result is zero wide
    /// whatever `col_span` is, and likewise for the height and `row_span`.
    ///
    /// Rectangles with pixels lie inside `total_viewport`. A spacing that does
    /// not fit in it is not reduced: the cells are then empty, but their
    /// corners stay `spacing` apart and can lie outside `total_viewport`.
    /// Corners saturate at `i32::MAX`, so cells beyond it can overlap.
    pub fn calculate_cell_viewport(
        &self,
        total_viewport: Rectangle,
        position: GridPosition,
        spacing: u32,
    ) -> Rectangle {
        // All arithmetic is done in 64 bits and saturated back, so any spacing,
        // span, position or viewport origin is safe. `rows`/`cols` are public
        // fields, so a zero is treated as one.
        let rows = u64::from(self.rows.max(1));
        let cols = u64::from(self.cols.max(1));
        let spacing = u64::from(spacing);

        if u64::from(position.row) >= rows || u64::from(position.col) >= cols {
            return Rectangle::new(total_viewport.top_left, Size::zero());
        }

        let h_spacing = spacing * (cols - 1);
        let v_spacing = spacing * (rows - 1);

        // Calculate cell dimensions
        let cell_width = u64::from(total_viewport.size.width).saturating_sub(h_spacing) / cols;
        let cell_height = u64::from(total_viewport.size.height).saturating_sub(v_spacing) / rows;

        // Calculate position
        let x = sat_i32(
            i64::from(total_viewport.top_left.x)
                + i64::from(position.col) * (cell_width as i64 + spacing as i64),
        );
        let y = sat_i32(
            i64::from(total_viewport.top_left.y)
                + i64::from(position.row) * (cell_height as i64 + spacing as i64),
        );

        // Calculate size with span
        let col_span = u64::from(position.col_span).min(cols - u64::from(position.col));
        let row_span = u64::from(position.row_span).min(rows - u64::from(position.row));
        // A span over empty cells is empty too, not the gaps between them.
        let length = |cell: u64, span: u64| {
            if cell == 0 {
                0
            } else {
                sat_u32(cell * span + spacing * span.saturating_sub(1))
            }
        };
        let width = length(cell_width, col_span);
        let height = length(cell_height, row_span);

        Rectangle::new(Point::new(x, y), Size::new(width, height))
    }

    /// Viewports for the first `panel_count` cells in row-major order,
    /// without an intermediate position list.
    ///
    /// Zero `rows` or `cols` count as one. A `panel_count` above the number of
    /// cells is `InvalidConfiguration`, checked before the capacity `N`.
    pub(super) fn calculate_auto_viewports<const N: usize>(
        &self,
        total_viewport: Rectangle,
        panel_count: usize,
        spacing: u32,
    ) -> crate::error::ChartResult<Vec<Rectangle, N>> {
        let rows = self.rows.max(1);
        let cols = self.cols.max(1);
        if panel_count > usize::from(rows) * usize::from(cols) {
            return Err(crate::error::ChartError::InvalidConfiguration);
        }

        let mut viewports = Vec::new();
        let mut index = 0;

        'outer: for row in 0..rows {
            for col in 0..cols {
                if index >= panel_count {
                    break 'outer;
                }
                let viewport = self.calculate_cell_viewport(
                    total_viewport,
                    GridPosition::new(row, col),
                    spacing,
                );
                viewports
                    .push(viewport)
                    .map_err(|_| crate::error::ChartError::MemoryFull)?;
                index += 1;
            }
        }

        Ok(viewports)
    }

    /// Calculate viewports for all panels in order
    ///
    /// Returns one rectangle per position, as
    /// [`calculate_cell_viewport`](Self::calculate_cell_viewport) computes it,
    /// but nothing is clipped: every position and span must lie inside the
    /// grid. A span of zero is accepted inside the grid and gives a zero
    /// height or width. Zero `rows` or `cols` count as one.
    ///
    /// # Errors
    ///
    /// - `InvalidConfiguration` if a `row` or `col` is outside the grid, or a
    ///   span reaches past its last row or column.
    /// - `MemoryFull` if all positions fit the grid but there are more than
    ///   `N`.
    ///
    /// When both apply the result is `InvalidConfiguration`.
    pub fn calculate_viewports<const N: usize>(
        &self,
        total_viewport: Rectangle,
        positions: &[GridPosition],
        spacing: u32,
    ) -> crate::error::ChartResult<Vec<Rectangle, N>> {
        let rows = u16::from(self.rows.max(1));
        let cols = u16::from(self.cols.max(1));
        let fits = |p: &GridPosition| {
            p.row < self.rows.max(1)
                && p.col < self.cols.max(1)
                && u16::from(p.row) + u16::from(p.row_span) <= rows
                && u16::from(p.col) + u16::from(p.col_span) <= cols
        };
        if !positions.iter().all(fits) {
            return Err(crate::error::ChartError::InvalidConfiguration);
        }

        let mut viewports = Vec::new();

        for position in positions {
            let viewport = self.calculate_cell_viewport(total_viewport, *position, spacing);
            viewports
                .push(viewport)
                .map_err(|_| crate::error::ChartError::MemoryFull)?;
        }

        Ok(viewports)
    }
}

impl Default for GridLayout {
    fn default() -> Self {
        Self::new(2, 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_position() {
        let pos = GridPosition::new(1, 2);
        assert_eq!(pos.row, 1);
        assert_eq!(pos.col, 2);
        assert_eq!(pos.row_span, 1);
        assert_eq!(pos.col_span, 1);

        let span_pos = GridPosition::with_span(0, 0, 2, 3);
        assert_eq!(span_pos.row_span, 2);
        assert_eq!(span_pos.col_span, 3);
    }

    #[test]
    fn test_grid_layout_2x2() {
        let layout = GridLayout::new(2, 2);
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 200));

        // Test top-left cell
        let cell = layout.calculate_cell_viewport(
            viewport,
            GridPosition::new(0, 0),
            10, // spacing
        );
        assert_eq!(cell.top_left, Point::new(0, 0));
        assert_eq!(cell.size, Size::new(95, 95)); // (200 - 10) / 2 = 95

        // Test bottom-right cell
        let cell = layout.calculate_cell_viewport(viewport, GridPosition::new(1, 1), 10);
        assert_eq!(cell.top_left, Point::new(105, 105)); // 95 + 10 = 105
        assert_eq!(cell.size, Size::new(95, 95));
    }

    #[test]
    fn test_grid_layout_with_span() {
        let layout = GridLayout::new(3, 3);
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(320, 320));

        // Test 2x2 span starting at (0,0)
        let cell =
            layout.calculate_cell_viewport(viewport, GridPosition::with_span(0, 0, 2, 2), 10);
        assert_eq!(cell.top_left, Point::new(0, 0));
        assert_eq!(cell.size, Size::new(210, 210)); // 2*100 + 10 = 210
    }
}
