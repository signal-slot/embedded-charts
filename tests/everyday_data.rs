//! Charts must draw everyday sensor data in the right place with every maths
//! backend.
//!
//! Each case draws one data set with one chart type, reads the positions back
//! from the drawing calls and compares them with positions computed here in
//! `f64`. The library's own mapping is never used for the expected values.
//!
//! Axis ticks and labels are not covered, and neither is Unix time as x:
//! `f32` data cannot hold it.
#![cfg(any(
    feature = "line",
    feature = "bar",
    feature = "scatter",
    feature = "stacked-bars",
    feature = "stacked-lines"
))]
// Which helpers are used depends on the chart features.
#![allow(dead_code, unused_imports, unused_macros)]

use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Largest accepted distance, in pixels, between a drawn and an exact position.
///
/// The charts cut positions to whole pixels, so anything below 1 px is normal
/// rounding. The edge of a filled area is cut to a pixel twice (the line's
/// ends, then each column between them), which gives up to 1.21 px. 1.5 px
/// allows both and is far below a visible fault: 5 % of the value axis of this
/// plot is 11 px.
const TOL: f64 = 1.5;

// A 320x240 target with the default margins of 10 px: the plot is 300x220.
const LEFT: f64 = 10.0;
const TOP: f64 = 10.0;
const WIDTH: f64 = 300.0;
const HEIGHT: f64 = 220.0;

const LINE: Rgb565 = Rgb565::new(1, 2, 3);
const MARK: Rgb565 = Rgb565::new(4, 5, 6);
const FILL: Rgb565 = Rgb565::new(7, 8, 9);
const UPPER: Rgb565 = Rgb565::new(10, 11, 12);

/// `(x, y)` samples, as the program that measures them would hold them.
type Data = [(f64, f64)];

/// Air pressure in pascal.
const PRESSURE: [(f64, f64); 9] = [
    (0.0, 99_500.0),
    (1.0, 98_000.0),
    (2.0, 98_750.0),
    (3.0, 100_200.0),
    (4.0, 101_325.0),
    (5.0, 103_000.0),
    (6.0, 102_100.0),
    (7.0, 100_800.0),
    (8.0, 99_900.0),
];

/// A pulse or energy counter.
const COUNTER: [(f64, f64); 11] = [
    (0.0, 0.0),
    (1.0, 250_000.0),
    (2.0, 600_000.0),
    (3.0, 1_100_000.0),
    (4.0, 1_750_000.0),
    (5.0, 2_200_000.0),
    (6.0, 2_900_000.0),
    (7.0, 3_300_000.0),
    (8.0, 4_100_000.0),
    (9.0, 4_600_000.0),
    (10.0, 5_000_000.0),
];

/// A quiet temperature sensor, in degrees Celsius.
const TEMPERATURE: [(f64, f64); 13] = [
    (0.0, 20.02),
    (1.0, 20.00),
    (2.0, 20.01),
    (3.0, 20.03),
    (4.0, 20.05),
    (5.0, 20.04),
    (6.0, 20.02),
    (7.0, 20.01),
    (8.0, 20.03),
    (9.0, 20.04),
    (10.0, 20.02),
    (11.0, 20.01),
    (12.0, 20.00),
];

/// A sleeping device's supply current, in ampere.
const CURRENT: [(f64, f64); 9] = [
    (0.0, 0.00001),
    (1.0, 0.000045),
    (2.0, 0.00012),
    (3.0, 0.0005),
    (4.0, 0.00033),
    (5.0, 0.00021),
    (6.0, 0.00008),
    (7.0, 0.000015),
    (8.0, 0.00027),
];

/// Outdoor temperatures and the like: both signs.
const MIXED: [(f64, f64); 10] = [
    (0.0, -12.5),
    (1.0, -40.0),
    (2.0, -3.0),
    (3.0, 17.5),
    (4.0, 42.0),
    (5.0, 85.0),
    (6.0, 61.0),
    (7.0, 8.0),
    (8.0, -21.0),
    (9.0, 0.0),
];

/// A value that does not change.
const CONSTANT: [(f64, f64); 5] = [
    (0.0, 42.5),
    (1.0, 42.5),
    (2.0, 42.5),
    (3.0, 42.5),
    (4.0, 42.5),
];

/// Seconds since the start, one hour at 150 s steps.
const HOUR: [(f64, f64); 25] = seconds(150.0);

/// Seconds since the start, one day at hourly steps.
const DAY: [(f64, f64); 25] = seconds(3600.0);

const fn seconds(step: f64) -> [(f64, f64); 25] {
    const Y: [f64; 25] = [
        42.0, 40.0, 41.0, 45.0, 52.0, 58.0, 61.0, 60.0, 55.0, 49.0, 47.0, 48.0, 53.0, 62.0, 70.0,
        74.0, 73.0, 68.0, 60.0, 54.0, 50.0, 46.0, 45.0, 43.0, 42.0,
    ];
    let mut out = [(0.0, 0.0); 25];
    let mut i = 0;
    while i < 25 {
        out[i] = (i as f64 * step, Y[i]);
        i += 1;
    }
    out
}

/// One drawing call: its colour and its first and last pixel.
#[derive(Clone, Copy)]
struct Call {
    color: Rgb565,
    first: Point,
    last: Point,
}

#[derive(Default)]
struct Recorder(Vec<Call>);

impl Recorder {
    fn of(&self, color: Rgb565) -> Vec<Call> {
        self.0
            .iter()
            .copied()
            .filter(|c| c.color == color)
            .collect()
    }
}

impl OriginDimensions for Recorder {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let mut pixels = pixels.into_iter();
        if let Some(Pixel(first, color)) = pixels.next() {
            let last = pixels.last().map_or(first, |p| p.0);
            self.0.push(Call { color, first, last });
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        if let Some(last) = area.bottom_right() {
            let first = area.top_left;
            self.0.push(Call { color, first, last });
        }
        Ok(())
    }
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(320, 240))
}

fn series(data: &Data) -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();
    for &(x, y) in data {
        series.push(Point2D::new(x as f32, y as f32)).unwrap();
    }
    series
}

/// Lowest and highest of `values`.
fn range(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
        (lo.min(v), hi.max(v))
    })
}

/// Where `v` lies in `lo..hi`, from 0 to 1; the middle for an empty range.
fn fraction(v: f64, (lo, hi): (f64, f64)) -> f64 {
    if hi > lo {
        (v - lo) / (hi - lo)
    } else {
        0.5
    }
}

/// Exact pixel positions of `points` in a plot whose axes span `bounds`: the
/// lowest value is on the first pixel, the highest on the last one.
fn place(points: &Data, bounds: &Data) -> Vec<(f64, f64)> {
    let x_range = range(bounds.iter().map(|p| p.0));
    let y_range = range(bounds.iter().map(|p| p.1));
    points
        .iter()
        .map(|&(x, y)| {
            (
                LEFT + fraction(x, x_range) * (WIDTH - 1.0),
                TOP + HEIGHT - 1.0 - fraction(y, y_range) * (HEIGHT - 1.0),
            )
        })
        .collect()
}

/// Assert that every drawn position is within [`TOL`] of the exact one.
#[track_caller]
fn assert_near(what: &str, drawn: &[(f64, f64)], exact: &[(f64, f64)]) {
    assert_eq!(drawn.len(), exact.len(), "{what}: number of positions");
    let distance = |i: usize| {
        (drawn[i].0 - exact[i].0)
            .abs()
            .max((drawn[i].1 - exact[i].1).abs())
    };
    let worst = (0..drawn.len())
        .max_by(|&a, &b| distance(a).total_cmp(&distance(b)))
        .expect("nothing to compare");
    assert!(
        distance(worst) <= TOL,
        "{what} {worst}: drawn at {:?}, exact {:?}, off by {:.2} px",
        drawn[worst],
        exact[worst],
        distance(worst)
    );
}

fn xy(p: Point) -> (f64, f64) {
    (f64::from(p.x), f64::from(p.y))
}

/// The vertices of a polyline that was drawn as one call per segment.
fn vertices(segments: &[Call]) -> Vec<(f64, f64)> {
    let mut out: Vec<_> = segments.first().map(|s| xy(s.first)).into_iter().collect();
    for (i, segment) in segments.iter().enumerate() {
        assert_eq!(xy(segment.first), out[i], "segment {i} does not connect");
        out.push(xy(segment.last));
    }
    out
}

#[cfg(feature = "line")]
mod line_checks {
    use super::*;
    use embedded_charts::chart::{traits::*, *};

    /// Subdivisions of each segment of a smoothed line or curve.
    const STEPS: usize = 8;

    fn marker() -> MarkerStyle<Rgb565> {
        MarkerStyle {
            shape: MarkerShape::Square,
            size: 1,
            color: MARK,
            visible: true,
        }
    }

    fn builder() -> LineChartBuilder<Rgb565> {
        LineChart::builder()
            .line_color(LINE)
            .line_width(1)
            .with_markers(marker())
    }

    fn draw<C>(chart: &C, data: &Data) -> Recorder
    where
        C: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
    {
        let mut recorder = Recorder::default();
        chart
            .draw(
                &series(data),
                &ChartConfig::default(),
                viewport(),
                &mut recorder,
            )
            .unwrap();
        recorder
    }

    fn markers(recorder: &Recorder) -> Vec<(f64, f64)> {
        recorder.of(MARK).iter().map(|c| xy(c.first)).collect()
    }

    pub fn line(data: &Data) {
        let drawn = draw(&builder().build().unwrap(), data);
        let exact = place(data, data);
        assert_near("marker", &markers(&drawn), &exact);
        assert_near("line vertex", &vertices(&drawn.of(LINE)), &exact);
    }

    /// The uniform Catmull-Rom spline through `data`, with the end points
    /// repeated.
    fn catmull_rom(data: &Data) -> Vec<(f64, f64)> {
        let last = data.len() - 1;
        let mut out = Vec::new();
        for i in 0..last {
            let p = [
                data[i.saturating_sub(1)],
                data[i],
                data[i + 1],
                data[(i + 2).min(last)],
            ];
            for step in 0..STEPS {
                let t = step as f64 / STEPS as f64;
                let at = |v: [f64; 4]| {
                    0.5 * (2.0 * v[1]
                        + (v[2] - v[0]) * t
                        + (2.0 * v[0] - 5.0 * v[1] + 4.0 * v[2] - v[3]) * t * t
                        + (3.0 * v[1] - v[0] - 3.0 * v[2] + v[3]) * t * t * t)
                };
                out.push((at(p.map(|p| p.0)), at(p.map(|p| p.1))));
            }
        }
        out.push(data[last]);
        out
    }

    pub fn smoothed_line(data: &Data) {
        let chart = builder()
            .smooth(true)
            .smooth_subdivisions(STEPS as u32)
            .build()
            .unwrap();
        let drawn = draw(&chart, data);
        // The axes span the data, not the spline.
        assert_near("marker", &markers(&drawn), &place(data, data));
        assert_near(
            "line vertex",
            &vertices(&drawn.of(LINE)),
            &place(&catmull_rom(data), data),
        );
    }

    /// The exact height of the line through `points` at the pixel column `x`.
    fn height_at(points: &[(f64, f64)], x: f64) -> f64 {
        let x = x.clamp(points[0].0, points[points.len() - 1].0);
        let i = points[1..]
            .iter()
            .position(|p| x <= p.0)
            .expect("x is within the line");
        let (a, b) = (points[i], points[i + 1]);
        a.1 + (x - a.0) / (b.0 - a.0) * (b.1 - a.1)
    }

    pub fn filled_line(data: &Data) {
        let drawn = draw(&builder().fill_area(FILL).build().unwrap(), data);
        let exact = place(data, data);
        assert_near("marker", &markers(&drawn), &exact);
        assert_near("line vertex", &vertices(&drawn.of(LINE)), &exact);

        let columns = drawn.of(FILL);
        assert!(!columns.is_empty(), "no filled area");
        let (first, last) = (columns[0].first.x, columns[columns.len() - 1].first.x);
        assert!(
            f64::from(first) <= LEFT + TOL && f64::from(last) >= LEFT + WIDTH - 1.0 - TOL,
            "the area is filled from column {first} to {last} only"
        );
        assert_eq!(columns.len() as i32, last - first + 1, "gaps in the area");

        let (mut tops, mut expected) = (Vec::new(), Vec::new());
        for column in &columns {
            assert_eq!(f64::from(column.last.y), TOP + HEIGHT - 1.0, "baseline");
            // Positions are cut to whole pixels, so a column stands for the
            // exact places from `x` to `x + 1`: accept any height the line
            // has there.
            let (x, top) = xy(column.first);
            let inside = exact.iter().filter(|p| p.0 > x && p.0 < x + 1.0);
            let (highest, lowest) = range(
                inside
                    .map(|p| p.1)
                    .chain([height_at(&exact, x), height_at(&exact, x + 1.0)]),
            );
            tops.push((x, top));
            expected.push((x, top.clamp(highest, lowest)));
        }
        assert_near("fill column", &tops, &expected);
    }

    /// The default curve of `CurveChart`: cubic Hermite segments, linear in x,
    /// with the slope at each point weighted from its two secants.
    fn cubic(data: &Data) -> Vec<(f64, f64)> {
        let secant = |i: usize| {
            let (a, b) = (data[i], data[i + 1]);
            (b.0 - a.0, (b.1 - a.1) / (b.0 - a.0))
        };
        let slope = |i: usize| {
            if i == 0 {
                secant(0).1
            } else if i == data.len() - 1 {
                secant(i - 1).1
            } else {
                let ((h0, s0), (h1, s1)) = (secant(i - 1), secant(i));
                s0 + (s1 - s0) * h0 / (h0 + h1)
            }
        };
        let mut out = Vec::new();
        for i in 0..data.len() - 1 {
            let (a, b) = (data[i], data[i + 1]);
            let h = b.0 - a.0;
            for step in 0..STEPS {
                let t = step as f64 / STEPS as f64;
                let (t2, t3) = (t * t, t * t * t);
                let y = (2.0 * t3 - 3.0 * t2 + 1.0) * a.1
                    + (t3 - 2.0 * t2 + t) * h * slope(i)
                    + (3.0 * t2 - 2.0 * t3) * b.1
                    + (t3 - t2) * h * slope(i + 1);
                out.push((a.0 + t * h, y));
            }
        }
        out.push(data[data.len() - 1]);
        out
    }

    pub fn curve(data: &Data) {
        let chart = CurveChart::builder()
            .line_color(LINE)
            .line_width(1)
            .subdivisions(STEPS as u32)
            .with_markers(marker())
            .build()
            .unwrap();
        let drawn = draw(&chart, data);
        // Unlike a smoothed line, the axes of a curve chart span the curve.
        let exact = cubic(data);
        assert_near("marker", &markers(&drawn), &place(data, &exact));
        assert_near(
            "curve vertex",
            &vertices(&drawn.of(LINE)),
            &place(&exact, &exact),
        );
    }
}

#[cfg(feature = "scatter")]
mod scatter_checks {
    use super::*;
    use embedded_charts::chart::{traits::*, *};

    pub fn scatter(data: &Data) {
        let chart = ScatterChart::builder()
            .point_shape(PointShape::Square)
            .point_size(1)
            .point_color(MARK)
            .build()
            .unwrap();
        let mut recorder = Recorder::default();
        chart
            .draw(
                &series(data),
                &ChartConfig::default(),
                viewport(),
                &mut recorder,
            )
            .unwrap();
        let drawn: Vec<_> = recorder.of(MARK).iter().map(|c| xy(c.first)).collect();
        assert_near("point", &drawn, &place(data, data));
    }
}

#[cfg(feature = "bar")]
mod bar_checks {
    use super::*;
    use embedded_charts::chart::{traits::*, *};

    /// Both orientations. A bar runs from zero to its value, on an axis over
    /// the values and zero. Bars fill whole pixels, so the positions are the
    /// edges between pixels, over the full length of the plot.
    pub fn bar(data: &Data) {
        let values = data.iter().map(|p| p.1);
        let axis = range(values.clone().chain([0.0]));
        for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
            let chart = BarChart::builder()
                .orientation(orientation)
                .colors(&[MARK])
                .build()
                .unwrap();
            let mut recorder = Recorder::default();
            chart
                .draw(
                    &series(data),
                    &ChartConfig::default(),
                    viewport(),
                    &mut recorder,
                )
                .unwrap();

            // (low end, high end) of each bar, in pixel edges.
            let drawn: Vec<_> = recorder
                .of(MARK)
                .iter()
                .map(|c| match orientation {
                    BarOrientation::Vertical => (f64::from(c.last.y + 1), f64::from(c.first.y)),
                    _ => (f64::from(c.first.x), f64::from(c.last.x + 1)),
                })
                .collect();
            let edge = |v: f64| match orientation {
                BarOrientation::Vertical => TOP + HEIGHT - fraction(v, axis) * HEIGHT,
                _ => LEFT + fraction(v, axis) * WIDTH,
            };
            let exact: Vec<_> = values
                .clone()
                .map(|v| (edge(v.min(0.0)), edge(v.max(0.0))))
                .collect();
            assert_near(&format!("{orientation:?} bar"), &drawn, &exact);
        }
    }
}

/// Two layers: the data, and above it the same values in reverse order.
#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked_checks {
    use super::*;
    use embedded_charts::chart::{traits::*, *};

    const COLORS: [Rgb565; 2] = [LINE, UPPER];

    fn layers(data: &Data) -> StackedData<Point2D, 256> {
        let reversed: Vec<_> = data
            .iter()
            .zip(data.iter().rev())
            .map(|(x, y)| (x.0, y.1))
            .collect();
        let mut stacked = StackedData::new();
        stacked.add_layer(series(data), "lower", COLORS[0]).unwrap();
        stacked
            .add_layer(series(&reversed), "upper", COLORS[1])
            .unwrap();
        stacked
    }

    /// The exact row of each running total, for each layer. The highest total
    /// is on the top, zero (and anything below it) on the base line.
    /// `base` is the row or pixel edge of zero.
    fn rows(data: &Data, base: f64) -> [Vec<f64>; 2] {
        let lower: Vec<f64> = data.iter().map(|p| p.1).collect();
        let upper: Vec<f64> = lower
            .iter()
            .zip(lower.iter().rev())
            .map(|(a, b)| a + b)
            .collect();
        let highest = lower.iter().chain(&upper).fold(0.0f64, |a, &b| a.max(b));
        [lower, upper].map(|totals| {
            totals
                .iter()
                .map(|v| base - (v / highest).clamp(0.0, 1.0) * (HEIGHT - 1.0))
                .collect()
        })
    }

    pub fn stacked_bar(data: &Data) {
        const BAR: i32 = 4;
        const SPACE: i32 = 2;
        let chart = AnimatedStackedBarChart::builder()
            .bar_width(StackedBarWidth::Fixed(BAR as u32))
            .spacing(SPACE as u32)
            .build()
            .unwrap();
        let mut recorder = Recorder::default();
        chart
            .draw(
                &layers(data),
                &ChartConfig::default(),
                viewport(),
                &mut recorder,
            )
            .unwrap();

        // The bars are centred in the plot.
        let n = data.len() as i32;
        let start = LEFT as i32 + (WIDTH as i32 - n * BAR - (n - 1) * SPACE) / 2;
        // Zero is the lower edge of the plot.
        let base = TOP + HEIGHT;
        let exact = rows(data, base);
        // The top of each stack as drawn so far.
        let mut tops = vec![base; data.len()];
        let mut highest = vec![base; data.len()];
        let mut rects = 0;
        for (layer, color) in COLORS.iter().enumerate() {
            for call in recorder.of(*color) {
                let index = ((call.first.x - start) / (BAR + SPACE)) as usize;
                assert_eq!(call.first.x, start + index as i32 * (BAR + SPACE));
                assert_eq!(
                    f64::from(call.last.y + 1),
                    tops[index],
                    "bar {index} floats"
                );
                tops[index] = f64::from(call.first.y);
                rects += 1;
            }
            // A layer that does not raise the stack is not drawn.
            for (h, row) in highest.iter_mut().zip(&exact[layer]) {
                *h = h.min(*row);
            }
            let drawn: Vec<_> = tops.iter().map(|&y| (0.0, y)).collect();
            let expected: Vec<_> = highest.iter().map(|&y| (0.0, y)).collect();
            assert_near(&format!("layer {layer}, top of bar"), &drawn, &expected);
        }
        assert!(rects > 0, "no bars");
    }

    /// x is the position of the point in its layer: the chart ignores the x
    /// values.
    pub fn stacked_line(data: &Data) {
        let chart = AnimatedStackedLineChart::builder()
            .line_width(1)
            .build()
            .unwrap();
        let mut recorder = Recorder::default();
        chart
            .draw(
                &layers(data),
                &ChartConfig::default(),
                viewport(),
                &mut recorder,
            )
            .unwrap();

        let exact = rows(data, TOP + HEIGHT - 1.0);
        let segments = data.len() - 1;
        for (layer, color) in COLORS.iter().enumerate() {
            // The area is filled first; its outline is the last thing drawn
            // in the layer's colour.
            let calls = recorder.of(*color);
            let outline = vertices(&calls[calls.len() - segments..]);
            let expected: Vec<_> = exact[layer]
                .iter()
                .enumerate()
                .map(|(i, &y)| (LEFT + i as f64 / segments as f64 * (WIDTH - 1.0), y))
                .collect();
            assert_near(&format!("layer {layer}, vertex"), &outline, &expected);
        }
    }
}

macro_rules! case {
    ($(#[$attr:meta])* $name:ident, $check:path, $data:ident) => {
        #[test]
        $(#[$attr])*
        fn $name() {
            $check(&$data);
        }
    };
}

/// The cases of the four chart types drawn by the line chart's code, apart from
/// temperature, which differs between them. The ignored ones are a known fault:
/// values and axis limits are rounded to the backend's `Number` before they are
/// placed. Each is ignored only for the backend that really fails.
macro_rules! line_family {
    () => {
        case!(
            #[cfg_attr(
                all(
                    feature = "fixed-point",
                    not(any(feature = "floating-point", feature = "libm-math"))
                ),
                ignore = "known fault: fixed-point `Number` saturates above 32767, pressure is drawn flat"
            )]
            pressure,
            check,
            PRESSURE
        );
        case!(
            #[cfg_attr(
                all(
                    feature = "fixed-point",
                    not(any(feature = "floating-point", feature = "libm-math"))
                ),
                ignore = "known fault: fixed-point `Number` saturates above 32767, the counter sticks to the top"
            )]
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
                ignore = "known fault: integer-math `Number` saturates above 2147483, the counter is cut off"
            )]
            counter,
            check,
            COUNTER
        );
        case!(
            #[cfg_attr(
                all(
                    feature = "fixed-point",
                    not(any(feature = "floating-point", feature = "libm-math"))
                ),
                ignore = "known fault: fixed-point `Number` keeps steps of 1/65536 only, small currents are moved"
            )]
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
                ignore = "known fault: integer-math `Number` keeps steps of 1/1000 only, small currents are flat"
            )]
            current,
            check,
            CURRENT
        );
        case!(mixed, check, MIXED);
        case!(constant, check, CONSTANT);
        case!(seconds_hour, check, HOUR);
        case!(
            #[cfg_attr(
                all(
                    feature = "fixed-point",
                    not(any(feature = "floating-point", feature = "libm-math"))
                ),
                ignore = "known fault: fixed-point `Number` saturates above 32767, the end of a day is squeezed"
            )]
            seconds_day,
            check,
            DAY
        );
    };
}

/// The cases of the chart types that do not use the backend's `Number` for data.
macro_rules! all_data {
    () => {
        case!(pressure, check, PRESSURE);
        case!(counter, check, COUNTER);
        case!(temperature, check, TEMPERATURE);
        case!(current, check, CURRENT);
        case!(mixed, check, MIXED);
        case!(constant, check, CONSTANT);
        case!(seconds_hour, check, HOUR);
        case!(seconds_day, check, DAY);
    };
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use line_checks::line as check;

    line_family!();
    case!(temperature, check, TEMPERATURE);
}

#[cfg(feature = "line")]
mod smoothed_line {
    use super::*;
    use line_checks::smoothed_line as check;

    line_family!();
    case!(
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
            ignore = "known fault: integer-math `Number` keeps steps of 1/1000 only, temperature steps are distorted"
        )]
        temperature,
        check,
        TEMPERATURE
    );
}

#[cfg(feature = "line")]
mod filled_line {
    use super::*;
    use line_checks::filled_line as check;

    line_family!();
    case!(temperature, check, TEMPERATURE);
}

#[cfg(feature = "line")]
mod curve {
    use super::*;
    use line_checks::curve as check;

    line_family!();
    case!(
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
            ignore = "known fault: integer-math `Number` keeps steps of 1/1000 only, temperature steps are distorted"
        )]
        temperature,
        check,
        TEMPERATURE
    );
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use scatter_checks::scatter as check;

    all_data!();
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use bar_checks::bar as check;

    all_data!();
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked_bar {
    use super::*;
    use stacked_checks::stacked_bar as check;

    all_data!();
}

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked_line {
    use super::*;
    use stacked_checks::stacked_line as check;

    all_data!();
}
