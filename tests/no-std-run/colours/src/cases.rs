//! One function per row of the table in README.md, with fixed inputs.

use embedded_charts::{
    axes::{
        Axis, AxisOrientation, AxisPosition, AxisStyle, LabelStyle, LinearAxisBuilder, TickStyle,
    },
    chart::{
        traits::Margins, AnimatedStackedBarChart, AnimatedStackedLineChart, BarChart, BoxPlotChart,
        BoxPlotData, BoxPlotStats, Chart, ChartBuilder, ChartConfig, ColorRamp, CurveChart,
        ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue, GaugeChart, HeatmapChart,
        HeatmapData, LineChart, MarkerShape, MarkerStyle, NeedleShape, PieChart, ScatterChart,
        StackedData,
    },
    data::{Point2D, StaticDataSeries},
    error::ChartResult,
    grid::{
        GridContainer, GridSpacing, GridStyle, GridSystem, LinearGrid, MajorGridStyle,
        MinorGridStyle,
    },
    legend::{
        LegendBuilder, LegendRenderer, LegendStyle, StandardLegendBuilder, StandardLegendRenderer,
        TextStyle,
    },
    style::LineStyle,
};
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor, WebColors},
    prelude::*,
    primitives::Rectangle,
};

use crate::{Colour, Frame, HEIGHT, WIDTH};

type Draw<C> = fn(&mut Frame<C>) -> ChartResult<()>;
type Series = StaticDataSeries<Point2D, 256>;

const VALUES: [f32; 6] = [10.0, 40.0, 25.0, 70.0, 55.0, 90.0];

/// Every case, in the order of the table in README.md.
pub(crate) fn all<C: Colour>() -> &'static [(&'static str, Draw<C>)] {
    &[
        ("line", line),
        ("smooth-line", smooth_line),
        ("curve", curve),
        ("bar", bar),
        ("pie", pie),
        ("donut", donut),
        ("scatter", scatter),
        ("gauge", gauge),
        ("stacked-bar", stacked_bar),
        ("stacked-line", stacked_line),
        ("heatmap", heatmap),
        ("box-plot", box_plot),
        ("error-bars", error_bars),
        ("axes", axes),
        ("grid", grid),
        ("legend", legend),
    ]
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(WIDTH, HEIGHT))
}

fn config<C: PixelColor>() -> ChartConfig<C> {
    ChartConfig {
        margins: Margins::all(4),
        ..ChartConfig::default()
    }
}

fn series(values: &[f32]) -> ChartResult<Series> {
    let mut data = Series::new();
    for (i, &v) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, v))?;
    }
    Ok(data)
}

fn markers<C: Colour>() -> MarkerStyle<C> {
    MarkerStyle {
        shape: MarkerShape::Circle,
        size: 4,
        color: C::INK,
        visible: true,
    }
}

fn line<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let chart = LineChart::builder()
        .line_color(C::INK)
        .with_markers(markers())
        .build()?;
    chart.draw(&series(&VALUES)?, &config(), viewport(), frame)
}

fn smooth_line<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let chart = LineChart::builder()
        .line_color(C::INK)
        .line_width(2)
        .fill_area(C::THIRD)
        .smooth(true)
        .smooth_subdivisions(6)
        .build()?;
    chart.draw(&series(&VALUES)?, &config(), viewport(), frame)
}

fn curve<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let chart = CurveChart::builder()
        .line_color(C::INK)
        .subdivisions(8)
        .with_markers(markers())
        .build()?;
    chart.draw(&series(&VALUES)?, &config(), viewport(), frame)
}

fn bar<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let chart = BarChart::builder().colors(&[C::INK, C::THIRD]).build()?;
    chart.draw(&series(&VALUES)?, &config(), viewport(), frame)
}

fn pie_of<C: Colour>(frame: &mut Frame<C>, inner: Option<u32>) -> ChartResult<()> {
    let builder = PieChart::builder()
        .radius(28)
        .colors(&[C::INK, C::SECOND, C::THIRD]);
    let chart = match inner {
        Some(radius) => builder.donut(radius).build()?,
        None => builder.build()?,
    };
    chart.draw(
        &series(&[30.0, 25.0, 20.0, 15.0, 10.0])?,
        &config(),
        viewport(),
        frame,
    )
}

fn pie<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    pie_of(frame, None)
}

fn donut<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    pie_of(frame, Some(14))
}

fn scatter<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let chart = ScatterChart::builder()
        .point_color(C::INK)
        .point_size(5)
        .build()?;
    chart.draw(&series(&VALUES)?, &config(), viewport(), frame)
}

fn gauge<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let chart = GaugeChart::builder()
        .radius(24)
        .needle_style(NeedleShape::Line, C::INK, 0.75, 1)
        .add_threshold_zone(0.0, 60.0, C::THIRD)
        .add_threshold_zone(60.0, 100.0, C::INK)
        .build()?;
    let mut data: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
    data.push(Point2D::new(0.0, 35.0))?;
    chart.draw(&data, &config(), viewport(), frame)
}

/// Three layers. The layer colours of the public API are `Rgb565`; the chart
/// converts them to the target's colour type.
fn layers() -> ChartResult<StackedData<Point2D, 256>> {
    let mut data = StackedData::new();
    data.add_layer(series(&[10.0, 20.0, 15.0, 30.0])?, "a", Rgb565::WHITE)?;
    data.add_layer(series(&[15.0, 10.0, 25.0, 20.0])?, "b", Rgb565::CSS_ORANGE)?;
    data.add_layer(series(&[5.0, 25.0, 10.0, 15.0])?, "c", Rgb565::YELLOW)?;
    Ok(data)
}

fn stacked_bar<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let chart = AnimatedStackedBarChart::<C>::new();
    chart.draw(&layers()?, &config(), viewport(), frame)
}

fn stacked_line<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let chart = AnimatedStackedLineChart::<C>::new();
    chart.draw(&layers()?, &config(), viewport(), frame)
}

fn heatmap<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let ramp: ColorRamp<C, 4> =
        ColorRamp::from_colors(&[C::default(), C::THIRD, C::SECOND, C::INK])?;
    let chart = HeatmapChart::builder()
        .ramp(ramp)
        .cell_gap(1)
        .margins(Margins::all(4))
        .build()?;
    let data = HeatmapData::from_rows([
        [0.0, 1.0, 2.0, 3.0],
        [3.0, 2.0, 1.0, 0.0],
        [1.5, 3.0, 0.5, 2.5],
    ]);
    chart.draw(&data, viewport(), frame)
}

fn box_plot<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let chart = BoxPlotChart::builder()
        .box_color(C::THIRD)
        .median_color(C::SECOND)
        .whisker_color(C::INK)
        .build()?;
    let mut data: BoxPlotData<3> = BoxPlotData::new();
    data.push(BoxPlotStats::new(5.0, 20.0, 35.0, 50.0, 70.0)?)?;
    data.push(BoxPlotStats::new(15.0, 30.0, 55.0, 65.0, 90.0)?)?;
    data.push(BoxPlotStats::new(0.0, 10.0, 20.0, 45.0, 60.0)?)?;
    chart.draw(&data, viewport(), frame)
}

fn error_bars<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let renderer = ErrorBarRenderer::builder()
        .color(C::INK)
        .cap_width(5)
        .margins(Margins::all(4))
        .build();
    let mut data: ErrorBarData<6> = ErrorBarData::new();
    for (i, &v) in VALUES.iter().enumerate() {
        let error = ErrorValue::asymmetric(5.0, 8.0).with_x(0.25);
        data.push(ErrorPoint::new(Point2D::new(i as f32, v), error))?;
    }
    renderer.draw(&data, viewport(), frame)
}

/// Axis labels and legend text are always `Rgb565::BLACK`, whatever the
/// label and text styles say, so these two cases draw dark on light paper:
/// on a black frame the text could not be checked.
fn dark<C: Colour>() -> C {
    C::default()
}

fn axes<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    frame.clear_to(C::INK);
    let style = AxisStyle::new()
        .with_axis_line(LineStyle::solid(dark::<C>()))
        .with_major_ticks(TickStyle::new(dark::<C>(), 3))
        .with_minor_ticks(TickStyle::new(C::THIRD, 2))
        .with_labels(LabelStyle::new(dark::<C>()));
    // Room below and to the left for the labels.
    let plot = Rectangle::new(Point::new(24, 8), Size::new(96, 36));
    let x = LinearAxisBuilder::<f32, C>::new(AxisOrientation::Horizontal, AxisPosition::Bottom)
        .range(0.0, 10.0)
        .tick_count(5)
        .style(style.clone())
        .build()?;
    let y = LinearAxisBuilder::<f32, C>::new(AxisOrientation::Vertical, AxisPosition::Left)
        .range(0.0, 100.0)
        .tick_count(4)
        .style(style)
        .build()?;
    x.draw(plot, frame)?;
    y.draw(plot, frame)
}

/// Solid horizontal and dashed vertical lines. The lines of a `GridSystem`
/// carry their own style, so it is set on each.
fn grid<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    let style = |major: MajorGridStyle<C>| {
        GridStyle::from_parts(major, MinorGridStyle::new(LineStyle::solid(C::THIRD)))
    };
    let horizontal = LinearGrid::horizontal(GridSpacing::Pixels(12))
        .with_style(style(MajorGridStyle::new(LineStyle::solid(C::INK))));
    let vertical = LinearGrid::vertical(GridSpacing::Pixels(16))
        .with_style(style(MajorGridStyle::new(LineStyle::dashed(C::THIRD))));
    let mut grid = GridSystem::new();
    grid.set_horizontal_grid(GridContainer::Linear(horizontal));
    grid.set_vertical_grid(GridContainer::Linear(vertical));
    grid.draw(viewport(), frame)
}

fn legend<C: Colour>(frame: &mut Frame<C>) -> ChartResult<()> {
    frame.clear_to(C::INK);
    let style = LegendStyle::new().with_text(TextStyle::new().with_color(dark::<C>()));
    let legend = StandardLegendBuilder::new()
        .style(style)
        .add_line_entry("temp", dark::<C>())?
        .add_bar_entry("load", C::SECOND)?
        .add_pie_entry("disk", dark::<C>())?
        .build()?;
    StandardLegendRenderer::new().render(&legend, viewport(), frame)
}
