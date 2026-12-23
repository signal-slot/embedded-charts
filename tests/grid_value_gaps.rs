//! Values returned and lines drawn by `embedded_charts::grid` (found by a
//! mutation survey).
//!
//! Grid lines currently reach one pixel past the area they are drawn in. These
//! tests tolerate that pixel and do not require it.

use embedded_charts::axes::{Axis, AxisOrientation, AxisPosition, LinearAxis, LinearTickGenerator};
use embedded_charts::error::ChartResult;
use embedded_charts::grid::builder::presets;
use embedded_charts::grid::{
    CustomGrid, CustomGridBuilder, DefaultGridRenderer, Grid, GridBuilder, GridContainer,
    GridOrientation, GridRenderer, GridSpacing, GridStyle, GridSystem, GridVisibility, LinearGrid,
    MajorGridStyle, MinorGridStyle, TickAlignedGrid, TickBasedGrid,
};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 512;
const H: usize = 512;

/// Frame buffer for x and y in 0..512; other pixels are clipped.
struct Fb([u8; W * H / 8]);

impl Fb {
    fn new() -> Self {
        Fb([0; W * H / 8])
    }
    fn get(&self, x: i32, y: i32) -> bool {
        let i = y as usize * W + x as usize;
        self.0[i / 8] & (1 << (i % 8)) != 0
    }
    fn count(&self) -> u32 {
        self.0.iter().map(|b| b.count_ones()).sum()
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                let i = p.y as usize * W + p.x as usize;
                self.0[i / 8] |= 1 << (i % 8);
            }
        }
        Ok(())
    }
}

fn area(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

fn drawn<G: Grid<Rgb565>>(grid: &G, viewport: Rectangle) -> Fb {
    let mut fb = Fb::new();
    grid.draw(viewport, &mut fb).unwrap();
    fb
}

type Tick = TickBasedGrid<f32, Rgb565>;
type Custom = CustomGrid<Rgb565>;
type XyAxis = LinearAxis<f32, Rgb565>;

fn x_axis() -> XyAxis {
    LinearAxis::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn y_axis() -> XyAxis {
    LinearAxis::new(0.0, 10.0, AxisOrientation::Vertical, AxisPosition::Left)
}

// ---- LinearGrid: automatic spacing ----

#[test]
fn auto_spacing_follows_the_viewport_size() {
    let h = LinearGrid::<Rgb565>::horizontal(GridSpacing::Auto);
    let v = LinearGrid::<Rgb565>::vertical(GridSpacing::Auto);
    let gap = |p: &[i32]| p[1] - p[0];
    let small = h.calculate_positions(area(0, 0, 200, 200));
    let large = h.calculate_positions(area(0, 0, 200, 400));
    assert!(gap(&large) > gap(&small), "{small:?} {large:?}");
    let small = v.calculate_positions(area(0, 0, 200, 200));
    let large = v.calculate_positions(area(0, 0, 400, 200));
    assert!(gap(&large) > gap(&small), "{small:?} {large:?}");
}

// ---- TickBasedGrid without an axis ----

#[test]
fn tick_grid_without_axis_draws_separate_lines() {
    for (grid, viewport) in [
        (Tick::horizontal(), area(10, 20, 100, 400)),
        (Tick::horizontal(), area(10, 20, 100, 401)),
        (Tick::vertical(), area(10, 20, 400, 100)),
        (Tick::vertical(), area(10, 20, 401, 100)),
    ] {
        let p = grid.calculate_positions(viewport);
        assert!(p.len() > 1);
        assert!(p.windows(2).all(|w| w[1] - w[0] > 1), "{p:?}");
    }
}

// ---- extent of the drawn lines ----

/// Every reported line spans the viewport and ends at most one pixel past it.
fn assert_spans<G: Grid<Rgb565>>(grid: &G, viewport: Rectangle, positions: &[i32], fb: &Fb) {
    assert!(!positions.is_empty());
    let (x0, y0) = (viewport.top_left.x, viewport.top_left.y);
    let (w, h) = (viewport.size.width as i32, viewport.size.height as i32);
    for &p in positions {
        match grid.orientation() {
            GridOrientation::Horizontal => {
                for x in [x0, x0 + w / 2, x0 + w - 1] {
                    assert!(fb.get(x, p), "gap at ({x}, {p})");
                }
                assert!(!fb.get(x0 - 1, p), "line {p} starts early");
                assert!(!fb.get(x0 + w + 1, p), "line {p} runs past");
            }
            GridOrientation::Vertical => {
                for y in [y0, y0 + h / 2, y0 + h - 1] {
                    assert!(fb.get(p, y), "gap at ({p}, {y})");
                }
                assert!(!fb.get(p, y0 - 1), "line {p} starts early");
                assert!(!fb.get(p, y0 + h + 1), "line {p} runs past");
            }
        }
    }
}

#[test]
fn tick_and_custom_grid_lines_span_an_offset_viewport() {
    let viewport = area(30, 40, 100, 120);
    for grid in [Tick::horizontal(), Tick::vertical()] {
        let positions = grid.calculate_positions(viewport);
        assert_spans(&grid, viewport, &positions, &drawn(&grid, viewport));
    }
    for grid in [
        Custom::horizontal().with_lines(&[60, 90]),
        Custom::vertical().with_lines(&[60, 90]),
    ] {
        assert_spans(&grid, viewport, &[60, 90], &drawn(&grid, viewport));
    }
}

#[test]
fn tick_grid_axis_lines_span_an_offset_viewport() {
    let viewport = area(30, 40, 100, 120);
    for (grid, axis) in [(Tick::vertical(), x_axis()), (Tick::horizontal(), y_axis())] {
        let mut fb = Fb::new();
        grid.draw_with_axis(viewport, &axis, &mut fb).unwrap();
        let positions = grid.calculate_tick_positions(viewport, &axis);
        assert_spans(&grid, viewport, &positions, &fb);
    }
}

// ---- visibility and enabled switches of single grids ----

fn assert_switches<G: Grid<Rgb565> + Clone>(grid: G) {
    let viewport = area(10, 10, 200, 200);
    assert!(grid.is_visible());
    assert!(drawn(&grid, viewport).count() > 0);

    let mut hidden = grid.clone();
    hidden.set_visible(false);
    assert!(!hidden.is_visible());
    assert_eq!(drawn(&hidden, viewport).count(), 0);

    let mut disabled = grid.clone();
    let mut style = grid.style().clone();
    style.major.enabled = false;
    disabled.set_style(style);
    assert!(!disabled.style().major.enabled);
    assert_eq!(drawn(&disabled, viewport).count(), 0);
}

#[test]
fn tick_grid_switches() {
    assert_switches(Tick::horizontal());
}

#[test]
fn custom_grid_switches() {
    assert_switches(Custom::horizontal().with_lines(&[50, 100]));
}

#[test]
fn tick_grid_with_axis_switches() {
    let viewport = area(10, 10, 200, 200);
    let axis = x_axis();
    let draw = |grid: &Tick| {
        let mut fb = Fb::new();
        grid.draw_with_axis(viewport, &axis, &mut fb).unwrap();
        fb.count()
    };
    assert!(draw(&Tick::vertical()) > 0);

    let mut hidden = Tick::vertical();
    hidden.set_visible(false);
    assert!(!hidden.is_visible());
    assert_eq!(draw(&hidden), 0);

    let mut style = Tick::vertical().style().clone();
    style.major.enabled = false;
    let disabled = Tick::vertical().with_style(style);
    assert!(!disabled.style().major.enabled);
    assert_eq!(draw(&disabled), 0);
}

// ---- major ticks only ----

#[test]
fn major_ticks_only_through_the_trait() {
    let viewport = area(10, 10, 200, 200);
    let axis = x_axis().with_tick_generator(LinearTickGenerator::new(5).with_minor_ticks(4));
    let mut grid = Tick::vertical();
    // Name the trait: the grid also has inherent methods with these names.
    let is_major_only = |g: &Tick| TickAlignedGrid::<f32, Rgb565>::is_major_ticks_only(g);
    assert!(!is_major_only(&grid));
    let all = grid.calculate_tick_positions(viewport, &axis);

    TickAlignedGrid::<f32, Rgb565>::set_major_ticks_only(&mut grid, true);
    assert!(is_major_only(&grid));
    let major = grid.calculate_tick_positions(viewport, &axis);
    assert!(!major.is_empty());
    assert!(major.len() < all.len(), "{major:?} {all:?}");
    assert!(major.iter().all(|p| all.contains(p)));

    // The reported positions are the drawn ones.
    let mut fb = Fb::new();
    grid.draw_with_axis(viewport, &axis, &mut fb).unwrap();
    for x in 0..W as i32 {
        assert_eq!(fb.get(x, 100), major.contains(&x), "column {x}");
    }
}

#[test]
fn custom_spacing_of_two_lines_is_their_distance() {
    assert_eq!(Custom::horizontal().with_lines(&[10, 40]).spacing(), 30.0);
}

// ---- patterned lines ----

#[test]
fn one_pixel_long_patterned_line_is_drawn() {
    for pattern in [
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::DashDot,
    ] {
        let style = LineStyle::solid(Rgb565::WHITE).pattern(pattern);
        let mut fb = Fb::new();
        DefaultGridRenderer
            .draw_grid_line(Point::new(50, 50), Point::new(51, 50), &style, &mut fb)
            .unwrap();
        assert!(fb.count() > 0, "{pattern:?}");
    }
}

/// Counts every pixel, also outside any display.
struct Count(u32);

impl OriginDimensions for Count {
    fn size(&self) -> Size {
        Size::new(8192, 8192)
    }
}

impl DrawTarget for Count {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0 += pixels.into_iter().count() as u32;
        Ok(())
    }
}

#[test]
fn dot_spacing_does_not_depend_on_length_or_direction() {
    let style = LineStyle::solid(Rgb565::WHITE).pattern(LinePattern::Dotted);
    let pixels = |dx: i32, dy: i32| {
        let mut target = Count(0);
        let start = Point::new(4000, 4000);
        DefaultGridRenderer
            .draw_grid_line(start, start + Point::new(dx, dy), &style, &mut target)
            .unwrap();
        target.0
    };
    // A 2 px line has one dot, and all dots have the same size.
    let one_dot = pixels(2, 0);
    assert!(one_dot > 0);
    // Gaps between dots: the number of dots without the one at the start.
    let gaps = |dx, dy| pixels(dx, dy) / one_dot - 1;
    for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let short = gaps(30 * x, 30 * y);
        let long = gaps(3000 * x, 3000 * y);
        assert!(short > 1);
        let expected = short * 100;
        assert!(
            long.abs_diff(expected) <= expected / 10,
            "direction ({x}, {y}): {long} gaps, expected about {expected}"
        );
    }
}

// ---- style presets and visibility queries ----

#[test]
fn professional_style_shows_major_and_minor() {
    let style = GridStyle::<Rgb565>::professional();
    assert_eq!(style.visibility, GridVisibility::all());
}

#[test]
fn visibility_queries_need_a_direction_and_a_level() {
    for bits in 0..16u8 {
        let (h, v, major, minor) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0, bits & 8 != 0);
        let vis = GridVisibility::new(h, v, major, minor);
        assert_eq!(vis.any_visible(), (h || v) && (major || minor), "{vis:?}");
        assert_eq!(vis.major_visible(), (h || v) && major, "{vis:?}");
        assert_eq!(vis.minor_visible(), (h || v) && minor, "{vis:?}");
    }
}

// ---- GridBuilder ----

use GridOrientation::{Horizontal as Hz, Vertical as Vt};

fn is_linear(g: Option<&GridContainer<Rgb565>>, o: GridOrientation) -> bool {
    matches!(g, Some(c @ GridContainer::Linear(_)) if c.orientation() == o)
}
fn is_tick_f32(g: Option<&GridContainer<Rgb565>>, o: GridOrientation) -> bool {
    matches!(g, Some(c @ GridContainer::TickBasedF32(_)) if c.orientation() == o)
}
fn is_tick_i32(g: Option<&GridContainer<Rgb565>>, o: GridOrientation) -> bool {
    matches!(g, Some(c @ GridContainer::TickBasedI32(_)) if c.orientation() == o)
}
fn is_custom(g: Option<&GridContainer<Rgb565>>, o: GridOrientation, lines: &[i32]) -> bool {
    matches!(g, Some(c @ GridContainer::Custom(grid))
        if c.orientation() == o && grid.calculate_positions(Rectangle::zero()) == lines)
}

/// Check one setter of a horizontal grid and one of a vertical grid. Each is
/// applied to a builder holding a disabled system and a grid in the other
/// direction, both of which must survive.
fn assert_adds(
    set_horizontal: impl Fn(GridBuilder<Rgb565>) -> GridBuilder<Rgb565>,
    set_vertical: impl Fn(GridBuilder<Rgb565>) -> GridBuilder<Rgb565>,
    is_kind: impl Fn(Option<&GridContainer<Rgb565>>, GridOrientation) -> bool,
) {
    let started = GridBuilder::new()
        .enabled(false)
        .vertical_linear(GridSpacing::Auto);
    let g = set_horizontal(started).build();
    assert!(is_kind(g.horizontal_grid(), Hz));
    assert!(!g.is_enabled() && is_linear(g.vertical_grid(), Vt));

    let started = GridBuilder::new()
        .enabled(false)
        .horizontal_linear(GridSpacing::Auto);
    let g = set_vertical(started).build();
    assert!(is_kind(g.vertical_grid(), Vt));
    assert!(!g.is_enabled() && is_linear(g.horizontal_grid(), Hz));
}

#[test]
fn builder_grid_setters_add_the_grid_and_keep_the_rest() {
    assert_adds(
        |b| b.horizontal_tick_based_f32(),
        |b| b.vertical_tick_based_f32(),
        is_tick_f32,
    );
    assert_adds(
        |b| b.horizontal_tick_based_i32(),
        |b| b.vertical_tick_based_i32(),
        is_tick_i32,
    );
    assert_adds(
        |b| b.horizontal_custom(&[5, 9]),
        |b| b.vertical_custom(&[5, 9]),
        |g, o| is_custom(g, o, &[5, 9]),
    );
}

/// Only `style()` of the built system is checked: most of these settings do not
/// reach the drawn picture.
#[test]
fn builder_settings_reach_the_grid_system() {
    let first = || {
        GridBuilder::<Rgb565>::new()
            .horizontal_linear(GridSpacing::Auto)
            .vertical_linear(GridSpacing::Auto)
    };
    let kept = |g: &GridSystem<Rgb565>| {
        is_linear(g.horizontal_grid(), Hz) && is_linear(g.vertical_grid(), Vt)
    };

    let g = first().enabled(false).build();
    assert!(!g.is_enabled() && kept(&g));

    let g = first().visibility(GridVisibility::none()).build();
    assert_eq!(g.style().visibility, GridVisibility::none());
    assert!(kept(&g));

    let g = first().opacity(0.25).build();
    assert_eq!(g.style().opacity, 0.25);
    assert!(kept(&g));

    let major = MajorGridStyle::new(LineStyle::solid(Rgb565::RED)).with_width(3);
    let g = first().major_grid(major).build();
    assert_eq!(g.style().major.line.line_style.width, 3);
    assert_eq!(g.style().major.line.line_style.color, Rgb565::RED);
    assert!(kept(&g));

    let minor = MinorGridStyle::new(LineStyle::solid(Rgb565::RED)).with_subdivisions(7);
    let g = first().minor_grid(minor).build();
    assert_eq!(g.style().minor.subdivisions, 7);
    assert_eq!(g.style().minor.line.line_style.color, Rgb565::RED);
    assert!(kept(&g));
}

#[test]
fn evenly_spaced_lines_run_from_start_to_end() {
    let lines = |start, end, count| {
        CustomGridBuilder::<Rgb565>::horizontal()
            .evenly_spaced(start, end, count)
            .build()
            .calculate_positions(Rectangle::zero())
    };
    assert_eq!(&lines(10, 100, 4)[..], &[10, 40, 70, 100]);
    assert_eq!(&lines(10, 100, 2)[..], &[10, 100]);
    assert!(lines(10, 100, 1).len() <= 1); // must not panic
    assert!(lines(10, 100, 0).is_empty());
}

#[test]
fn presets_contain_the_grids_they_name() {
    let g = presets::professional_grid();
    assert!(is_linear(g.horizontal_grid(), Hz) && is_linear(g.vertical_grid(), Vt));
    assert_eq!(g.style().visibility, GridVisibility::all());

    let g = presets::minimal_grid();
    assert!(is_linear(g.horizontal_grid(), Hz) && is_linear(g.vertical_grid(), Vt));
    assert!(!g.style().visibility.minor);

    let g = presets::dashed_grid();
    assert!(is_linear(g.horizontal_grid(), Hz) && is_linear(g.vertical_grid(), Vt));
    assert_eq!(g.style().major.line.line_style.pattern, LinePattern::Dashed);

    let g = presets::tick_aligned_grid_f32();
    assert!(is_tick_f32(g.horizontal_grid(), Hz) && is_tick_f32(g.vertical_grid(), Vt));
    let g = presets::tick_aligned_grid_i32();
    assert!(is_tick_i32(g.horizontal_grid(), Hz) && is_tick_i32(g.vertical_grid(), Vt));

    let g = presets::horizontal_only_grid();
    assert!(is_linear(g.horizontal_grid(), Hz) && g.vertical_grid().is_none());
    let g = presets::vertical_only_grid();
    assert!(is_linear(g.vertical_grid(), Vt) && g.horizontal_grid().is_none());
}

// ---- GridContainer and GridSystem ----

#[test]
fn container_reports_a_hidden_grid() {
    let grid = LinearGrid::<Rgb565>::horizontal(GridSpacing::Auto);
    assert!(GridContainer::Linear(grid.clone()).is_visible());
    assert!(!GridContainer::Linear(grid.with_visibility(false)).is_visible());
}

/// Draw the system's lines for one or both axes.
fn system_drawn<A: Axis<f32, Rgb565>>(viewport: Rectangle, x: Option<&A>, y: Option<&A>) -> Fb {
    let mut fb = Fb::new();
    GridSystem::<Rgb565>::new()
        .draw_with_axes(viewport, x, y, &mut fb)
        .unwrap();
    fb
}

#[test]
fn system_draws_every_tick_line_at_the_origin() {
    let viewport = area(0, 0, 200, 200);
    let fb = system_drawn(viewport, Some(&x_axis()), None);
    let xs = Tick::vertical().calculate_tick_positions(viewport, &x_axis());
    assert!(xs.len() > 1);
    for &x in &xs {
        assert!(fb.get(x, 100), "no line at x {x}");
    }

    let fb = system_drawn(viewport, None, Some(&y_axis()));
    let ys = Tick::horizontal().calculate_tick_positions(viewport, &y_axis());
    assert!(ys.len() > 1);
    for &y in &ys {
        assert!(fb.get(100, y), "no line at y {y}");
    }
}

/// A linear axis whose positions are moved, so ticks can fall outside the area.
struct Shifted(XyAxis, i32);

impl Axis<f32, Rgb565> for Shifted {
    type TickGenerator = <XyAxis as Axis<f32, Rgb565>>::TickGenerator;
    type Style = <XyAxis as Axis<f32, Rgb565>>::Style;
    fn min(&self) -> f32 {
        self.0.min()
    }
    fn max(&self) -> f32 {
        self.0.max()
    }
    fn orientation(&self) -> AxisOrientation {
        self.0.orientation()
    }
    fn position(&self) -> AxisPosition {
        self.0.position()
    }
    fn transform_value(&self, value: f32, viewport: Rectangle) -> i32 {
        self.0.transform_value(value, viewport) + self.1
    }
    fn inverse_transform(&self, coordinate: i32, viewport: Rectangle) -> f32 {
        self.0.inverse_transform(coordinate - self.1, viewport)
    }
    fn tick_generator(&self) -> &Self::TickGenerator {
        self.0.tick_generator()
    }
    fn style(&self) -> &Self::Style {
        self.0.style()
    }
    fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        self.0.draw(viewport, target)
    }
    fn required_space(&self) -> u32 {
        self.0.required_space()
    }
}

#[test]
fn system_skips_ticks_outside_the_area() {
    let viewport = area(100, 100, 200, 200);
    // 300 is the known one pixel past the area.
    let inside = |p: i32| (100..=300).contains(&p);
    for shift in [150, -150] {
        let x = Shifted(x_axis(), shift);
        let fb = system_drawn(viewport, Some(&x), None);
        assert!(fb.count() > 0, "no tick is left inside");
        for p in 0..W as i32 {
            assert!(!fb.get(p, 200) || inside(p), "x line at {p}");
        }

        let y = Shifted(y_axis(), shift);
        let fb = system_drawn(viewport, None, Some(&y));
        assert!(fb.count() > 0, "no tick is left inside");
        for p in 0..H as i32 {
            assert!(!fb.get(200, p) || inside(p), "y line at {p}");
        }
    }
}
