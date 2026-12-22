//! Drawing a chart again gives the same picture.
//!
//! A device draws the same chart object over and over, often on top of the
//! previous frame. Every chart type is checked for:
//!
//! 1. `two_fresh_buffers`: the same chart and data give the same picture in two
//!    fresh buffers, also after it has drawn other data in between;
//! 2. `twice_into_one_buffer`: a second draw over the first changes nothing.
//!    The anti-aliased charts blend with a configured background, not with the
//!    buffer, so they are included;
//! 3. `over_an_old_frame`: with a background colour set, new data drawn over a
//!    frame of old data gives, inside the viewport, the picture of the new data
//!    in a fresh buffer. `ErrorBarRenderer` has no background colour (it is an
//!    overlay), so it has no such case;
//! 4. `either_drawing_order`: two charts in viewports that do not touch give
//!    the same picture in either order, and each stays inside its viewport;
//! 5. `clone_draws_the_same`: for the chart types that implement `Clone`
//!    (bar, pie, donut, gauge, heatmap, box plot, error bars).

// Which helpers are used depends on the chart features.
#![allow(dead_code, unused_imports, unused_macros)]

use core::convert::Infallible;
use embedded_charts::chart::traits::{ChartConfig, Margins};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    Pixel,
};

const WIDTH: usize = 328;
const HEIGHT: usize = 140;

/// The two viewports: away from each other and from the buffer edges.
const LEFT: Rectangle = Rectangle::new(Point::new(4, 6), Size::new(156, 128));
const RIGHT: Rectangle = Rectangle::new(Point::new(168, 6), Size::new(156, 128));

/// Colour of a pixel nothing has drawn; no chart here uses it.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
/// The configured background colour.
const BACKGROUND: Rgb565 = Rgb565::new(2, 4, 6);

#[derive(Clone, PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Self(vec![UNTOUCHED; WIDTH * HEIGHT])
    }

    fn at(&self, p: Point) -> Rgb565 {
        self.0[p.y as usize * WIDTH + p.x as usize]
    }

    fn points() -> impl Iterator<Item = Point> {
        Rectangle::new(Point::zero(), Size::new(WIDTH as u32, HEIGHT as u32)).points()
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            // No chart here may leave the buffer: the viewports are inside it.
            assert!(
                p.x >= 0 && p.y >= 0 && (p.x as usize) < WIDTH && (p.y as usize) < HEIGHT,
                "pixel {p:?} outside the buffer"
            );
            self.0[p.y as usize * WIDTH + p.x as usize] = c;
        }
        Ok(())
    }
}

/// Which of the two data sets to draw.
#[derive(Clone, Copy)]
enum Data {
    Old,
    New,
}

type Draw<T> = fn(&T, Data, Rectangle, &mut Fb);

/// Assert that `a` and `b` agree on every pixel of `area`.
fn assert_same(a: &Fb, b: &Fb, area: impl Iterator<Item = Point>, what: &str) {
    let differing: Vec<Point> = area.filter(|&p| a.at(p) != b.at(p)).collect();
    assert!(
        differing.is_empty(),
        "{what}: {} pixels differ, first at {:?}",
        differing.len(),
        differing[0]
    );
}

fn frame<T>(chart: &T, draw: Draw<T>, data: Data, viewport: Rectangle) -> Fb {
    let mut fb = Fb::new();
    draw(chart, data, viewport, &mut fb);
    assert!(fb != Fb::new(), "the chart drew nothing");
    fb
}

fn two_fresh_buffers<T>(chart: &T, draw: Draw<T>) {
    let first = frame(chart, draw, Data::New, LEFT);
    let second = frame(chart, draw, Data::New, LEFT);
    assert_same(&first, &second, Fb::points(), "second fresh buffer");
    let other = frame(chart, draw, Data::Old, LEFT);
    assert!(first != other, "both data sets give the same picture");
    let third = frame(chart, draw, Data::New, LEFT);
    assert_same(&first, &third, Fb::points(), "after other data");
}

fn twice_into_one_buffer<T>(chart: &T, draw: Draw<T>) {
    for data in [Data::Old, Data::New] {
        let once = frame(chart, draw, data, LEFT);
        let mut twice = once.clone();
        draw(chart, data, LEFT, &mut twice);
        assert_same(&once, &twice, Fb::points(), "second draw");
    }
}

/// `old_shows_through`: the old picture has marks where the new one has only
/// background, so a missing clear is visible. Not possible for a pie, whose
/// disc every data set paints completely.
fn over_an_old_frame<T>(chart: &T, draw: Draw<T>, old_shows_through: bool) {
    let fresh = frame(chart, draw, Data::New, LEFT);
    let old = frame(chart, draw, Data::Old, LEFT);
    if old_shows_through {
        // A chart that never fills the background leaves `UNTOUCHED`.
        let blank = |c| c == BACKGROUND || c == UNTOUCHED;
        assert!(
            LEFT.points()
                .any(|p| blank(fresh.at(p)) && !blank(old.at(p))),
            "the old frame has nothing that could be left over"
        );
    }
    let mut reused = old;
    draw(chart, Data::New, LEFT, &mut reused);
    assert_same(&fresh, &reused, LEFT.points(), "over the old frame");
}

fn either_drawing_order<T>(a: &T, b: &T, draw: Draw<T>) {
    for (chart, data, viewport) in [(a, Data::New, LEFT), (b, Data::Old, RIGHT)] {
        let alone = frame(chart, draw, data, viewport);
        let escaped = Fb::points()
            .filter(|&p| !viewport.contains(p) && alone.at(p) != UNTOUCHED)
            .count();
        assert_eq!(escaped, 0, "pixels drawn outside {viewport:?}");
    }
    let mut left_first = Fb::new();
    draw(a, Data::New, LEFT, &mut left_first);
    draw(b, Data::Old, RIGHT, &mut left_first);
    let mut right_first = Fb::new();
    draw(b, Data::Old, RIGHT, &mut right_first);
    draw(a, Data::New, LEFT, &mut right_first);
    assert_same(&left_first, &right_first, Fb::points(), "drawing order");
}

fn clone_draws_the_same<T: Clone>(chart: &T, draw: Draw<T>) {
    let early = chart.clone();
    for data in [Data::Old, Data::New] {
        let original = frame(chart, draw, data, LEFT);
        for clone in [&early, &chart.clone()] {
            let copy = frame(clone, draw, data, LEFT);
            assert_same(&original, &copy, Fb::points(), "clone");
        }
    }
}

/// The tests (1), (2) and (4) of one chart, plus those named after it:
/// `over_old(old_shows_through)` for (3) and `; clone` for (5). (3) takes
/// attributes so that it can be ignored for a chart with a known defect.
macro_rules! redraw_tests {
    ($name:ident, $chart:expr, $draw:expr
     $(, $(#[$attr:meta])* over_old($shows:expr))? $(; $clone:ident)?) => {
        mod $name {
            use super::*;

            #[test]
            fn two_fresh_buffers() {
                super::two_fresh_buffers(&$chart, $draw);
            }

            #[test]
            fn twice_into_one_buffer() {
                super::twice_into_one_buffer(&$chart, $draw);
            }

            #[test]
            fn either_drawing_order() {
                super::either_drawing_order(&$chart, &$chart, $draw);
            }

            $(
                #[test]
                $(#[$attr])*
                fn over_an_old_frame() {
                    super::over_an_old_frame(&$chart, $draw, $shows);
                }
            )?

            $(redraw_tests!(@$clone $chart, $draw);)?
        }
    };
    (@clone $chart:expr, $draw:expr) => {
        #[test]
        fn clone_draws_the_same() {
            super::clone_draws_the_same(&$chart, $draw);
        }
    };
}

const MARGINS: Margins = Margins {
    top: 16,
    bottom: 24,
    left: 32,
    right: 16,
};

fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        title: None,
        background_color: Some(BACKGROUND),
        margins: MARGINS,
        show_grid: false,
        grid_color: None,
    }
}

fn values(data: Data) -> &'static [f32] {
    match data {
        Data::Old => &[95.0, 10.0, 80.0, 5.0, 75.0, 100.0, 30.0],
        Data::New => &[20.0, 70.0, 40.0, 90.0, 55.0],
    }
}

fn series<const N: usize>(values: &[f32]) -> StaticDataSeries<Point2D, N> {
    let mut series = StaticDataSeries::new();
    for (i, &v) in values.iter().enumerate() {
        series.push(Point2D::new(i as f32, v)).unwrap();
    }
    series
}

#[cfg(any(feature = "line", feature = "scatter"))]
mod decorations {
    use super::*;
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::grid::{GridSpacing, GridSystem};

    pub fn grid() -> GridSystem<Rgb565> {
        GridSystem::builder()
            .horizontal_linear(GridSpacing::Pixels(20))
            .vertical_linear(GridSpacing::Pixels(30))
            .build()
    }

    pub fn x_axis() -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(0.0, 6.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
    }

    pub fn y_axis() -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(0.0, 100.0, AxisOrientation::Vertical, AxisPosition::Left)
    }
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::{
        Chart, ChartBuilder, CurveChart, LineChart, LineChartBuilder, MarkerShape, MarkerStyle,
    };

    fn builder() -> LineChartBuilder<Rgb565> {
        LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(2)
            .fill_area(Rgb565::BLUE)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Circle,
                size: 6,
                color: Rgb565::YELLOW,
                visible: true,
            })
            .background_color(BACKGROUND)
            .margins(MARGINS)
    }

    fn line() -> LineChart<Rgb565> {
        builder()
            .with_grid(decorations::grid())
            .with_x_axis(decorations::x_axis())
            .with_y_axis(decorations::y_axis())
            .build()
            .unwrap()
    }

    fn smooth() -> LineChart<Rgb565> {
        builder().smooth(true).build().unwrap()
    }

    fn draw(chart: &LineChart<Rgb565>, data: Data, viewport: Rectangle, fb: &mut Fb) {
        chart
            .draw(&series(values(data)), &config(), viewport, fb)
            .unwrap();
    }

    fn curve() -> CurveChart<Rgb565> {
        CurveChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(2)
            .fill_area(Rgb565::BLUE)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Diamond,
                size: 6,
                color: Rgb565::YELLOW,
                visible: true,
            })
            .background_color(BACKGROUND)
            .build()
            .unwrap()
    }

    fn draw_curve(chart: &CurveChart<Rgb565>, data: Data, viewport: Rectangle, fb: &mut Fb) {
        chart
            .draw(&series(values(data)), &config(), viewport, fb)
            .unwrap();
    }

    redraw_tests!(with_axes_and_grid, line(), draw, over_old(true));
    redraw_tests!(smoothed, smooth(), draw, over_old(true));
    redraw_tests!(curve_chart, curve(), draw_curve, over_old(true));

    #[cfg(feature = "anti-aliasing")]
    mod anti_aliased {
        use super::*;

        fn aa_line() -> LineChart<Rgb565> {
            builder().anti_alias(BACKGROUND).build().unwrap()
        }

        fn aa_curve() -> CurveChart<Rgb565> {
            let mut chart = curve();
            let mut style = chart.style().clone();
            style.anti_alias = Some(embedded_charts::render::aa::AntiAlias::over(BACKGROUND));
            chart.set_style(style);
            chart
        }

        redraw_tests!(line_chart, aa_line(), draw, over_old(true));
        redraw_tests!(curve_chart, aa_curve(), draw_curve, over_old(true));
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{BarChart, BarOrientation, BarWidth, Chart, ChartBuilder};

    fn bar(orientation: BarOrientation) -> BarChart<Rgb565> {
        BarChart::builder()
            .orientation(orientation)
            .bar_width(BarWidth::Auto)
            .colors(&[Rgb565::GREEN, Rgb565::RED])
            .background_color(BACKGROUND)
            .build()
            .unwrap()
    }

    fn draw(chart: &BarChart<Rgb565>, data: Data, viewport: Rectangle, fb: &mut Fb) {
        chart
            .draw(&series(values(data)), &config(), viewport, fb)
            .unwrap();
    }

    redraw_tests!(
        vertical,
        bar(BarOrientation::Vertical),
        draw,
        over_old(true);
        clone
    );
    redraw_tests!(
        horizontal,
        bar(BarOrientation::Horizontal),
        draw,
        over_old(true);
        clone
    );
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{Chart, ChartBuilder, PieChart, PieChartBuilder};

    fn builder(donut: Option<u32>) -> PieChartBuilder<Rgb565> {
        let builder = PieChart::builder()
            .radius(48)
            .colors(&[Rgb565::GREEN, Rgb565::RED, Rgb565::BLUE, Rgb565::YELLOW])
            .background_color(BACKGROUND);
        match donut {
            Some(radius) => builder.donut(radius),
            None => builder,
        }
    }

    fn draw(chart: &PieChart<Rgb565>, data: Data, viewport: Rectangle, fb: &mut Fb) {
        chart
            .draw(&series(values(data)), &config(), viewport, fb)
            .unwrap();
    }

    redraw_tests!(
        solid,
        builder(None).build().unwrap(),
        draw,
        over_old(false);
        clone
    );
    redraw_tests!(
        donut,
        builder(Some(24)).build().unwrap(),
        draw,
        over_old(false);
        clone
    );

    #[cfg(feature = "anti-aliasing")]
    mod anti_aliased {
        use super::*;

        redraw_tests!(
            solid,
            builder(None).anti_alias(BACKGROUND).build().unwrap(),
            draw,
            over_old(false);
            clone
        );
        redraw_tests!(
            donut,
            builder(Some(24)).anti_alias(BACKGROUND).build().unwrap(),
            draw,
            over_old(false);
            clone
        );
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{
        Chart, ChartBuilder, LinePattern, PointShape, ScatterChart, ScatterChartBuilder,
    };

    fn builder(shape: PointShape) -> ScatterChartBuilder<Rgb565> {
        ScatterChart::builder()
            .point_shape(shape)
            .point_size(9)
            .point_color(Rgb565::GREEN)
            .background_color(BACKGROUND)
    }

    fn decorated() -> ScatterChart<Rgb565> {
        builder(PointShape::Star)
            .with_connections(embedded_charts::chart::ConnectionStyle {
                color: Rgb565::RED,
                width: 1,
                pattern: LinePattern::Solid,
            })
            .with_grid(decorations::grid())
            .with_x_axis(decorations::x_axis())
            .with_y_axis(decorations::y_axis())
            .build()
            .unwrap()
    }

    fn draw(chart: &ScatterChart<Rgb565>, data: Data, viewport: Rectangle, fb: &mut Fb) {
        chart
            .draw(&series(values(data)), &config(), viewport, fb)
            .unwrap();
    }

    redraw_tests!(
        circles,
        builder(PointShape::Circle).build().unwrap(),
        draw,
        over_old(true)
    );
    redraw_tests!(stars_with_axes_and_grid, decorated(), draw, over_old(true));

    #[cfg(feature = "anti-aliasing")]
    mod anti_aliased {
        use super::*;

        redraw_tests!(
            circles,
            builder(PointShape::Circle)
                .anti_alias(BACKGROUND)
                .build()
                .unwrap(),
            draw,
            over_old(true)
        );
    }
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{Chart, ChartBuilder, GaugeChart, NeedleShape};

    fn gauge() -> GaugeChart<Rgb565> {
        GaugeChart::builder()
            .value_range(0.0, 100.0)
            .radius(44)
            .add_threshold_zone(70.0, 100.0, Rgb565::RED)
            .needle_style(NeedleShape::Arrow, Rgb565::YELLOW, 0.8, 3)
            .build()
            .unwrap()
    }

    fn draw(chart: &GaugeChart<Rgb565>, data: Data, viewport: Rectangle, fb: &mut Fb) {
        let value = match data {
            Data::Old => 85.0,
            Data::New => 25.0,
        };
        chart
            .draw(&series(&[value]), &config(), viewport, fb)
            .unwrap();
    }

    redraw_tests!(chart, gauge(), draw, over_old(true); clone);
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked {
    use super::*;
    use embedded_charts::chart::{
        AnimatedStackedBarChart, AnimatedStackedLineChart, Chart, StackedData,
    };

    fn layers(data: Data) -> StackedData<Point2D, 256> {
        let mut stacked = StackedData::new();
        stacked
            .add_layer(series(values(data)), "a", Rgb565::GREEN)
            .unwrap();
        let second: &[f32] = match data {
            Data::Old => &[10.0, 90.0, 5.0, 60.0, 15.0, 20.0, 80.0],
            Data::New => &[30.0, 10.0, 50.0, 20.0, 40.0],
        };
        stacked.add_layer(series(second), "b", Rgb565::RED).unwrap();
        stacked
    }

    #[cfg(feature = "stacked-bars")]
    fn draw_bars(
        chart: &AnimatedStackedBarChart<Rgb565>,
        data: Data,
        viewport: Rectangle,
        fb: &mut Fb,
    ) {
        chart.draw(&layers(data), &config(), viewport, fb).unwrap();
    }

    #[cfg(feature = "stacked-lines")]
    fn draw_lines(
        chart: &AnimatedStackedLineChart<Rgb565>,
        data: Data,
        viewport: Rectangle,
        fb: &mut Fb,
    ) {
        chart.draw(&layers(data), &config(), viewport, fb).unwrap();
    }

    #[cfg(feature = "stacked-bars")]
    redraw_tests!(
        bars,
        AnimatedStackedBarChart::<Rgb565>::new(),
        draw_bars,
        #[ignore = "defect: AnimatedStackedBarChart::draw never fills ChartConfig::background_color, so the old frame stays"]
        over_old(true)
    );

    #[cfg(feature = "stacked-lines")]
    redraw_tests!(
        lines,
        AnimatedStackedLineChart::<Rgb565>::new(),
        draw_lines,
        #[ignore = "defect: AnimatedStackedLineChart::draw never fills ChartConfig::background_color, so the old frame stays"]
        over_old(true)
    );
}

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    fn heatmap() -> HeatmapChart<Rgb565> {
        let ramp = ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::RED]).unwrap();
        HeatmapChart::builder()
            .ramp(ramp)
            .cell_gap(3)
            .cell_border(Rgb565::WHITE, 1)
            .background(BACKGROUND)
            .margins(MARGINS)
            .build()
            .unwrap()
    }

    fn grid<const COLS: usize, const ROWS: usize>() -> HeatmapData<COLS, ROWS> {
        let mut data = HeatmapData::new();
        for row in 0..ROWS {
            for col in 0..COLS {
                data.set(col, row, (row * COLS + col) as f32).unwrap();
            }
        }
        data
    }

    fn draw(chart: &HeatmapChart<Rgb565>, data: Data, viewport: Rectangle, fb: &mut Fb) {
        // Different grid sizes, so old cells lie in the gaps of the new ones.
        match data {
            Data::Old => chart.draw(&grid::<7, 5>(), viewport, fb),
            Data::New => chart.draw(&grid::<3, 2>(), viewport, fb),
        }
        .unwrap();
    }

    redraw_tests!(chart, heatmap(), draw, over_old(true); clone);
}

#[cfg(feature = "box-plot")]
mod boxplot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    fn boxplot() -> BoxPlotChart<Rgb565> {
        BoxPlotChart::builder()
            .box_color(Rgb565::GREEN)
            .median_color(Rgb565::YELLOW)
            .whisker_color(Rgb565::WHITE)
            .background_color(BACKGROUND)
            .margins(MARGINS)
            .build()
            .unwrap()
    }

    fn draw(chart: &BoxPlotChart<Rgb565>, data: Data, viewport: Rectangle, fb: &mut Fb) {
        let mut boxes = BoxPlotData::<8>::new();
        for &v in values(data) {
            boxes
                .push(BoxPlotStats::new(v * 0.5, v * 0.7, v, v + 5.0, v + 15.0).unwrap())
                .unwrap();
        }
        chart.draw(&boxes, viewport, fb).unwrap();
    }

    redraw_tests!(chart, boxplot(), draw, over_old(true); clone);
}

#[cfg(feature = "error-bars")]
mod error_bar {
    use super::*;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};

    fn renderer() -> ErrorBarRenderer<Rgb565> {
        ErrorBarRenderer::builder()
            .color(Rgb565::WHITE)
            .cap_width(6)
            .margins(MARGINS)
            .build()
    }

    fn draw(chart: &ErrorBarRenderer<Rgb565>, data: Data, viewport: Rectangle, fb: &mut Fb) {
        let mut errors = ErrorBarData::<8>::new();
        for (i, &v) in values(data).iter().enumerate() {
            errors
                .push(ErrorPoint::new(
                    Point2D::new(i as f32, v),
                    ErrorValue::symmetric(8.0).with_x(0.2),
                ))
                .unwrap();
        }
        chart.draw(&errors, viewport, fb).unwrap();
    }

    redraw_tests!(renderer_overlay, renderer(), draw; clone);
}
