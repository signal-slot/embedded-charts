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
    animation::{ChartAnimator, EasingFunction, TimeBasedProgress},
    axes::{
        style::TextAlignment,
        traits::{Axis, AxisValue, TickGenerator},
        AxisOrientation, AxisPosition, AxisScale, AxisScaleType, AxisStyle, CustomAxisBuilder,
        CustomScale, LinearAxis, LinearAxisBuilder, LinearScale, LinearTickGenerator,
        LogTickGenerator, LogarithmicScale, ScaleConfig, ScaleTransform,
    },
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        AnimatedBarChart, AnimatedStackedBarChart, AnimatedStackedLineChart, BarChart, BarWidth,
        CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy, ConnectionStyle,
        CurveChart, CurveChartBuilder, GaugeChart, LineChart, LinePattern as ScatterPattern,
        MarkerShape, MarkerStyle, PieChart, PointShape, ScatterChart, StackedBarWidth, StackedData,
    },
    dashboard::{DashboardLayout, GridLayout, GridPosition, SimpleDashboard},
    data::{
        aggregation::{
            AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig,
        },
        calculate_bounds,
        streaming::{
            StreamingChartManager, StreamingConfig, StreamingDataPipeline, StreamingDataSource,
            UnifiedStreamingBuffer,
        },
        validate_point, DataBounds, FloatBounds, OverflowMode, Point2D, PointRingBuffer,
        RingBufferConfig, RingBufferEvent, StaticDataSeries,
    },
    error::{ChartError, ChartResult, DataError, LayoutError, RenderError},
    grid::{
        builder::presets,
        traits::{Grid, TickAlignedGrid},
        GridBuilder, GridSpacing, GridStyle, GridSystem, GridVisibility, TickBasedGrid,
        TickBasedGridBuilder,
    },
    layout::{ChartLayout, ComponentPositioning, LegendPosition, Viewport},
    legend::{
        types::{CompactLegendEntry, CustomLegendEntry, SymbolShape},
        BackgroundStyle, CompactLegend, CustomLegend, DefaultLegend, DefaultLegendRenderer, Legend,
        LegendBuilder, LegendEntry, LegendEntryType, LegendOrientation,
        LegendPosition as LegendPlace, LegendRenderer, LegendStyle, StandardLegendBuilder,
        StandardLegendRenderer, TextStyle,
    },
    math::{interpolation::InterpolationType, NumericConversion},
    render::{
        text::TextRenderer, AnimationFrameRenderer, ChartRenderer, ClippingRenderer,
        PrimitiveRenderer,
    },
    style::{
        ColorInterpolation, ColorUtils, FillStyle, GradientDirection, LinePattern, LineStyle,
        LinearGradient, PatternFill, PatternType, RadialGradient, StrokeStyle, Theme,
    },
};
use embedded_graphics::{
    mono_font::ascii::FONT_6X10, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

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

    /// The pixels of this colour.
    fn of(&self, color: Rgb565) -> Vec<(i32, i32)> {
        let pixels = self.0.iter().filter(|(_, c)| **c == color);
        pixels.map(|(p, _)| *p).collect()
    }

    /// First and last row of this colour.
    fn rows_of(&self, color: Rgb565) -> Option<(i32, i32)> {
        let rows = self.of(color).into_iter().map(|p| p.1);
        Some((rows.clone().min()?, rows.max()?))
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

fn y_axis(max: f32) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(0.0, max, AxisOrientation::Vertical, AxisPosition::Left)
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

fn no_finite_point() {
    fn check<C>(chart: &C)
    where
        C: Chart<Rgb565, Config = ChartConfig<Rgb565>, Data = Series>,
    {
        let infinite = [
            values(&[INF, INF]),
            values(&[INF, -INF]),
            series(&[(INF, 0.0), (-INF, 1.0)]),
            series(&[(NAN, 0.0), (1.0, INF)]),
        ];
        for data in unusable().into_iter().chain(infinite) {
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
    for y in [INF, -INF] {
        let (result, screen) = draw(&bar, &values(&[y, y]), 10);
        assert_eq!(result, Ok(()));
        assert_eq!(screen.ink(), [], "no bar for {y}");
    }
}

fn scatter_nan() {
    let scatter = ScatterChart::new();
    for data in unusable() {
        let (result, screen) = draw(&scatter, &data, 10);
        let expected = Err(ChartError::DataError(DataError::InsufficientData));
        assert_eq!(result, expected);
        assert!(screen.0.is_empty());
    }
    for y in [INF, -INF] {
        let (result, screen) = draw(&scatter, &values(&[y, y]), 10);
        assert_eq!(result, Ok(()));
        assert_eq!(screen.ink(), []);
        assert_eq!(screen.0.len(), 100 * 100, "background");
    }
}

fn marker(color: Rgb565) -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape: MarkerShape::Circle,
        size: 5,
        color,
        visible: true,
    }
}

fn line_gap() {
    let line = LineChart::builder().fill_area(Rgb565::BLUE);
    let line = line.with_markers(marker(Rgb565::MAGENTA)).build().unwrap();
    // The points are in the columns 10, 30, 50, 69 and 89.
    let ys = |y| values(&[10.0, 20.0, y, 20.0, 10.0]);
    let in_gap = |ink: &[(i32, i32)]| ink.iter().filter(|p| (34..66).contains(&p.0)).count();
    let before_gap = |ink: &[(i32, i32)]| {
        let ink = ink.iter().filter(|p| p.0 < 29);
        ink.copied().collect::<Vec<_>>()
    };
    let finite = draw(&line, &ys(15.0), 10).1.ink();
    assert!(in_gap(&finite) > 0);
    for y in [NAN, INF, -INF] {
        let (result, screen) = draw(&line, &ys(y), 10);
        assert_eq!(result, Ok(()));
        let ink = screen.ink();
        assert_eq!(in_gap(&ink), 0, "{y}");
        assert_eq!(before_gap(&ink), before_gap(&finite), "{y}");

        let (result, screen) = draw(&CurveChart::new(), &ys(y), 10);
        assert_eq!(result, Ok(()));
        let ink = screen.ink();
        assert_eq!(in_gap(&ink), 0, "{y}");
        // The finite points still fill the height of the plot.
        let rows = ink.iter().map(|p| p.1);
        assert_eq!((rows.clone().min(), rows.max()), (Some(10), Some(89)));

        let scatter = draw(&ScatterChart::new(), &ys(y), 10).1.ink();
        let without = series(&[(0.0, 10.0), (1.0, 20.0), (3.0, 20.0), (4.0, 10.0)]);
        assert_eq!(scatter, draw(&ScatterChart::new(), &without, 10).1.ink());
    }
}

fn nan_points() {
    for (x, y) in [(NAN, 1.0), (1.0, NAN), (NAN, NAN)] {
        let result = validate_point(&Point2D::new(x, y));
        assert_eq!(result, Err(DataError::InvalidDataPoint));
    }
}

fn nan_limits() {
    for i in 0..4 {
        let mut limits = [0.0, 1.0, 0.0, 1.0];
        limits[i] = NAN;
        let [min_x, max_x, min_y, max_y] = limits;
        let result = DataBounds::new(min_x, max_x, min_y, max_y);
        assert_eq!(result.map(|_| ()), Err(DataError::InvalidDataPoint));
    }
    assert!(DataBounds::new(1.0, 0.0, 0.0, 1.0).is_err());
    assert!(DataBounds::new(-INF, INF, 0.0, 1.0).is_ok());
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
    for (min, max) in [
        (5.0, 5.0),
        (NAN, 1.0),
        (0.0, NAN),
        (0.0, INF),
        (-INF, 0.0),
        (f32::MIN, f32::MAX),
    ] {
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

fn average_in_window() {
    let average = |x: f32, y: f32, count: usize| {
        let mut ring = PointRingBuffer::<8>::new();
        for _ in 0..count {
            ring.push_point(Point2D::new(x, y)).unwrap();
        }
        let average = ring.moving_average(count).unwrap();
        (average.x, average.y)
    };
    assert_eq!(average(16777215.0, 0.1, 5), (16777215.0, 0.1));
    assert_eq!(average(1.0, 0.1, 7), (1.0, 0.1));
    assert_eq!(average(3e38, -3e38, 2), (3e38, -3e38));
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
    let size = |position| {
        let cell = GridLayout::new(2, 2).calculate_cell_viewport(area(100, 100), position, 2);
        let viewport = dashboard.get_viewport(position, area(100, 100));
        assert_eq!(viewport, cell);
        viewport.size
    };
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

    // The markers of a curve, and a curve of one point.
    let marked = |set| {
        let marker = MarkerStyle {
            shape: MarkerShape::Circle,
            size: 5,
            color: Rgb565::RED,
            visible: true,
        };
        let curve = CurveChart::builder().margins(Margins::all(set));
        curve.with_markers(marker).build().unwrap()
    };
    let same = draw(&marked(10), &data, 10).1.of(Rgb565::RED);
    assert_eq!(draw(&marked(30), &data, 10).1.of(Rgb565::RED), same);
    let mut right = config(0);
    right.margins = Margins::new(0, 0, 0, 40);
    let mut screen = Screen::default();
    let result = marked(0).draw(&values(&[5.0]), &right, area(100, 100), &mut screen);
    assert_eq!(result, Ok(()));
    // The plot area has the columns 40..100.
    let (first, last) = screen.columns().unwrap();
    assert!(((first + last) / 2 - 70).abs() <= 1);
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
    let plain = draw(&CurveChart::new(), &values(&YS), 10).1;
    for chart in [
        CurveChart::builder().with_x_axis(x_axis()).build().unwrap(),
        CurveChart::builder()
            .with_y_axis(y_axis(40.0))
            .build()
            .unwrap(),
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

    let grid = GridBuilder::new().horizontal_linear(GridSpacing::Pixels(20));
    let grid = CurveChart::builder().with_grid(grid.build());
    let grid = draw(&grid.build().unwrap(), &values(&YS), 10).1;
    assert!(grid.ink().len() > plain.ink().len(), "grid lines");
}

fn pie_radius() {
    let pie = PieChart::builder()
        .radius(200)
        .colors(&[Rgb565::RED, Rgb565::BLUE])
        .build()
        .unwrap();
    assert_eq!(draw(&pie, &values(&YS), 0).1.columns(), Some((1, 99)));
    assert_eq!(pie.radius(), 200);

    let columns = |radius, title: Option<&str>, size| {
        let pie = PieChart::builder().radius(radius).colors(&[Rgb565::RED]);
        let mut config = config(0);
        config.title = title.map(|t| t.try_into().unwrap());
        let mut screen = Screen::default();
        let pie = pie.build().unwrap();
        pie.draw(&values(&[1.0]), &config, size, &mut screen)
            .unwrap();
        let red = screen.0.iter().filter(|(_, c)| **c == Rgb565::RED);
        let xs = red.map(|((x, _), _)| *x);
        xs.clone().max().unwrap() - xs.min().unwrap() + 1
    };
    assert_eq!(columns(32, None, area(64, 64)), 2 * 31 + 1);
    assert_eq!(columns(32, None, area(65, 65)), 2 * 32 + 1);
    let title = Some("Title");
    assert_eq!(columns(32, title, area(65, 65 + 30)), 2 * 32 + 1);
    assert!(columns(32, title, area(65, 65)) < 2 * 32);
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

fn scale_limits() {
    let range = ChartError::InvalidRange;
    for (min, max) in [(NAN, 10.0), (1.0, NAN), (1.0, INF), (-INF, 10.0)] {
        let limits = ScaleConfig::new(min, max);
        assert_eq!(LinearScale::new(limits).err(), Some(range));
        assert_eq!(LogarithmicScale::new(limits, 2.0).err(), Some(range));
        assert_eq!(LogarithmicScale::base10(limits).err(), Some(range));
        assert_eq!(LogarithmicScale::natural(limits).err(), Some(range));
        for kind in [AxisScaleType::Linear, AxisScaleType::Log10] {
            assert_eq!(AxisScale::new(kind, limits).err(), Some(range));
        }
        let custom = CustomScale::new(limits, Ok, Ok);
        assert_eq!(custom.get_ticks(3).err(), Some(range));
    }
    let limits = ScaleConfig::new(1.0, 100.0);
    let base = Some(ChartError::InvalidConfiguration);
    for value in [NAN, INF] {
        assert_eq!(LogarithmicScale::new(limits, value).err(), base);
        assert_eq!(
            AxisScale::new(AxisScaleType::LogBase(value), limits).err(),
            base
        );
    }
    assert!(LogarithmicScale::new(limits, 2.0).is_ok());
}

fn bar_rows<C>(chart: &C, ys: &[f32; 2]) -> [(i32, i32); 2]
where
    C: Chart<Rgb565, Config = ChartConfig<Rgb565>, Data = Series>,
{
    let (result, screen) = draw(chart, &values(ys), 10);
    assert_eq!(result, Ok(()));
    [Rgb565::RED, Rgb565::BLUE].map(|color| {
        let rows = screen.0.iter().filter(|(_, c)| **c == color);
        let rows = rows.map(|((_, y), _)| *y);
        (rows.clone().min().unwrap(), rows.max().unwrap())
    })
}

fn bars_from_zero() {
    fn check<C>(chart: &C)
    where
        C: Chart<Rgb565, Config = ChartConfig<Rgb565>, Data = Series>,
    {
        let height = |(top, bottom): (i32, i32)| bottom - top + 1;
        let [low, high] = bar_rows(chart, &[10.0, 20.0]);
        assert_eq!(low.1, high.1, "both stand on the zero line");
        assert_eq!((height(low), height(high)), (40, 80));
        let [up, down] = bar_rows(chart, &[10.0, -10.0]);
        assert!(up.1 <= down.0, "{up:?} above, {down:?} below");
        assert!((height(up) - height(down)).abs() <= 1);
    }
    let colors = [Rgb565::RED, Rgb565::BLUE];
    check(&BarChart::builder().colors(&colors).build().unwrap());
    let animated = AnimatedBarChart::builder().colors(&colors).build();
    check(&animated.unwrap());
}

fn full_streaming_buffer() {
    let points = || (0..300).map(|i| Point2D::new(i as f32, 0.0));
    let mut buffer = UnifiedStreamingBuffer::<256>::new();
    let mut source = StreamingDataSource::<256>::new(1);
    for point in points() {
        buffer.push(point).unwrap();
        source.update(point).unwrap();
    }
    let xs = |data: Vec<Point2D>| (data.len(), data[0].x, data[data.len() - 1].x);
    assert_eq!(xs(buffer.data().collect()), (256, 44.0, 299.0));
    assert_eq!(xs(source.data().collect()), (256, 44.0, 299.0));

    let config = StreamingConfig::new().with_memory_threshold(80.0);
    let mut limited = UnifiedStreamingBuffer::<256>::with_config(config);
    let stored = points().take_while(|p| limited.push(*p).is_ok()).count();
    assert_eq!(stored, 205);
    let full = Err(ChartError::DataError(DataError::BufferFull));
    assert_eq!(limited.push(Point2D::new(0.0, 0.0)), full);
}

fn dropped_points() {
    let dropped = |config| {
        let mut buffer = UnifiedStreamingBuffer::<4>::with_config(config);
        for i in 0..10 {
            let _ = buffer.push(Point2D::new(i as f32, 0.0));
        }
        buffer.metrics().dropped_points
    };
    // Six points are overwritten, or seven are refused.
    assert_eq!(dropped(StreamingConfig::new()), 6);
    let config = StreamingConfig::new().with_memory_threshold(50.0);
    assert_eq!(dropped(config), 7);
}

fn uniform_endpoints() {
    let data = values(&[0.0; 10]);
    let xs = |config: DownsamplingConfig| {
        let kept: StaticDataSeries<Point2D, 16> =
            data.downsample_uniform(&config.with_max_points(5)).unwrap();
        kept.iter().map(|p| p.x).collect::<Vec<_>>()
    };
    let config = DownsamplingConfig::new();
    assert_eq!(xs(config.clone()), [0.0, 2.0, 5.0, 7.0, 9.0]);
    let config = config.with_preserve_endpoints(false);
    assert_eq!(xs(config), [0.0, 2.0, 4.0, 6.0, 8.0]);
}

fn nice_bounds() {
    let bounds = FloatBounds::new(13.0, 20.0, 0.0, 97.0).unwrap();
    let nice = bounds.nice_bounds();
    let nice = (nice.min_x, nice.max_x, nice.min_y, nice.max_y);
    assert_eq!(nice, (13.0, 20.0, 0.0, 100.0));
}

fn single_value_pie() {
    let pie = PieChart::builder()
        .radius(30)
        .colors(&[Rgb565::RED, Rgb565::BLUE]);
    let pie = pie.build().unwrap();
    // A disc of radius 30 has 2821 pixels; a line from its centre has 30.
    for (ys, color) in [(&[5.0][..], Rgb565::RED), (&[0.0, 5.0, 0.0], Rgb565::BLUE)] {
        let (result, screen) = draw(&pie, &values(ys), 0);
        assert_eq!(result, Ok(()));
        assert!(screen.of(color).len() > 2700, "{ys:?}");
        assert_eq!(screen.ink().len(), screen.of(color).len(), "{ys:?}");
    }
    let donut = PieChart::builder().radius(30).donut(15);
    let donut = donut.colors(&[Rgb565::RED]).build().unwrap();
    let (result, screen) = draw(&donut, &values(&[5.0]), 0);
    assert_eq!(result, Ok(()));
    assert!(screen.of(Rgb565::RED).len() > 2000);
}

fn full_pie_radius() {
    let pie = PieChart::builder().radius(100);
    let pie = pie.colors(&[Rgb565::RED, Rgb565::BLUE]).build().unwrap();
    let mut screen = Screen::default();
    pie.draw(&values(&YS), &config(0), area(300, 300), &mut screen)
        .unwrap();
    assert_eq!(screen.columns(), Some((50, 250)));
}

fn low_pie_title() {
    let pie = PieChart::builder().radius(5).colors(&[Rgb565::RED]).build();
    let pie = pie.unwrap();
    let black = |height| {
        let mut config = config(0);
        config.title = Some("Title".try_into().unwrap());
        let mut screen = Screen::default();
        pie.draw(&values(&[1.0]), &config, area(100, height), &mut screen)
            .unwrap();
        screen.0.values().any(|c| *c == Rgb565::BLACK)
    };
    assert!(!black(17));
    assert!(black(18));
}

fn legend_order() {
    fn check<L: Legend<Rgb565>>(mut legend: L, entry: impl Fn(&str) -> L::Entry) {
        for label in ["a", "b", "c", "d"] {
            legend.add_entry(entry(label)).unwrap();
        }
        legend.remove_entry(0).unwrap();
        let labels: Vec<_> = legend.entries().iter().map(|e| e.label()).collect();
        assert_eq!(labels, ["b", "c", "d"]);
    }
    let bar = || LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    };
    let place = LegendPlace::Right;
    check(CompactLegend::new(place), |label| {
        CompactLegendEntry::new(label, bar()).unwrap()
    });
    check(CustomLegend::new(place), |label| {
        CustomLegendEntry::new(label, bar()).unwrap()
    });
}

fn signed_hex() {
    for hex in ["#+1+2+3", "#+12233"] {
        assert_eq!(ColorUtils::from_hex(hex), None);
    }
    assert_eq!(ColorUtils::from_hex("#Ff0000"), Some(Rgb565::RED));
}

fn buffer_full() {
    static FULL: Mutex<u32> = Mutex::new(0);
    for (mode, overwritten) in [
        (OverflowMode::Overwrite, 2),
        (OverflowMode::Callback, 2),
        (OverflowMode::Reject, 0),
    ] {
        let config = RingBufferConfig::new().with_enable_events(true);
        let mut ring = PointRingBuffer::<3>::with_config(config.with_overflow_mode(mode));
        ring.set_event_handler(|event| {
            if matches!(event, RingBufferEvent::BufferFull) {
                *FULL.lock().unwrap() += 1;
            }
        });
        *FULL.lock().unwrap() = 0;
        for i in 0..5 {
            let _ = ring.push(Point2D::new(i as f32, 0.0));
            assert_eq!(*FULL.lock().unwrap(), u32::from(i >= 2));
        }
        assert!(ring.is_full());
        assert_eq!(ring.stats().overflow_count, overwritten);
    }
}

fn lttb_points() {
    let ys: Vec<f32> = (0..12).map(|i| ((i * i * 7) % 13) as f32).collect();
    let xs = |max_points| {
        let config = DownsamplingConfig::new().with_max_points(max_points);
        let kept: StaticDataSeries<Point2D, 16> = values(&ys).downsample_lttb(&config).unwrap();
        kept.iter().map(|p| p.x).collect::<Vec<_>>()
    };
    assert!(xs(0).is_empty());
    assert_eq!(xs(1), [0.0]);
    assert_eq!(xs(3), [0.0, 3.0, 11.0]);
}

fn aggregate_groups() {
    use AggregationStrategy::{Max, Median, Min, MinMax};
    let one = |strategy, ys: &[f32]| {
        let config = AggregationConfig::new()
            .with_strategy(strategy)
            .with_target_points(1)
            .with_preserve_endpoints(false);
        let result: StaticDataSeries<Point2D, 4> = values(ys).aggregate(&config).unwrap();
        let ys: Vec<f32> = result.iter().map(|p| p.y).collect();
        assert_eq!(ys.len(), 1);
        ys[0]
    };
    let long: Vec<f32> = (0..99).map(|i| i as f32).collect();
    assert_eq!(one(Median, &long), 49.0);
    for (strategy, expected) in [(Median, 4.0), (Max, 5.0), (Min, 1.0), (MinMax, 5.0)] {
        for ys in [[NAN, 1.0, 5.0, 3.0], [1.0, 5.0, NAN, 3.0]] {
            assert_eq!(one(strategy, &ys), expected, "{strategy:?} {ys:?}");
        }
        assert!(one(strategy, &[NAN, NAN]).is_nan());
    }
}

fn distance() {
    let distance = Point2D::new(0.0, 0.0).distance_to(&Point2D::new(3.0, 4.0));
    if cfg!(any(feature = "floating-point", feature = "libm-math")) {
        assert!((distance - 5.0).abs() < 1e-5, "{distance}");
    } else {
        assert_eq!(distance, 7.0);
    }
}

fn from_number() {
    let round = |value: f32| <i32 as NumericConversion<i32>>::from_number(value.to_number());
    assert_eq!([-1.5, -0.5, 1.5].map(round), [-1, 0, 1]);
}

fn animator_overshoot() {
    for easing in [
        EasingFunction::Linear,
        EasingFunction::EaseIn,
        EasingFunction::EaseOut,
        EasingFunction::EaseInOut,
    ] {
        let animator = ChartAnimator::new(10.0_f32, 20.0, easing);
        for progress in [100, 101, 200, 255] {
            assert_eq!(animator.value_at(progress), Some(20.0));
        }
    }
}

fn long_title() {
    // 63 bytes and a two-byte character.
    let long = format!("{}é", "x".repeat(63));
    let cut = Some("x".repeat(63));
    let title = |config: &ChartConfig<Rgb565>| config.title.as_ref().map(|t| t.to_string());
    let line = LineChart::builder().with_title("old").with_title(&long);
    assert_eq!(title(line.build().unwrap().config()), cut);
    let scatter = ScatterChart::builder().with_title("old").with_title(&long);
    assert_eq!(title(scatter.build().unwrap().config()), cut);

    let pie = |title: Option<&str>| {
        let pie = PieChart::builder().radius(20).colors(&[Rgb565::RED]);
        let pie = if let Some(title) = title {
            pie.with_title(title)
        } else {
            pie
        };
        let pie = pie.build().unwrap();
        let mut screen = Screen::default();
        pie.draw(&values(&[1.0]), pie.config(), area(100, 100), &mut screen)
            .unwrap();
        (
            screen.rows_of(Rgb565::RED).unwrap(),
            screen.rows_of(Rgb565::BLACK).is_some(),
        )
    };
    assert_eq!(pie(None), ((30, 70), false));
    assert_eq!(pie(Some(&long)), ((45, 85), true));
}

fn line_rows(ys: &[f32; 4]) -> [i32; 4] {
    let line = LineChart::builder().line_color(Rgb565::RED).build();
    let (result, screen) = draw(&line.unwrap(), &values(ys), 10);
    assert_eq!(result, Ok(()));
    let line = screen.of(Rgb565::RED);
    [10, 36, 62, 89].map(|x| line.iter().find(|p| p.0 == x).unwrap().1)
}

fn backend_values() {
    let small = line_rows(&[1.0, 4.0, 2.0, 3.0]);
    assert!(small[1] < small[3] && small[3] < small[2] && small[2] < small[0]);
    for scale in [10_000.0, 0.0001] {
        let rows = line_rows(&[1.0, 4.0, 2.0, 3.0].map(|y| y * scale));
        for (row, expected) in rows.iter().zip(small) {
            assert!((row - expected).abs() <= 1, "{rows:?}, {small:?}");
        }
    }
}

fn curve_pixels(curve: CurveChartBuilder<Rgb565>, ys: &[f32]) -> BTreeMap<(i32, i32), Rgb565> {
    let (result, screen) = draw(&curve.build().unwrap(), &values(ys), 10);
    assert_eq!(result, Ok(()));
    screen.0
}

fn spline_shape() {
    let linear = || CurveChart::builder().interpolation_type(InterpolationType::Linear);
    let straight = [1.0, 2.0, 3.0, 4.0];
    let pixels = curve_pixels(CurveChart::builder(), &straight);
    assert_eq!(pixels, curve_pixels(linear(), &straight));
    let pixels = curve_pixels(CurveChart::builder(), &YS);
    assert_ne!(pixels, curve_pixels(linear(), &YS));
}

fn curve_settings() {
    let catmull = || CurveChart::builder().interpolation_type(InterpolationType::CatmullRom);
    let plain = curve_pixels(catmull(), &YS);
    assert_ne!(curve_pixels(catmull().closed(true), &YS), plain);
    assert_eq!(curve_pixels(catmull().tension(0.5), &YS), plain);
    for tension in [0.0, 1.0] {
        assert_ne!(curve_pixels(catmull().tension(tension), &YS), plain);
    }

    let marked = |shape| {
        let marker = MarkerStyle {
            shape,
            size: 9,
            color: Rgb565::RED,
            visible: true,
        };
        curve_pixels(catmull().with_markers(marker), &YS)
    };
    let circles = marked(MarkerShape::Circle);
    for shape in [
        MarkerShape::Square,
        MarkerShape::Diamond,
        MarkerShape::Triangle,
    ] {
        assert_ne!(marked(shape), circles);
    }
}

fn scatter_settings() {
    let connected = |pattern| {
        let chart = ScatterChart::builder().with_connections(ConnectionStyle {
            color: Rgb565::RED,
            width: 1,
            pattern,
        });
        let (result, screen) = draw(&chart.build().unwrap(), &values(&YS), 10);
        assert_eq!(result, Ok(()));
        screen.of(Rgb565::RED).len()
    };
    let solid = connected(ScatterPattern::Solid);
    let dashed = connected(ScatterPattern::Dashed);
    assert!(connected(ScatterPattern::Dotted) < dashed && dashed < solid);

    let marker = |shape| {
        let chart = ScatterChart::builder().point_size(15).point_shape(shape);
        draw(&chart.build().unwrap(), &values(&[1.0]), 10).1.ink()
    };
    assert_ne!(marker(PointShape::Star), marker(PointShape::Circle));
}

fn reversed_axes() {
    let axis = |from, to, orientation, position| LinearAxis::new(from, to, orientation, position);
    // The columns and rows of the markers of one point.
    let draw_point = |x: (f32, f32), y: (f32, f32)| {
        let (bottom, left) = (AxisPosition::Bottom, AxisPosition::Left);
        let chart = ScatterChart::builder()
            .with_x_axis(axis(x.0, x.1, AxisOrientation::Horizontal, bottom))
            .with_y_axis(axis(y.0, y.1, AxisOrientation::Vertical, left))
            .point_color(Rgb565::MAGENTA);
        let (result, screen) = draw(&chart.build().unwrap(), &series(&[(2.0, 3.0)]), 10);
        assert_eq!(result, Ok(()));
        let column = screen.of(Rgb565::MAGENTA)[0].0;
        (column, screen.rows_of(Rgb565::MAGENTA).unwrap().0, screen)
    };
    let (up, down) = ((0.0, 10.0), (10.0, 0.0));
    let (column, row, forward) = draw_point(up, up);
    assert!(column < 40 && row > 50);
    let (mirrored, same_row, across) = draw_point(down, up);
    assert!(mirrored > 60 && same_row == row);
    let (same_column, mirrored, _) = draw_point(up, down);
    assert!(mirrored < 40 && same_column == column);
    // Below the X axis only the forward one has ticks.
    let ticks = |screen: &Screen| screen.ink().iter().filter(|p| p.0 > 15 && p.1 > 91).count();
    assert!(ticks(&forward) > 0);
    assert_eq!(ticks(&across), 0);
}

fn distance_colors() {
    let colors = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE, Rgb565::YELLOW];
    // The colour of each point, found at its place on the screen.
    let colors_of = |points: &[(f32, f32)], places: &[(i32, i32)]| {
        let chart = ScatterChart::builder().with_color_mapping(ColorMapping {
            colors: colors.into_iter().collect(),
            strategy: ColorMappingStrategy::DistanceBased,
        });
        let (result, screen) = draw(&chart.build().unwrap(), &series(points), 10);
        assert_eq!(result, Ok(()));
        places.iter().map(|at| screen.0[at]).collect::<Vec<_>>()
    };
    let (low, middle, high) = ((10, 89), (49, 49), (89, 10));
    let negative = [(-10.0, -10.0), (-5.0, -5.0), (0.0, 0.0)];
    assert_eq!(
        colors_of(&negative, &[low, middle, high]),
        [Rgb565::YELLOW, Rgb565::GREEN, Rgb565::RED]
    );
    // (37, 7) is just below two thirds of the farthest distance.
    let boundary = [(0.0, 0.0), (37.0, 7.0), (40.0, 40.0)];
    assert_eq!(colors_of(&boundary, &[(83, 75)]), [Rgb565::GREEN]);
}

fn offset_inside() {
    let chart = ScatterChart::builder()
        .point_color(Rgb565::MAGENTA)
        .with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: 8,
            strategy: CollisionStrategy::Offset,
        });
    // The second point is in the lower right corner, and so is the third.
    let data = series(&[(0.0, 10.0), (10.0, 0.0), (10.0, 0.0)]);
    let (result, screen) = draw(&chart.build().unwrap(), &data, 10);
    assert_eq!(result, Ok(()));
    let markers = screen.of(Rgb565::MAGENTA);
    assert!(markers.contains(&(81, 81)), "moved left and up");
    assert!(markers.iter().all(|p| p.0 < 93 && p.1 < 93));
}

fn scatter_outside() {
    let markers = |y: f32| {
        let chart = ScatterChart::builder()
            .point_color(Rgb565::MAGENTA)
            .point_size(5)
            .with_x_axis(x_axis())
            .with_y_axis(y_axis(20.0));
        let (result, screen) = draw(&chart.build().unwrap(), &values(&[y]), 10);
        assert_eq!(result, Ok(()));
        screen.of(Rgb565::MAGENTA)
    };
    assert!(!markers(15.0).is_empty());
    for outside in [-5.0, 25.0] {
        assert!(markers(outside).is_empty());
    }
}

fn title_on_black() {
    let pie = PieChart::builder().radius(20).colors(&[Rgb565::RED]);
    let pie = pie.build().unwrap();
    let title = |background| {
        let mut config = config(0);
        config.title = Some("Title".try_into().unwrap());
        config.background_color = background;
        let mut screen = Screen::default();
        pie.draw(&values(&[1.0]), &config, area(100, 100), &mut screen)
            .unwrap();
        [Rgb565::WHITE, Rgb565::BLACK].map(|color| !screen.of(color).is_empty())
    };
    // The background itself is black.
    assert_eq!(title(Some(Rgb565::BLACK)), [true, true]);
    for background in [Some(Rgb565::new(1, 1, 1)), Some(BACKGROUND), None] {
        assert_eq!(title(background), [false, true]);
    }
}

fn donut_hole() {
    let donut = PieChart::builder().radius(20).donut(10);
    let donut = donut.colors(&[Rgb565::RED]);
    let donut = donut.background_color(Rgb565::MAGENTA).build().unwrap();
    let screen = draw(&donut, &values(&[1.0]), 0).1;
    assert_eq!(screen.0[&(50, 50)], BACKGROUND);
}

fn stacked(layers: &[&[f32]]) -> StackedData<Point2D, 256> {
    let mut data = StackedData::new();
    for (ys, color) in layers.iter().zip([Rgb565::RED, Rgb565::BLUE]) {
        data.add_layer(values(ys), "a", color).unwrap();
    }
    data
}

fn stacked_background() {
    let data = stacked(&[&[10.0, 5.0], &[5.0, 5.0]]);
    let bars = AnimatedStackedBarChart::builder().build().unwrap();
    let lines = AnimatedStackedLineChart::builder().build().unwrap();
    for screen in [draw(&bars, &data, 10).1, draw(&lines, &data, 10).1] {
        assert_eq!(screen.0.len(), 100 * 100);
        assert_eq!(screen.0[&(0, 0)], BACKGROUND);
    }
}

fn stacked_scale() {
    let bars = AnimatedStackedBarChart::builder().build().unwrap();
    let lines = AnimatedStackedLineChart::builder().build().unwrap();
    // The plot area is y 10..90.
    let check = |data: &StackedData<Point2D, 256>| {
        let drawn = [draw(&bars, data, 10), draw(&lines, data, 10)];
        drawn.map(|(result, screen)| {
            assert_eq!(result, Ok(()));
            let ink = screen.ink();
            assert!(!ink.is_empty());
            assert!(ink.iter().all(|p| (9..90).contains(&p.1)));
            screen.0
        })
    };
    check(&stacked(&[&[10.0, 5.0], &[-5.0, 0.0]]));
    let zero = check(&stacked(&[&[10.0, 5.0], &[0.0, 5.0]]));
    for value in [NAN, INF, -INF] {
        assert_eq!(check(&stacked(&[&[10.0, 5.0], &[value, 5.0]])), zero);
    }
}

fn stacked_fill() {
    let lines = AnimatedStackedLineChart::builder().build().unwrap();
    let data = stacked(&[&[10.0, 5.0], &[5.0, 5.0]]);
    let ink = draw(&lines, &data, 10).1.ink();
    // The plot area is 10..90 both ways.
    assert_eq!(ink.iter().map(|p| p.1).max(), Some(89));
    let column = |x| ink.iter().filter(|p| p.0 == x).count();
    assert!(column(89) > 40 && column(89).abs_diff(column(88)) <= 1);
    assert_eq!(column(90), 0);
}

fn dashed_grid() {
    let grid = |dashed: bool| {
        let grid = GridBuilder::new().horizontal_linear(GridSpacing::Pixels(20));
        let grid = if dashed { grid.dashed() } else { grid };
        let line = LineChart::builder().line_color(Rgb565::RED);
        let line = line.with_grid(grid.build()).build().unwrap();
        let screen = draw(&line, &values(&[5.0, 5.0]), 10).1;
        let ink = screen.0.into_values();
        let ink: Vec<_> = ink
            .filter(|c| ![BACKGROUND, Rgb565::RED].contains(c))
            .collect();
        (ink[0].r(), ink.len())
    };
    let (solid, dashed) = (grid(false), grid(true));
    assert!(dashed.0 > solid.0, "lighter");
    assert!(dashed.1 < solid.1, "with gaps");
}

fn symbols(entry: LegendEntryType<Rgb565>) -> [Screen; 2] {
    let builder = StandardLegendBuilder::new().add_entry("A", entry.clone());
    let standard = builder.unwrap().build().unwrap();
    let mut default = DefaultLegend::new(LegendPlace::Right);
    default.add_entry("A", entry).unwrap();
    let mut screens = [Screen::default(), Screen::default()];
    StandardLegendRenderer::new()
        .render(&standard, area(120, 40), &mut screens[0])
        .unwrap();
    DefaultLegendRenderer::new()
        .render(&default, area(120, 40), &mut screens[1])
        .unwrap();
    screens
}

fn legend_style() {
    let dark_gray = Rgb565::new(8, 16, 8);
    let gray = Rgb565::new(16, 32, 16);
    let professional = LegendStyle::professional;
    let own = professional()
        .with_text(TextStyle::professional().with_color(Rgb565::MAGENTA))
        .with_background(BackgroundStyle::professional().with_border_color(Some(Rgb565::BLUE)));
    let old = professional()
        .with_text(TextStyle::professional().with_color(Rgb565::BLACK))
        .with_background(BackgroundStyle::professional().with_border_color(None));
    // The colours in the picture, of these four.
    let check = |style: LegendStyle<Rgb565>, expected: [bool; 5]| {
        let entry = || LegendEntryType::Bar {
            color: Rgb565::RED,
            border_color: None,
            border_width: 0,
        };
        let standard = StandardLegendBuilder::new().style(style.clone());
        let standard = standard.add_entry("A", entry()).unwrap();
        let mut default = DefaultLegend::new(LegendPlace::Right);
        default.set_style(style);
        default.add_entry("A", entry()).unwrap();
        let mut screens = [Screen::default(), Screen::default()];
        StandardLegendRenderer::new()
            .render(&standard.build().unwrap(), area(120, 40), &mut screens[0])
            .unwrap();
        DefaultLegendRenderer::new()
            .render(&default, area(120, 40), &mut screens[1])
            .unwrap();
        for screen in screens {
            let colors = [
                dark_gray,
                gray,
                Rgb565::MAGENTA,
                Rgb565::BLUE,
                Rgb565::BLACK,
            ];
            assert_eq!(colors.map(|c| !screen.of(c).is_empty()), expected);
        }
    };
    check(professional(), [true, true, false, false, false]);
    check(own, [false, false, true, true, false]);
    check(old, [false, false, false, false, true]);
}

fn legend_symbols() {
    let line = |pattern, marker| LegendEntryType::Line {
        color: Rgb565::RED,
        width: 2,
        pattern,
        marker,
    };
    let bar = LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: Some(Rgb565::BLUE),
        border_width: 2,
    };
    let custom = |shape| LegendEntryType::Custom {
        color: Rgb565::RED,
        shape,
        size: 14,
    };
    let marker = embedded_charts::legend::types::MarkerStyle::new(
        embedded_charts::legend::types::MarkerShape::Circle,
        Rgb565::BLUE,
        6,
        true,
    );
    for legend in [0, 1] {
        let red = |entry| symbols(entry)[legend].of(Rgb565::RED);
        let blue = |entry| symbols(entry)[legend].of(Rgb565::BLUE);
        let solid = red(line(LinePattern::Solid, None));
        assert!(red(line(LinePattern::Dashed, None)).len() < solid.len());
        assert!(!blue(line(LinePattern::Solid, Some(marker.clone()))).is_empty());
        assert!(!blue(bar.clone()).is_empty());
        let circle = red(custom(SymbolShape::Circle));
        for shape in [
            SymbolShape::Square,
            SymbolShape::Triangle,
            SymbolShape::Diamond,
            SymbolShape::Star,
            SymbolShape::Cross,
        ] {
            assert_ne!(red(custom(shape)), circle, "{shape:?}");
        }
    }
}

fn legend_size() {
    let entry = || LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    };
    let widths = |label: &str, orientation| {
        let mut default = DefaultLegend::new(LegendPlace::Right);
        default.set_orientation(orientation);
        default.add_entry("A", entry()).unwrap();
        default.add_entry(label, entry()).unwrap();
        let standard = StandardLegendBuilder::new().orientation(orientation);
        let standard = standard.add_entry("A", entry()).unwrap();
        let standard = standard.add_entry(label, entry()).unwrap();
        let standard = standard.build().unwrap();
        [
            default.calculate_size().width,
            standard.calculate_size().width,
        ]
    };
    for orientation in [LegendOrientation::Vertical, LegendOrientation::Horizontal] {
        let [short, long] = ["abc", "abcdefghijklmnopqrstuvwxyz"].map(|l| widths(l, orientation));
        assert_eq!(widths("é°Ω", orientation), short);
        // 23 more characters, 6 px each.
        assert_eq!(long, short.map(|width| width + 23 * 6));
    }
}

/// Data that leaves the range 0..20 of the y axis.
fn cut_at_plot_area() {
    fn check<C>(chart: &C)
    where
        C: Chart<Rgb565, Config = ChartConfig<Rgb565>, Data = Series>,
    {
        for y in [40.0, -200.0, 1e5, -1e9] {
            let (result, screen) = draw(chart, &values(&[10.0, 10.0, y, 10.0, 10.0]), 10);
            assert_eq!(result, Ok(()));
            // Between the points in the columns 30 and 50, up or down to the edge.
            let line = screen.of(Rgb565::GREEN);
            assert!(line.iter().all(|p| (10..90).contains(&p.1)), "{y}");
            let rows = line.iter().filter(|p| (28..50).contains(&p.0)).map(|p| p.1);
            if y > 0.0 {
                assert!(rows.min().unwrap() <= 12, "{y}");
            } else {
                // The axis covers the last rows.
                assert!(rows.max().unwrap() >= 86, "{y}");
            }
            let markers = screen.of(Rgb565::MAGENTA);
            assert!(!markers.is_empty());
            assert!(!markers.iter().any(|p| (44..56).contains(&p.0)), "{y}");
            let fill = screen.of(Rgb565::BLUE);
            assert!(!fill.is_empty() && fill.iter().all(|p| (10..90).contains(&p.1)));
        }
    }
    let line = LineChart::builder().line_color(Rgb565::GREEN);
    let line = line
        .with_markers(marker(Rgb565::MAGENTA))
        .fill_area(Rgb565::BLUE);
    let line = line.with_x_axis(x_axis()).with_y_axis(y_axis(20.0));
    check(&line.build().unwrap());
    let curve = CurveChart::builder().line_color(Rgb565::GREEN);
    let curve = curve.interpolation_type(InterpolationType::Linear);
    let curve = curve
        .with_markers(marker(Rgb565::MAGENTA))
        .fill_area(Rgb565::BLUE);
    let curve = curve.with_x_axis(x_axis()).with_y_axis(y_axis(20.0));
    check(&curve.build().unwrap());
}

fn cut_at_viewport() {
    let viewport = Rectangle::new(Point::new(50, 50), Size::new(100, 100));
    let line = LineChart::builder().line_color(Rgb565::GREEN).line_width(5);
    let line = line.with_markers(marker(Rgb565::MAGENTA));
    let line = line.with_x_axis(x_axis()).with_y_axis(y_axis(30.0));
    let line = line.build().unwrap();
    for margin in [0, 10] {
        let mut screen = Screen::default();
        let result = line.draw(&values(&YS), &config(margin), viewport, &mut screen);
        assert_eq!(result, Ok(()));
        assert!(!screen.ink().is_empty());
        for (x, y) in screen.ink() {
            assert!(viewport.contains(Point::new(x, y)), "{x}, {y}");
        }
    }
}

fn single_point() {
    fn dot<C>(chart: &C)
    where
        C: Chart<Rgb565, Config = ChartConfig<Rgb565>, Data = Series>,
    {
        let (result, screen) = draw(chart, &values(&[5.0]), 10);
        assert_eq!(result, Ok(()));
        assert_eq!(screen.ink().len(), 3 * 3);
    }
    dot(&LineChart::builder().line_width(3).build().unwrap());
    dot(&CurveChart::builder().line_width(3).build().unwrap());
    let stacked_lines = AnimatedStackedLineChart::builder().build().unwrap();
    let (result, screen) = draw(&stacked_lines, &stacked(&[&[5.0], &[5.0]]), 10);
    assert_eq!(result, Ok(()));
    for color in [Rgb565::RED, Rgb565::BLUE] {
        assert!(!screen.of(color).is_empty());
    }
}

fn anti_aliased_line() {
    #[cfg(feature = "anti-aliasing")]
    {
        let line = |smooth| {
            let line = LineChart::builder().line_color(Rgb565::WHITE).line_width(3);
            line.smooth(smooth).anti_alias(Rgb565::BLACK)
        };
        let pixels = |smooth| {
            let screen = draw(&line(smooth).build().unwrap(), &values(&YS), 10).1;
            screen.of(Rgb565::WHITE)
        };
        assert_ne!(pixels(true), pixels(false));

        for smooth in [false, true] {
            let filled = line(smooth).fill_area(Rgb565::BLUE).build().unwrap();
            let mut config = config(10);
            config.background_color = Some(Rgb565::BLACK);
            let mut screen = Screen::default();
            filled
                .draw(&values(&YS), &config, area(100, 100), &mut screen)
                .unwrap();
            // The line is white and the background black, so the seam was grey.
            let plain = [Rgb565::WHITE, Rgb565::BLACK, Rgb565::BLUE];
            let seam = screen.0.iter().filter(|((x, y), c)| {
                !plain.contains(c)
                    && screen.0.get(&(*x, y + 1)) == Some(&Rgb565::BLUE)
                    && c.b().abs_diff(c.r()) <= 1
            });
            assert_eq!(seam.count(), 0);
        }
    }
}

/// Labels of the major ticks and values of the minor ticks.
fn ticks<T: AxisValue>(min: T, max: T, minor: usize) -> (Vec<String>, Vec<T>) {
    let generator = LinearTickGenerator::new(5);
    let generator = match minor {
        0 => generator,
        _ => generator.with_minor_ticks(minor),
    };
    let ticks = generator.generate_ticks(min, max, 32);
    let labels = ticks.iter().filter_map(|t| t.label.as_ref());
    let minor = ticks.iter().filter(|t| !t.is_major).map(|t| t.value);
    (labels.map(|l| l.to_string()).collect(), minor.collect())
}

fn axis_ticks() {
    let labels = |min: f32, max: f32| ticks(min, max, 0).0;
    assert_eq!(labels(0.0, 1.0), ["0.0", "0.5", "1.0"]);
    assert_eq!(labels(-45.0, 45.0), ["-40", "-20", "0", "20", "40"]);
    assert_eq!(labels(13.0, 97.0), ["20", "40", "60", "80"]);
    assert_eq!(labels(0.0, 1e10), ["0", "5e9", "1e10"]);
    assert_eq!(ticks(-45, 45, 0).0, labels(-45.0, 45.0));
    // An axis that already had ticks keeps them.
    assert_eq!(labels(0.0, 100.0), ["0", "50", "100"]);
}

fn exact_ticks() {
    let (labels, minor) = ticks(0, 8, 4);
    assert_eq!(labels, ["0", "2", "4", "6", "8"]);
    assert_eq!(minor, [1, 3, 5, 7]);
    let expected = ["1700000000", "1700001000", "1700002000", "1700003000"];
    assert_eq!(ticks(1_700_000_000, 1_700_003_600, 0).0, expected);
    assert_eq!(ticks(1.7e9_f32, 1_700_003_600_f32, 0).0, expected);
    assert!(ticks(i32::MIN, i32::MAX, 0).0.len() >= 2);
}

fn format_value() {
    assert_eq!(AxisValue::format(&42.7_f32).as_str(), "42.7");
    assert_eq!(AxisValue::format(&3e9_f32).as_str(), "3e9");
    assert_eq!(AxisValue::format(&42.0_f32).as_str(), "42");
}

fn nice_step() {
    for (value, step) in [(0.03, 0.05), (0.3, 0.5), (1e17, 1e17), (3.0, 5.0)] {
        assert_eq!(<f32 as AxisValue>::nice_step(value), step);
    }
}

fn label_color() {
    let mut style = AxisStyle::new();
    style.labels.color = Rgb565::MAGENTA;
    let mut screen = Screen::default();
    let plot = Rectangle::new(Point::new(30, 30), Size::new(60, 40));
    x_axis().with_style(style).draw(plot, &mut screen).unwrap();
    assert!(!screen.of(Rgb565::MAGENTA).is_empty());
}

fn label_alignment() {
    let places = [
        (AxisOrientation::Horizontal, AxisPosition::Bottom),
        (AxisOrientation::Horizontal, AxisPosition::Top),
        (AxisOrientation::Vertical, AxisPosition::Left),
        (AxisOrientation::Vertical, AxisPosition::Right),
    ];
    for (orientation, position) in places {
        // First and last column of the labels.
        let columns = |alignment: Option<TextAlignment>| {
            let mut style = AxisStyle::new();
            style.labels.color = Rgb565::MAGENTA;
            if let Some(alignment) = alignment {
                style.labels = style.labels.with_alignment(alignment);
            }
            let axis = LinearAxis::<f32, Rgb565>::new(0.0, 100.0, orientation, position);
            let mut screen = Screen::default();
            let viewport = Rectangle::new(Point::new(100, 100), Size::new(101, 101));
            axis.with_style(style).draw(viewport, &mut screen).unwrap();
            let ink = screen.of(Rgb565::MAGENTA);
            (ink.first().unwrap().0, ink.last().unwrap().0)
        };
        let [start, center, end] = [
            TextAlignment::Start,
            TextAlignment::Center,
            TextAlignment::End,
        ]
        .map(|alignment| columns(Some(alignment)));
        assert_eq!(columns(None), center);
        assert!(start.0 > center.0 && start.1 > center.1, "{position:?}");
        assert!(end.0 < center.0 && end.1 < center.1, "{position:?}");
    }
}

fn inverse_transform() {
    for orientation in [AxisOrientation::Horizontal, AxisOrientation::Vertical] {
        let one = Rectangle::new(Point::zero(), Size::new(1, 1));
        let float = LinearAxis::<f32, Rgb565>::new(100.0, 200.0, orientation, AxisPosition::Bottom);
        let whole = LinearAxis::<i32, Rgb565>::new(100, 200, orientation, AxisPosition::Bottom);
        for pixel in [-5, 0, 5] {
            assert_eq!(float.inverse_transform(pixel, one), 100.0);
            assert_eq!(whole.inverse_transform(pixel, one), 100);
        }
        let (min, max) = (1_700_000_000, 1_700_000_060);
        let large = LinearAxis::<i32, Rgb565>::new(min, max, orientation, AxisPosition::Bottom);
        let plot = area(61, 61);
        let mut read: Vec<i32> = (0..61)
            .map(|pixel| large.inverse_transform(pixel, plot))
            .collect();
        read.sort_unstable();
        assert_eq!(read, (min..=max).collect::<Vec<_>>());
    }
}

fn log_ticks() {
    let ticks = |min, max| {
        let scale = LogarithmicScale::base10(ScaleConfig::new(min, max)).unwrap();
        scale.get_ticks(10).unwrap().to_vec()
    };
    assert_eq!(ticks(1.0, 1000.0), [1.0, 10.0, 100.0, 1000.0]);
    let all: Vec<f32> = (1..=10).map(|i| i as f32 * 1000.0).collect();
    assert_eq!(ticks(1000.0, 10_000.0), all);
}

fn log_tick_generator() {
    let ticks = |min: f32, max, count| {
        let ticks = LogTickGenerator::new().generate_ticks(min, max, count);
        let ticks = ticks
            .iter()
            .map(|t| (t.value, t.label.as_ref().unwrap().to_string()));
        ticks.collect::<Vec<_>>()
    };
    let spread: Vec<f32> = ticks(1.0, 1e20, 5).iter().map(|t| t.0).collect();
    assert_eq!(spread, [1.0, 1e5, 1e10, 1e15, 1e20]);
    let all: Vec<f32> = ticks(1.0, 1000.0, 5).iter().map(|t| t.0).collect();
    assert_eq!(all, [1.0, 10.0, 100.0, 1000.0]);
    assert_eq!(ticks(0.001, 1.0, 5)[0], (0.001, "0.001".to_string()));
}

fn log_minor_ticks() {
    let minor = |base: f32, max: f32, max_ticks| {
        let generator = LogTickGenerator::with_base(base).with_minor_ticks();
        let ticks = generator.generate_ticks(1.0, max, max_ticks);
        assert!(ticks.iter().all(|t| t.is_major == t.label.is_some()));
        let minor = ticks.iter().filter(|t| !t.is_major).count();
        (ticks.len(), minor)
    };
    assert_eq!(minor(10.0, 1000.0, 32), (28, 24));
    assert_eq!(minor(10.0, 1000.0, 6), (6, 2));
    assert_eq!(minor(10.0, 1e6, 100).0, 32);
    assert_eq!(minor(2.0, 16.0, 32), (5, 0));
    assert_eq!(minor(40.0, 1600.0, 32), (3, 0));
    assert_eq!(minor(10.0, 1e20, 5), (5, 0));
    let without = LogTickGenerator::new().generate_ticks(1.0, 1000.0, 32);
    assert_eq!(without.len(), 4);
}

fn scale_labels() {
    let label = |min, max, value| {
        let scale = LinearScale::new(ScaleConfig::new(min, max)).unwrap();
        scale.format_value(value).to_string()
    };
    assert_eq!(label(2.0, 3.0, 2.5), "2.5");
    assert_eq!(label(0.0, 5000.0, 1150.0), "1.2k");
    let scale = LogarithmicScale::base10(ScaleConfig::new(0.001, 1000.0)).unwrap();
    assert_eq!(scale.format_value(0.99).as_str(), "10^0");
}

fn include_zero() {
    let first = |include_zero| {
        let mut limits = ScaleConfig::new(2.0, 9.0);
        limits.include_zero = include_zero;
        LinearScale::new(limits).unwrap().get_ticks(5).unwrap()[0]
    };
    assert_eq!((first(true), first(false)), (0.0, 2.0));
}

/// A horizontal axis over 0..4 with 21 ticks.
fn dense_axis() -> LinearAxis<f32, Rgb565> {
    x_axis().with_tick_generator(LinearTickGenerator::new(5).with_minor_ticks(4))
}

fn grid_at_ticks() {
    let expected: Vec<i32> = (0..=20).map(|i| i * 10).collect();
    let columns = |screen: Screen| {
        let columns = screen.0.keys().filter(|p| p.1 == 25).map(|p| p.0);
        columns.collect::<Vec<_>>()
    };
    let (axis, plot) = (dense_axis(), area(201, 50));
    let mut screen = Screen::default();
    let no_axis = None::<&LinearAxis<f32, Rgb565>>;
    GridSystem::new()
        .draw_with_axes(plot, Some(&axis), no_axis, &mut screen)
        .unwrap();
    assert_eq!(columns(screen), expected);
    let mut screen = Screen::default();
    let grid = TickBasedGrid::<f32, Rgb565>::vertical().with_major_ticks_only(false);
    grid.draw_with_axis(plot, &axis, &mut screen).unwrap();
    assert_eq!(columns(screen), expected);
}

fn grid_settings() {
    let builder = || {
        let grid = GridBuilder::<Rgb565>::new().horizontal_linear(GridSpacing::Pixels(20));
        grid.vertical_linear(GridSpacing::Pixels(20))
    };
    let draw = |grid: GridBuilder<Rgb565>| {
        let mut screen = Screen::default();
        grid.build().draw(area(100, 100), &mut screen).unwrap();
        screen
    };
    let plain = draw(builder());
    let mut style = GridStyle::default();
    style.major.line.line_style.color = Rgb565::MAGENTA;
    for grid in [
        builder().style(style.clone()),
        builder().major_grid(style.major.clone()),
    ] {
        assert_eq!(draw(grid).of(Rgb565::MAGENTA).len(), plain.0.len());
    }
    assert_ne!(draw(builder().minimal()).0, plain.0);

    // Columns 10 and rows 10 lie between the lines.
    let lines = |screen: &Screen| {
        let keys = || screen.0.keys();
        let across = keys().filter(|p| p.0 == 10).count();
        (across, keys().filter(|p| p.1 == 10).count())
    };
    let visibility = |horizontal, vertical| {
        let mut visibility = GridVisibility::default();
        visibility.horizontal = horizontal;
        visibility.vertical = vertical;
        builder().visibility(visibility)
    };
    assert_eq!(lines(&plain), (4, 4));
    assert_eq!(lines(&draw(visibility(false, true))), (0, 4));
    assert_eq!(lines(&draw(visibility(true, false))), (4, 0));
    let with_axis = |vertical| {
        let mut screen = Screen::default();
        let no_axis = None::<&LinearAxis<f32, Rgb565>>;
        let grid = visibility(true, vertical).build();
        grid.draw_with_axes(area(100, 50), Some(&x_axis()), no_axis, &mut screen)
            .unwrap();
        !screen.0.is_empty()
    };
    assert!(with_axis(true) && !with_axis(false));

    let hidden = TickBasedGridBuilder::<f32, Rgb565>::horizontal().visible(false);
    assert!(!hidden.build().is_visible());
}

fn one_direction_presets() {
    let draw = |grid: GridSystem<Rgb565>| {
        let mut screen = Screen::default();
        let (x, y) = (x_axis(), y_axis(100.0));
        grid.draw_with_axes(area(100, 100), Some(&x), Some(&y), &mut screen)
            .unwrap();
        screen.ink()
    };
    let horizontal = draw(presets::horizontal_only_grid());
    let vertical = draw(presets::vertical_only_grid());
    // Every column of the first picture has the same rows, and every row of the
    // second one the same columns: they are lines of one direction.
    let lines = |ink: &[(i32, i32)], turn: bool| {
        let mut lines = BTreeMap::<i32, Vec<i32>>::new();
        for &(x, y) in ink {
            let (along, across) = if turn { (y, x) } else { (x, y) };
            lines.entry(along).or_default().push(across);
        }
        let first = lines.values().next().unwrap().clone();
        assert!(lines.len() >= 100 && first.len() >= 2);
        assert!(lines.values().all(|line| *line == first));
    };
    lines(&horizontal, false);
    lines(&vertical, true);
    let mut both = [horizontal, vertical].concat();
    both.sort_unstable();
    both.dedup();
    assert_eq!(both, draw(presets::professional_grid()));
}

fn bar_entry() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

fn legend_spacing() {
    for (style, start, size) in [
        (LegendStyle::default(), 25, (114, 16)),
        (LegendStyle::professional(), 36, (143, 18)),
        (LegendStyle::compact(), 22, (101, 12)),
        (LegendStyle::minimal(), 16, (88, 10)),
    ] {
        let size = Size::new(size.0, size.1);
        let mut style: LegendStyle<Rgb565> = style;
        style.text.color = Rgb565::MAGENTA;
        let standard = StandardLegendBuilder::new().orientation(LegendOrientation::Horizontal);
        let standard = standard.style(style.clone());
        let standard = standard.add_entry("Alpha", bar_entry()).unwrap();
        let standard = standard.add_entry("Beta", bar_entry()).unwrap();
        let standard = standard.build().unwrap();
        let mut default = DefaultLegend::new(LegendPlace::Right);
        default.set_orientation(LegendOrientation::Horizontal);
        default.set_style(style);
        default.add_entry("Alpha", bar_entry()).unwrap();
        default.add_entry("Beta", bar_entry()).unwrap();
        assert_eq!(standard.calculate_size(), size);
        assert_eq!(default.calculate_size(), size);
        let mut screens = [Screen::default(), Screen::default()];
        StandardLegendRenderer::new()
            .render(&standard, area(200, 40), &mut screens[0])
            .unwrap();
        DefaultLegendRenderer::new()
            .render(&default, area(200, 40), &mut screens[1])
            .unwrap();
        for screen in screens {
            assert_eq!(screen.of(Rgb565::MAGENTA)[0].0, start);
        }
    }
}

fn legend_overflow() {
    let mut legend = DefaultLegend::new(LegendPlace::Right);
    for label in ["A", "B", "C", "D"] {
        legend.add_entry(label, bar_entry()).unwrap();
    }
    let size = legend.calculate_size();
    let last_row = |height| {
        let mut screen = Screen::default();
        DefaultLegendRenderer::new()
            .render(&legend, area(size.width, height), &mut screen)
            .unwrap();
        screen.rows_of(Rgb565::RED).unwrap().1
    };
    assert!(last_row(40) < 40);
    assert!(last_row(size.height) > 60);
}

fn compact_legend_size() {
    fn check<L: Legend<Rgb565>>(mut legend: L, size: Size, entry: impl Fn(&str) -> L::Entry) {
        assert_eq!(legend.calculate_size(), Size::zero());
        legend.add_entry(entry("Alpha")).unwrap();
        assert_eq!(legend.calculate_size(), size);
        legend.entries_mut()[0].set_visible(false);
        assert_eq!(legend.calculate_size(), Size::zero());
    }
    let place = LegendPlace::Right;
    // The symbol with its gap, and five characters. The styles differ.
    check(
        CompactLegend::new(place),
        Size::new(22 + 5 * 6, 12),
        |label| CompactLegendEntry::new(label, bar_entry()).unwrap(),
    );
    check(
        CustomLegend::new(place),
        Size::new(28 + 5 * 6, 16),
        |label| CustomLegendEntry::new(label, bar_entry()).unwrap(),
    );
}

fn frame_rate() {
    for (rate, expected) in [(30, 300), (60, 600)] {
        let mut renderer = AnimationFrameRenderer::new(rate);
        renderer.update(0);
        let frames = (1..=10_000).filter(|ms| renderer.update(*ms)).count();
        assert_eq!(frames, expected);
        let after_stall = [(); 4].map(|()| renderer.update(20_000));
        assert_eq!(after_stall, [true, true, false, false]);
    }
    // 100 ms per frame: 50 ms before the clock wraps and 50 ms after it.
    let mut renderer = AnimationFrameRenderer::new(10);
    renderer.update(u32::MAX - 49);
    assert!(!renderer.update(0));
    assert!(renderer.update(50));
}

fn time_progress() {
    let progress = TimeBasedProgress::new(100);
    assert_eq!(progress.progress_from_elapsed(53), 53);
    assert_eq!(progress.progress_from_elapsed(100), 100);
}

fn latency() {
    let mut buffer = UnifiedStreamingBuffer::<16>::new();
    let mut manager = StreamingChartManager::<4>::new();
    for i in 0..10 {
        buffer.push(Point2D::new(i as f32, 0.0)).unwrap();
        manager.update(16).unwrap();
    }
    assert_eq!(buffer.metrics().avg_latency_us, 0);
    assert_eq!(manager.metrics().avg_update_latency_us, 0);
}

fn total_processed() {
    let mut pipeline = StreamingDataPipeline::<Point2D, 16>::new(30);
    let mut source = StreamingDataSource::new(1);
    for i in 0..3 {
        source.update(Point2D::new(i as f32, 0.0)).unwrap();
    }
    pipeline.add_source(source).unwrap();
    assert_eq!(pipeline.metrics().total_processed, 0);
    pipeline.update(16).unwrap();
    assert_eq!(pipeline.metrics().total_processed, 3);
}

fn themes() {
    type Colors = (u8, u8, u8);
    let rgb = |c: Rgb565| (c.r(), c.g(), c.b());
    // One changed colour of each theme: the old value and the new one.
    let changed: [(Rgb565, Colors, Colors); 7] = [
        (Theme::light().success, (4, 49, 11), (0, 42, 8)),
        (Theme::vibrant().primary, (29, 18, 19), (28, 16, 18)),
        (Theme::nature().warning, (27, 41, 4), (23, 34, 0)),
        (Theme::ocean().secondary, (0, 47, 31), (0, 38, 25)),
        (Theme::sunset().primary, (31, 24, 8), (29, 21, 6)),
        (Theme::minimal().secondary, (13, 28, 16), (17, 29, 18)),
        (Theme::retro().secondary, (27, 41, 4), (21, 31, 0)),
    ];
    for (color, old, new) in changed {
        assert_eq!(rgb(color), new, "was {old:?}");
    }
    let pastel = Theme::<Rgb565>::pastel();
    assert_eq!(rgb(pastel.background), (6, 11, 8));
    assert_eq!(rgb(pastel.text), (30, 61, 30));
    assert_eq!(rgb(pastel.primary), (18, 49, 31), "as before");
    // As in 0.4.0.
    assert_eq!(rgb(Theme::dark().primary), (12, 41, 31));
    assert_eq!(rgb(Theme::cyberpunk().primary), (0, 63, 15));
}

fn grid_inside_area() {
    let grid = |length, spacing| {
        let mut screen = Screen::default();
        let line = LineStyle::solid(Rgb565::RED);
        ChartRenderer::draw_grid(area(length, length), spacing, &line, &mut screen).unwrap();
        screen
    };
    assert_eq!(grid(40, Size::new(10, 10)).columns(), Some((0, 39)));
    let closed = grid(41, Size::new(10, 10));
    assert!(closed.0.contains_key(&(40, 5)), "the closing line");
    let rows_only = grid(40, Size::new(0, 10));
    assert_eq!(rows_only.0.len(), 4 * 40);
}

fn dashed_lines() {
    let pixels = |pattern| {
        let mut style = LineStyle::solid(Rgb565::RED);
        style.pattern = pattern;
        let mut screen = Screen::default();
        ChartRenderer::draw_line(Point::new(0, 5), Point::new(59, 5), &style, &mut screen).unwrap();
        screen.ink().len()
    };
    assert_eq!(pixels(LinePattern::Solid), 60);
    for pattern in [
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::DashDot,
    ] {
        assert!((1..60).contains(&pixels(pattern)));
    }
}

fn shape_fills() {
    let gradient =
        LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, GradientDirection::Horizontal).unwrap();
    let pattern = PatternFill::new(
        Rgb565::RED,
        Rgb565::BLUE,
        PatternType::Checkerboard { size: 4 },
    );
    let gradient = FillStyle::linear_gradient(gradient);
    for fill in [Some(&gradient), Some(&FillStyle::pattern(pattern))] {
        let (a, b, c) = (Point::new(5, 5), Point::new(35, 5), Point::new(20, 35));
        let mut screens = [(); 4].map(|()| Screen::default());
        let [rectangle, circle, triangle, diamond] = &mut screens;
        ChartRenderer::draw_rectangle(area(20, 20), None, fill, rectangle).unwrap();
        ChartRenderer::draw_circle(c, 10, None, fill, circle).unwrap();
        PrimitiveRenderer::draw_triangle(a, b, c, None, fill, triangle).unwrap();
        PrimitiveRenderer::draw_diamond(c, 20, None, fill, diamond).unwrap();
        for screen in screens {
            assert!(!screen.of(Rgb565::RED).is_empty());
            assert!(screen.ink().len() > 100);
        }
    }
}

fn huge_fills() {
    let gradient =
        LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, GradientDirection::Horizontal).unwrap();
    let pattern = PatternFill::new(
        Rgb565::RED,
        Rgb565::BLUE,
        PatternType::Checkerboard { size: 4 },
    );
    let draw = |size: u32, fill: &FillStyle<Rgb565>| {
        let center = Point::new(50, 50);
        let half = (size / 2) as i32;
        let (a, b) = (Point::new(50 - half, 0), Point::new(50 + half, 0));
        let c = Point::new(50, 99);
        let mut screens = [(); 3].map(|()| Screen::default());
        let [circle, triangle, diamond] = &mut screens;
        let results = [
            ChartRenderer::draw_circle(center, size / 2, None, Some(fill), circle),
            PrimitiveRenderer::draw_triangle(a, b, c, None, Some(fill), triangle),
            PrimitiveRenderer::draw_diamond(center, size, None, Some(fill), diamond),
        ];
        (results, screens.map(|screen| screen.0.len()))
    };
    let solid = FillStyle::solid(Rgb565::RED);
    for fill in [
        FillStyle::linear_gradient(gradient),
        FillStyle::pattern(pattern),
    ] {
        let (results, pixels) = draw(1 << 19, &fill);
        assert_eq!(results, [Ok(()), Ok(()), Ok(())]);
        assert!(pixels.iter().all(|&n| n > 0));
        let (results, pixels) = draw((1 << 20) + 2, &fill);
        assert_eq!(results, [(); 3].map(|()| Err(RenderError::DrawingFailed)));
        assert_eq!(pixels, [0; 3]);
    }
    let (results, pixels) = draw((1 << 20) + 2, &solid);
    assert_eq!(results, [Ok(()), Ok(()), Ok(())]);
    assert!(pixels.iter().all(|&n| n > 0));
}

fn gradient_edges() {
    let rectangle = Rectangle::new(Point::new(5, 5), Size::new(40, 40));
    let check = |screen: Screen| {
        let ink = screen.ink();
        assert_eq!(ink.len(), 40 * 40);
        assert!(ink.iter().all(|p| rectangle.contains(Point::new(p.0, p.1))));
    };
    for direction in [
        GradientDirection::Diagonal,
        GradientDirection::ReverseDiagonal,
    ] {
        let gradient: LinearGradient<Rgb565, 8> =
            LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, direction).unwrap();
        let mut screen = Screen::default();
        ChartRenderer::draw_linear_gradient_rect_rgb565(rectangle, &gradient, &mut screen).unwrap();
        check(screen);
    }
    let gradient: RadialGradient<Rgb565, 8> =
        RadialGradient::simple(Rgb565::RED, Rgb565::BLUE, Point::new(50, 50)).unwrap();
    let mut screen = Screen::default();
    ChartRenderer::draw_radial_gradient_rect_rgb565(rectangle, &gradient, &mut screen).unwrap();
    check(screen);
}

fn shape_outlines() {
    let stroke = StrokeStyle::new(Rgb565::BLUE, 1);
    let fill = FillStyle::solid(Rgb565::RED);
    let center = Point::new(50, 50);
    let (a, b, c) = (Point::new(10, 10), Point::new(60, 10), Point::new(35, 60));
    let outlines = |fill| {
        let mut screens = [Screen::default(), Screen::default()];
        let [diamond, triangle] = &mut screens;
        PrimitiveRenderer::draw_diamond(center, 40, Some(&stroke), fill, diamond).unwrap();
        PrimitiveRenderer::draw_triangle(a, b, c, Some(&stroke), fill, triangle).unwrap();
        screens.map(|screen| screen.of(Rgb565::BLUE))
    };
    let [diamond, triangle] = outlines(None);
    // Each row between the two tips has one pixel on the left and one on the right.
    assert_eq!(diamond.iter().filter(|p| p.1 == 40).count(), 2);
    // A fill hides no part of the outline.
    assert_eq!(outlines(Some(&fill)), [diamond, triangle]);
}

fn clipped_line() {
    let bounds = Rectangle::new(Point::new(10, 10), Size::new(80, 60));
    let (start, end) = (Point::new(50, 40), Point::new(100, 40));
    let clipped = ClippingRenderer::clip_line(start, end, bounds);
    assert_eq!(clipped, Some((start, Point::new(89, 40))));
    let empty = Rectangle::new(Point::new(50, 40), Size::zero());
    assert_eq!(ClippingRenderer::clip_line(start, end, empty), None);
}

fn text_size() {
    let size = |text| TextRenderer::text_size::<Rgb565>(text, &FONT_6X10);
    assert_eq!(size("°C"), Size::new(12, 10));
    assert_eq!(size("ab\nc"), Size::new(12, 20));
}

/// The first cell of each row, in the order of the guide, and its check.
#[rustfmt::skip]
const ROWS: [(&str, fn()); 104] = [
    ("Ask `SimpleDashboard::get_all_viewports` or `DashboardLayout::calculate_viewports` for more panels than the grid has cells", too_many_panels),
    ("Call `calculate_bounds`, or `bounds()` on a series, when every point has a NaN coordinate", nan_bounds),
    ("Draw a `LineChart` or `CurveChart` with data in which no point is finite", no_finite_point),
    ("Draw a `ScatterChart` with data in which every point has a NaN coordinate", scatter_nan),
    ("Draw a `LineChart`, `CurveChart` or `ScatterChart` with a NaN or infinite value among finite ones", line_gap),
    ("Call `validate_point` with a NaN coordinate", nan_points),
    ("Call `DataBounds::new` with a NaN limit", nan_limits),
    ("Call `LinearAxisBuilder::build` or `CustomAxisBuilder::build` with a NaN or infinite limit", axis_limits),
    ("Build a gauge with `value_range` where both ends are equal, one is NaN or infinite, or `max - min` overflows `f32`", gauge_ranges),
    ("Call `LinearScale::new`, `LogarithmicScale::new` or `AxisScale::new` with a limit or a logarithm base that is NaN or infinite", scale_limits),
    ("Call `StackedData::calculate_cumulative` with a NaN or infinite value, or with values whose sum overflows", cumulative_values),
    ("Draw a `PieChart` with an `f32::INFINITY` value and no finite value above zero", infinite_pie),
    ("Draw a `BarChart` or `AnimatedBarChart`", bars_from_zero),
    ("Use `BarWidth::Percentage`", percentage_width),
    ("Use `StackedBarWidth::Auto` with two or more bars and a spacing above 0 (the default is 5)", stacked_auto_width),
    ("Call `donut_percentage` (or `balanced_donut`, `thin_donut`, `thick_donut`) before `radius`", donut_order),
    ("Read a ring buffer that has wrapped with `pop`, `peek`, `peek_newest`, `recent`, `moving_average` or `rate_of_change`", ring_order),
    ("Read `bounds()` of a ring buffer filled with `push_point` after points were overwritten or popped", ring_bounds),
    ("Count ring-buffer events or `stats`", ring_events),
    ("Handle the ring-buffer event `BufferFull`, or read `overflow_count` in `OverflowMode::Callback`", buffer_full),
    ("Call `rate_of_change`", rate_of_change),
    ("Call `moving_average` on a ring buffer", average_in_window),
    ("Push into a `UnifiedStreamingBuffer` or `StreamingDataSource` that is more than 80 % full, with the default `StreamingConfig` (`animations`)", full_streaming_buffer),
    ("Read `StreamingMetrics::dropped_points` (`animations`)", dropped_points),
    ("Read `avg_latency_us` or `avg_update_latency_us` of the streaming metrics (`animations`)", latency),
    ("Read `PipelineMetrics::total_processed` (`animations`)", total_processed),
    ("Call `downsample_uniform` with `preserve_endpoints` (the default)", uniform_endpoints),
    ("Call `downsample_lttb`", lttb_points),
    ("Call `aggregate` with `Median` on groups of more than 32 points, or with `Median`, `Max`, `Min` or `MinMax` on data with NaN values", aggregate_groups),
    ("Call `FloatBounds::nice_bounds`", nice_bounds),
    ("Call `Point2D::distance_to` with the default features or the `libm-math` backend", distance),
    ("Call `i32::from_number` with a negative fraction and the `fixed-point` backend", from_number),
    ("Call `ChartAnimator::value_at` with a progress above 100", animator_overshoot),
    ("Read `TimeBasedProgress` percentages (`animations`)", time_progress),
    ("Call `AnimationFrameRenderer::update` (`animations`)", frame_rate),
    ("Set a series label over 32 bytes with `set_label` or `with_label`", long_series_label),
    ("Call `StackedData::add_layer` with a label over 32 bytes", long_layer_label),
    ("Set a chart title over 64 bytes with `with_title`", long_title),
    ("Call `Viewport::visible_data_bounds` with a zoom, an offset or a zero-size area", visible_bounds),
    ("Call `Viewport::transform_point` with a point left of or above the data bounds", transform_outside),
    ("Ask `SimpleDashboard::get_viewport` or `GridLayout::calculate_cell_viewport` for a position outside the grid, or a span past its edge", dashboard_position),
    ("Pass such a position or span to `GridLayout::calculate_viewports`", grid_position),
    ("Call `ChartLayout::with_legend` with a `Top` or `Bottom` legend wider than the chart area, or a `Left` or `Right` one taller than it", legend_across),
    ("Call `ComponentPositioning::distribute_horizontal` or `distribute_vertical` with a component larger than the container across the direction of distribution", distribute_across),
    ("Call `ChartLayout::with_margins` after `with_title`, `with_legend`, `with_x_axis`, `with_y_axis` or another `with_margins`", margins_after_reservation),
    ("Pass `draw` of a line, bar, scatter or curve chart a config with other margins than those set in the chart", passed_margins),
    ("Draw a line, bar, scatter or curve chart whose margins leave no plot area", no_plot_area),
    ("Draw a `LineChart` or `CurveChart` with an axis and data outside the range of that axis", cut_at_plot_area),
    ("Draw a `LineChart` with axis labels, markers or a wide line that reach over the edge of its viewport", cut_at_viewport),
    ("Draw a `LineChart`, `CurveChart` or `AnimatedStackedLineChart` with a single point and no markers", single_point),
    ("Draw a `LineChart` with `anti_alias(..)` and also `smooth(true)` or `fill_area(..)`", anti_aliased_line),
    ("Draw a `LineChart` with the `fixed-point` or `integer-math` backend and values that the backend cannot hold", backend_values),
    ("Draw a `CurveChart` that has an axis or a grid, with two or more points", curve_with_axis),
    ("Draw a `CurveChart` with the default `CubicSpline`", spline_shape),
    ("Draw a `CurveChart` with `closed(true)`, with `CatmullRom` and a `tension` other than 0.5, or with markers other than circles", curve_settings),
    ("Draw a `ScatterChart` with `Dashed` or `Dotted` connections, or with `PointShape::Star`", scatter_settings),
    ("Draw a `ScatterChart` with values outside the range of its axes", scatter_outside),
    ("Draw a `ScatterChart` with an axis that runs from a higher value to a lower one, such as 10 to 0", reversed_axes),
    ("Draw a `ScatterChart` with `ColorMappingStrategy::DistanceBased`", distance_colors),
    ("Draw a `ScatterChart` with `CollisionStrategy::Offset`", offset_inside),
    ("Draw a `PieChart` without `anti_alias` in which only one value is above zero", single_value_pie),
    ("Draw a `PieChart` without `anti_alias` and with a radius that fits", full_pie_radius),
    ("Draw a `PieChart` with a radius that does not fit the viewport", pie_radius),
    ("Draw a `PieChart` with a title in a viewport of fewer than 18 rows", low_pie_title),
    ("Draw a `PieChart` with a title and a black background in the config passed to `draw`", title_on_black),
    ("Draw a donut with a background in the config passed to `draw`", donut_hole),
    ("Draw a stacked chart with a background in the config passed to `draw`", stacked_background),
    ("Draw a stacked chart with negative, NaN or infinite values", stacked_scale),
    ("Draw an `AnimatedStackedLineChart`", stacked_fill),
    ("Draw a `LinearAxis` with a range such as 0..1, -45..45 or 13..97, or with values above 2^31", axis_ticks),
    ("Draw a `LinearAxis` with minor ticks on `i32` values, or with values above about 16 million", exact_ticks),
    ("Call `AxisValue::format` on an `f32`", format_value),
    ("Call `f32::nice_step` of `AxisValue` with a value below 1 or above 1e10", nice_step),
    ("Set a label colour in `AxisStyle`", label_color),
    ("Set the label `alignment` of an axis style to `TextAlignment::Start` or `End`", label_alignment),
    ("Call `LinearAxis::inverse_transform` on a plot one pixel wide or high, or on an `i32` axis with values above 2^24", inverse_transform),
    ("Call `get_ticks` of a logarithmic scale", log_ticks),
    ("Call `LogTickGenerator::generate_ticks` with more powers in the range than `max_ticks`", log_tick_generator),
    ("Call `LogTickGenerator::generate_ticks` after `with_minor_ticks`", log_minor_ticks),
    ("Call `format_value` of a `LinearScale`, or of a base-10 `LogarithmicScale` just below 1", scale_labels),
    ("Set `ScaleConfig::include_zero` for a `LinearScale`", include_zero),
    ("Draw a grid along the ticks of an axis, with `GridSystem::draw_with_axes` or a `TickBasedGrid`", grid_at_ticks),
    ("Set a style or the visibility of a grid with `GridBuilder::style`, `minimal`, `major_grid` or `visibility`, or with `TickBasedGridBuilder::visible(false)`", grid_settings),
    ("Draw a grid made with `GridBuilder::dashed()`", dashed_grid),
    ("Draw `grid::builder::presets::horizontal_only_grid()` or `vertical_only_grid()` with `GridSystem::draw_with_axes` and both axes", one_direction_presets),
    ("Draw a legend with `professional_style()`, or with a text colour or background border of your own", legend_style),
    ("Draw a legend with `professional_style()`, `compact_style()`, `minimal_style()` or spacing of your own", legend_spacing),
    ("Draw a legend into a viewport smaller than `calculate_size`", legend_overflow),
    ("Draw a legend with line markers, line patterns, borders or a `SymbolShape` other than `Circle`", legend_symbols),
    ("Call `calculate_size` of a vertical `DefaultLegend`, or of a `DefaultLegend` or `StandardLegend` with non-ASCII labels", legend_size),
    ("Call `calculate_size` of a `CompactLegend` or `CustomLegend`", compact_legend_size),
    ("Call `remove_entry` on a `CompactLegend` or `CustomLegend`", legend_order),
    ("Call `ColorUtils::from_hex` with a sign in the digits, such as `\"#+1+2+3\"`", signed_hex),
    ("Call `ColorUtils::contrasting_color`", contrasting_color),
    ("Call `ColorInterpolation::gradient` with three or more colours, or with more than 256 steps", gradient_end),
    ("Use a built-in `Theme` other than `dark` and `cyberpunk`", themes),
    ("Call `ChartRenderer::draw_grid`", grid_inside_area),
    ("Draw with a `Dashed`, `Dotted` or `DashDot` line style through `ChartRenderer`", dashed_lines),
    ("Fill a rectangle, circle, triangle or diamond with a gradient or pattern through `ChartRenderer` or `PrimitiveRenderer`", shape_fills),
    ("Fill a circle, triangle or diamond that is wider or higher than about 2^20 pixels with a gradient or a pattern", huge_fills),
    ("Draw a diagonal or radial gradient with `draw_linear_gradient_rect_rgb565` or `draw_radial_gradient_rect_rgb565`", gradient_edges),
    ("Draw a diamond or triangle with a stroke through `PrimitiveRenderer`", shape_outlines),
    ("Call `ClippingRenderer::clip_line`", clipped_line),
    ("Call `TextRenderer::text_size` or `draw_centered_text` with non-ASCII text or line breaks", text_size),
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
