//! No chart may write a pixel outside the viewport passed to its `draw`: that
//! pixel belongs to the neighbouring panel of a dashboard.
//!
//! [`Recorder`] is a display larger than the viewport which keeps every pixel
//! written outside it. It implements `draw_iter`, `fill_solid` and
//! `fill_contiguous`, so no write path goes unseen. Axis ticks and labels may
//! use the chart's margins, but not the area outside the viewport.
//!
//! A test marked `#[ignore = "known: ..."]` asserts the desired behaviour of a
//! case that does not hold yet; run them with `-- --ignored`.

#![cfg(any(
    feature = "line",
    feature = "bar",
    feature = "pie",
    feature = "scatter",
    feature = "gauge",
    feature = "stacked-bars",
    feature = "stacked-lines",
    feature = "heatmap",
    feature = "box-plot",
    feature = "error-bars"
))]
#![allow(dead_code, unused_imports)]

use core::convert::Infallible;
use std::collections::BTreeSet;

use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig, Margins};
use embedded_charts::data::point::Point2D;
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::error::ChartResult;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

// ---- Harness ----

/// The viewport of the ordinary cases.
const VIEW: Rectangle = Rectangle::new(Point::new(60, 50), Size::new(120, 90));
/// A small viewport at an offset.
const SMALL: Rectangle = Rectangle::new(Point::new(67, 53), Size::new(40, 30));

/// A 240x190 display that keeps the pixels written outside `view`, including
/// those outside the display itself.
struct Recorder {
    view: Rectangle,
    inside: usize,
    outside: BTreeSet<(i32, i32)>,
}

impl Recorder {
    fn record(&mut self, p: Point) {
        if self.view.contains(p) {
            self.inside += 1;
        } else {
            self.outside.insert((p.x, p.y));
        }
    }
}

impl OriginDimensions for Recorder {
    fn size(&self) -> Size {
        Size::new(240, 190)
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            self.record(p);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        for p in area.points() {
            self.record(p);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        for (p, _) in area.points().zip(colors) {
            self.record(p);
        }
        Ok(())
    }
}

/// Draw with `f` and require that something was drawn and nothing outside `view`.
#[track_caller]
fn assert_contained(view: Rectangle, f: impl FnOnce(&mut Recorder) -> ChartResult<()>) {
    let mut target = Recorder {
        view,
        inside: 0,
        outside: BTreeSet::new(),
    };
    f(&mut target).expect("draw failed");
    let out = &target.outside;
    if !out.is_empty() {
        let xs = out.iter().map(|p| p.0);
        let ys = out.iter().map(|p| p.1);
        panic!(
            "{} pixels outside viewport {:?} {:?}: they span x {}..={}, y {}..={}",
            out.len(),
            view.top_left,
            view.size,
            xs.clone().min().unwrap(),
            xs.max().unwrap(),
            ys.clone().min().unwrap(),
            ys.max().unwrap(),
        );
    }
    assert!(target.inside > 0, "nothing was drawn");
}

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

/// Ordinary data: the extremes of both axes lie on the edges of the plot.
const POINTS: [(f32, f32); 8] = [
    (0.0, 10.0),
    (1.0, 40.0),
    (2.0, 25.0),
    (3.0, 90.0),
    (4.0, 55.0),
    (5.0, 70.0),
    (6.0, 15.0),
    (7.0, 60.0),
];

fn config(margin: u32) -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: Margins::all(margin),
        background_color: Some(Rgb565::CSS_DIM_GRAY),
        ..ChartConfig::default()
    }
}

/// X and Y axes of the given ranges. With `decorated` they draw their line,
/// ticks, labels and grid lines; without it they only set the range.
#[cfg(any(feature = "line", feature = "scatter"))]
fn axes(
    x: (f32, f32),
    y: (f32, f32),
    decorated: bool,
) -> (
    embedded_charts::axes::LinearAxis<f32, Rgb565>,
    embedded_charts::axes::LinearAxis<f32, Rgb565>,
) {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    let axis = |range: (f32, f32), orientation, position| {
        LinearAxis::new(range.0, range.1, orientation, position)
            .show_line(decorated)
            .show_ticks(decorated)
            .show_labels(decorated)
            .show_grid(decorated)
    };
    (
        axis(x, AxisOrientation::Horizontal, AxisPosition::Bottom),
        axis(y, AxisOrientation::Vertical, AxisPosition::Left),
    )
}

/// The full range of [`POINTS`], and one narrower than it.
const FULL: ((f32, f32), (f32, f32)) = ((0.0, 7.0), (10.0, 90.0));
const NARROW: ((f32, f32), (f32, f32)) = ((2.0, 5.0), (40.0, 60.0));

// ---- Line ----

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::{LineChart, LineChartBuilder, MarkerShape, MarkerStyle};
    use embedded_charts::grid::{GridSystem, LinearGrid};

    fn base() -> LineChartBuilder<Rgb565> {
        LineChart::builder().line_color(Rgb565::BLUE)
    }

    fn marker(shape: MarkerShape, size: u32) -> MarkerStyle<Rgb565> {
        MarkerStyle {
            shape,
            size,
            color: Rgb565::RED,
            visible: true,
        }
    }

    #[track_caller]
    fn check(view: Rectangle, margin: u32, builder: LineChartBuilder<Rgb565>) {
        let mut chart = builder.build().unwrap();
        chart.set_config(config(margin));
        assert_contained(view, |t| {
            chart.draw(&series(&POINTS), chart.config(), view, t)
        });
    }

    fn with_axes(range: ((f32, f32), (f32, f32)), decorated: bool) -> LineChartBuilder<Rgb565> {
        let (x, y) = axes(range.0, range.1, decorated);
        base().with_x_axis(x).with_y_axis(y)
    }

    #[test]
    fn ordinary() {
        check(VIEW, 10, base());
    }

    #[test]
    fn filled_area_and_grid() {
        let mut grid = GridSystem::new();
        grid.set_horizontal_grid(embedded_charts::grid::GridContainer::Linear(
            LinearGrid::horizontal(embedded_charts::grid::GridSpacing::Pixels(15)),
        ));
        grid.set_vertical_grid(embedded_charts::grid::GridContainer::Linear(
            LinearGrid::vertical(embedded_charts::grid::GridSpacing::Pixels(15)),
        ));
        check(VIEW, 10, base().fill_area(Rgb565::GREEN).with_grid(grid));
    }

    #[test]
    fn markers_of_every_shape() {
        for shape in [
            MarkerShape::Circle,
            MarkerShape::Square,
            MarkerShape::Diamond,
            MarkerShape::Triangle,
        ] {
            check(VIEW, 10, base().with_markers(marker(shape, 8)));
        }
    }

    /// The widest line the builder accepts: it clamps the width to 1..=10.
    #[test]
    fn thick_line_within_the_margin() {
        check(VIEW, 10, base().line_width(10));
    }

    /// `set_style` does not clamp the width.
    #[test]
    #[ignore = "known: a wide stroke is not clipped to the viewport (line.rs draw_polyline)"]
    fn thick_line_wider_than_the_margin() {
        let mut chart = base().build().unwrap();
        chart.set_config(config(10));
        let mut style = chart.style().clone();
        style.line_width = 31;
        chart.set_style(style);
        assert_contained(VIEW, |t| {
            chart.draw(&series(&POINTS), chart.config(), VIEW, t)
        });
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (line.rs draw_marker)"]
    fn large_circle_markers() {
        check(
            VIEW,
            10,
            base().with_markers(marker(MarkerShape::Circle, 30)),
        );
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (line.rs draw_marker)"]
    fn large_square_markers() {
        check(
            VIEW,
            10,
            base().with_markers(marker(MarkerShape::Square, 30)),
        );
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (line.rs draw_marker)"]
    fn large_diamond_markers() {
        check(
            VIEW,
            10,
            base().with_markers(marker(MarkerShape::Diamond, 30)),
        );
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (line.rs draw_marker)"]
    fn large_triangle_markers() {
        check(
            VIEW,
            10,
            base().with_markers(marker(MarkerShape::Triangle, 30)),
        );
    }

    #[test]
    fn zero_margins_thin_line() {
        check(VIEW, 0, base().line_width(1).fill_area(Rgb565::GREEN));
    }

    #[test]
    fn zero_margins_default_line() {
        check(VIEW, 0, base());
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (line.rs draw_marker)"]
    fn zero_margins_markers() {
        check(VIEW, 0, base().with_markers(marker(MarkerShape::Circle, 8)));
    }

    #[test]
    fn small_viewport() {
        check(
            SMALL,
            5,
            base().with_markers(marker(MarkerShape::Circle, 6)),
        );
    }

    #[test]
    fn small_viewport_default_margins() {
        check(SMALL, 10, base().fill_area(Rgb565::GREEN));
    }

    #[test]
    fn smoothed() {
        check(VIEW, 10, base().smooth(true).fill_area(Rgb565::GREEN));
    }

    #[test]
    fn smoothed_zero_margins() {
        check(VIEW, 0, base().smooth(true).line_width(1));
    }

    #[test]
    #[ignore = "known: points outside the axis range are drawn outside the plot (line.rs transform_point, draw_polyline)"]
    fn narrow_range_without_axis_decoration() {
        check(VIEW, 10, with_axes(NARROW, false));
    }

    #[test]
    #[ignore = "known: the line leaves the viewport above and below (line.rs transform_point, draw_polyline)"]
    fn narrow_range_filled_area() {
        check(
            VIEW,
            10,
            with_axes(((0.0, 7.0), (40.0, 60.0)), false)
                .line_width(1)
                .fill_area(Rgb565::GREEN),
        );
    }

    #[test]
    #[ignore = "known: points outside the axis range are drawn outside the plot (line.rs transform_point, draw_polyline)"]
    fn narrow_range_small_viewport() {
        check(SMALL, 5, with_axes(NARROW, false));
    }

    #[test]
    fn axes_in_wide_margins() {
        check(VIEW, 30, with_axes(FULL, true));
    }

    #[test]
    #[ignore = "known: axis labels or ticks reach past the viewport (axes/linear.rs draw_ticks_and_labels)"]
    fn axes_in_default_margins() {
        check(VIEW, 10, with_axes(FULL, true));
    }

    #[test]
    #[ignore = "known: axis labels or ticks reach past the viewport (axes/linear.rs draw_ticks_and_labels)"]
    fn axes_in_zero_margins() {
        check(VIEW, 0, with_axes(FULL, true));
    }

    #[test]
    #[ignore = "known: axis labels or ticks reach past the viewport (axes/linear.rs draw_ticks_and_labels)"]
    fn axes_in_small_viewport() {
        check(SMALL, 10, with_axes(FULL, true));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased() {
        check(VIEW, 10, base().line_width(3).anti_alias(Rgb565::BLACK));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    #[ignore = "known: the anti-aliased stroke is not clipped (line.rs calls render::aa::draw_aa_polyline_iter)"]
    fn anti_aliased_zero_margins() {
        check(VIEW, 0, base().line_width(3).anti_alias(Rgb565::BLACK));
    }
}

// ---- Curve ----

#[cfg(feature = "line")]
mod curve {
    use super::*;
    use embedded_charts::chart::{AxisChart, CurveChart, LineChartStyle, MarkerShape, MarkerStyle};

    /// A step: a spline through it overshoots the data range.
    const STEP: [(f32, f32); 6] = [
        (0.0, 10.0),
        (1.0, 10.0),
        (2.0, 90.0),
        (3.0, 90.0),
        (4.0, 10.0),
        (5.0, 10.0),
    ];

    fn chart(margin: u32, width: u32) -> CurveChart<Rgb565> {
        let mut chart: CurveChart<Rgb565> = CurveChart::builder().build().unwrap();
        chart.set_config(config(margin));
        chart.set_style(LineChartStyle {
            line_color: Rgb565::BLUE,
            line_width: width,
            ..LineChartStyle::default()
        });
        chart
    }

    /// `CurveChart` does not draw its axes yet; the axis cases hold it to the
    /// viewport once it does.
    fn with_axes(
        margin: u32,
        range: ((f32, f32), (f32, f32)),
        decorated: bool,
    ) -> CurveChart<Rgb565> {
        let mut chart = chart(margin, 2);
        let (x, y) = axes(range.0, range.1, decorated);
        chart.base_chart_mut().set_x_axis(x);
        chart.base_chart_mut().set_y_axis(y);
        chart
    }

    #[track_caller]
    fn check(view: Rectangle, chart: CurveChart<Rgb565>, points: &[(f32, f32)]) {
        assert_contained(view, |t| {
            chart.draw(&series(points), chart.config(), view, t)
        });
    }

    #[test]
    fn ordinary() {
        check(VIEW, chart(10, 2), &POINTS);
    }

    fn with_markers(margin: u32, size: u32) -> CurveChart<Rgb565> {
        let mut chart = chart(margin, 2);
        let mut style = chart.style().clone();
        style.markers = Some(MarkerStyle {
            shape: MarkerShape::Circle,
            size,
            color: Rgb565::RED,
            visible: true,
        });
        chart.set_style(style);
        chart
    }

    /// The curve is drawn through a `LineChart` builder, which clamps the
    /// width to 10.
    #[test]
    fn thick_line() {
        check(VIEW, chart(10, 31), &POINTS);
    }

    #[test]
    fn filled_area() {
        let mut chart = chart(10, 2);
        let mut style = chart.style().clone();
        style.fill_area = true;
        chart.set_style(style);
        check(VIEW, chart, &POINTS);
    }

    #[test]
    fn markers_within_the_margin() {
        check(VIEW, with_markers(10, 8), &POINTS);
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (curve.rs CurveChart::draw)"]
    fn large_markers() {
        check(VIEW, with_markers(10, 30), &POINTS);
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (curve.rs CurveChart::draw)"]
    fn zero_margins_markers() {
        check(VIEW, with_markers(0, 8), &POINTS);
    }

    #[test]
    fn zero_margins() {
        check(VIEW, chart(0, 1), &POINTS);
    }

    #[test]
    fn zero_margins_step_data() {
        check(VIEW, chart(0, 1), &STEP);
    }

    #[test]
    fn small_viewport() {
        check(SMALL, chart(5, 2), &POINTS);
    }

    #[test]
    fn narrow_range_without_axis_decoration() {
        check(VIEW, with_axes(10, NARROW, false), &POINTS);
    }

    #[test]
    fn axes_in_wide_margins() {
        check(VIEW, with_axes(30, FULL, true), &POINTS);
    }

    #[test]
    fn axes_in_default_margins() {
        check(VIEW, with_axes(10, FULL, true), &POINTS);
    }

    #[test]
    fn axes_in_zero_margins() {
        check(VIEW, with_axes(0, FULL, true), &POINTS);
    }
}

// ---- Bar ----

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{BarChart, BarChartBuilder, BarOrientation, BarWidth};
    use embedded_charts::style::{BorderStyle, LineStyle};

    const BOTH: [BarOrientation; 2] = [BarOrientation::Vertical, BarOrientation::Horizontal];

    #[track_caller]
    fn check(view: Rectangle, margin: u32, builder: BarChartBuilder<Rgb565>) {
        let mut chart = builder.build().unwrap();
        chart.set_config(config(margin));
        assert_contained(view, |t| {
            chart.draw(&series(&POINTS), chart.config(), view, t)
        });
    }

    fn base(orientation: BarOrientation) -> BarChartBuilder<Rgb565> {
        BarChart::builder().orientation(orientation)
    }

    fn bordered(orientation: BarOrientation, width: u32) -> BarChartBuilder<Rgb565> {
        base(orientation).with_border(BorderStyle::new(
            LineStyle::solid(Rgb565::WHITE).width(width),
        ))
    }

    #[test]
    fn ordinary() {
        for o in BOTH {
            check(VIEW, 10, base(o));
        }
    }

    #[test]
    fn oversized_bars_and_spacing() {
        for o in BOTH {
            check(VIEW, 10, base(o).bar_width(BarWidth::Fixed(60)).spacing(9));
        }
    }

    #[test]
    fn border_within_the_margin() {
        for o in BOTH {
            check(VIEW, 10, bordered(o, 9));
        }
    }

    #[test]
    #[ignore = "known: the centred border stroke is not clipped (bar.rs draw_bar)"]
    fn border_wider_than_the_margin_vertical() {
        check(VIEW, 10, bordered(BarOrientation::Vertical, 31));
    }

    #[test]
    #[ignore = "known: the centred border stroke is not clipped (bar.rs draw_bar)"]
    fn border_wider_than_the_margin_horizontal() {
        check(VIEW, 10, bordered(BarOrientation::Horizontal, 31));
    }

    #[test]
    fn zero_margins() {
        for o in BOTH {
            check(VIEW, 0, base(o));
        }
    }

    #[test]
    #[ignore = "known: the centred border stroke is not clipped (bar.rs draw_bar)"]
    fn zero_margins_border_vertical() {
        check(VIEW, 0, bordered(BarOrientation::Vertical, 3));
    }

    #[test]
    #[ignore = "known: the centred border stroke is not clipped (bar.rs draw_bar)"]
    fn zero_margins_border_horizontal() {
        check(VIEW, 0, bordered(BarOrientation::Horizontal, 3));
    }

    #[test]
    fn small_viewport() {
        for o in BOTH {
            check(SMALL, 5, base(o));
            check(SMALL, 5, bordered(o, 3));
        }
    }
}

// ---- Pie and donut ----

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{PieChart, PieChartBuilder};
    use embedded_charts::style::{BorderStyle, LineStyle};

    #[track_caller]
    pub(super) fn check(view: Rectangle, builder: PieChartBuilder<Rgb565>, title: Option<&str>) {
        let mut chart = builder.build().unwrap();
        let mut config = config(10);
        config.title = title.map(|t| t.try_into().unwrap());
        chart.set_config(config);
        let data = series(&[(0.0, 30.0), (1.0, 25.0), (2.0, 20.0), (3.0, 25.0)]);
        assert_contained(view, |t| chart.draw(&data, chart.config(), view, t));
    }

    fn base(radius: u32) -> PieChartBuilder<Rgb565> {
        PieChart::builder().radius(radius)
    }

    #[test]
    fn ordinary() {
        check(VIEW, base(35), None);
    }

    /// The pie does not draw slice borders yet; this holds them to the viewport
    /// once it does.
    #[test]
    fn with_border() {
        let border = BorderStyle::new(LineStyle::solid(Rgb565::WHITE).width(31));
        check(VIEW, base(35).with_border(border), None);
    }

    #[test]
    fn small_viewport_fitting_radius() {
        check(SMALL, base(14), None);
    }

    #[test]
    #[ignore = "known: the radius is not limited to the viewport (pie.rs draw)"]
    fn default_radius_in_small_viewport() {
        check(SMALL, PieChart::builder(), None);
    }

    #[test]
    fn short_title() {
        check(VIEW, base(25), Some("Sales"));
    }

    #[test]
    #[ignore = "known: the title is not clipped (pie.rs draw)"]
    fn title_wider_than_small_viewport() {
        check(SMALL, base(5), Some("Quarterly sales"));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased() {
        check(VIEW, base(35).anti_alias(Rgb565::BLACK), None);
        check(SMALL, base(14).anti_alias(Rgb565::BLACK), None);
    }
}

#[cfg(feature = "donut")]
mod donut {
    use super::*;
    use embedded_charts::chart::PieChart;

    #[test]
    fn ordinary() {
        pie::check(VIEW, PieChart::builder().radius(35).donut(18), None);
    }

    #[test]
    fn small_viewport_fitting_radius() {
        pie::check(SMALL, PieChart::builder().radius(14).donut(7), None);
    }

    #[test]
    #[ignore = "known: the radius is not limited to the viewport (pie.rs draw)"]
    fn default_radius_in_small_viewport() {
        pie::check(SMALL, PieChart::builder().donut(20), None);
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased() {
        let chart = PieChart::builder()
            .radius(35)
            .donut(18)
            .anti_alias(Rgb565::BLACK);
        pie::check(VIEW, chart, None);
    }
}

// ---- Scatter ----

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{
        BorderStyle, CollisionSettings, CollisionStrategy, ConnectionStyle, LinePattern,
        PointShape, ScatterChart, ScatterChartBuilder,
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

    #[track_caller]
    fn check(view: Rectangle, margin: u32, builder: ScatterChartBuilder<Rgb565>) {
        let mut chart = builder.build().unwrap();
        chart.set_config(config(margin));
        assert_contained(view, |t| {
            chart.draw(&series(&POINTS), chart.config(), view, t)
        });
    }

    fn base(shape: PointShape, size: u32) -> ScatterChartBuilder<Rgb565> {
        ScatterChart::builder().point_shape(shape).point_size(size)
    }

    fn bordered(shape: PointShape, size: u32, width: u32) -> ScatterChartBuilder<Rgb565> {
        base(shape, size).point_border(BorderStyle {
            color: Rgb565::WHITE,
            width,
        })
    }

    fn connected(width: u32) -> ScatterChartBuilder<Rgb565> {
        base(PointShape::Circle, 4).with_connections(ConnectionStyle {
            color: Rgb565::GREEN,
            width,
            pattern: LinePattern::Solid,
        })
    }

    fn with_axes(range: ((f32, f32), (f32, f32)), decorated: bool) -> ScatterChartBuilder<Rgb565> {
        let (x, y) = axes(range.0, range.1, decorated);
        base(PointShape::Circle, 6).with_x_axis(x).with_y_axis(y)
    }

    #[test]
    fn ordinary() {
        for shape in SHAPES {
            check(VIEW, 10, base(shape, 8));
        }
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn large_circle_markers() {
        check(VIEW, 10, base(PointShape::Circle, 30));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn large_square_markers() {
        check(VIEW, 10, base(PointShape::Square, 30));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn large_diamond_markers() {
        check(VIEW, 10, base(PointShape::Diamond, 30));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn large_triangle_markers() {
        check(VIEW, 10, base(PointShape::Triangle, 30));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn large_cross_markers() {
        check(VIEW, 10, base(PointShape::Cross, 30));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn large_x_markers() {
        check(VIEW, 10, base(PointShape::X, 30));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn large_star_markers() {
        check(VIEW, 10, base(PointShape::Star, 30));
    }

    #[test]
    fn border_within_the_margin() {
        for shape in SHAPES {
            check(VIEW, 10, bordered(shape, 8, 4));
        }
    }

    #[test]
    #[ignore = "known: the marker border is not clipped (scatter.rs draw_point)"]
    fn border_wider_than_the_margin() {
        check(VIEW, 10, bordered(PointShape::Circle, 8, 31));
    }

    #[test]
    fn connections_within_the_margin() {
        check(VIEW, 10, connected(9));
    }

    #[test]
    #[ignore = "known: connection strokes are not clipped (scatter.rs draw_connection_segment)"]
    fn connections_wider_than_the_margin() {
        check(VIEW, 10, connected(31));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn zero_margins_circle_markers() {
        check(VIEW, 0, base(PointShape::Circle, 8));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn zero_margins_square_markers() {
        check(VIEW, 0, base(PointShape::Square, 8));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn zero_margins_diamond_markers() {
        check(VIEW, 0, base(PointShape::Diamond, 8));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn zero_margins_triangle_markers() {
        check(VIEW, 0, base(PointShape::Triangle, 8));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn zero_margins_cross_markers() {
        check(VIEW, 0, base(PointShape::Cross, 8));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn zero_margins_x_markers() {
        check(VIEW, 0, base(PointShape::X, 8));
    }

    #[test]
    #[ignore = "known: markers on the plot edge are not clipped (scatter.rs draw_point)"]
    fn zero_margins_star_markers() {
        check(VIEW, 0, base(PointShape::Star, 8));
    }

    #[test]
    fn small_viewport() {
        for shape in SHAPES {
            check(SMALL, 5, base(shape, 6));
        }
    }

    #[test]
    #[ignore = "known: CollisionStrategy::Offset moves points out of the viewport (scatter.rs draw_with_collisions)"]
    fn small_viewport_collisions() {
        check(
            SMALL,
            5,
            base(PointShape::Circle, 6).with_collision_detection(CollisionSettings {
                enabled: true,
                min_distance: 20,
                strategy: CollisionStrategy::Offset,
            }),
        );
    }

    #[test]
    fn narrow_range_without_axis_decoration() {
        check(VIEW, 10, with_axes(NARROW, false));
    }

    #[test]
    fn narrow_range_small_viewport() {
        check(SMALL, 5, with_axes(NARROW, false));
    }

    #[test]
    fn axes_in_wide_margins() {
        check(VIEW, 30, with_axes(FULL, true));
    }

    #[test]
    #[ignore = "known: axis labels or ticks reach past the viewport (axes/linear.rs draw_ticks_and_labels)"]
    fn axes_in_default_margins() {
        check(VIEW, 10, with_axes(FULL, true));
    }

    #[test]
    #[ignore = "known: axis labels or ticks reach past the viewport (axes/linear.rs draw_ticks_and_labels)"]
    fn axes_in_zero_margins() {
        // One-pixel points, so that only the axes can leave the viewport.
        check(VIEW, 0, with_axes(FULL, true).point_size(1));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased() {
        check(
            VIEW,
            10,
            base(PointShape::Circle, 8).anti_alias(Rgb565::BLACK),
        );
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    #[ignore = "known: anti-aliased markers are not clipped (scatter.rs draw_circle_anti_aliased)"]
    fn anti_aliased_zero_margins() {
        check(
            VIEW,
            0,
            base(PointShape::Circle, 8).anti_alias(Rgb565::BLACK),
        );
    }
}

// ---- Stacked bar and stacked line ----

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
fn stack() -> embedded_charts::chart::StackedData<Point2D, 256> {
    let mut data = embedded_charts::chart::StackedData::new();
    for (i, color) in [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE]
        .into_iter()
        .enumerate()
    {
        let mut points = POINTS;
        for p in &mut points {
            p.1 /= (i + 1) as f32;
        }
        data.add_layer(series(&points), "layer", color).unwrap();
    }
    data
}

#[cfg(feature = "stacked-bars")]
mod stacked_bar {
    use super::*;
    use embedded_charts::chart::{AnimatedStackedBarChart, StackedBarWidth};

    #[track_caller]
    fn check(view: Rectangle, margin: u32, width: StackedBarWidth, spacing: u32) {
        let chart: AnimatedStackedBarChart<Rgb565> = AnimatedStackedBarChart::builder()
            .bar_width(width)
            .spacing(spacing)
            .margins(Margins::all(margin))
            .background_color(Rgb565::CSS_DIM_GRAY)
            .build()
            .unwrap();
        let data = stack();
        assert_contained(view, |t| chart.draw(&data, &config(margin), view, t));
    }

    #[test]
    fn ordinary() {
        check(VIEW, 10, StackedBarWidth::Auto, 0);
    }

    #[test]
    fn oversized_bars_and_spacing() {
        check(VIEW, 10, StackedBarWidth::Fixed(60), 9);
    }

    #[test]
    fn zero_margins() {
        check(VIEW, 0, StackedBarWidth::Auto, 3);
    }

    #[test]
    fn small_viewport() {
        check(SMALL, 5, StackedBarWidth::Auto, 1);
    }
}

#[cfg(feature = "stacked-lines")]
mod stacked_line {
    use super::*;
    use embedded_charts::chart::AnimatedStackedLineChart;

    #[track_caller]
    fn check(view: Rectangle, margin: u32, width: u32) {
        let chart: AnimatedStackedLineChart<Rgb565> = AnimatedStackedLineChart::builder()
            .line_width(width)
            .margins(Margins::all(margin))
            .background_color(Rgb565::CSS_DIM_GRAY)
            .build()
            .unwrap();
        let data = stack();
        assert_contained(view, |t| chart.draw(&data, &config(margin), view, t));
    }

    #[test]
    fn ordinary() {
        check(VIEW, 10, 2);
    }

    #[test]
    fn thick_line_within_the_margin() {
        check(VIEW, 10, 9);
    }

    #[test]
    #[ignore = "known: the outline stroke is not clipped (stacked.rs draw_stacked_areas)"]
    fn thick_line_wider_than_the_margin() {
        check(VIEW, 10, 31);
    }

    #[test]
    #[ignore = "known: the baseline is one row below the plot (stacked.rs draw_stacked_areas, bottom_y)"]
    fn zero_margins_thin_line() {
        check(VIEW, 0, 1);
    }

    #[test]
    #[ignore = "known: the baseline is one row below the plot (stacked.rs draw_stacked_areas, bottom_y)"]
    fn zero_margins_default_line() {
        check(VIEW, 0, 2);
    }

    #[test]
    fn small_viewport() {
        check(SMALL, 5, 2);
    }
}

// ---- Gauge ----

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{GaugeChart, GaugeType, NeedleShape};

    const TYPES: [GaugeType; 3] = [
        GaugeType::Semicircle,
        GaugeType::ThreeQuarter,
        GaugeType::FullCircle,
    ];

    #[track_caller]
    fn check(
        view: Rectangle,
        margin: u32,
        gauge_type: GaugeType,
        radius: u32,
        needle_width: u32,
        value: f32,
    ) {
        let chart: GaugeChart<Rgb565> = GaugeChart::builder()
            .gauge_type(gauge_type)
            .radius(radius)
            .value_range(0.0, 100.0)
            .add_threshold_zone(70.0, 100.0, Rgb565::RED)
            .needle_style(NeedleShape::Arrow, Rgb565::WHITE, 0.8, needle_width)
            .build()
            .unwrap();
        let mut data = StaticDataSeries::<Point2D, 1>::new();
        data.push(Point2D::new(0.0, value)).unwrap();
        assert_contained(view, |t| chart.draw(&data, &config(margin), view, t));
    }

    #[test]
    fn ordinary() {
        for t in TYPES {
            check(VIEW, 10, t, 35, 3, 60.0);
        }
    }

    #[test]
    fn value_outside_the_range() {
        for t in TYPES {
            check(VIEW, 10, t, 35, 3, -50.0);
            check(VIEW, 10, t, 35, 3, 500.0);
        }
    }

    #[test]
    fn thick_needle() {
        check(VIEW, 10, GaugeType::Semicircle, 35, 31, 60.0);
    }

    #[test]
    fn zero_margins_fitting_radius() {
        for t in TYPES {
            check(VIEW, 0, t, 35, 3, 60.0);
        }
    }

    #[test]
    fn small_viewport_fitting_radius() {
        for t in TYPES {
            check(SMALL, 0, t, 9, 1, 60.0);
        }
    }

    #[test]
    #[ignore = "known: the radius is not limited to the viewport (gauge.rs draw)"]
    fn default_radius_in_ordinary_viewport() {
        check(VIEW, 10, GaugeType::Semicircle, 80, 3, 60.0);
    }

    #[test]
    #[ignore = "known: the radius is not limited to the viewport (gauge.rs draw)"]
    fn default_radius_in_small_viewport() {
        check(SMALL, 0, GaugeType::Semicircle, 80, 3, 60.0);
    }
}

// ---- Heatmap ----

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData};

    fn base() -> HeatmapChartBuilder<Rgb565, 8> {
        let ramp = ColorRamp::from_colors(&[Rgb565::BLUE, Rgb565::RED]).unwrap();
        HeatmapChart::<Rgb565>::builder()
            .ramp(ramp)
            .background(Rgb565::CSS_DIM_GRAY)
    }

    #[track_caller]
    fn check(view: Rectangle, builder: HeatmapChartBuilder<Rgb565, 8>) {
        let chart = builder.build().unwrap();
        let data = HeatmapData::from_rows([
            [0.0, 1.0, 2.0, 3.0],
            [4.0, 5.0, 6.0, 7.0],
            [8.0, 9.0, 10.0, 11.0],
        ]);
        assert_contained(view, |t| chart.draw(&data, view, t));
    }

    #[test]
    fn ordinary() {
        check(VIEW, base());
    }

    #[test]
    fn margins_and_gaps() {
        check(VIEW, base().margins(Margins::all(10)).cell_gap(4));
    }

    #[test]
    fn narrow_value_range() {
        check(VIEW, base().value_range(4.0, 7.0));
    }

    #[test]
    fn thick_cell_border() {
        check(VIEW, base().cell_border(Rgb565::WHITE, 31));
    }

    #[test]
    fn oversized_gap_and_margins() {
        check(VIEW, base().cell_gap(100));
        check(VIEW, base().margins(Margins::all(200)));
    }

    #[test]
    fn small_viewport() {
        check(SMALL, base().cell_gap(1).cell_border(Rgb565::WHITE, 2));
    }
}

// ---- Box plot ----

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats};

    fn base(margin: u32) -> BoxPlotChartBuilder<Rgb565> {
        BoxPlotChart::<Rgb565>::builder()
            .margins(Margins::all(margin))
            .background_color(Rgb565::CSS_DIM_GRAY)
    }

    #[track_caller]
    fn check(view: Rectangle, builder: BoxPlotChartBuilder<Rgb565>) {
        let chart = builder.build().unwrap();
        let mut data = BoxPlotData::<8>::new();
        for (min, q1, median, q3, max) in [
            (10.0, 20.0, 30.0, 40.0, 50.0),
            (0.0, 30.0, 50.0, 70.0, 100.0),
            (40.0, 50.0, 60.0, 80.0, 90.0),
        ] {
            data.push(BoxPlotStats::new(min, q1, median, q3, max).unwrap())
                .unwrap();
        }
        assert_contained(view, |t| chart.draw(&data, view, t));
    }

    #[test]
    fn ordinary() {
        check(VIEW, base(10));
    }

    #[test]
    fn narrow_value_range() {
        check(VIEW, base(10).value_range(35.0, 55.0));
    }

    #[test]
    fn oversized_boxes_and_spacing() {
        check(VIEW, base(10).box_width_px(500).spacing(0));
        check(VIEW, base(10).box_width_fraction(1.0));
    }

    #[test]
    #[ignore = "known: caps are not clipped (boxplot.rs draw)"]
    fn caps_wider_than_the_margins() {
        check(VIEW, base(10).cap_width(81));
    }

    #[test]
    fn zero_margins() {
        check(VIEW, base(0));
    }

    #[test]
    fn small_viewport() {
        check(SMALL, base(2));
    }

    #[test]
    fn small_viewport_default_margins() {
        check(SMALL, base(10));
    }
}

// ---- Error bars ----

#[cfg(feature = "error-bars")]
mod error_bar {
    use super::*;
    use embedded_charts::chart::{
        ErrorBarData, ErrorBarRenderer, ErrorBarRendererBuilder, ErrorPoint, ErrorValue,
    };
    use embedded_charts::data::DataBounds;

    fn base(margin: u32) -> ErrorBarRendererBuilder<Rgb565> {
        ErrorBarRenderer::<Rgb565>::builder().margins(Margins::all(margin))
    }

    #[track_caller]
    fn check(view: Rectangle, builder: ErrorBarRendererBuilder<Rgb565>) {
        let renderer = builder.build();
        let mut data = ErrorBarData::<8>::new();
        for &(x, y) in &POINTS {
            data.push(ErrorPoint::new(
                Point2D::new(x, y),
                ErrorValue::symmetric(8.0).with_x(0.3),
            ))
            .unwrap();
        }
        assert_contained(view, |t| renderer.draw(&data, view, t));
    }

    fn narrow() -> DataBounds<f32, f32> {
        DataBounds {
            min_x: NARROW.0 .0,
            max_x: NARROW.0 .1,
            min_y: NARROW.1 .0,
            max_y: NARROW.1 .1,
        }
    }

    #[test]
    fn ordinary() {
        check(VIEW, base(10));
    }

    #[test]
    fn narrow_bounds() {
        check(VIEW, base(10).bounds(narrow()));
    }

    #[test]
    fn large_caps() {
        check(VIEW, base(10).cap_width(81));
    }

    #[test]
    fn thick_line_within_the_margin() {
        check(VIEW, base(10).line_width(9));
    }

    #[test]
    #[ignore = "known: thick whiskers are not clipped (error_bar.rs draw_with_bounds)"]
    fn thick_line_wider_than_the_margin() {
        check(VIEW, base(10).line_width(31));
    }

    #[test]
    fn zero_margins_thin_line() {
        check(VIEW, base(0).line_width(1));
    }

    #[test]
    #[ignore = "known: thick whiskers are not clipped (error_bar.rs draw_with_bounds)"]
    fn zero_margins_thick_line() {
        check(VIEW, base(0).line_width(3));
    }

    #[test]
    fn small_viewport() {
        check(SMALL, base(5));
        check(SMALL, base(5).bounds(narrow()));
    }
}
