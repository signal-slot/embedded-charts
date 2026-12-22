//! `Chart::draw(data, config, viewport, target)` obeys the `config` passed to
//! it, whatever `ChartConfig` the chart stores.
//!
//! Every case changes one config field from A to B and checks that
//!
//! 1. a chart storing A and drawn with B gives the same frame as a chart
//!    storing B and drawn with B, and
//! 2. where the chart draws the field, drawing with B differs from drawing
//!    with A, so a chart that ignores the field cannot pass.
//!
//! The chart itself is the reference, so no golden frames are needed and every
//! math backend is covered. `show_grid` and `grid_color` are drawn by no chart,
//! and only the pie chart draws `title`; those fields get check 1 only.
//!
//! `HeatmapChart`, `BoxPlotChart` and `ErrorBarRenderer` take no config in
//! their draw functions, so they have no case here.
//!
//! Ignored tests are known defects; each states the behaviour that is correct.

#![cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]
// Each chart is behind its own feature, so a narrow build leaves helpers unused.
#![allow(dead_code, unused_imports)]

use embedded_charts::{
    chart::traits::{Chart, ChartConfig, Margins},
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 160;
const H: usize = 120;

/// Colour of a pixel nothing was drawn on; no config or style uses it.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);

type Config = ChartConfig<Rgb565>;

#[derive(Clone, PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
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

fn render<T>(chart: &T, data: &T::Data, config: &Config) -> Fb
where
    T: Chart<Rgb565, Config = Config>,
    T::Data: embedded_charts::data::DataSeries,
    <T::Data as embedded_charts::data::DataSeries>::Item: embedded_charts::data::DataPoint,
    <<T::Data as embedded_charts::data::DataSeries>::Item as embedded_charts::data::DataPoint>::X:
        Into<f32> + Copy + PartialOrd,
    <<T::Data as embedded_charts::data::DataSeries>::Item as embedded_charts::data::DataPoint>::Y:
        Into<f32> + Copy + PartialOrd,
{
    let mut fb = Fb(vec![UNTOUCHED; W * H]);
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));
    chart.draw(data, config, viewport, &mut fb).unwrap();
    assert!(fb.0.iter().any(|&c| c != UNTOUCHED), "nothing was drawn");
    fb
}

fn series<const N: usize>(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, N> {
    let mut series = StaticDataSeries::new();
    for &(x, y) in points {
        series.push(Point2D::new(x, y)).unwrap();
    }
    series
}

const POINTS: [(f32, f32); 5] = [(1.0, 2.0), (2.5, 7.5), (5.0, 4.0), (7.5, 9.0), (9.0, 3.0)];

/// One config field changed from `a` to `b`.
struct Case {
    name: &'static str,
    a: Config,
    b: Config,
}

fn base() -> Config {
    ChartConfig {
        title: Some("Alpha".try_into().unwrap()),
        background_color: Some(Rgb565::new(4, 8, 4)),
        margins: Margins::all(10),
        show_grid: false,
        grid_color: Some(Rgb565::new(10, 20, 10)),
    }
}

fn case(name: &'static str, a: impl Fn(&mut Config), b: impl Fn(&mut Config)) -> Case {
    let mut first = base();
    a(&mut first);
    let mut second = first.clone();
    b(&mut second);
    Case {
        name,
        a: first,
        b: second,
    }
}

fn margin_cases() -> Vec<Case> {
    let keep = |_: &mut Config| {};
    vec![
        case("margins.top", keep, |c| c.margins.top = 34),
        case("margins.right", keep, |c| c.margins.right = 40),
        case("margins.bottom", keep, |c| c.margins.bottom = 34),
        case("margins.left", keep, |c| c.margins.left = 40),
        case("margins", keep, |c| c.margins = Margins::new(4, 30, 25, 44)),
    ]
}

fn background_cases() -> Vec<Case> {
    let keep = |_: &mut Config| {};
    let other = Some(Rgb565::new(31, 40, 0));
    vec![
        case("background changed", keep, move |c| {
            c.background_color = other
        }),
        case("background removed", keep, |c| c.background_color = None),
        case(
            "background added",
            |c| c.background_color = None,
            move |c| c.background_color = other,
        ),
    ]
}

fn title_cases() -> Vec<Case> {
    let keep = |_: &mut Config| {};
    let beta = |c: &mut Config| c.title = Some("Beta".try_into().unwrap());
    vec![
        case("title changed", keep, beta),
        case("title removed", keep, |c| c.title = None),
        case("title added", |c| c.title = None, beta),
    ]
}

fn grid_cases() -> Vec<Case> {
    let keep = |_: &mut Config| {};
    vec![
        case("show_grid", keep, |c| c.show_grid = true),
        case(
            "grid_color",
            |c| c.show_grid = true,
            |c| c.grid_color = None,
        ),
    ]
}

/// Check both properties from the module docs. `draw(stored, passed)` builds a
/// chart storing `stored` and draws it with `passed`. `drawn` cases must change
/// the picture; `undrawn` ones only have to agree.
fn obeys(draw: impl Fn(&Config, &Config) -> Fb, drawn: Vec<Case>, undrawn: Vec<Case>) {
    let mut failures = Vec::new();
    let effect = drawn.iter().map(|c| (c, true));
    for (case, has_effect) in effect.chain(undrawn.iter().map(|c| (c, false))) {
        let expected = draw(&case.b, &case.b);
        let got = draw(&case.a, &case.b);
        if got != expected {
            failures.push(format!(
                "{}: the stored config shows in {} pixels",
                case.name,
                got.diff(&expected)
            ));
        }
        if has_effect && draw(&case.a, &case.a) == got {
            failures.push(format!("{}: the passed config has no effect", case.name));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The fields a chart that draws background and margins is checked for.
fn obeys_background_and_margins(draw: impl Fn(&Config, &Config) -> Fb) {
    let mut drawn = background_cases();
    drawn.extend(margin_cases());
    let mut undrawn = title_cases();
    undrawn.extend(grid_cases());
    obeys(draw, drawn, undrawn);
}

/// Axes and a grid, so those layers are placed by the config too.
#[cfg(feature = "line")]
mod furniture {
    use embedded_charts::{
        axes::{AxisOrientation, AxisPosition, LinearAxis},
        grid::{GridSpacing, GridSystem},
    };
    use embedded_graphics::pixelcolor::Rgb565;

    pub fn x_axis() -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
    }

    pub fn y_axis() -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(0.0, 10.0, AxisOrientation::Vertical, AxisPosition::Left)
    }

    pub fn grid() -> GridSystem<Rgb565> {
        GridSystem::builder()
            .horizontal_linear(GridSpacing::DataUnits(2.5))
            .vertical_linear(GridSpacing::DataUnits(2.5))
            .build()
    }
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::{traits::ChartBuilder, LineChart, MarkerShape, MarkerStyle};

    fn frame(
        setup: impl Fn(&mut LineChart<Rgb565>),
        stored: &Config,
        passed: &Config,
        points: &[(f32, f32)],
    ) -> Fb {
        let mut chart = LineChart::new();
        setup(&mut chart);
        chart.set_config(stored.clone());
        render(&chart, &series(points), passed)
    }

    fn check(setup: impl Fn(&mut LineChart<Rgb565>)) {
        obeys_background_and_margins(|stored, passed| frame(&setup, stored, passed, &POINTS));
    }

    #[test]
    fn line_obeys_the_passed_config() {
        check(|_| {});
    }

    #[test]
    fn line_with_axes_and_grid_obeys_the_passed_config() {
        check(|chart| {
            let mut with_axes = LineChart::builder()
                .with_x_axis(furniture::x_axis())
                .with_y_axis(furniture::y_axis())
                .build()
                .unwrap();
            with_axes.set_grid(Some(furniture::grid()));
            *chart = with_axes;
        });
    }

    #[test]
    fn line_with_fill_smoothing_and_markers_obeys_the_passed_config() {
        for smooth in [false, true] {
            check(|chart| {
                let mut style = chart.style().clone();
                style.smooth = smooth;
                style.fill_area = true;
                style.fill_color = Some(Rgb565::CSS_NAVY);
                style.markers = Some(MarkerStyle {
                    shape: MarkerShape::Square,
                    size: 5,
                    color: Rgb565::GREEN,
                    visible: true,
                });
                chart.set_style(style);
            });
        }
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased_line_obeys_the_passed_config() {
        check(|chart| {
            let mut style = chart.style().clone();
            style.anti_alias = Some(embedded_charts::render::aa::AntiAlias::over(Rgb565::BLACK));
            chart.set_style(style);
        });
    }

    #[cfg(feature = "animations")]
    #[test]
    fn animated_line_obeys_the_passed_config() {
        use embedded_charts::chart::AnimatedLineChart;
        // With and without a current animation frame, which `draw` prefers.
        for animating in [false, true] {
            obeys_background_and_margins(|stored, passed| {
                let mut chart = AnimatedLineChart::new();
                chart.set_config(stored.clone());
                if animating {
                    chart.set_animated_data(Some(series(&POINTS)));
                }
                render(&chart, &series(&POINTS), passed)
            });
        }
    }
}

#[cfg(feature = "line")]
mod curve {
    use super::*;
    use embedded_charts::chart::{traits::ChartBuilder, CurveChart};

    fn frame(with_axes: bool, stored: &Config, passed: &Config, points: &[(f32, f32)]) -> Fb {
        let mut chart: CurveChart<Rgb565> = CurveChart::builder().build().unwrap();
        if with_axes {
            chart.set_grid(Some(furniture::grid()));
            chart.base_chart_mut().set_grid(Some(furniture::grid()));
        }
        chart.set_config(stored.clone());
        render(&chart, &series(points), passed)
    }

    #[test]
    fn curve_with_grid_obeys_the_passed_config() {
        obeys_background_and_margins(|stored, passed| frame(true, stored, passed, &POINTS));
    }

    #[test]
    fn single_point_curve_obeys_the_passed_config() {
        // One point is drawn by the line chart's own `draw`.
        obeys(
            |stored, passed| frame(true, stored, passed, &POINTS[..1]),
            background_cases(),
            title_cases(),
        );
    }

    #[test]
    fn curve_without_axes_obeys_the_passed_background() {
        let mut undrawn = title_cases();
        undrawn.extend(grid_cases());
        // Margins are only required to agree here; see the ignored test below.
        undrawn.extend(margin_cases());
        obeys(
            |stored, passed| frame(false, stored, passed, &POINTS),
            background_cases(),
            undrawn,
        );
    }

    #[test]
    #[ignore = "known: src/chart/curve.rs draw_curve uses Margins::default() without axes or grid"]
    fn curve_without_axes_obeys_the_passed_margins() {
        obeys(
            |stored, passed| frame(false, stored, passed, &POINTS),
            margin_cases(),
            Vec::new(),
        );
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{BarChart, BarOrientation};

    const ORIENTATIONS: [BarOrientation; 2] =
        [BarOrientation::Vertical, BarOrientation::Horizontal];

    fn frame(orientation: BarOrientation, stored: &Config, passed: &Config) -> Fb {
        let mut chart = BarChart::new();
        chart.set_orientation(orientation);
        chart.set_config(stored.clone());
        render(&chart, &series(&POINTS), passed)
    }

    #[cfg(feature = "animations")]
    fn animated_frame(animating: bool, stored: &Config, passed: &Config) -> Fb {
        use embedded_charts::chart::{traits::AnimatedChart, AnimatedBarChart};
        let mut chart = AnimatedBarChart::new();
        chart.set_config(stored.clone());
        let data = series(&POINTS);
        if animating {
            // `draw_animated` takes the data as is; there is no public setter
            // for the current frame of an animated bar chart.
            let mut fb = Fb(vec![UNTOUCHED; W * H]);
            let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));
            chart
                .draw_animated(&data, passed, viewport, &mut fb, Default::default())
                .unwrap();
            fb
        } else {
            render(&chart, &data, passed)
        }
    }

    fn agreeing_cases() -> Vec<Case> {
        let mut undrawn = title_cases();
        undrawn.extend(grid_cases());
        undrawn
    }

    #[test]
    fn bar_obeys_the_passed_background() {
        for orientation in ORIENTATIONS {
            obeys(
                |stored, passed| frame(orientation, stored, passed),
                background_cases(),
                agreeing_cases(),
            );
        }
    }

    #[test]
    #[ignore = "known: src/chart/bar.rs draw_bars takes the margins of the stored config"]
    fn bar_obeys_the_passed_margins() {
        for orientation in ORIENTATIONS {
            obeys(
                |stored, passed| frame(orientation, stored, passed),
                margin_cases(),
                Vec::new(),
            );
        }
    }

    #[cfg(feature = "animations")]
    #[test]
    fn animated_bar_obeys_the_passed_background() {
        for animating in [false, true] {
            obeys(
                |stored, passed| animated_frame(animating, stored, passed),
                background_cases(),
                agreeing_cases(),
            );
        }
    }

    #[cfg(feature = "animations")]
    #[test]
    #[ignore = "known: src/chart/bar.rs draw_bars takes the margins of the stored config"]
    fn animated_bar_obeys_the_passed_margins() {
        for animating in [false, true] {
            obeys(
                |stored, passed| animated_frame(animating, stored, passed),
                margin_cases(),
                Vec::new(),
            );
        }
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::PieChart;

    #[test]
    fn pie_obeys_the_passed_config() {
        // The pie chart has no use for margins; it is the one that draws the
        // title.
        let mut drawn = background_cases();
        // A changed text shows as well as an added or removed title, which
        // also moves the pie.
        drawn.extend(title_cases());
        let mut undrawn = margin_cases();
        undrawn.extend(grid_cases());
        obeys(
            |stored, passed| {
                let mut chart = PieChart::new(Point::new(80, 60), 40);
                chart.set_config(stored.clone());
                render(&chart, &series(&POINTS), passed)
            },
            drawn,
            undrawn,
        );
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{traits::ChartBuilder, ScatterChart};

    fn check(build: impl Fn() -> ScatterChart<Rgb565>) {
        obeys_background_and_margins(|stored, passed| {
            let mut chart = build();
            chart.set_config(stored.clone());
            render(&chart, &series(&POINTS), passed)
        });
    }

    #[test]
    fn scatter_obeys_the_passed_config() {
        check(ScatterChart::new);
    }

    #[test]
    fn scatter_with_collision_handling_obeys_the_passed_config() {
        check(|| {
            let mut chart = ScatterChart::new();
            let mut style = chart.style().clone();
            style.collision_detection.enabled = true;
            chart.set_style(style);
            chart
        });
    }

    #[cfg(feature = "line")]
    #[test]
    fn scatter_with_axes_and_grid_obeys_the_passed_config() {
        check(|| {
            let mut chart = ScatterChart::builder()
                .with_x_axis(furniture::x_axis())
                .with_y_axis(furniture::y_axis())
                .build()
                .unwrap();
            chart.set_grid(Some(furniture::grid()));
            chart
        });
    }
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{traits::ChartBuilder, GaugeChart};

    #[test]
    fn gauge_obeys_the_passed_config() {
        // A gauge can only be given a stored title (`GaugeChartBuilder::with_title`;
        // there is no `set_config`). Its other stored fields stay at the
        // defaults, which every case here differs from or keeps.
        let mut drawn = background_cases();
        drawn.extend(margin_cases());
        let mut undrawn = title_cases();
        undrawn.extend(grid_cases());
        obeys(
            |stored, passed| {
                let mut builder = GaugeChart::builder();
                if let Some(title) = &stored.title {
                    builder = builder.with_title(title);
                }
                let chart: GaugeChart<Rgb565> = builder.build().unwrap();
                render(&chart, &series(&[(0.0, 65.0)]), passed)
            },
            drawn,
            undrawn,
        );
    }
}

/// The stacked charts are given their stored title, background and margins
/// through their builders.
#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
macro_rules! stacked_frame {
    ($chart:ident, $stored:expr, $passed:expr) => {{
        let stored: &Config = $stored;
        let mut builder = $chart::<Rgb565>::builder().margins(stored.margins);
        if let Some(title) = &stored.title {
            builder = builder.with_title(title);
        }
        if let Some(color) = stored.background_color {
            builder = builder.background_color(color);
        }
        render(&builder.build().unwrap(), &layers(), $passed)
    }};
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
fn layers() -> embedded_charts::chart::StackedData<Point2D, 256> {
    let mut data = embedded_charts::chart::StackedData::new();
    data.add_layer(series(&POINTS), "one", Rgb565::BLUE)
        .unwrap();
    data.add_layer(series(&POINTS), "two", Rgb565::RED).unwrap();
    data
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
macro_rules! stacked_tests {
    ($module:ident, $chart:ident, $margins:ident, $background:ident, $reason:literal) => {
        mod $module {
            use super::*;
            use embedded_charts::chart::$chart;

            #[test]
            fn $margins() {
                let mut undrawn = title_cases();
                undrawn.extend(grid_cases());
                // Backgrounds are only required to agree here; see the ignored
                // test below.
                undrawn.extend(background_cases());
                obeys(
                    |stored, passed| stacked_frame!($chart, stored, passed),
                    margin_cases(),
                    undrawn,
                );
            }

            #[test]
            #[ignore = $reason]
            fn $background() {
                obeys(
                    |stored, passed| stacked_frame!($chart, stored, passed),
                    background_cases(),
                    Vec::new(),
                );
            }
        }
    };
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
stacked_tests!(
    stacked_bar,
    AnimatedStackedBarChart,
    stacked_bar_obeys_the_passed_margins,
    stacked_bar_draws_the_passed_background,
    "known here: src/chart/stacked.rs draw_stacked_bars draws no background; fixed on main by 59b3029"
);

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
stacked_tests!(
    stacked_line,
    AnimatedStackedLineChart,
    stacked_line_obeys_the_passed_margins,
    stacked_line_draws_the_passed_background,
    "known here: src/chart/stacked.rs draw_stacked_areas draws no background; fixed on main by 59b3029"
);
