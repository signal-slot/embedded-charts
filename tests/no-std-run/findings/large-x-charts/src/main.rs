//! For every chart, axis and viewport function that reads the data's x: the
//! first sliding window whose picture (or result) differs from the same window
//! at small x. Only the public API is used.
//!
//! `large-x-charts` measures every case; `large-x-charts <name>...` only those
//! (`no_x`: the charts that should not read x at all). `LARGE_X_STEP=whole` or
//! `tenth` measures only that kind of x, so that check.sh can run both at once.

use core::convert::Infallible;
use embedded_charts::axes::{
    AxisOrientation, AxisPosition, AxisStyle, LinearAxis, LinearTickGenerator, TickGenerator,
    TickStyle,
};
use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::grid::{GridSpacing, GridSystem};
use embedded_charts::interaction::{find_nearest_point, DataViewport};
use embedded_charts::math::{Math, Number};
use embedded_charts::prelude::*;
use embedded_charts::style::LineStyle;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const WIDTH: usize = 128;
const HEIGHT: usize = 64;
/// Samples in the sliding window.
const N: u64 = 64;
/// The y shape repeats every 16 samples and the x axis ticks every 20, so
/// windows whose first samples are equal modulo 80 have the same right picture.
const CYCLE: u64 = 80;
/// Every window up to this sample number is tried before the search jumps.
const SCAN: u64 = 200_000;
/// Windows tried one by one below the onset that the bisection finds.
const BACK: u64 = 100_000;

#[derive(Clone, PartialEq)]
struct Frame(Box<[u16; WIDTH * HEIGHT]>);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, p: I) -> Result<(), Infallible> {
        for Pixel(at, color) in p {
            let (x, y) = (at.x as usize, at.y as usize);
            if x < WIDTH && y < HEIGHT {
                self.0[y * WIDTH + x] = color.into_storage();
            }
        }
        Ok(())
    }
}

impl Frame {
    fn new() -> Self {
        Self(Box::new([0; WIDTH * HEIGHT]))
    }
}

fn screen() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(WIDTH as u32, HEIGHT as u32))
}

/// What a case produces for one window.
#[derive(Clone, PartialEq)]
enum Outcome {
    Picture(Frame),
    /// Numbers that describe the result of a function without a picture.
    Values(Vec<i64>),
}

impl Outcome {
    /// Differing pixels, or differing values.
    fn differing(&self, other: &Self) -> usize {
        match (self, other) {
            (Self::Picture(a), Self::Picture(b)) => {
                a.0.iter().zip(b.0.iter()).filter(|(a, b)| a != b).count()
            }
            (Self::Values(a), Self::Values(b)) => {
                a.iter().zip(b.iter()).filter(|(a, b)| a != b).count() + a.len().abs_diff(b.len())
            }
            _ => unreachable!("one case has one kind of outcome"),
        }
    }
}

/// The y value of sample number `k`: a triangle wave between 0 and 8.
fn y_of(k: u64) -> f32 {
    let p = (k % 16) as i32;
    (if p <= 8 { p } else { 16 - p }) as f32
}

/// How a device makes x from the sample number.
#[derive(Clone, Copy)]
enum Step {
    /// `x = k as f32`
    Whole,
    /// `x = k as f32 * 0.1`, as in the root README's streaming example
    Tenth,
}

impl Step {
    fn x(self, k: u64) -> f32 {
        match self {
            Self::Whole => k as f32,
            Self::Tenth => k as f32 * 0.1,
        }
    }

    fn unit(self) -> f64 {
        match self {
            Self::Whole => 1.0,
            Self::Tenth => 0.1,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Whole => "whole",
            Self::Tenth => "tenth",
        }
    }
}

/// The window of `N` samples that starts at sample `first`.
struct Window {
    first: u64,
    step: Step,
}

impl Window {
    fn points(&self) -> impl Iterator<Item = Point2D> + '_ {
        (self.first..self.first + N).map(|k| Point2D::new(self.step.x(k), y_of(k)))
    }

    fn series(&self) -> StaticDataSeries<Point2D, 256> {
        let mut series = StaticDataSeries::new();
        for p in self.points() {
            series.push(p).unwrap();
        }
        series
    }

    fn x_range(&self) -> (f32, f32) {
        (self.step.x(self.first), self.step.x(self.first + N - 1))
    }
}

fn picture(draw: impl FnOnce(&mut Frame) -> ChartResult<()>) -> Outcome {
    let mut frame = Frame::new();
    draw(&mut frame).expect("draw failed");
    Outcome::Picture(frame)
}

fn chart<C>(chart: &C, config: &ChartConfig<Rgb565>, w: &Window) -> Outcome
where
    C: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let series = w.series();
    picture(|frame| chart.draw(&series, config, screen(), frame))
}

fn line(w: &Window) -> Outcome {
    let c: LineChart<Rgb565> = LineChart::builder()
        .line_color(Rgb565::YELLOW)
        .build()
        .unwrap();
    chart(&c, &ChartConfig::default(), w)
}

fn x_axis(w: &Window) -> LinearAxis<f32, Rgb565> {
    let (min, max) = w.x_range();
    axis(min, max, AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn y_axis() -> LinearAxis<f32, Rgb565> {
    axis(0.0, 8.0, AxisOrientation::Vertical, AxisPosition::Left)
}

/// A linear axis with visible line, ticks and grid lines. Labels are off:
/// their text must differ at large x, and `tick_labels` checks it.
fn axis(
    min: f32,
    max: f32,
    orientation: AxisOrientation,
    position: AxisPosition,
) -> LinearAxis<f32, Rgb565> {
    let style = AxisStyle::new()
        .with_axis_line(LineStyle::solid(Rgb565::WHITE))
        .with_major_ticks(TickStyle::new(Rgb565::GREEN, 3))
        .with_grid_lines(LineStyle::solid(Rgb565::BLUE));
    LinearAxis::new(min, max, orientation, position)
        .with_style(style)
        .show_grid(true)
        .show_labels(false)
}

fn line_axes(w: &Window) -> Outcome {
    let grid = GridSystem::builder()
        .horizontal_linear(GridSpacing::Pixels(11))
        .vertical_linear(GridSpacing::Pixels(13))
        .build();
    let c: LineChart<Rgb565> = LineChart::builder()
        .line_color(Rgb565::YELLOW)
        .with_x_axis(x_axis(w))
        .with_y_axis(y_axis())
        .with_grid(grid)
        .build()
        .unwrap();
    chart(&c, &ChartConfig::default(), w)
}

/// Four subdivisions: the eight of the default would need 505 points for 64
/// samples, and the chart holds 256.
fn smooth_line(w: &Window) -> Outcome {
    let c: LineChart<Rgb565> = LineChart::builder()
        .line_color(Rgb565::YELLOW)
        .smooth(true)
        .smooth_subdivisions(4)
        .build()
        .unwrap();
    chart(&c, &ChartConfig::default(), w)
}

fn curve(kind: InterpolationType, w: &Window) -> Outcome {
    let c: CurveChart<Rgb565> = CurveChart::builder()
        .line_color(Rgb565::YELLOW)
        .interpolation_type(kind)
        .subdivisions(4)
        .build()
        .unwrap();
    chart(&c, &ChartConfig::default(), w)
}

fn curve_cubic(w: &Window) -> Outcome {
    curve(InterpolationType::CubicSpline, w)
}

fn curve_catmull(w: &Window) -> Outcome {
    curve(InterpolationType::CatmullRom, w)
}

fn curve_bezier(w: &Window) -> Outcome {
    curve(InterpolationType::Bezier, w)
}

fn curve_linear(w: &Window) -> Outcome {
    curve(InterpolationType::Linear, w)
}

fn scatter(w: &Window) -> Outcome {
    let c: ScatterChart<Rgb565> = ScatterChart::builder()
        .point_size(3)
        .point_color(Rgb565::YELLOW)
        .build()
        .unwrap();
    chart(&c, &ChartConfig::default(), w)
}

fn scatter_axes(w: &Window) -> Outcome {
    let c: ScatterChart<Rgb565> = ScatterChart::builder()
        .point_size(3)
        .point_color(Rgb565::YELLOW)
        .with_x_axis(x_axis(w))
        .with_y_axis(y_axis())
        .build()
        .unwrap();
    chart(&c, &ChartConfig::default(), w)
}

fn error_bars(w: &Window, x_error: Option<f32>) -> Outcome {
    let mut data = ErrorBarData::<64>::new();
    for p in w.points() {
        let mut error = ErrorValue::symmetric(1.0);
        if let Some(e) = x_error {
            error = error.with_x(e);
        }
        data.push(ErrorPoint::new(p, error)).unwrap();
    }
    let renderer = ErrorBarRenderer::<Rgb565>::new();
    picture(|frame| renderer.draw(&data, screen(), frame))
}

fn error_y(w: &Window) -> Outcome {
    error_bars(w, None)
}

/// x error of half a sample spacing on each side.
fn error_xy(w: &Window) -> Outcome {
    error_bars(w, Some((0.5 * w.step.unit()) as f32))
}

fn viewport(w: &Window) -> DataViewport {
    let (min, max) = w.x_range();
    DataViewport::new(FloatBounds {
        min_x: min,
        max_x: max,
        min_y: 0.0,
        max_y: 8.0,
    })
}

/// `find_nearest_point` for touches all over the plot.
fn touches(w: &Window, viewport: &DataViewport) -> Vec<i64> {
    let series = w.series();
    let mut found = Vec::new();
    for x in (0..WIDTH as i32).step_by(2) {
        for y in (0..HEIGHT as i32).step_by(9) {
            let hit = find_nearest_point(&series, viewport, screen(), Point::new(x, y), 6);
            found.push(hit.map_or(-1, |h| {
                h.point_index as i64 * 1_000_000
                    + i64::from(h.screen_point.x) * 1000
                    + i64::from(h.screen_point.y)
            }));
        }
    }
    found
}

fn hit_test(w: &Window) -> Outcome {
    Outcome::Values(touches(w, &viewport(w)))
}

/// Zoom 4x about the middle of the plot, drag 10 pixels, then hit-test.
fn zoom_pan(w: &Window) -> Outcome {
    let mut viewport = viewport(w);
    viewport.zoom_at_screen(4.0, Point::new(64, 32), screen());
    viewport.pan_screen(-10, 0, screen());
    Outcome::Values(touches(w, &viewport))
}

/// `screen_to_data` for every column: 1 where the x it returns is more than
/// half a pixel away from the x of that column, else 0.
fn screen_to_data(w: &Window) -> Outcome {
    let viewport = viewport(w);
    let unit = w.step.unit();
    let pixel = (N - 1) as f64 / (WIDTH - 1) as f64;
    Outcome::Values(
        (0..WIDTH as i32)
            .map(|column| {
                let data = viewport.screen_to_data(Point::new(column, 32), screen());
                let want = (w.first as f64 + f64::from(column) * pixel) * unit;
                i64::from((f64::from(data.x) - want).abs() > 0.5 * pixel * unit * 1.0001)
            })
            .collect(),
    )
}

/// The major ticks of the x axis and their labels: the values relative to the
/// first sample, and whether each label is the whole number of its value.
fn tick_labels(w: &Window) -> Outcome {
    let (min, max) = w.x_range();
    let ticks = LinearTickGenerator::new(5).generate_ticks(min, max, 20);
    let unit = w.step.unit();
    let mut values = Vec::new();
    for tick in ticks.iter().filter(|t| t.is_major) {
        let sample = (f64::from(tick.value) / unit).round() as i64;
        values.push(sample - w.first as i64);
        // The exact x of that sample, shown as a whole number.
        let want = match w.step {
            Step::Whole => sample.to_string(),
            Step::Tenth => (sample / 10).to_string(),
        };
        values.push(i64::from(
            tick.label.as_ref().map(|l| l.as_str()) == Some(want.as_str()),
        ));
    }
    Outcome::Values(values)
}

type Case = (&'static str, fn(&Window) -> Outcome);

const CASES: [Case; 15] = [
    ("line", line),
    ("line_axes_grid", line_axes),
    ("tick_labels", tick_labels),
    ("smooth_line", smooth_line),
    ("curve_cubic", curve_cubic),
    ("curve_catmull_rom", curve_catmull),
    ("curve_bezier", curve_bezier),
    ("curve_linear", curve_linear),
    ("scatter", scatter),
    ("scatter_axes", scatter_axes),
    ("error_bars_y", error_y),
    ("error_bars_xy", error_xy),
    ("hit_test", hit_test),
    ("zoom_pan_hit_test", zoom_pan),
    ("screen_to_data", screen_to_data),
];

/// The right outcome of every window, taken at small x.
struct Search {
    case: fn(&Window) -> Outcome,
    step: Step,
    right: Vec<Outcome>,
}

impl Search {
    fn new(case: fn(&Window) -> Outcome, step: Step) -> Self {
        let right = (0..CYCLE)
            .map(|first| case(&Window { first, step }))
            .collect();
        Self { case, step, right }
    }

    /// Differences of the window whose newest sample is `end`.
    fn differing(&self, end: u64) -> usize {
        let first = end + 1 - N;
        let window = Window {
            first,
            step: self.step,
        };
        (self.case)(&window).differing(&self.right[(first % CYCLE) as usize])
    }

    fn first_wrong_in(&self, mut ends: core::ops::Range<u64>) -> Option<u64> {
        ends.find(|&end| self.differing(end) != 0)
    }

    /// The newest sample of the first wrong window, and how it was found.
    fn first_wrong(&self) -> Option<(u64, &'static str)> {
        if let Some(end) = self.first_wrong_in(N - 1..SCAN) {
            return Some((end, "every-window"));
        }
        let block = |at: u64| self.first_wrong_in(at..at + CYCLE);
        let mut good = SCAN - CYCLE;
        let mut bad = (19..=40).map(|k| 1u64 << k).find(|&at| {
            let wrong = block(at).is_some();
            if !wrong {
                good = at;
            }
            wrong
        })?;
        while bad - good > CYCLE {
            let middle = good + (bad - good) / 2;
            if block(middle).is_some() {
                bad = middle;
            } else {
                good = middle;
            }
        }
        let from = bad.saturating_sub(BACK).max(SCAN);
        self.first_wrong_in(from..bad + CYCLE)
            .map(|end| (end, "bisection"))
    }
}

fn measure(name: &str, case: fn(&Window) -> Outcome, step: Step) {
    let search = Search::new(case, step);
    let Some((first, how)) = search.first_wrong() else {
        println!("LIMIT {name} {} none", step.name());
        return;
    };
    let (mut wrong, mut worst) = (0, 0);
    for end in first..first + 1000 {
        let d = search.differing(end);
        wrong += usize::from(d != 0);
        worst = worst.max(d);
    }
    println!(
        "LIMIT {name} {} last={} first={first} differing={} wrong_of_next_1000={wrong} worst={worst} search={how}",
        step.name(),
        first - 1,
        search.differing(first),
    );
}

/// Charts that are expected not to read x at all: the same y values with x far
/// away, huge, all equal or falling must give the picture of x = 0, 1, 2, ...
fn independent_of_x() {
    fn series(y_from: u64, x: impl Fn(u64) -> f32) -> StaticDataSeries<Point2D, 256> {
        let mut series = StaticDataSeries::new();
        for j in 0..16 {
            series.push(Point2D::new(x(j), y_of(y_from + j))).unwrap();
        }
        series
    }
    type Draw = fn(&StaticDataSeries<Point2D, 256>) -> Outcome;
    fn bar(orientation: BarOrientation, data: &StaticDataSeries<Point2D, 256>) -> Outcome {
        let c: BarChart<Rgb565> = BarChart::builder()
            .orientation(orientation)
            .bar_width(BarWidth::Fixed(3))
            .colors(&[Rgb565::YELLOW])
            .build()
            .unwrap();
        picture(|f| c.draw(data, &ChartConfig::default(), screen(), f))
    }
    fn stacked(
        data: &StaticDataSeries<Point2D, 256>,
        draw: impl FnOnce(&StackedData<Point2D, 256>, &mut Frame) -> ChartResult<()>,
    ) -> Outcome {
        let mut layers = StackedData::new();
        layers.add_layer(data.clone(), "a", Rgb565::RED).unwrap();
        layers.add_layer(data.clone(), "b", Rgb565::GREEN).unwrap();
        picture(|f| draw(&layers, f))
    }
    let charts: [(&str, Draw); 6] = [
        ("bar_vertical", |d| bar(BarOrientation::Vertical, d)),
        ("bar_horizontal", |d| bar(BarOrientation::Horizontal, d)),
        ("stacked_bar", |d| {
            stacked(d, |layers, f| {
                AnimatedStackedBarChart::<Rgb565>::new().draw(
                    layers,
                    &ChartConfig::default(),
                    screen(),
                    f,
                )
            })
        }),
        ("stacked_line", |d| {
            stacked(d, |layers, f| {
                AnimatedStackedLineChart::<Rgb565>::new().draw(
                    layers,
                    &ChartConfig::default(),
                    screen(),
                    f,
                )
            })
        }),
        ("pie", |d| {
            let c = PieChart::<Rgb565>::new(Point::new(64, 32), 28);
            picture(|f| c.draw(d, &ChartConfig::default(), screen(), f))
        }),
        ("gauge", |d| {
            let c: GaugeChart<Rgb565> = GaugeChart::builder()
                .value_range(0.0, 8.0)
                .radius(24)
                .build()
                .unwrap();
            // A gauge shows one value: the first point's y.
            let mut one = StaticDataSeries::<Point2D, 1>::new();
            one.push(d.as_slice()[0]).unwrap();
            picture(|f| c.draw(&one, &ChartConfig::default(), screen(), f))
        }),
    ];
    let far: [f32; 9] = [
        32_768.0,
        134_219.0,
        16_777_216.0,
        2_147_483_648.0,
        4_294_967_296.0,
        1.0e12,
        1.8e19,
        1.0e38,
        -1.0e38,
    ];
    for (name, draw) in charts {
        let mut windows = 0;
        let mut wrong = 0;
        let mut lit = 0;
        // From 1: the gauge's one value and the pie are not all zero.
        for y_from in 1..17 {
            let right = draw(&series(y_from, |j| j as f32));
            if let Outcome::Picture(frame) = &right {
                lit = lit.max(frame.0.iter().filter(|&&p| p != 0).count());
            }
            let mut check = |x: &dyn Fn(u64) -> f32| {
                windows += 1;
                wrong += usize::from(draw(&series(y_from, x)) != right);
            };
            for x0 in far {
                check(&|j| x0 + j as f32); // far away, possibly all equal
                check(&|j| x0 * (1.0 - j as f32 * 0.01)); // far apart
                check(&|j| (x0 + j as f32) * 0.1);
            }
            check(&|_| 0.0);
            check(&|j| 100.0 - j as f32);
        }
        assert!(lit > 0, "{name} drew nothing");
        println!("NO_X {name} windows={windows} differing={wrong}");
    }
}

fn main() {
    println!(
        "BACKEND number={} provider={}",
        core::any::type_name::<Number>(),
        core::any::type_name_of_val(&Math::backend())
    );
    let only: Vec<String> = std::env::args().skip(1).collect();
    for (name, case) in CASES {
        if !only.is_empty() && !only.iter().any(|o| o == name) {
            continue;
        }
        for step in [Step::Whole, Step::Tenth] {
            if std::env::var("LARGE_X_STEP").is_ok_and(|s| s != step.name()) {
                continue;
            }
            measure(name, case, step);
        }
    }
    if only.is_empty() || only.iter().any(|o| o == "no_x") {
        independent_of_x();
    }
}
