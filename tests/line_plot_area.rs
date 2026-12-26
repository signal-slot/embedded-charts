//! `LineChart` places its data in the same plot area as its axes and grid: the
//! one the config passed to `draw` describes, whatever config the chart stores.
//!
//! The reference is the same chart storing the config it is drawn with, so no
//! golden hashes are needed and every math backend is covered.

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
        CurveChart, LineChart, LineChartBuilder, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
    grid::{GridContainer, GridSpacing, GridSystem, LinearGrid},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 96;
const H: usize = 80;

const BACKGROUND: Rgb565 = Rgb565::new(0, 0, 0);
const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const FILL: Rgb565 = Rgb565::new(0, 0, 31);
const MARKER: Rgb565 = Rgb565::new(0, 63, 0);

const POINTS: [(f32, f32); 5] = [(1.0, 2.0), (2.5, 7.5), (5.0, 4.0), (7.5, 9.0), (9.0, 3.0)];

/// Margins the chart stores; none of the tests passes these to `draw`.
const STORED: Margins = Margins::new(10, 10, 10, 10);
/// Margins passed to `draw`: a 61x61 plot area at (21, 4).
const PASSED: Margins = Margins::new(4, 14, 15, 21);

#[derive(Clone, PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Fb(vec![BACKGROUND; W * H])
    }
    fn pixels(&self, wanted: impl Fn(Rgb565) -> bool) -> Vec<Point> {
        (0..W * H)
            .filter(|&i| wanted(self.0[i]))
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

fn config(margins: Margins) -> ChartConfig<Rgb565> {
    ChartConfig {
        margins,
        background_color: Some(BACKGROUND),
        ..ChartConfig::default()
    }
}

fn draw<T>(chart: &T, points: &[(f32, f32)], margins: Margins) -> Fb
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let mut fb = Fb::new();
    let viewport = Rectangle::new(Point::zero(), fb.size());
    chart
        .draw(&series(points), &config(margins), viewport, &mut fb)
        .unwrap();
    fb
}

fn axis(min: f32, max: f32, orientation: AxisOrientation) -> LinearAxis<f32, Rgb565> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    LinearAxis::new(min, max, orientation, position)
}

fn with_axes(builder: LineChartBuilder<Rgb565>, min: f32, max: f32) -> LineChartBuilder<Rgb565> {
    builder
        .with_x_axis(axis(min, max, AxisOrientation::Horizontal))
        .with_y_axis(axis(min, max, AxisOrientation::Vertical))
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

fn marker(size: u32) -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape: MarkerShape::Square,
        size,
        color: MARKER,
        visible: true,
    }
}

type Style = fn(LineChartBuilder<Rgb565>) -> LineChartBuilder<Rgb565>;

/// Line, fill, markers, smoothing and anti-aliasing.
fn styles() -> Vec<(&'static str, Style)> {
    // Without `anti-aliasing` nothing is added to the list.
    #[cfg_attr(not(feature = "anti-aliasing"), allow(unused_mut))]
    let mut styles: Vec<(&'static str, Style)> = vec![
        ("plain", |b| b),
        ("thick", |b| b.line_width(3)),
        ("fill", |b| b.fill_area(FILL)),
        ("markers", |b| b.with_markers(marker(5))),
        ("smooth fill", |b| b.smooth(true).fill_area(FILL)),
    ];
    #[cfg(feature = "anti-aliasing")]
    styles.extend([
        ("aa", (|b| b.anti_alias(BACKGROUND)) as Style),
        ("aa fill markers", |b| {
            b.anti_alias(BACKGROUND)
                .fill_area(FILL)
                .with_markers(marker(5))
        }),
        ("aa smooth fill", |b| {
            b.anti_alias(BACKGROUND).smooth(true).fill_area(FILL)
        }),
    ]);
    styles
}

fn builder(style: Style, axes: bool, margins: Margins) -> LineChartBuilder<Rgb565> {
    let builder = style(LineChart::builder().line_color(LINE)).margins(margins);
    if axes {
        with_axes(builder, 0.0, 10.0).with_grid(grid())
    } else {
        builder
    }
}

// ---------------------------------------------------------- margins

#[test]
fn data_fills_the_plot_area_of_the_passed_config() {
    let chart = with_axes(LineChart::builder().line_color(LINE), 0.0, 10.0)
        .with_markers(marker(1))
        .margins(STORED)
        .build()
        .unwrap();
    let fb = draw(&chart, &[(2.5, 2.5), (7.5, 7.5)], PASSED);
    assert_eq!(
        fb.pixels(|c| c == MARKER),
        [Point::new(66, 19), Point::new(36, 49)]
    );
}

#[test]
fn stored_margins_do_not_change_the_picture() {
    let mut wrong = Vec::new();
    for (name, style) in styles() {
        for axes in [false, true] {
            let same = builder(style, axes, PASSED).build().unwrap();
            let other = builder(style, axes, STORED).build().unwrap();
            let diff = draw(&other, &POINTS, PASSED).diff(&draw(&same, &POINTS, PASSED));
            if diff != 0 {
                wrong.push((name, axes, diff));
            }
        }
    }
    assert!(wrong.is_empty(), "(style, axes, pixels): {wrong:?}");
}

/// Stored margins that leave no plot area do not stop the chart being drawn.
#[test]
fn empty_plot_check_uses_the_passed_config() {
    let same = builder(|b| b, false, PASSED).build().unwrap();
    let empty = builder(|b| b, false, Margins::all(200)).build().unwrap();
    let fb = draw(&empty, &POINTS, PASSED);
    assert!(!fb.pixels(|c| c == LINE).is_empty());
    assert_eq!(fb.diff(&draw(&same, &POINTS, PASSED)), 0);
}

/// A curve with axes draws through the same code, so follows the same rule.
#[test]
fn curve_with_axes_uses_the_passed_margins() {
    let curve = |margins| {
        CurveChart::builder()
            .line_color(LINE)
            .with_markers(marker(5))
            .with_x_axis(axis(0.0, 10.0, AxisOrientation::Horizontal))
            .with_y_axis(axis(0.0, 10.0, AxisOrientation::Vertical))
            .margins(margins)
            .build()
            .unwrap()
    };
    let diff = draw(&curve(STORED), &POINTS, PASSED).diff(&draw(&curve(PASSED), &POINTS, PASSED));
    assert_eq!(diff, 0);
}

// ---------------------------------------------------------- wide ranges

/// Anti-aliased and plain line stay together on a range wider than `I16F16`
/// holds. `anti-aliasing` implies `floating-point`, so this is the only
/// `Number` type the anti-aliased path can be built with.
#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_line_follows_the_plain_line_over_a_wide_range() {
    const POINTS: [(f32, f32); 4] = [
        (-30000.0, -30000.0),
        (-10000.0, 20000.0),
        (15000.0, -5000.0),
        (30000.0, 30000.0),
    ];
    // The line color, blended or not; the axes are not drawn in it.
    let red = |c: Rgb565| c.r() > 0 && c.g() == 0 && c.b() == 0;
    for axes in [false, true] {
        let line = |style: Style| {
            let builder = style(LineChart::builder().line_color(LINE));
            let builder = if axes {
                with_axes(builder, -30000.0, 30000.0)
            } else {
                builder
            };
            draw(&builder.build().unwrap(), &POINTS, PASSED).pixels(red)
        };
        let plain = line(|b| b);
        let smooth = line(|b| b.anti_alias(BACKGROUND));
        assert!(plain.len() > 100 && smooth.len() > plain.len());
        let far = |from: &[Point], to: &[Point]| {
            from.iter()
                .filter(|p| {
                    !to.iter()
                        .any(|q| (p.x - q.x).abs() <= 1 && (p.y - q.y).abs() <= 1)
                })
                .count()
        };
        assert_eq!(far(&plain, &smooth), 0, "axes {axes}: plain pixels alone");
        assert_eq!(far(&smooth, &plain), 0, "axes {axes}: smooth pixels alone");
    }
}
