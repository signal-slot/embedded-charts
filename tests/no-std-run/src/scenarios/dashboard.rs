//! Dashboard scenarios.
//!
//! The drawing scenarios lay charts out with `GridLayout` and
//! `SimpleDashboard`; `dashboard_cells` puts the cell rectangles themselves
//! into the data checksum.

use crate::{DataSum, FrameBuffer, Scenario};
use core::hint::black_box;
use embedded_charts::chart::traits::{Chart, ChartBuilder, Margins};
use embedded_charts::chart::{BarChart, LineChart, PieChart};
use embedded_charts::dashboard::{
    DashboardLayout, GridLayout, GridPosition, LayoutPreset, SimpleDashboard,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[
    Scenario::draw("dashboard_grid", grid),
    Scenario::draw("dashboard_simple", simple),
    Scenario::data("dashboard_cells", cells),
];

fn frame() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(black_box(128), black_box(64)))
}

/// The cells of `dashboard_grid`: the whole top row, then the two cells below.
fn grid_positions() -> [GridPosition; 3] {
    [
        GridPosition::with_span(0, 0, 1, 2),
        GridPosition::new(1, 0),
        GridPosition::new(1, 1),
    ]
}

fn series() -> Option<StaticDataSeries<Point2D, 256>> {
    let mut data = StaticDataSeries::new();
    for (x, y) in [(0.0, 2.0), (1.0, 7.0), (2.0, 4.0), (3.0, 9.0), (4.0, 5.0)] {
        data.push(Point2D::new(black_box(x), black_box(y))).ok()?;
    }
    Some(data)
}

fn draw_line(fb: &mut FrameBuffer, data: &StaticDataSeries<Point2D, 256>, cell: Rectangle) -> bool {
    let Ok(chart) = LineChart::builder()
        .line_color(black_box(Rgb565::GREEN))
        .margins(Margins::new(2, 2, 2, 2))
        .build()
    else {
        return false;
    };
    chart.draw(data, chart.config(), cell, fb).is_ok()
}

fn draw_bar(fb: &mut FrameBuffer, data: &StaticDataSeries<Point2D, 256>, cell: Rectangle) -> bool {
    let Ok(chart) = BarChart::builder()
        .colors(&[black_box(Rgb565::YELLOW)])
        .build()
    else {
        return false;
    };
    chart.draw(data, chart.config(), cell, fb).is_ok()
}

/// A pie centred in the cell and one pixel inside it.
fn draw_pie(fb: &mut FrameBuffer, data: &StaticDataSeries<Point2D, 256>, cell: Rectangle) -> bool {
    let Ok(chart) = PieChart::builder()
        .radius((cell.size.width.min(cell.size.height) / 2).saturating_sub(1))
        .colors(&[Rgb565::RED, Rgb565::BLUE, Rgb565::CYAN])
        .build()
    else {
        return false;
    };
    chart.draw(data, chart.config(), cell, fb).is_ok()
}

/// A 2x2 grid: a line chart across the top, a bar and a pie chart below.
#[inline(never)]
fn grid(fb: &mut FrameBuffer) -> bool {
    let Some(data) = series() else { return false };
    let layout = GridLayout::new(black_box(2), black_box(2));
    let Ok(v) =
        layout.calculate_viewports::<3>(frame(), black_box(&grid_positions()), black_box(2))
    else {
        return false;
    };
    let &[top, left, right] = v.as_slice() else {
        return false;
    };
    draw_line(fb, &data, top) && draw_bar(fb, &data, left) && draw_pie(fb, &data, right)
}

/// Two charts side by side, then the same pair of cells asked for one at a
/// time, in a second dashboard below them.
#[inline(never)]
fn simple(fb: &mut FrameBuffer) -> bool {
    let Some(data) = series() else { return false };
    let upper = Rectangle::new(Point::zero(), Size::new(black_box(128), black_box(31)));
    let lower = Rectangle::new(Point::new(0, black_box(33)), upper.size);
    let dash = SimpleDashboard::new(black_box(1), black_box(2), black_box(4));
    let Ok(v) = dash.get_all_viewports::<2>(upper, black_box(2)) else {
        return false;
    };
    let &[left, right] = v.as_slice() else {
        return false;
    };
    draw_bar(fb, &data, left)
        && draw_line(fb, &data, right)
        && draw_pie(fb, &data, dash.get_viewport(GridPosition::new(0, 0), lower))
        && draw_line(fb, &data, dash.get_viewport(GridPosition::new(0, 1), lower))
}

fn rect(sum: &mut DataSum, r: Rectangle) {
    sum.i32(r.top_left.x);
    sum.i32(r.top_left.y);
    sum.u32(r.size.width);
    sum.u32(r.size.height);
}

fn rects(sum: &mut DataSum, list: &[Rectangle]) {
    sum.usize(list.len());
    for &r in list {
        rect(sum, r);
    }
}

/// Every way to get cell rectangles, with sizes that do not divide evenly, a
/// shifted origin and the documented edge cases.
#[inline(never)]
fn cells(sum: &mut DataSum) -> bool {
    let total = Rectangle::new(
        Point::new(black_box(-7), black_box(5)),
        Size::new(black_box(131), black_box(67)),
    );
    let layout = GridLayout::new(black_box(3), black_box(4));

    // Spans cut at the grid, a position outside it, and spacing that does not
    // fit.
    for position in black_box([
        GridPosition::new(0, 0),
        GridPosition::new(2, 3),
        GridPosition::with_span(1, 1, 2, 2),
        GridPosition::with_span(2, 3, 5, 5),
        GridPosition::new(3, 0),
    ]) {
        rect(
            sum,
            layout.calculate_cell_viewport(total, position, black_box(3)),
        );
        rect(
            sum,
            layout.calculate_cell_viewport(total, position, black_box(100)),
        );
    }

    let Ok(v) = layout.calculate_viewports::<3>(total, black_box(&grid_positions()), black_box(3))
    else {
        return false;
    };
    rects(sum, &v);

    let dash = SimpleDashboard::new(black_box(3), black_box(4), black_box(3));
    rect(sum, dash.get_viewport(GridPosition::new(1, 2), total));
    let Ok(v) = dash.get_all_viewports::<12>(total, black_box(11)) else {
        return false;
    };
    rects(sum, &v);
    sum.bool(dash.get_all_viewports::<16>(total, black_box(13)).is_err());

    for preset in [
        LayoutPreset::Single,
        LayoutPreset::SideBySide,
        LayoutPreset::Stacked,
        LayoutPreset::Quadrants,
        LayoutPreset::ThreeColumns,
        LayoutPreset::ThreeRows,
        LayoutPreset::Grid3x3,
        LayoutPreset::Grid4x4,
    ] {
        let layout = black_box(preset).to_layout();
        let DashboardLayout::Grid(grid) = layout else {
            return false;
        };
        let panels = usize::from(grid.rows) * usize::from(grid.cols);
        let Ok(v) = layout.calculate_viewports(total, black_box(panels), black_box(1)) else {
            return false;
        };
        rects(sum, &v);
    }
    sum.bool(
        black_box(DashboardLayout::Flexible)
            .calculate_viewports(total, 1, 1)
            .is_err(),
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Body, FB_WIDTH};

    fn draw(name: &str) -> FrameBuffer {
        let s = SCENARIOS.iter().find(|s| s.name == name).unwrap();
        let Body::Draw(f) = s.body else {
            panic!("{name} does not draw")
        };
        let mut fb = FrameBuffer::new();
        assert!(f(&mut fb), "{name} failed");
        fb
    }

    fn lit_in(fb: &FrameBuffer, cell: Rectangle) -> usize {
        fb.pixels()
            .iter()
            .enumerate()
            .filter(|&(i, &p)| {
                let point = Point::new((i % FB_WIDTH) as i32, (i / FB_WIDTH) as i32);
                p != 0 && cell.contains(point)
            })
            .count()
    }

    #[test]
    fn the_family_has_these_scenarios() {
        let names: Vec<_> = SCENARIOS.iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            ["dashboard_grid", "dashboard_simple", "dashboard_cells"]
        );
    }

    #[test]
    fn every_cell_of_the_grid_dashboard_is_drawn() {
        let fb = draw("dashboard_grid");
        let layout = GridLayout::new(2, 2);
        for position in grid_positions() {
            let cell = layout.calculate_cell_viewport(frame(), position, 2);
            assert!(lit_in(&fb, cell) > 0, "{position:?} is empty");
        }
    }

    #[test]
    fn every_cell_of_the_simple_dashboard_is_drawn() {
        let fb = draw("dashboard_simple");
        for y in [0, 33] {
            let dash = SimpleDashboard::new(1, 2, 4);
            let half = Rectangle::new(Point::new(0, y), Size::new(128, 31));
            for col in 0..2 {
                let cell = dash.get_viewport(GridPosition::new(0, col), half);
                assert!(lit_in(&fb, cell) > 0, "column {col} at y {y} is empty");
            }
        }
    }

    #[test]
    fn the_cells_scenario_succeeds() {
        let Some(Body::Data(f)) = SCENARIOS
            .iter()
            .find(|s| s.name == "dashboard_cells")
            .map(|s| s.body)
        else {
            panic!("dashboard_cells is not a data scenario")
        };
        let mut sum = DataSum::new();
        assert!(f(&mut sum));
        assert!(sum.count() > 0);
    }
}
