//! A point with a NaN or infinite coordinate is a gap in a `CurveChart`: each
//! run of finite points is interpolated on its own, so the gap hides nothing
//! else. A gap has no marker, no segment and no fill, and does not count for
//! the automatic range.
//!
//! No golden hashes: the expected picture is put together from curve charts of
//! finite data, one for each run of finite points, drawn over each other with
//! the range fixed by invisible axes.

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
        traits::{Chart, ChartConfig, Margins},
        CurveChart, CurveChartBuilder, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::{ChartError, DataError},
    math::interpolation::{CurveInterpolator, InterpolationConfig, InterpolationType},
};
use embedded_graphics::{
    pixelcolor::Rgb565, prelude::*, primitives::PrimitiveStyle, primitives::Rectangle,
};

/// The display is larger than the viewport, to see pixels outside it.
const W: usize = 160;
const H: usize = 96;
const VIEWPORT: Rectangle = Rectangle::new(Point::new(16, 16), Size::new(128, 64));
const MARGIN: i32 = 10;
const SUBDIVISIONS: u32 = 8;

const OUTSIDE: Rgb565 = Rgb565::new(1, 2, 3);
const BACKGROUND: Rgb565 = Rgb565::WHITE;
const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const FILL: Rgb565 = Rgb565::new(0, 0, 31);
const MARKER: Rgb565 = Rgb565::new(0, 63, 0);

const NAN: f32 = f32::NAN;
const INF: f32 = f32::INFINITY;

const TYPES: [InterpolationType; 4] = [
    InterpolationType::Linear,
    InterpolationType::CubicSpline,
    InterpolationType::CatmullRom,
    InterpolationType::Bezier,
];

type Data = Vec<(f32, f32)>;
type Builder = CurveChartBuilder<Rgb565>;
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
    /// Whether column `x` of the viewport is drawn on.
    fn coloured(&self, x: i32) -> bool {
        VIEWPORT.rows().any(|y| self.at(x, y) != BACKGROUND)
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

fn modes() -> Vec<Mode> {
    vec![
        ("plain", plain),
        ("filled", filled),
        ("marked", marked),
        ("filled marked", |b| marked(filled(b))),
    ]
}

/// A chart to draw: its type and style, whether it is closed, and whether it
/// is anti-aliased.
#[derive(Clone, Copy)]
struct Setup {
    kind: InterpolationType,
    mode: Mode,
    closed: bool,
    anti_alias: bool,
}

impl Setup {
    fn new(kind: InterpolationType, mode: Mode) -> Self {
        Self {
            kind,
            mode,
            closed: false,
            anti_alias: false,
        }
    }

    fn builder(&self) -> Builder {
        (self.mode.1)(CurveChart::builder())
            .line_color(LINE)
            .interpolation_type(self.kind)
            .subdivisions(SUBDIVISIONS)
            .closed(self.closed)
    }

    fn name(&self) -> String {
        format!(
            "{:?} {} closed={} aa={}",
            self.kind, self.mode.0, self.closed, self.anti_alias
        )
    }

    fn draw(
        &self,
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
        #[allow(unused_mut)]
        let mut chart = builder.build().unwrap();
        #[cfg(feature = "anti-aliasing")]
        if self.anti_alias {
            let mut style = chart.style().clone();
            style.anti_alias = Some(embedded_charts::render::aa::AntiAlias::over(BACKGROUND));
            chart.set_style(style);
        }
        chart.draw(&series, &config, VIEWPORT, fb)
    }

    fn render(&self, data: &[(f32, f32)]) -> Fb {
        let mut fb = Fb::new();
        self.draw(self.builder(), data, Some(BACKGROUND), &mut fb)
            .unwrap();
        fb
    }
}

fn is_finite(p: &(f32, f32)) -> bool {
    p.0.is_finite() && p.1.is_finite()
}

fn runs(data: &[(f32, f32)]) -> impl Iterator<Item = &[(f32, f32)]> {
    data.split(|p| !is_finite(p)).filter(|run| !run.is_empty())
}

/// The x and y range of the curves through the runs of `data`.
fn ranges(kind: InterpolationType, data: &[(f32, f32)]) -> [(f32, f32); 2] {
    let config = InterpolationConfig::new(kind).with_subdivisions(SUBDIVISIONS);
    let mut ranges = [(f32::MAX, f32::MIN); 2];
    for run in runs(data) {
        let points: Vec<Point2D> = run.iter().map(|&(x, y)| Point2D::new(x, y)).collect();
        let curve = match points.len() {
            1 => points,
            _ => CurveInterpolator::interpolate(&points, &config)
                .unwrap()
                .to_vec(),
        };
        for p in curve {
            for (range, v) in ranges.iter_mut().zip([p.x, p.y]) {
                *range = (range.0.min(v), range.1.max(v));
            }
        }
    }
    ranges
}

/// `builder` with fixed ranges and axes that draw nothing.
fn with_range(builder: Builder, [(x0, x1), (y0, y1)]: [(f32, f32); 2]) -> Builder {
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

/// The runs of finite points of `data`, each drawn as an open chart of its own.
fn expected(setup: Setup, data: &[(f32, f32)]) -> Fb {
    let ranges = ranges(setup.kind, data);
    let open = Setup {
        closed: false,
        ..setup
    };
    let mut fb = Fb::new();
    VIEWPORT
        .into_styled(PrimitiveStyle::with_fill(BACKGROUND))
        .draw(&mut fb)
        .unwrap();
    for run in runs(data) {
        // A chart of one point draws a dot, but a lone point between gaps has
        // only its marker: a second point that is a gap keeps it that way.
        let mut run = run.to_vec();
        if run.len() == 1 {
            run.push((NAN, NAN));
        }
        open.draw(with_range(open.builder(), ranges), &run, None, &mut fb)
            .unwrap();
    }
    fb
}

/// Screen column of `x`.
fn column(data: &[(f32, f32)], x: f32) -> i32 {
    let (lo, hi) = ranges(InterpolationType::Linear, data)[0];
    let width = VIEWPORT.size.width as i32 - 2 * MARGIN - 1;
    VIEWPORT.top_left.x + MARGIN + ((x - lo) / (hi - lo) * width as f32) as i32
}

/// With x rising: every column between neighbouring finite points is drawn,
/// and the columns across a gap are empty. Columns near the points do not
/// count. `None` if so.
fn wrong_segment(fb: &Fb, data: &[(f32, f32)]) -> Option<String> {
    let finite: Vec<usize> = (0..data.len()).filter(|&i| is_finite(&data[i])).collect();
    finite.windows(2).find_map(|w| {
        let (from, to) = (column(data, data[w[0]].0), column(data, data[w[1]].0));
        let drawn = (from + 4..=to - 4).filter(|&x| fb.coloured(x)).count();
        let want = if w[1] == w[0] + 1 {
            (to - from - 7) as usize
        } else {
            0
        };
        (drawn != want).then(|| format!("{}-{}: {drawn} columns, not {want}", w[0], w[1]))
    })
}

fn problem(setup: Setup, data: &[(f32, f32)]) -> Option<String> {
    let name = setup.name();
    let mut fb = Fb::new();
    if let Err(error) = setup.draw(setup.builder(), data, Some(BACKGROUND), &mut fb) {
        return Some(format!("{name} {data:?}: {error:?}"));
    }
    if fb.touched_outside_viewport() {
        return Some(format!("{name} {data:?}: drawn outside the viewport"));
    }
    if let Some(wrong) = wrong_segment(&fb, data) {
        return Some(format!("{name} {data:?}: segment {wrong}"));
    }
    let diff = fb.diff(&expected(setup, data));
    (diff > 0).then(|| format!("{name} {data:?}: {diff} pixels differ"))
}

fn check_setups(setups: impl Iterator<Item = Setup>, cases: &[Data]) {
    let problems: Vec<String> = setups
        .flat_map(|setup| cases.iter().filter_map(move |d| problem(setup, d)))
        .collect();
    assert!(
        problems.is_empty(),
        "{} wrong pictures, the first:\n{}",
        problems.len(),
        problems[..problems.len().min(20)].join("\n")
    );
}

fn setups(kind: InterpolationType) -> impl Iterator<Item = Setup> {
    modes().into_iter().map(move |mode| Setup::new(kind, mode))
}

/// The y values at x = 0, 1, 2, ...
fn ys(values: &[f32]) -> Data {
    let points = values.iter().enumerate();
    points.map(|(i, &y)| (i as f32, y)).collect()
}

const VALID: [f32; 6] = [10.0, 30.0, 25.0, 20.0, 40.0, 15.0];

/// `VALID` with one bad value at the first, a middle and the last point, in x
/// (`coordinate` 0) or y (1).
fn one_bad(coordinate: usize) -> Vec<Data> {
    let mut cases = Vec::new();
    for value in [NAN, INF, -INF] {
        for index in [0, 2, 5] {
            let mut data = ys(&VALID);
            if coordinate == 0 {
                data[index].0 = value;
            } else {
                data[index].1 = value;
            }
            cases.push(data);
        }
    }
    cases
}

fn several_gap_cases() -> [Data; 3] {
    [
        // Two gaps next to each other, and runs of three and two points.
        ys(&[10.0, 30.0, 5.0, NAN, INF, 20.0, 40.0]),
        // Gaps at both ends.
        ys(&[-INF, 10.0, 30.0, 20.0, 40.0, NAN]),
        // Runs of one point, at the start, in the middle and at the end.
        ys(&[10.0, NAN, 30.0, INF, 20.0, 40.0, NAN, 15.0]),
    ]
}

#[test]
fn bad_y_linear() {
    check_setups(setups(InterpolationType::Linear), &one_bad(1));
}

#[test]
fn bad_y_cubic_spline() {
    check_setups(setups(InterpolationType::CubicSpline), &one_bad(1));
}

#[test]
fn bad_y_catmull_rom() {
    check_setups(setups(InterpolationType::CatmullRom), &one_bad(1));
}

#[test]
fn bad_y_bezier() {
    check_setups(setups(InterpolationType::Bezier), &one_bad(1));
}

#[test]
fn bad_x_linear() {
    check_setups(setups(InterpolationType::Linear), &one_bad(0));
}

#[test]
fn bad_x_cubic_spline() {
    check_setups(setups(InterpolationType::CubicSpline), &one_bad(0));
}

#[test]
fn bad_x_catmull_rom() {
    check_setups(setups(InterpolationType::CatmullRom), &one_bad(0));
}

#[test]
fn bad_x_bezier() {
    check_setups(setups(InterpolationType::Bezier), &one_bad(0));
}

#[test]
fn several_gaps() {
    check_setups(TYPES.into_iter().flat_map(setups), &several_gap_cases());
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn gaps_in_anti_aliased_curves() {
    let mut cases = several_gap_cases().to_vec();
    cases.extend(one_bad(0));
    cases.extend(one_bad(1));
    let setups = TYPES.into_iter().flat_map(setups).map(|setup| Setup {
        anti_alias: true,
        ..setup
    });
    check_setups(setups, &cases);
}

/// A closed curve with a gap is not closed: its runs are drawn as open ones.
#[test]
fn a_closed_curve_with_a_gap_is_open() {
    let mut cases = several_gap_cases().to_vec();
    cases.extend(one_bad(0));
    cases.extend(one_bad(1));
    let setups = TYPES.into_iter().flat_map(setups).map(|setup| Setup {
        closed: true,
        ..setup
    });
    check_setups(setups, &cases);
}

#[test]
fn a_point_between_two_gaps_has_only_a_marker() {
    for kind in TYPES {
        let data = ys(&[NAN, 30.0, NAN]);
        let fb = Setup::new(kind, ("filled", filled)).render(&data);
        assert_eq!(fb.count(LINE) + fb.count(FILL), 0, "{kind:?}");
        let fb = Setup::new(kind, ("marked", |b| marked(filled(b)))).render(&data);
        assert_eq!(fb.count(LINE) + fb.count(FILL), 0, "{kind:?}");
        assert_eq!(fb.count(MARKER), 25, "{kind:?}");
        // Also with the gap on one side only: no dot.
        for data in [ys(&[NAN, 30.0]), ys(&[30.0, NAN])] {
            let fb = Setup::new(kind, ("plain", plain)).render(&data);
            assert_eq!(fb.count(LINE), 0, "{kind:?} {data:?}");
        }
    }
}

/// The error is the one of `LineChart`, and nothing is drawn.
#[test]
fn no_finite_point_is_an_error() {
    for setup in TYPES.into_iter().flat_map(setups) {
        for bad in [
            ys(&[NAN; 4]),
            ys(&[INF; 4]),
            ys(&[NAN, INF, -INF]),
            ys(&[-INF, NAN]),
            ys(&[NAN]),
        ] {
            for closed in [false, true] {
                let setup = Setup { closed, ..setup };
                let mut fb = Fb::new();
                let result = setup.draw(setup.builder(), &bad, Some(BACKGROUND), &mut fb);
                let want = ChartError::DataError(DataError::InsufficientData);
                assert_eq!(result, Err(want), "{} {bad:?}", setup.name());
                assert_eq!(fb.diff(&Fb::new()), 0, "{} {bad:?}", setup.name());
            }
        }
    }
}

/// The limit counts the points of the series as if all of them were finite, so
/// it does not depend on where the gaps are or how many there are.
#[test]
fn the_point_limit_does_not_depend_on_gaps() {
    // At 8 subdivisions: 32 points for an open curve, 31 for a closed one.
    for (closed, most) in [(false, 32), (true, 31)] {
        for kind in TYPES {
            let setup = Setup {
                closed,
                ..Setup::new(kind, ("plain", plain))
            };
            for gap_every in [2, 9, usize::MAX] {
                let data = |n: usize| -> Data {
                    let y = |i: usize| {
                        if i % gap_every == 1 {
                            NAN
                        } else {
                            (i % 7) as f32
                        }
                    };
                    (0..n).map(|i| (i as f32, y(i))).collect()
                };
                let result = |n| {
                    let mut fb = Fb::new();
                    let result = setup.draw(setup.builder(), &data(n), Some(BACKGROUND), &mut fb);
                    (result, fb.diff(&Fb::new()) > 0)
                };
                assert_eq!(result(most), (Ok(()), true), "{kind:?} {gap_every}");
                assert_eq!(
                    result(most + 1),
                    (Err(ChartError::MemoryFull), false),
                    "{kind:?} {gap_every}"
                );
            }
        }
    }
}
