//! `CurveChart` draws nothing outside the viewport passed to `draw`.
//!
//! The target is larger than the viewport on every side and keeps the pixels
//! inside and outside it apart. The inside is compared with `LineChart` over
//! the points `CurveInterpolator::interpolate` returns, which holds for every
//! math backend, so no golden hashes are needed.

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
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        CurveChart, CurveChartBuilder, LineChart, LineChartBuilder, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
    grid::{GridContainer, GridSpacing, GridSystem, LinearGrid},
    math::interpolation::{CurveInterpolator, InterpolationConfig, InterpolationType},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// How far the target reaches beyond the viewport on every side.
const BORDER: u32 = 200;

const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const MARKER: Rgb565 = Rgb565::new(0, 63, 0);

const KINDS: [InterpolationType; 4] = [
    InterpolationType::Linear,
    InterpolationType::CubicSpline,
    InterpolationType::CatmullRom,
    InterpolationType::Bezier,
];

/// Cubic spline and Catmull-Rom leave the 0..=10 range on both sides.
const OVERSHOOT: [(f32, f32); 6] = [
    (0.0, 5.0),
    (1.0, 10.0),
    (2.0, 10.0),
    (3.0, 0.0),
    (4.0, 0.0),
    (5.0, 5.0),
];
const SINGLE: [(f32, f32); 1] = [(0.0, 10.0)];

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

fn draw<T>(chart: &T, points: &[(f32, f32)], config: &ChartConfig<Rgb565>, fb: &mut Recorder)
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    chart
        .draw(&series(points), config, fb.viewport, fb)
        .unwrap();
}

/// The points the curve chart draws its line through.
fn interpolated(kind: InterpolationType, points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let config = InterpolationConfig::new(kind).with_subdivisions(8);
    CurveInterpolator::interpolate(series(points).as_slice(), &config)
        .unwrap()
        .iter()
        .map(|p| (p.x, p.y))
        .collect()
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

fn curve(kind: InterpolationType, margin: u32, axes: Axes) -> CurveChartBuilder<Rgb565> {
    let builder = CurveChart::builder()
        .line_color(LINE)
        .interpolation_type(kind)
        .subdivisions(8)
        .margins(Margins::all(margin))
        .with_grid(grid());
    match axes {
        Axes::None => builder,
        Axes::Bottom => builder.with_x_axis(x_axis(AxisPosition::Bottom)),
        Axes::Left => builder.with_y_axis(y_axis(AxisPosition::Left)),
        Axes::BottomLeft => builder
            .with_x_axis(x_axis(AxisPosition::Bottom))
            .with_y_axis(y_axis(AxisPosition::Left)),
        Axes::TopRight => builder
            .with_x_axis(x_axis(AxisPosition::Top))
            .with_y_axis(y_axis(AxisPosition::Right)),
    }
}

fn line(margin: u32, axes: Axes) -> LineChartBuilder<Rgb565> {
    let builder = LineChart::builder()
        .line_color(LINE)
        .margins(Margins::all(margin))
        .with_grid(grid());
    match axes {
        Axes::None => builder,
        Axes::Bottom => builder.with_x_axis(x_axis(AxisPosition::Bottom)),
        Axes::Left => builder.with_y_axis(y_axis(AxisPosition::Left)),
        Axes::BottomLeft => builder
            .with_x_axis(x_axis(AxisPosition::Bottom))
            .with_y_axis(y_axis(AxisPosition::Left)),
        Axes::TopRight => builder
            .with_x_axis(x_axis(AxisPosition::Top))
            .with_y_axis(y_axis(AxisPosition::Right)),
    }
}

fn marker() -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape: MarkerShape::Square,
        size: 8,
        color: MARKER,
        visible: true,
    }
}

/// Every viewport, margin, axis choice and interpolation type of the survey.
fn surveyed() -> impl Iterator<Item = (Rectangle, u32, Axes, InterpolationType)> {
    let viewports = [
        Rectangle::new(Point::new(0, 0), Size::new(320, 240)),
        Rectangle::new(Point::new(37, 23), Size::new(80, 60)),
        Rectangle::new(Point::new(-30, -20), Size::new(80, 60)),
    ];
    viewports.into_iter().flat_map(|viewport| {
        [0, 10, 25].into_iter().flat_map(move |margin| {
            AXES.into_iter().flat_map(move |axes| {
                KINDS
                    .into_iter()
                    .map(move |kind| (viewport, margin, axes, kind))
            })
        })
    })
}

/// Draw every surveyed case and fail if any of them leaves its viewport.
fn assert_nothing_outside(points: &[(f32, f32)]) {
    let mut failures = Vec::new();
    let mut cases = 0;
    for (viewport, margin, axes, kind) in surveyed() {
        cases += 1;
        let chart = curve(kind, margin, axes)
            .with_markers(marker())
            .build()
            .unwrap();
        let mut fb = Recorder::new(viewport);
        draw(&chart, points, chart.config(), &mut fb);
        assert!(!fb.inside.is_empty(), "{viewport:?}: nothing drawn");
        if !fb.outside.is_empty() {
            failures.push(format!(
                "{viewport:?} margin {margin} {axes:?} {kind:?}: {} pixels, first {:?}",
                fb.outside.len(),
                fb.outside[0]
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {cases} draws left the viewport, for example {:#?}",
        failures.len(),
        &failures[..failures.len().min(8)]
    );
}

#[test]
fn curve_draws_nothing_outside_the_viewport() {
    assert_nothing_outside(&OVERSHOOT);
}

#[test]
fn single_point_draws_nothing_outside_the_viewport() {
    assert_nothing_outside(&SINGLE);
}

#[test]
fn inside_the_viewport_the_curve_is_the_line_through_the_interpolated_points() {
    for (viewport, margin, axes, kind) in surveyed() {
        let chart = curve(kind, margin, axes).build().unwrap();
        let mut actual = Recorder::new(viewport);
        draw(&chart, &OVERSHOOT, chart.config(), &mut actual);

        let chart = line(margin, axes).build().unwrap();
        let mut expected = Recorder::new(viewport);
        // Without axes the grid still makes both charts use these margins.
        draw(
            &chart,
            &interpolated(kind, &OVERSHOOT),
            chart.config(),
            &mut expected,
        );

        let differing = actual
            .inside
            .iter()
            .filter(|(p, c)| expected.inside.get(p) != Some(c))
            .count();
        assert!(
            actual.inside == expected.inside,
            "{viewport:?} margin {margin} {axes:?} {kind:?}: {differing} of {} pixels differ, {} expected",
            actual.inside.len(),
            expected.inside.len()
        );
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
            for kind in KINDS {
                for points in [&OVERSHOOT[..], &SINGLE[..]] {
                    let chart = curve(kind, 10, axes)
                        .with_markers(marker())
                        .build()
                        .unwrap();
                    let mut fb = Recorder::with_bounds(viewport, screen);
                    draw(&chart, points, chart.config(), &mut fb);
                    assert!(
                        fb.inside.is_empty() && fb.outside.is_empty(),
                        "{viewport:?} {axes:?} {kind:?}: drew pixels"
                    );
                }
            }
        }
    }
}
