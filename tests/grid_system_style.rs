//! The style of a grid system reaches the grids that have none of their own.

#![cfg(feature = "line")]

use embedded_charts::{
    chart::{Chart, ChartBuilder, ChartConfig, LineChart, Margins},
    data::{Point2D, StaticDataSeries},
    grid::{
        CustomGrid, CustomGridBuilder, Grid, GridBuilder, GridContainer, GridSpacing, GridStyle,
        GridSystem, LinearGrid, LinearGridBuilder, MajorGridStyle, TickBasedGrid,
        TickBasedGridBuilder,
    },
    style::LineStyle,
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

fn major(color: Rgb565) -> MajorGridStyle<Rgb565> {
    MajorGridStyle::new(LineStyle::solid(color).width(1))
}

fn style(color: Rgb565) -> GridStyle<Rgb565> {
    GridStyle::new().with_major(major(color))
}

/// The colours of the picture without its black background, each once.
fn colors(grid: &GridSystem<Rgb565>) -> Vec<Rgb565> {
    let mut fb = Fb(vec![Rgb565::BLACK; (SIZE * SIZE) as usize]);
    grid.draw(area(), &mut fb).unwrap();
    let mut found = Vec::new();
    for color in fb.0 {
        if color != Rgb565::BLACK && !found.contains(&color) {
            found.push(color);
        }
    }
    found
}

/// A builder with both grids, for every kind of grid.
fn builders() -> [GridBuilder<Rgb565>; 4] {
    [
        GridBuilder::new()
            .horizontal_linear(GridSpacing::Pixels(30))
            .vertical_linear(GridSpacing::Pixels(30)),
        GridBuilder::new()
            .horizontal_tick_based_f32()
            .vertical_tick_based_f32(),
        GridBuilder::new()
            .horizontal_tick_based_i32()
            .vertical_tick_based_i32(),
        GridBuilder::new()
            .horizontal_custom(&[20, 60])
            .vertical_custom(&[20, 60]),
    ]
}

/// Every kind of grid without a style of its own.
fn plain_grids() -> [GridContainer<Rgb565>; 7] {
    [
        GridContainer::Linear(LinearGrid::horizontal(GridSpacing::Pixels(30))),
        GridContainer::TickBasedF32(TickBasedGrid::horizontal()),
        GridContainer::TickBasedI32(TickBasedGrid::horizontal()),
        GridContainer::Custom(CustomGrid::horizontal().with_lines(&[20, 60])),
        GridContainer::Linear(LinearGridBuilder::horizontal().spacing_pixels(30).build()),
        GridContainer::TickBasedF32(TickBasedGridBuilder::horizontal().build()),
        GridContainer::Custom(CustomGridBuilder::horizontal().add_line(20).build()),
    ]
}

/// The same grids with their own red style.
fn red_grids() -> [GridContainer<Rgb565>; 8] {
    let red = || style(Rgb565::RED);
    let mut set_later = CustomGrid::horizontal().with_lines(&[20, 60]);
    set_later.set_style(red());
    [
        GridContainer::Linear(LinearGrid::horizontal(GridSpacing::Auto).with_style(red())),
        GridContainer::TickBasedF32(TickBasedGrid::horizontal().with_style(red())),
        GridContainer::TickBasedI32(TickBasedGrid::horizontal().with_style(red())),
        GridContainer::Custom(CustomGrid::horizontal().with_lines(&[9]).with_style(red())),
        GridContainer::Custom(set_later),
        GridContainer::Linear(LinearGridBuilder::horizontal().style(red()).build()),
        GridContainer::TickBasedF32(TickBasedGridBuilder::horizontal().style(red()).build()),
        GridContainer::Custom(
            CustomGridBuilder::horizontal()
                .style(red())
                .add_line(9)
                .build(),
        ),
    ]
}

#[test]
fn builder_style_reaches_the_lines() {
    for builder in builders() {
        assert_eq!(
            colors(&builder.style(style(Rgb565::GREEN)).build()),
            [Rgb565::GREEN]
        );
    }
}

#[test]
fn builder_major_grid_reaches_the_lines() {
    for builder in builders() {
        assert_eq!(
            colors(&builder.major_grid(major(Rgb565::GREEN)).build()),
            [Rgb565::GREEN]
        );
    }
}

#[test]
fn builder_presets_reach_the_lines() {
    let line = |style: GridStyle<Rgb565>| style.major.line.line_style.color;
    for builder in builders() {
        let found = colors(&builder.minimal().build());
        assert_eq!(found, [line(GridStyle::minimal())]);
    }
    for builder in builders() {
        let grid = builder.minimal().professional().build();
        assert!(colors(&grid).contains(&line(GridStyle::professional())));
        // The major colour of this preset is that of the default style, so
        // look at the settings of the grid as well.
        let used = match grid.horizontal_grid().unwrap() {
            GridContainer::Linear(grid) => grid.style(),
            GridContainer::TickBasedF32(grid) => grid.style(),
            GridContainer::TickBasedI32(grid) => grid.style(),
            GridContainer::Custom(grid) => grid.style(),
            _ => unreachable!(),
        };
        assert!(used.visibility.minor);
    }
}

#[test]
fn set_style_reaches_the_lines_of_a_built_system() {
    for builder in builders() {
        let mut grid = builder.build();
        grid.set_style(style(Rgb565::GREEN));
        assert_eq!(colors(&grid), [Rgb565::GREEN]);
        grid.set_style(style(Rgb565::BLUE));
        assert_eq!(colors(&grid), [Rgb565::BLUE]);
    }
    // A preset of the builder is not a style of the grid itself.
    let mut grid = GridBuilder::new()
        .horizontal_linear(GridSpacing::Auto)
        .dashed()
        .build();
    grid.set_style(style(Rgb565::GREEN));
    assert_eq!(colors(&grid), [Rgb565::GREEN]);
}

#[test]
fn a_grid_added_before_or_after_set_style_uses_it() {
    for (first, second) in plain_grids().into_iter().zip(plain_grids()) {
        let mut before = GridSystem::new();
        before.set_horizontal_grid(first);
        before.set_style(style(Rgb565::GREEN));
        assert_eq!(colors(&before), [Rgb565::GREEN]);

        let mut after = GridSystem::new();
        after.set_style(style(Rgb565::GREEN));
        after.set_vertical_grid(second);
        assert_eq!(colors(&after), [Rgb565::GREEN]);
    }
}

#[test]
fn a_grid_keeps_its_own_style() {
    for (first, second) in red_grids().into_iter().zip(red_grids()) {
        let mut before = GridSystem::new();
        before.set_horizontal_grid(first);
        before.set_style(style(Rgb565::GREEN));
        assert_eq!(colors(&before), [Rgb565::RED]);

        let mut after = GridSystem::new();
        after.set_style(style(Rgb565::GREEN));
        after.set_vertical_grid(second);
        assert_eq!(colors(&after), [Rgb565::RED]);
    }
    // The other grid of the system still follows the system.
    let mut grid = GridBuilder::new()
        .vertical_linear(GridSpacing::Auto)
        .style(style(Rgb565::GREEN))
        .build();
    let [red, ..] = red_grids();
    grid.set_horizontal_grid(red);
    assert_eq!(colors(&grid), [Rgb565::GREEN, Rgb565::RED]);
}

#[test]
fn a_system_without_a_style_draws_the_default_one() {
    let default = GridStyle::<Rgb565>::new().major.line.line_style.color;
    for builder in builders() {
        assert_eq!(colors(&builder.build()), [default]);
    }
}

#[test]
fn the_style_shows_in_a_chart() {
    let grid = GridBuilder::new()
        .horizontal_linear(GridSpacing::Pixels(20))
        .style(style(Rgb565::GREEN))
        .build();
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .margins(Margins::all(0))
        .with_grid(grid)
        .build()
        .unwrap();
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    data.push(Point2D::new(0.0, 0.0)).unwrap();
    data.push(Point2D::new(1.0, 1.0)).unwrap();
    let config = ChartConfig {
        margins: Margins::all(0),
        ..Default::default()
    };
    let mut fb = Fb(vec![Rgb565::BLACK; (SIZE * SIZE) as usize]);
    chart.draw(&data, &config, area(), &mut fb).unwrap();
    assert!(fb.0.iter().filter(|&&c| c == Rgb565::GREEN).count() > 300);
}
