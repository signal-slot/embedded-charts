//! Data outside the fixed range of an axis is cut off at the plot area in a
//! `LineChart` and a `CurveChart`: nothing is painted over the margins, a line
//! that leaves the range ends at the edge with its slope unchanged, and a
//! point outside the range has no marker.
//!
//! No golden hashes: the pictures are compared with the exact geometry of the
//! line, computed here in `f64`.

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
        CurveChart, LineChart, LineChartStyle, MarkerShape, MarkerStyle,
    },
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::{CurveInterpolator, InterpolationConfig, InterpolationType},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// The display is larger than the viewport, to see pixels outside it.
const W: i32 = 160;
const H: i32 = 110;
const VIEWPORT: Rectangle = Rectangle::new(Point::new(12, 9), Size::new(130, 90));
/// Different on every side, so that a mixed-up edge shows.
const MARGINS: Margins = Margins::new(11, 17, 14, 23);

const BACKGROUND: Rgb565 = Rgb565::WHITE;
const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const FILL: Rgb565 = Rgb565::new(0, 0, 31);
const MARKER: Rgb565 = Rgb565::new(0, 63, 0);

const SUBDIVISIONS: u32 = 8;

type Data = [(f32, f32)];
type Range = Option<(f32, f32)>;

/// The fixed range of both axes in most tests.
const RANGE: Range = Some((0.0, 10.0));

const CASES: &[(&str, &Data)] = &[
    ("peak above", &[(0.0, 2.0), (4.0, 16.0), (10.0, 5.0)]),
    ("dip below", &[(0.0, 8.0), (5.0, -9.0), (10.0, 6.0)]),
    (
        "in from the left, out to the right",
        &[(-6.0, 1.0), (3.0, 6.0), (7.0, 4.0), (18.0, 9.0)],
    ),
    (
        "both ends outside",
        &[(-3.0, -4.0), (12.0, 15.0), (14.0, 3.0)],
    ),
    (
        "from below to above and back",
        &[(1.0, -20.0), (4.0, 30.0), (8.0, -15.0)],
    ),
    ("across one corner", &[(-2.0, 7.0), (3.0, 12.0)]),
    (
        "far away",
        &[(1.0, 5.0), (4.0, 1.0e6), (6.0, -1.0e6), (9.0, 5.0)],
    ),
    ("far to the side", &[(2.0, 3.0), (1.0e6, 6.0e5)]),
    (
        "limits are inside",
        &[(0.0, 0.0), (3.0, 10.0), (6.0, 13.0), (10.0, 10.0)],
    ),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Line,
    Curve,
}

const KINDS: [Kind; 2] = [Kind::Line, Kind::Curve];

#[derive(Clone, Copy, Debug, Default)]
struct Look {
    /// `smooth` of a line chart, Catmull-Rom instead of linear for a curve.
    smooth: bool,
    fill: bool,
    marked: bool,
    #[cfg(feature = "anti-aliasing")]
    anti_alias: bool,
}

/// Every combination.
fn looks() -> Vec<Look> {
    let bit = |i: u32, n: u32| i >> n & 1 == 1;
    let count = if cfg!(feature = "anti-aliasing") {
        16
    } else {
        8
    };
    (0..count)
        .map(|i| Look {
            smooth: bit(i, 0),
            fill: bit(i, 1),
            marked: bit(i, 2),
            #[cfg(feature = "anti-aliasing")]
            anti_alias: bit(i, 3),
        })
        .collect()
}

#[derive(Clone, PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
    fn at(&self, p: Point) -> Rgb565 {
        self.0[(p.y * W + p.x) as usize]
    }
    /// All pixels that are drawn on.
    fn drawn(&self) -> Vec<Point> {
        self.pixels(|c| c != BACKGROUND)
    }
    fn pixels(&self, wanted: impl Fn(Rgb565) -> bool) -> Vec<Point> {
        (0..W * H)
            .map(|i| Point::new(i % W, i / W))
            .filter(|&p| wanted(self.at(p)))
            .collect()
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
            if p.x >= 0 && p.y >= 0 && p.x < W && p.y < H {
                self.0[(p.y * W + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

fn points(data: &Data) -> Vec<Point2D> {
    data.iter().map(|&(x, y)| Point2D::new(x, y)).collect()
}

fn interpolation(look: Look) -> InterpolationConfig {
    let kind = if look.smooth {
        InterpolationType::CatmullRom
    } else {
        InterpolationType::Linear
    };
    let mut config = InterpolationConfig::default();
    config.interpolation_type = kind;
    config.subdivisions = SUBDIVISIONS;
    config
}

/// An axis that fixes the range and draws nothing.
fn axis((min, max): (f32, f32), orientation: AxisOrientation) -> LinearAxis<f32, Rgb565> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    LinearAxis::new(min, max, orientation, position)
        .show_line(false)
        .show_ticks(false)
        .show_labels(false)
        .show_grid(false)
}

fn draw(kind: Kind, look: Look, data: &Data, x: Range, y: Range) -> Fb {
    let style = LineChartStyle {
        line_color: LINE,
        line_width: 1,
        fill_area: look.fill,
        fill_color: look.fill.then_some(FILL),
        markers: look.marked.then_some(MarkerStyle {
            shape: MarkerShape::Square,
            size: 1,
            color: MARKER,
            visible: true,
        }),
        smooth: look.smooth,
        smooth_subdivisions: SUBDIVISIONS,
        #[cfg(feature = "anti-aliasing")]
        anti_alias: look
            .anti_alias
            .then(|| embedded_charts::render::aa::AntiAlias::over(BACKGROUND)),
    };
    let config = ChartConfig {
        margins: MARGINS,
        ..ChartConfig::default()
    };
    let mut series = StaticDataSeries::<Point2D, 256>::new();
    for p in points(data) {
        series.push(p).unwrap();
    }
    let mut fb = Fb(vec![BACKGROUND; (W * H) as usize]);

    macro_rules! draw {
        ($builder:expr) => {{
            let mut builder = $builder;
            if let Some(range) = x {
                builder = builder.with_x_axis(axis(range, AxisOrientation::Horizontal));
            }
            if let Some(range) = y {
                builder = builder.with_y_axis(axis(range, AxisOrientation::Vertical));
            }
            let mut chart = builder.build().unwrap();
            chart.set_style(style);
            (chart, &mut fb)
        }};
    }
    match kind {
        Kind::Line => {
            let (chart, fb) = draw!(LineChart::builder());
            chart.draw(&series, &config, VIEWPORT, fb).unwrap();
        }
        Kind::Curve => {
            let (mut chart, fb) = draw!(CurveChart::builder());
            chart.set_interpolation_config(interpolation(look));
            chart.draw(&series, &config, VIEWPORT, fb).unwrap();
        }
    }
    fb
}

fn plot() -> Rectangle {
    MARGINS.apply_to(VIEWPORT)
}

/// Position of a data point on the screen, not rounded.
fn exact(p: Point2D, (x0, x1): (f32, f32), (y0, y1): (f32, f32)) -> (f64, f64) {
    let plot = plot();
    let part = |v: f32, lo: f32, hi: f32| (v as f64 - lo as f64) / (hi as f64 - lo as f64);
    let bottom = plot.top_left.y as f64 + plot.size.height as f64 - 1.0;
    (
        plot.top_left.x as f64 + part(p.x, x0, x1) * (plot.size.width as f64 - 1.0),
        bottom - part(p.y, y0, y1) * (plot.size.height as f64 - 1.0),
    )
}

/// The exact line through `data`, as positions at most 0.2 pixels apart in
/// the plot area.
fn exact_line(look: Look, data: &Data, x: (f32, f32), y: (f32, f32)) -> Vec<(f64, f64)> {
    let line = CurveInterpolator::interpolate(&points(data), &interpolation(look)).unwrap();
    let corner = plot().bottom_right().unwrap();
    let low = [plot().top_left.x as f64, plot().top_left.y as f64];
    let high = [corner.x as f64, corner.y as f64];
    let mut positions = Vec::new();
    for ends in line.windows(2) {
        let (a, b) = (exact(ends[0], x, y), exact(ends[1], x, y));
        let (a, d) = ([a.0, a.1], [b.0 - a.0, b.1 - a.1]);
        // The part inside the plot area.
        let (mut from, mut to) = (0.0f64, 1.0f64);
        for i in 0..2 {
            if d[i] == 0.0 {
                if a[i] < low[i] || a[i] > high[i] {
                    to = -1.0;
                }
            } else {
                let (s, t) = ((low[i] - a[i]) / d[i], (high[i] - a[i]) / d[i]);
                from = from.max(s.min(t));
                to = to.min(s.max(t));
            }
        }
        // A segment that only touches the edge has no visible part.
        if from >= to {
            continue;
        }
        let steps = ((to - from) * d[0].hypot(d[1]) / 0.2).ceil().max(1.0) as u32;
        for step in 0..=steps {
            let t = from + (to - from) * f64::from(step) / f64::from(steps);
            positions.push((a[0] + t * d[0], a[1] + t * d[1]));
        }
    }
    positions
}

fn distance(p: Point, q: (f64, f64)) -> f64 {
    (p.x as f64 - q.0).hypot(p.y as f64 - q.1)
}

/// Runs `check` for every chart type, look and case; it returns what is wrong.
fn check_all(
    wanted: impl Fn(Look) -> bool,
    check: impl Fn(Kind, Look, &Data) -> Result<(), String>,
) {
    let mut problems = Vec::new();
    for kind in KINDS {
        for look in looks().into_iter().filter(|&look| wanted(look)) {
            for (name, data) in CASES {
                if let Err(problem) = check(kind, look, data) {
                    problems.push(format!("{kind:?} {look:?}, {name}: {problem}"));
                }
            }
        }
    }
    let shown = problems.iter().take(12).cloned().collect::<Vec<_>>();
    assert!(
        problems.is_empty(),
        "{} problems:\n{}",
        problems.len(),
        shown.join("\n")
    );
}

fn stays_in_plot(fb: &Fb) -> Result<(), String> {
    let drawn = fb.drawn();
    let outside = drawn.iter().filter(|&&p| !plot().contains(p)).count();
    match outside {
        0 => Ok(()),
        n => Err(format!("{n} pixels outside the plot area")),
    }
}

#[test]
fn nothing_is_drawn_outside_the_plot_area() {
    check_all(
        |_| true,
        |kind, look, data| stays_in_plot(&draw(kind, look, data, RANGE, RANGE)),
    );
}

/// The visible part of the line is the exact one, up to the edge: neither
/// bent towards it nor short of it.
#[test]
fn the_line_keeps_its_slope_up_to_the_edge() {
    let range = RANGE.unwrap();
    check_all(
        |look| !look.fill && !look.marked,
        |kind, look, data| {
            let drawn = draw(kind, look, data, RANGE, RANGE).drawn();
            let exact = exact_line(look, data, range, range);
            for &p in &drawn {
                if !exact.iter().any(|&q| distance(p, q) < 1.6) {
                    return Err(format!("{p} is not on the line"));
                }
            }
            for &q in &exact {
                if !drawn.iter().any(|&p| distance(p, q) < 1.6) {
                    return Err(format!("no line at {q:?}"));
                }
            }
            Ok(())
        },
    );
}

/// Each column is filled from the line, or from the top edge where the line is
/// above the plot area, down to the bottom edge.
#[test]
fn the_fill_follows_the_line_within_the_plot_area() {
    let range = RANGE.unwrap();
    let (top, bottom) = (plot().top_left.y, plot().bottom_right().unwrap().y);
    check_all(
        |look| look.fill && !look.marked,
        |kind, look, data| {
            let fb = draw(kind, look, data, RANGE, RANGE);
            let line = CurveInterpolator::interpolate(&points(data), &interpolation(look)).unwrap();
            let line: Vec<_> = line.iter().map(|&p| exact(p, range, range)).collect();
            // Rows of the line next to column `x`, within the rounding.
            let rows = |x: i32| {
                let (left, right) = (x as f64 - 1.6, x as f64 + 1.6);
                let mut rows: Option<(f64, f64)> = None;
                for ends in line.windows(2) {
                    let (a, b) = (ends[0], ends[1]);
                    let (from, to) = (left.max(a.0.min(b.0)), right.min(a.0.max(b.0)));
                    if from > to {
                        continue;
                    }
                    for x in [from, to] {
                        let ends = if a.0 == b.0 {
                            [a.1, b.1]
                        } else {
                            [a.1 + (x - a.0) / (b.0 - a.0) * (b.1 - a.1); 2]
                        };
                        for y in ends {
                            let (lo, hi) = rows.unwrap_or((y, y));
                            rows = Some((lo.min(y), hi.max(y)));
                        }
                    }
                }
                rows
            };
            for x in plot().columns() {
                let drawn = |y: i32| fb.at(Point::new(x, y)) != BACKGROUND;
                let Some((lo, hi)) = rows(x) else {
                    if (0..H).any(drawn) {
                        return Err(format!("column {x} is filled without a line over it"));
                    }
                    continue;
                };
                // The outermost columns may miss the line by the rounding.
                if rows(x - 2).is_none() || rows(x + 2).is_none() {
                    continue;
                }
                let on_plot = |y: f64| y.clamp(top as f64, bottom as f64);
                let first = (on_plot(lo) - 1.6).ceil() as i32;
                if let Some(y) = (0..first).find(|&y| drawn(y)) {
                    return Err(format!("({x}, {y}) is drawn above the line at {lo}"));
                }
                let filled = (on_plot(hi) + 1.6).floor().min(bottom as f64) as i32;
                if let Some(y) = (filled..=bottom).find(|&y| !drawn(y)) {
                    return Err(format!("({x}, {y}) is not filled, line at {hi}"));
                }
            }
            Ok(())
        },
    );
}

#[test]
fn only_points_in_the_range_have_a_marker() {
    let (lo, hi) = RANGE.unwrap();
    check_all(
        |look| look.marked,
        |kind, look, data| {
            let mut found = draw(kind, look, data, RANGE, RANGE).pixels(|c| c == MARKER);
            let inside = |v: f32| (lo..=hi).contains(&v);
            let mut expected: Vec<Point> = points(data)
                .into_iter()
                .filter(|p| inside(p.x) && inside(p.y))
                .map(|p| {
                    let (x, y) = exact(p, (lo, hi), (lo, hi));
                    Point::new((x + 1e-3).floor() as i32, (y - 1e-3).ceil() as i32)
                })
                .collect();
            found.sort_by_key(|p| (p.x, p.y));
            expected.sort_by_key(|p| (p.x, p.y));
            (found == expected)
                .then_some(())
                .ok_or(format!("markers at {found:?}, not {expected:?}"))
        },
    );
}

/// A coordinate without an axis is scaled to all data, so only the other one
/// is cut.
#[test]
fn one_fixed_axis_cuts_only_its_own_coordinate() {
    let data: &Data = &[(0.0, 1.0), (4.0, 9.0), (8.0, 3.0), (12.0, 6.0)];
    for kind in KINDS {
        for look in looks().into_iter().filter(|look| !look.smooth) {
            let x_only = draw(kind, look, data, Some((2.0, 9.0)), None);
            assert_eq!(stays_in_plot(&x_only), Ok(()), "x, {kind:?} {look:?}");
            assert!(
                x_only == draw(kind, look, data, Some((2.0, 9.0)), Some((1.0, 9.0))),
                "x, {kind:?} {look:?}"
            );
            let y_only = draw(kind, look, data, None, Some((2.0, 7.0)));
            assert_eq!(stays_in_plot(&y_only), Ok(()), "y, {kind:?} {look:?}");
            assert!(
                y_only == draw(kind, look, data, Some((0.0, 12.0)), Some((2.0, 7.0))),
                "y, {kind:?} {look:?}"
            );
        }
    }
}

/// A range that holds all data changes nothing.
#[test]
fn data_inside_the_range_is_drawn_as_without_one() {
    let data: &Data = &[(0.0, 1.0), (3.0, 10.0), (5.0, 4.0), (10.0, 0.0)];
    for kind in KINDS {
        for look in looks().into_iter().filter(|look| !look.smooth) {
            let fixed = draw(kind, look, data, RANGE, RANGE);
            let mut others = vec![(RANGE, None), (None, RANGE)];
            // A curve without any axis has other margins.
            if kind == Kind::Line {
                others.push((None, None));
            }
            for (x, y) in others {
                assert!(
                    fixed == draw(kind, look, data, x, y),
                    "{kind:?} {look:?} {x:?} {y:?}"
                );
            }
        }
    }
}

/// Data that never enters the range leaves the plot area without a line and
/// without markers.
#[test]
fn a_line_that_never_enters_the_range_is_not_drawn() {
    let cases: [&Data; 4] = [
        &[(1.0, 12.0), (5.0, 20.0), (9.0, 11.0)],
        &[(1.0, -1.0), (5.0, -8.0), (9.0, -2.0)],
        &[(-9.0, 1.0), (-5.0, 9.0), (-1.0, 4.0)],
        // Past the corner: the segment's bounding box overlaps the plot area.
        &[(-6.0, 5.0), (5.0, 16.0)],
    ];
    for kind in KINDS {
        for look in looks().into_iter().filter(|look| !look.fill) {
            for data in cases {
                let drawn = draw(kind, look, data, RANGE, RANGE).drawn();
                assert!(drawn.is_empty(), "{kind:?} {look:?} {data:?}: {drawn:?}");
            }
        }
    }
}

/// A gap next to a point outside the range stays a gap.
#[test]
fn a_gap_beside_a_point_outside_the_range_is_not_bridged() {
    let data: &Data = &[
        (0.0, 5.0),
        (2.0, 15.0),
        (f32::NAN, 5.0),
        (6.0, 15.0),
        (10.0, 5.0),
    ];
    let columns = |from: f32, to: f32| {
        let column = |x| exact(Point2D::new(x, 0.0), (0.0, 10.0), (0.0, 10.0)).0 as i32;
        column(from) + 2..column(to) - 1
    };
    for look in looks().into_iter().filter(|look| !look.smooth) {
        let fb = draw(Kind::Line, look, data, RANGE, RANGE);
        assert_eq!(stays_in_plot(&fb), Ok(()), "{look:?}");
        let drawn = fb.drawn();
        let used = |x: i32| drawn.iter().any(|p| p.x == x);
        assert!(!columns(2.0, 6.0).any(used), "{look:?}: gap is bridged");
        assert!(columns(0.0, 1.0).all(used), "{look:?}: left part");
        assert!(columns(8.0, 10.0).all(used), "{look:?}: right part");
    }
}

/// The largest finite values neither panic nor leave the plot area.
#[test]
fn extreme_values_stay_in_the_plot_area() {
    const MAX: f32 = f32::MAX;
    let cases: [&Data; 4] = [
        &[(1.0, 5.0), (5.0, MAX), (6.0, -MAX), (9.0, 5.0)],
        &[(-MAX, -MAX), (MAX, MAX), (5.0, 5.0)],
        &[(-MAX, 5.0), (MAX, 5.0)],
        &[(5.0, 5.0), (MAX, -MAX), (-MAX, MAX), (4.0, 4.0)],
    ];
    for kind in KINDS {
        for look in looks() {
            for data in cases {
                for range in [RANGE, Some((0.0, 1.0e-6)), Some((-1.0e38, 1.0e38))] {
                    let fb = draw(kind, look, data, range, range);
                    assert_eq!(stays_in_plot(&fb), Ok(()), "{kind:?} {look:?} {data:?}");
                }
            }
        }
    }
}
