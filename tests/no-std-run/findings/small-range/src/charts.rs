//! One probe per chart and data axis. Each probe has two halves:
//!
//! - `expect` computes, in `f64` and without the library, where every data
//!   point belongs, from the values it is given;
//! - `draw` draws the chart from the same values as `f32` and reads the places
//!   back from the writes. `None` means that the chart could not be drawn or
//!   that a mark is missing.

use crate::target::Log;
use embedded_charts::chart::{
    AnimatedStackedBarChart, AnimatedStackedLineChart, BarChart, BoxPlotChart, BoxPlotData,
    BoxPlotStats, ColorRamp, CurveChart, ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue,
    GaugeChart, GaugeType, HeatmapChart, HeatmapData, LineChart, MarkerShape, MarkerStyle,
    NeedleShape, PieChart, PointShape, ScatterChart, SizeMapping, SizeScaling, StackedData,
};
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, primitives::Rectangle};

/// How a drawn number is compared with the expected one.
#[derive(Clone, Copy)]
pub enum Compare {
    /// Coordinates, edges and sizes in pixels: within 1.
    Pixels,
    /// Colour step: the same one.
    Step,
}

/// The values of one drawing. `x` is empty for charts that place by index.
pub struct Input {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Error magnitude of the error bars, else 0.
    pub ex: f64,
    pub ey: f64,
}

impl Input {
    /// The values as the library receives them.
    pub fn stored(&self) -> Input {
        let f = |v: f64| f64::from(v as f32);
        Input {
            x: self.x.iter().map(|&v| f(v)).collect(),
            y: self.y.iter().map(|&v| f(v)).collect(),
            ex: f(self.ex),
            ey: f(self.ey),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
}

pub struct Probe {
    pub name: &'static str,
    /// Whether the chart also places data along x.
    pub has_x: bool,
    pub input: fn(Axis, f64, f64) -> Input,
    pub expect: fn(&Input) -> Vec<f64>,
    pub draw: fn(&Input) -> Option<Vec<f64>>,
    pub compare: Compare,
}

/// Fractions of the range: the two ends and three places between them. On the
/// 200 pixel spans these three fall half way between two pixels, so that the
/// library's truncation to whole pixels is neither favoured nor punished.
const U: [f64; 5] = [0.0, 1.0, 0.3025, 0.7975, 0.5525];
/// Ascending positions for the x sweep, so that lines go left to right.
const UX: [f64; 5] = [0.0, 0.3025, 0.5525, 0.7975, 1.0];

/// `centre - range / 2 + range * u`
fn at(centre: f64, range: f64, u: f64) -> f64 {
    centre + range * (u - 0.5)
}

fn points(axis: Axis, centre: f64, range: f64) -> Input {
    let (x, y) = match axis {
        Axis::Y => (
            vec![0.0, 1.0, 2.0, 3.0, 4.0],
            U.map(|u| at(centre, range, u)).to_vec(),
        ),
        // y spans 0..100, a range that every backend draws
        Axis::X => (
            UX.map(|u| at(centre, range, u)).to_vec(),
            U.map(|u| 100.0 * u).to_vec(),
        ),
    };
    Input {
        x,
        y,
        ex: 0.0,
        ey: 0.0,
    }
}

/// Plot area of the charts with x/y data: 201 x 201 pixels at (10, 10).
const LEFT: f64 = 10.0;
const TOP: f64 = 10.0;
const SPAN: f64 = 200.0;

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(221, 221))
}

fn extent(v: &[f64]) -> (f64, f64) {
    v.iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| {
            (lo.min(v), hi.max(v))
        })
}

/// Position of `v` in `lo..hi`; the middle for an empty range (the documented
/// flat line of all-equal data, docs/ROBUSTNESS.md, I4).
fn norm(v: f64, (lo, hi): (f64, f64)) -> f64 {
    if hi > lo {
        (v - lo) / (hi - lo)
    } else {
        0.5
    }
}

/// x, y pairs of the data points within the given bounds.
fn place(input: &Input, bx: (f64, f64), by: (f64, f64)) -> Vec<f64> {
    input
        .x
        .iter()
        .zip(&input.y)
        .flat_map(|(&x, &y)| [LEFT + norm(x, bx) * SPAN, TOP + SPAN - norm(y, by) * SPAN])
        .collect()
}

fn expect_points(input: &Input) -> Vec<f64> {
    place(input, extent(&input.x), extent(&input.y))
}

fn series(input: &Input) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for (&x, &y) in input.x.iter().zip(&input.y) {
        data.push(Point2D::new(x as f32, y as f32)).unwrap();
    }
    data
}

const LINE: Rgb565 = Rgb565::BLUE;
const MARK: Rgb565 = Rgb565::RED;

fn marker() -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape: MarkerShape::Circle,
        size: 1,
        color: MARK,
        visible: true,
    }
}

/// The marker pixels, one per data point, in data order.
fn marks(log: &Log, n: usize) -> Option<Vec<f64>> {
    let marks: Vec<f64> = log
        .of(MARK)
        .flat_map(|r| [f64::from(r.top_left.x), f64::from(r.top_left.y)])
        .collect();
    (marks.len() == 2 * n).then_some(marks)
}

/// For each expected place, the pixel of the line nearest to it.
fn on_line(log: &Log, expected: &[f64]) -> Option<Vec<f64>> {
    expected
        .chunks(2)
        .map(|p| {
            log.of(LINE)
                .map(|r| {
                    let near = |v: f64, lo: i32, len: u32| {
                        v.round()
                            .clamp(f64::from(lo), f64::from(lo + len as i32 - 1))
                    };
                    [
                        near(p[0], r.top_left.x, r.size.width),
                        near(p[1], r.top_left.y, r.size.height),
                    ]
                })
                .min_by(|a, b| {
                    let d = |q: &[f64; 2]| (q[0] - p[0]).abs().max((q[1] - p[1]).abs());
                    d(a).total_cmp(&d(b))
                })
        })
        .collect::<Option<Vec<_>>>()
        .map(|v| v.concat())
}

fn draw_line(input: &Input) -> Option<Vec<f64>> {
    let chart = LineChart::builder()
        .line_color(LINE)
        .line_width(1)
        .with_markers(marker())
        .build()
        .ok()?;
    let mut log = Log::default();
    chart
        .draw(
            &series(input),
            &ChartConfig::default(),
            viewport(),
            &mut log,
        )
        .ok()?;
    marks(&log, input.y.len())
}

/// Markers and line of a smoothed chart: the markers, then the line pixels.
fn draw_smooth_line(input: &Input) -> Option<Vec<f64>> {
    let mut out = Vec::new();
    for markers in [true, false] {
        let mut builder = LineChart::builder()
            .line_color(LINE)
            .line_width(1)
            .smooth(true);
        if markers {
            builder = builder.with_markers(marker());
        }
        let mut log = Log::default();
        builder
            .build()
            .ok()?
            .draw(
                &series(input),
                &ChartConfig::default(),
                viewport(),
                &mut log,
            )
            .ok()?;
        out.extend(if markers {
            marks(&log, input.y.len())?
        } else {
            on_line(&log, &expect_points(input))?
        });
    }
    Some(out)
}

fn expect_smooth_line(input: &Input) -> Vec<f64> {
    let p = expect_points(input);
    [p.clone(), p].concat()
}

/// The data points and the points between them of the default curve: a cubic
/// Hermite spline with 8 subdivisions and three-point slopes, x linear.
fn spline(input: &Input) -> (Vec<f64>, Vec<f64>) {
    let (x, y) = (&input.x, &input.y);
    let n = x.len();
    let secant = |a: usize, b: usize| {
        let h = x[b] - x[a];
        let s = (y[b] - y[a]) / h;
        s.is_finite().then_some((h.abs(), s))
    };
    let slope = |i: usize| {
        let before = if i > 0 { secant(i - 1, i) } else { None };
        let after = if i + 1 < n { secant(i, i + 1) } else { None };
        match (before, after) {
            (Some((h0, s0)), Some((h1, s1))) => s0 + (s1 - s0) * (h0 / (h0 + h1)),
            (Some((_, s)), None) | (None, Some((_, s))) => s,
            (None, None) => 0.0,
        }
    };
    let (mut cx, mut cy) = (Vec::new(), Vec::new());
    for i in 0..n - 1 {
        let h = x[i + 1] - x[i];
        let (m0, m1) = (h * slope(i), h * slope(i + 1));
        for j in 0..8 {
            let t = f64::from(j) / 8.0;
            let (t2, t3) = (t * t, t * t * t);
            cx.push(x[i] + t * h);
            cy.push(
                (2.0 * t3 - 3.0 * t2 + 1.0) * y[i]
                    + (t3 - 2.0 * t2 + t) * m0
                    + (-2.0 * t3 + 3.0 * t2) * y[i + 1]
                    + (t3 - t2) * m1,
            );
        }
    }
    cx.push(x[n - 1]);
    cy.push(y[n - 1]);
    (cx, cy)
}

/// A curve chart is scaled to the bounds of the curve, not of the data.
fn expect_curve(input: &Input) -> Vec<f64> {
    let (cx, cy) = spline(input);
    let p = place(input, extent(&cx), extent(&cy));
    [p.clone(), p].concat()
}

fn draw_curve(input: &Input) -> Option<Vec<f64>> {
    let mut out = Vec::new();
    for markers in [true, false] {
        let mut builder = CurveChart::builder().line_color(LINE).line_width(1);
        if markers {
            builder = builder.with_markers(marker());
        }
        let mut log = Log::default();
        builder
            .build()
            .ok()?
            .draw(
                &series(input),
                &ChartConfig::default(),
                viewport(),
                &mut log,
            )
            .ok()?;
        out.extend(if markers {
            marks(&log, input.y.len())?
        } else {
            let expected = expect_curve(input);
            on_line(&log, &expected[..2 * input.y.len()])?
        });
    }
    Some(out)
}

const PALETTE: [Rgb565; 5] = [
    Rgb565::RED,
    Rgb565::GREEN,
    Rgb565::BLUE,
    Rgb565::YELLOW,
    Rgb565::CYAN,
];

/// The end of each bar that stands for its value: the axis runs from the
/// lowest value or 0 to the highest value or 0 (documented in chart/bar.rs).
fn expect_bar(input: &Input) -> Vec<f64> {
    let (lo, hi) = extent(&input.y);
    let (lo, hi) = (lo.min(0.0), hi.max(0.0));
    input
        .y
        .iter()
        .map(|&v| TOP + SPAN + 1.0 - norm(v, (lo, hi)) * (SPAN + 1.0))
        .collect()
}

fn draw_bar(input: &Input) -> Option<Vec<f64>> {
    let chart = BarChart::builder().colors(&PALETTE).build().ok()?;
    let mut log = Log::default();
    chart
        .draw(
            &series(input),
            &ChartConfig::default(),
            viewport(),
            &mut log,
        )
        .ok()?;
    let all_negative = input.y.iter().all(|&v| v <= 0.0);
    input
        .y
        .iter()
        .zip(PALETTE)
        .map(|(&v, color)| {
            let r = log.of(color).next()?;
            let below = v < 0.0 || (v == 0.0 && all_negative);
            let end = if below {
                r.top_left.y + r.size.height as i32
            } else {
                r.top_left.y
            };
            Some(f64::from(end))
        })
        .collect()
}

/// Two layers: the data, and the data in reverse order.
fn layers(input: &Input) -> [Vec<f64>; 2] {
    [input.y.clone(), input.y.iter().rev().copied().collect()]
}

fn stacked(input: &Input) -> StackedData<Point2D, 256> {
    let mut data = StackedData::new();
    for (values, color) in layers(input).iter().zip(PALETTE) {
        let layer = Input {
            x: (0..values.len()).map(|i| i as f64).collect(),
            y: values.clone(),
            ex: 0.0,
            ey: 0.0,
        };
        data.add_layer(series(&layer), "layer", color).unwrap();
    }
    data
}

/// Running totals of each point as a share of the largest one, as documented:
/// totals below 0 lie on the baseline, and 1.0 is the scale when no total is
/// above 0.
fn shares(input: &Input) -> Vec<[f64; 2]> {
    let [a, b] = layers(input);
    let totals: Vec<[f64; 2]> = a.iter().zip(&b).map(|(&a, &b)| [a, a + b]).collect();
    let mut max = totals.iter().flatten().fold(0.0f64, |m, &t| m.max(t));
    if max <= 0.0 {
        max = 1.0;
    }
    totals
        .iter()
        .map(|t| t.map(|t| (t / max).clamp(0.0, 1.0)))
        .collect()
}

/// The visible top of each layer of each bar.
fn expect_stacked_bar(input: &Input) -> Vec<f64> {
    shares(input)
        .iter()
        .flat_map(|s| {
            let base = TOP + SPAN + 1.0;
            [base - s[0] * SPAN, base - s[0].max(s[1]) * SPAN]
        })
        .collect()
}

fn draw_stacked_bar(input: &Input) -> Option<Vec<f64>> {
    let chart = AnimatedStackedBarChart::<Rgb565>::builder().build().ok()?;
    let config = ChartConfig::default();
    // The columns of the bars, from a drawing in which every bar is full.
    let full = Input {
        x: Vec::new(),
        y: vec![1.0; input.y.len()],
        ex: 0.0,
        ey: 0.0,
    };
    let mut columns = Log::default();
    chart
        .draw(&stacked(&full), &config, viewport(), &mut columns)
        .ok()?;
    let columns: Vec<i32> = columns.of(PALETTE[0]).map(|r| r.top_left.x).collect();
    if columns.len() != input.y.len() {
        return None;
    }
    let mut log = Log::default();
    chart
        .draw(&stacked(input), &config, viewport(), &mut log)
        .ok()?;
    let base = (TOP + SPAN) as i32 + 1;
    Some(
        columns
            .iter()
            .flat_map(|&x| {
                let first = log.rows(PALETTE[0], x).map_or(base, |r| r.0);
                let second = log.rows(PALETTE[1], x).map_or(first, |r| r.0.min(first));
                [f64::from(first), f64::from(second)]
            })
            .collect(),
    )
}

/// The stacked lines use a plot of 801 x 101 pixels, so that every segment is
/// flat enough for the column of a vertex to hold only rows next to it.
const WIDE: (f64, f64) = (800.0, 100.0);

/// Lowest and highest row of each layer's area at each data point.
fn expect_stacked_line(input: &Input) -> Vec<f64> {
    shares(input)
        .iter()
        .flat_map(|s| {
            let row = |share: f64| TOP + WIDE.1 - share * WIDE.1;
            let (a, b) = (row(s[0]), row(s[1]));
            [a, TOP + WIDE.1, a.min(b), a.max(b)]
        })
        .collect()
}

fn draw_stacked_line(input: &Input) -> Option<Vec<f64>> {
    let chart = AnimatedStackedLineChart::<Rgb565>::builder()
        .line_width(1)
        .build()
        .ok()?;
    let mut log = Log::default();
    chart
        .draw(
            &stacked(input),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(821, 121)),
            &mut log,
        )
        .ok()?;
    let step = WIDE.0 as i32 / (input.y.len() as i32 - 1);
    let mut out = Vec::new();
    for i in 0..input.y.len() as i32 {
        for color in &PALETTE[..2] {
            let (lo, hi) = log.rows(*color, LEFT as i32 + i * step)?;
            out.extend([f64::from(lo), f64::from(hi)]);
        }
    }
    Some(out)
}

fn scatter(input: &Input, sizes: Option<SizeScaling>) -> Option<Log> {
    let mut builder = ScatterChart::builder()
        .point_shape(PointShape::Square)
        .point_size(1)
        .point_color(MARK)
        .margins(Margins::all(10));
    if let Some(scaling) = sizes {
        builder = builder.with_size_mapping(SizeMapping {
            min_size: 1,
            max_size: 41,
            scaling,
        });
    }
    let mut log = Log::default();
    builder
        .build()
        .ok()?
        .draw(
            &series(input),
            &ChartConfig::default(),
            viewport(),
            &mut log,
        )
        .ok()?;
    (log.of(MARK).count() == input.y.len()).then_some(log)
}

fn draw_scatter(input: &Input) -> Option<Vec<f64>> {
    let log = scatter(input, None)?;
    marks(&log, input.y.len())
}

fn sizes(input: &Input, f: fn(f64) -> f64) -> Vec<f64> {
    let by = extent(&input.y);
    input
        .y
        .iter()
        .map(|&y| 1.0 + f(norm(y, by)) * 40.0)
        .collect()
}

fn drawn_sizes(input: &Input, scaling: SizeScaling) -> Option<Vec<f64>> {
    let log = scatter(input, Some(scaling))?;
    Some(log.of(MARK).map(|r| f64::from(r.size.width)).collect())
}

fn expect_size_linear(input: &Input) -> Vec<f64> {
    sizes(input, |t| t)
}
fn expect_size_sqrt(input: &Input) -> Vec<f64> {
    sizes(input, f64::sqrt)
}
fn expect_size_log(input: &Input) -> Vec<f64> {
    sizes(input, |t| (1.0 + t).log2())
}
fn draw_size_linear(input: &Input) -> Option<Vec<f64>> {
    drawn_sizes(input, SizeScaling::Linear)
}
fn draw_size_sqrt(input: &Input) -> Option<Vec<f64>> {
    drawn_sizes(input, SizeScaling::SquareRoot)
}
fn draw_size_log(input: &Input) -> Option<Vec<f64>> {
    drawn_sizes(input, SizeScaling::Logarithmic)
}

/// The gauge's range is `centre ± range / 2`; its values lie at `U`.
fn gauge_input(_: Axis, centre: f64, range: f64) -> Input {
    Input {
        x: vec![at(centre, range, 0.0), at(centre, range, 1.0)],
        y: U.map(|u| at(centre, range, u)).to_vec(),
        ex: 0.0,
        ey: 0.0,
    }
}

const CENTRE: (i32, i32) = (110, 110);
const RADIUS: f64 = 100.0;

/// The needle angle of each value on a semicircle gauge (-90 to 90 degrees,
/// clockwise on the screen from the x axis), as the length of the arc in
/// pixels at the needle's tip.
fn expect_gauge(input: &Input) -> Vec<f64> {
    let (lo, hi) = (input.x[0], input.x[1]);
    input
        .y
        .iter()
        .map(|&v| RADIUS * (-90.0 + 180.0 * ((v - lo) / (hi - lo)).clamp(0.0, 1.0)).to_radians())
        .collect()
}

fn draw_gauge(input: &Input) -> Option<Vec<f64>> {
    const NEEDLE: Rgb565 = Rgb565::MAGENTA;
    let chart: GaugeChart<Rgb565> = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(input.x[0] as f32, input.x[1] as f32)
        .radius(RADIUS as u32)
        .needle_style(NeedleShape::Line, NEEDLE, 1.0, 1)
        .clear_threshold_zones()
        .build()
        .ok()?;
    let mut out = Vec::new();
    for &v in &input.y {
        let mut data = StaticDataSeries::new();
        data.push(Point2D::new(0.0, v as f32)).unwrap();
        let mut log = Log::default();
        chart
            .draw(&data, &ChartConfig::default(), viewport(), &mut log)
            .ok()?;
        // The tip is the needle pixel farthest from the centre.
        let tip = log
            .of(NEEDLE)
            .flat_map(|r| [r.top_left, r.bottom_right().unwrap_or(r.top_left)])
            .max_by_key(|p| {
                let (dx, dy) = (p.x - CENTRE.0, p.y - CENTRE.1);
                dx * dx + dy * dy
            })?;
        let (dx, dy) = (tip.x - CENTRE.0, tip.y - CENTRE.1);
        out.push(RADIUS * f64::from(dy).atan2(f64::from(dx)));
    }
    Some(out)
}

/// Around 0 the values are positive shares of the range (a pie leaves out
/// negative values); elsewhere they are `centre ± range / 2`.
fn pie_input(_: Axis, centre: f64, range: f64) -> Input {
    let y = if centre == 0.0 {
        [0.5, 1.0, 0.3, 0.8, 0.55].map(|u| range * u)
    } else {
        // Tenths, so that no slice is too narrow to be read
        [0.0, 1.0, 0.3, 0.8, 0.55].map(|u| at(centre, range, u))
    };
    Input {
        x: vec![0.0; 5],
        y: y.to_vec(),
        ex: 0.0,
        ey: 0.0,
    }
}

/// Each boundary between two slices that have an area: its angle in degrees,
/// counterclockwise from the x axis, and the slices before and after it.
/// Negative values get no slice (documented in chart/pie.rs); the others take
/// the colours in turn.
fn boundaries(y: &[f64]) -> Vec<(f64, usize, usize)> {
    let slices: Vec<f64> = y.iter().copied().filter(|v| *v >= 0.0).collect();
    let total: f64 = slices.iter().sum();
    let wide: Vec<usize> = (0..slices.len()).filter(|&i| slices[i] > 0.0).collect();
    wide.iter()
        .enumerate()
        .map(|(n, &i)| {
            let sum: f64 = slices[..=i].iter().sum();
            (sum / total * 360.0, i, wide[(n + 1) % wide.len()])
        })
        .collect()
}

/// Radius at which the pie is read.
const RIM: f64 = 90.0;

/// The slice before and after each boundary. A slice too narrow to be read
/// 1.5 pixels from its edges would need another probe; none occurs.
fn expect_pie(input: &Input) -> Vec<f64> {
    boundaries(&input.y)
        .iter()
        .flat_map(|&(_, before, after)| [before as f64, after as f64])
        .collect()
}

/// The slice found 1.5 pixels before and after each boundary of the values as
/// given.
fn draw_pie(input: &Input) -> Option<Vec<f64>> {
    let chart = PieChart::builder()
        .center(Point::new(CENTRE.0, CENTRE.1))
        .radius(RADIUS as u32)
        .colors(&PALETTE)
        .build()
        .ok()?;
    let mut log = Log::default();
    chart
        .draw(
            &series(input),
            &ChartConfig::default(),
            viewport(),
            &mut log,
        )
        .ok()?;
    let slice_at = |degrees: f64| {
        let a = degrees.to_radians();
        let p = Point::new(
            CENTRE.0 + (RIM * a.cos()).round() as i32,
            CENTRE.1 - (RIM * a.sin()).round() as i32,
        );
        let color = log.0.iter().rev().find(|w| w.0.contains(p))?.1;
        PALETTE.iter().position(|&c| c == color).map(|i| i as f64)
    };
    let step = (1.5 / RIM).to_degrees();
    Some(
        boundaries(&input.y)
            .iter()
            .flat_map(|&(b, _, _)| {
                // A slice that is not there reads as -1.
                [slice_at(b - step), slice_at(b + step)].map(|s| s.unwrap_or(-1.0))
            })
            .collect(),
    )
}

/// Five cells; `U` places them in the middle of a colour step, away from the
/// edges between steps.
const CELLS: [f64; 5] = [0.0, 1.0, 4.5 / 15.0, 11.5 / 15.0, 8.5 / 15.0];

fn heat_input(_: Axis, centre: f64, range: f64) -> Input {
    Input {
        x: Vec::new(),
        y: CELLS.map(|u| at(centre, range, u)).to_vec(),
        ex: 0.0,
        ey: 0.0,
    }
}

/// Step `i` of 16 starts at `i / 15` of the range; all-equal values take the
/// middle of the ramp.
fn expect_heat(input: &Input) -> Vec<f64> {
    let by = extent(&input.y);
    input
        .y
        .iter()
        .map(|&v| (norm(v, by) * 15.0 + 1e-6).floor().min(15.0))
        .collect()
}

fn draw_heat(input: &Input) -> Option<Vec<f64>> {
    let colors: [Rgb565; 16] = core::array::from_fn(|i| Rgb565::new(i as u8, 1, 0));
    let ramp = ColorRamp::<Rgb565, 16>::from_colors(&colors).ok()?;
    let chart = HeatmapChart::builder().ramp(ramp).build().ok()?;
    let mut data = HeatmapData::<5, 1>::new();
    for (i, &v) in input.y.iter().enumerate() {
        data.set(i, 0, v as f32).ok()?;
    }
    let mut log = Log::default();
    chart.draw(&data, viewport(), &mut log).ok()?;
    let steps: Vec<f64> = log
        .0
        .iter()
        .filter_map(|w| colors.iter().position(|&c| c == w.1))
        .map(|i| i as f64)
        .collect();
    (steps.len() == input.y.len()).then_some(steps)
}

/// min, q1, median, q3, max of three categories, as shares of the range.
const BOXES: [[f64; 5]; 3] = [
    [0.0, 0.2, 0.35, 0.6, 0.75],
    [0.25, 0.4, 0.55, 0.8, 1.0],
    [0.1, 0.3, 0.5, 0.7, 0.9],
];

fn box_input(_: Axis, centre: f64, range: f64) -> Input {
    Input {
        x: Vec::new(),
        y: BOXES
            .iter()
            .flatten()
            .map(|&u| at(centre, range, u))
            .collect(),
        ex: 0.0,
        ey: 0.0,
    }
}

fn expect_box(input: &Input) -> Vec<f64> {
    let (lo, mut hi) = extent(&input.y);
    if hi <= lo {
        hi = lo + 1.0; // chart/boxplot.rs: all-equal data lies on the bottom row
    }
    input
        .y
        .iter()
        .map(|&v| TOP + SPAN - norm(v, (lo, hi)) * SPAN)
        .collect()
}

fn draw_box(input: &Input) -> Option<Vec<f64>> {
    let (body, median, whisker) = (PALETTE[0], PALETTE[1], PALETTE[2]);
    let chart = BoxPlotChart::builder()
        .box_color(body)
        .median_color(median)
        .whisker_color(whisker)
        .cap_width(7)
        .margins(Margins::all(10))
        .build()
        .ok()?;
    let mut data = BoxPlotData::<3>::new();
    for s in input.y.chunks(5) {
        let v = |i: usize| s[i] as f32;
        data.push(BoxPlotStats::new(v(0), v(1), v(2), v(3), v(4)).ok()?)
            .ok()?;
    }
    let mut log = Log::default();
    chart.draw(&data, viewport(), &mut log).ok()?;
    let caps: Vec<Rectangle> = log.of(whisker).filter(|r| r.size.width == 7).collect();
    let boxes: Vec<Rectangle> = log.of(body).collect();
    let medians: Vec<Rectangle> = log.of(median).collect();
    if caps.len() != 6 || boxes.len() != 3 {
        return None;
    }
    let mut out = Vec::new();
    for (i, b) in boxes.iter().enumerate() {
        // A box one row high has no median line (documented).
        let line = medians
            .iter()
            .find(|m| m.top_left.x == b.top_left.x)
            .map_or(b.top_left.y, |m| m.top_left.y);
        out.extend(
            [
                caps[2 * i + 1].top_left.y,
                b.top_left.y + b.size.height as i32 - 1,
                line,
                b.top_left.y,
                caps[2 * i].top_left.y,
            ]
            .map(f64::from),
        );
    }
    Some(out)
}

fn error_input(axis: Axis, centre: f64, range: f64) -> Input {
    let mut input = points(axis, centre, range);
    match axis {
        Axis::Y => input.ey = 0.1 * range,
        Axis::X => {
            input.ex = 0.05 * range;
            input.ey = 5.0;
        }
    }
    input
}

/// Centres of the top and bottom caps, and of the left and right caps when
/// there are x errors.
fn expect_error_bar(input: &Input) -> Vec<f64> {
    let spread = |v: &[f64], e: f64| {
        let (lo, hi) = extent(v);
        (lo - e, hi + e)
    };
    let (bx, by) = (spread(&input.x, input.ex), spread(&input.y, input.ey));
    let sx = |x: f64| LEFT + norm(x, bx) * SPAN;
    let sy = |y: f64| TOP + SPAN - norm(y, by) * SPAN;
    let mut out = Vec::new();
    for (&x, &y) in input.x.iter().zip(&input.y) {
        out.extend([sx(x), sy(y + input.ey), sx(x), sy(y - input.ey)]);
        if input.ex > 0.0 {
            out.extend([sx(x - input.ex), sy(y), sx(x + input.ex), sy(y)]);
        }
    }
    out
}

fn draw_error_bar(input: &Input) -> Option<Vec<f64>> {
    let renderer = ErrorBarRenderer::<Rgb565>::builder()
        .color(MARK)
        .cap_width(7)
        .margins(Margins::all(10))
        .build();
    let mut data = ErrorBarData::<8>::new();
    for (&x, &y) in input.x.iter().zip(&input.y) {
        let mut error = ErrorValue::symmetric(input.ey as f32);
        if input.ex > 0.0 {
            error = error.with_x(input.ex as f32);
        }
        data.push(ErrorPoint::new(Point2D::new(x as f32, y as f32), error))
            .ok()?;
    }
    let mut log = Log::default();
    renderer.draw(&data, viewport(), &mut log).ok()?;
    // Per point, in this order: y whisker, top cap, bottom cap, and with x
    // errors x whisker, left cap, right cap.
    let per_point = if input.ex > 0.0 { 6 } else { 3 };
    let writes: Vec<Rectangle> = log.of(MARK).collect();
    if writes.len() != per_point * input.y.len() {
        return None;
    }
    Some(
        writes
            .chunks(per_point)
            .flat_map(|w| {
                let caps: &[usize] = if per_point == 6 {
                    &[1, 2, 4, 5]
                } else {
                    &[1, 2]
                };
                caps.iter().flat_map(|&i| {
                    let c = w[i].top_left
                        + Point::new(w[i].size.width as i32 / 2, w[i].size.height as i32 / 2);
                    [f64::from(c.x), f64::from(c.y)]
                })
            })
            .collect(),
    )
}

macro_rules! probe {
    ($name:literal, $has_x:literal, $input:ident, $expect:ident, $draw:ident, $compare:ident) => {
        Probe {
            name: $name,
            has_x: $has_x,
            input: $input,
            expect: $expect,
            draw: $draw,
            compare: Compare::$compare,
        }
    };
}

pub fn probes() -> Vec<Probe> {
    vec![
        probe!("line", true, points, expect_points, draw_line, Pixels),
        probe!(
            "smoothed-line",
            true,
            points,
            expect_smooth_line,
            draw_smooth_line,
            Pixels
        ),
        probe!("curve", true, points, expect_curve, draw_curve, Pixels),
        probe!("bar", false, points, expect_bar, draw_bar, Pixels),
        probe!(
            "stacked-bar",
            false,
            points,
            expect_stacked_bar,
            draw_stacked_bar,
            Pixels
        ),
        probe!(
            "stacked-line",
            false,
            points,
            expect_stacked_line,
            draw_stacked_line,
            Pixels
        ),
        probe!("scatter", true, points, expect_points, draw_scatter, Pixels),
        probe!(
            "scatter-size-linear",
            false,
            points,
            expect_size_linear,
            draw_size_linear,
            Pixels
        ),
        probe!(
            "scatter-size-sqrt",
            false,
            points,
            expect_size_sqrt,
            draw_size_sqrt,
            Pixels
        ),
        probe!(
            "scatter-size-log",
            false,
            points,
            expect_size_log,
            draw_size_log,
            Pixels
        ),
        probe!(
            "gauge",
            false,
            gauge_input,
            expect_gauge,
            draw_gauge,
            Pixels
        ),
        probe!("heatmap", false, heat_input, expect_heat, draw_heat, Step),
        probe!("box-plot", false, box_input, expect_box, draw_box, Pixels),
        probe!(
            "error-bar",
            true,
            error_input,
            expect_error_bar,
            draw_error_bar,
            Pixels
        ),
        probe!("pie", false, pie_input, expect_pie, draw_pie, Step),
    ]
}
