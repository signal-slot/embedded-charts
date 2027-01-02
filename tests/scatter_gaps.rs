//! Scatter chart behaviour that a mutation survey found no other test to check.

#![cfg(feature = "scatter")]

use embedded_charts::axes::{Axis, AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::traits::{AxisChart, Chart, ChartBuilder, ChartConfig, Margins};
use embedded_charts::chart::{
    BorderStyle, CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy,
    ConnectionStyle, LinePattern, PointShape, ScatterChart, ScatterChartBuilder, SizeMapping,
    SizeScaling,
};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_charts::grid::GridSystem;
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};
use std::collections::{BTreeMap, BTreeSet};

const RED: Rgb565 = Rgb565::RED;
const GREEN: Rgb565 = Rgb565::GREEN;
const BLUE: Rgb565 = Rgb565::BLUE;

/// A display of any position and size that remembers what was drawn on it.
struct Screen {
    area: Rectangle,
    /// Last colour of each pixel
    px: BTreeMap<(i32, i32), Rgb565>,
    /// Every (pixel, colour) ever drawn, so that later axes cannot hide a line
    ever: BTreeSet<(i32, i32, u16)>,
    fills: Vec<(Rectangle, Rgb565)>,
}

impl Screen {
    fn new(area: Rectangle) -> Self {
        Screen {
            area,
            px: BTreeMap::new(),
            ever: BTreeSet::new(),
            fills: Vec::new(),
        }
    }

    fn sized(width: u32, height: u32) -> Self {
        Self::new(rect(0, 0, width, height))
    }

    fn has(&self, x: i32, y: i32, color: Rgb565) -> bool {
        self.ever
            .contains(&(x, y, RawU16::from(color).into_inner()))
    }

    fn of(&self, color: Rgb565) -> Vec<(i32, i32)> {
        self.px
            .iter()
            .filter(|(_, v)| **v == color)
            .map(|(k, _)| *k)
            .collect()
    }
}

impl Dimensions for Screen {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if self.area.contains(p) {
                self.px.insert((p.x, p.y), c);
                self.ever.insert((p.x, p.y, RawU16::from(c).into_inner()));
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fills.push((*area, color));
        self.draw_iter(
            area.intersection(&self.area)
                .points()
                .map(|p| Pixel(p, color)),
        )
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn builder() -> ScatterChartBuilder<Rgb565> {
    ScatterChart::builder()
}

/// Draws the chart with `plot` as its plot area. The viewport is larger, so
/// that markers and lines around the plot are not clipped.
fn draw(
    builder: ScatterChartBuilder<Rgb565>,
    points: &[(f32, f32)],
    plot: Rectangle,
    screen: &mut Screen,
) {
    // Half of the largest marker or line.
    const ROOM: u32 = 256;
    let viewport = Rectangle::new(
        plot.top_left - Point::new_equal(ROOM as i32),
        plot.size + Size::new_equal(2 * ROOM),
    );
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let config = ChartConfig {
        margins: Margins::all(ROOM),
        ..Default::default()
    };
    builder
        .build()
        .unwrap()
        .draw(&data, &config, viewport, screen)
        .unwrap();
}

fn axis(min: f32, max: f32, orientation: AxisOrientation) -> LinearAxis<f32, Rgb565> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    LinearAxis::new(min, max, orientation, position)
}

// Settings are kept

#[test]
fn set_config_is_kept() {
    let mut chart = builder().point_size(9).build().unwrap();
    let config = ChartConfig {
        background_color: Some(RED),
        ..Default::default()
    };
    chart.set_config(config);
    assert_eq!(chart.config().background_color, Some(RED));
    assert_eq!(chart.style().point_style.size, 9);
}

#[test]
fn set_grid_is_kept() {
    let mut chart = builder().point_size(9).build().unwrap();
    chart.set_grid(Some(GridSystem::new()));
    assert!(chart.grid().is_some());
    assert_eq!(chart.style().point_style.size, 9);
}

#[test]
fn background_color_keeps_the_other_settings() {
    let chart = builder()
        .point_size(9)
        .background_color(RED)
        .build()
        .unwrap();
    assert_eq!(chart.style().point_style.size, 9);
    assert_eq!(chart.config().background_color, Some(RED));
}

#[test]
fn with_grid_keeps_the_other_settings() {
    let chart = builder()
        .point_size(9)
        .with_grid(GridSystem::new())
        .build()
        .unwrap();
    assert_eq!(chart.style().point_style.size, 9);
    assert!(chart.grid().is_some());
}

#[test]
fn trait_build_keeps_the_settings() {
    let chart = ChartBuilder::build(builder().point_size(9)).unwrap();
    assert_eq!(chart.style().point_style.size, 9);
}

#[test]
fn axis_chart_setters_are_kept() {
    let mut chart = builder().point_size(9).build().unwrap();
    AxisChart::set_x_axis(&mut chart, axis(0.0, 3.0, AxisOrientation::Horizontal));
    AxisChart::set_y_axis(&mut chart, axis(0.0, 4.0, AxisOrientation::Vertical));
    assert_eq!(chart.x_axis().unwrap().max(), 3.0);
    assert_eq!(chart.y_axis().unwrap().max(), 4.0);
    assert_eq!(chart.style().point_style.size, 9);
}

#[test]
fn reversed_axis_still_draws_markers() {
    // Not a colour that the axis itself uses.
    let marker_colour = Rgb565::new(1, 2, 3);
    let mut screen = Screen::sized(101, 101);
    let chart = builder().point_color(marker_colour).with_x_axis(axis(
        10.0,
        0.0,
        AxisOrientation::Horizontal,
    ));
    draw(chart, &[(5.0, 1.0)], rect(0, 0, 101, 101), &mut screen);
    assert!(!screen.of(marker_colour).is_empty());
}

// Connection lines clipped to the plot

/// Connection lines alone on axes 0..10: value v is pixel 10 v (y flipped).
fn connections(points: &[(f32, f32)]) -> Screen {
    let mut screen = Screen::sized(101, 101);
    let chart = builder()
        .point_size(0)
        .with_x_axis(axis(0.0, 10.0, AxisOrientation::Horizontal))
        .with_y_axis(axis(0.0, 10.0, AxisOrientation::Vertical))
        .with_connections(ConnectionStyle {
            color: GREEN,
            width: 1,
            pattern: LinePattern::Solid,
        });
    draw(chart, points, rect(0, 0, 101, 101), &mut screen);
    screen
}

#[test]
fn segment_from_far_away_is_drawn() {
    assert!(connections(&[(-5.0, -5.0), (1e20, 1e20)]).has(50, 50, GREEN));
    assert!(connections(&[(1e20, 1e20), (-5.0, -5.0)]).has(50, 50, GREEN));
}

#[test]
fn segment_along_the_lower_limit_is_drawn() {
    assert!(connections(&[(-5.0, 0.0), (15.0, 0.0)]).has(50, 100, GREEN));
}

#[test]
fn segment_along_the_upper_limit_is_drawn() {
    assert!(connections(&[(-5.0, 10.0), (15.0, 10.0)]).has(50, 0, GREEN));
}

#[test]
fn segment_parallel_outside_is_not_drawn() {
    let screen = connections(&[(-5.0, -1.0), (15.0, -1.0)]);
    assert!((0..=100).all(|x| !screen.has(x, 100, GREEN)));
}

#[test]
fn segment_through_a_corner_marks_the_corner() {
    assert!(connections(&[(-5.0, 5.0), (5.0, -5.0)]).has(0, 100, GREEN));
}

// Bubble sizes

/// Widths of the square markers for the values `ys`.
fn widths(scaling: SizeScaling, min_size: u32, max_size: u32, ys: &[f32]) -> Vec<u32> {
    // Holds the whole of every marker: the display cuts them too.
    let mut screen = Screen::new(rect(-256, -256, 613, 613));
    let chart = builder()
        .point_shape(PointShape::Square)
        .with_size_mapping(SizeMapping {
            min_size,
            max_size,
            scaling,
        });
    let points: Vec<_> = ys.iter().enumerate().map(|(i, &y)| (i as f32, y)).collect();
    draw(chart, &points, rect(0, 0, 101, 101), &mut screen);
    screen.fills.iter().map(|(a, _)| a.size.width).collect()
}

#[test]
fn linear_sizes_with_data_not_starting_at_zero() {
    assert_eq!(
        widths(SizeScaling::Linear, 4, 20, &[10.0, 15.0, 20.0]),
        [4, 12, 20]
    );
}

#[test]
fn log_size_of_the_smallest_value_is_exactly_min() {
    assert_eq!(
        widths(SizeScaling::Logarithmic, 0, 1_000_000, &[0.0, 1.0]),
        [0, 512]
    );
}

// Value-based colours

fn value_colours(points: &[(f32, f32)]) -> Vec<Rgb565> {
    let mut screen = Screen::sized(101, 101);
    let mut colors = heapless::Vec::new();
    for c in [RED, GREEN, BLUE] {
        colors.push(c).unwrap();
    }
    let chart = builder()
        .point_shape(PointShape::Square)
        .with_color_mapping(ColorMapping {
            colors,
            strategy: ColorMappingStrategy::ValueBased,
        });
    draw(chart, points, rect(0, 0, 101, 101), &mut screen);
    screen.fills.iter().map(|(_, c)| *c).collect()
}

#[test]
fn value_colours_split_the_range() {
    let points: Vec<_> = (0..=10).map(|i| (i as f32, 10.0 + i as f32)).collect();
    let (r, g, b) = (RED, GREEN, BLUE);
    assert_eq!(value_colours(&points), [r, r, r, r, r, g, g, g, g, g, b]);
}

#[test]
fn value_colour_of_flat_data_is_the_middle_one() {
    assert_eq!(value_colours(&[(0.0, 7.0), (1.0, 7.0)]), [GREEN, GREEN]);
}

// Collision hiding

/// Markers drawn for two points `(dx, dy)` pixels apart that must be at
/// least `required` pixels apart.
fn shown(dx: u32, dy: u32, required: u32) -> usize {
    let mut screen = Screen::sized(256, 256);
    let chart = builder()
        .point_shape(PointShape::Square)
        .point_size(6)
        .with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: required - 6,
            strategy: CollisionStrategy::Hide,
        });
    let points = [(0.0, 0.0), (dx as f32, dy as f32)];
    draw(chart, &points, rect(0, 0, dx + 1, dy + 1), &mut screen);
    screen.fills.len()
}

#[test]
fn collision_far_apart_is_euclidean() {
    assert_eq!(shown(30, 0, 40), 1);
    assert_eq!(shown(0, 30, 40), 1);
    assert_eq!(shown(30, 5, 40), 1);
    assert_eq!(shown(30, 30, 40), 2);
    assert_eq!(shown(24, 32, 40), 2);
}

#[test]
fn collision_one_pixel_closer_than_required() {
    for d in 21..=200 {
        assert_eq!(shown(0, d, d + 1), 1, "dy {d}");
        assert_eq!(shown(d, 0, d + 1), 1, "dx {d}");
    }
}

// Markers

/// Draws one marker centred on `(cx, cy)`.
fn marker(chart: ScatterChartBuilder<Rgb565>, cx: i32, cy: i32, screen: &mut Screen) {
    draw(chart, &[(1.0, 1.0)], rect(cx, cy, 1, 1), screen);
}

#[test]
fn marker_that_reaches_one_pixel_into_the_display_is_drawn() {
    for (cx, cy, hit) in [(-2, 10, (0, 10)), (10, -2, (10, 0))] {
        let mut screen = Screen::sized(20, 20);
        let chart = builder()
            .point_shape(PointShape::Square)
            .point_size(5)
            .point_color(RED);
        marker(chart, cx, cy, &mut screen);
        assert!(screen.of(RED).contains(&hit), "centre {cx},{cy}");
    }
}

#[test]
fn x_marker_has_its_four_arms_on_the_diagonals() {
    let mut screen = Screen::sized(21, 21);
    let chart = builder()
        .point_shape(PointShape::X)
        .point_size(9)
        .point_color(RED);
    marker(chart, 10, 10, &mut screen);
    let lit = screen.of(RED);
    for p in [(6, 6), (14, 6), (6, 14), (14, 14), (10, 10)] {
        assert!(lit.contains(&p), "missing {p:?}");
    }
    for p in [(10, 6), (10, 14), (6, 10), (14, 10)] {
        assert!(!lit.contains(&p), "extra {p:?}");
    }
}

#[test]
fn circle_border_of_a_diamond_is_centred_on_it() {
    let mut screen = Screen::sized(21, 21);
    let chart = builder()
        .point_shape(PointShape::Diamond)
        .point_size(11)
        .point_color(BLUE)
        .point_border(BorderStyle {
            color: RED,
            width: 1,
        });
    marker(chart, 10, 10, &mut screen);
    let lit = screen.of(RED);
    let xs = lit.iter().map(|p| p.0);
    let ys = lit.iter().map(|p| p.1);
    assert_eq!(
        (xs.clone().min(), xs.max(), ys.clone().min(), ys.max()),
        (Some(5), Some(15), Some(5), Some(15))
    );
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_border_of_width_zero_changes_nothing() {
    let picture = |border: bool| {
        let mut chart = builder()
            .point_size(12)
            .point_color(BLUE)
            .anti_alias(Rgb565::BLACK);
        if border {
            chart = chart.point_border(BorderStyle {
                color: RED,
                width: 0,
            });
        }
        let mut screen = Screen::sized(32, 32);
        marker(chart, 16, 16, &mut screen);
        screen.px
    };
    assert!(picture(true) == picture(false));
}

/// How many pixels of the star of `size` with a border of `width` have the
/// fill colour, and which rows of it span the whole box.
fn star(size: u32, width: u32) -> (usize, Vec<i32>) {
    let mut screen = Screen::sized(600, 600);
    let mut chart = builder()
        .point_shape(PointShape::Star)
        .point_size(size)
        .point_color(BLUE);
    if width > 0 {
        chart = chart.point_border(BorderStyle { color: RED, width });
    }
    marker(chart, 300, 300, &mut screen);
    let top = 300 - size as i32 / 2;
    let full_rows = screen
        .fills
        .iter()
        .filter(|(a, _)| a.size.width == size)
        .flat_map(|(a, _)| a.rows())
        .map(|y| y - top)
        .collect();
    (screen.of(BLUE).len(), full_rows)
}

#[test]
fn star_arms_are_on_the_expected_row() {
    let rows: Vec<_> = [5, 6, 8, 11, 16, 24].map(|n| star(n, 0).1).into();
    let expected: [&[i32]; 6] = [&[2], &[2], &[3], &[4], &[6], &[9]];
    assert_eq!(rows, expected.map(|r| r.to_vec()));
}

#[test]
fn bordered_star_fill_keeps_its_leg_shape() {
    assert_eq!([star(44, 6).0, star(65, 1).0], [74, 1388]);
}

// Thick connection lines

/// The connection line of `width` between the two ends of `viewport`.
fn line(viewport: Rectangle, vertical: bool, backwards: bool, width: u32, screen: &mut Screen) {
    let chart = builder().point_size(0).with_connections(ConnectionStyle {
        color: GREEN,
        width,
        pattern: LinePattern::Solid,
    });
    let mut points = [(0.0, 0.0), if vertical { (0.0, 1.0) } else { (1.0, 0.0) }];
    if backwards {
        points.reverse();
    }
    draw(chart, &points, viewport, screen);
}

#[test]
fn thick_line_just_off_the_display_shows_its_edge() {
    let mut screen = Screen::sized(20, 20);
    line(rect(-1, 0, 1, 20), true, false, 4, &mut screen);
    assert!(screen.has(0, 10, GREEN));

    let mut screen = Screen::sized(20, 20);
    line(rect(0, -1, 20, 1), false, false, 4, &mut screen);
    assert!(screen.has(10, 0, GREEN));
}

#[test]
fn short_thick_line_far_from_the_origin_keeps_its_width() {
    let mut screen = Screen::sized(400, 200);
    line(rect(300, 100, 11, 1), false, false, 40, &mut screen);
    let column = screen.of(GREEN).iter().filter(|p| p.0 == 305).count();
    assert_eq!(column, 40);

    let mut screen = Screen::sized(200, 400);
    line(rect(100, 300, 1, 11), true, false, 40, &mut screen);
    let row = screen.of(GREEN).iter().filter(|p| p.1 == 305).count();
    assert_eq!(row, 40);
}

#[test]
fn very_wide_long_line_does_not_panic() {
    for backwards in [false, true] {
        let mut screen = Screen::sized(320, 320);
        line(rect(10, 160, 301, 1), false, backwards, 512, &mut screen);
        line(rect(160, 10, 1, 301), true, backwards, 512, &mut screen);
    }
}

#[test]
fn thinned_long_line_stays_thick() {
    let mut screen = Screen::sized(320, 200);
    line(rect(10, 100, 301, 1), false, false, 100, &mut screen);
    // A lower bound only: how far the line is thinned is not pinned.
    assert!(screen.of(GREEN).iter().filter(|p| p.0 == 160).count() >= 10);
}

#[test]
fn line_at_the_thinning_limit_keeps_its_width() {
    // (2 * (89 + 1))^2 * 256^2 still fits into an i32, with 90 it does not.
    let mut screen = Screen::sized(320, 200);
    line(rect(10, 100, 257, 1), false, false, 89, &mut screen);
    let column = screen.of(GREEN).iter().filter(|p| p.0 == 138).count();
    assert_eq!(column, 89);
}
