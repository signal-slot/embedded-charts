//! `LineChart` draws nothing outside the viewport passed to `draw`.
//!
//! The target is larger than the viewport on every side and keeps the pixels
//! inside and outside it apart. Every draw path is surveyed: straight and
//! smoothed lines, wide strokes, markers, area fill, single points, gaps,
//! anti-aliasing and `AnimatedLineChart`.

#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use std::collections::BTreeMap;

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartBuilder, Margins},
        LineChart, LineChartBuilder, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
    grid::{GridContainer, GridSpacing, GridSystem, LinearGrid},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// How far the target reaches beyond the viewport on every side.
const BORDER: u32 = 200;

const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const MARKER: Rgb565 = Rgb565::new(0, 63, 0);
const FILL: Rgb565 = Rgb565::new(0, 0, 31);

/// Points on all four edges of the data range.
const EDGES: [(f32, f32); 6] = [
    (0.0, 5.0),
    (1.0, 10.0),
    (2.0, 10.0),
    (3.0, 0.0),
    (4.0, 0.0),
    (5.0, 5.0),
];
/// Leaves the 0..=5 by 0..=10 range of the axes on all sides.
const BEYOND: [(f32, f32); 5] = [
    (-2.0, 5.0),
    (1.0, 30.0),
    (2.0, -20.0),
    (4.0, 5.0),
    (9.0, 12.0),
];
const GAPS: [(f32, f32); 6] = [
    (0.0, 10.0),
    (1.0, 0.0),
    (2.0, f32::NAN),
    (3.0, 10.0),
    (4.0, f32::NAN),
    (5.0, 0.0),
];
const SINGLE: [(f32, f32); 1] = [(0.0, 10.0)];

const DATA: [&[(f32, f32)]; 4] = [&EDGES, &BEYOND, &GAPS, &SINGLE];

#[derive(Debug, Clone, Copy)]
enum Path {
    Plain,
    Wide,
    Markers(MarkerShape),
    Fill,
    Smooth,
    SmoothFill,
    #[cfg(feature = "anti-aliasing")]
    AntiAliased,
    #[cfg(feature = "anti-aliasing")]
    AntiAliasedFill,
    #[cfg(feature = "anti-aliasing")]
    AntiAliasedSmooth,
    #[cfg(feature = "anti-aliasing")]
    AntiAliasedSmoothFill,
}

const PATHS: &[Path] = &[
    Path::Plain,
    Path::Wide,
    Path::Markers(MarkerShape::Circle),
    Path::Markers(MarkerShape::Square),
    Path::Markers(MarkerShape::Diamond),
    Path::Markers(MarkerShape::Triangle),
    Path::Fill,
    Path::Smooth,
    Path::SmoothFill,
    #[cfg(feature = "anti-aliasing")]
    Path::AntiAliased,
    #[cfg(feature = "anti-aliasing")]
    Path::AntiAliasedFill,
    #[cfg(feature = "anti-aliasing")]
    Path::AntiAliasedSmooth,
    #[cfg(feature = "anti-aliasing")]
    Path::AntiAliasedSmoothFill,
];

#[derive(Debug, Clone, Copy)]
enum Axes {
    None,
    Bottom,
    Left,
    BottomLeft,
    TopRight,
}

const AXES: [Axes; 5] = [
    Axes::None,
    Axes::Bottom,
    Axes::Left,
    Axes::BottomLeft,
    Axes::TopRight,
];

struct Recorder {
    viewport: Rectangle,
    bounds: Rectangle,
    inside: BTreeMap<(i32, i32), u16>,
    outside: Vec<Point>,
}

impl Recorder {
    fn new(viewport: Rectangle) -> Self {
        let border = Point::new(BORDER as i32, BORDER as i32);
        let bounds = Rectangle::new(
            viewport.top_left - border,
            viewport.size + Size::new(2 * BORDER, 2 * BORDER),
        );
        Self::with_bounds(viewport, bounds)
    }

    fn with_bounds(viewport: Rectangle, bounds: Rectangle) -> Self {
        Recorder {
            viewport,
            bounds,
            inside: BTreeMap::new(),
            outside: Vec::new(),
        }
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
        for Pixel(p, c) in pixels {
            if self.viewport.contains(p) {
                self.inside.insert((p.x, p.y), c.into_storage());
            } else {
                self.outside.push(p);
            }
        }
        Ok(())
    }
}

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for &(x, y) in points {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

fn x_axis(position: AxisPosition) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 5.0, AxisOrientation::Horizontal, position)
}

fn y_axis(position: AxisPosition) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 10.0, AxisOrientation::Vertical, position)
}

fn grid() -> GridSystem<Rgb565> {
    let mut grid = GridSystem::new();
    grid.set_horizontal_grid(GridContainer::Linear(LinearGrid::horizontal(
        GridSpacing::Pixels(12),
    )));
    grid.set_vertical_grid(GridContainer::Linear(LinearGrid::vertical(
        GridSpacing::Pixels(14),
    )));
    grid
}

fn marker(shape: MarkerShape) -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape,
        size: 8,
        color: MARKER,
        visible: true,
    }
}

fn line(path: Path, margin: u32, axes: Axes) -> LineChart<Rgb565> {
    let builder = LineChart::builder()
        .line_color(LINE)
        .margins(Margins::all(margin))
        .with_grid(grid());
    let builder: LineChartBuilder<Rgb565> = match axes {
        Axes::None => builder,
        Axes::Bottom => builder.with_x_axis(x_axis(AxisPosition::Bottom)),
        Axes::Left => builder.with_y_axis(y_axis(AxisPosition::Left)),
        Axes::BottomLeft => builder
            .with_x_axis(x_axis(AxisPosition::Bottom))
            .with_y_axis(y_axis(AxisPosition::Left)),
        Axes::TopRight => builder
            .with_x_axis(x_axis(AxisPosition::Top))
            .with_y_axis(y_axis(AxisPosition::Right)),
    };
    match path {
        Path::Plain => builder,
        Path::Wide => builder.line_width(10),
        Path::Markers(shape) => builder.with_markers(marker(shape)),
        Path::Fill => builder.fill_area(FILL).line_width(3),
        Path::Smooth => builder.smooth(true).line_width(5),
        Path::SmoothFill => builder.smooth(true).fill_area(FILL),
        #[cfg(feature = "anti-aliasing")]
        Path::AntiAliased => builder.anti_alias(Rgb565::BLACK).line_width(5),
        #[cfg(feature = "anti-aliasing")]
        Path::AntiAliasedFill => builder
            .anti_alias(Rgb565::BLACK)
            .fill_area(FILL)
            .line_width(3),
        #[cfg(feature = "anti-aliasing")]
        Path::AntiAliasedSmooth => builder.anti_alias(Rgb565::BLACK).smooth(true).line_width(5),
        #[cfg(feature = "anti-aliasing")]
        Path::AntiAliasedSmoothFill => builder
            .anti_alias(Rgb565::BLACK)
            .smooth(true)
            .fill_area(FILL)
            .line_width(3),
    }
    .build()
    .unwrap()
}

fn draw(path: Path, points: &[(f32, f32)], margin: u32, axes: Axes, fb: &mut Recorder) {
    let chart = line(path, margin, axes);
    chart
        .draw(&series(points), chart.config(), fb.viewport, fb)
        .unwrap();
}

const VIEWPORTS: [(Point, Size); 3] = [
    (Point::new(0, 0), Size::new(320, 240)),
    (Point::new(37, 23), Size::new(80, 60)),
    (Point::new(-30, -20), Size::new(80, 60)),
];

/// Draw every viewport, margin, axis choice and data set with `path` and fail
/// if any of them leaves its viewport.
fn assert_nothing_outside(path: Path) {
    let mut failures = Vec::new();
    let mut cases = 0;
    for (top_left, size) in VIEWPORTS {
        let viewport = Rectangle::new(top_left, size);
        for margin in [0, 10, 25] {
            for axes in AXES {
                for (index, points) in DATA.iter().enumerate() {
                    cases += 1;
                    let mut fb = Recorder::new(viewport);
                    draw(path, points, margin, axes, &mut fb);
                    assert!(!fb.inside.is_empty(), "{viewport:?}: nothing drawn");
                    if !fb.outside.is_empty() {
                        failures.push(format!(
                            "{viewport:?} margin {margin} {axes:?} data {index}: {} pixels, first {:?}",
                            fb.outside.len(),
                            fb.outside[0]
                        ));
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{path:?}: {} of {cases} draws left the viewport, for example {:#?}",
        failures.len(),
        &failures[..failures.len().min(8)]
    );
}

#[test]
fn every_draw_path_stays_inside_the_viewport() {
    for &path in PATHS {
        assert_nothing_outside(path);
    }
}

#[cfg(feature = "animations")]
#[test]
fn animated_draws_stay_inside_the_viewport() {
    use embedded_charts::chart::{traits::AnimatedChart, AnimatedLineChart};

    let viewport = Rectangle::new(Point::new(37, 23), Size::new(80, 60));
    for &path in PATHS {
        let mut chart = AnimatedLineChart::new();
        *chart.base_chart_mut() = line(path, 0, Axes::BottomLeft);
        let config = chart.base_chart().config().clone();

        let mut fb = Recorder::new(viewport);
        chart
            .draw_animated(&series(&EDGES), &config, viewport, &mut fb, 50)
            .unwrap();
        assert!(!fb.inside.is_empty() && fb.outside.is_empty(), "{path:?}");

        chart.set_animated_data(Some(series(&BEYOND)));
        let mut fb = Recorder::new(viewport);
        chart
            .draw(&series(&EDGES), &config, viewport, &mut fb)
            .unwrap();
        assert!(!fb.inside.is_empty() && fb.outside.is_empty(), "{path:?}");
    }
}

#[test]
fn viewports_at_the_coordinate_limit_stay_inside() {
    const LIMIT: i32 = 1 << 20;
    let size = Size::new(80, 60);
    for top_left in [
        Point::new(-LIMIT, -LIMIT),
        Point::new(LIMIT - 80, LIMIT - 60),
    ] {
        let viewport = Rectangle::new(top_left, size);
        for &path in PATHS {
            for points in DATA {
                let mut fb = Recorder::new(viewport);
                draw(path, points, 0, Axes::BottomLeft, &mut fb);
                assert!(!fb.inside.is_empty(), "{path:?}: nothing drawn");
                assert!(fb.outside.is_empty(), "{path:?} at {top_left:?}");
            }
        }
    }
}

#[test]
fn viewports_at_the_i32_limits_draw_nothing() {
    let size = Size::new(80, 60);
    let viewports = [
        Rectangle::new(Point::new(i32::MIN, i32::MIN), size),
        Rectangle::new(Point::new(i32::MAX - 79, i32::MAX - 59), size),
        Rectangle::new(Point::new(i32::MAX, i32::MAX), size),
        Rectangle::new(Point::new(i32::MIN, 0), size),
        Rectangle::new(Point::new(0, i32::MAX), size),
        Rectangle::new(Point::zero(), Size::new(u32::MAX, u32::MAX)),
        Rectangle::new(
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
        ),
    ];
    let screen = Rectangle::new(Point::zero(), Size::new(320, 240));
    for viewport in viewports {
        for axes in AXES {
            for &path in PATHS {
                for points in DATA {
                    let mut fb = Recorder::with_bounds(viewport, screen);
                    draw(path, points, 10, axes, &mut fb);
                    assert!(
                        fb.inside.is_empty() && fb.outside.is_empty(),
                        "{viewport:?} {axes:?} {path:?}: drew pixels"
                    );
                }
            }
        }
    }
}
