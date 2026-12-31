//! A point with a NaN or infinite coordinate is a gap in a `LineChart`: it
//! has no marker, no segment and no fill, it does not count for the
//! automatic range, and everything else is drawn as if it were not there.
//!
//! No golden hashes: the expected picture is put together from charts of
//! finite data, one for each run of finite points, drawn over each other
//! with the range fixed by invisible axes.

#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use embedded_charts::{
    axes::{AxisOrientation, AxisPosition, LinearAxis},
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        LineChart, LineChartBuilder, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::{ChartError, DataError},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// The display is larger than the viewport, to see pixels outside it.
const W: usize = 160;
const H: usize = 96;
const VIEWPORT: Rectangle = Rectangle::new(Point::new(16, 16), Size::new(128, 64));
const MARGIN: i32 = 10;

const OUTSIDE: Rgb565 = Rgb565::new(1, 2, 3);
const BACKGROUND: Rgb565 = Rgb565::WHITE;
const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const FILL: Rgb565 = Rgb565::new(0, 0, 31);
const MARKER: Rgb565 = Rgb565::new(0, 63, 0);

const NAN: f32 = f32::NAN;
const INF: f32 = f32::INFINITY;

type Data = Vec<(f32, f32)>;
type Builder = LineChartBuilder<Rgb565>;
type Mode = (&'static str, fn(Builder) -> Builder);

#[derive(Clone)]
struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Fb(vec![OUTSIDE; W * H])
    }
    fn at(&self, x: i32, y: i32) -> Rgb565 {
        self.0[y as usize * W + x as usize]
    }
    /// Number of pixels of column `x` of the viewport that are drawn on.
    fn coloured(&self, x: i32) -> usize {
        let rows = VIEWPORT.rows();
        rows.filter(|&y| self.at(x, y) != BACKGROUND).count()
    }
    /// Number of pixels that differ; keeps failure messages short.
    fn diff(&self, other: &Fb) -> usize {
        self.0.iter().zip(&other.0).filter(|(a, b)| a != b).count()
    }
    fn count(&self, colour: Rgb565) -> usize {
        self.0.iter().filter(|&&c| c == colour).count()
    }
    fn touched_outside_viewport(&self) -> bool {
        (0..W * H).any(|i| {
            let p = Point::new((i % W) as i32, (i / W) as i32);
            !VIEWPORT.contains(p) && self.0[i] != OUTSIDE
        })
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.0[p.y as usize * W + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

fn plain(b: Builder) -> Builder {
    b
}
fn smooth(b: Builder) -> Builder {
    b.smooth(true)
}
fn filled(b: Builder) -> Builder {
    b.fill_area(FILL)
}
fn marked(b: Builder) -> Builder {
    b.with_markers(MarkerStyle {
        shape: MarkerShape::Square,
        size: 5,
        color: MARKER,
        visible: true,
    })
}

#[cfg(feature = "anti-aliasing")]
fn anti_aliased(b: Builder) -> Builder {
    b.anti_alias(BACKGROUND)
}

fn modes() -> Vec<Mode> {
    #[allow(unused_mut)]
    let mut modes: Vec<Mode> = vec![
        ("plain", plain),
        ("smooth", smooth),
        ("filled", filled),
        ("marked", marked),
        ("smooth filled", |b| filled(smooth(b))),
        ("smooth marked", |b| marked(smooth(b))),
        ("filled marked", |b| marked(filled(b))),
    ];
    #[cfg(feature = "anti-aliasing")]
    {
        modes.push(("anti-aliased", anti_aliased));
        modes.push(("smooth anti-aliased", |b| anti_aliased(smooth(b))));
        modes.push(("anti-aliased filled marked", |b| {
            anti_aliased(marked(filled(b)))
        }));
        modes.push(("smooth anti-aliased filled marked", |b| {
            anti_aliased(marked(filled(smooth(b))))
        }));
    }
    modes
}

fn draw(
    builder: Builder,
    data: &[(f32, f32)],
    background: Option<Rgb565>,
    fb: &mut Fb,
) -> Result<(), ChartError> {
    let mut series = StaticDataSeries::new();
    for &(x, y) in data {
        series.push(Point2D::new(x, y)).unwrap();
    }
    let config = ChartConfig {
        background_color: background,
        margins: Margins::all(MARGIN as u32),
        ..Default::default()
    };
    let chart = builder.line_color(LINE).build().unwrap();
    chart.draw(&series, &config, VIEWPORT, fb)
}

fn render(builder: Builder, data: &[(f32, f32)]) -> Fb {
    let mut fb = Fb::new();
    draw(builder, data, Some(BACKGROUND), &mut fb).unwrap();
    fb
}

fn is_finite(p: &(f32, f32)) -> bool {
    p.0.is_finite() && p.1.is_finite()
}

/// Smallest and largest of the finite points' `coordinate`.
fn range(data: &[(f32, f32)], coordinate: fn(&(f32, f32)) -> f32) -> (f32, f32) {
    data.iter()
        .filter(|p| is_finite(p))
        .map(coordinate)
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

/// `builder` with fixed ranges and axes that draw nothing.
fn with_range(builder: Builder, (x0, x1): (f32, f32), (y0, y1): (f32, f32)) -> Builder {
    let hide = |axis: LinearAxis<f32, Rgb565>| {
        axis.show_line(false)
            .show_ticks(false)
            .show_labels(false)
            .show_grid(false)
    };
    let x = LinearAxis::new(x0, x1, AxisOrientation::Horizontal, AxisPosition::Bottom);
    let y = LinearAxis::new(y0, y1, AxisOrientation::Vertical, AxisPosition::Left);
    builder.with_x_axis(hide(x)).with_y_axis(hide(y))
}

/// The runs of finite points of `data`, each drawn as a chart of its own.
fn expected(mode: fn(Builder) -> Builder, data: &[(f32, f32)]) -> Fb {
    let (xs, ys) = (range(data, |p| p.0), range(data, |p| p.1));
    let mut fb = Fb::new();
    VIEWPORT
        .into_styled(embedded_graphics::primitives::PrimitiveStyle::with_fill(
            BACKGROUND,
        ))
        .draw(&mut fb)
        .unwrap();
    for run in data.split(|p| !is_finite(p)).filter(|run| !run.is_empty()) {
        let builder = with_range(mode(LineChart::builder()), xs, ys);
        // A chart of one point draws a dot, but a lone point between gaps has
        // only its marker: a second point that is a gap keeps it that way.
        let mut run = run.to_vec();
        if run.len() == 1 {
            run.push((f32::NAN, f32::NAN));
        }
        draw(builder, &run, None, &mut fb).unwrap();
    }
    fb
}

/// Screen column of `x`.
fn column(data: &[(f32, f32)], x: f32) -> i32 {
    let (lo, hi) = range(data, |p| p.0);
    let width = VIEWPORT.size.width as i32 - 2 * MARGIN - 1;
    VIEWPORT.top_left.x + MARGIN + ((x - lo) / (hi - lo) * width as f32) as i32
}

/// Every segment between neighbouring finite points is drawn in each of its
/// columns, and the columns between points with a gap in between are empty.
/// `None` if so. Columns near the points, where markers are, do not count.
fn wrong_segment(fb: &Fb, data: &[(f32, f32)]) -> Option<String> {
    let finite: Vec<usize> = (0..data.len()).filter(|&i| is_finite(&data[i])).collect();
    finite.windows(2).find_map(|w| {
        let (from, to) = (column(data, data[w[0]].0), column(data, data[w[1]].0));
        let drawn = (from + 4..=to - 4).filter(|&x| fb.coloured(x) > 0).count();
        let want = if w[1] == w[0] + 1 {
            (to - from - 7) as usize
        } else {
            0
        };
        (drawn != want).then(|| format!("{}-{}: {drawn} columns, not {want}", w[0], w[1]))
    })
}

fn problem(name: &str, mode: fn(Builder) -> Builder, data: &[(f32, f32)]) -> Option<String> {
    let fb = render(mode(LineChart::builder()), data);
    if fb.touched_outside_viewport() {
        return Some(format!("{name} {data:?}: drawn outside the viewport"));
    }
    if let Some(wrong) = wrong_segment(&fb, data) {
        return Some(format!("{name} {data:?}: segment {wrong}"));
    }
    let diff = fb.diff(&expected(mode, data));
    (diff > 0).then(|| format!("{name} {data:?}: {diff} pixels differ"))
}

fn check(cases: &[Data]) {
    let problems: Vec<String> = modes()
        .into_iter()
        .flat_map(|(name, mode)| cases.iter().filter_map(move |d| problem(name, mode, d)))
        .collect();
    assert!(
        problems.is_empty(),
        "{} wrong pictures:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// The y values at x = 0, 1, 2, ...
fn ys(values: &[f32]) -> Data {
    let points = values.iter().enumerate();
    points.map(|(i, &y)| (i as f32, y)).collect()
}

const VALID: [f32; 6] = [10.0, 30.0, 25.0, 20.0, 40.0, 15.0];

/// `VALID` with the point at `index` replaced by `change`.
fn with_bad(index: usize, change: impl Fn(&mut (f32, f32))) -> Data {
    let mut data = ys(&VALID);
    change(&mut data[index]);
    data
}

#[test]
fn reproduction() {
    let data = ys(&[10.0, 30.0, NAN, 20.0, 40.0, 15.0]);
    check(&[data]);
}

#[test]
fn bad_y_at_the_first_a_middle_and_the_last_point() {
    let mut cases = Vec::new();
    for value in [NAN, INF, -INF] {
        for index in [0, 2, 5] {
            cases.push(with_bad(index, |p| p.1 = value));
        }
    }
    check(&cases);
}

#[test]
fn bad_x_at_the_first_a_middle_and_the_last_point() {
    let mut cases = Vec::new();
    for value in [NAN, INF, -INF] {
        for index in [0, 2, 5] {
            cases.push(with_bad(index, |p| p.0 = value));
        }
    }
    check(&cases);
}

#[test]
fn several_gaps() {
    check(&[
        // Two gaps next to each other, and runs of three and two points.
        ys(&[10.0, 30.0, 5.0, NAN, INF, 20.0, 40.0]),
        // Gaps at both ends.
        ys(&[-INF, 10.0, 30.0, 20.0, 40.0, NAN]),
        // Runs of one point, at the start, in the middle and at the end.
        ys(&[10.0, NAN, 30.0, INF, 20.0, 40.0, NAN, 15.0]),
    ]);
}

#[test]
fn an_infinite_value_does_not_flatten_the_others() {
    let data = vec![(0.0, 0.0), (3.0, 10.0), (5.0, INF), (7.0, 5.0), (10.0, 0.0)];
    let fb = render(LineChart::builder(), &data);
    // Point 1 is the highest finite one: at the top of the plot.
    let top = VIEWPORT.top_left.y + MARGIN;
    assert_eq!(fb.at(column(&data, 3.0), top), LINE);
    check(&[data]);
}

#[test]
fn a_point_between_two_gaps_has_only_a_marker() {
    let data = ys(&[NAN, 30.0, NAN]);
    let fb = render(filled(LineChart::builder()), &data);
    assert_eq!(fb.count(LINE) + fb.count(FILL), 0);
    let fb = render(marked(filled(LineChart::builder())), &data);
    assert_eq!(fb.count(LINE) + fb.count(FILL), 0);
    assert_eq!(fb.count(MARKER), 25);
}

/// Points inside fixed axis ranges are a gap too.
#[test]
fn gaps_with_fixed_axes() {
    for (name, mode) in modes() {
        for value in [NAN, INF, -INF] {
            let data = with_bad(2, |p| p.1 = value);
            let axes = with_range(mode(LineChart::builder()), (0.0, 5.0), (10.0, 40.0));
            let diff = render(axes, &data).diff(&expected(mode, &data));
            assert_eq!(diff, 0, "{name} {value}");
        }
    }
}

/// The fill of one run does not cover the line of another when x goes back.
#[test]
fn fills_are_below_the_lines_of_all_runs() {
    let low_then_high = [(0.0, 1.0), (10.0, 1.0), (5.0, NAN), (10.0, 9.0), (0.0, 9.0)];
    let data: Data = low_then_high.into_iter().chain([(0.0, 0.0)]).collect();
    let fb = render(filled(LineChart::builder()), &data);
    let bare = render(LineChart::builder(), &data);
    assert!(bare.count(LINE) > 200, "{}", bare.count(LINE));
    assert_eq!(fb.count(LINE), bare.count(LINE));
}

/// The limit on smoothed points counts all points of the series, wherever
/// the gaps are.
#[test]
fn smoothing_limit_does_not_depend_on_gaps() {
    let long = |n: usize| -> Data {
        let y = |i: usize| if i == 9 { NAN } else { (i % 7) as f32 };
        (0..n).map(|i| (i as f32, y(i))).collect()
    };
    let options = |b: Builder| smooth(b).smooth_subdivisions(5);
    let result = |n| {
        let builder = options(LineChart::builder());
        draw(builder, &long(n), Some(BACKGROUND), &mut Fb::new())
    };
    assert_eq!(result(52), Ok(()));
    assert_eq!(result(53), Err(ChartError::MemoryFull));
}

/// Without a finite point there is no range: the error is the one a series
/// of NaN always gave, and nothing is drawn.
#[test]
fn no_finite_point_is_an_error() {
    for (name, mode) in modes() {
        for bad in [
            ys(&[NAN; 4]),
            ys(&[INF; 4]),
            ys(&[NAN, INF, -INF]),
            ys(&[-INF]),
        ] {
            let mut fb = Fb::new();
            let result = draw(mode(LineChart::builder()), &bad, Some(BACKGROUND), &mut fb);
            let want = ChartError::DataError(DataError::InsufficientData);
            assert_eq!(result, Err(want), "{name} {bad:?}");
            assert_eq!(fb.diff(&Fb::new()), 0, "{name} {bad:?}");
        }
    }
}
