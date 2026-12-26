//! The scenes: one function per case, so their data does not share a stack
//! frame.
use crate::{Run, HEIGHT, WIDTH};
use core::fmt;
use embedded_charts::axes::{Axis, AxisOrientation, AxisPosition, AxisStyle, LinearAxis};
use embedded_charts::chart::{
    traits::{Chart, ChartBuilder, ChartConfig, Margins},
    AnimatedStackedBarChart, AnimatedStackedLineChart, BarChart, BoxPlotChart, BoxPlotData,
    BoxPlotStats, ColorRamp, CurveChart, ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue,
    GaugeChart, GaugeType, HeatmapChart, HeatmapData, LabelStyle, LineChart, LineChartBuilder,
    MarkerShape, MarkerStyle, NeedleShape, PieChart, PieChartBuilder, PointShape, ScatterChart,
    StackedData,
};
use embedded_charts::dashboard::SimpleDashboard;
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_charts::grid::{GridSpacing, GridSystem};
use embedded_charts::legend::{
    LegendBuilder, LegendPosition, LegendRenderer, StandardLegendBuilder, StandardLegendRenderer,
};
use embedded_charts::style::{BorderStyle, LineStyle};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

type Series = StaticDataSeries<Point2D, 256>;

const COLORS: [Rgb565; 4] = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE, Rgb565::YELLOW];

fn series(values: &[f32]) -> Series {
    let mut series = Series::new();
    for (i, v) in values.iter().enumerate() {
        series.push(Point2D::new(i as f32, *v)).unwrap();
    }
    series
}

fn gauge_value() -> StaticDataSeries<Point2D, 1> {
    let mut data = StaticDataSeries::new();
    data.push(Point2D::new(0.0, 50.0)).unwrap();
    data
}

fn wave() -> Series {
    series(&[10.0, 60.0, 30.0, 90.0, 45.0, 70.0])
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(WIDTH, HEIGHT))
}

fn plot() -> Rectangle {
    Rectangle::new(Point::new(30, 15), Size::new(115, 85))
}

fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        title: Some("Title".try_into().unwrap()),
        background_color: Some(Rgb565::BLACK),
        margins: Margins::new(15, 10, 20, 30),
        show_grid: true,
        grid_color: Some(Rgb565::WHITE),
    }
}

fn axis(orientation: AxisOrientation, position: AxisPosition) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 100.0, orientation, position)
        .with_style(AxisStyle::new().with_axis_line(LineStyle::solid(Rgb565::WHITE)))
        .show_line(true)
        .show_ticks(true)
        .show_labels(true)
}

fn x_axis() -> LinearAxis<f32, Rgb565> {
    axis(AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn y_axis() -> LinearAxis<f32, Rgb565> {
    axis(AxisOrientation::Vertical, AxisPosition::Left)
}

fn grid_system() -> GridSystem<Rgb565> {
    GridSystem::builder()
        .horizontal_linear(GridSpacing::Pixels(20))
        .vertical_linear(GridSpacing::Pixels(30))
        .build()
}

fn full_line() -> LineChartBuilder<Rgb565> {
    LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .fill_area(Rgb565::BLUE)
        .with_markers(MarkerStyle {
            shape: MarkerShape::Circle,
            size: 5,
            color: Rgb565::YELLOW,
            visible: true,
        })
        .with_grid(grid_system())
        .with_x_axis(x_axis())
        .with_y_axis(y_axis())
        .with_title("Line")
}

pub(crate) fn all(run: &mut Run<'_>) -> fmt::Result {
    line(run)?;
    smoothed_line(run)?;
    curve(run)?;
    bar(run)?;
    stacked_bar(run)?;
    stacked_line(run)?;
    pie(run)?;
    donut(run)?;
    scatter(run)?;
    gauge(run)?;
    heatmap(run)?;
    box_plot(run)?;
    error_bars(run)?;
    axes(run)?;
    grid(run)?;
    legend(run)?;
    dashboard(run)
}

#[inline(never)]
fn line(run: &mut Run<'_>) -> fmt::Result {
    let data = wave();
    let chart = full_line().build().unwrap();
    run.case("line", |d| chart.draw(&data, &config(), viewport(), d))
}

#[inline(never)]
fn smoothed_line(run: &mut Run<'_>) -> fmt::Result {
    let data = wave();
    let chart = full_line()
        .smooth(true)
        .smooth_subdivisions(4)
        .build()
        .unwrap();
    run.case("smoothed-line", |d| {
        chart.draw(&data, &config(), viewport(), d)
    })
}

#[inline(never)]
fn curve(run: &mut Run<'_>) -> fmt::Result {
    let data = wave();
    let chart = CurveChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .fill_area(Rgb565::BLUE)
        .with_grid(grid_system())
        .with_x_axis(x_axis())
        .with_y_axis(y_axis())
        .with_title("Curve")
        .build()
        .unwrap();
    run.case("curve", |d| chart.draw(&data, &config(), viewport(), d))
}

#[inline(never)]
fn bar(run: &mut Run<'_>) -> fmt::Result {
    let data = wave();
    let chart = BarChart::builder()
        .colors(&[Rgb565::RED, Rgb565::GREEN])
        .with_border(BorderStyle::new(LineStyle::solid(Rgb565::WHITE)))
        .with_title("Bar")
        .background_color(Rgb565::BLACK)
        .build()
        .unwrap();
    run.case("bar", |d| chart.draw(&data, &config(), viewport(), d))
}

fn stacked_data() -> StackedData<Point2D, 256> {
    let mut stacked = StackedData::new();
    stacked.add_layer(wave(), "a", Rgb565::RED).unwrap();
    stacked
        .add_layer(
            series(&[20.0, 10.0, 40.0, 15.0, 30.0, 25.0]),
            "b",
            Rgb565::GREEN,
        )
        .unwrap();
    stacked
}

#[inline(never)]
fn stacked_bar(run: &mut Run<'_>) -> fmt::Result {
    let data = stacked_data();
    let chart = AnimatedStackedBarChart::builder()
        .spacing(4)
        .with_title("Stacked")
        .background_color(Rgb565::BLACK)
        .build()
        .unwrap();
    run.case("stacked-bar", |d| {
        chart.draw(&data, &config(), viewport(), d)
    })
}

#[inline(never)]
fn stacked_line(run: &mut Run<'_>) -> fmt::Result {
    let data = stacked_data();
    let chart = AnimatedStackedLineChart::builder()
        .line_width(2)
        .smooth_lines(true)
        .with_title("Stacked")
        .background_color(Rgb565::BLACK)
        .build()
        .unwrap();
    run.case("stacked-line", |d| {
        chart.draw(&data, &config(), viewport(), d)
    })
}

fn full_pie() -> PieChartBuilder<Rgb565> {
    PieChart::builder()
        .radius(40)
        .colors(&COLORS)
        .with_border(BorderStyle::new(LineStyle::solid(Rgb565::WHITE)))
        .labels(LabelStyle::default())
        .with_title("Pie")
        .background_color(Rgb565::BLACK)
}

fn pie_case(run: &mut Run<'_>, name: &str, builder: PieChartBuilder<Rgb565>) -> fmt::Result {
    let data = series(&[40.0, 30.0, 20.0, 10.0]);
    let chart = builder.build().unwrap();
    run.case(name, |d| chart.draw(&data, &config(), viewport(), d))
}

#[inline(never)]
fn pie(run: &mut Run<'_>) -> fmt::Result {
    pie_case(run, "pie", full_pie())
}

#[inline(never)]
fn donut(run: &mut Run<'_>) -> fmt::Result {
    pie_case(run, "donut", full_pie().donut(20))
}

#[inline(never)]
fn scatter(run: &mut Run<'_>) -> fmt::Result {
    let data = wave();
    let chart = ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_size(8)
        .point_color(Rgb565::RED)
        .with_grid(grid_system())
        .with_title("Scatter")
        .build()
        .unwrap();
    run.case("scatter", |d| chart.draw(&data, &config(), viewport(), d))
}

#[inline(never)]
fn gauge(run: &mut Run<'_>) -> fmt::Result {
    let data = gauge_value();
    let chart = GaugeChart::builder()
        .gauge_type(GaugeType::ThreeQuarter)
        .radius(45)
        .needle_style(NeedleShape::Arrow, Rgb565::WHITE, 0.8, 3)
        .add_threshold_zone(70.0, 100.0, Rgb565::RED)
        .with_title("Gauge")
        .build()
        .unwrap();
    run.case("gauge", |d| chart.draw(&data, &config(), viewport(), d))
}

#[inline(never)]
fn heatmap(run: &mut Run<'_>) -> fmt::Result {
    let data = HeatmapData::from_rows([[0.0, 1.0, 2.0], [3.0, 4.0, 5.0]]);
    let ramp: ColorRamp<Rgb565, 8> = ColorRamp::from_colors(&[Rgb565::BLUE, Rgb565::RED]).unwrap();
    let chart = HeatmapChart::builder()
        .ramp(ramp)
        .cell_gap(2)
        .cell_border(Rgb565::WHITE, 1)
        .background(Rgb565::BLACK)
        .build()
        .unwrap();
    run.case("heatmap", |d| chart.draw(&data, viewport(), d))
}

#[inline(never)]
fn box_plot(run: &mut Run<'_>) -> fmt::Result {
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
    run.case("box-plot", |d| chart.draw(&data, viewport(), d))
}

#[inline(never)]
fn error_bars(run: &mut Run<'_>) -> fmt::Result {
    let mut data = ErrorBarData::<4>::new();
    for (x, y) in [(1.0, 2.0), (2.0, 5.0), (3.0, 3.0)] {
        data.push(ErrorPoint::new(
            Point2D::new(x, y),
            ErrorValue::symmetric(1.0).with_x(0.3),
        ))
        .unwrap();
    }
    let renderer = ErrorBarRenderer::builder()
        .color(Rgb565::WHITE)
        .line_width(2)
        .cap_width(7)
        .build();
    run.case("error-bars", |d| renderer.draw(&data, plot(), d))
}

#[inline(never)]
fn axes(run: &mut Run<'_>) -> fmt::Result {
    let (x, y) = (x_axis(), y_axis());
    run.case("axes", |d| {
        x.draw(plot(), d)?;
        y.draw(plot(), d)
    })
}

#[inline(never)]
fn grid(run: &mut Run<'_>) -> fmt::Result {
    let grid = grid_system();
    run.case("grid", |d| grid.draw(plot(), d))
}

#[inline(never)]
fn legend(run: &mut Run<'_>) -> fmt::Result {
    let legend = StandardLegendBuilder::<Rgb565>::new()
        .position(LegendPosition::TopRight)
        .professional_style()
        .add_line_entry("line", Rgb565::RED)
        .and_then(|b| b.add_bar_entry("bar", Rgb565::GREEN))
        .and_then(|b| b.add_pie_entry("pie", Rgb565::BLUE))
        .and_then(|b| b.build())
        .unwrap();
    let renderer = StandardLegendRenderer::new();
    run.case("legend", |d| renderer.render(&legend, viewport(), d))
}

/// `SimpleDashboard` only lays out viewports and has no draw function, so this
/// is a line, a bar, a pie and a gauge chart drawn into its four panels, the
/// first error passed on.
#[inline(never)]
fn dashboard(run: &mut Run<'_>) -> fmt::Result {
    let data = wave();
    let value = gauge_value();
    let line = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .background_color(Rgb565::BLACK)
        .build()
        .unwrap();
    let bar = BarChart::builder().colors(&[Rgb565::RED]).build().unwrap();
    let pie = PieChart::builder()
        .radius(20)
        .colors(&COLORS)
        .build()
        .unwrap();
    let gauge = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .radius(22)
        .build()
        .unwrap();
    let panels = SimpleDashboard::new(2, 2, 4)
        .get_all_viewports::<4>(viewport(), 4)
        .unwrap();
    let config = ChartConfig {
        title: None,
        background_color: None,
        margins: Margins::new(2, 2, 2, 2),
        show_grid: false,
        grid_color: None,
    };
    run.case("dashboard", |d| {
        line.draw(&data, &config, panels[0], d)?;
        bar.draw(&data, &config, panels[1], d)?;
        pie.draw(&data, &config, panels[2], d)?;
        gauge.draw(&value, &config, panels[3], d)
    })
}
