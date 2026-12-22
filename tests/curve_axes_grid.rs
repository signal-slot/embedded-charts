//! `CurveChart` draws its configured axes, grid and marker shapes.
//!
//! The reference is `LineChart`: drawn over the points
//! `CurveInterpolator::interpolate` returns, with the same axes, grid and
//! margins, it must give the same pixels as the curve chart. That holds for
//! every math backend, so no golden hashes are needed.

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

const W: usize = 96;
const H: usize = 80;

const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const MARKER: Rgb565 = Rgb565::new(0, 63, 0);

const KINDS: [InterpolationType; 4] = [
    InterpolationType::Linear,
    InterpolationType::CubicSpline,
    InterpolationType::CatmullRom,
    InterpolationType::Bezier,
];
const SHAPES: [MarkerShape; 4] = [
    MarkerShape::Circle,
    MarkerShape::Square,
    MarkerShape::Diamond,
    MarkerShape::Triangle,
];

/// Catmull-Rom leaves the 0..=10 range of these points on both sides.
const OVERSHOOT: [(f32, f32); 6] = [
    (0.0, 5.0),
    (1.0, 10.0),
    (2.0, 10.0),
    (3.0, 0.0),
    (4.0, 0.0),
    (5.0, 5.0),
];

#[derive(Clone, PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Fb(vec![UNTOUCHED; W * H])
    }
    fn pixels_of(&self, color: Rgb565) -> Vec<Point> {
        (0..W * H)
            .filter(|&i| self.0[i] == color)
            .map(|i| Point::new((i % W) as i32, (i / W) as i32))
            .collect()
    }
    /// Number of pixels that differ; keeps failure messages short.
    fn diff(&self, other: &Fb) -> usize {
        self.0.iter().zip(&other.0).filter(|(a, b)| a != b).count()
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
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.0[p.y as usize * W + p.x as usize] = c;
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

fn draw<T>(chart: &T, points: &[(f32, f32)], config: &ChartConfig<Rgb565>) -> Fb
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut fb = Fb::new();
    let viewport = Rectangle::new(Point::zero(), fb.size());
    chart
        .draw(&series(points), config, viewport, &mut fb)
        .unwrap();
    fb
}

/// Draw the curve with the configuration it was built with.
fn draw_curve(builder: CurveChartBuilder<Rgb565>, points: &[(f32, f32)]) -> Fb {
    let chart = builder.build().unwrap();
    draw(&chart, points, chart.config())
}

/// Draw a line chart with the configuration it was built with.
fn draw_line(builder: LineChartBuilder<Rgb565>, points: &[(f32, f32)]) -> Fb {
    let chart = builder.build().unwrap();
    draw(&chart, points, chart.config())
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

fn curve(kind: InterpolationType) -> CurveChartBuilder<Rgb565> {
    CurveChart::builder()
        .line_color(LINE)
        .interpolation_type(kind)
        .subdivisions(8)
}

fn line() -> LineChartBuilder<Rgb565> {
    LineChart::builder().line_color(LINE)
}

fn x_axis() -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(-1.0, 9.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn y_axis() -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(-10.0, 50.0, AxisOrientation::Vertical, AxisPosition::Left)
}

/// Only the range of `axis`: nothing of the axis itself is drawn.
fn hidden(axis: LinearAxis<f32, Rgb565>) -> LinearAxis<f32, Rgb565> {
    axis.show_line(false)
        .show_ticks(false)
        .show_labels(false)
        .show_grid(false)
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

fn marker(shape: MarkerShape, size: u32) -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape,
        size,
        color: MARKER,
        visible: true,
    }
}

// ---------------------------------------------------------- axes and grid

#[test]
fn x_axis_changes_the_curve_like_a_line_chart() {
    for kind in KINDS {
        let with = draw_curve(curve(kind).with_x_axis(x_axis()), &OVERSHOOT);
        let without = draw_curve(curve(kind), &OVERSHOOT);
        assert_ne!(with.diff(&without), 0, "{kind:?}: x axis changes nothing");
        let reference = draw_line(
            line().with_x_axis(x_axis()),
            &interpolated(kind, &OVERSHOOT),
        );
        assert_eq!(with.diff(&reference), 0, "{kind:?}: differs from LineChart");
    }
}

#[test]
fn y_axis_changes_the_curve_like_a_line_chart() {
    for kind in KINDS {
        let with = draw_curve(curve(kind).with_y_axis(y_axis()), &OVERSHOOT);
        let without = draw_curve(curve(kind), &OVERSHOOT);
        assert_ne!(with.diff(&without), 0, "{kind:?}: y axis changes nothing");
        let reference = draw_line(
            line().with_y_axis(y_axis()),
            &interpolated(kind, &OVERSHOOT),
        );
        assert_eq!(with.diff(&reference), 0, "{kind:?}: differs from LineChart");
    }
}

#[test]
fn grid_changes_the_curve_like_a_line_chart() {
    for kind in KINDS {
        let with = draw_curve(curve(kind).with_grid(grid()), &OVERSHOOT);
        let without = draw_curve(curve(kind), &OVERSHOOT);
        assert_ne!(with.diff(&without), 0, "{kind:?}: grid changes nothing");
        let reference = draw_line(line().with_grid(grid()), &interpolated(kind, &OVERSHOOT));
        assert_eq!(with.diff(&reference), 0, "{kind:?}: differs from LineChart");
    }
}

/// Everything at once, with a fill, a background and uneven margins.
#[test]
fn axes_grid_fill_and_margins_match_a_line_chart() {
    let margins = Margins::new(4, 6, 14, 20);
    let fill = Rgb565::new(0, 0, 31);
    for kind in KINDS {
        let actual = draw_curve(
            curve(kind)
                .line_width(2)
                .fill_area(fill)
                .background_color(Rgb565::WHITE)
                .margins(margins)
                .with_grid(grid())
                .with_x_axis(x_axis())
                .with_y_axis(y_axis()),
            &OVERSHOOT,
        );
        let reference = draw_line(
            line()
                .line_width(2)
                .fill_area(fill)
                .background_color(Rgb565::WHITE)
                .margins(margins)
                .with_grid(grid())
                .with_x_axis(x_axis())
                .with_y_axis(y_axis()),
            &interpolated(kind, &OVERSHOOT),
        );
        assert_eq!(actual.diff(&reference), 0, "{kind:?}");
    }
}

/// A flat curve at 25 sits where the axis range puts 25, not in the middle
/// of its own bounds.
#[test]
fn curve_is_scaled_to_the_axis_range() {
    let flat = [(0.0, 25.0), (1.0, 25.0), (2.0, 25.0)];
    // Plot area with the default margins: rows 10..=69, columns 10..=85.
    for (max, row) in [(50.0f32, 40), (100.0, 55), (25.0, 10)] {
        let axis = LinearAxis::new(0.0, max, AxisOrientation::Vertical, AxisPosition::Left);
        let fb = draw_curve(
            curve(InterpolationType::Linear).with_y_axis(hidden(axis)),
            &flat,
        );
        let line = fb.pixels_of(LINE);
        assert!(!line.is_empty());
        for p in line {
            assert!((p.y - row).abs() <= 1, "0..{max}: row {} not {row}", p.y);
        }
    }
    // x 0..=2 on an axis of 0..=4 covers the left half only.
    let axis = LinearAxis::new(0.0, 4.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
    let fb = draw_curve(
        curve(InterpolationType::Linear).with_x_axis(hidden(axis)),
        &flat,
    );
    let last = fb.pixels_of(LINE).iter().map(|p| p.x).max().unwrap();
    assert!((last - 47).abs() <= 1, "last column {last}");
}

/// The single-point path and the curve use the same axis range.
#[test]
fn single_point_uses_the_axis_like_a_line_chart() {
    let actual = draw_curve(
        curve(InterpolationType::CubicSpline)
            .with_y_axis(y_axis())
            .with_markers(marker(MarkerShape::Square, 5)),
        &[(1.0, 20.0)],
    );
    let reference = draw_line(
        line()
            .with_y_axis(y_axis())
            .with_markers(marker(MarkerShape::Square, 5)),
        &[(1.0, 20.0)],
    );
    assert_eq!(actual.diff(&reference), 0);
}

// ---------------------------------------------------------------- markers

#[test]
fn marker_shapes_draw_differently() {
    let frames = SHAPES.map(|shape| {
        draw_curve(
            curve(InterpolationType::CatmullRom).with_markers(marker(shape, 9)),
            &OVERSHOOT,
        )
    });
    for i in 0..frames.len() {
        for j in 0..i {
            assert_ne!(
                frames[i].diff(&frames[j]),
                0,
                "{:?} and {:?} look the same",
                SHAPES[i],
                SHAPES[j]
            );
        }
    }
}

/// With the ranges fixed by axes, both charts put the markers at the same
/// places, so the marker pixels must be the same for every shape and size.
#[test]
fn markers_match_a_line_chart() {
    for shape in SHAPES {
        for size in [1, 4, 7, 10] {
            let actual = draw_curve(
                curve(InterpolationType::CatmullRom)
                    .with_x_axis(hidden(x_axis()))
                    .with_y_axis(hidden(y_axis()))
                    .with_markers(marker(shape, size)),
                &OVERSHOOT,
            );
            let reference = draw_line(
                line()
                    .with_x_axis(hidden(x_axis()))
                    .with_y_axis(hidden(y_axis()))
                    .with_markers(marker(shape, size)),
                &OVERSHOOT,
            );
            assert_eq!(
                actual.pixels_of(MARKER),
                reference.pixels_of(MARKER),
                "{shape:?}, size {size}"
            );
        }
    }
}

/// One-pixel markers must replace pixels of the curve, one per data point,
/// also when the curve overshoots the data or the margins are not the default.
#[test]
fn markers_lie_on_the_curve() {
    for margins in [Margins::default(), Margins::new(3, 5, 16, 22)] {
        for kind in KINDS {
            for axes in [false, true] {
                let base = || {
                    let builder = curve(kind).margins(margins);
                    if axes {
                        builder
                            .with_x_axis(hidden(x_axis()))
                            .with_y_axis(hidden(y_axis()))
                    } else {
                        builder
                    }
                };
                let plain = draw_curve(base(), &OVERSHOOT);
                let marked = draw_curve(
                    base().with_markers(marker(MarkerShape::Circle, 1)),
                    &OVERSHOOT,
                );
                let markers = marked.pixels_of(MARKER);
                assert_eq!(markers.len(), OVERSHOOT.len(), "{kind:?}, axes {axes}");
                let line = plain.pixels_of(LINE);
                for p in markers {
                    assert!(
                        line.contains(&p),
                        "{kind:?}, axes {axes}, margins {margins:?}: marker {p:?} off the curve"
                    );
                }
            }
        }
    }
}

#[test]
fn invisible_markers_draw_nothing() {
    let hidden_marker = MarkerStyle {
        visible: false,
        ..marker(MarkerShape::Square, 9)
    };
    let with = draw_curve(
        curve(InterpolationType::CatmullRom).with_markers(hidden_marker),
        &OVERSHOOT,
    );
    let without = draw_curve(curve(InterpolationType::CatmullRom), &OVERSHOOT);
    assert_eq!(with.diff(&without), 0);
}

// ------------------------------------------------------------- unchanged

/// Without axes, grid or markers the curve is the line chart over the
/// interpolated points, as it always was.
#[test]
fn plain_curve_is_unchanged() {
    for kind in KINDS {
        let actual = draw_curve(curve(kind).line_width(2), &OVERSHOOT);
        let reference = draw_line(line().line_width(2), &interpolated(kind, &OVERSHOOT));
        assert_eq!(actual.diff(&reference), 0, "{kind:?}");
    }
}

// ---------------------------------------------------------- anti-aliasing

#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_alias_style_is_used() {
    use embedded_charts::render::aa::AntiAlias;

    for kind in KINDS {
        let mut chart = curve(kind).line_width(2).build().unwrap();
        let hard = draw(&chart, &OVERSHOOT, chart.config());
        let mut style = chart.style().clone();
        style.anti_alias = Some(AntiAlias::over(UNTOUCHED));
        chart.set_style(style);
        let smooth = draw(&chart, &OVERSHOOT, chart.config());
        assert_ne!(hard.diff(&smooth), 0, "{kind:?}: anti_alias is dropped");

        let reference = draw_line(
            line().line_width(2).anti_alias(UNTOUCHED),
            &interpolated(kind, &OVERSHOOT),
        );
        assert_eq!(smooth.diff(&reference), 0, "{kind:?}");
    }
}
