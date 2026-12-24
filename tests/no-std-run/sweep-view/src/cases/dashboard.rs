//! Dashboard layouts.

use super::axis::build_axis;
use super::{area, limits, COLORS};
use crate::{Frame, Rng, Sum};
use embedded_charts::axes::{AxisOrientation, AxisPosition};
use embedded_charts::chart::traits::{Chart, ChartBuilder, Margins};
use embedded_charts::chart::LineChart;
use embedded_charts::dashboard::{
    DashboardLayout, GridLayout, GridPosition, LayoutPreset, SimpleDashboard,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    primitives::Rectangle,
};

/// A line chart with axes in each cell that is large enough; the others are
/// filled.
pub fn dashboard(rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let total = area(rng, 48, 32);
    let spacing = rng.uint(0, 6);
    let (rows, cols) = (rng.uint(1, 3) as u8, rng.uint(1, 4) as u8);
    let layout = SimpleDashboard::new(rows, cols, spacing);
    let panels = rng.index(usize::from(rows) * usize::from(cols)) + 1;
    let Ok(cells) = layout.get_all_viewports::<12>(total, panels) else {
        return false;
    };
    for cell in &cells {
        sum.rect(*cell);
        let drawn = if cell.size.width < 24 || cell.size.height < 12 {
            frame.fill_solid(cell, rng.pick(&COLORS)).is_ok()
        } else {
            chart(rng, *cell, frame)
        };
        if !drawn {
            return false;
        }
    }
    true
}

fn chart(rng: &mut Rng, cell: Rectangle, frame: &mut Frame) -> bool {
    let (x_limits, y_limits) = (limits(rng), limits(rng));
    let margin = rng.uint(0, 5);
    let mut builder = LineChart::builder()
        .line_color(rng.pick(&COLORS))
        .line_width(rng.uint(1, 3))
        .margins(Margins::new(margin, margin, margin, margin));
    if rng.flag() {
        builder = builder.background_color(rng.pick(&COLORS));
    }
    if rng.flag() {
        let (Some(x), Some(y)) = (
            build_axis(
                rng,
                x_limits.0,
                x_limits.1,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ),
            build_axis(
                rng,
                y_limits.0,
                y_limits.1,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ),
        ) else {
            return false;
        };
        builder = builder.with_x_axis(x).with_y_axis(y);
    }
    let Ok(chart) = builder.build() else {
        return false;
    };

    let mut data = StaticDataSeries::<Point2D, 256>::new();
    let last = rng.int(1, 11);
    for i in 0..=last {
        let x = x_limits.0 + (x_limits.1 - x_limits.0) * (i as f32 / last as f32);
        let y = y_limits.0 + (y_limits.1 - y_limits.0) * rng.ratio(0, 100, 100);
        if data.push(Point2D::new(x, y)).is_err() {
            return false;
        }
    }
    chart.draw(&data, chart.config(), cell, frame).is_ok()
}

/// Cell rectangles only: larger grids, spans, positions outside the grid,
/// spacing that does not fit, origins outside the frame and the presets.
pub fn cells(rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    let total = Rectangle::new(
        Point::new(rng.int(-300, 300), rng.int(-300, 300)),
        Size::new(rng.uint(0, 800), rng.uint(0, 480)),
    );
    let widest = if rng.one_in(4) { 500 } else { 12 };
    let spacing = rng.uint(0, widest);
    let (rows, cols) = (rng.uint(0, 9) as u8, rng.uint(0, 9) as u8);
    let grid = GridLayout::new(rows, cols);
    // Mostly single cells of the grid, or else also positions outside it.
    let inside = !rng.one_in(4);
    let positions: [GridPosition; 6] = core::array::from_fn(|_| {
        if inside {
            GridPosition::new(
                rng.index(usize::from(rows.max(1))) as u8,
                rng.index(usize::from(cols.max(1))) as u8,
            )
        } else {
            GridPosition::with_span(
                rng.uint(0, 9) as u8,
                rng.uint(0, 9) as u8,
                rng.uint(0, 4) as u8,
                rng.uint(0, 4) as u8,
            )
        }
    });
    for position in positions {
        sum.rect(grid.calculate_cell_viewport(total, position, spacing));
    }
    let wanted = rng.index(positions.len() + 1);
    let listed = grid.calculate_viewports::<5>(total, &positions[..wanted], spacing);

    let layout = match rng.index(10) {
        0 | 1 => DashboardLayout::Grid(grid),
        2 => LayoutPreset::Single.to_layout(),
        3 => LayoutPreset::SideBySide.to_layout(),
        4 => LayoutPreset::Stacked.to_layout(),
        5 => LayoutPreset::Quadrants.to_layout(),
        6 => LayoutPreset::ThreeColumns.to_layout(),
        7 => LayoutPreset::ThreeRows.to_layout(),
        8 => LayoutPreset::Grid3x3.to_layout(),
        _ => LayoutPreset::Grid4x4.to_layout(),
    };
    let panels = match layout {
        // Now and then one panel too many.
        DashboardLayout::Grid(grid) if !rng.one_in(8) => {
            rng.index(usize::from(grid.rows) * usize::from(grid.cols) + 1)
        }
        _ => 17,
    };
    let automatic = layout.calculate_viewports(total, panels.min(17), spacing);

    // Too many panels or a position outside the grid are errors.
    sum.bool(listed.is_ok());
    sum.bool(automatic.is_ok());
    for cell in listed.iter().flatten().chain(automatic.iter().flatten()) {
        sum.rect(*cell);
    }
    listed.is_ok() && automatic.is_ok()
}
