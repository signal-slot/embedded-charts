//! Checks every row of the "Behaviour changes" table in `docs/MIGRATION.md`.
//!
//! `ROWS` holds the first cell of each row with a check of what the row says
//! happens now, including the cases next to it that it leaves out. The test
//! fails when a row is added, removed or reworded without its check. What the
//! rows say about 0.4.0 cannot be checked here; it was measured with a program
//! that runs the same calls with 0.4.0 from crates.io and with this tree.
#![cfg(all(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "gauge",
    feature = "stacked-charts",
    feature = "color-support",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use std::collections::BTreeMap;
use std::sync::Mutex;

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, CustomAxisBuilder, LinearAxis, LinearAxisBuilder},
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        AnimatedStackedBarChart, BarChart, BarWidth, CurveChart, GaugeChart, LineChart, PieChart,
        ScatterChart, StackedBarWidth, StackedData,
    },
    dashboard::{DashboardLayout, GridLayout, GridPosition, SimpleDashboard},
    data::{
        calculate_bounds, validate_point, OverflowMode, Point2D, PointRingBuffer, RingBufferConfig,
        RingBufferEvent, StaticDataSeries,
    },
    error::{ChartError, ChartResult, DataError, LayoutError},
    layout::{ChartLayout, ComponentPositioning, LegendPosition, Viewport},
    style::{ColorInterpolation, ColorUtils},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const NAN: f32 = f32::NAN;
const INF: f32 = f32::INFINITY;
const BACKGROUND: Rgb565 = Rgb565::CYAN;
const YS: [f32; 5] = [10.0, 25.0, 15.0, 30.0, 20.0];

type Series = StaticDataSeries<Point2D, 256>;

/// The last colour of every pixel written.
#[derive(Default)]
struct Screen(BTreeMap<(i32, i32), Rgb565>);

impl OriginDimensions for Screen {
    fn size(&self) -> Size {
        Size::new(300, 300)
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0
            .extend(pixels.into_iter().map(|Pixel(p, c)| ((p.x, p.y), c)));
        Ok(())
    }
}

impl Screen {
    /// The pixels that do not have the background colour.
    fn ink(&self) -> Vec<(i32, i32)> {
        let ink = self.0.iter().filter(|(_, c)| **c != BACKGROUND);
        ink.map(|(p, _)| *p).collect()
    }

    /// First and last column with ink.
    fn columns(&self) -> Option<(i32, i32)> {
        let ink = self.ink();
        Some((ink.first()?.0, ink.last()?.0))
    }
}

fn series(points: &[(f32, f32)]) -> Series {
    let mut series = Series::new();
    for &(x, y) in points {
        series.push(Point2D::new(x, y)).unwrap();
    }
    series
}

fn values(ys: &[f32]) -> Series {
    let points: Vec<_> = ys.iter().enumerate().map(|(i, y)| (i as f32, *y)).collect();
    series(&points)
}

fn area(width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(width, height))
}

fn config(margin: u32) -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins::all(margin),
        background_color: Some(BACKGROUND),
        ..ChartConfig::default()
    }
}

/// Draws into 100 x 100 pixels with this margin in the passed config.
fn draw<C>(chart: &C, data: &C::Data, margin: u32) -> (ChartResult<()>, Screen)
where
    C: Chart<Rgb565, Config = ChartConfig<Rgb565>>,
{
    let mut screen = Screen::default();
    let result = chart.draw(data, &config(margin), area(100, 100), &mut screen);
    (result, screen)
}

fn x_axis() -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, 4.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn ring<const N: usize>(count: u8) -> PointRingBuffer<N> {
    let mut ring = PointRingBuffer::new();
    for i in 1..=count {
        let v = f32::from(i);
        ring.push_point(Point2D::new(v, v)).unwrap();
    }
    ring
}

fn too_many_panels() {
    let dashboard = SimpleDashboard::new(2, 2, 2);
    let all = |count| dashboard.get_all_viewports::<8>(area(100, 100), count);
    assert_eq!(all(4).unwrap().len(), 4);
    assert!(matches!(all(5), Err(ChartError::InvalidConfiguration)));

    let layout = DashboardLayout::Grid(GridLayout::new(4, 4));
    let all = |count| layout.calculate_viewports(area(100, 100), count, 2);
    assert_eq!(all(16).unwrap().len(), 16);
    assert!(matches!(all(17), Err(ChartError::InvalidConfiguration)));
}

/// Series in which no point has two numbers.
fn unusable() -> [Series; 3] {
    [
        series(&[(0.0, NAN), (1.0, NAN)]),
        series(&[(NAN, 0.0), (NAN, 1.0)]),
        series(&[(NAN, 0.0), (1.0, NAN)]),
    ]
}

fn nan_bounds() {
    for data in unusable() {
        assert_eq!(data.bounds().unwrap_err(), DataError::InsufficientData);
        let bounds = calculate_bounds(data.iter());
        assert_eq!(bounds.unwrap_err(), DataError::InsufficientData);
    }
    let bounds = series(&[(1.0, 2.0), (NAN, 20.0)]).bounds().unwrap();
    assert_eq!((bounds.min_y, bounds.max_y), (2.0, 2.0));
}

fn nan_draws() {
    fn check<C>(chart: &C)
    where
        C: Chart<Rgb565, Config = ChartConfig<Rgb565>, Data = Series>,
    {
        for data in unusable() {
            let (result, screen) = draw(chart, &data, 10);
            let expected = Err(ChartError::DataError(DataError::InsufficientData));
            assert_eq!(result, expected);
            assert!(screen.0.is_empty(), "not even the background");
        }
    }
    check(&LineChart::new());
    check(&LineChart::builder().with_x_axis(x_axis()).build().unwrap());
    check(&CurveChart::new());
    check(&CurveChart::builder().with_x_axis(x_axis()).build().unwrap());
    check(&ScatterChart::new());

    // A bar chart has no error for such data.
    let bar = BarChart::new();
    let [no_y, no_x, mixed] = unusable();
    let (result, screen) = draw(&bar, &no_y, 10);
    assert_eq!(result, Ok(()));
    assert_eq!(screen.ink(), [], "no bar for a NaN y");
    assert_eq!(screen.0.len(), 100 * 100, "background");
    let (result, screen) = draw(&bar, &no_x, 10);
    assert_eq!(result, Ok(()));
    let with_x = draw(&bar, &values(&[0.0, 1.0]), 10).1;
    assert!(!screen.ink().is_empty());
    assert_eq!(screen.0, with_x.0, "x is not used");
    assert_eq!(draw(&bar, &mixed, 10).0, Ok(()));
}

fn nan_points() {
    for (x, y) in [(NAN, 1.0), (1.0, NAN), (NAN, NAN)] {
        let result = validate_point(&Point2D::new(x, y));
        assert_eq!(result, Err(DataError::InvalidDataPoint));
    }
}

fn axis_limits() {
    let (across, bottom) = (AxisOrientation::Horizontal, AxisPosition::Bottom);
    let linear = |min, max| {
        let builder = LinearAxisBuilder::<f32, Rgb565>::new(across, bottom);
        builder.range(min, max).build().map(|_| ())
    };
    let custom = |min, max| {
        let builder = CustomAxisBuilder::<f32, Rgb565>::new(across, bottom);
        builder.range(min, max).build().map(|_| ())
    };
    for (min, max) in [(NAN, 1.0), (0.0, NAN), (0.0, INF), (-INF, 0.0), (5.0, 5.0)] {
        assert_eq!(linear(min, max), Err(ChartError::InvalidConfiguration));
        assert_eq!(custom(min, max), Err(ChartError::InvalidConfiguration));
    }
    assert_eq!(linear(0.0, 10.0), Ok(()));
    assert_eq!(custom(0.0, 10.0), Ok(()));
}

fn gauge_ranges() {
    let build = |min, max| {
        let builder = GaugeChart::<Rgb565>::builder().value_range(min, max);
        builder.build().map(|_| ())
    };
    for (min, max) in [(5.0, 5.0), (NAN, 1.0), (0.0, NAN), (0.0, INF), (-INF, 0.0)] {
        assert_eq!(build(min, max), Err(ChartError::InvalidConfiguration));
    }
    assert_eq!(build(10.0, 0.0), Ok(()));
}

fn cumulative_values() {
    let result = |layers: &[f32]| {
        let mut data: StackedData<Point2D, 256> = StackedData::new();
        for y in layers {
            data.add_layer(values(&[*y]), "a", Rgb565::RED).unwrap();
        }
        data.calculate_cumulative().map(|_| ())
    };
    let invalid = Err(ChartError::DataError(DataError::InvalidDataPoint));
    for layers in [&[NAN][..], &[INF], &[-INF], &[f32::MAX, f32::MAX]] {
        assert_eq!(result(layers), invalid);
    }
    assert_eq!(result(&[1.0, 2.0]), Ok(()));
}

fn infinite_pie() {
    let pie = PieChart::builder()
        .radius(20)
        .colors(&[Rgb565::RED])
        .build()
        .unwrap();
    for ys in [&[INF][..], &[INF, 0.0], &[INF, -1.0], &[NAN, INF]] {
        let (result, screen) = draw(&pie, &values(ys), 10);
        assert_eq!(result, Err(ChartError::InsufficientData));
        assert_eq!(screen.ink(), []);
    }
    let (result, screen) = draw(&pie, &values(&[INF, 1.0]), 10);
    assert_eq!(result, Ok(()));
    assert!(!screen.ink().is_empty());
}

fn percentage_width() {
    // 80 px between the margins; one bar has the whole of it as its slot.
    let chart = BarChart::builder()
        .bar_width(BarWidth::Percentage(0.5))
        .spacing(0)
        .build()
        .unwrap();
    let columns = |ys| draw(&chart, &values(ys), 10).1.columns();
    assert_eq!(columns(&[5.0]), Some((30, 69)));
    assert_eq!(columns(&[5.0, 5.0]), Some((20, 79)));
}

fn stacked_auto_width() {
    let first_bar = |bars: usize, spacing| {
        let chart = AnimatedStackedBarChart::builder()
            .bar_width(StackedBarWidth::Auto)
            .spacing(spacing)
            .build()
            .unwrap();
        let mut data: StackedData<Point2D, 256> = StackedData::new();
        data.add_layer(values(&vec![5.0; bars]), "a", Rgb565::RED)
            .unwrap();
        let (result, screen) = draw(&chart, &data, 10);
        assert_eq!(result, Ok(()));
        let ink = screen.ink();
        (10..).take_while(|x| ink.iter().any(|p| p.0 == *x)).count()
    };
    assert_eq!(first_bar(1, 5), 80);
    assert_eq!(first_bar(2, 0), 80, "two bars without a gap");
    assert_eq!(first_bar(2, 5), 37);
    assert_eq!(first_bar(5, 50), 1);
}

fn donut_order() {
    let hole = |chart: ChartResult<PieChart<Rgb565>>| chart.unwrap().style().donut_inner_radius;
    let pie = || PieChart::<Rgb565>::builder();
    assert_eq!(
        hole(pie().donut_percentage(40).radius(100).build()),
        Some(40)
    );
    assert_eq!(
        hole(pie().radius(100).donut_percentage(40).build()),
        Some(40)
    );
    assert_eq!(hole(pie().balanced_donut().radius(100).build()), Some(50));
    assert_eq!(hole(pie().thin_donut().radius(100).build()), Some(25));
    assert_eq!(hole(pie().thick_donut().radius(100).build()), Some(75));
    assert_eq!(hole(pie().balanced_donut().donut(7).build()), Some(7));
    let last = pie().donut(7).balanced_donut().radius(100).build();
    assert_eq!(hole(last), Some(50));
}

fn ring_order() {
    let mut ring = ring::<3>(4);
    let ys = |ring: &PointRingBuffer<3>| ring.iter().map(|p| p.y).collect::<Vec<_>>();
    assert_eq!(ring.peek().unwrap().y, 2.0);
    assert_eq!(ring.peek_newest().unwrap().y, 4.0);
    assert!(ring.recent(2).map(|p| p.y).eq([3.0, 4.0]));
    assert_eq!(ring.moving_average(1).unwrap().y, 4.0);
    assert_eq!(ring.rate_of_change(), Some(1.0));
    assert_eq!(ys(&ring), [4.0, 2.0, 3.0]);
    assert_eq!(ring.pop().unwrap().y, 2.0);
    assert_eq!(ys(&ring), [3.0, 4.0]);
}

fn ring_bounds() {
    let mut ring = ring::<3>(4);
    let range = |ring: &PointRingBuffer<3>| ring.bounds().map(|b| (b.min_y, b.max_y));
    assert_eq!(range(&ring), Some((2.0, 4.0)));
    ring.pop();
    assert_eq!(range(&ring), Some((3.0, 4.0)));
}

fn ring_events() {
    static ADDED_OVERWRITTEN: Mutex<(u32, u32)> = Mutex::new((0, 0));
    let events = RingBufferConfig::new().with_enable_events(true);
    let mut ring = PointRingBuffer::<3>::with_config(events);
    ring.set_event_handler(|event| {
        let mut counts = ADDED_OVERWRITTEN.lock().unwrap();
        match event {
            RingBufferEvent::DataAdded => counts.0 += 1,
            RingBufferEvent::DataOverwritten => counts.1 += 1,
            _ => {}
        }
    });
    let reject = RingBufferConfig::new().with_overflow_mode(OverflowMode::Reject);
    let mut full = PointRingBuffer::<3>::with_config(reject);
    for i in 0..5 {
        ring.push(Point2D::new(i as f32, 0.0)).unwrap();
        assert_eq!(full.push(Point2D::new(0.0, 0.0)).is_ok(), i < 3);
    }
    assert_eq!(*ADDED_OVERWRITTEN.lock().unwrap(), (5, 2));
    assert_eq!(full.stats().total_writes, 3);
}

fn rate_of_change() {
    let rate = |x: f32, y: f32| {
        let mut ring = PointRingBuffer::<2>::new();
        ring.push(Point2D::new(0.0, -y)).unwrap();
        ring.push(Point2D::new(x, y)).unwrap();
        ring.rate_of_change()
    };
    assert!(rate(1e-9, 1.0).is_some());
    assert_eq!(rate(1.0, f32::MAX), None);
    assert_eq!(rate(1.0, NAN), None);
}

fn long_series_label() {
    let mut data = Series::with_label("old");
    data.set_label(&"x".repeat(33));
    assert_eq!(data.label(), Some(&*"x".repeat(32)));
    // 31 bytes and a two-byte character.
    let data = Series::with_label(&format!("{}é", "x".repeat(31)));
    assert_eq!(data.label(), Some(&*"x".repeat(31)));
}

fn long_layer_label() {
    let mut data: StackedData<Point2D, 256> = StackedData::new();
    let label = "x".repeat(33);
    assert!(data.add_layer(values(&YS), &label, Rgb565::RED).is_err());
    assert_eq!(data.layer_count(), 0);
}

fn visible_bounds() {
    let full = area(1000, 1000);
    let view = Viewport::new(area(100, 100));
    assert_eq!(view.visible_data_bounds(full), full);
    let zoomed = view.with_zoom(2.0);
    assert_eq!(zoomed.visible_data_bounds(full), area(500, 500));
    let moved = view.with_offset(Point::new(10, 0));
    assert_eq!(moved.visible_data_bounds(full), area(900, 1000));
    let off = view.with_offset(Point::new(500, 0));
    assert_eq!(off.visible_data_bounds(full).size, Size::zero());
    let empty = Viewport::new(area(0, 0));
    assert_eq!(empty.visible_data_bounds(full).size, Size::zero());
    for zoom in [NAN, INF, 0.0, -1.0] {
        let mut unusable = moved;
        unusable.zoom = zoom;
        assert_eq!(unusable.visible_data_bounds(full), full);
    }
}

fn transform_outside() {
    let full = area(1000, 1000);
    let view = Viewport::new(area(100, 100));
    let point = view.transform_point(Point::new(-9, -9), full);
    assert_eq!(point, Point::new(-1, -1));
    assert!(!view.is_point_visible(point));
    let moved = view.with_offset(Point::new(10, 10));
    let point = moved.transform_point(Point::new(-9, -9), full);
    assert_eq!(point, Point::new(9, 9));
    assert!(moved.is_point_visible(point));
}

fn outside_grid(check: impl Fn(GridPosition, Option<Size>)) {
    check(GridPosition::new(1, 1), Some(Size::new(49, 49)));
    check(GridPosition::new(2, 0), None);
    check(GridPosition::new(0, 2), None);
}

fn dashboard_position() {
    let dashboard = SimpleDashboard::new(2, 2, 2);
    let size = |position| dashboard.get_viewport(position, area(100, 100)).size;
    outside_grid(|p, expected| assert_eq!(size(p), expected.unwrap_or_default()));
    let span = GridPosition::with_span(1, 1, 2, 2);
    assert_eq!(size(span), Size::new(49, 49));
}

fn grid_position() {
    let sizes = |position| {
        let viewports =
            GridLayout::new(2, 2).calculate_viewports::<4>(area(100, 100), &[position], 2)?;
        Ok(viewports[0].size)
    };
    let invalid = ChartError::InvalidConfiguration;
    outside_grid(|p, expected| assert_eq!(sizes(p), expected.ok_or(invalid)));
    assert_eq!(sizes(GridPosition::with_span(1, 1, 2, 2)), Err(invalid));
}

fn legend_across() {
    use LegendPosition::{Bottom, Left, Right, Top};
    let layout = |position, width, height| {
        let layout = ChartLayout::new(area(128, 64));
        layout
            .with_legend(position, Size::new(width, height))
            .map(|_| ())
    };
    for position in [Top, Bottom] {
        assert_eq!(layout(position, 128, 10), Ok(()));
        let wide = layout(position, 129, 10);
        assert_eq!(wide, Err(LayoutError::InsufficientSpace));
    }
    for position in [Left, Right] {
        assert_eq!(layout(position, 20, 64), Ok(()));
        let tall = layout(position, 20, 65);
        assert_eq!(tall, Err(LayoutError::InsufficientSpace));
    }
}

fn distribute_across() {
    let (row, column) = (
        ComponentPositioning::distribute_horizontal,
        ComponentPositioning::distribute_vertical,
    );
    let container = area(128, 64);
    let few = Err(LayoutError::InsufficientSpace);
    assert!(row(&[Size::new(20, 64)], container, 0).is_ok());
    assert_eq!(row(&[Size::new(20, 65)], container, 0), few);
    assert!(column(&[Size::new(128, 10)], container, 0).is_ok());
    assert_eq!(column(&[Size::new(129, 10)], container, 0), few);
}

fn margins_after_reservation() {
    let layout = || ChartLayout::new(area(128, 64));
    let margins = Margins::all(5);
    let left = |x, y, width, height| Rectangle::new(Point::new(x, y), Size::new(width, height));
    let title = layout().with_title(10).unwrap();
    let legend = layout().with_legend(LegendPosition::Right, Size::new(20, 10));
    let x_axis = layout().with_x_axis(10).unwrap();
    let y_axis = layout().with_y_axis(20).unwrap();
    for (reserved, expected) in [
        (title, left(5, 15, 118, 44)),
        (legend.unwrap(), left(5, 5, 98, 54)),
        (x_axis, left(5, 5, 118, 44)),
        (y_axis, left(25, 5, 98, 54)),
        (layout().with_margins(margins), left(10, 10, 108, 44)),
    ] {
        assert_eq!(reserved.with_margins(margins).chart_area(), expected);
    }
}

fn passed_margins() {
    let stored = Margins::all(10);
    let line = LineChart::builder().margins(stored).build().unwrap();
    let mut bar = BarChart::new();
    bar.set_config(config(10));
    let scatter = ScatterChart::builder().margins(stored).build().unwrap();
    let curve = CurveChart::builder().margins(Margins::all(5)).build();
    let data = values(&YS);
    assert_eq!(draw(&line, &data, 30).1.columns(), Some((30, 69)));
    let bar = draw(&bar, &data, 30).1.columns().unwrap();
    assert!(bar.0 == 30 && bar.1 <= 69, "{bar:?}");
    // Markers reach over the plot area by their radius.
    let near = draw(&scatter, &data, 10).1.columns().unwrap();
    let far = draw(&scatter, &data, 30).1.columns().unwrap();
    assert_eq!((far.0 - near.0, near.1 - far.1), (20, 20));
    let curve = curve.unwrap();
    assert_eq!(draw(&curve, &data, 30).1.columns(), Some((30, 69)));
    assert_eq!(draw(&curve, &data, 10).1.columns(), Some((10, 89)));
}

/// Draws with 10 px margins, which leave room, and with 50 and 60 px, which
/// do not.
fn empty_area_is_blank<C>(chart: &C)
where
    C: Chart<Rgb565, Config = ChartConfig<Rgb565>, Data = Series>,
{
    let data = values(&YS);
    assert!(!draw(chart, &data, 10).1.ink().is_empty());
    for margin in [50, 60] {
        let (result, screen) = draw(chart, &data, margin);
        assert_eq!(result, Ok(()));
        assert_eq!(screen.ink(), []);
        assert_eq!(screen.0.len(), 100 * 100, "background");
    }
}

fn no_plot_area() {
    empty_area_is_blank(&LineChart::new());
    empty_area_is_blank(&LineChart::builder().with_x_axis(x_axis()).build().unwrap());
    empty_area_is_blank(&BarChart::new());
    empty_area_is_blank(&ScatterChart::new());
    empty_area_is_blank(&CurveChart::new());
    empty_area_is_blank(&CurveChart::builder().with_x_axis(x_axis()).build().unwrap());
}

fn curve_with_axis() {
    let y_axis = LinearAxis::new(0.0, 40.0, AxisOrientation::Vertical, AxisPosition::Left);
    let plain = draw(&CurveChart::new(), &values(&YS), 10).1;
    for chart in [
        CurveChart::builder().with_x_axis(x_axis()).build().unwrap(),
        CurveChart::builder().with_y_axis(y_axis).build().unwrap(),
    ] {
        for ys in [&YS[..], &YS[..2]] {
            let screen = draw(&chart, &values(ys), 10).1;
            let outside = |(x, y): &(i32, i32)| !(10..90).contains(x) || !(10..90).contains(y);
            assert!(
                screen.ink().iter().any(outside),
                "axis beside the plot area"
            );
        }
    }
    assert_eq!(plain.columns(), Some((10, 89)));
}

fn pie_radius() {
    let pie = PieChart::builder()
        .radius(200)
        .colors(&[Rgb565::RED, Rgb565::BLUE])
        .build()
        .unwrap();
    assert_eq!(draw(&pie, &values(&YS), 0).1.columns(), Some((1, 99)));
}

fn contrasting_color() {
    for color in [Rgb565::RED, Rgb565::new(15, 31, 15), Rgb565::MAGENTA] {
        assert_eq!(ColorUtils::contrasting_color(color), Rgb565::BLACK);
    }
    assert_eq!(ColorUtils::contrasting_color(Rgb565::BLUE), Rgb565::WHITE);
}

fn gradient_end() {
    let colors = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE, Rgb565::WHITE];
    for count in 2..=colors.len() {
        for steps in [2, 3, 4, 5, 256, 257, 1000] {
            let steps = <Rgb565 as ColorInterpolation<Rgb565>>::gradient(&colors[..count], steps);
            assert_eq!(steps.last(), Some(&colors[count - 1]));
        }
    }
}

/// The first cell of each row, in the order of the guide, and its check.
#[rustfmt::skip]
const ROWS: [(&str, fn()); 30] = [
    ("Ask `SimpleDashboard::get_all_viewports` or `DashboardLayout::calculate_viewports` for more panels than the grid has cells", too_many_panels),
    ("Call `calculate_bounds`, or `bounds()` on a series, when every point has a NaN coordinate", nan_bounds),
    ("Draw a `LineChart`, `CurveChart` or `ScatterChart` with data in which every point has a NaN coordinate", nan_draws),
    ("Call `validate_point` with a NaN coordinate", nan_points),
    ("Call `LinearAxisBuilder::build` or `CustomAxisBuilder::build` with a NaN or infinite limit", axis_limits),
    ("Build a gauge with `value_range` where both ends are equal, or one is NaN or infinite", gauge_ranges),
    ("Call `StackedData::calculate_cumulative` with a NaN or infinite value, or with values whose sum overflows", cumulative_values),
    ("Draw a `PieChart` with an `f32::INFINITY` value and no finite value above zero", infinite_pie),
    ("Use `BarWidth::Percentage`", percentage_width),
    ("Use `StackedBarWidth::Auto` with two or more bars and a spacing above 0 (the default is 5)", stacked_auto_width),
    ("Call `donut_percentage` (or `balanced_donut`, `thin_donut`, `thick_donut`) before `radius`", donut_order),
    ("Read a ring buffer that has wrapped with `pop`, `peek`, `peek_newest`, `recent`, `moving_average` or `rate_of_change`", ring_order),
    ("Read `bounds()` of a ring buffer filled with `push_point` after points were overwritten or popped", ring_bounds),
    ("Count ring-buffer events or `stats`", ring_events),
    ("Call `rate_of_change`", rate_of_change),
    ("Set a series label over 32 bytes with `set_label` or `with_label`", long_series_label),
    ("Call `StackedData::add_layer` with a label over 32 bytes", long_layer_label),
    ("Call `Viewport::visible_data_bounds` with a zoom, an offset or a zero-size area", visible_bounds),
    ("Call `Viewport::transform_point` with a point left of or above the data bounds", transform_outside),
    ("Ask `SimpleDashboard::get_viewport` for a position outside the grid, or a span past its edge", dashboard_position),
    ("Pass such a position or span to `GridLayout::calculate_viewports`", grid_position),
    ("Call `ChartLayout::with_legend` with a `Top` or `Bottom` legend wider than the chart area, or a `Left` or `Right` one taller than it", legend_across),
    ("Call `ComponentPositioning::distribute_horizontal` or `distribute_vertical` with a component larger than the container across the direction of distribution", distribute_across),
    ("Call `ChartLayout::with_margins` after `with_title`, `with_legend`, `with_x_axis`, `with_y_axis` or another `with_margins`", margins_after_reservation),
    ("Pass `draw` of a line, bar, scatter or curve chart a config with other margins than those set in the chart", passed_margins),
    ("Draw a line, bar, scatter or curve chart whose margins leave no plot area", no_plot_area),
    ("Draw a `CurveChart` that has an axis, with two or more points", curve_with_axis),
    ("Draw a `PieChart` with a radius that does not fit the viewport", pie_radius),
    ("Call `ColorUtils::contrasting_color`", contrasting_color),
    ("Call `ColorInterpolation::gradient` with three or more colours, or with more than 256 steps", gradient_end),
];

#[test]
fn every_row_of_the_behaviour_table_holds() {
    let guide = include_str!("../docs/MIGRATION.md");
    let (_, section) = guide.split_once("## 7. Behaviour changes").unwrap();
    let rows: Vec<&str> = section
        .lines()
        .filter_map(|line| line.strip_prefix("| ")?.split(" | ").next())
        .skip(1)
        .collect();
    let checked: Vec<&str> = ROWS.iter().map(|(row, _)| *row).collect();
    assert_eq!(rows, checked, "rows of the guide, rows checked here");

    // Run every check, so that one run names all rows that do not hold.
    let failed: Vec<&str> = ROWS
        .iter()
        .filter(|(_, check)| std::panic::catch_unwind(check).is_err())
        .map(|(row, _)| *row)
        .collect();
    assert!(failed.is_empty(), "rows that do not hold: {failed:#?}");
}
