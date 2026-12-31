//! `GridVisibility` decides which grid lines are drawn.

#![cfg(feature = "line")]

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    grid::{
        traits::TickAlignedGrid, CustomGrid, Grid, GridBuilder, GridContainer, GridOrientation,
        GridSpacing, GridStyle, GridSystem, GridVisibility, LinearGrid, TickBasedGrid,
        TickBasedGridBuilder,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIZE: i32 = 100;

/// In-memory display; pixels outside it are dropped.
struct Fb(Vec<Rgb565>);

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(SIZE as u32, SIZE as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if (0..SIZE).contains(&p.x) && (0..SIZE).contains(&p.y) {
                self.0[(p.y * SIZE + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

fn area() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(SIZE as u32, SIZE as u32))
}

/// Whether there are horizontal and vertical lines in the picture.
fn directions(draw: impl FnOnce(&mut Fb)) -> (bool, bool) {
    let mut fb = Fb(vec![Rgb565::BLACK; (SIZE * SIZE) as usize]);
    draw(&mut fb);
    let lit = |x: i32, y: i32| fb.0[(y * SIZE + x) as usize] != Rgb565::BLACK;
    let horizontal = (0..SIZE).any(|y| (0..SIZE).all(|x| lit(x, y)));
    let vertical = (0..SIZE).any(|x| (0..SIZE).all(|y| lit(x, y)));
    // No single pixels either
    let any = fb.0.iter().any(|&c| c != Rgb565::BLACK);
    assert_eq!(any, horizontal || vertical);
    (horizontal, vertical)
}

/// Visibility settings, and which lines they show.
fn cases() -> Vec<(GridVisibility, (bool, bool))> {
    let mut cases = vec![
        (GridVisibility::all(), (true, true)),
        (GridVisibility::none(), (false, false)),
        (GridVisibility::horizontal_only(), (true, false)),
        (GridVisibility::vertical_only(), (false, true)),
    ];
    for (h, v) in [(false, false), (false, true), (true, false), (true, true)] {
        cases.push((GridVisibility::new(h, v, true, false), (h, v)));
        cases.push((GridVisibility::new(h, v, false, false), (false, false)));
    }
    cases
}

fn grids(o: GridOrientation) -> [GridContainer<Rgb565>; 4] {
    [
        GridContainer::Linear(LinearGrid::new(o, GridSpacing::Pixels(30))),
        GridContainer::TickBasedF32(TickBasedGrid::new(o)),
        GridContainer::TickBasedI32(TickBasedGrid::new(o)),
        GridContainer::Custom(CustomGrid::new(o).with_lines(&[20, 60])),
    ]
}

fn axes() -> (LinearAxis<f32, Rgb565>, LinearAxis<f32, Rgb565>) {
    (
        LinearAxis::new(
            0.0,
            100.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        ),
        LinearAxis::new(0.0, 100.0, AxisOrientation::Vertical, AxisPosition::Left),
    )
}

#[test]
fn visibility_of_the_builder_is_obeyed() {
    let builders: [fn() -> GridBuilder<Rgb565>; 3] = [
        || {
            GridBuilder::new()
                .horizontal_linear(GridSpacing::Pixels(30))
                .vertical_linear(GridSpacing::Pixels(30))
        },
        || {
            GridBuilder::new()
                .horizontal_tick_based_f32()
                .vertical_tick_based_f32()
        },
        || {
            GridBuilder::new()
                .horizontal_custom(&[20])
                .vertical_custom(&[20])
        },
    ];
    for builder in builders {
        for (visibility, expected) in cases() {
            let grid = builder().visibility(visibility).build();
            let found = directions(|fb| grid.draw(area(), fb).unwrap());
            assert_eq!(found, expected, "{visibility:?}");
        }
    }
}

#[test]
fn a_single_grid_obeys_the_flag_of_its_direction() {
    for (visibility, (horizontal, vertical)) in cases() {
        let style = GridStyle::new().with_visibility(visibility);
        for mut grid in grids(GridOrientation::Horizontal) {
            grid.set_style(style.clone());
            let found = directions(|fb| grid.draw(area(), fb).unwrap());
            assert_eq!(found, (horizontal, false), "{visibility:?}");
        }
        for mut grid in grids(GridOrientation::Vertical) {
            grid.set_style(style.clone());
            let found = directions(|fb| grid.draw(area(), fb).unwrap());
            assert_eq!(found, (false, vertical), "{visibility:?}");
        }
    }
}

#[test]
fn draw_with_axis_obeys_the_flag_of_its_direction() {
    let (x, y) = axes();
    for (visibility, (horizontal, vertical)) in cases() {
        let style = GridStyle::new().with_visibility(visibility);
        let grid = TickBasedGrid::<f32, Rgb565>::horizontal().with_style(style.clone());
        let found = directions(|fb| grid.draw_with_axis(area(), &y, fb).unwrap());
        assert_eq!(found, (horizontal, false), "{visibility:?}");
        let grid = TickBasedGrid::<f32, Rgb565>::vertical().with_style(style);
        let found = directions(|fb| grid.draw_with_axis(area(), &x, fb).unwrap());
        assert_eq!(found, (false, vertical), "{visibility:?}");
    }
}

#[test]
fn draw_with_axes_obeys_the_visibility() {
    let (x, y) = axes();
    for (visibility, expected) in cases() {
        let grid = GridBuilder::<Rgb565>::new().visibility(visibility).build();
        let found = directions(|fb| {
            grid.draw_with_axes(area(), Some(&x), Some(&y), fb).unwrap();
        });
        assert_eq!(found, expected, "{visibility:?}");
    }
    // Major lines can be off in the style, too.
    let mut grid = GridSystem::<Rgb565>::new();
    grid.set_style(GridStyle::new().with_major_enabled(false));
    let found = directions(|fb| {
        grid.draw_with_axes(area(), Some(&x), Some(&y), fb).unwrap();
    });
    assert_eq!(found, (false, false));
}

#[test]
fn a_tick_based_grid_built_invisible_draws_nothing() {
    let (x, _) = axes();
    for visible in [false, true] {
        let grid = TickBasedGridBuilder::<f32, Rgb565>::vertical()
            .visible(visible)
            .build();
        assert_eq!(grid.is_visible(), visible);
        let found = directions(|fb| grid.draw(area(), fb).unwrap());
        assert_eq!(found, (false, visible));
        let found = directions(|fb| grid.draw_with_axis(area(), &x, fb).unwrap());
        assert_eq!(found, (false, visible));

        let mut system = GridSystem::new();
        system.set_vertical_grid(GridContainer::TickBasedF32(grid));
        let found = directions(|fb| system.draw(area(), fb).unwrap());
        assert_eq!(found, (false, visible));
    }
}
