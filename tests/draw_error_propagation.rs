//! A failing display must be reported by every draw function.
//!
//! [`FailingDisplay`] counts the drawing calls it receives (`draw_iter`,
//! `fill_contiguous`, `fill_solid` and `clear`) and returns an error from
//! exactly one of them; every later call succeeds again, so a swallowed error
//! cannot be masked by a following one. Each case first draws without a fault
//! to count the calls `N`, then draws `N` more times, failing call 1, 2, ..
//! `N`, and requires `Err` every time. When `N` is over [`MAX_FAULTS`], an
//! even sample of `MAX_FAULTS` call numbers is failed instead, the first and
//! the last included. `--nocapture` prints `N` for every case.

#![allow(dead_code)] // some helpers are only used by feature-gated cases

use embedded_charts::grid::{
    CustomGrid, Grid, GridStyle, GridSystem, LinearGrid, MajorGridStyle, TickBasedGrid,
};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Most faults injected into one case.
const MAX_FAULTS: usize = 500;

/// The error of [`FailingDisplay`].
#[derive(Debug, PartialEq, Eq)]
struct DisplayFailed;

/// Draws nothing; fails the drawing call number `fail_at` (from 1).
struct FailingDisplay {
    size: Size,
    calls: usize,
    fail_at: Option<usize>,
}

impl FailingDisplay {
    fn call(&mut self) -> Result<(), DisplayFailed> {
        self.calls += 1;
        if self.fail_at == Some(self.calls) {
            Err(DisplayFailed)
        } else {
            Ok(())
        }
    }
}

impl OriginDimensions for FailingDisplay {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for FailingDisplay {
    type Color = Rgb565;
    type Error = DisplayFailed;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), DisplayFailed>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        pixels.into_iter().for_each(drop);
        self.call()
    }

    fn fill_contiguous<I>(&mut self, _area: &Rectangle, colors: I) -> Result<(), DisplayFailed>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        colors.into_iter().for_each(drop);
        self.call()
    }

    fn fill_solid(&mut self, _area: &Rectangle, _color: Rgb565) -> Result<(), DisplayFailed> {
        self.call()
    }

    fn clear(&mut self, _color: Rgb565) -> Result<(), DisplayFailed> {
        self.call()
    }
}

const SIZE: Size = Size::new(240, 160);

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), SIZE)
}

/// Fail each drawing call of `draw` in turn, on a display of `size`.
#[track_caller]
fn check_on<E: core::fmt::Debug>(
    name: &str,
    size: Size,
    draw: impl Fn(&mut FailingDisplay) -> Result<(), E>,
) {
    let mut display = FailingDisplay {
        size,
        calls: 0,
        fail_at: None,
    };
    if let Err(e) = draw(&mut display) {
        panic!("{name}: draw without a fault failed: {e:?}");
    }
    let n = display.calls;
    assert!(n > 0, "{name}: nothing was drawn");

    let faults = n.min(MAX_FAULTS);
    eprintln!("{name}: N={n}, failing {faults} calls");
    let mut swallowed = Vec::new();
    for i in 0..faults {
        let fail_at = if n <= MAX_FAULTS {
            i + 1
        } else {
            1 + i * (n - 1) / (MAX_FAULTS - 1)
        };
        let mut display = FailingDisplay {
            size,
            calls: 0,
            fail_at: Some(fail_at),
        };
        let result = draw(&mut display);
        assert!(
            display.calls >= fail_at,
            "{name}: call {fail_at} of {n} was never made"
        );
        if result.is_ok() {
            swallowed.push(fail_at);
        }
    }
    assert!(
        swallowed.is_empty(),
        "{name}: Ok although the display failed, at calls {swallowed:?} of {n}"
    );
}

#[track_caller]
fn check<E: core::fmt::Debug>(name: &str, draw: impl Fn(&mut FailingDisplay) -> Result<(), E>) {
    check_on(name, SIZE, draw);
}

// The harness itself: it has to report a draw function that drops an error.

#[test]
#[should_panic(expected = "at calls [2] of 3")]
fn harness_reports_a_swallowed_error() {
    check("swallowing", |d| {
        d.clear(Rgb565::BLACK)?;
        let _ = d.clear(Rgb565::BLACK);
        d.clear(Rgb565::BLACK)
    });
}

// Grids (never feature-gated).

const PATTERNS: [LinePattern; 4] = [
    LinePattern::Solid,
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
];

fn line_style(pattern: LinePattern, width: u32) -> LineStyle<Rgb565> {
    LineStyle::solid(Rgb565::WHITE)
        .pattern(pattern)
        .width(width)
}

fn grid_style(pattern: LinePattern, width: u32) -> GridStyle<Rgb565> {
    GridStyle::new().with_major(MajorGridStyle::new(line_style(pattern, width)))
}

fn grid_system(pattern: LinePattern) -> GridSystem<Rgb565> {
    GridSystem::builder()
        .horizontal_linear(embedded_charts::grid::GridSpacing::Pixels(40))
        .vertical_linear(embedded_charts::grid::GridSpacing::Pixels(60))
        .style(grid_style(pattern, 1))
        .build()
}

fn plot() -> Rectangle {
    Rectangle::new(Point::new(30, 20), Size::new(180, 110))
}

#[test]
fn linear_and_custom_grids() {
    use embedded_charts::grid::GridSpacing;

    for pattern in PATTERNS {
        for width in [1, 3] {
            let horizontal = LinearGrid::horizontal(GridSpacing::Pixels(25))
                .with_style(grid_style(pattern, width));
            check(&format!("linear grid {pattern:?} {width}"), |d| {
                horizontal.draw(plot(), d)
            });
            let vertical = LinearGrid::vertical(GridSpacing::Pixels(45))
                .with_style(grid_style(pattern, width));
            check(&format!("vertical linear grid {pattern:?} {width}"), |d| {
                vertical.draw(plot(), d)
            });
            let custom = CustomGrid::horizontal()
                .with_lines(&[30, 60, 90])
                .with_style(grid_style(pattern, width));
            check(&format!("custom grid {pattern:?} {width}"), |d| {
                custom.draw(plot(), d)
            });
            let custom = CustomGrid::vertical()
                .with_lines(&[50, 100, 150])
                .with_style(grid_style(pattern, width));
            check(&format!("vertical custom grid {pattern:?} {width}"), |d| {
                custom.draw(plot(), d)
            });
        }
        let system = grid_system(pattern);
        check(&format!("grid system {pattern:?}"), |d| {
            system.draw(plot(), d)
        });
    }
}

#[test]
fn grids_built_from_containers_and_ticks() {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::grid::{GridContainer, GridOrientation, TickAlignedGrid};

    let x: LinearAxis<f32, Rgb565> =
        LinearAxis::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
    let y: LinearAxis<f32, Rgb565> =
        LinearAxis::new(0.0, 100.0, AxisOrientation::Vertical, AxisPosition::Left);

    for pattern in PATTERNS {
        for (orientation, axis) in [
            (GridOrientation::Horizontal, &y),
            (GridOrientation::Vertical, &x),
        ] {
            let ticks: TickBasedGrid<f32, Rgb565> =
                TickBasedGrid::new(orientation).with_style(grid_style(pattern, 1));
            check(&format!("tick grid {orientation:?} {pattern:?}"), |d| {
                ticks.draw(plot(), d)
            });
            check(
                &format!("tick grid with axis {orientation:?} {pattern:?}"),
                |d| ticks.draw_with_axis(plot(), axis, d),
            );
            let container = GridContainer::TickBasedF32(ticks);
            check(&format!("container {orientation:?} {pattern:?}"), |d| {
                container.draw(plot(), d)
            });
        }
        let system = grid_system(pattern);
        check(&format!("grid system with axes {pattern:?}"), |d| {
            system.draw_with_axes(plot(), Some(&x), Some(&y), d)
        });
    }
}

#[test]
fn default_grid_renderer_including_diagonals() {
    use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};

    let renderer = DefaultGridRenderer;
    let (start, end) = (Point::new(10, 10), Point::new(150, 90));
    for pattern in PATTERNS {
        for width in [1, 3] {
            let style = line_style(pattern, width);
            check(&format!("major line {pattern:?} {width}"), |d| {
                GridRenderer::<Rgb565>::draw_major_line(&renderer, start, end, &style, d)
            });
            check(&format!("minor line {pattern:?} {width}"), |d| {
                GridRenderer::<Rgb565>::draw_minor_line(&renderer, start, end, &style, d)
            });
            check(&format!("grid line {pattern:?} {width}"), |d| {
                GridRenderer::<Rgb565>::draw_grid_line(&renderer, start, end, &style, d)
            });
        }
    }
}

// Linear axes (never feature-gated).

mod axes {
    use super::*;
    use embedded_charts::axes::{Axis, AxisOrientation, AxisPosition, AxisStyle, LinearAxis};

    pub fn axis(
        orientation: AxisOrientation,
        position: AxisPosition,
        width: u32,
    ) -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(0.0, 100.0, orientation, position)
            .with_style(
                AxisStyle::new()
                    .with_axis_line(LineStyle::solid(Rgb565::RED).width(width))
                    .with_grid_lines(LineStyle::solid(Rgb565::BLUE).width(width)),
            )
            .show_line(true)
            .show_ticks(true)
            .show_labels(true)
            .show_grid(true)
    }

    #[test]
    fn linear_axes() {
        use AxisOrientation::{Horizontal, Vertical};
        for (orientation, position) in [
            (Horizontal, AxisPosition::Bottom),
            (Horizontal, AxisPosition::Top),
            (Vertical, AxisPosition::Left),
            (Vertical, AxisPosition::Right),
        ] {
            for width in [1, 3] {
                let axis = axis(orientation, position, width);
                let name = format!("{position:?} axis {width}");
                check(&format!("{name}: draw"), |d| axis.draw(plot(), d));
                check(&format!("{name}: axis only"), |d| {
                    axis.draw_axis_only(plot(), d)
                });
                check(&format!("{name}: grid lines"), |d| {
                    axis.draw_grid_lines(plot(), plot(), d)
                });
            }
        }
    }
}

// Series shared by the chart cases.

#[cfg(any(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "gauge",
    feature = "stacked-bars",
    feature = "stacked-lines"
))]
mod data {
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

    pub fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
        let mut series = StaticDataSeries::new();
        for (i, v) in values.iter().enumerate() {
            series.push(Point2D::new(i as f32, *v)).unwrap();
        }
        series
    }

    pub fn wave() -> StaticDataSeries<Point2D, 256> {
        series(&[10.0, 60.0, 30.0, 90.0, 45.0, 70.0])
    }
}

#[cfg(any(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "gauge",
    feature = "stacked-bars",
    feature = "stacked-lines"
))]
fn config() -> embedded_charts::chart::traits::ChartConfig<Rgb565> {
    use embedded_charts::chart::traits::{ChartConfig, Margins};
    ChartConfig {
        title: Some("Title".try_into().unwrap()),
        background_color: Some(Rgb565::BLACK),
        margins: Margins::new(20, 10, 20, 30),
        show_grid: true,
        grid_color: Some(Rgb565::WHITE),
    }
}

#[cfg(feature = "line")]
mod line {
    use super::data::{series, wave};
    use super::*;
    use embedded_charts::axes::{AxisOrientation, AxisPosition};
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        CurveChart, LineChart, LineChartBuilder, MarkerShape, MarkerStyle,
    };

    fn marker(shape: MarkerShape) -> MarkerStyle<Rgb565> {
        MarkerStyle {
            shape,
            size: 7,
            color: Rgb565::YELLOW,
            visible: true,
        }
    }

    fn full(shape: MarkerShape, width: u32) -> LineChartBuilder<Rgb565> {
        LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(width)
            .fill_area(Rgb565::BLUE)
            .with_markers(marker(shape))
            .with_grid(grid_system(LinePattern::Dashed))
            .with_x_axis(super::axes::axis(
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
                1,
            ))
            .with_y_axis(super::axes::axis(
                AxisOrientation::Vertical,
                AxisPosition::Left,
                2,
            ))
            .with_title("Line")
    }

    const SHAPES: [MarkerShape; 4] = [
        MarkerShape::Circle,
        MarkerShape::Square,
        MarkerShape::Diamond,
        MarkerShape::Triangle,
    ];

    #[test]
    fn line_chart() {
        let data = wave();
        for shape in SHAPES {
            for width in [1, 3] {
                let chart = full(shape, width).build().unwrap();
                check(&format!("line {shape:?} {width}"), |d| {
                    chart.draw(&data, &config(), viewport(), d)
                });
            }
        }
    }

    #[test]
    fn smoothed_line_chart() {
        let data = wave();
        let chart = full(MarkerShape::Circle, 2)
            .smooth(true)
            .smooth_subdivisions(4)
            .build()
            .unwrap();
        check("smoothed line", |d| {
            chart.draw(&data, &config(), viewport(), d)
        });
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased_line_chart() {
        let data = wave();
        for smooth in [false, true] {
            let chart = full(MarkerShape::Circle, 3)
                .anti_alias(Rgb565::BLACK)
                .smooth(smooth)
                .build()
                .unwrap();
            check(&format!("anti-aliased line, smooth {smooth}"), |d| {
                chart.draw(&data, &config(), viewport(), d)
            });
        }
    }

    #[cfg(feature = "animations")]
    #[test]
    fn animated_line_chart() {
        use embedded_charts::chart::{traits::AnimatedChart, AnimatedLineChart};

        let data = wave();
        let chart = AnimatedLineChart::builder()
            .line_color(Rgb565::GREEN)
            .fill_area(Rgb565::BLUE)
            .with_markers(marker(MarkerShape::Circle))
            .with_grid(grid_system(LinePattern::Solid))
            .build()
            .unwrap();
        check("animated line: draw", |d| {
            chart.draw(&data, &config(), viewport(), d)
        });
        check("animated line: draw_animated", |d| {
            chart.draw_animated(&data, &config(), viewport(), d, 50)
        });
    }

    #[test]
    fn curve_chart() {
        let chart = CurveChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(2)
            .fill_area(Rgb565::BLUE)
            .with_markers(marker(MarkerShape::Circle))
            .with_grid(grid_system(LinePattern::Solid))
            .with_x_axis(super::axes::axis(
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
                1,
            ))
            .with_y_axis(super::axes::axis(
                AxisOrientation::Vertical,
                AxisPosition::Left,
                1,
            ))
            .with_title("Curve")
            .build()
            .unwrap();
        for (name, data) in [("curve", wave()), ("one-point curve", series(&[5.0]))] {
            check(name, |d| chart.draw(&data, &config(), viewport(), d));
        }
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::data::wave;
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        BarChart, BarOrientation,
    };
    use embedded_charts::style::BorderStyle;

    fn border() -> BorderStyle<Rgb565> {
        BorderStyle::new(LineStyle::solid(Rgb565::WHITE).width(2))
    }

    #[test]
    fn bar_chart() {
        let data = wave();
        for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
            for stacked in [false, true] {
                let chart = BarChart::builder()
                    .orientation(orientation)
                    .stacked(stacked)
                    .colors(&[Rgb565::RED, Rgb565::GREEN])
                    .with_border(border())
                    .with_title("Bar")
                    .background_color(Rgb565::BLACK)
                    .build()
                    .unwrap();
                check(&format!("bar {orientation:?}, stacked {stacked}"), |d| {
                    chart.draw(&data, &config(), viewport(), d)
                });
            }
        }
    }

    #[cfg(feature = "animations")]
    #[test]
    fn animated_bar_chart() {
        use embedded_charts::chart::{traits::AnimatedChart, AnimatedBarChart};

        let data = wave();
        let chart = AnimatedBarChart::builder()
            .colors(&[Rgb565::RED, Rgb565::GREEN])
            .with_border(border())
            .build()
            .unwrap();
        check("animated bar: draw", |d| {
            chart.draw(&data, &config(), viewport(), d)
        });
        check("animated bar: draw_animated", |d| {
            chart.draw_animated(&data, &config(), viewport(), d, 50)
        });
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::data::series;
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        LabelStyle, PieChart, PieChartBuilder,
    };
    use embedded_charts::style::BorderStyle;

    const COLORS: [Rgb565; 4] = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE, Rgb565::YELLOW];

    fn full() -> PieChartBuilder<Rgb565> {
        PieChart::builder()
            .radius(55)
            .colors(&COLORS)
            .with_border(BorderStyle::new(LineStyle::solid(Rgb565::WHITE).width(2)))
            .labels(LabelStyle::default())
            .with_title("Pie")
            .background_color(Rgb565::BLACK)
    }

    fn check_pie(name: &str, builder: PieChartBuilder<Rgb565>) {
        let data = series(&[40.0, 30.0, 20.0, 10.0]);
        let chart = builder.build().unwrap();
        check(name, |d| chart.draw(&data, &config(), viewport(), d));
    }

    #[test]
    fn pie_chart() {
        check_pie("pie", full());
    }

    #[test]
    fn donut_chart() {
        check_pie("donut", full().donut(25));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased_pie_chart() {
        check_pie("anti-aliased pie", full().anti_alias(Rgb565::BLACK));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased_donut_chart() {
        check_pie(
            "anti-aliased donut",
            full().donut(25).anti_alias(Rgb565::BLACK),
        );
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::data::wave;
    use super::*;
    use embedded_charts::chart::{
        traits::Chart, BorderStyle, CollisionSettings, CollisionStrategy, ColorMapping,
        ColorMappingStrategy, ConnectionStyle, LinePattern as ConnectionPattern, PointShape,
        ScatterChart, ScatterChartBuilder, SizeMapping, SizeScaling,
    };

    const SHAPES: [PointShape; 7] = [
        PointShape::Circle,
        PointShape::Square,
        PointShape::Diamond,
        PointShape::Triangle,
        PointShape::Cross,
        PointShape::X,
        PointShape::Star,
    ];

    fn full(shape: PointShape) -> ScatterChartBuilder<Rgb565> {
        ScatterChart::builder()
            .point_shape(shape)
            .point_size(12)
            .point_color(Rgb565::RED)
            .point_border(BorderStyle {
                color: Rgb565::WHITE,
                width: 2,
            })
            .with_connections(ConnectionStyle {
                color: Rgb565::GREEN,
                width: 2,
                pattern: ConnectionPattern::Solid,
            })
            .with_grid(grid_system(LinePattern::Dotted))
            .with_title("Scatter")
    }

    fn check_scatter(name: &str, builder: ScatterChartBuilder<Rgb565>) {
        let data = wave();
        let chart = builder.build().unwrap();
        check(name, |d| chart.draw(&data, &config(), viewport(), d));
    }

    #[test]
    fn scatter_chart_shapes() {
        for shape in SHAPES {
            check_scatter(&format!("scatter {shape:?}"), full(shape));
        }
    }

    #[test]
    fn scatter_chart_mappings_and_collisions() {
        let mut colors = heapless::Vec::new();
        colors.push(Rgb565::RED).unwrap();
        colors.push(Rgb565::BLUE).unwrap();
        check_scatter(
            "scatter with mappings",
            full(PointShape::Circle)
                .with_size_mapping(SizeMapping {
                    min_size: 4,
                    max_size: 14,
                    scaling: SizeScaling::Linear,
                })
                .with_color_mapping(ColorMapping {
                    colors,
                    strategy: ColorMappingStrategy::ValueBased,
                }),
        );
        for strategy in [
            CollisionStrategy::Hide,
            CollisionStrategy::Offset,
            CollisionStrategy::Merge,
            CollisionStrategy::None,
        ] {
            check_scatter(
                &format!("scatter collisions {strategy:?}"),
                full(PointShape::Square).with_collision_detection(CollisionSettings {
                    enabled: true,
                    min_distance: 40,
                    strategy,
                }),
            );
        }
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased_scatter_chart() {
        check_scatter(
            "anti-aliased scatter",
            full(PointShape::Circle).anti_alias(Rgb565::BLACK),
        );
    }
}

#[cfg(feature = "stacked-bars")]
mod stacked_bar {
    use super::*;
    use embedded_charts::chart::{traits::Chart, AnimatedStackedBarChart};

    #[test]
    fn stacked_bar_chart() {
        let data = stacked_data();
        let chart = AnimatedStackedBarChart::builder()
            .spacing(4)
            .with_title("Stacked")
            .background_color(Rgb565::BLACK)
            .build()
            .unwrap();
        check("stacked bar: draw", |d| {
            chart.draw(&data, &config(), viewport(), d)
        });
        #[cfg(feature = "animations")]
        {
            use embedded_charts::chart::traits::AnimatedChart;
            check("stacked bar: draw_animated", |d| {
                chart.draw_animated(&data, &config(), viewport(), d, 50)
            });
        }
    }
}

#[cfg(feature = "stacked-lines")]
mod stacked_line {
    use super::*;
    use embedded_charts::chart::{traits::Chart, AnimatedStackedLineChart};

    #[test]
    fn stacked_line_chart() {
        let data = stacked_data();
        for width in [1, 3] {
            let chart = AnimatedStackedLineChart::builder()
                .line_width(width)
                .smooth_lines(true)
                .with_title("Stacked")
                .background_color(Rgb565::BLACK)
                .build()
                .unwrap();
            check(&format!("stacked line {width}: draw"), |d| {
                chart.draw(&data, &config(), viewport(), d)
            });
            #[cfg(feature = "animations")]
            {
                use embedded_charts::chart::traits::AnimatedChart;
                check(&format!("stacked line {width}: draw_animated"), |d| {
                    chart.draw_animated(&data, &config(), viewport(), d, 50)
                });
            }
        }
    }
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
fn stacked_data() -> embedded_charts::chart::StackedData<embedded_charts::data::point::Point2D, 256>
{
    let mut stacked = embedded_charts::chart::StackedData::new();
    stacked.add_layer(data::wave(), "a", Rgb565::RED).unwrap();
    stacked
        .add_layer(
            data::series(&[20.0, 10.0, 40.0, 15.0, 30.0, 25.0]),
            "b",
            Rgb565::GREEN,
        )
        .unwrap();
    stacked
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{traits::Chart, GaugeChart, GaugeType, NeedleShape};
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

    fn check_gauge(name: &str, size: Size, radius: u32, gauge_type: GaugeType, shape: NeedleShape) {
        let mut data = StaticDataSeries::<Point2D, 1>::new();
        data.push(Point2D::new(0.0, 50.0)).unwrap();
        let chart = GaugeChart::builder()
            .gauge_type(gauge_type)
            .radius(radius)
            .needle_style(shape, Rgb565::WHITE, 0.8, 3)
            .with_title("Gauge")
            .build()
            .unwrap();
        let view = Rectangle::new(Point::zero(), size);
        check_on(name, size, |d| chart.draw(&data, &config(), view, d));
    }

    #[test]
    fn gauge_chart() {
        for gauge_type in [GaugeType::Semicircle, GaugeType::ThreeQuarter] {
            for shape in [NeedleShape::Line, NeedleShape::Arrow] {
                check_gauge(
                    &format!("gauge {gauge_type:?} {shape:?}"),
                    SIZE,
                    60,
                    gauge_type,
                    shape,
                );
            }
        }
    }

    /// A needle too long for the band mask is drawn through the span target.
    ///
    /// That is so when the box around the needle is wider or taller than
    /// `MAX_NEEDLE_MASK_EXTENT` in `gauge.rs`, 384 px: from a radius of
    /// about 470. The display is only a strip around the needle's row, which
    /// keeps every pass cheap and still crosses the background, the arc, the
    /// whole needle and the hub.
    #[test]
    fn gauge_chart_with_a_long_needle() {
        check_gauge(
            "gauge with a long needle",
            Size::new(1020, 40),
            480,
            GaugeType::Semicircle,
            NeedleShape::Arrow,
        );
    }

    /// A display wider than the span cache gets the ring arcs.
    #[test]
    fn gauge_chart_on_a_very_wide_display() {
        check_gauge(
            "gauge on a wide display",
            Size::new(9000, 160),
            60,
            GaugeType::Semicircle,
            NeedleShape::Arrow,
        );
    }
}

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    #[test]
    fn heatmap_chart() {
        let data = HeatmapData::from_rows([[0.0, 1.0, 2.0], [3.0, 4.0, 5.0]]);
        let ramp: ColorRamp<Rgb565, 8> =
            ColorRamp::from_colors(&[Rgb565::BLUE, Rgb565::RED]).unwrap();
        let chart = HeatmapChart::builder()
            .ramp(ramp)
            .cell_gap(2)
            .cell_border(Rgb565::WHITE, 1)
            .background(Rgb565::BLACK)
            .build()
            .unwrap();
        check("heatmap", |d| chart.draw(&data, viewport(), d));
    }
}

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    #[test]
    fn box_plot_chart() {
        let mut data = BoxPlotData::<4>::new();
        data.push(BoxPlotStats::new(1.0, 3.0, 5.0, 7.0, 9.0).unwrap())
            .unwrap();
        data.push(BoxPlotStats::new(2.0, 4.0, 6.0, 8.0, 10.0).unwrap())
            .unwrap();
        let chart = BoxPlotChart::builder()
            .box_color(Rgb565::BLUE)
            .median_color(Rgb565::WHITE)
            .whisker_color(Rgb565::GREEN)
            .cap_width(9)
            .spacing(4)
            .background_color(Rgb565::BLACK)
            .build()
            .unwrap();
        check("box plot", |d| chart.draw(&data, viewport(), d));
    }
}

#[cfg(feature = "error-bars")]
mod error_bar {
    use super::*;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    use embedded_charts::data::point::Point2D;

    #[test]
    fn error_bars() {
        let mut data = ErrorBarData::<4>::new();
        for (x, y) in [(1.0, 2.0), (2.0, 5.0), (3.0, 3.0)] {
            data.push(ErrorPoint::new(
                Point2D::new(x, y),
                ErrorValue::symmetric(1.0).with_x(0.3),
            ))
            .unwrap();
        }
        let bounds = data.bounds().unwrap();
        for width in [1, 3] {
            let renderer = ErrorBarRenderer::builder()
                .color(Rgb565::WHITE)
                .line_width(width)
                .cap_width(7)
                .build();
            check(&format!("error bars {width}: draw"), |d| {
                renderer.draw(&data, viewport(), d)
            });
            check(&format!("error bars {width}: with bounds"), |d| {
                renderer.draw_with_bounds(&data, viewport(), &bounds, d)
            });
        }
    }
}

// Legends (never feature-gated).

mod legend {
    use super::*;
    use embedded_charts::legend::{
        types::{CompactLegendEntry, CustomLegendEntry, StandardLegendEntry, SymbolShape},
        BackgroundStyle, DefaultLegend, DefaultLegendEntry, DefaultLegendRenderer, Legend,
        LegendEntry, LegendEntryType, LegendOrientation, LegendPosition, LegendRenderer,
        LegendStyle, StandardLegend, StandardLegendRenderer, SymbolStyle,
    };

    fn entry_types() -> [LegendEntryType<Rgb565>; 6] {
        let custom = |shape| LegendEntryType::Custom {
            color: Rgb565::YELLOW,
            shape,
            size: 9,
        };
        [
            LegendEntryType::Line {
                color: Rgb565::RED,
                width: 2,
                pattern: LinePattern::Solid,
                marker: None,
            },
            LegendEntryType::Bar {
                color: Rgb565::GREEN,
                border_color: Some(Rgb565::WHITE),
                border_width: 1,
            },
            LegendEntryType::Pie {
                color: Rgb565::BLUE,
                border_color: Some(Rgb565::WHITE),
                border_width: 1,
            },
            custom(SymbolShape::Circle),
            custom(SymbolShape::Square),
            custom(SymbolShape::Triangle),
        ]
    }

    fn style() -> LegendStyle<Rgb565> {
        LegendStyle::new().with_background(
            BackgroundStyle::new()
                .with_color(Some(Rgb565::CSS_GRAY))
                .with_border_color(Some(Rgb565::WHITE))
                .with_border_width(1),
        )
    }

    const ORIENTATIONS: [LegendOrientation; 2] =
        [LegendOrientation::Vertical, LegendOrientation::Horizontal];

    fn entry_bounds() -> Rectangle {
        Rectangle::new(Point::new(10, 10), Size::new(80, 14))
    }

    #[test]
    fn standard_legend() {
        for orientation in ORIENTATIONS {
            let mut legend = StandardLegend::new(LegendPosition::TopRight);
            for entry_type in entry_types() {
                legend
                    .add_entry(StandardLegendEntry::new("ab", entry_type).unwrap())
                    .unwrap();
            }
            legend.set_orientation(orientation);
            legend.set_style(style());
            let renderer = StandardLegendRenderer::new();
            check(&format!("standard legend {orientation:?}"), |d| {
                renderer.render(&legend, viewport(), d)
            });
            for (i, entry) in legend.entries().iter().enumerate() {
                check(&format!("standard legend entry {i}"), |d| {
                    renderer.render_entry(entry, entry_bounds(), d)
                });
            }
        }
    }

    #[test]
    fn default_legend() {
        for orientation in ORIENTATIONS {
            let mut legend = DefaultLegend::new(LegendPosition::TopRight);
            for entry_type in entry_types() {
                legend.add_entry("ab", entry_type).unwrap();
            }
            legend.set_orientation(orientation);
            legend.set_style(style());
            let renderer = DefaultLegendRenderer::new();
            check(&format!("default legend {orientation:?}"), |d| {
                renderer.render(&legend, viewport(), d)
            });
            for (i, entry) in legend.entries().iter().enumerate() {
                check(&format!("default legend entry {i}"), |d| {
                    renderer.render_entry(entry, entry_bounds(), d)
                });
            }
        }
    }

    fn check_symbol<E: LegendEntry<Rgb565>>(name: &str, entry: &E) {
        let symbol = SymbolStyle::new();
        check(name, |d| entry.render_symbol(entry_bounds(), &symbol, d));
    }

    /// Every entry type has its own `render_symbol`.
    #[test]
    fn legend_symbols() {
        for (i, t) in entry_types().into_iter().enumerate() {
            check_symbol(
                &format!("standard symbol {i}"),
                &StandardLegendEntry::new("ab", t.clone()).unwrap(),
            );
            check_symbol(
                &format!("default symbol {i}"),
                &DefaultLegendEntry::new("ab", t.clone()).unwrap(),
            );
            check_symbol(
                &format!("compact symbol {i}"),
                &CompactLegendEntry::new("ab", t.clone()).unwrap(),
            );
            check_symbol(
                &format!("custom symbol {i}"),
                &CustomLegendEntry::new("ab", t).unwrap(),
            );
        }
    }
}

/// `SimpleDashboard` only lays out viewports and has no draw function of its
/// own, so this draws into each of its panels and checks the draw that hits
/// the fault.
#[cfg(feature = "line")]
mod dashboard {
    use super::data::wave;
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        LineChart,
    };
    use embedded_charts::dashboard::SimpleDashboard;
    use embedded_charts::error::ChartResult;

    #[test]
    fn simple_dashboard_panels() {
        let data = wave();
        let chart = LineChart::builder()
            .line_color(Rgb565::GREEN)
            .background_color(Rgb565::BLACK)
            .with_grid(grid_system(LinePattern::Solid))
            .build()
            .unwrap();
        let panels = SimpleDashboard::new(2, 2, 4)
            .get_all_viewports::<4>(viewport(), 4)
            .unwrap();
        check("simple dashboard", |d| -> ChartResult<()> {
            for panel in &panels {
                chart.draw(&data, &config(), *panel, d)?;
            }
            Ok(())
        });
    }
}

#[cfg(feature = "anti-aliasing")]
mod anti_aliased_helpers {
    use super::*;
    use embedded_charts::render::aa::{
        draw_aa_polyline, draw_aa_polyline_iter, draw_aa_ring, fill_aa_circle, fill_aa_sector,
        AntiAlias,
    };

    fn aa() -> AntiAlias<Rgb565> {
        AntiAlias::over(Rgb565::BLACK)
    }

    #[test]
    fn polylines() {
        // Shallow, steep and horizontal segments.
        let points = [
            (5.0, 5.0),
            (120.0, 20.0),
            (130.0, 140.0),
            (200.0, 140.0),
            (230.0, 10.0),
        ];
        for width in [1.0, 2.5, 9.0] {
            check(&format!("aa polyline {width}"), |d| {
                draw_aa_polyline(&points, width, Rgb565::WHITE, &aa(), d)
            });
            check(&format!("aa polyline iter {width}"), |d| {
                draw_aa_polyline_iter(points.iter().copied(), width, Rgb565::WHITE, &aa(), d)
            });
        }
    }

    #[test]
    fn circles_rings_and_sectors() {
        let center = (100.3, 80.6);
        for radius in [2.0, 12.0, 70.0] {
            check(&format!("aa circle {radius}"), |d| {
                fill_aa_circle(center, radius, Rgb565::WHITE, &aa(), d)
            });
            check(&format!("aa ring {radius}"), |d| {
                draw_aa_ring(center, radius, radius * 0.6, Rgb565::WHITE, &aa(), d)
            });
            // Below and above half a turn, a wrapped sweep and a full turn.
            for (from, to) in [(0.2, 1.5), (0.2, 4.5), (4.7, 0.8), (0.0, 7.0)] {
                check(&format!("aa sector {radius} {from}..{to}"), |d| {
                    fill_aa_sector(
                        center,
                        radius,
                        radius * 0.4,
                        from,
                        to,
                        Rgb565::WHITE,
                        &aa(),
                        d,
                    )
                });
            }
        }
    }
}
