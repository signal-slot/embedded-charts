//! Every chart type with every series, viewport and explicit value range.

use crate::{
    frame::Frame,
    inputs::{self, Name, FULL, VIEWPORTS},
    Runner,
};
use core::fmt::{self, Write};
use embedded_charts::{
    chart::{ConnectionStyle, LinePattern as ConnectionPattern},
    heapless,
    prelude::*,
};

type Draw = fn(&[Point2D], Rectangle, &mut Frame) -> ChartResult<()>;
type DrawRange = fn((f32, f32), &mut Frame) -> ChartResult<()>;

/// Every chart type, some of them in several forms. `check.sh` reads the names
/// before the first `/` and requires one of each chart type.
const CHARTS: &[(&str, Draw)] = &[
    ("line", |d, v, f| line(line_builder(), d, v, f)),
    ("smoothed_line", |d, v, f| {
        line(line_builder().smooth(true).smooth_subdivisions(4), d, v, f)
    }),
    ("line_axes", line_axes),
    ("curve/linear", |d, v, f| {
        curve(InterpolationType::Linear, false, d, v, f)
    }),
    ("curve/spline", |d, v, f| {
        curve(InterpolationType::CubicSpline, false, d, v, f)
    }),
    ("curve/catmull", |d, v, f| {
        curve(InterpolationType::CatmullRom, false, d, v, f)
    }),
    ("curve/bezier", |d, v, f| {
        curve(InterpolationType::Bezier, false, d, v, f)
    }),
    ("curve/closed_spline", |d, v, f| {
        curve(InterpolationType::CubicSpline, true, d, v, f)
    }),
    ("curve/closed_catmull", |d, v, f| {
        curve(InterpolationType::CatmullRom, true, d, v, f)
    }),
    ("bar/vertical", |d, v, f| {
        bar(BarOrientation::Vertical, d, v, f)
    }),
    ("bar/horizontal", |d, v, f| {
        bar(BarOrientation::Horizontal, d, v, f)
    }),
    ("stacked_bars", stacked_bars),
    ("stacked_lines", |d, v, f| stacked_lines(false, d, v, f)),
    ("stacked_lines/smooth", |d, v, f| {
        stacked_lines(true, d, v, f)
    }),
    ("pie", |d, v, f| pie(pie_builder(), d, v, f)),
    ("donut", |d, v, f| pie(pie_builder().donut(12), d, v, f)),
    ("scatter/plain", |d, v, f| {
        scatter(ScatterChart::builder(), d, v, f)
    }),
    ("scatter/linear", |d, v, f| {
        mapped_scatter(
            SizeScaling::Linear,
            ColorMappingStrategy::ValueBased,
            d,
            v,
            f,
        )
    }),
    ("scatter/sqrt", |d, v, f| {
        mapped_scatter(
            SizeScaling::SquareRoot,
            ColorMappingStrategy::DistanceBased,
            d,
            v,
            f,
        )
    }),
    ("scatter/log", |d, v, f| {
        mapped_scatter(
            SizeScaling::Logarithmic,
            ColorMappingStrategy::IndexBased,
            d,
            v,
            f,
        )
    }),
    ("gauge", |d, v, f| {
        gauge(GaugeType::Semicircle, (0.0, 10.0), d, v, f)
    }),
    ("gauge/full", |d, v, f| {
        gauge(GaugeType::FullCircle, (0.0, 10.0), d, v, f)
    }),
    ("heatmap", |d, v, f| heatmap(None, d, v, f)),
    ("box_plot", |d, v, f| box_plot(None, d, v, f)),
    // The numbers as points, as the length of the bars, and as both.
    ("error_bars/point", |d, v, f| {
        error_bars(|_| ErrorValue::symmetric(1.0).with_x(0.3), |p| p, d, v, f)
    }),
    ("error_bars/length", |d, v, f| {
        error_bars(
            |p| ErrorValue::asymmetric(p.y, 1.0).with_x_asymmetric(0.3, p.x),
            |_| Point2D::new(2.0, 5.0),
            d,
            v,
            f,
        )
    }),
    ("error_bars/both", |d, v, f| {
        error_bars(|p| ErrorValue::symmetric(p.y).with_x(p.x), |p| p, d, v, f)
    }),
    #[cfg(feature = "floating-point")]
    ("line/aa", |d, v, f| {
        line(line_builder().anti_alias(Rgb565::BLACK), d, v, f)
    }),
    #[cfg(feature = "floating-point")]
    ("smoothed_line/aa", |d, v, f| {
        let b = line_builder().smooth(true).smooth_subdivisions(4);
        line(b.anti_alias(Rgb565::BLACK), d, v, f)
    }),
    #[cfg(feature = "floating-point")]
    ("pie/aa", |d, v, f| {
        pie(pie_builder().anti_alias(Rgb565::BLACK), d, v, f)
    }),
    #[cfg(feature = "floating-point")]
    ("donut/aa", |d, v, f| {
        pie(pie_builder().donut(12).anti_alias(Rgb565::BLACK), d, v, f)
    }),
    #[cfg(feature = "floating-point")]
    ("scatter/aa", |d, v, f| {
        scatter(ScatterChart::builder().anti_alias(Rgb565::BLACK), d, v, f)
    }),
];

/// Charts that take the ends of a value range.
const RANGED: &[(&str, DrawRange)] = &[
    ("gauge", |r, f| {
        gauge(GaugeType::ThreeQuarter, r, &ordinary(), FULL, f)
    }),
    ("heatmap", |r, f| heatmap(Some(r), &ordinary(), FULL, f)),
    ("box_plot", |r, f| box_plot(Some(r), &ordinary(), FULL, f)),
    ("error_bars/x", |r, f| bounded_error_bars(r, (0.0, 10.0), f)),
    ("error_bars/y", |r, f| bounded_error_bars((0.0, 6.0), r, f)),
];

pub fn run<W: Write>(r: &mut Runner<W>) -> fmt::Result {
    for &(chart, draw) in CHARTS {
        for (name, points) in inputs::series() {
            r.case(format_args!("{chart}/{name}"), |frame, _| {
                draw(&points, FULL, frame)
            })?;
        }
        for (name, viewport) in VIEWPORTS {
            for (data, points) in inputs::series().filter(|s| {
                matches!(
                    s.0,
                    Name::Set("ordinary" | "empty" | "y_ends" | "mixed") | Name::Place("y2", "nan")
                )
            }) {
                r.case(format_args!("{chart}/{data}/view={name}"), |frame, _| {
                    draw(&points, viewport, frame)
                })?;
            }
        }
    }
    for &(chart, draw) in RANGED {
        for ((min, a), (max, b)) in inputs::ranges() {
            r.case(format_args!("{chart}/range={min}..{max}"), |frame, _| {
                draw((a, b), frame)
            })?;
        }
    }
    r.case(format_args!("heatmap/no_cells"), |frame, _| {
        heatmap_builder()?
            .build()?
            .draw(&HeatmapData::<0, 0>::new(), FULL, frame)
    })
}

/// The ordinary series.
fn ordinary() -> inputs::Points {
    inputs::series().next().map(|s| s.1).unwrap_or_default()
}

type Series = StaticDataSeries<Point2D, 256>;

fn to_series(points: &[Point2D]) -> ChartResult<Series> {
    let mut data = Series::new();
    data.extend(points.iter().copied())?;
    Ok(data)
}

const MARGINS: Margins = Margins::all(3);

const MARKERS: MarkerStyle<Rgb565> = MarkerStyle {
    shape: MarkerShape::Diamond,
    size: 5,
    color: Rgb565::YELLOW,
    visible: true,
};

fn line_builder() -> LineChartBuilder<Rgb565> {
    LineChart::builder()
        .line_color(Rgb565::RED)
        .line_width(2)
        .fill_area(Rgb565::BLUE)
        .with_markers(MARKERS)
        .margins(MARGINS)
}

fn line(
    builder: LineChartBuilder<Rgb565>,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let chart = builder.build()?;
    chart.draw(&to_series(points)?, chart.config(), viewport, frame)
}

/// With axes and grid. The ranges are ordinary, so the points can be far outside.
fn line_axes(points: &[Point2D], viewport: Rectangle, frame: &mut Frame) -> ChartResult<()> {
    use embedded_charts::{axes::builder::presets, grid::GridSpacing, grid::GridSystem};
    let builder = line_builder()
        .margins(Margins::new(4, 4, 12, 20))
        .with_x_axis(presets::x_axis_bottom(0.0, 5.0).build()?)
        .with_y_axis(presets::y_axis_left(0.0, 10.0).build()?)
        .with_grid(
            GridSystem::builder()
                .horizontal_linear(GridSpacing::Pixels(9))
                .vertical_linear(GridSpacing::Pixels(13))
                .build(),
        );
    line(builder, points, viewport, frame)
}

fn curve(
    interpolation: InterpolationType,
    closed: bool,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let chart = CurveChart::builder()
        .interpolation_type(interpolation)
        .subdivisions(4)
        .closed(closed)
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .fill_area(Rgb565::BLUE)
        .with_markers(MARKERS)
        .margins(MARGINS)
        .build()?;
    chart.draw(&to_series(points)?, chart.config(), viewport, frame)
}

fn bar(
    orientation: BarOrientation,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let chart = BarChart::builder()
        .orientation(orientation)
        .colors(&[Rgb565::RED, Rgb565::GREEN])
        .with_border(BorderStyle::new(LineStyle::solid(Rgb565::WHITE)))
        .build()?;
    chart.draw(&to_series(points)?, chart.config(), viewport, frame)
}

/// Two layers of the same points between ordinary ones.
fn layers(points: &[Point2D]) -> ChartResult<StackedData<Point2D, 256>> {
    let mut data = StackedData::new();
    data.add_layer(to_series(points)?, "a", Rgb565::RED)?;
    data.add_layer(
        to_series(&ordinary()[..points.len().min(6)])?,
        "b",
        Rgb565::GREEN,
    )?;
    data.add_layer(to_series(points)?, "c", Rgb565::BLUE)?;
    Ok(data)
}

fn stacked_bars(points: &[Point2D], viewport: Rectangle, frame: &mut Frame) -> ChartResult<()> {
    let chart = AnimatedStackedBarChart::<Rgb565>::builder()
        .margins(MARGINS)
        .build()?;
    chart.draw(&layers(points)?, chart.config(), viewport, frame)
}

fn stacked_lines(
    smooth: bool,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let chart = AnimatedStackedLineChart::<Rgb565>::builder()
        .smooth_lines(smooth)
        .margins(MARGINS)
        .build()?;
    chart.draw(&layers(points)?, chart.config(), viewport, frame)
}

fn pie_builder() -> PieChartBuilder<Rgb565> {
    PieChart::builder().radius(28).colors(&[
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::CYAN,
    ])
}

fn pie(
    builder: PieChartBuilder<Rgb565>,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let chart = builder.build()?;
    chart.draw(&to_series(points)?, chart.config(), viewport, frame)
}

fn scatter(
    builder: ScatterChartBuilder<Rgb565>,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let chart = builder
        .point_color(Rgb565::CYAN)
        .point_size(5)
        .margins(MARGINS)
        .build()?;
    chart.draw(&to_series(points)?, chart.config(), viewport, frame)
}

fn mapped_scatter(
    scaling: SizeScaling,
    strategy: ColorMappingStrategy,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let colors = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];
    let builder = ScatterChart::builder()
        .with_size_mapping(SizeMapping {
            min_size: 2,
            max_size: 12,
            scaling,
        })
        .with_color_mapping(ColorMapping {
            colors: colors.into_iter().collect::<heapless::Vec<_, 16>>(),
            strategy,
        })
        .with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: 3,
            strategy: CollisionStrategy::Offset,
        })
        .with_connections(ConnectionStyle {
            color: Rgb565::WHITE,
            width: 1,
            pattern: ConnectionPattern::Dashed,
        });
    scatter(builder, points, viewport, frame)
}

/// Shows the third point, or the only one, and has a zone that ends there.
fn gauge(
    gauge_type: GaugeType,
    (min, max): (f32, f32),
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    let point = points.get(2).or(points.first());
    if let Some(&p) = point {
        data.push(p)?;
    }
    let end = point.map_or(8.0, |p| p.y);
    let chart = GaugeChart::builder()
        .gauge_type(gauge_type)
        .value_range(min, max)
        .radius(28)
        .needle_style(NeedleShape::Arrow, Rgb565::WHITE, 0.8, 3)
        .clear_threshold_zones()
        .add_threshold_zone(2.0, end, Rgb565::GREEN)
        .add_threshold_zone(end, 9.0, Rgb565::RED)
        .build()?;
    chart.draw(&data, chart.config(), viewport, frame)
}

fn heatmap_builder() -> ChartResult<HeatmapChartBuilder<Rgb565, 8>> {
    let ramp = ColorRamp::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED])?;
    Ok(HeatmapChart::<Rgb565, 8>::builder()
        .ramp(ramp)
        .cell_gap(1)
        .margins(MARGINS))
}

/// The values of the points in a grid of four columns; cells can stay unset.
fn heatmap(
    range: Option<(f32, f32)>,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let mut data = HeatmapData::<4, 3>::new();
    for (i, p) in points.iter().enumerate() {
        data.set(i % 4, i / 4, p.y)?;
    }
    let mut builder = heatmap_builder()?;
    if let Some((min, max)) = range {
        builder = builder.value_range(min, max);
    }
    builder.build()?.draw(&data, viewport, frame)
}

/// A box of the values of the points beside an ordinary one.
fn box_plot(
    range: Option<(f32, f32)>,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let mut data = BoxPlotData::<4>::new();
    for points in [&ordinary()[..], points] {
        let mut samples: heapless::Vec<f32, { inputs::POINTS }> =
            points.iter().map(|p| p.y).collect();
        data.push(BoxPlotStats::from_samples(&mut samples)?)?;
    }
    let mut builder = BoxPlotChart::<Rgb565>::builder()
        .box_color(Rgb565::BLUE)
        .median_color(Rgb565::RED)
        .whisker_color(Rgb565::WHITE)
        .margins(MARGINS);
    if let Some((min, max)) = range {
        builder = builder.value_range(min, max);
    }
    builder.build()?.draw(&data, viewport, frame)
}

fn error_data(
    error: fn(Point2D) -> ErrorValue,
    point: fn(Point2D) -> Point2D,
    points: &[Point2D],
) -> ChartResult<ErrorBarData<16>> {
    let mut data = ErrorBarData::new();
    for &p in points {
        data.push(ErrorPoint::new(point(p), error(p)))?;
    }
    Ok(data)
}

fn error_bars(
    error: fn(Point2D) -> ErrorValue,
    point: fn(Point2D) -> Point2D,
    points: &[Point2D],
    viewport: Rectangle,
    frame: &mut Frame,
) -> ChartResult<()> {
    let chart = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::MAGENTA)
        .cap_width(5)
        .margins(MARGINS)
        .build();
    chart.draw(&error_data(error, point, points)?, viewport, frame)
}

fn bounded_error_bars(x: (f32, f32), y: (f32, f32), frame: &mut Frame) -> ChartResult<()> {
    let error = |_| ErrorValue::symmetric(1.0).with_x(0.3);
    let chart = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::MAGENTA)
        .cap_width(5)
        .margins(MARGINS)
        .bounds(DataBounds {
            min_x: x.0,
            max_x: x.1,
            min_y: y.0,
            max_y: y.1,
        })
        .build();
    chart.draw(&error_data(error, |p| p, &ordinary())?, FULL, frame)
}
