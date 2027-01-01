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
use embedded_charts::error::ChartError;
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
    let vp = Rectangle::new(
        Point::new(i32::MAX, i32::MAX),
        Size::new(u32::MAX, u32::MAX),
    );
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
    let c = Rectangle::new(
        Point::new(i32::MAX, i32::MIN),
        Size::new(u32::MAX, u32::MAX),
    );
    let _ = ComponentPositioning::center_in_container(Size::new(u32::MAX, u32::MAX), c);
}

#[test]
fn regression_viewport_visible_extreme() {
    let vp = Viewport::new(Rectangle::new(
        Point::new(i32::MAX, i32::MAX),
        Size::new(u32::MAX, u32::MAX),
    ));
    let _ = vp.is_point_visible(Point::new(i32::MAX, i32::MAX));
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

// ---- properties ------------------------------------------------------------

proptest! {
    #[test]
    fn grid_cell_viewport_never_panics(
        rows in any_u8(), cols in any_u8(),
        vp in adversarial_viewport(),
        row in any_u8(), col in any_u8(), rs in any_u8(), cs in any_u8(),
        spacing in any_u32(),
    ) {
        let g = grid(rows, cols);
        let pos = GridPosition::with_span(row, col, rs, cs);
        let _ = g.calculate_cell_viewport(vp, pos, spacing);
        // `GridPosition` is `#[non_exhaustive]`; its fields are still public,
        // so set raw (possibly zero) spans directly.
        let mut raw = GridPosition::new(row, col);
        raw.row_span = rs;
        raw.col_span = cs;
        let _ = g.calculate_cell_viewport(vp, raw, spacing);
    }

    #[test]
    fn grid_viewports_never_panic(
        rows in any_u8(), cols in any_u8(),
        vp in adversarial_viewport(),
        positions in proptest::collection::vec((any_u8(), any_u8(), any_u8(), any_u8()), 0..40),
        spacing in any_u32(),
    ) {
        let g = grid(rows, cols);
        let pos: Vec<GridPosition> = positions
            .iter()
            .map(|&(r, c, rs, cs)| GridPosition::with_span(r, c, rs, cs))
            .collect();
        let res = g.calculate_viewports::<16>(vp, &pos, spacing);
        // Over capacity must be an Err, never a panic.
        if pos.len() > 16 {
            prop_assert!(res.is_err());
        }
    }

    // Cells of a sane grid lie inside the viewport (exception: spacing wider
    // than the viewport, where cells collapse to zero size but are still
    // positioned by the spacing, so it is excluded).
    #[test]
    fn auto_cells_inside_viewport(
        rows in 1u8..=8, cols in 1u8..=8,
        vp in normal_viewport(),
        spacing in 0u32..8,
        n in 0usize..=64,
    ) {
        let d = SimpleDashboard::new(rows, cols, spacing);
        let res = d.get_all_viewports::<64>(vp, n);
        let cells = (rows as usize) * (cols as usize);
        if n > cells {
            prop_assert_eq!(res, Err(ChartError::InvalidConfiguration));
        } else {
            let v = res.unwrap();
            prop_assert_eq!(v.len(), n);
            for r in v.iter() {
                prop_assert!(contains(&vp, r), "{:?} not in {:?}", r, vp);
            }
        }
    }

    #[test]
    fn simple_dashboard_never_panics(
        rows in any_u8(), cols in any_u8(), spacing in any_u32(),
        vp in adversarial_viewport(),
        row in any_u8(), col in any_u8(), n in 0usize..40,
    ) {
        let d = SimpleDashboard::new(rows, cols, spacing);
        let _ = d.get_viewport(GridPosition::new(row, col), vp);
        let _ = d.get_all_viewports::<16>(vp, n);
        let _ = d.get_all_viewports::<0>(vp, n);
    }

    #[test]
    fn dashboard_layout_never_panics(
        rows in any_u8(), cols in any_u8(), spacing in any_u32(),
        vp in adversarial_viewport(), n in any::<usize>().prop_map(|n| n % 64),
        preset in 0usize..8,
    ) {
        let p = [
            LayoutPreset::Single, LayoutPreset::SideBySide, LayoutPreset::Stacked,
            LayoutPreset::Quadrants, LayoutPreset::ThreeColumns, LayoutPreset::ThreeRows,
            LayoutPreset::Grid3x3, LayoutPreset::Grid4x4,
        ];
        let layout = p.into_iter().nth(preset).unwrap().to_layout();
        let r = layout.calculate_viewports(vp, n, spacing);
        if n > 16 { prop_assert!(r.is_err() || r.unwrap().len() <= 16); }
        let _ = DashboardLayout::Grid(grid(rows, cols)).calculate_viewports(vp, n, spacing);
        let _ = DashboardLayout::Flexible.calculate_viewports(vp, n, spacing);
    }

    #[test]
    fn chart_layout_never_panics(
        area in adversarial_viewport(),
        margins in any_margins(),
        title in any_u32(), x_axis in any_u32(), y_axis in any_u32(),
        legend_size in any_size(), pos in 0usize..4,
    ) {
        let position = [LegendPosition::Top, LegendPosition::Bottom,
                        LegendPosition::Left, LegendPosition::Right][pos];
        let l = ChartLayout::new(area).with_margins(margins);
        let _ = l.chart_area();
        let _ = l.validate();
        let steps: [&dyn Fn(ChartLayout) -> Option<ChartLayout>; 4] = [
            &|l| l.with_title(title).ok(),
            &|l| l.with_legend(position, legend_size).ok(),
            &|l| l.with_x_axis(x_axis).ok(),
            &|l| l.with_y_axis(y_axis).ok(),
        ];
        let mut cur = Some(l);
        for s in steps {
            cur = cur.and_then(s);
        }
        if let Some(c) = cur {
            let _ = c.validate();
        }
    }

    // Reserved areas of a layout built from sane numbers stay in the total area.
    #[test]
    fn chart_layout_areas_inside_total(
        area in normal_viewport(),
        m in 0u32..40, title in 0u32..60, axis in 0u32..60, legend in (0u32..80, 0u32..80),
    ) {
        let l = ChartLayout::new(area)
            .with_margins(Margins::all(m))
            .with_title(title).ok()
            .and_then(|l| l.with_legend(LegendPosition::Right, Size::new(legend.0, legend.1)).ok())
            .and_then(|l| l.with_x_axis(axis).ok())
            .and_then(|l| l.with_y_axis(axis).ok());
        if let Some(l) = l {
            prop_assert!(contains(&area, &l.chart_area), "{:?} {:?}", l.chart_area, area);
            for a in [l.title_area, l.x_axis_area, l.y_axis_area].into_iter().flatten() {
                prop_assert!(contains(&area, &a));
            }
        }
    }

    #[test]
    fn viewport_transform_never_panics(
        area in adversarial_viewport(), bounds in adversarial_viewport(),
        zoom in adversarial_f32(), offset in any_position(), p in any_position(),
    ) {
        let v = Viewport::new(area).with_zoom(zoom).with_offset(offset);
        let _ = v.transform_point(p, bounds);
        let _ = v.is_point_visible(p);
        let _ = v.visible_data_bounds(bounds);
    }

    #[test]
    fn component_positioning_never_panics(
        c in adversarial_viewport(), size in any_size(), margin in any_u32(),
        sizes in proptest::collection::vec(any_size(), 0..24), spacing in any_u32(),
    ) {
        let _ = ComponentPositioning::center_in_container(size, c);
        let _ = ComponentPositioning::align_top_left(c, margin);
        let _ = ComponentPositioning::align_top_right(size, c, margin);
        let _ = ComponentPositioning::align_bottom_left(size, c, margin);
        let _ = ComponentPositioning::align_bottom_right(size, c, margin);
        let h = ComponentPositioning::distribute_horizontal(&sizes, c, spacing);
        let v = ComponentPositioning::distribute_vertical(&sizes, c, spacing);
        if sizes.is_empty() {
            prop_assert!(h.unwrap().is_empty());
            prop_assert!(v.unwrap().is_empty());
        }
    }
}

/// The line and bar panels of a 2x2 dashboard.
#[cfg(all(feature = "line", feature = "bar"))]
#[test]
fn clipping_target_dashboard_line_and_bar() {
    use embedded_charts::chart::traits::{Chart, ChartBuilder};
    use embedded_charts::chart::{BarChart, LineChart};
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
    let line = LineChart::<Rgb565>::builder()
        .background_color(Rgb565::BLACK)
        .build()
        .unwrap();
    let bar = BarChart::<Rgb565>::builder()
        .background_color(Rgb565::BLACK)
        .build()
        .unwrap();
    let dashboard = SimpleDashboard::new(2, 2, 4);
    assert_draws_clipped(CLIPPING_VIEWPORTS, |viewport, target| {
        let cell = |column| dashboard.get_viewport(GridPosition::new(0, column), viewport);
        let data = clipping_series();
        let _ = line.draw(&data, line.config(), cell(0), target);
        let _ = bar.draw(&data, bar.config(), cell(1), target);
    });
}

/// Areas of ordinary size that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

/// A legend with a background and a border.
fn boxed_legend() -> embedded_charts::legend::StandardLegend<embedded_graphics::pixelcolor::Rgb565>
{
    use embedded_charts::legend::{
        types::{LegendEntryType, StandardLegendEntry},
        Legend, LegendStyle, StandardLegend,
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
    let mut legend = StandardLegend::new(embedded_charts::legend::LegendPosition::Right);
    let mut style = LegendStyle::<Rgb565>::default();
    style.background.color = Some(Rgb565::BLACK);
    style.background.border_color = Some(Rgb565::WHITE);
    style.background.border_width = 1;
    legend.set_style(style);
    let bar = LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    };
    legend
        .add_entry(StandardLegendEntry::new("label", bar).unwrap())
        .unwrap();
    legend
}

fn presets() -> [LayoutPreset; 8] {
    [
        LayoutPreset::Single,
        LayoutPreset::SideBySide,
        LayoutPreset::Stacked,
        LayoutPreset::Quadrants,
        LayoutPreset::ThreeColumns,
        LayoutPreset::ThreeRows,
        LayoutPreset::Grid3x3,
        LayoutPreset::Grid4x4,
    ]
}

/// A legend in every cell of every preset, and in a spanning cell, all drawn
/// through a `PanelTarget` too.
#[test]
fn preset_cells_in_areas_past_the_limit() {
    use embedded_charts::dashboard::PanelTarget;
    use embedded_charts::legend::{LegendRenderer, StandardLegendRenderer};
    use embedded_graphics::pixelcolor::Rgb565;
    let legend = boxed_legend();
    let renderer = StandardLegendRenderer::<Rgb565>::new();
    for preset in presets() {
        let layout = preset.to_layout();
        let DashboardLayout::Grid(grid) = layout else {
            panic!("every preset is a grid");
        };
        let cells = usize::from(grid.rows) * usize::from(grid.cols);
        for spacing in [0, 4] {
            assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                let auto = layout
                    .calculate_viewports(viewport, cells, spacing)
                    .unwrap();
                let spanning = [GridPosition::with_span(0, 0, grid.rows, grid.cols)];
                let spanned = grid
                    .calculate_viewports::<1>(viewport, &spanning, spacing)
                    .unwrap();
                let mut panel = PanelTarget::new(target);
                for cell in auto.iter().chain(&spanned) {
                    renderer.render(&legend, *cell, &mut panel).unwrap();
                }
                panel.finish().unwrap();
            });
        }
    }
}

/// The areas a `ChartLayout` reserves, each with a legend in it.
#[test]
fn chart_layout_areas_past_the_limit() {
    use embedded_charts::legend::{LegendRenderer, StandardLegendRenderer};
    use embedded_graphics::pixelcolor::Rgb565;
    let legend = boxed_legend();
    let renderer = StandardLegendRenderer::<Rgb565>::new();
    for position in [
        LegendPosition::Top,
        LegendPosition::Bottom,
        LegendPosition::Left,
        LegendPosition::Right,
    ] {
        assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
            let layout = ChartLayout::new(viewport)
                .with_margins(Margins::all(4))
                .with_title(20)
                .unwrap()
                .with_legend(position, Size::new(60, 40))
                .unwrap()
                .with_x_axis(20)
                .unwrap()
                .with_y_axis(30)
                .unwrap();
            layout.validate().unwrap();
            let areas = [
                layout.title_area,
                layout.legend_area,
                layout.x_axis_area,
                layout.y_axis_area,
                Some(layout.chart_area()),
            ];
            for area in areas.into_iter().flatten() {
                renderer.render(&legend, area, target).unwrap();
            }
        });
    }
}

/// The line and bar panels of a 2x2 dashboard.
#[cfg(all(feature = "line", feature = "bar"))]
#[test]
fn line_and_bar_panels_past_the_limit() {
    use embedded_charts::chart::traits::{Chart, ChartBuilder};
    use embedded_charts::chart::{BarChart, LineChart};
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
    let line = LineChart::<Rgb565>::builder()
        .background_color(Rgb565::BLACK)
        .build()
        .unwrap();
    let bar = BarChart::<Rgb565>::builder()
        .background_color(Rgb565::BLACK)
        .build()
        .unwrap();
    let dashboard = SimpleDashboard::new(2, 2, 4);
    assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
        let data = clipping_series();
        let mut panel = embedded_charts::dashboard::PanelTarget::new(target);
        for row in 0..2 {
            let cell = |column| dashboard.get_viewport(GridPosition::new(row, column), viewport);
            let _ = line.draw(&data, line.config(), cell(0), &mut panel);
            let _ = bar.draw(&data, bar.config(), cell(1), &mut panel);
        }
        panel.finish().unwrap();
    });
}
