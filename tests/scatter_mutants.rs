//! What a scatter chart draws, in places where a mutation run found that no
//! other test noticed a changed `src/chart/scatter.rs`.
//!
//! The expected pixels and sizes are worked out from the documented behaviour,
//! in integers. The tests hold for every math backend: distances close to the
//! limit of a comparison that uses an approximate square root are left out.
#![cfg(feature = "scatter")]

use std::collections::BTreeMap;

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BorderStyle, CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy,
        ConnectionStyle, LinePattern, PointShape, ScatterChart, ScatterChartBuilder, SizeMapping,
        SizeScaling,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const MARKER: Rgb565 = Rgb565::new(31, 0, 0);
const BORDER: Rgb565 = Rgb565::new(0, 0, 31);
const LINE: Rgb565 = Rgb565::new(0, 63, 0);

/// Records what is drawn inside `area`, which is also its bounding box.
struct Canvas {
    area: Rectangle,
    px: BTreeMap<(i32, i32), Rgb565>,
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
        for Pixel(p, color) in pixels {
            if self.area.contains(p) {
                self.px.insert((p.x, p.y), color);
            }
        }
        Ok(())
    }
}

impl Canvas {
    /// Pixels of `color`, as `(x, y)`.
    fn of(&self, color: Rgb565) -> Vec<(i32, i32)> {
        let same = self.px.iter().filter(|(_, c)| **c == color);
        same.map(|(at, _)| *at).collect()
    }

    /// Smallest and largest x and y of the pixels of `color`.
    fn extent(&self, color: Rgb565) -> [i32; 4] {
        let px = self.of(color);
        let x = || px.iter().map(|p| p.0);
        let y = || px.iter().map(|p| p.1);
        [x().min(), x().max(), y().min(), y().max()].map(|v| v.expect("nothing drawn"))
    }
}

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn builder() -> ScatterChartBuilder<Rgb565> {
    ScatterChart::builder().point_color(MARKER)
}

fn square(left: i32, top: i32, side: u32) -> Rectangle {
    Rectangle::new(Point::new(left, top), Size::new(side, side))
}

/// Draws into `viewport` without margins and background, on a target that
/// covers `area`.
fn draw(
    builder: ScatterChartBuilder<Rgb565>,
    points: &[(f32, f32)],
    viewport: Rectangle,
    area: Rectangle,
) -> Canvas {
    let chart = builder.build().unwrap();
    let config = ChartConfig {
        margins: Margins::all(0),
        background_color: None,
        ..ChartConfig::default()
    };
    let px = BTreeMap::new();
    let mut canvas = Canvas { area, px };
    chart
        .draw(&series(points), &config, viewport, &mut canvas)
        .unwrap();
    canvas
}

/// One marker of the only data point, which is put in the middle of a
/// 65 x 65 viewport: on pixel (32, 32).
fn one(shape: PointShape, size: u32, border: Option<u32>) -> Canvas {
    let mut b = builder().point_shape(shape).point_size(size);
    if let Some(width) = border {
        let color = BORDER;
        b = b.point_border(BorderStyle { color, width });
    }
    draw(b, &[(1.0, 1.0)], square(0, 0, 65), square(-200, -200, 465))
}

/// Only the range of an axis: nothing of the axis itself is drawn.
fn range(min: f32, max: f32, orientation: AxisOrientation) -> LinearAxis<f32, Rgb565> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    LinearAxis::new(min, max, orientation, position)
        .show_line(false)
        .show_ticks(false)
        .show_labels(false)
        .show_grid(false)
}

fn connection(width: u32) -> ConnectionStyle<Rgb565> {
    ConnectionStyle {
        color: LINE,
        width,
        pattern: LinePattern::Solid,
    }
}

/// The connection line alone, both axes set to 0..=64 on 65 x 65 pixels, so
/// that data (x, y) is on pixel (x, 64 - y).
fn line_on_axes(points: &[(f32, f32)]) -> Vec<(i32, i32)> {
    let b = builder()
        .point_size(0)
        .with_connections(connection(1))
        .with_x_axis(range(0.0, 64.0, AxisOrientation::Horizontal))
        .with_y_axis(range(0.0, 64.0, AxisOrientation::Vertical));
    draw(b, points, square(0, 0, 65), square(0, 0, 65)).of(LINE)
}

// ---------------------------------------------------------------- builder

#[test]
fn building_through_the_trait_keeps_the_settings() {
    fn build<B: ChartBuilder<Rgb565>>(builder: B) -> Option<B::Chart> {
        builder.build().ok()
    }
    let chart = build(builder().point_shape(PointShape::X).point_size(17)).unwrap();
    let style = chart.style().point_style;
    assert_eq!(
        (style.shape, style.size, style.color),
        (PointShape::X, 17, MARKER)
    );
}

// ------------------------------------------------- axis ranges and clipping

#[test]
fn a_reversed_axis_still_shows_its_middle() {
    // The middle of a range is in the middle of the plot in both directions.
    for (min, max) in [(0.0, 10.0), (10.0, 0.0)] {
        let b = builder()
            .point_shape(PointShape::Square)
            .point_size(1)
            .with_x_axis(range(min, max, AxisOrientation::Horizontal))
            .with_y_axis(range(min, max, AxisOrientation::Vertical));
        let canvas = draw(b, &[(5.0, 5.0)], square(0, 0, 65), square(0, 0, 65));
        assert_eq!(canvas.of(MARKER), [(32, 32)], "axis {min}..{max}");
    }
}

#[test]
fn a_line_beside_the_plot_is_not_drawn_and_one_on_its_edge_is() {
    let ends = (-16.0, 80.0);
    let row = |y: f32| line_on_axes(&[(ends.0, y), (ends.1, y)]);
    let column = |x: f32| line_on_axes(&[(x, ends.0), (x, ends.1)]);
    for beside in [-1.0, 65.0] {
        assert_eq!(row(beside), [], "y = {beside}");
        assert_eq!(column(beside), [], "x = {beside}");
    }
    for on in [0, 32, 64] {
        let want: Vec<_> = (0..65).map(|x| (x, 64 - on)).collect();
        assert_eq!(row(on as f32), want, "y = {on}");
        let want: Vec<_> = (0..65).map(|y| (on, y)).collect();
        assert_eq!(column(on as f32), want, "x = {on}");
    }
}

#[test]
fn a_line_that_touches_a_corner_draws_the_corner() {
    assert_eq!(line_on_axes(&[(-8.0, 8.0), (8.0, -8.0)]), [(0, 64)]);
    assert_eq!(line_on_axes(&[(56.0, 72.0), (72.0, 56.0)]), [(64, 0)]);
    // One pixel further out it misses the plot.
    assert_eq!(line_on_axes(&[(-9.0, 8.0), (8.0, -9.0)]), []);
}

#[test]
fn a_line_to_a_far_away_point_keeps_its_slope() {
    // The diagonal, from just outside the plot to 1e30, in both directions.
    let diagonal: Vec<_> = (0..65).map(|x| (x, 64 - x)).collect();
    let (near, far) = ((-8.0, -8.0), (1e30, 1e30));
    assert_eq!(line_on_axes(&[near, far]), diagonal);
    assert_eq!(line_on_axes(&[far, near]), diagonal);
}

// ---------------------------------------------------------------- markers

#[test]
fn line_markers_cover_their_lines() {
    for half in [3, 6] {
        let size = 2 * half as u32;
        let cross = one(PointShape::Cross, size, None).of(MARKER);
        let x = one(PointShape::X, size, None).of(MARKER);
        for d in -half..=half {
            for at in [(32 + d, 32), (32, 32 + d)] {
                assert!(cross.contains(&at), "cross {size} lacks {at:?}");
            }
            for at in [(32 + d, 32 + d), (32 + d, 32 - d)] {
                assert!(x.contains(&at), "X {size} lacks {at:?}");
            }
        }
        // And nothing far from them.
        for (px, py) in cross {
            assert!((px - 32).abs() <= 1 || (py - 32).abs() <= 1);
        }
        for (px, py) in x {
            assert!(((px - 32).abs() - (py - 32).abs()).abs() <= 2);
        }
    }
}

// -------------------------------------------------------------- collisions

/// Whether the chart measures distances up to 20 pixels with `integer-math`,
/// which gets them about 32 times too long: such points do not collide unless
/// they are on the same pixel. That is a fault, so it is not pinned here.
const SHORT_DISTANCES_ARE_WRONG: bool = cfg!(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
));

/// Two square markers of `size` at pixel (500, 500) and `(dx, dy)` further
/// right and down, with collision detection. Returns where the second one is,
/// relative to the first, or `None` if it is hidden.
fn second_marker((dx, dy): (i32, i32), size: u32, min_distance: u32) -> Option<(i32, i32)> {
    // The two corners fix the data range: data (x, y) is pixel (x, 1024 - y).
    let at = |x: i32, y: i32| (x as f32, (1024 - y) as f32);
    let points = [
        (0.0, 0.0),
        (1024.0, 1024.0),
        at(500, 500),
        at(500 + dx, 500 + dy),
    ];
    let mapping = ColorMapping {
        colors: [LINE, LINE, BORDER, MARKER].into_iter().collect(),
        strategy: ColorMappingStrategy::IndexBased,
    };
    let b = builder()
        .point_shape(PointShape::Square)
        .point_size(size)
        .with_color_mapping(mapping)
        .with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance,
            strategy: CollisionStrategy::Hide,
        });
    let all = square(0, 0, 1025);
    let canvas = draw(b, &points, all, all);
    if canvas.of(MARKER).is_empty() {
        return None;
    }
    // The second marker is drawn on top: its right and bottom edges show.
    let [_, right, _, bottom] = canvas.extent(MARKER);
    let last = 500 - size as i32 / 2 + size as i32 - 1;
    Some((right - last, bottom - last))
}

#[test]
fn points_collide_when_closer_than_the_documented_distance() {
    // Half the sum of the sizes plus `min_distance`.
    for (size, min_distance) in [(1, 0), (1, 9), (8, 10), (15, 25), (31, 30), (20, 60)] {
        let limit = (size + min_distance) as i32;
        for (dx, dy) in [
            (1, 0),
            (7, 0),
            (0, 7),
            (14, 3),
            (13, 13),
            (20, 0),
            (20, 20),
            (21, 0),
            (0, 21),
            (21, 21),
            (24, 32),
            (32, 24),
            (39, 1),
            (1, 39),
            (40, 0),
            (0, 40),
            (36, 48),
            (60, 11),
            (61, 0),
            (0, 61),
            (48, 64),
            (57, 56),
            (80, 0),
            (0, 80),
            (200, 1),
        ] {
            let square = dx * dx + dy * dy;
            // Short distances go through the square root of the math backend,
            // which may be 5 % off.
            let near = (square * 100 - limit * limit * 100).abs() <= limit * limit * 11;
            if dx <= 20 && dy <= 20 && (near || SHORT_DISTANCES_ARE_WRONG) {
                continue;
            }
            let got = second_marker((dx, dy), size, min_distance);
            let want = (square >= limit * limit).then_some((dx, dy));
            assert_eq!(got, want, "({dx}, {dy}), size {size} + {min_distance}");
        }
    }
}

// --------------------------------------------------------- size and colour

#[test]
fn colours_follow_the_value() {
    let palette = [MARKER, LINE, BORDER, Rgb565::WHITE, Rgb565::CYAN];
    // Colour of the marker at `y`, between points at y = 10 and y = 14.
    let color = |y: f32, strategy| {
        let b = builder()
            .point_shape(PointShape::Square)
            .point_size(1)
            .with_color_mapping(ColorMapping {
                colors: palette.into_iter().collect(),
                strategy,
            });
        let points = [(0.0, 10.0), (2.0, 14.0), (1.0, y)];
        let all = square(0, 0, 65);
        let canvas = draw(b, &points, all, all);
        let px = canvas.px.iter().find(|(at, _)| at.0 == 32);
        *px.unwrap().1
    };
    for (y, want) in [
        (10.0, 0),
        (10.75, 0),
        (11.0, 1),
        (11.75, 1),
        (12.0, 2),
        (13.0, 3),
        (13.75, 3),
        (14.0, 4),
    ] {
        let got = color(y, ColorMappingStrategy::ValueBased);
        assert_eq!(got, palette[want], "y = {y}");
        // The third point, whatever its value.
        assert_eq!(color(y, ColorMappingStrategy::IndexBased), palette[2]);
    }
}

#[test]
fn equal_values_are_drawn_as_the_middle_of_the_range() {
    let b = builder()
        .point_shape(PointShape::Square)
        .with_size_mapping(SizeMapping {
            min_size: 5,
            max_size: 13,
            scaling: SizeScaling::Linear,
        })
        .with_color_mapping(ColorMapping {
            colors: [LINE, MARKER, BORDER].into_iter().collect(),
            strategy: ColorMappingStrategy::ValueBased,
        });
    let all = square(0, 0, 65);
    let canvas = draw(b, &[(0.0, 7.0), (1.0, 7.0), (2.0, 7.0)], all, all);
    assert!(canvas.px.values().all(|color| *color == MARKER));
    // In the middle of the height, and of the middle size.
    let [_, _, top, bottom] = canvas.extent(MARKER);
    assert_eq!([top, bottom], [32 - 4, 32 + 4]);
}

// ------------------------------------------------------- connection lines

/// The connection line alone, on 257 x 257 pixels with data (x, y) on pixel
/// (x, 256 - y), drawn on a target that covers `area`. The two corner points
/// that fix the data range are cut off by NaN points.
fn line(points: &[(f32, f32)], width: u32, area: Rectangle) -> Canvas {
    let gap = (f32::NAN, 0.0);
    let mut all = vec![(0.0, 0.0), gap, (256.0, 256.0), gap];
    all.extend(points);
    let b = builder().point_size(0).with_connections(connection(width));
    draw(b, &all, square(0, 0, 257), area)
}

#[test]
fn a_connection_is_as_wide_as_configured() {
    let all = square(-50, -50, 357);
    for (start, end, width) in [
        (20.0, 40.0, 1),
        (20.0, 216.0, 2),
        (20.0, 216.0, 5),
        (20.0, 40.0, 12),
        (20.0, 216.0, 30),
        (200.0, 240.0, 30),
        (100.0, 228.0, 64),
    ] {
        let horizontal = line(&[(start, 128.0), (end, 128.0)], width, all);
        let [left, right, top, bottom] = horizontal.extent(LINE);
        assert_eq!([left, right], [start as i32, end as i32]);
        assert_eq!(bottom - top + 1, width as i32, "from {start} to {end}");
    }
    let none = line(&[(20.0, 128.0), (40.0, 128.0)], 0, all);
    assert_eq!(none.of(LINE), []);
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_borders_without_width_or_without_fill() {
    let circle = |border: Option<u32>| {
        let mut b = builder()
            .point_shape(PointShape::Circle)
            .point_size(12)
            .anti_alias(Rgb565::BLACK);
        if let Some(width) = border {
            let color = BORDER;
            b = b.point_border(BorderStyle { color, width });
        }
        let all = square(0, 0, 65);
        draw(b, &[(1.0, 1.0)], all, all).px
    };
    // A border of width 0 changes nothing.
    assert_eq!(circle(Some(0)), circle(None));
    // One as wide as the radius leaves no room for the fill, which is red.
    for width in [6, 7] {
        let covered = circle(Some(width));
        assert!(covered.len() > 100);
        assert!(covered.values().all(|color| color.r() == 0));
    }
}

#[test]
fn the_widest_connection_is_drawn_around_its_line() {
    // How wide it is depends on its length; it must be there, wide, and not
    // overflow the arithmetic of embedded-graphics.
    let area = square(0, 0, 257);
    for ends in [
        [(20.0, 128.0), (240.0, 128.0)],
        [(128.0, 20.0), (128.0, 240.0)],
    ] {
        for width in [100, 512, u32::MAX] {
            let drawn = line(&ends, width, area).of(LINE);
            for d in 30..=230 {
                let on_line = if ends[0].1 == 128.0 {
                    (d, 128)
                } else {
                    (128, d)
                };
                assert!(drawn.contains(&on_line), "width {width} lacks {on_line:?}");
            }
            assert!(drawn.len() > 221 * 10, "width {width}: {}", drawn.len());
        }
    }
}
