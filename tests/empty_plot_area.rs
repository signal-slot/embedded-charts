//! Margins passed to `draw` that leave no plot area: `ScatterChart` and
//! `CurveChart` draw the background and nothing else.
//!
//! Every check is on which pixels were written, so it holds for every math
//! backend. `CurveChart` places axes and grid with the chart's margins, so its
//! charts here store the same margins as the passed config.

#![cfg(all(
    any(feature = "scatter", feature = "line"),
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use std::collections::BTreeMap;

use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::traits::{Chart, ChartConfig, Margins};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_charts::error::ChartResult;
use embedded_charts::grid::{GridContainer, GridSpacing, GridSystem, LinearGrid};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const BACKGROUND: Rgb565 = Rgb565::BLUE;
const MARKER: Rgb565 = Rgb565::MAGENTA;
const LINE: Rgb565 = Rgb565::GREEN;

/// The viewport, away from the origin so that writes on every side of it show.
const LEFT: i32 = 20;
const TOP: i32 = 30;
const WIDTH: u32 = 60;
const HEIGHT: u32 = 40;

const POINTS: [(f32, f32); 5] = [(0.0, 1.0), (2.0, 8.0), (5.0, 3.0), (7.0, 9.0), (10.0, 0.0)];

/// Every pixel written, inside or outside the viewport; the last write wins.
#[derive(Default)]
struct Recorder(BTreeMap<(i32, i32), Rgb565>);

impl OriginDimensions for Recorder {
    fn size(&self) -> Size {
        Size::new(200, 200)
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, color) in pixels {
            self.0.insert((p.x, p.y), color);
        }
        Ok(())
    }
}

/// Margins that leave a plot of `width` x `height` pixels, starting in the
/// middle of the viewport where there is room.
fn leaving(width: u32, height: u32) -> Margins {
    let left = (WIDTH - width) / 2;
    let top = (HEIGHT - height) / 2;
    Margins {
        left,
        right: WIDTH - width - left,
        top,
        bottom: HEIGHT - height - top,
    }
}

fn empty_margins() -> [(&'static str, Margins); 5] {
    [
        ("zero width", leaving(0, 20)),
        ("zero height", leaving(30, 0)),
        ("zero width and height", leaving(0, 0)),
        (
            "margins wider than the viewport",
            Margins::new(5, 50, 5, 50),
        ),
        (
            "margins taller than the viewport",
            Margins::new(30, 5, 30, 5),
        ),
    ]
}

fn data(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn axes() -> (LinearAxis<f32, Rgb565>, LinearAxis<f32, Rgb565>) {
    (
        LinearAxis::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom),
        LinearAxis::new(0.0, 10.0, AxisOrientation::Vertical, AxisPosition::Left),
    )
}

fn grid() -> GridSystem<Rgb565> {
    let mut grid = GridSystem::new();
    grid.set_horizontal_grid(GridContainer::Linear(LinearGrid::horizontal(
        GridSpacing::Pixels(8),
    )));
    grid.set_vertical_grid(GridContainer::Linear(LinearGrid::vertical(
        GridSpacing::Pixels(8),
    )));
    grid
}

/// Draws `chart` with `margins` in the passed config.
fn draw_with<T>(
    chart: &T,
    mut config: ChartConfig<Rgb565>,
    margins: Margins,
    background: Option<Rgb565>,
    points: &[(f32, f32)],
) -> ChartResult<Recorder>
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    config.margins = margins;
    config.background_color = background;
    let mut target = Recorder::default();
    let viewport = Rectangle::new(Point::new(LEFT, TOP), Size::new(WIDTH, HEIGHT));
    chart.draw(&data(points), &config, viewport, &mut target)?;
    Ok(target)
}

/// What is left to draw without a plot area: the background, if there is one.
fn background_only(background: Option<Rgb565>) -> BTreeMap<(i32, i32), Rgb565> {
    let mut pixels = BTreeMap::new();
    if let Some(color) = background {
        for y in TOP..TOP + HEIGHT as i32 {
            for x in LEFT..LEFT + WIDTH as i32 {
                pixels.insert((x, y), color);
            }
        }
    }
    pixels
}

/// Fails unless `drawn` is the background alone, naming what else is there.
fn assert_background_only(drawn: &Recorder, background: Option<Rgb565>, case: &str) {
    let want = background_only(background);
    let extra = drawn
        .0
        .iter()
        .filter(|(at, color)| want.get(at) != Some(color))
        .count();
    let missing = want.keys().filter(|at| !drawn.0.contains_key(at)).count();
    assert!(
        extra == 0 && missing == 0,
        "{case}: {extra} pixels besides the background, {missing} missing"
    );
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{
        CollisionSettings, CollisionStrategy, ConnectionStyle, LinePattern, ScatterChart,
    };
    use embedded_charts::error::{ChartError, DataError};

    /// Markers and connections, with or without collision detection (the two
    /// ways points are drawn) and with or without axes and grid.
    fn charts() -> Vec<(String, ScatterChart<Rgb565>)> {
        let mut charts = Vec::new();
        for collisions in [false, true] {
            for decorated in [false, true] {
                let mut builder = ScatterChart::<Rgb565>::builder()
                    .point_color(MARKER)
                    .point_size(5)
                    .with_connections(ConnectionStyle {
                        color: LINE,
                        width: 1,
                        pattern: LinePattern::Solid,
                    });
                if collisions {
                    builder = builder.with_collision_detection(CollisionSettings {
                        enabled: true,
                        min_distance: 2,
                        strategy: CollisionStrategy::Hide,
                    });
                }
                if decorated {
                    let (x, y) = axes();
                    builder = builder.with_x_axis(x).with_y_axis(y).with_grid(grid());
                }
                charts.push((
                    format!("collisions {collisions}, axes and grid {decorated}"),
                    builder.build().unwrap(),
                ));
            }
        }
        charts
    }

    fn check(name: &str, margins: Margins) {
        for (kind, chart) in charts() {
            for background in [None, Some(BACKGROUND)] {
                let drawn = draw_with(&chart, chart.config().clone(), margins, background, &POINTS)
                    .unwrap();
                assert_background_only(&drawn, background, &format!("{name}, {kind}"));
            }
        }
    }

    #[test]
    fn zero_width_draws_no_markers() {
        let (name, margins) = empty_margins()[0];
        check(name, margins);
    }

    #[test]
    fn zero_height_draws_no_markers() {
        let (name, margins) = empty_margins()[1];
        check(name, margins);
    }

    #[test]
    fn zero_width_and_height_draws_no_markers() {
        let (name, margins) = empty_margins()[2];
        check(name, margins);
    }

    #[test]
    fn oversized_margins_draw_no_markers() {
        for (name, margins) in &empty_margins()[3..] {
            check(name, *margins);
        }
    }

    #[test]
    fn a_plot_of_one_pixel_still_draws() {
        for (kind, chart) in charts() {
            let drawn = draw_with(
                &chart,
                chart.config().clone(),
                leaving(1, 1),
                Some(BACKGROUND),
                &POINTS,
            )
            .unwrap();
            assert!(drawn.0.values().any(|&c| c == MARKER), "{kind}: no marker");
        }
    }

    #[test]
    fn data_errors_remain_without_a_plot_area() {
        let (_, chart) = charts().remove(0);
        let error = |points: &[(f32, f32)]| {
            draw_with(
                &chart,
                chart.config().clone(),
                leaving(0, 0),
                Some(BACKGROUND),
                points,
            )
            .err()
        };
        assert_eq!(error(&[]), Some(ChartError::InsufficientData));
        assert_eq!(
            error(&[(f32::NAN, f32::NAN)]),
            Some(ChartError::DataError(DataError::InsufficientData))
        );
    }
}

#[cfg(feature = "line")]
mod curve {
    use super::*;
    use embedded_charts::chart::{CurveChart, MarkerShape, MarkerStyle};
    use embedded_charts::math::interpolation::InterpolationType;

    /// A filled curve with markers, axes and grid that stores `margins`.
    fn chart(kind: InterpolationType, margins: Margins) -> CurveChart<Rgb565> {
        let (x, y) = axes();
        CurveChart::<Rgb565>::builder()
            .interpolation_type(kind)
            .line_color(LINE)
            .fill_area(Rgb565::CYAN)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Circle,
                size: 5,
                color: MARKER,
                visible: true,
            })
            .margins(margins)
            .with_x_axis(x)
            .with_y_axis(y)
            .with_grid(grid())
            .build()
            .unwrap()
    }

    const KINDS: [InterpolationType; 4] = [
        InterpolationType::Linear,
        InterpolationType::CubicSpline,
        InterpolationType::CatmullRom,
        InterpolationType::Bezier,
    ];

    #[test]
    fn no_plot_area_draws_the_background_only() {
        for (name, margins) in empty_margins() {
            for kind in KINDS {
                let chart = chart(kind, margins);
                // One point takes another path: there is nothing to interpolate.
                for points in [&POINTS[..], &POINTS[..1]] {
                    for background in [None, Some(BACKGROUND)] {
                        let drawn =
                            draw_with(&chart, chart.config().clone(), margins, background, points)
                                .unwrap();
                        let case = format!("{name}, {kind:?}, {} points", points.len());
                        assert_background_only(&drawn, background, &case);
                    }
                }
            }
        }
    }

    #[test]
    fn a_plot_of_one_pixel_still_draws() {
        for kind in KINDS {
            let chart = chart(kind, leaving(1, 1));
            let drawn = draw_with(
                &chart,
                chart.config().clone(),
                leaving(1, 1),
                Some(BACKGROUND),
                &POINTS,
            )
            .unwrap();
            assert!(
                drawn.0.values().any(|&c| c == MARKER),
                "{kind:?}: no marker"
            );
        }
    }
}
