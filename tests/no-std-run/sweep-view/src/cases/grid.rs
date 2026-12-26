//! Grids, with and without axes.

use super::axis::build_axis;
use super::{area, limits, line_style};
use crate::{Frame, Rng, Sum};
use embedded_charts::axes::{AxisOrientation, AxisPosition};
use embedded_charts::grid::{
    CustomGrid, Grid, GridContainer, GridOrientation, GridSpacing, GridStyle, GridSystem,
    GridVisibility, LinearGrid, TickAlignedGrid, TickBasedGrid,
};
use embedded_charts::render::ChartRenderer;
use embedded_graphics::{geometry::Size, pixelcolor::Rgb565};

/// Both directions of a `GridSystem`, or `ChartRenderer::draw_grid`.
pub fn grid(rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let viewport = area(rng, 8, 8);
    if rng.one_in(4) {
        // Never 0: the library's draw_grid does not return then.
        let spacing = Size::new(rng.uint(1, 40), rng.uint(1, 40));
        return ChartRenderer::draw_grid(viewport, spacing, &line_style(rng), frame).is_ok();
    }

    let mut grid = GridSystem::<Rgb565>::new();
    if let Some(lines) = lines(rng, GridOrientation::Horizontal) {
        grid.set_horizontal_grid(lines);
    }
    if let Some(lines) = lines(rng, GridOrientation::Vertical) {
        grid.set_vertical_grid(lines);
    }
    grid.set_enabled(!rng.one_in(16));

    let orientation = rng.pick(&[GridOrientation::Horizontal, GridOrientation::Vertical]);
    let linear = LinearGrid::<Rgb565>::new(orientation, spacing(rng));
    for position in &linear.calculate_positions(viewport) {
        sum.i32(*position);
    }
    grid.draw(viewport, frame).is_ok()
}

/// The grid of one direction. The style is set here and not with
/// `GridBuilder::style`, which only `GridBuilder::dashed` hands down.
fn lines(rng: &mut Rng, orientation: GridOrientation) -> Option<GridContainer<Rgb565>> {
    let mut lines = match rng.index(6) {
        0 => return None,
        1 => {
            // Up to 12 lines, some of them outside the frame.
            let positions: [i32; 12] = core::array::from_fn(|_| rng.int(-5, 135));
            GridContainer::Custom(CustomGrid::new(orientation).with_lines(&positions))
        }
        2 => GridContainer::TickBasedF32(TickBasedGrid::new(orientation)),
        _ => GridContainer::Linear(LinearGrid::new(orientation, spacing(rng))),
    };
    lines.set_style(grid_style(rng).with_visibility(visibility(rng)));
    Some(lines)
}

/// Grid lines at the ticks of two axes.
pub fn grid_with_axes(rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let viewport = area(rng, 24, 16);
    let (x_limits, y_limits) = (limits(rng), limits(rng));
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

    if rng.flag() {
        let grid = GridSystem::<Rgb565>::builder()
            .style(grid_style(rng))
            .build();
        return grid
            .draw_with_axes(viewport, Some(&x), Some(&y), frame)
            .is_ok();
    }
    let vertical = TickBasedGrid::<f32, Rgb565>::vertical()
        .with_style(grid_style(rng))
        .with_major_ticks_only(rng.flag());
    let horizontal = TickBasedGrid::<f32, Rgb565>::horizontal()
        .with_style(grid_style(rng))
        .with_major_ticks_only(rng.flag());
    for position in vertical
        .calculate_tick_positions(viewport, &x)
        .iter()
        .chain(&horizontal.calculate_tick_positions(viewport, &y))
    {
        sum.i32(*position);
    }
    vertical.draw_with_axis(viewport, &x, frame).is_ok()
        && horizontal.draw_with_axis(viewport, &y, frame).is_ok()
}

fn spacing(rng: &mut Rng) -> GridSpacing {
    match rng.index(6) {
        0 => GridSpacing::Auto,
        1 => GridSpacing::DataUnits(rng.ratio(1, 100, 10)),
        _ => GridSpacing::Pixels(rng.uint(1, 40)),
    }
}

fn visibility(rng: &mut Rng) -> GridVisibility {
    if rng.one_in(4) {
        GridVisibility::new(rng.flag(), rng.flag(), rng.flag(), rng.flag())
    } else {
        GridVisibility::all()
    }
}

fn grid_style(rng: &mut Rng) -> GridStyle<Rgb565> {
    let mut style = match rng.index(4) {
        0 => GridStyle::new(),
        1 => GridStyle::professional(),
        2 => GridStyle::minimal(),
        _ => GridStyle::dashed(),
    };
    if rng.flag() {
        style.major.line.line_style = line_style(rng);
    }
    style
        .with_major_enabled(!rng.one_in(16))
        .with_opacity(rng.ratio(0, 10, 10))
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_charts::style::LinePattern;
    use embedded_graphics::geometry::Dimensions;

    /// The pattern set in `lines` must reach the drawing.
    #[test]
    fn grid_lines_are_drawn_in_their_own_pattern() {
        let lit = [LinePattern::Solid, LinePattern::Dashed, LinePattern::Dotted].map(|pattern| {
            let mut style = GridStyle::new();
            style.major.line.line_style.pattern = pattern;
            let mut lines =
                GridContainer::Linear(LinearGrid::<Rgb565>::horizontal(GridSpacing::Pixels(9)));
            lines.set_style(style);
            let mut grid = GridSystem::new();
            grid.set_horizontal_grid(lines);
            let mut frame = Frame::new();
            let viewport = frame.bounding_box();
            assert!(grid.draw(viewport, &mut frame).is_ok());
            frame.lit()
        });
        assert!(lit[0] > lit[1] && lit[1] > lit[2] && lit[2] > 0, "{lit:?}");
    }
}
