//! Axes with a grid: alone, and around a line chart.

use super::{color, margins, walk, Target};
use crate::rng::Rng;
use embedded_charts::{
    axes::{
        Axis, AxisOrientation, AxisPosition, AxisStyle, LinearAxis, LinearAxisBuilder, TickStyle,
    },
    grid::{GridContainer, GridSpacing, GridStyle, GridSystem, LinearGrid},
    prelude::*,
    style::LinePattern,
};

pub fn axes_grid<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let x_side = rng.pick(&[AxisPosition::Bottom, AxisPosition::Top]);
    let y_side = rng.pick(&[AxisPosition::Left, AxisPosition::Right]);
    let x = axis(rng, AxisOrientation::Horizontal, x_side)?;
    let y = axis(rng, AxisOrientation::Vertical, y_side)?;
    match rng.uint(0, 3) {
        0 => {
            let grid = GridSystem::builder().style(grid_style(rng)).build();
            grid.draw_with_axes(at, Some(&x), Some(&y), target)?;
        }
        1 => grid(rng).draw(at, target)?,
        2 => {
            x.draw_grid_lines(at, at, target)?;
            y.draw_grid_lines(at, at, target)?;
        }
        _ => {
            let (n, scale) = (rng.uint(2, 20), rng.scale());
            let data = walk(rng, n, scale)?;
            let chart = LineChart::builder()
                .line_color(color(rng))
                .margins(margins(rng))
                .with_grid(grid(rng))
                .with_x_axis(x)
                .with_y_axis(y)
                .build()?;
            return chart.draw(&data, chart.config(), at, target);
        }
    }
    x.draw(at, target)?;
    y.draw(at, target)
}

fn axis(
    rng: &mut Rng,
    orientation: AxisOrientation,
    side: AxisPosition,
) -> ChartResult<LinearAxis<f32, Rgb565>> {
    let low = rng.int(-1_000, 1_000);
    let high = low + rng.int(10, 3_000);
    let div = rng.pick(&[1, 7, 10, 100]) as f32;
    let style = match rng.uint(0, 3) {
        0 => AxisStyle::new(),
        1 => AxisStyle::minimal(),
        2 => AxisStyle::professional(),
        _ => AxisStyle::new()
            .with_axis_line(line_style(rng))
            .with_major_ticks(TickStyle::new(color(rng), rng.uint(0, 9)))
            .with_minor_ticks(TickStyle::new(color(rng), rng.uint(0, 5)))
            .with_grid_lines(line_style(rng)),
    };
    let mut b = LinearAxisBuilder::new(orientation, side)
        .range(low as f32 / div, high as f32 / div)
        .style(style)
        .tick_count(rng.uint(2, 12) as usize)
        .show_labels(!rng.one_in(4))
        .show_grid(!rng.one_in(4));
    if rng.one_in(2) {
        b = b.with_minor_ticks(rng.uint(1, 5) as usize);
    }
    b.build()
}

/// Lines in both directions at fixed distances.
fn grid(rng: &mut Rng) -> GridSystem<Rgb565> {
    let mut spacing = || {
        if rng.one_in(4) {
            GridSpacing::Auto
        } else {
            GridSpacing::Pixels(rng.uint(3, 40))
        }
    };
    let (horizontal, vertical) = (spacing(), spacing());
    let mut grid = GridSystem::new();
    grid.set_horizontal_grid(GridContainer::Linear(
        LinearGrid::horizontal(horizontal).with_style(grid_style(rng)),
    ));
    grid.set_vertical_grid(GridContainer::Linear(
        LinearGrid::vertical(vertical).with_style(grid_style(rng)),
    ));
    grid
}

fn grid_style(rng: &mut Rng) -> GridStyle<Rgb565> {
    let mut style = rng.pick(&[
        GridStyle::new as fn() -> GridStyle<Rgb565>,
        GridStyle::professional,
        GridStyle::minimal,
        GridStyle::dashed,
    ])();
    if rng.one_in(2) {
        style.major.line.line_style = line_style(rng);
    }
    style
}

fn line_style(rng: &mut Rng) -> LineStyle<Rgb565> {
    let mut style = LineStyle::solid(color(rng)).width(rng.uint(1, 3));
    style.pattern = rng.pick(&[
        LinePattern::Solid,
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::DashDot,
    ]);
    style
}
