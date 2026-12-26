//! One `judge` per chart: draws it with data of magnitude `Y`, reads the
//! positions back from the pixels and compares them with positions computed
//! here in `f64`.
//!
//! Every chart has a 320x240 viewport with margins of 10 pixels, so the plot
//! is 300x220: columns 10..=309, rows 10..=229.

use crate::{Shape, SPAN};
use core::sync::atomic::{AtomicBool, Ordering};
use embedded_charts::axes::{
    traits::{Axis, TickGenerator},
    AxisOrientation, AxisPosition, LinearAxis,
};
use embedded_charts::prelude::*;
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};
use large_y::Canvas;

type Series = StaticDataSeries<Point2D, 256>;
type Verdict = Result<(), String>;

/// First and last row of the plot, as `f64`.
const TOP: f64 = 10.0;
const BOTTOM: f64 = 229.0;
/// `BOTTOM - TOP`.
const RISE: f64 = 219.0;

/// The five data points of a shape, `0..=Y` or `Y - SPAN..=Y + SPAN`, at these
/// fractions. Monotone, so that the smoothed charts have no overshoot, and
/// unevenly spaced, so that drawing by index would be wrong.
const FRACTIONS: [f64; 5] = [0.0, 0.15, 0.45, 0.70, 1.0];

fn values(shape: Shape, y: f64) -> [f64; 5] {
    FRACTIONS.map(|f| match shape {
        Shape::FromZero => f * y,
        Shape::Around => y + (2.0 * f - 1.0) * SPAN,
    })
}

/// The values as the chart's `f32` data holds them.
fn stored(shape: Shape, y: f64) -> [f64; 5] {
    values(shape, y).map(|v| f64::from(v as f32))
}

pub struct Case {
    pub name: &'static str,
    /// Draws with the library and judges the pixels.
    pub judge: fn(Shape, f64) -> Verdict,
    /// Judges, by the same rule, a drawer without any error of its own that is
    /// given the values as `f32` holds them. No library code is involved.
    pub judge_f32: fn(Shape, f64) -> Verdict,
}

/// A case whose positions are pixel rows.
macro_rules! rows {
    ($name:literal, $judge:ident, $expected:ident) => {
        Case {
            name: $name,
            judge: $judge,
            judge_f32: |shape, y| {
                let got = $expected(&stored(shape, y));
                let got: Vec<f64> = got.iter().map(|row| row.round()).collect();
                compare_rows(&got, &$expected(&values(shape, y)))
            },
        }
    };
}

/// A case whose positions are angles or colour steps.
macro_rules! case {
    ($name:literal, $judge:ident, $expected:ident, $tolerance:expr) => {
        Case {
            name: $name,
            judge: $judge,
            judge_f32: |shape, y| {
                compare(
                    &$expected(&stored(shape, y)),
                    &$expected(&values(shape, y)),
                    $tolerance,
                )
            },
        }
    };
}

pub const CASES: &[Case] = &[
    rows!("line", line, rows_autoscaled),
    rows!("smoothed line", smoothed, rows_autoscaled),
    rows!("curve", curve, rows_autoscaled),
    rows!("bar", bar, rows_bar),
    rows!("stacked bars", stacked_bars, rows_stacked_bars),
    rows!("stacked lines", stacked_lines, rows_stacked_lines),
    rows!("scatter", scatter, rows_autoscaled),
    case!("gauge", gauge, gauge_angles, GAUGE_TOLERANCE),
    case!("heatmap", heatmap, colour_steps, 1.0),
    rows!("box plot", box_plot, rows_autoscaled),
    Case {
        name: "error bars",
        judge: error_bars,
        judge_f32: error_bars_f32,
    },
    case!(
        "pie",
        pie,
        pie_boundaries,
        1.0_f64.to_degrees() / PIE_RADIUS
    ),
    Case {
        name: "y axis ticks and labels",
        judge: y_axis,
        judge_f32: y_axis_f32,
    },
];

/// Set by `--self-test`: the charts are then given one value that is 5 % of the
/// span off, which every judge must notice.
pub static FAULT: AtomicBool = AtomicBool::new(false);

/// The values a chart is given to draw. `point` is the one moved by `FAULT`.
fn input(shape: Shape, y: f64, point: usize) -> [f64; 5] {
    let mut v = values(shape, y);
    if FAULT.load(Ordering::Relaxed) {
        v[point] += 0.05 * (v[4] - v[0]);
    }
    v
}

fn compare(got: &[f64], want: &[f64], tolerance: f64) -> Verdict {
    if got.len() != want.len() {
        return Err(format!("{} positions, not {}", got.len(), want.len()));
    }
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        let off = (g - w).abs();
        if off.is_nan() || off > tolerance {
            return Err(format!("position {i}: {g:.2}, expected {w:.2}"));
        }
    }
    Ok(())
}

/// Drawn pixel rows against exact positions: within 1 pixel of the nearest.
fn compare_rows(got: &[f64], want: &[f64]) -> Verdict {
    let want: Vec<f64> = want.iter().map(|w| w.round()).collect();
    compare(got, &want, 1.0)
}

fn chart_error<E: core::fmt::Debug>(e: E) -> String {
    format!("the library returned {e:?}")
}

fn series(values: &[f64]) -> Result<Series, String> {
    let mut data = Series::new();
    for (i, v) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, *v as f32))
            .map_err(chart_error)?;
    }
    Ok(data)
}

/// Column of point `i` of five, as every x transform of the library places it.
fn column(i: usize) -> i32 {
    10 + (i as f64 / 4.0 * 299.0) as i32
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(320, 240))
}

// ---- expectations ------------------------------------------------------

/// Rows of values on an axis from their minimum to their maximum.
fn rows_autoscaled(v: &[f64]) -> Vec<f64> {
    let min = v.iter().copied().fold(f64::INFINITY, f64::min);
    let max = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    v.iter()
        .map(|v| {
            let t = if max > min {
                (v - min) / (max - min)
            } else {
                0.5
            };
            BOTTOM - t * RISE
        })
        .collect()
}

/// Top row of each bar: the value axis starts at zero, the plot's lower edge is
/// at row 230, and every bar is at least one pixel high.
fn rows_bar(v: &[f64]) -> Vec<f64> {
    let max = v.iter().copied().fold(0.0, f64::max);
    v.iter()
        .map(|v| (230.0 - v / max * 220.0).min(BOTTOM))
        .collect()
}

/// Two layers of `v / 2` each: the top of the lower, then of the upper layer,
/// for every column but the first of `0..Y`, which is empty.
fn layer_tops(v: &[f64], base: f64) -> Vec<f64> {
    let max = v.iter().copied().fold(0.0, f64::max);
    v.iter()
        .flat_map(|v| [v / 2.0, *v])
        .map(|total| base - total / max * RISE)
        .collect()
}

fn rows_stacked_bars(v: &[f64]) -> Vec<f64> {
    layer_tops(v, 230.0)
}

fn rows_stacked_lines(v: &[f64]) -> Vec<f64> {
    layer_tops(v, BOTTOM)
}

/// Half length of the error bars.
fn error_of(v: &[f64]) -> f64 {
    // 5 % of the span: Y/20 for 0..Y, 5 for Y±50.
    (v[4] - v[0]) * 0.05
}

/// Top and bottom row of each error bar.
fn rows_error_bars(v: &[f64]) -> Vec<f64> {
    let e = error_of(v);
    let ends: Vec<f64> = v.iter().flat_map(|v| [v + e, v - e]).collect();
    rows_autoscaled(&ends)
}

/// Needle angles in degrees; 270 degrees of sweep from the first value to the
/// last.
fn gauge_angles(v: &[f64]) -> Vec<f64> {
    let (min, max) = (v[0], v[4]);
    v.iter()
        .map(|v| {
            let t = if max > min {
                ((v - min) / (max - min)).clamp(0.0, 1.0)
            } else {
                f64::NAN
            };
            -135.0 + t * 270.0
        })
        .collect()
}

/// Colour step 0..=63 of each cell over the range of the cells.
fn colour_steps(v: &[f64]) -> Vec<f64> {
    rows_autoscaled(v)
        .iter()
        .map(|row| {
            let t = (BOTTOM - row) / RISE;
            (t * 63.0 + 1e-9).floor()
        })
        .collect()
}

/// End angle of each slice in degrees, counterclockwise from 0. The slices are
/// proportional to the values.
fn pie_boundaries(v: &[f64]) -> Vec<f64> {
    let total: f64 = v.iter().sum();
    let mut sum = 0.0;
    v.iter()
        .map(|v| {
            sum += v;
            sum / total * 360.0
        })
        .collect()
}

// ---- charts ------------------------------------------------------------

fn marker() -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape: MarkerShape::Circle,
        size: 7,
        color: Rgb565::RED,
        visible: true,
    }
}

/// Centre row of the dot of colour `RED` in each of the five columns.
fn dot_rows(canvas: &Canvas) -> Result<Vec<f64>, String> {
    (0..5)
        .map(|i| {
            let x = column(i);
            let (first, last) = canvas
                .rows(Rgb565::RED, x - 4, x + 4)
                .ok_or_else(|| format!("point {i} is not drawn"))?;
            Ok(f64::from(first + last) / 2.0)
        })
        .collect()
}

fn line_chart(shape: Shape, y: f64, smooth: bool) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let chart = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .smooth(smooth)
        .with_markers(marker())
        .build()
        .map_err(chart_error)?;
    let mut canvas = Canvas::new();
    chart
        .draw(&series(&given)?, chart.config(), viewport(), &mut canvas)
        .map_err(chart_error)?;
    compare_rows(&dot_rows(&canvas)?, &rows_autoscaled(&v))
}

fn line(shape: Shape, y: f64) -> Verdict {
    line_chart(shape, y, false)
}

fn smoothed(shape: Shape, y: f64) -> Verdict {
    line_chart(shape, y, true)
}

fn curve(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let chart = CurveChart::builder()
        .line_color(Rgb565::GREEN)
        .with_markers(marker())
        .build()
        .map_err(chart_error)?;
    let mut canvas = Canvas::new();
    chart
        .draw(&series(&given)?, chart.config(), viewport(), &mut canvas)
        .map_err(chart_error)?;
    compare_rows(&dot_rows(&canvas)?, &rows_autoscaled(&v))
}

fn scatter(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let chart = ScatterChart::builder()
        .point_size(7)
        .point_color(Rgb565::RED)
        .build()
        .map_err(chart_error)?;
    let mut canvas = Canvas::new();
    chart
        .draw(&series(&given)?, chart.config(), viewport(), &mut canvas)
        .map_err(chart_error)?;
    compare_rows(&dot_rows(&canvas)?, &rows_autoscaled(&v))
}

fn bar(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let chart = BarChart::builder()
        .colors(&[Rgb565::RED])
        .bar_width(BarWidth::Fixed(20))
        .spacing(30)
        .build()
        .map_err(chart_error)?;
    let mut canvas = Canvas::new();
    chart
        .draw(&series(&given)?, chart.config(), viewport(), &mut canvas)
        .map_err(chart_error)?;
    let got = (0..5)
        .map(|i| {
            let x = 20 + 50 * i;
            canvas
                .rows(Rgb565::RED, x, x)
                .map(|(top, _)| f64::from(top))
                .ok_or_else(|| format!("bar {i} is not drawn"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    compare_rows(&got, &rows_bar(&v))
}

fn stacked_data(v: &[f64]) -> Result<StackedData<Point2D, 256>, String> {
    let half: Vec<f64> = v.iter().map(|v| v / 2.0).collect();
    let mut data = StackedData::new();
    data.add_layer(series(&half)?, "low", Rgb565::RED)
        .map_err(chart_error)?;
    data.add_layer(series(&half)?, "high", Rgb565::BLUE)
        .map_err(chart_error)?;
    Ok(data)
}

/// Compares the tops of the two layers in the columns `x(i)`; a layer without a
/// pixel has its top at `base`. The empty column of `0..Y` must stay empty.
fn judge_layers(canvas: &Canvas, v: &[f64], base: f64, x: impl Fn(usize) -> i32) -> Verdict {
    let want = layer_tops(v, base);
    let mut got = Vec::new();
    for i in 0..5 {
        for color in [Rgb565::RED, Rgb565::BLUE] {
            let top = canvas.rows(color, x(i), x(i)).map(|(top, _)| top);
            got.push(top.map_or(base, f64::from));
        }
    }
    // Two layers of nothing draw on top of each other: only the lower row of
    // that column is compared.
    let empty = v[0] == 0.0;
    let skip = |i: usize| empty && i == 1;
    let keep = |all: &[f64]| -> Vec<f64> {
        all.iter()
            .enumerate()
            .filter(|(i, _)| !skip(*i))
            .map(|(_, v)| *v)
            .collect()
    };
    let (mut got, want) = (keep(&got), keep(&want));
    // Where both are on the baseline the upper layer's colour may be the one
    // that shows.
    if empty {
        got[0] = canvas
            .rows(Rgb565::RED, x(0), x(0))
            .or_else(|| canvas.rows(Rgb565::BLUE, x(0), x(0)))
            .map_or(base, |(top, _)| f64::from(top));
    }
    compare_rows(&got, &want)
}

fn stacked_bars(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let chart = AnimatedStackedBarChart::<Rgb565>::builder()
        .bar_width(StackedBarWidth::Fixed(20))
        .spacing(30)
        .build()
        .map_err(chart_error)?;
    let mut canvas = Canvas::new();
    chart
        .draw(
            &stacked_data(&given)?,
            chart.config(),
            viewport(),
            &mut canvas,
        )
        .map_err(chart_error)?;
    // Five bars of 20 with 30 between them, centred in 300 columns.
    judge_layers(&canvas, &v, 230.0, |i| 60 + 50 * i as i32)
}

fn stacked_lines(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let chart = AnimatedStackedLineChart::<Rgb565>::builder()
        .line_width(1)
        .build()
        .map_err(chart_error)?;
    let mut canvas = Canvas::new();
    chart
        .draw(
            &stacked_data(&given)?,
            chart.config(),
            viewport(),
            &mut canvas,
        )
        .map_err(chart_error)?;
    judge_layers(&canvas, &v, BOTTOM, column)
}

const GAUGE_RADIUS: u32 = 100;
const NEEDLE_LENGTH: f64 = 90.0;
/// 1.5 pixels at the needle's tip, in degrees: the needle's end is cut to whole
/// pixels in both directions, which alone is up to 1.4 pixels.
const GAUGE_TOLERANCE: f64 = 1.5 / NEEDLE_LENGTH * 180.0 / core::f64::consts::PI;

fn gauge(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let want = gauge_angles(&v);
    let chart = GaugeChart::builder()
        .gauge_type(GaugeType::ThreeQuarter)
        .value_range(v[0] as f32, v[4] as f32)
        .radius(GAUGE_RADIUS)
        .needle_style(NeedleShape::Line, Rgb565::MAGENTA, 0.9, 1)
        .clear_threshold_zones()
        .build()
        .map_err(chart_error)?;
    // The centre of the plot.
    let (cx, cy) = (160, 120);
    let mut got = Vec::new();
    for value in given {
        let mut canvas = Canvas::new();
        let mut data = StaticDataSeries::<Point2D, 1>::new();
        data.push(Point2D::new(0.0, value as f32))
            .map_err(chart_error)?;
        chart
            .draw(&data, chart.config(), viewport(), &mut canvas)
            .map_err(chart_error)?;
        let tip = canvas
            .of_color(Rgb565::MAGENTA, 0, 319)
            .max_by_key(|p| (p.x - cx).pow(2) + (p.y - cy).pow(2))
            .ok_or("no needle")?;
        got.push(
            f64::from(tip.y - cy)
                .atan2(f64::from(tip.x - cx))
                .to_degrees(),
        );
    }
    compare(&got, &want, GAUGE_TOLERANCE)
}

fn heatmap(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let mut ramp = ColorRamp::<Rgb565, 64>::new();
    for step in 0..64u8 {
        ramp.add_stop(f32::from(step) / 63.0, Rgb565::new(0, step, 31))
            .map_err(chart_error)?;
    }
    let chart = HeatmapChart::builder()
        .ramp(ramp)
        .cell_gap(0)
        .margins(Margins::all(10))
        .build()
        .map_err(chart_error)?;
    let data = HeatmapData::<5, 1>::from_rows([given.map(|v| v as f32)]);
    let mut canvas = Canvas::new();
    chart
        .draw(&data, viewport(), &mut canvas)
        .map_err(chart_error)?;
    let got = (0..5)
        .map(|i| {
            canvas
                .get(40 + 60 * i, 120)
                .map(|c| f64::from(c.g()))
                .ok_or_else(|| format!("cell {i} is not drawn"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    compare(&got, &colour_steps(&v), 1.0)
}

fn box_plot(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let [min, q1, median, q3, max] = given.map(|v| v as f32);
    let mut data = BoxPlotData::<1>::new();
    data.push(BoxPlotStats::new(min, q1, median, q3, max).map_err(chart_error)?)
        .map_err(chart_error)?;
    let chart = BoxPlotChart::builder()
        .box_color(Rgb565::BLUE)
        .median_color(Rgb565::RED)
        .whisker_color(Rgb565::GREEN)
        .margins(Margins::all(10))
        .build()
        .map_err(chart_error)?;
    let mut canvas = Canvas::new();
    chart
        .draw(&data, viewport(), &mut canvas)
        .map_err(chart_error)?;
    let rows = |color, what: &str| {
        canvas
            .rows(color, 0, 319)
            .ok_or_else(|| format!("no {what}"))
    };
    let whisker = rows(Rgb565::GREEN, "whiskers")?;
    let body = rows(Rgb565::BLUE, "box")?;
    let middle = rows(Rgb565::RED, "median line")?;
    let got = [whisker.1, body.1, middle.0, body.0, whisker.0].map(f64::from);
    compare_rows(&got, &rows_autoscaled(&v))
}

fn error_bars_f32(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let e = f64::from(error_of(&v) as f32);
    let ends: Vec<f64> = stored(shape, y)
        .iter()
        .flat_map(|v| [v + e, v - e])
        .map(|end| f64::from(end as f32))
        .collect();
    let got: Vec<f64> = rows_autoscaled(&ends).iter().map(|r| r.round()).collect();
    compare_rows(&got, &rows_error_bars(&v))
}

fn error_bars(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let e = error_of(&v) as f32;
    let mut data = ErrorBarData::<5>::new();
    for (i, v) in given.iter().enumerate() {
        data.push(ErrorPoint::new(
            Point2D::new(i as f32, *v as f32),
            ErrorValue::symmetric(e),
        ))
        .map_err(chart_error)?;
    }
    let chart = ErrorBarRenderer::builder()
        .color(Rgb565::RED)
        .line_width(1)
        .cap_width(7)
        .margins(Margins::all(10))
        .build();
    let mut canvas = Canvas::new();
    chart
        .draw(&data, viewport(), &mut canvas)
        .map_err(chart_error)?;
    let mut got = Vec::new();
    for i in 0..5 {
        let x = column(i);
        let (top, bottom) = canvas
            .rows(Rgb565::RED, x, x)
            .ok_or_else(|| format!("error bar {i} is not drawn"))?;
        got.extend([f64::from(top), f64::from(bottom)]);
    }
    compare_rows(&got, &rows_error_bars(&v))
}

const PIE_RADIUS: f64 = 100.0;

/// Every pixel of a ring near the rim that is more than 1 pixel from each
/// exact slice boundary must have its slice's colour.
fn pie(shape: Shape, y: f64) -> Verdict {
    const COLORS: [Rgb565; 5] = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::CYAN,
    ];
    let v = values(shape, y);
    let given = input(shape, y, 2);
    let ends = pie_boundaries(&v);
    let chart = PieChart::builder()
        .center(Point::new(160, 120))
        .radius(PIE_RADIUS as u32)
        .colors(&COLORS)
        .build()
        .map_err(chart_error)?;
    let mut canvas = Canvas::new();
    chart
        .draw(&series(&given)?, chart.config(), viewport(), &mut canvas)
        .map_err(chart_error)?;
    for dy in -99i32..=99 {
        for dx in -99i32..=99 {
            let distance = f64::from(dx * dx + dy * dy).sqrt();
            if !(80.0..=98.0).contains(&distance) {
                continue;
            }
            // Counterclockwise from the positive x axis, y up.
            let angle = f64::from(-dy)
                .atan2(f64::from(dx))
                .to_degrees()
                .rem_euclid(360.0);
            let near_boundary = [0.0].iter().chain(&ends).any(|end| {
                let apart = (angle - end).rem_euclid(360.0);
                apart.min(360.0 - apart).to_radians() * distance <= 1.0
            });
            if near_boundary {
                continue;
            }
            let slice = ends.iter().position(|end| angle < *end).unwrap_or(4);
            let got = canvas.get(160 + dx, 120 + dy);
            if got != Some(COLORS[slice]) {
                return Err(format!("wrong slice at {angle:.1} degrees"));
            }
        }
    }
    Ok(())
}

/// The height of the library's label font, `FONT_6X10`.
const LABEL_HEIGHT: f64 = 10.0;

/// The row of the value `v` on an axis from `min` to `max`.
fn axis_row(v: f64, min: f64, max: f64) -> f64 {
    (BOTTOM - (v - min) / (max - min) * RISE).round()
}

/// The y axis alone. Right means: each labelled tick is drawn within 1 pixel of
/// the place of the value its label reads; the labels do not overlap; and the
/// ticks reach both ends of the axis to within one tick distance.
fn y_axis(shape: Shape, y: f64) -> Verdict {
    let v = values(shape, y);
    let given = input(shape, y, 4);
    let (min, max) = (v[0], v[4]);
    let (low, high) = (given[0] as f32, given[4] as f32);
    let axis: LinearAxis<f32, Rgb565> =
        LinearAxis::new(low, high, AxisOrientation::Vertical, AxisPosition::Left)
            .show_line(false)
            .show_labels(false);
    let plot = Rectangle::new(Point::new(100, 10), Size::new(200, 220));
    let mut canvas = Canvas::new();
    axis.draw(plot, &mut canvas).map_err(chart_error)?;
    let drawn: Vec<i32> = (0..240)
        .filter(|&row| (0..320).any(|x| canvas.get(x, row).is_some()))
        .collect();

    // The labels the library writes next to these ticks.
    let ticks = axis.tick_generator().generate_ticks(low, high, 50);
    let mut labels = Vec::new();
    for tick in ticks.iter().filter(|t| t.is_major) {
        let text = tick.label.as_deref().unwrap_or("");
        let label: f64 = text
            .parse()
            .map_err(|_| format!("label {text:?} is not a number"))?;
        labels.push(label);
    }
    if labels.len() < 2 {
        return Err(format!("{} labelled ticks", labels.len()));
    }
    let want: Vec<f64> = labels.iter().map(|l| axis_row(*l, min, max)).collect();
    if let Some(out) = want.iter().find(|row| !(TOP..=BOTTOM).contains(*row)) {
        return Err(format!("a label belongs to row {out}, outside the axis"));
    }
    // Lowest value first: highest row first.
    let got: Vec<f64> = drawn.iter().rev().map(|&row| f64::from(row)).collect();
    compare(&got, &want, 1.0).map_err(|e| format!("{e} ({} labels)", labels.len()))?;
    if got.windows(2).any(|w| w[0] - w[1] < LABEL_HEIGHT) {
        return Err(format!("{} labels overlap", labels.len()));
    }
    let gap = got[0] - got[1] + 1.0;
    if BOTTOM - got[0] > gap || got[got.len() - 1] - TOP > gap {
        return Err("the ticks do not reach both ends of the axis".into());
    }
    Ok(())
}

/// The ticks a 1-2-5 axis of about five ticks has, placed exactly but on an
/// axis whose limits are the `f32` ones.
fn y_axis_f32(shape: Shape, y: f64) -> Verdict {
    let (v, s) = (values(shape, y), stored(shape, y));
    let rough = (v[4] - v[0]) / 4.0;
    let decade = 10f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * decade)
        .find(|step| *step >= rough)
        .unwrap_or(10.0 * decade);
    let (first, last) = ((v[0] / step).ceil() as i64, (v[4] / step).floor() as i64);
    let labels: Vec<f64> = (first..=last).map(|k| k as f64 * step).collect();
    let got: Vec<f64> = labels
        .iter()
        .map(|l| axis_row(f64::from(*l as f32), s[0], s[4]))
        .collect();
    let want: Vec<f64> = labels.iter().map(|l| axis_row(*l, v[0], v[4])).collect();
    compare(&got, &want, 1.0)
}
