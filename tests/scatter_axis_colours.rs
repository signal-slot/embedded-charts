//! Scatter chart: reversed axes, colours by distance from the origin, and
//! marker borders that reach into the display from outside.
//!
//! The expected values hold for every math backend.
#![cfg(feature = "scatter")]

use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::traits::{Chart, ChartConfig, Margins};
use embedded_charts::chart::{
    BorderStyle, CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy,
    ConnectionStyle, LinePattern, PointShape, ScatterChart, ScatterChartBuilder,
};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeSet;

const MARKER: Rgb565 = Rgb565::MAGENTA;
const LINE: Rgb565 = Rgb565::GREEN;

/// Records every pixel drawn inside its bounding box, in drawing order.
struct Recorder {
    bounds: Rectangle,
    pixels: Vec<(Point, Rgb565)>,
}

impl Recorder {
    fn new(bounds: Rectangle) -> Self {
        Self {
            bounds,
            pixels: Vec::new(),
        }
    }

    /// Everything drawn in `color`, also where something was drawn on top
    fn drawn_in(&self, color: Rgb565) -> BTreeSet<(i32, i32)> {
        let of_color = self.pixels.iter().filter(|(_, c)| *c == color);
        of_color.map(|(p, _)| (p.x, p.y)).collect()
    }
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        self.bounds
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let inside = pixels.into_iter().filter(|p| self.bounds.contains(p.0));
        self.pixels.extend(inside.map(|Pixel(p, c)| (p, c)));
        Ok(())
    }
}

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn draw(
    chart: &ScatterChart<Rgb565>,
    points: &[(f32, f32)],
    viewport: Rectangle,
    bounds: Rectangle,
) -> Recorder {
    let config = ChartConfig {
        margins: Margins::all(0),
        ..Default::default()
    };
    let mut target = Recorder::new(bounds);
    chart
        .draw(&series(points), &config, viewport, &mut target)
        .unwrap();
    target
}

// --- Reversed axes ---------------------------------------------------------

/// Side of the plot: 10 pixels per unit for an axis over 0..10
const SIDE: u32 = 101;

fn plot() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(SIDE, SIDE))
}

/// Markers of one pixel, with an axis from the first to the second value
fn one_pixel_markers(x: (f32, f32), y: (f32, f32)) -> ScatterChartBuilder<Rgb565> {
    ScatterChart::builder()
        .point_shape(PointShape::Square)
        .point_size(1)
        .point_color(MARKER)
        .with_x_axis(LinearAxis::new(
            x.0,
            x.1,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        ))
        .with_y_axis(LinearAxis::new(
            y.0,
            y.1,
            AxisOrientation::Vertical,
            AxisPosition::Left,
        ))
}

/// Where the marker of each point is drawn
fn marker_places(x: (f32, f32), y: (f32, f32), points: &[(f32, f32)]) -> Vec<(i32, i32)> {
    let chart = one_pixel_markers(x, y).build().unwrap();
    let place = |p: &(f32, f32)| {
        let drawn = draw(&chart, &[*p], plot(), plot()).drawn_in(MARKER);
        assert_eq!(drawn.len(), 1, "one pixel for point {p:?}");
        drawn.into_iter().next().unwrap()
    };
    points.iter().map(place).collect()
}

const UP: (f32, f32) = (0.0, 10.0);
const DOWN: (f32, f32) = (10.0, 0.0);

#[test]
fn reversed_x_axis_mirrors_the_markers() {
    let points = [(0.0, 5.0), (2.0, 5.0), (8.0, 5.0), (10.0, 5.0)];
    assert_eq!(
        marker_places(DOWN, UP, &points),
        [(100, 50), (80, 50), (20, 50), (0, 50)]
    );
}

#[test]
fn reversed_y_axis_mirrors_the_markers() {
    // Without the reversal, the largest value is at the top.
    let points = [(5.0, 0.0), (5.0, 2.0), (5.0, 8.0), (5.0, 10.0)];
    assert_eq!(
        marker_places(UP, DOWN, &points),
        [(50, 0), (50, 20), (50, 80), (50, 100)]
    );
}

#[test]
fn both_axes_reversed_and_none() {
    let points = [(0.0, 0.0), (2.0, 8.0), (10.0, 5.0)];
    assert_eq!(
        marker_places(UP, UP, &points),
        [(0, 100), (20, 20), (100, 50)]
    );
    assert_eq!(
        marker_places(DOWN, DOWN, &points),
        [(100, 0), (80, 80), (0, 50)]
    );
}

#[test]
fn reversed_axis_leaves_out_values_outside_its_range() {
    let chart = one_pixel_markers(DOWN, DOWN).build().unwrap();
    let points = [(-1.0, 5.0), (11.0, 5.0), (5.0, -1.0), (5.0, 11.0)];
    let drawn = draw(&chart, &points, plot(), plot()).drawn_in(MARKER);
    assert!(drawn.is_empty(), "{drawn:?}");
}

#[test]
fn zero_width_axis_keeps_the_middle() {
    let points = [(5.0, 5.0)];
    assert_eq!(marker_places((5.0, 5.0), UP, &points), [(50, 50)]);
    assert_eq!(marker_places(UP, (5.0, 5.0), &points), [(50, 50)]);
}

/// The pixels of the connection lines
fn line_pixels(x: (f32, f32), y: (f32, f32), points: &[(f32, f32)]) -> BTreeSet<(i32, i32)> {
    let chart = one_pixel_markers(x, y)
        .with_connections(ConnectionStyle {
            color: LINE,
            width: 1,
            pattern: LinePattern::Solid,
        })
        .build()
        .unwrap();
    draw(&chart, points, plot(), plot()).drawn_in(LINE)
}

#[test]
fn reversed_x_axis_mirrors_connection_lines() {
    let row = |from: i32, to: i32| (from..=to).map(|x| (x, 50)).collect::<BTreeSet<_>>();
    assert_eq!(
        line_pixels(DOWN, UP, &[(2.0, 5.0), (8.0, 5.0)]),
        row(20, 80)
    );
    // Cut where the axis ends: 0 is at the right, 10 at the left.
    assert_eq!(
        line_pixels(DOWN, UP, &[(-10.0, 5.0), (7.0, 5.0)]),
        row(30, 100)
    );
    assert_eq!(
        line_pixels(DOWN, UP, &[(7.0, 5.0), (20.0, 5.0)]),
        row(0, 30)
    );
}

#[test]
fn reversed_y_axis_mirrors_connection_lines() {
    let column = |from: i32, to: i32| (from..=to).map(|y| (50, y)).collect::<BTreeSet<_>>();
    assert_eq!(
        line_pixels(UP, DOWN, &[(5.0, 2.0), (5.0, 8.0)]),
        column(20, 80)
    );
    // Cut where the axis ends: 0 is at the top, 10 at the bottom.
    assert_eq!(
        line_pixels(UP, DOWN, &[(5.0, -10.0), (5.0, 7.0)]),
        column(0, 70)
    );
    assert_eq!(
        line_pixels(UP, DOWN, &[(5.0, 7.0), (5.0, 20.0)]),
        column(70, 100)
    );
}

// --- Colours by distance from the origin -----------------------------------

/// Palette index of each point, without and with collision detection (which
/// has its own drawing path; the strategy keeps every point)
fn distance_colors(colors: u8, points: &[(f32, f32)]) -> Vec<u8> {
    let [plain, collisions] = [false, true].map(|enabled| {
        let chart = ScatterChart::builder()
            .point_shape(PointShape::Square)
            .point_size(1)
            .with_color_mapping(ColorMapping {
                colors: (0..colors).map(|i| Rgb565::new(i, 0, 31)).collect(),
                strategy: ColorMappingStrategy::DistanceBased,
            })
            .with_collision_detection(CollisionSettings {
                enabled,
                min_distance: 0,
                strategy: CollisionStrategy::None,
            })
            .build()
            .unwrap();
        let drawn = draw(&chart, points, plot(), plot()).pixels;
        drawn.iter().map(|(_, c)| c.r()).collect::<Vec<_>>()
    });
    assert_eq!(plain, collisions);
    plain
}

#[test]
fn distance_colors_of_data_at_or_below_zero() {
    assert_eq!(distance_colors(2, &[(-3.0, -4.0), (0.0, 0.0)]), [1, 0]);
    assert_eq!(distance_colors(2, &[(-10.0, -10.0), (1.0, 1.0)]), [1, 0]);
    // Distances 5, 3 and 0.5
    let points = [(-3.0, -4.0), (0.0, -3.0), (-0.5, 0.0)];
    assert_eq!(distance_colors(3, &points), [2, 1, 0]);
}

#[test]
fn distance_colors_reach_the_last_one_without_a_point_in_the_corner() {
    // Distances 3 and 4; the corner of the data, (3, 4), is not a point.
    assert_eq!(distance_colors(2, &[(3.0, 0.0), (0.0, 4.0)]), [0, 1]);
}

#[test]
fn distance_colors_do_not_depend_on_the_sign() {
    let points: Vec<(f32, f32)> = (0..64)
        .map(|i| ((i * 29 % 64) as f32, (i * 13 % 61) as f32))
        .chain([(64.0, 64.0)])
        .collect();
    let mirrored = |sx: f32, sy: f32| -> Vec<_> {
        let points = points.iter().map(|&(x, y)| (sx * x, sy * y));
        distance_colors(16, &points.collect::<Vec<_>>())
    };
    let positive = mirrored(1.0, 1.0);
    assert_eq!(mirrored(-1.0, 1.0), positive);
    assert_eq!(mirrored(1.0, -1.0), positive);
    assert_eq!(mirrored(-1.0, -1.0), positive);
}

#[test]
fn distance_colors_change_exactly_at_equal_steps() {
    // 16 colours, 15 steps: the distance in steps is the palette index.
    let all: Vec<u8> = (0..16).collect();
    let on_axis: Vec<_> = (0..16).map(|i| (i as f32, 0.0)).collect();
    assert_eq!(distance_colors(16, &on_axis), all);
    let slanted: Vec<_> = (0..16).map(|i| (i as f32 * -3.0, i as f32 * 4.0)).collect();
    assert_eq!(distance_colors(16, &slanted), all);
    // Just short of a step is still the colour before it.
    let short: Vec<_> = (1..16).map(|i| (i as f32 - 0.01, 0.0)).collect();
    let points: Vec<_> = short.into_iter().chain([(15.0, 0.0)]).collect();
    assert_eq!(distance_colors(16, &points), all);
}

#[test]
fn distance_colors_of_points_at_one_distance() {
    // Nothing is farther away than the origin itself: the first colour.
    assert_eq!(distance_colors(3, &[(0.0, 0.0), (-0.0, 0.0)]), [0, 0]);
    // Every point is the farthest one.
    assert_eq!(distance_colors(3, &[(-5.0, 0.0)]), [2]);
    assert_eq!(distance_colors(3, &[(5.0, 0.0), (0.0, -5.0)]), [2, 2]);
}

#[test]
fn distance_colors_of_extreme_values() {
    for unit in [1e-40, 1e-37, 1e-20, 1e20, f32::MAX] {
        let points = [(-unit, -unit), (0.0, 0.0), (0.0, -unit * 0.75)];
        assert_eq!(distance_colors(3, &points), [2, 0, 1], "unit {unit}");
    }
}

#[test]
fn distance_colors_ignore_points_that_are_not_finite() {
    let points = [
        (f32::NAN, -100.0),
        (-3.0, -4.0),
        (-100.0, f32::INFINITY),
        (0.0, 0.0),
    ];
    assert_eq!(distance_colors(2, &points), [1, 0]);
}

// --- Borders that reach into the display -----------------------------------

const DISPLAY: Rectangle = Rectangle::new(Point::zero(), Size::new(20, 20));

/// What a marker at `center` leaves on the display, drawn on the display
/// itself and cut out of the drawing on a surface that holds all of it
fn on_display_and_cut_out(
    chart: &ScatterChart<Rgb565>,
    center: Point,
) -> [Vec<(Point, Rgb565)>; 2] {
    // The only point is in the middle of the plot, which holds the marker.
    let plot = Rectangle::new(center - Point::new_equal(30), Size::new_equal(61));
    let everything = Rectangle::new(Point::new(-100, -100), Size::new(220, 220));
    [DISPLAY, everything].map(|bounds| {
        let mut pixels = draw(chart, &[(0.0, 0.0)], plot, bounds).pixels;
        pixels.retain(|(p, _)| DISPLAY.contains(*p));
        pixels
    })
}

fn bordered(shape: PointShape, size: u32, width: u32) -> ScatterChart<Rgb565> {
    ScatterChart::builder()
        .point_shape(shape)
        .point_size(size)
        .point_color(MARKER)
        .point_border(BorderStyle { color: LINE, width })
        .build()
        .unwrap()
}

#[test]
fn border_of_a_square_left_of_the_display_is_drawn() {
    // The square reaches 2 px from its centre, the outer half of the border
    // 4 px more: with the centre at -3, up to column 3.
    let chart = bordered(PointShape::Square, 5, 8);
    for (x, last_column) in [(-2, Some(4)), (-3, Some(3)), (-6, Some(0)), (-7, None)] {
        let [drawn, _] = on_display_and_cut_out(&chart, Point::new(x, 10));
        let last = drawn.iter().map(|(p, _)| p.x).max();
        assert_eq!(last, last_column, "centre at column {x}");
    }
}

#[test]
fn borders_are_cut_at_the_display_edge_and_not_dropped() {
    let shapes = [
        PointShape::Circle,
        PointShape::Square,
        PointShape::Diamond,
        PointShape::Triangle,
        PointShape::Cross,
        PointShape::X,
        PointShape::Star,
    ];
    for shape in shapes {
        for size in [1, 4, 5, 10, 11] {
            for width in [2, 3, 8, 9] {
                let chart = bordered(shape, size, width);
                // Across the left and right edge, the top and bottom edge, and
                // two corners.
                for i in -15..35 {
                    for center in [
                        Point::new(i, 10),
                        Point::new(10, i),
                        Point::new(i, i),
                        Point::new(i, 19 - i),
                    ] {
                        let [drawn, cut_out] = on_display_and_cut_out(&chart, center);
                        assert_eq!(
                            drawn, cut_out,
                            "{shape:?} of size {size}, border {width}, centre {center}"
                        );
                    }
                }
            }
        }
    }
}
