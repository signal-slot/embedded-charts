//! The scenarios. Inputs go through `black_box`, so that the compiler cannot
//! work a chart out in advance.

use crate::Frame;
use core::hint::black_box;
use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::{
    BoxPlotChart, BoxPlotData, BoxPlotStats, ColorRamp, ErrorBarData, ErrorBarRenderer, ErrorPoint,
    ErrorValue, HeatmapChart, HeatmapData,
};
use embedded_charts::grid::{GridContainer, GridOrientation, GridSpacing, GridSystem, LinearGrid};
use embedded_charts::legend::{
    LegendBuilder, LegendRenderer, StandardLegendBuilder, StandardLegendRenderer,
};
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Dimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
    Pixel,
};

/// One chart.
pub struct Scenario {
    /// The name in the output.
    pub name: &'static str,
    pub(crate) draw: fn(&mut Frame) -> bool,
}

macro_rules! scenarios {
    ($($name:ident),* $(,)?) => {
        /// Every scenario, in the order it is run. check.sh has its own list of
        /// the names, so that none can disappear from both sides unnoticed.
        pub static SCENARIOS: &[Scenario] = &[
            $(Scenario { name: stringify!($name), draw: $name }),*
        ];
    };
}

scenarios![
    line,
    line_smooth,
    curve,
    bar,
    bar_horizontal,
    stacked_bars,
    stacked_lines,
    pie,
    donut,
    scatter,
    gauge_semi_zones,
    gauge_semi_clear,
    gauge_quarters_zones,
    gauge_quarters_clear,
    gauge_circle_zones,
    gauge_circle_clear,
    heatmap,
    box_plot,
    error_bars,
    axes_grid_legend,
];

/// Y values at x = 0, 1, 2, ...
const VALUES: [f32; 10] = [3.0, 7.5, 5.25, 12.0, 9.5, 15.75, 11.0, 18.5, 14.25, 8.0];

/// Slice sizes, one of them thin.
const SLICES: [f32; 6] = [23.0, 4.0, 17.5, 1.25, 30.0, 12.75];

const COLORS: [Rgb565; 6] = [
    Rgb565::RED,
    Rgb565::GREEN,
    Rgb565::BLUE,
    Rgb565::YELLOW,
    Rgb565::MAGENTA,
    Rgb565::CYAN,
];

fn series(values: &[f32]) -> Option<StaticDataSeries<Point2D, 256>> {
    let mut data = StaticDataSeries::new();
    let mut x = 0.0;
    for &y in values {
        data.push(Point2D::new(x, y)).ok()?;
        x += 1.0;
    }
    Some(data)
}

/// Draws a chart of `values` over the whole frame.
fn chart<T>(frame: &mut Frame, values: &[f32], chart: ChartResult<T>) -> bool
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
    T: HasConfig,
{
    let (Some(data), Ok(chart)) = (series(values), chart) else {
        return false;
    };
    let viewport = black_box(frame.bounding_box());
    chart
        .draw(&data, chart.chart_config(), viewport, frame)
        .is_ok()
}

/// The `config()` that each chart type has as a method of its own.
trait HasConfig {
    fn chart_config(&self) -> &ChartConfig<Rgb565>;
}

macro_rules! has_config {
    ($($type:ty),*) => {$(
        impl HasConfig for $type {
            fn chart_config(&self) -> &ChartConfig<Rgb565> {
                self.config()
            }
        }
    )*};
}

has_config!(
    LineChart<Rgb565>,
    CurveChart<Rgb565>,
    BarChart<Rgb565>,
    PieChart<Rgb565>,
    ScatterChart<Rgb565>
);

fn line(frame: &mut Frame) -> bool {
    let built = LineChart::builder()
        .line_color(black_box(Rgb565::GREEN))
        .line_width(black_box(2))
        .fill_area(Rgb565::BLUE)
        .build();
    chart(frame, &black_box(VALUES), built)
}

fn line_smooth(frame: &mut Frame) -> bool {
    let built = LineChart::builder()
        .line_color(black_box(Rgb565::GREEN))
        .smooth(black_box(true))
        .smooth_subdivisions(black_box(8))
        .build();
    chart(frame, &black_box(VALUES), built)
}

fn curve(frame: &mut Frame) -> bool {
    let built = CurveChart::builder()
        .line_color(black_box(Rgb565::YELLOW))
        .subdivisions(black_box(10))
        .tension(black_box(0.3))
        .build();
    chart(frame, &black_box(VALUES), built)
}

fn bar(frame: &mut Frame) -> bool {
    let built = BarChart::builder().colors(&black_box(COLORS)).build();
    chart(frame, &black_box(VALUES), built)
}

fn bar_horizontal(frame: &mut Frame) -> bool {
    let built = BarChart::builder()
        .orientation(black_box(BarOrientation::Horizontal))
        .colors(&black_box(COLORS))
        .spacing(black_box(3))
        .build();
    chart(frame, &black_box(VALUES), built)
}

/// Three layers of uneven values.
fn layers() -> Option<StackedData<Point2D, 256>> {
    let mut stacked = StackedData::new();
    for (layer, color) in (0..3u8).zip(COLORS) {
        let mut values = [0.0; 6];
        for (i, value) in (0..6u8).zip(&mut values) {
            *value = f32::from((i * 3 + layer * 5) % 7) + 1.25;
        }
        stacked
            .add_layer(series(&black_box(values))?, "layer", color)
            .ok()?;
    }
    Some(stacked)
}

fn stacked_bars(frame: &mut Frame) -> bool {
    let Some(data) = layers() else {
        return false;
    };
    let viewport = black_box(frame.bounding_box());
    AnimatedStackedBarChart::<Rgb565>::new()
        .draw(&data, &ChartConfig::default(), viewport, frame)
        .is_ok()
}

fn stacked_lines(frame: &mut Frame) -> bool {
    let Some(data) = layers() else {
        return false;
    };
    let viewport = black_box(frame.bounding_box());
    AnimatedStackedLineChart::<Rgb565>::new()
        .draw(&data, &ChartConfig::default(), viewport, frame)
        .is_ok()
}

fn pie(frame: &mut Frame) -> bool {
    let built = PieChart::builder()
        .radius(black_box(55))
        .start_angle(black_box(37.0))
        .colors(&black_box(COLORS))
        .build();
    chart(frame, &black_box(SLICES), built)
}

fn donut(frame: &mut Frame) -> bool {
    let built = PieChart::builder()
        .radius(black_box(55))
        .donut(black_box(27))
        .background_color(black_box(Rgb565::BLACK))
        .colors(&black_box(COLORS))
        .build();
    chart(frame, &black_box(SLICES), built)
}

/// Circles whose size follows the square root of y.
fn scatter(frame: &mut Frame) -> bool {
    let built = ScatterChart::builder()
        .point_color(black_box(Rgb565::YELLOW))
        .with_size_mapping(SizeMapping {
            min_size: black_box(3),
            max_size: black_box(15),
            scaling: black_box(SizeScaling::SquareRoot),
        })
        .build();
    chart(frame, &black_box(VALUES), built)
}

/// A gauge at 68 of 100, with the default threshold zones or none.
fn gauge(frame: &mut Frame, gauge_type: GaugeType, shape: NeedleShape, zones: bool) -> bool {
    let mut builder = GaugeChart::<Rgb565>::builder()
        .gauge_type(black_box(gauge_type))
        .value_range(black_box(0.0), black_box(100.0))
        .radius(black_box(50))
        // The default needle is black and would not show.
        .needle_style(
            black_box(shape),
            black_box(Rgb565::WHITE),
            black_box(0.8),
            black_box(2),
        );
    if !black_box(zones) {
        builder = builder.clear_threshold_zones();
    }
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    let pushed = data.push(Point2D::new(0.0, black_box(68.0))).is_ok();
    let Ok(chart) = builder.build() else {
        return false;
    };
    let viewport = black_box(frame.bounding_box());
    pushed && chart.draw(&data, chart.config(), viewport, frame).is_ok()
}

fn gauge_semi_zones(frame: &mut Frame) -> bool {
    gauge(frame, GaugeType::Semicircle, NeedleShape::Line, true)
}

fn gauge_semi_clear(frame: &mut Frame) -> bool {
    gauge(frame, GaugeType::Semicircle, NeedleShape::Arrow, false)
}

fn gauge_quarters_zones(frame: &mut Frame) -> bool {
    gauge(frame, GaugeType::ThreeQuarter, NeedleShape::Arrow, true)
}

fn gauge_quarters_clear(frame: &mut Frame) -> bool {
    gauge(frame, GaugeType::ThreeQuarter, NeedleShape::Pointer, false)
}

fn gauge_circle_zones(frame: &mut Frame) -> bool {
    gauge(frame, GaugeType::FullCircle, NeedleShape::Pointer, true)
}

fn gauge_circle_clear(frame: &mut Frame) -> bool {
    gauge(frame, GaugeType::FullCircle, NeedleShape::Line, false)
}

fn heatmap(frame: &mut Frame) -> bool {
    let mut data = HeatmapData::<7, 5>::new();
    for row in 0..5u8 {
        for col in 0..7u8 {
            let value = f32::from((col * 3 + row * 4) % 11) * black_box(1.5);
            if data.set(col.into(), row.into(), value).is_err() {
                return false;
            }
        }
    }
    let Ok(ramp) = ColorRamp::<Rgb565, 3>::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED])
    else {
        return false;
    };
    let Ok(chart) = HeatmapChart::<Rgb565, 3>::builder().ramp(ramp).build() else {
        return false;
    };
    let viewport = black_box(frame.bounding_box());
    chart.draw(&data, viewport, frame).is_ok()
}

fn box_plot(frame: &mut Frame) -> bool {
    let mut data = BoxPlotData::<4>::new();
    for base in black_box([1.0, 4.5, 2.25, 6.75]) {
        let Ok(stats) = BoxPlotStats::new(base, base + 1.5, base + 2.75, base + 5.0, base + 7.5)
        else {
            return false;
        };
        if data.push(stats).is_err() {
            return false;
        }
    }
    let Ok(chart) = BoxPlotChart::<Rgb565>::builder()
        .box_color(Rgb565::CYAN)
        .median_color(Rgb565::RED)
        .whisker_color(Rgb565::WHITE)
        .build()
    else {
        return false;
    };
    let viewport = black_box(frame.bounding_box());
    chart.draw(&data, viewport, frame).is_ok()
}

fn error_bars(frame: &mut Frame) -> bool {
    let mut data = ErrorBarData::<10>::new();
    let mut x = 0.0;
    for y in black_box(VALUES) {
        let error = ErrorValue::asymmetric(1.25, 2.5).with_x(0.3);
        if data
            .push(ErrorPoint::new(Point2D::new(x, y), error))
            .is_err()
        {
            return false;
        }
        x += 1.0;
    }
    let renderer = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::MAGENTA)
        .build();
    let viewport = black_box(frame.bounding_box());
    renderer.draw(&data, viewport, frame).is_ok()
}

/// Tick labels and legend text are black by default and would leave no trace
/// in a black frame; this turns black into white.
struct ShowBlack<'a>(&'a mut Frame);

impl Dimensions for ShowBlack<'_> {
    fn bounding_box(&self) -> Rectangle {
        self.0.bounding_box()
    }
}

impl DrawTarget for ShowBlack<'_> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0.draw_iter(
            pixels
                .into_iter()
                .map(|Pixel(p, c)| Pixel(p, if c == Rgb565::BLACK { Rgb565::WHITE } else { c })),
        )
    }
}

/// A line chart with both axes and a grid, and a legend beside it.
fn axes_grid_legend(frame: &mut Frame) -> bool {
    let mut target = ShowBlack(frame);
    let Some(data) = series(&black_box(VALUES)) else {
        return false;
    };
    let mut grid = GridSystem::<Rgb565>::new();
    grid.set_horizontal_grid(GridContainer::Linear(LinearGrid::new(
        GridOrientation::Horizontal,
        GridSpacing::Pixels(black_box(17)),
    )));
    grid.set_vertical_grid(GridContainer::Linear(LinearGrid::new(
        GridOrientation::Vertical,
        GridSpacing::Pixels(black_box(23)),
    )));
    let Ok(chart) = LineChart::<Rgb565>::builder()
        .line_color(Rgb565::GREEN)
        .with_x_axis(LinearAxis::new(
            black_box(0.0),
            black_box(9.0),
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        ))
        .with_y_axis(LinearAxis::new(
            black_box(0.0),
            black_box(20.0),
            AxisOrientation::Vertical,
            AxisPosition::Left,
        ))
        .with_grid(grid)
        .build()
    else {
        return false;
    };
    let area = black_box(Rectangle::new(Point::zero(), Size::new(112, 120)));
    if chart
        .draw(&data, chart.config(), area, &mut target)
        .is_err()
    {
        return false;
    }
    let builder = StandardLegendBuilder::<Rgb565>::new()
        .compact_style()
        .add_line_entry("A", Rgb565::GREEN)
        .and_then(|b| b.add_bar_entry("B", Rgb565::RED))
        .and_then(|b| b.add_pie_entry("C", Rgb565::BLUE));
    let Ok(Ok(legend)) = builder.map(LegendBuilder::build) else {
        return false;
    };
    let side = black_box(Rectangle::new(Point::new(114, 4), Size::new(46, 60)));
    StandardLegendRenderer::new()
        .render(&legend, side, &mut target)
        .is_ok()
}
