//! Axis ticks, grid lines and data points for one value share a pixel.
//!
//! Every draw goes to a recording canvas that keeps each written pixel with
//! its colour. Ticks, grid lines, markers and whiskers each get their own
//! colour, so later layers cannot hide earlier ones.
//!
//! # Tolerances
//!
//! - **0 px** where the same mapping is promised: tick marks and axis grid
//!   lines against `LinearAxis::transform_value`; `GridSystem::draw_with_axes`
//!   and `TickAlignedGrid::draw_with_axis` ("aligned with axis ticks") against
//!   the same; `ErrorBarRenderer::draw` against its `to_screen`; `to_screen`
//!   against `LineChart` ("maps data to the screen exactly like `LineChart`
//!   does"); and both ends of a range on both ends of the plot area.
//! - **1 px** otherwise. The exact position of a value is a fraction of a
//!   pixel and the library documents no rounding rule; it may round either
//!   way. A data marker against an axis is in this class too: no document
//!   promises that `LineChart` and `LinearAxis` round alike.
//! - The `integer-math` backend holds a `Number` in steps of 1/1000 (the
//!   `fixed-point` one in steps of 1/65536), and `LineChart` passes values and
//!   their normalised position through it. [`quantisation`] adds that error to
//!   the 1 px for marker positions only. The 0 px end checks need no allowance
//!   because 0 and 1 are exact in every backend.
//!
//! The ignored tests state correct behaviour that the library does not have.

#![cfg(feature = "line")]

use embedded_charts::axes::traits::{Axis, TickGenerator};
use embedded_charts::axes::{AxisOrientation, AxisPosition, AxisStyle, LinearAxis, TickStyle};
use embedded_charts::chart::{
    Chart, ChartBuilder, ChartConfig, LineChart, LineChartBuilder, Margins, MarkerShape,
    MarkerStyle,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::grid::{
    GridSpacing, GridStyle, GridSystem, LinearGrid, TickAlignedGrid, TickBasedGrid,
};
use embedded_charts::style::LineStyle;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeSet;

const X_TICK: Rgb565 = Rgb565::new(1, 0, 0);
const Y_TICK: Rgb565 = Rgb565::new(2, 0, 0);
const X_GRID: Rgb565 = Rgb565::new(3, 0, 0);
const Y_GRID: Rgb565 = Rgb565::new(4, 0, 0);
const MARKER: Rgb565 = Rgb565::new(5, 0, 0);
#[cfg(feature = "error-bars")]
const BAR: Rgb565 = Rgb565::new(6, 0, 0);

const TICK_LENGTH: u32 = 3;

/// (x range, y range): from zero, all negative, across zero, away from zero,
/// two pairs narrower than the tick generator copes with (see
/// [`narrow_ranges_have_several_ticks_inside_them`]) and one with fractional
/// ends but wide enough to have ticks.
const RANGES: [((f32, f32), (f32, f32)); 7] = [
    ((0.0, 100.0), (0.0, 50.0)),
    ((-100.0, -20.0), (-90.0, -10.0)),
    ((-50.0, 50.0), (-30.0, 70.0)),
    ((20.0, 80.0), (1000.0, 1100.0)),
    ((0.25, 1.75), (-0.5, 0.5)),
    ((0.0, 1.0), (0.1, 0.9)),
    ((0.5, 10.5), (-2.25, 7.75)),
];

const SIZES: [(u32, u32); 4] = [(64, 64), (128, 64), (320, 240), (801, 479)];

fn margin_sets() -> [Margins; 3] {
    [
        Margins::all(0),
        Margins::all(10),
        Margins::new(5, 17, 23, 31),
    ]
}

#[derive(Default)]
struct Canvas(Vec<(Point, Rgb565)>);

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(2048, 2048)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0.extend(pixels.into_iter().map(|p| (p.0, p.1)));
        Ok(())
    }
}

impl Canvas {
    fn points(&self, color: Rgb565) -> impl Iterator<Item = Point> + '_ {
        self.0
            .iter()
            .filter(move |(_, c)| *c == color)
            .map(|(p, _)| *p)
    }

    fn xs(&self, color: Rgb565) -> BTreeSet<i32> {
        self.points(color).map(|p| p.x).collect()
    }

    fn ys(&self, color: Rgb565) -> BTreeSet<i32> {
        self.points(color).map(|p| p.y).collect()
    }

    /// Centre of the box around all pixels of `color`.
    fn centre(&self, color: Rgb565) -> Point {
        let (xs, ys) = (self.xs(color), self.ys(color));
        let mid = |s: &BTreeSet<i32>| (s.first().unwrap() + s.last().unwrap()) / 2;
        Point::new(mid(&xs), mid(&ys))
    }
}

#[derive(Clone, Copy, Debug)]
struct Case {
    x: (f32, f32),
    y: (f32, f32),
    viewport: Rectangle,
    margins: Margins,
}

fn cases() -> impl Iterator<Item = Case> {
    RANGES.into_iter().flat_map(|(x, y)| {
        SIZES.into_iter().flat_map(move |(w, h)| {
            margin_sets().into_iter().map(move |margins| Case {
                x,
                y,
                // Not at the origin, so a forgotten offset shows.
                viewport: Rectangle::new(Point::new(41, 29), Size::new(w, h)),
                margins,
            })
        })
    })
}

impl Case {
    /// The plot area, worked out here rather than by `Margins::apply_to`.
    fn plot(&self) -> Rectangle {
        let m = self.margins;
        Rectangle::new(
            self.viewport.top_left + Point::new(m.left as i32, m.top as i32),
            Size::new(
                self.viewport.size.width - m.left - m.right,
                self.viewport.size.height - m.top - m.bottom,
            ),
        )
    }

    fn left(&self) -> i32 {
        self.plot().top_left.x
    }

    fn right(&self) -> i32 {
        self.left() + self.plot().size.width as i32 - 1
    }

    fn top(&self) -> i32 {
        self.plot().top_left.y
    }

    fn bottom(&self) -> i32 {
        self.top() + self.plot().size.height as i32 - 1
    }

    /// Unrounded column of `v`.
    fn exact_x(&self, v: f32) -> f64 {
        let (min, max) = (self.x.0 as f64, self.x.1 as f64);
        self.left() as f64 + (v as f64 - min) / (max - min) * (self.right() - self.left()) as f64
    }

    /// Unrounded row of `v`; larger values are higher up (smaller rows).
    fn exact_y(&self, v: f32) -> f64 {
        let (min, max) = (self.y.0 as f64, self.y.1 as f64);
        self.bottom() as f64 - (v as f64 - min) / (max - min) * (self.bottom() - self.top()) as f64
    }

    fn x_axis(&self) -> LinearAxis<f32, Rgb565> {
        axis(self.x, AxisOrientation::Horizontal, X_TICK, X_GRID)
    }

    fn y_axis(&self) -> LinearAxis<f32, Rgb565> {
        axis(self.y, AxisOrientation::Vertical, Y_TICK, Y_GRID)
    }

    fn builder(&self) -> LineChartBuilder<Rgb565> {
        LineChart::builder()
            .margins(self.margins)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Square,
                size: 5,
                color: MARKER,
                visible: true,
            })
    }

    fn config(&self) -> ChartConfig<Rgb565> {
        ChartConfig {
            margins: self.margins,
            ..Default::default()
        }
    }

    fn render(&self, chart: &LineChart<Rgb565>, points: &[(f32, f32)]) -> Canvas {
        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        for &(x, y) in points {
            data.push(Point2D::new(x, y)).unwrap();
        }
        let mut canvas = Canvas::default();
        chart
            .draw(&data, &self.config(), self.viewport, &mut canvas)
            .unwrap();
        canvas
    }

    /// Where `LineChart` with both axes centres the marker of one point.
    fn marker(&self, x: f32, y: f32) -> Point {
        let chart = self
            .builder()
            .with_x_axis(self.x_axis())
            .with_y_axis(self.y_axis())
            .build()
            .unwrap();
        self.render(&chart, &[(x, y)]).centre(MARKER)
    }
}

fn axis(
    (min, max): (f32, f32),
    orientation: AxisOrientation,
    tick: Rgb565,
    grid: Rgb565,
) -> LinearAxis<f32, Rgb565> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    let style = AxisStyle::new()
        .with_major_ticks(TickStyle::new(tick, TICK_LENGTH))
        .with_grid_lines(LineStyle::solid(grid));
    LinearAxis::new(min, max, orientation, position)
        .with_style(style)
        .show_line(false)
        .show_labels(false)
        .show_grid(true)
}

/// Values of the major ticks the axis reports.
fn tick_values(axis: &LinearAxis<f32, Rgb565>) -> Vec<f32> {
    axis.tick_generator()
        .generate_ticks(axis.min(), axis.max(), 50)
        .iter()
        .filter(|t| t.is_major)
        .map(|t| t.value)
        .collect()
}

/// Both ends, the quarter points (all exact in steps of 1/1000) and the ticks.
fn sample_values((min, max): (f32, f32), ticks: &[f32]) -> Vec<f32> {
    let mut values: Vec<f32> = (0..=4)
        .map(|k| min + (max - min) * k as f32 / 4.0)
        .collect();
    values[4] = max;
    values.extend_from_slice(ticks);
    values
}

/// Error the math backend may add to a `LineChart` position along `len`
/// pixels covering `range`: one `Number` step in the normalised position and
/// one in each of the value and the minimum.
fn quantisation(len: u32, (min, max): (f32, f32)) -> f64 {
    let step = if cfg!(any(feature = "floating-point", feature = "libm-math")) {
        0.0
    } else if cfg!(feature = "fixed-point") {
        1.0 / 65536.0
    } else if cfg!(feature = "cordic-math") {
        // CORDIC keeps `Number = f32`.
        0.0
    } else if cfg!(feature = "integer-math") {
        1.0 / 1000.0
    } else {
        0.0
    };
    (len - 1) as f64 * step * (1.0 + 2.0 / (max - min) as f64)
}

/// Rounding slack on top of a whole pixel, for `f32` arithmetic.
const EPSILON: f64 = 0.01;

#[track_caller]
fn assert_near(drawn: i32, exact: f64, extra: f64, what: &str, case: Case) {
    assert!(
        (drawn as f64 - exact).abs() <= 1.0 + extra + EPSILON,
        "{what}: at {drawn}, exact position {exact:.3}, {case:?}"
    );
}

#[test]
fn transform_value_maps_ends_to_plot_ends_and_y_upwards() {
    for case in cases() {
        let (x, y, plot) = (case.x_axis(), case.y_axis(), case.plot());
        assert_eq!(x.transform_value(case.x.0, plot), case.left(), "{case:?}");
        assert_eq!(x.transform_value(case.x.1, plot), case.right(), "{case:?}");
        assert_eq!(y.transform_value(case.y.0, plot), case.bottom(), "{case:?}");
        assert_eq!(y.transform_value(case.y.1, plot), case.top(), "{case:?}");
        for v in sample_values(case.x, &tick_values(&x)) {
            assert_near(
                x.transform_value(v, plot),
                case.exact_x(v),
                0.0,
                "x value",
                case,
            );
        }
        for v in sample_values(case.y, &tick_values(&y)) {
            assert_near(
                y.transform_value(v, plot),
                case.exact_y(v),
                0.0,
                "y value",
                case,
            );
        }
    }
}

#[test]
fn line_chart_ticks_and_axis_grid_lines_are_at_transform_value() {
    for case in cases() {
        let (x, y, plot) = (case.x_axis(), case.y_axis(), case.plot());
        let chart = case
            .builder()
            .with_x_axis(x.clone())
            .with_y_axis(y.clone())
            .build()
            .unwrap();
        let canvas = case.render(&chart, &[(case.x.0, case.y.0)]);

        let columns: BTreeSet<i32> = tick_values(&x)
            .iter()
            .map(|&v| x.transform_value(v, plot))
            .collect();
        let rows: BTreeSet<i32> = tick_values(&y)
            .iter()
            .map(|&v| y.transform_value(v, plot))
            .collect();
        // So that equal but empty sets cannot pass unnoticed.
        if case.x.1 - case.x.0 >= 10.0 {
            assert!(columns.len() >= 2 && rows.len() >= 2, "{case:?}");
        }

        assert_eq!(canvas.xs(X_TICK), columns, "x ticks, {case:?}");
        assert_eq!(canvas.xs(X_GRID), columns, "x grid, {case:?}");
        assert_eq!(canvas.ys(Y_TICK), rows, "y ticks, {case:?}");
        assert_eq!(canvas.ys(Y_GRID), rows, "y grid, {case:?}");

        // Ticks hang off the plot edge; grid lines span the plot, no more.
        let length = TICK_LENGTH as i32;
        let ends = |s: BTreeSet<i32>| s.first().copied().zip(s.last().copied());
        if !columns.is_empty() {
            assert_eq!(
                ends(canvas.ys(X_TICK)),
                Some((case.bottom(), case.bottom() + length)),
                "{case:?}"
            );
            assert_eq!(
                ends(canvas.ys(X_GRID)),
                Some((case.top(), case.bottom())),
                "{case:?}"
            );
        }
        if !rows.is_empty() {
            assert_eq!(
                ends(canvas.xs(Y_TICK)),
                Some((case.left() - length, case.left())),
                "{case:?}"
            );
            assert_eq!(
                ends(canvas.xs(Y_GRID)),
                Some((case.left(), case.right())),
                "{case:?}"
            );
        }
    }
}

#[test]
fn line_chart_markers_share_the_pixel_of_the_axis_value() {
    for case in cases() {
        let (x, y, plot) = (case.x_axis(), case.y_axis(), case.plot());
        let (xs, ys) = (
            sample_values(case.x, &tick_values(&x)),
            sample_values(case.y, &tick_values(&y)),
        );
        let extra_x = quantisation(plot.size.width, case.x);
        let extra_y = quantisation(plot.size.height, case.y);
        for i in 0..xs.len().max(ys.len()) {
            let (vx, vy) = (xs[i % xs.len()], ys[i % ys.len()]);
            let marker = case.marker(vx, vy);
            assert_near(marker.x, case.exact_x(vx), extra_x, "marker x", case);
            assert_near(marker.y, case.exact_y(vy), extra_y, "marker y", case);
            // At most 1 px (plus the backend's own error) from the tick.
            let dx = (marker.x - x.transform_value(vx, plot)).abs();
            let dy = (marker.y - y.transform_value(vy, plot)).abs();
            assert!(dx <= 1 + extra_x.ceil() as i32, "{vx}: {dx} px, {case:?}");
            assert!(dy <= 1 + extra_y.ceil() as i32, "{vy}: {dy} px, {case:?}");
        }
    }
}

#[test]
fn line_chart_range_ends_land_on_plot_ends_with_and_without_axes() {
    for case in cases() {
        let low = Point::new(case.left(), case.bottom());
        let high = Point::new(case.right(), case.top());
        assert_eq!(case.marker(case.x.0, case.y.0), low, "{case:?}");
        assert_eq!(case.marker(case.x.1, case.y.1), high, "{case:?}");

        // Without axes the data bounds are the ranges. The outermost marker
        // pixels are 2 px (half a marker) outside the two end points.
        let chart = case.builder().build().unwrap();
        let canvas = case.render(&chart, &[(case.x.0, case.y.0), (case.x.1, case.y.1)]);
        let (xs, ys) = (canvas.xs(MARKER), canvas.ys(MARKER));
        assert_eq!(xs.first(), Some(&(low.x - 2)), "{case:?}");
        assert_eq!(xs.last(), Some(&(high.x + 2)), "{case:?}");
        assert_eq!(ys.first(), Some(&(high.y - 2)), "{case:?}");
        assert_eq!(ys.last(), Some(&(low.y + 2)), "{case:?}");
    }
}

fn grid_style(color: Rgb565) -> GridStyle<Rgb565> {
    let mut style: GridStyle<Rgb565> = GridStyle::default();
    style.major.line.line_style = LineStyle::solid(color);
    style
}

#[test]
fn grid_system_draw_with_axes_is_at_transform_value() {
    for case in cases() {
        let (x, y, plot) = (case.x_axis(), case.y_axis(), case.plot());
        let mut grid: GridSystem<Rgb565> = GridSystem::new();

        grid.set_style(grid_style(X_GRID));
        let mut canvas = Canvas::default();
        grid.draw_with_axes::<f32, _, _, LinearAxis<f32, Rgb565>>(
            plot,
            Some(&x),
            None,
            &mut canvas,
        )
        .unwrap();
        let columns: BTreeSet<i32> = tick_values(&x)
            .iter()
            .map(|&v| x.transform_value(v, plot))
            .collect();
        assert_eq!(canvas.xs(X_GRID), columns, "{case:?}");

        grid.set_style(grid_style(Y_GRID));
        let mut canvas = Canvas::default();
        grid.draw_with_axes::<f32, _, LinearAxis<f32, Rgb565>, _>(
            plot,
            None,
            Some(&y),
            &mut canvas,
        )
        .unwrap();
        let rows: BTreeSet<i32> = tick_values(&y)
            .iter()
            .map(|&v| y.transform_value(v, plot))
            .collect();
        assert_eq!(canvas.ys(Y_GRID), rows, "{case:?}");
    }
}

#[test]
fn tick_based_grid_draw_with_axis_is_at_transform_value() {
    for case in cases() {
        let (x, y, plot) = (case.x_axis(), case.y_axis(), case.plot());

        // `Vertical` lines follow the x axis, `Horizontal` lines the y axis.
        let grid = TickBasedGrid::<f32, Rgb565>::vertical().with_style(grid_style(X_GRID));
        let mut canvas = Canvas::default();
        grid.draw_with_axis(plot, &x, &mut canvas).unwrap();
        let columns: BTreeSet<i32> = tick_values(&x)
            .iter()
            .map(|&v| x.transform_value(v, plot))
            .collect();
        assert_eq!(canvas.xs(X_GRID), columns, "{case:?}");

        let grid = TickBasedGrid::<f32, Rgb565>::horizontal().with_style(grid_style(Y_GRID));
        let mut canvas = Canvas::default();
        grid.draw_with_axis(plot, &y, &mut canvas).unwrap();
        let rows: BTreeSet<i32> = tick_values(&y)
            .iter()
            .map(|&v| y.transform_value(v, plot))
            .collect();
        assert_eq!(canvas.ys(Y_GRID), rows, "{case:?}");
    }
}

/// 320x240 at the origin with the default 10 px margins and ranges 0..=100.
fn simple_case() -> Case {
    Case {
        x: (0.0, 100.0),
        y: (0.0, 100.0),
        viewport: Rectangle::new(Point::zero(), Size::new(320, 240)),
        margins: Margins::all(10),
    }
}

/// Rows of the y grid lines `LineChart` draws for `grid`, with the y axis.
fn legacy_grid_rows(grid: embedded_charts::grid::GridContainer<Rgb565>) -> (Case, Canvas) {
    let case = simple_case();
    let mut system: GridSystem<Rgb565> = GridSystem::new();
    system.set_horizontal_grid(grid);
    let chart = case
        .builder()
        .with_x_axis(case.x_axis())
        .with_y_axis(case.y_axis().show_grid(false))
        .with_grid(system)
        .build()
        .unwrap();
    let canvas = case.render(&chart, &[(0.0, 0.0)]);
    (case, canvas)
}

#[test]
#[ignore = "LineChart draws a TickBasedGrid with `Grid::draw`, which spaces lines at height/8 and never sees the axis (src/grid/types.rs TickBasedGrid::draw, src/chart/line.rs draw)"]
fn line_chart_tick_based_grid_lines_are_on_the_ticks() {
    let grid = TickBasedGrid::<f32, Rgb565>::horizontal().with_style(grid_style(Y_GRID));
    let (case, canvas) = legacy_grid_rows(embedded_charts::grid::GridContainer::TickBasedF32(grid));
    let (y, plot) = (case.y_axis(), case.plot());
    let rows: BTreeSet<i32> = tick_values(&y)
        .iter()
        .map(|&v| y.transform_value(v, plot))
        .collect();
    assert_eq!(canvas.ys(Y_GRID), rows);
}

#[test]
#[ignore = "GridSpacing::DataUnits ignores the units and draws every height/10 px, counted from the top (src/grid/types.rs calculate_pixel_spacing and SpacedPositions)"]
fn line_chart_data_unit_grid_lines_are_on_the_data_values() {
    let grid = LinearGrid::<Rgb565>::horizontal(GridSpacing::DataUnits(25.0))
        .with_style(grid_style(Y_GRID));
    let (case, canvas) = legacy_grid_rows(embedded_charts::grid::GridContainer::Linear(grid));
    let drawn = canvas.ys(Y_GRID);
    // 25, 50 and 75; whether the ends 0 and 100 get a line is left open.
    for v in [25.0, 50.0, 75.0] {
        assert!(
            drawn
                .iter()
                .any(|&row| (row as f64 - case.exact_y(v)).abs() <= 1.0),
            "no grid line for {v}: {drawn:?}"
        );
    }
    for &row in &drawn {
        assert!(
            (0..=4).any(|k| (row as f64 - case.exact_y(25.0 * k as f32)).abs() <= 1.0),
            "grid line at row {row} is no multiple of 25"
        );
    }
}

#[test]
#[ignore = "LineChart::draw places data with the chart's margins but axes and grid with the `config` argument's margins (src/chart/line.rs transform_point vs draw)"]
fn line_chart_data_and_ticks_use_the_same_margins() {
    let case = simple_case();
    let chart = case
        .builder()
        .margins(Margins::all(30))
        .with_x_axis(case.x_axis())
        .with_y_axis(case.y_axis())
        .build()
        .unwrap();
    // `case.config()` carries the default 10 px margins.
    let canvas = case.render(&chart, &[(0.0, 0.0)]);
    let marker = canvas.centre(MARKER);
    assert_eq!(canvas.xs(X_TICK).first(), Some(&marker.x));
    assert_eq!(canvas.ys(Y_TICK).last(), Some(&marker.y));
}

/// Major tick columns of a bottom axis drawn over the plot of [`simple_case`].
fn tick_columns(min: f32, max: f32) -> (Case, BTreeSet<i32>) {
    let case = simple_case();
    let x = axis((min, max), AxisOrientation::Horizontal, X_TICK, X_GRID);
    let mut canvas = Canvas::default();
    x.draw_axis_only(case.plot(), &mut canvas).unwrap();
    (case, canvas.xs(X_TICK))
}

/// Ticks of a range whose ends are both multiples of the step include both
/// ends, on the ends of the plot.
#[test]
fn whole_number_step_has_ticks_on_both_plot_ends() {
    for (min, max) in [(0.0, 100.0), (-100.0, -20.0), (-50.0, 50.0)] {
        let (case, columns) = tick_columns(min, max);
        assert_eq!(columns.first(), Some(&case.left()), "{columns:?}");
        assert_eq!(columns.last(), Some(&case.right()), "{columns:?}");
    }
}

#[test]
#[ignore = "nice_decade_step drops the power of ten when it is negative, so a step of 0.5 becomes 5 and such a range gets one tick or none (src/axes/traits.rs:221)"]
fn narrow_ranges_have_several_ticks_inside_them() {
    for (min, max) in [(0.25, 1.75), (-0.5, 0.5), (0.0, 1.0), (0.1, 0.9)] {
        let (_, columns) = tick_columns(min, max);
        assert!(columns.len() >= 3, "{min}..{max}: ticks at {columns:?}");
    }
}

#[cfg(feature = "error-bars")]
mod error_bars {
    use super::*;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    use embedded_charts::data::DataBounds;

    impl Case {
        fn bounds(&self) -> DataBounds<f32, f32> {
            DataBounds {
                min_x: self.x.0,
                max_x: self.x.1,
                min_y: self.y.0,
                max_y: self.y.1,
            }
        }

        fn renderer(&self) -> ErrorBarRenderer<Rgb565> {
            ErrorBarRenderer::builder()
                .color(BAR)
                .margins(self.margins)
                .bounds(self.bounds())
                .build()
        }
    }

    /// Fractions of a range, as (value, lower error, upper error).
    const BARS: [(f32, f32, f32); 5] = [
        (0.0, 0.0, 0.25),
        (0.25, 0.25, 0.25),
        (0.5, 0.25, 0.5),
        (0.75, 0.5, 0.25),
        (1.0, 0.25, 0.0),
    ];

    fn at((min, max): (f32, f32), fraction: f32) -> f32 {
        if fraction == 1.0 {
            max
        } else {
            min + (max - min) * fraction
        }
    }

    #[test]
    fn to_screen_matches_the_value_and_the_axes() {
        for case in cases() {
            let (r, bounds, plot) = (case.renderer(), case.bounds(), case.plot());
            let (x, y) = (case.x_axis(), case.y_axis());
            assert_eq!(
                r.to_screen(case.x.0, case.y.0, case.viewport, &bounds),
                Point::new(case.left(), case.bottom()),
                "{case:?}"
            );
            assert_eq!(
                r.to_screen(case.x.1, case.y.1, case.viewport, &bounds),
                Point::new(case.right(), case.top()),
                "{case:?}"
            );
            for (f, _, _) in BARS {
                let (vx, vy) = (at(case.x, f), at(case.y, f));
                let p = r.to_screen(vx, vy, case.viewport, &bounds);
                assert_near(p.x, case.exact_x(vx), 0.0, "to_screen x", case);
                assert_near(p.y, case.exact_y(vy), 0.0, "to_screen y", case);
                assert!((p.x - x.transform_value(vx, plot)).abs() <= 1, "{case:?}");
                assert!((p.y - y.transform_value(vy, plot)).abs() <= 1, "{case:?}");
            }
        }
    }

    #[test]
    fn draws_whiskers_and_caps_at_to_screen() {
        for case in cases() {
            let (r, bounds) = (case.renderer(), case.bounds());
            for (f, lo, hi) in BARS {
                let (vx, vy) = (at(case.x, f), at(case.y, f));
                let (lo, hi) = ((case.y.1 - case.y.0) * lo, (case.y.1 - case.y.0) * hi);
                let xe = (case.x.1 - case.x.0) * 0.125;
                let mut data = ErrorBarData::<1>::new();
                data.push(ErrorPoint::new(
                    Point2D::new(vx, vy),
                    ErrorValue::asymmetric(lo, hi).with_x(xe),
                ))
                .unwrap();
                let mut canvas = Canvas::default();
                r.draw(&data, case.viewport, &mut canvas).unwrap();

                let screen = |x, y| r.to_screen(x, y, case.viewport, &bounds);
                let c = screen(vx, vy);
                // Ends beyond the viewport are clipped to it.
                let v = case.viewport;
                let clip = |p: Point| {
                    let last = v.bottom_right().unwrap();
                    Point::new(
                        p.x.clamp(v.top_left.x, last.x),
                        p.y.clamp(v.top_left.y, last.y),
                    )
                };
                let inside = |p: Point| clip(p) == p;
                let (top, bottom) = (screen(vx, vy + hi), screen(vx, vy - lo));
                let (left, right) = (screen(vx - xe, vy), screen(vx + xe, vy));

                // Default style: width 1, caps 5 px (2 either side).
                let mut expected = BTreeSet::new();
                let mut line = |a: Point, b: Point| {
                    let (a, b) = (clip(a), clip(b));
                    for x in a.x..=b.x {
                        for y in a.y..=b.y {
                            expected.insert((x, y));
                        }
                    }
                };
                line(Point::new(c.x, top.y), Point::new(c.x, bottom.y));
                line(Point::new(left.x, c.y), Point::new(right.x, c.y));
                for end in [top, bottom] {
                    if inside(Point::new(c.x, end.y)) {
                        line(Point::new(c.x - 2, end.y), Point::new(c.x + 2, end.y));
                    }
                }
                for end in [left, right] {
                    if inside(Point::new(end.x, c.y)) {
                        line(Point::new(end.x, c.y - 2), Point::new(end.x, c.y + 2));
                    }
                }
                let drawn: BTreeSet<(i32, i32)> = canvas.points(BAR).map(|p| (p.x, p.y)).collect();
                assert_eq!(drawn, expected, "bar at ({vx}, {vy}), {case:?}");
            }
        }
    }

    /// `LineChart` without axes and `ErrorBarRenderer` with the same bounds.
    fn assert_to_screen_is_line_chart_vertex(case: Case, fraction: f32) {
        let chart = case.builder().build().unwrap();
        let (vx, vy) = (at(case.x, fraction), at(case.y, fraction));
        // Two more points pin the data bounds. Markers are drawn in data
        // order, 25 pixels each, so the second lot is the one under test.
        let canvas = case.render(
            &chart,
            &[(case.x.0, case.y.0), (vx, vy), (case.x.1, case.y.1)],
        );
        assert_eq!(canvas.points(MARKER).count(), 3 * 25);
        let mut middle = Canvas::default();
        middle
            .0
            .extend(canvas.points(MARKER).skip(25).take(25).map(|p| (p, MARKER)));
        let p = case
            .renderer()
            .to_screen(vx, vy, case.viewport, &case.bounds());
        assert_eq!(middle.centre(MARKER), p, "({vx}, {vy}), {case:?}");
    }

    /// 0 px is promised by `to_screen`'s documentation.
    #[test]
    #[cfg_attr(
        all(
            feature = "integer-math",
            not(any(
                feature = "floating-point",
                feature = "libm-math",
                feature = "fixed-point",
                feature = "cordic-math"
            ))
        ),
        ignore = "LineChart::transform_point passes the normalised position through Number (1/1000 steps) and ErrorBarRenderer::to_screen does not (src/chart/line.rs transform_point)"
    )]
    fn to_screen_is_the_line_chart_vertex() {
        for case in cases() {
            for (f, _, _) in BARS {
                assert_to_screen_is_line_chart_vertex(case, f);
            }
        }
    }
}
