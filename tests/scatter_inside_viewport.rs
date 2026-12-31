//! `ScatterChart` draws only inside the viewport passed to `draw`: markers,
//! their borders, connection lines, axes with ticks and labels, and grid lines
//! used to reach past it.
//!
//! No pinned positions, so the checks hold for every maths backend.

#![cfg(all(
    feature = "scatter",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartConfig, Margins},
        BorderStyle, CollisionSettings, CollisionStrategy, ConnectionStyle, LinePattern,
        PointShape, ScatterChart, ScatterChartBuilder,
    },
    data::{point::Point2D, series::StaticDataSeries},
    grid::{GridContainer, GridSpacing, GridSystem, LinearGrid},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::HashMap;

const W: u32 = 80;
const H: u32 = 60;
/// Where the viewport is put on the canvas: at the origin, moved, and partly
/// at negative coordinates.
const CORNERS: [Point; 3] = [Point::new(0, 0), Point::new(37, 23), Point::new(-30, -20)];

/// A display, usually larger than the viewport, that keeps what it shows.
struct Canvas {
    area: Rectangle,
    pixels: HashMap<(i32, i32), Rgb565>,
}

impl Canvas {
    fn new(area: Rectangle) -> Self {
        let pixels = HashMap::new();
        Self { area, pixels }
    }

    fn large() -> Self {
        Self::new(Rectangle::new(Point::new(-300, -300), Size::new(800, 800)))
    }

    /// Pixels outside (`false`) or inside (`true`) of `area`.
    fn part(&self, area: Rectangle, inside: bool) -> HashMap<(i32, i32), Rgb565> {
        let pixels = self.pixels.iter().map(|(p, c)| (*p, *c));
        pixels
            .filter(|((x, y), _)| area.contains(Point::new(*x, *y)) == inside)
            .collect()
    }
}

impl Dimensions for Canvas {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if self.area.contains(p) {
                self.pixels.insert((p.x, p.y), c);
            }
        }
        Ok(())
    }

    /// Only the part on the display, in `i64`: areas may be huge here.
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let range = |a: i32, n: u32, b: i32, m: u32| {
            let end = (a as i64 + n as i64).min(b as i64 + m as i64);
            a.max(b) as i64..end
        };
        let (a, b) = (area, self.area);
        for y in range(a.top_left.y, a.size.height, b.top_left.y, b.size.height) {
            for x in range(a.top_left.x, a.size.width, b.top_left.x, b.size.width) {
                self.pixels.insert((x as i32, y as i32), color);
            }
        }
        Ok(())
    }
}

/// `draw` writes nothing outside its viewport, and inside it the picture that
/// a display of just that size shows.
fn assert_inside(case: &str, draw: impl Fn(Rectangle, &mut Canvas)) {
    for corner in CORNERS {
        let viewport = Rectangle::new(corner, Size::new(W, H));
        let (mut large, mut exact) = (Canvas::large(), Canvas::new(viewport));
        draw(viewport, &mut large);
        draw(viewport, &mut exact);
        let outside = large.part(viewport, false).len();
        assert_eq!(outside, 0, "{case} at {corner:?}: pixels outside");
        let shown = large.part(viewport, true);
        assert!(!shown.is_empty(), "{case} at {corner:?}: nothing drawn");
        assert!(shown == exact.part(viewport, true), "{case} at {corner:?}");
    }
}

/// Viewports at the `i32` limits, where `clipped()` alone would overflow.
fn extreme_viewports() -> impl Iterator<Item = Rectangle> {
    let corners = [i32::MIN, -(1 << 30), -5, 1 << 21, i32::MAX - 10, i32::MAX];
    let sizes = [0, 60, 1 << 21, i32::MAX as u32, u32::MAX];
    corners.into_iter().flat_map(move |c| {
        let area = move |s| Rectangle::new(Point::new_equal(c), Size::new_equal(s));
        sizes.into_iter().map(area)
    })
}

/// Points in the corners, on the edges and next to each other.
const POINTS: [(f32, f32); 7] = [
    (0.0, 0.0),
    (12.0, 80.0),
    (40.0, 100.0),
    (50.0, 50.0),
    (52.0, 52.0),
    (75.0, 0.0),
    (100.0, 100.0),
];

fn draw(
    builder: ScatterChartBuilder<Rgb565>,
    points: &[(f32, f32)],
    margin: u32,
    viewport: Rectangle,
    canvas: &mut Canvas,
) {
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(x, y) in points {
        series.push(Point2D::new(x, y)).unwrap();
    }
    let config = ChartConfig {
        margins: Margins::all(margin),
        ..ChartConfig::default()
    };
    let chart = builder.build().unwrap();
    chart.draw(&series, &config, viewport, canvas).unwrap();
}

fn assert_chart_inside(case: &str, margin: u32, builder: impl Fn() -> ScatterChartBuilder<Rgb565>) {
    let case = format!("{case}, margin {margin}");
    assert_inside(&case, |viewport, canvas| {
        draw(builder(), &POINTS, margin, viewport, canvas)
    });
}

fn base() -> ScatterChartBuilder<Rgb565> {
    ScatterChart::builder().point_color(Rgb565::RED)
}

fn border(width: u32) -> BorderStyle<Rgb565> {
    let color = Rgb565::YELLOW;
    BorderStyle { color, width }
}

fn connection(width: u32, pattern: LinePattern) -> ConnectionStyle<Rgb565> {
    let color = Rgb565::GREEN;
    ConnectionStyle {
        color,
        width,
        pattern,
    }
}

#[test]
fn markers_and_borders_stay_inside_the_viewport() {
    for shape in [
        PointShape::Circle,
        PointShape::Square,
        PointShape::Diamond,
        PointShape::Triangle,
        PointShape::Cross,
        PointShape::X,
        PointShape::Star,
    ] {
        for (size, margin) in [(6, 0), (30, 10)] {
            let marker = || base().point_shape(shape).point_size(size);
            assert_chart_inside(&format!("{shape:?} {size}"), margin, marker);
            let bordered = || marker().point_border(border(4));
            assert_chart_inside(&format!("{shape:?} {size} border"), margin, bordered);
        }
    }
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_markers_stay_inside_the_viewport() {
    for (size, margin) in [(6, 0), (30, 10)] {
        let marker = || base().point_size(size).anti_alias(Rgb565::BLACK);
        assert_chart_inside(&format!("anti-aliased {size}"), margin, marker);
    }
}

#[test]
fn connections_stay_inside_the_viewport() {
    for pattern in [LinePattern::Solid, LinePattern::Dashed, LinePattern::Dotted] {
        for (width, margin) in [(4, 0), (10, 0), (30, 10)] {
            let connected = || {
                let line = connection(width, pattern);
                base().point_size(1).with_connections(line)
            };
            assert_chart_inside(&format!("{pattern:?} {width}"), margin, connected);
        }
    }
}

#[test]
fn moved_points_stay_inside_the_viewport() {
    for min_distance in [5, 40, 150] {
        let moved = || {
            base()
                .with_connections(connection(2, LinePattern::Solid))
                .with_collision_detection(CollisionSettings {
                    enabled: true,
                    min_distance,
                    strategy: CollisionStrategy::Offset,
                })
        };
        assert_chart_inside(&format!("offset {min_distance}"), 0, moved);
    }
}

#[test]
fn axes_and_grid_stay_inside_the_viewport() {
    use AxisOrientation::{Horizontal, Vertical};
    use AxisPosition::{Bottom, Left, Right, Top};
    for margin in [0, 10] {
        for (x, y) in [(Bottom, Left), (Top, Right)] {
            let axes = || {
                base()
                    .point_size(1)
                    .with_x_axis(LinearAxis::new(0.0, 100.0, Horizontal, x))
                    .with_y_axis(LinearAxis::new(0.0, 100.0, Vertical, y))
            };
            assert_chart_inside(&format!("axes {x:?} {y:?}"), margin, axes);
        }
    }
    let with_grid = || {
        let mut grid = GridSystem::new();
        let spacing = GridSpacing::Pixels(20);
        grid.set_horizontal_grid(GridContainer::Linear(LinearGrid::horizontal(spacing)));
        grid.set_vertical_grid(GridContainer::Linear(LinearGrid::vertical(spacing)));
        base().point_size(1).with_grid(grid)
    };
    assert_chart_inside("grid", 0, with_grid);
}

/// The chart skips connection lines by the target's bounding box, which is now
/// the viewport at most. A line whose ends are both far outside the visible
/// part must still be drawn where it crosses it.
#[test]
fn lines_that_cross_the_display_are_not_lost() {
    // Points at both sides of a viewport that is much wider than the display.
    let viewport = Rectangle::new(Point::new(-100, 0), Size::new(300, H));
    let display = Rectangle::new(Point::zero(), Size::new(W, H));
    let line = |area| {
        let mut canvas = Canvas::new(area);
        let builder = base()
            .point_size(1)
            .with_connections(connection(3, LinePattern::Solid));
        let ends = [(0.0, 0.0), (1.0, 1.0)];
        draw(builder, &ends, 0, viewport, &mut canvas);
        canvas.part(display, true)
    };
    let expected = line(Rectangle::new(Point::new(-300, -300), Size::new(800, 800)));
    assert!(expected.len() >= W as usize);
    assert!(line(display) == expected);
}

/// The same for two points that `CollisionStrategy::Offset` moves: the line
/// between them still crosses the viewport.
#[test]
fn a_line_between_moved_points_is_not_lost() {
    // The last two points collide with one of the first two each.
    let points = [(5.0, 0.0), (74.0, 58.0), (79.0, 59.0), (0.0, 0.0)];
    let builder = base()
        .point_size(1)
        .with_connections(connection(1, LinePattern::Solid))
        .with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: 12,
            strategy: CollisionStrategy::Offset,
        });
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));
    let mut canvas = Canvas::large();
    draw(builder, &points, 0, viewport, &mut canvas);
    // Both long lines are flatter than 45 degrees: one pixel each per column.
    let column = Rectangle::new(Point::new(28, 0), Size::new(1, H));
    assert_eq!(canvas.part(column, true).len(), 2);
}

/// Connection lines, borders and markers at the `i32` limits, where `clipped()`
/// alone would overflow.
#[test]
fn extreme_viewports_do_not_panic() {
    for viewport in extreme_viewports() {
        for width in [0, 1, 10] {
            // At `i32::MIN` a stroke of 2 pixels or more overflows inside
            // embedded-graphics, before it reaches the clip.
            if width >= 2 && viewport.top_left.x == i32::MIN {
                continue;
            }
            let builder = base()
                .point_border(border(width))
                .with_connections(connection(width.max(1), LinePattern::Solid));
            draw(builder, &POINTS, 0, viewport, &mut Canvas::large());
        }
    }
}

/// A viewport far larger than the display still shows the part on it.
#[test]
fn a_huge_viewport_is_drawn_where_it_meets_the_display() {
    let mut canvas = Canvas::large();
    let viewport = Rectangle::new(Point::zero(), Size::new((1 << 20) + 100, 60));
    draw(base(), &POINTS, 0, viewport, &mut canvas);
    assert!(!canvas.pixels.is_empty());
}
