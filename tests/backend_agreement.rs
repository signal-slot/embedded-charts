//! Every math backend must draw a chart where plain `f64` arithmetic says.
//!
//! One build has one active backend, so the backends cannot be compared with
//! each other directly. Instead each build compares the positions of the drawn
//! features with the same reference, computed here. No picture from any backend
//! is stored.
//!
//! Each chart is drawn with several data sets, one test each. Every test prints
//! one line per measured quantity (run with `--nocapture`):
//!
//! `DEV | chart | data set | backend | largest deviation | tolerance`
//!
//! # Reference and deviations
//!
//! With the default margins the plot area is the viewport less 10 pixels on each
//! side. Positions are not rounded in the reference, so the tolerance of one
//! pixel covers the rounding or truncation a chart does. Pixels along a line
//! get 1.5 pixels, the extra half for rasterisation.
//!
//! - Point charts (line, curve, scatter): a value maps linearly onto the pixels
//!   `left..=left + width - 1` and `top + height - 1..=top` (upwards). Marker
//!   centres are compared on both axes.
//! - Lines: in every column between the first and the last point, each line
//!   pixel is compared with the range of the reference polyline over that
//!   column and its two neighbours; the deviation is how far outside it lies.
//!   A column without a pixel counts as at least 2 pixels.
//! - Bars: the edges of the drawn rectangle are compared. Bar charts map the
//!   value axis (which includes zero) onto the whole height or width. Stacked
//!   bars start below the last row and map onto `height - 1` pixels, as the
//!   stacked line chart does.
//! - Bubble sizes: the marker width in pixels. Distance colours: the palette
//!   index, in palette steps.
//! - Pie: a pixel painted in the colour of a slice it does not belong to is
//!   measured by its distance to that slice, so a boundary angle that is off
//!   shows as its arc length, largest at the rim.
//!
//! A case that is wrong today is `#[ignore = "known: ..."]`, only for the
//! backends it fails under; the reason gives the deviation measured when it was
//! added. A fix only has to remove the attribute.

#![cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]
// With only some chart features enabled, parts of the shared harness are unused.
#![allow(dead_code, unused_imports, unused_macros)]

use std::collections::{BTreeMap, BTreeSet};

use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

/// The active backend, by the precedence of `embedded_charts::math`.
const BACKEND: &str = if cfg!(feature = "floating-point") {
    "floating-point"
} else if cfg!(feature = "libm-math") {
    "libm-math"
} else if cfg!(feature = "fixed-point") {
    "fixed-point"
} else if cfg!(feature = "cordic-math") {
    "cordic-math"
} else {
    "integer-math"
};

/// One pixel, with room for the truncation of an exact position.
const ONE_PIXEL: f64 = 1.001;
/// For the pixels of a line: one pixel for where its ends are put and half a
/// pixel for the pixel the rasteriser picks between them.
const LINE: f64 = 1.501;
/// In palette steps, for distance colours. `floating-point` takes its distances
/// from `micromath`'s approximate square root: for the corner (5, 8), scaled to
/// (12.5, 20), it gives 24.69 instead of 23.58. The palette position of the
/// point (4, 5) then comes out as 9.72 instead of 10.18, and the colour is
/// 1.18 steps off (small integers); negative values reach 1.24.
const DISTANCE_STEPS: f64 = if cfg!(feature = "floating-point") {
    1.3
} else {
    ONE_PIXEL
};

/// Six points. `x` increases by equal steps.
struct Set {
    name: &'static str,
    x: [f32; 6],
    y: [f32; 6],
}

const SMALL: Set = Set {
    name: "small integers",
    x: [0.0, 1.0, 2.0, 3.0, 4.0, 5.0],
    y: [1.0, 4.0, 2.0, 8.0, 5.0, 7.0],
};
const OFFSET: Set = Set {
    name: "large offset, small span",
    x: [
        100_000.0, 100_001.0, 100_002.0, 100_003.0, 100_004.0, 100_005.0,
    ],
    y: [
        100_001.0, 100_004.0, 100_002.0, 100_008.0, 100_005.0, 100_007.0,
    ],
};
const LARGE: Set = Set {
    name: "above 32767",
    x: [40_000.0, 41_000.0, 42_000.0, 43_000.0, 44_000.0, 45_000.0],
    y: [40_000.0, 52_000.0, 45_000.0, 65_000.0, 58_000.0, 61_000.0],
};
/// No value is a whole number of thousandths.
const TINY: Set = Set {
    name: "spans below 0.01",
    x: [0.00125, 0.00235, 0.00345, 0.00455, 0.00565, 0.00675],
    y: [0.00115, 0.00445, 0.00235, 0.00875, 0.00525, 0.00765],
};
const NEGATIVE: Set = Set {
    name: "negative values",
    x: [-8.0, -7.0, -6.0, -5.0, -4.0, -3.0],
    y: [-7.0, 3.0, -2.0, 8.0, -5.0, 1.0],
};

fn series(x: &[f32], y: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (&x, &y) in x.iter().zip(y) {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

/// Records the last colour of every pixel, keyed by `(x, y)`.
#[derive(Default)]
struct Recorder {
    pixels: BTreeMap<(i32, i32), Rgb565>,
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new(-500, -500), Size::new(2000, 2000))
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            self.pixels.insert((p.x, p.y), color);
        }
        Ok(())
    }
}

/// The bounding box of some pixels; `right` and `bottom` are one past the last.
#[derive(Debug, Clone, Copy)]
struct Extent {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

fn extent(pixels: impl Iterator<Item = (i32, i32)>) -> Option<Extent> {
    pixels.fold(None, |e, (x, y)| {
        let e = e.unwrap_or(Extent {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 1,
        });
        Some(Extent {
            left: e.left.min(x),
            top: e.top.min(y),
            right: e.right.max(x + 1),
            bottom: e.bottom.max(y + 1),
        })
    })
}

impl Recorder {
    fn of(&self, color: Rgb565) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.pixels
            .iter()
            .filter(move |(_, &c)| c == color)
            .map(|(&p, _)| p)
    }

    /// Each group of touching pixels: its extent and the colour of its first
    /// pixel, from left to right.
    fn markers(&self) -> Vec<(Extent, Rgb565)> {
        let mut left: BTreeSet<(i32, i32)> = self.pixels.keys().copied().collect();
        let mut found = Vec::new();
        while let Some(first) = left.pop_first() {
            let mut group = vec![first];
            let mut next = 0;
            while next < group.len() {
                let (x, y) = group[next];
                next += 1;
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        if left.remove(&(x + dx, y + dy)) {
                            group.push((x + dx, y + dy));
                        }
                    }
                }
            }
            found.push((extent(group.into_iter()).unwrap(), self.pixels[&first]));
        }
        found.sort_by_key(|(e, _)| (e.left, e.top));
        found
    }
}

/// Where the viewports start: away from zero.
const ORIGIN: Point = Point::new(7, 5);

fn viewport(width: u32, height: u32) -> Rectangle {
    Rectangle::new(ORIGIN, Size::new(width, height))
}

/// The viewport less the default margins, in `f64`.
#[derive(Clone, Copy)]
struct Plot {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

fn plot(area: Rectangle) -> Plot {
    Plot {
        left: f64::from(area.top_left.x + 10),
        top: f64::from(area.top_left.y + 10),
        width: f64::from(area.size.width - 20),
        height: f64::from(area.size.height - 20),
    }
}

fn min_max(values: &[f32]) -> (f64, f64) {
    values
        .iter()
        .map(|&v| f64::from(v))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        })
}

/// `value` as a share of the range of `values`.
fn share(value: f32, values: &[f32]) -> f64 {
    let (lo, hi) = min_max(values);
    (f64::from(value) - lo) / (hi - lo)
}

/// The reference pixel positions of the points of an auto-ranged chart.
fn positions(set: &Set, plot: Plot) -> Vec<(f64, f64)> {
    (0..set.x.len())
        .map(|i| {
            (
                plot.left + share(set.x[i], &set.x) * (plot.width - 1.0),
                plot.top + plot.height - 1.0 - share(set.y[i], &set.y) * (plot.height - 1.0),
            )
        })
        .collect()
}

/// Marker centres against `want`: the larger axis distance from each wanted
/// position to the nearest centre, and from each centre to the nearest wanted
/// position. Infinite if nothing is drawn, or if markers have merged within
/// the tolerance.
fn marker_deviation(target: &Recorder, want: &[(f64, f64)]) -> f64 {
    let markers = target.markers();
    let got: Vec<(f64, f64)> = markers
        .iter()
        .map(|(e, _)| {
            (
                f64::from(e.left + (e.right - e.left) / 2),
                f64::from(e.top + (e.bottom - e.top) / 2),
            )
        })
        .collect();
    let nearest = |from: &[(f64, f64)], to: &[(f64, f64)]| {
        from.iter()
            .map(|a| {
                to.iter()
                    .map(|b| (a.0 - b.0).abs().max((a.1 - b.1).abs()))
                    .fold(f64::INFINITY, f64::min)
            })
            .fold(0.0, f64::max)
    };
    let largest = nearest(want, &got).max(nearest(&got, want));
    if got.len() != want.len() && largest <= ONE_PIXEL {
        return f64::INFINITY;
    }
    largest
}

/// The polyline through `points` (x increasing) at `x`, held at both ends.
fn polyline(points: &[(f64, f64)], x: f64) -> f64 {
    let x = x.clamp(points[0].0, points[points.len() - 1].0);
    let segment = points
        .windows(2)
        .find(|s| x <= s[1].0)
        .expect("x is within the polyline");
    let t = (x - segment[0].0) / (segment[1].0 - segment[0].0);
    segment[0].1 + t * (segment[1].1 - segment[0].1)
}

/// The range of `f` over the column `x` and its neighbours, within `first..=last`.
fn range_around(f: impl Fn(f64) -> f64, x: i32, first: f64, last: f64) -> (f64, f64) {
    (-20..=20)
        .map(|step| f((f64::from(x) + f64::from(step) / 20.0).clamp(first, last)))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), y| {
            (lo.min(y), hi.max(y))
        })
}

/// Line pixels against the reference curve `f` from `first` to `last`: every
/// column in between must be drawn, within the range of `f` around it, and
/// nothing may be drawn further out. With `top_only` only the topmost pixel of
/// a column counts, as for the edge of a filled area.
fn column_deviation(
    pixels: impl Iterator<Item = (i32, i32)>,
    f: impl Fn(f64) -> f64,
    first: f64,
    last: f64,
    top_only: bool,
) -> f64 {
    let mut columns: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for (x, y) in pixels {
        columns.entry(x).or_default().push(y);
    }
    let mut largest = 0.0f64;
    for x in first.ceil() as i32..=last.floor() as i32 - 1 {
        if !columns.contains_key(&x) {
            // A gap counts as the distance from the curve to the nearest
            // pixel, and as 2 pixels at least.
            let y = f(f64::from(x));
            let nearest = columns
                .iter()
                .flat_map(|(&cx, ys)| ys.iter().map(move |&cy| (cx, cy)))
                .map(|(cx, cy)| f64::from(cx - x).hypot(f64::from(cy) - y))
                .fold(f64::INFINITY, f64::min);
            largest = largest.max(nearest.max(2.0));
        }
    }
    for (x, mut ys) in columns {
        let x_out = (first - f64::from(x)).max(f64::from(x) - last);
        largest = largest.max(x_out);
        if top_only {
            ys = vec![ys.into_iter().min().unwrap()];
        }
        let (lo, hi) = range_around(&f, x, first, last);
        for y in ys {
            largest = largest.max(lo - f64::from(y)).max(f64::from(y) - hi);
        }
    }
    largest
}

/// Prints the measured deviations, then fails if one is over its tolerance.
#[track_caller]
fn report(chart: &str, set: &str, measured: &[(&str, f64, f64)]) {
    let mut over = Vec::new();
    for &(quantity, deviation, tolerance) in measured {
        println!("DEV | {chart}, {quantity} | {set} | {BACKEND} | {deviation:.2} | {tolerance:.2}");
        if deviation.is_nan() || deviation > tolerance {
            over.push(format!("{quantity}: {deviation:.2} > {tolerance:.2}"));
        }
    }
    assert!(
        over.is_empty(),
        "{chart}, {set}, {BACKEND}: {}",
        over.join("; ")
    );
}

/// One test per data set, each calling `$check` with it. Attributes (such as
/// `cfg_attr(..., ignore = "known: ...")`) apply to their data set only.
macro_rules! data_sets {
    ($check:ident:
        $(#[$small:meta])* small,
        $(#[$offset:meta])* offset,
        $(#[$large:meta])* large,
        $(#[$tiny:meta])* tiny,
        $(#[$negative:meta])* negative $(,)?
    ) => {
        #[test]
        $(#[$small])*
        fn small() {
            $check(&SMALL);
        }
        #[test]
        $(#[$offset])*
        fn offset() {
            $check(&OFFSET);
        }
        #[test]
        $(#[$large])*
        fn large() {
            $check(&LARGE);
        }
        #[test]
        $(#[$tiny])*
        fn tiny() {
            $check(&TINY);
        }
        #[test]
        $(#[$negative])*
        fn negative() {
            $check(&NEGATIVE);
        }
    };
}

#[cfg(feature = "line")]
mod line_and_curve {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        CurveChart, LineChart, MarkerShape, MarkerStyle,
    };
    use embedded_charts::math::interpolation::InterpolationType;

    const MARKER: MarkerStyle<Rgb565> = MarkerStyle {
        shape: MarkerShape::Square,
        size: 5,
        color: Rgb565::GREEN,
        visible: true,
    };
    const AREA: (u32, u32) = (160, 120);

    fn line(set: &Set, markers: bool) -> Recorder {
        let mut builder = LineChart::builder().line_color(Rgb565::RED);
        if markers {
            builder = builder.with_markers(MARKER);
        }
        let chart: LineChart<Rgb565> = builder.build().unwrap();
        let mut target = Recorder::default();
        let area = viewport(AREA.0, AREA.1);
        chart
            .draw(&series(&set.x, &set.y), chart.config(), area, &mut target)
            .unwrap();
        target
    }

    fn curve(set: &Set, kind: InterpolationType, markers: bool) -> Recorder {
        let mut builder = CurveChart::builder()
            .line_color(Rgb565::RED)
            .interpolation_type(kind);
        if markers {
            builder = builder.with_markers(MARKER);
        }
        let chart: CurveChart<Rgb565> = builder.build().unwrap();
        let mut target = Recorder::default();
        let area = viewport(AREA.0, AREA.1);
        chart
            .draw(&series(&set.x, &set.y), chart.config(), area, &mut target)
            .unwrap();
        target
    }

    /// Only the marker pixels of `target`.
    fn markers_of(mut target: Recorder) -> Recorder {
        target.pixels.retain(|_, c| *c == MARKER.color);
        target
    }

    fn columns(target: &Recorder, set: &Set) -> f64 {
        let want = positions(set, plot(viewport(AREA.0, AREA.1)));
        column_deviation(
            target.of(Rgb565::RED),
            |x| polyline(&want, x),
            want[0].0,
            want[want.len() - 1].0,
            false,
        )
    }

    fn check_line_markers(set: &Set) {
        let want = positions(set, plot(viewport(AREA.0, AREA.1)));
        let got = marker_deviation(&markers_of(line(set, true)), &want);
        report("line", set.name, &[("marker centre", got, ONE_PIXEL)]);
    }

    fn check_line_columns(set: &Set) {
        let got = columns(&line(set, false), set);
        report("line", set.name, &[("line height", got, LINE)]);
    }

    /// The default curve (cubic spline) passes through the data points.
    fn check_curve_markers(set: &Set) {
        let want = positions(set, plot(viewport(AREA.0, AREA.1)));
        // The spline overshoots the data, so the chart's range is wider than
        // the data's: take it from the interpolated points.
        let chart: CurveChart<Rgb565> = CurveChart::new();
        let data = series(&set.x, &set.y);
        let spline = embedded_charts::math::interpolation::CurveInterpolator::interpolate(
            data.as_slice(),
            chart.interpolation_config(),
        )
        .unwrap();
        let xs: Vec<f32> = spline.iter().map(|p| p.x).collect();
        let ys: Vec<f32> = spline.iter().map(|p| p.y).collect();
        let area = plot(viewport(AREA.0, AREA.1));
        let want: Vec<(f64, f64)> = (0..want.len())
            .map(|i| {
                (
                    area.left + share(set.x[i], &xs) * (area.width - 1.0),
                    area.top + area.height - 1.0 - share(set.y[i], &ys) * (area.height - 1.0),
                )
            })
            .collect();
        let target = markers_of(curve(set, InterpolationType::CubicSpline, true));
        let got = marker_deviation(&target, &want);
        report("curve", set.name, &[("marker centre", got, ONE_PIXEL)]);
    }

    /// With linear interpolation the curve is the polyline through the points.
    fn check_curve_columns(set: &Set) {
        let got = columns(&curve(set, InterpolationType::Linear, false), set);
        report("curve", set.name, &[("line height", got, LINE)]);
    }

    mod line_markers {
        use super::*;
        data_sets!(check_line_markers:
            small,
            #[cfg_attr(all(feature = "fixed-point", not(any(feature = "floating-point", feature = "libm-math"))), ignore = "known: line, large offset, small span, fixed-point: marker centre 70.00 px")] offset,
            #[cfg_attr(all(feature = "fixed-point", not(any(feature = "floating-point", feature = "libm-math"))), ignore = "known: line, above 32767, fixed-point: marker centre 70.00 px")] large,
            #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: line, spans below 0.01, integer-math: marker centre 2.59 px")] tiny,
            negative
        );
    }
    mod line_columns {
        use super::*;
        data_sets!(check_line_columns:
            small,
            #[cfg_attr(all(feature = "fixed-point", not(any(feature = "floating-point", feature = "libm-math"))), ignore = "known: line, large offset, small span, fixed-point: line height 84.63 px")] offset,
            #[cfg_attr(all(feature = "fixed-point", not(any(feature = "floating-point", feature = "libm-math"))), ignore = "known: line, above 32767, fixed-point: line height 84.63 px")] large,
            #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: line, spans below 0.01, integer-math: line height 1.63 px")] tiny,
            negative
        );
    }
    mod curve_markers {
        use super::*;
        data_sets!(check_curve_markers:
            small,
            #[cfg_attr(all(feature = "fixed-point", not(any(feature = "floating-point", feature = "libm-math"))), ignore = "known: curve, large offset, small span, fixed-point: marker centre 70.00 px")] offset,
            #[cfg_attr(all(feature = "fixed-point", not(any(feature = "floating-point", feature = "libm-math"))), ignore = "known: curve, above 32767, fixed-point: marker centre 70.00 px")] #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: curve, above 32767, integer-math: marker centre 1.02 px")] large,
            #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: curve, spans below 0.01, integer-math: marker centre 2.59 px")] tiny,
            negative
        );
    }
    mod curve_columns {
        use super::*;
        data_sets!(check_curve_columns:
            small,
            #[cfg_attr(all(feature = "fixed-point", not(any(feature = "floating-point", feature = "libm-math"))), ignore = "known: curve, large offset, small span, fixed-point: line height 84.63 px")] offset,
            #[cfg_attr(all(feature = "fixed-point", not(any(feature = "floating-point", feature = "libm-math"))), ignore = "known: curve, above 32767, fixed-point: line height 84.63 px")] large,
            #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: curve, spans below 0.01, integer-math: line height 38.80 px")] tiny,
            negative
        );
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        BarChart, BarOrientation,
    };

    const COLORS: [Rgb565; 6] = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::CYAN,
        Rgb565::MAGENTA,
    ];
    /// Six bars of this width and five spacings of 2 fill the plot.
    const BAR: f64 = 20.0;

    fn check(set: &Set, chart_name: &str, orientation: BarOrientation) {
        let vertical = orientation == BarOrientation::Vertical;
        let (across, along) = (6 * 20 + 5 * 2 + 20, 120);
        let area = if vertical {
            viewport(across, along)
        } else {
            viewport(along, across)
        };
        let chart: BarChart<Rgb565> = BarChart::builder()
            .orientation(orientation)
            .colors(&COLORS)
            .spacing(2)
            .build()
            .unwrap();
        let mut target = Recorder::default();
        chart
            .draw(&series(&set.x, &set.y), chart.config(), area, &mut target)
            .unwrap();

        let plot = plot(area);
        let (lo, hi) = min_max(&set.y);
        let (lo, hi) = (lo.min(0.0), hi.max(0.0));
        // The position of a value along the value axis.
        let at = |v: f64| {
            let share = (v - lo) / (hi - lo);
            if vertical {
                plot.top + plot.height * (1.0 - share)
            } else {
                plot.left + plot.width * share
            }
        };
        let (mut length, mut side) = (0.0f64, 0.0f64);
        for (i, &v) in set.y.iter().enumerate() {
            let Some(e) = extent(target.of(COLORS[i])) else {
                length = f64::INFINITY;
                continue;
            };
            let v = f64::from(v);
            let start = if vertical { plot.left } else { plot.top } + i as f64 * (BAR + 2.0);
            let (got, got_side) = if vertical {
                ((e.top, e.bottom), (e.left, e.right))
            } else {
                ((e.left, e.right), (e.top, e.bottom))
            };
            let want = (at(v).min(at(0.0)), at(v).max(at(0.0)));
            length = length
                .max((f64::from(got.0) - want.0).abs())
                .max((f64::from(got.1) - want.1).abs());
            side = side
                .max((f64::from(got_side.0) - start).abs())
                .max((f64::from(got_side.1) - (start + BAR)).abs());
        }
        report(
            chart_name,
            set.name,
            &[
                ("value edges", length, ONE_PIXEL),
                ("side edges", side, ONE_PIXEL),
            ],
        );
    }

    fn check_vertical(set: &Set) {
        check(set, "bar, vertical", BarOrientation::Vertical);
    }

    fn check_horizontal(set: &Set) {
        check(set, "bar, horizontal", BarOrientation::Horizontal);
    }

    mod vertical {
        use super::*;
        data_sets!(check_vertical: small, offset, large, tiny, negative);
    }
    mod horizontal {
        use super::*;
        data_sets!(check_horizontal: small, offset, large, tiny, negative);
    }
}

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        ColorMapping, ColorMappingStrategy, PointShape, ScatterChart, SizeMapping, SizeScaling,
    };

    const AREA: (u32, u32) = (160, 120);

    fn draw(chart: &ScatterChart<Rgb565>, set: &Set) -> Recorder {
        let mut target = Recorder::default();
        let area = viewport(AREA.0, AREA.1);
        chart
            .draw(&series(&set.x, &set.y), chart.config(), area, &mut target)
            .unwrap();
        target
    }

    fn check_markers(set: &Set) {
        let chart: ScatterChart<Rgb565> = ScatterChart::builder()
            .point_shape(PointShape::Square)
            .point_size(5)
            .build()
            .unwrap();
        let want = positions(set, plot(viewport(AREA.0, AREA.1)));
        let got = marker_deviation(&draw(&chart, set), &want);
        report("scatter", set.name, &[("marker centre", got, ONE_PIXEL)]);
    }

    /// Bubble widths from 3 to 15 pixels, following the y value.
    fn check_size(set: &Set, name: &str, scaling: SizeScaling, curve: fn(f64) -> f64) {
        let chart: ScatterChart<Rgb565> = ScatterChart::builder()
            .point_shape(PointShape::Square)
            .with_size_mapping(SizeMapping {
                min_size: 3,
                max_size: 15,
                scaling,
            })
            .build()
            .unwrap();
        let markers = draw(&chart, set).markers();
        let mut got = if markers.len() == set.y.len() {
            0.0
        } else {
            f64::INFINITY
        };
        for ((e, _), &y) in markers.iter().zip(&set.y) {
            let want = 3.0 + 12.0 * curve(share(y, &set.y));
            got = f64::max(got, (f64::from(e.right - e.left) - want).abs());
        }
        report(name, set.name, &[("marker width", got, ONE_PIXEL)]);
    }

    fn check_linear(set: &Set) {
        check_size(set, "scatter, linear size", SizeScaling::Linear, |s| s);
    }

    fn check_square_root(set: &Set) {
        check_size(
            set,
            "scatter, square root size",
            SizeScaling::SquareRoot,
            f64::sqrt,
        );
    }

    fn check_logarithmic(set: &Set) {
        check_size(
            set,
            "scatter, logarithmic size",
            SizeScaling::Logarithmic,
            |s| (1.0 + s).ln() / 2.0f64.ln(),
        );
    }

    /// `micromath`'s square root (`floating-point`) halves the bit pattern of
    /// the number. It documents an average deviation of about 5 %; the method
    /// is never short and at most `3 / (2 √2)` = 1.0607 times too long. The
    /// library divides two such roots, so the ratio is off by at most that
    /// factor either way, which in a palette of 16 is up to
    /// `15 (1 - 1 / 1.0607)` = 0.86 steps, and rounding the index down costs up
    /// to one more. The other backends keep the limit of one step.
    const DISTANCE_STEPS: f64 = if cfg!(feature = "floating-point") {
        ONE_PIXEL + 15.0 * (1.0 - 2.0 * std::f64::consts::SQRT_2 / 3.0)
    } else {
        ONE_PIXEL
    };

    /// `set` with its largest y moved to its last point, which has the largest
    /// x. The corner (largest x, largest y) is then a point of the data.
    fn peak_last(set: &Set) -> Set {
        let mut y = set.y;
        let peak = (0..y.len()).max_by(|&a, &b| y[a].total_cmp(&y[b])).unwrap();
        let last = y.len() - 1;
        y.swap(peak, last);
        Set { y, ..*set }
    }

    /// In place of [`NEGATIVE`], whose x values are all negative: negative
    /// values on both axes, with the corner still the farthest point.
    const MIXED_SIGNS: Set = Set {
        name: "negative values",
        x: [-6.0, -5.0, -2.0, 0.0, 3.0, 6.0],
        y: [-4.0, 3.0, -2.0, 1.0, -5.0, 8.0],
    };

    /// The colour follows the distance from the origin, relative to that of
    /// the farthest point and at most 1. In the data sets used here that is
    /// the point at the corner (largest x, largest y).
    fn check_distance(set: &Set) {
        let set = &if set.name == NEGATIVE.name {
            MIXED_SIGNS
        } else {
            peak_last(set)
        };
        let colors: Vec<Rgb565> = (0..16).map(|i| Rgb565::new(31, i * 4, 0)).collect();
        let chart: ScatterChart<Rgb565> = ScatterChart::builder()
            .point_shape(PointShape::Square)
            .point_size(5)
            .with_color_mapping(ColorMapping {
                colors: heapless::Vec::from_slice(&colors).unwrap(),
                strategy: ColorMappingStrategy::DistanceBased,
            })
            .build()
            .unwrap();
        let markers = draw(&chart, set).markers();
        let mut got = if markers.len() == set.y.len() {
            0.0
        } else {
            f64::INFINITY
        };
        let corner = min_max(&set.x).1.hypot(min_max(&set.y).1);
        // Holds for a library that measures against the corner and for one
        // that measures against the farthest point.
        let farthest = set
            .x
            .iter()
            .zip(&set.y)
            .map(|(&x, &y)| f64::from(x).hypot(f64::from(y)))
            .fold(0.0, f64::max);
        assert_eq!(corner, farthest, "{}", set.name);
        for (i, (_, color)) in markers.iter().enumerate().take(set.y.len()) {
            let distance = f64::from(set.x[i]).hypot(f64::from(set.y[i]));
            let want = (distance / corner).min(1.0) * 15.0;
            let index = colors.iter().position(|c| c == color).unwrap();
            got = f64::max(got, (index as f64 - want).abs());
        }
        report(
            "scatter, distance colour",
            set.name,
            &[("palette index", got, DISTANCE_STEPS)],
        );
    }

    mod markers {
        use super::*;
        data_sets!(check_markers: small, offset, large, tiny, negative);
    }
    mod linear_size {
        use super::*;
        data_sets!(check_linear: small, offset, large, tiny, negative);
    }
    mod square_root_size {
        use super::*;
        data_sets!(check_square_root: small, offset, large, tiny, negative);
    }
    mod logarithmic_size {
        use super::*;
        data_sets!(check_logarithmic:
            #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: scatter logarithmic size, small integers, integer-math: marker width 12.00 px")] small,
            #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: scatter logarithmic size, large offset, small span, integer-math: marker width 12.00 px")] offset,
            #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: scatter logarithmic size, above 32767, integer-math: marker width 12.00 px")] large,
            #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: scatter logarithmic size, spans below 0.01, integer-math: marker width 12.00 px")] tiny,
            #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: scatter logarithmic size, negative values, integer-math: marker width 12.00 px")] negative
        );
    }
    mod distance_colour {
        use super::*;
        data_sets!(check_distance:
            small,
            offset,
            large,
            tiny,
            negative
        );
    }
}

#[cfg(all(feature = "stacked-charts", feature = "animations"))]
mod stacked {
    use super::*;
    use embedded_charts::chart::{
        traits::Chart, AnimatedStackedBarChart, AnimatedStackedLineChart, StackedData,
    };

    const COLORS: [Rgb565; 3] = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];

    type Layers = [[f32; 6]; 3];

    /// Three layers of the set's values, each rotated by one more point.
    fn rotated(set: &Set) -> Layers {
        core::array::from_fn(|layer| core::array::from_fn(|i| set.y[(i + layer) % 6]))
    }

    /// Negative values in the bottom layer only: the top total stays the
    /// largest running total.
    const NEGATIVE_BOTTOM: Layers = [
        [-2.0, -1.0, -3.0, -1.0, -2.0, -1.0],
        [6.0, 8.0, 7.0, 12.0, 9.0, 10.0],
        [3.0, 2.0, 5.0, 4.0, 2.0, 6.0],
    ];
    /// A negative middle layer: the first layer alone is the largest total.
    const NEGATIVE_MIDDLE: Layers = [
        [6.0, 8.0, 7.0, 12.0, 9.0, 10.0],
        [-3.0, -4.0, -2.0, -5.0, -3.0, -4.0],
        [1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
    ];

    fn data(layers: &Layers) -> StackedData<Point2D, 256> {
        let mut data = StackedData::new();
        for (layer, color) in layers.iter().zip(COLORS) {
            data.add_layer(series(&SMALL.x, layer), "layer", color)
                .unwrap();
        }
        data
    }

    /// Running totals per layer, the largest of them, and which layers rise
    /// above all the layers below at every point (so their top edge shows).
    fn totals(layers: &Layers) -> ([[f64; 6]; 3], f64, [bool; 3]) {
        let mut totals = [[0.0; 6]; 3];
        let mut largest = 0.0f64;
        let mut shows = [true; 3];
        for i in 0..6 {
            let mut sum = 0.0;
            let mut below = f64::NEG_INFINITY;
            for l in 0..3 {
                sum += f64::from(layers[l][i]);
                totals[l][i] = sum;
                largest = largest.max(sum);
                shows[l] &= sum > below;
                below = below.max(sum);
            }
        }
        (totals, largest, shows)
    }

    fn check_bars(name: &str, layers: &Layers) {
        const BAR: f64 = 16.0;
        let area = viewport(6 * 16 + 5 * 5 + 20, 120);
        let chart: AnimatedStackedBarChart<Rgb565> =
            AnimatedStackedBarChart::builder().build().unwrap();
        let mut target = Recorder::default();
        chart
            .draw(&data(layers), chart.config(), area, &mut target)
            .unwrap();

        let plot = plot(area);
        let (totals, largest, shows) = totals(layers);
        let at =
            |total: f64| plot.top + plot.height - total.max(0.0) / largest * (plot.height - 1.0);
        let (mut height, mut side) = (0.0f64, 0.0f64);
        for i in 0..6 {
            let start = plot.left + i as f64 * (BAR + 5.0);
            let column = |x: i32| f64::from(x) >= start - 2.0 && f64::from(x) < start + BAR + 2.0;
            let whole = target.pixels.keys().copied().filter(|p| column(p.0));
            let Some(e) = extent(whole) else {
                height = f64::INFINITY;
                continue;
            };
            let envelope = (0..3).map(|l| totals[l][i]).fold(0.0, f64::max);
            height = height
                .max((f64::from(e.top) - at(envelope)).abs())
                .max((f64::from(e.bottom) - (plot.top + plot.height)).abs());
            side = side
                .max((f64::from(e.left) - start).abs())
                .max((f64::from(e.right) - (start + BAR)).abs());
            for l in (0..3).filter(|&l| shows[l] && totals[l][i] > 0.0) {
                match extent(target.of(COLORS[l]).filter(|p| column(p.0))) {
                    Some(e) => height = height.max((f64::from(e.top) - at(totals[l][i])).abs()),
                    None => height = f64::INFINITY,
                }
            }
        }
        report(
            "stacked bar",
            name,
            &[
                ("segment tops", height, ONE_PIXEL),
                ("side edges", side, ONE_PIXEL),
            ],
        );
    }

    fn check_lines(name: &str, layers: &Layers) {
        let area = viewport(150, 120);
        let chart: AnimatedStackedLineChart<Rgb565> = AnimatedStackedLineChart::builder()
            .line_width(1)
            .build()
            .unwrap();
        let mut target = Recorder::default();
        chart
            .draw(&data(layers), chart.config(), area, &mut target)
            .unwrap();

        let plot = plot(area);
        let (totals, largest, shows) = totals(layers);
        let edges: Vec<Vec<(f64, f64)>> = totals
            .iter()
            .map(|layer| {
                (0..6)
                    .map(|i| {
                        (
                            plot.left + i as f64 / 5.0 * (plot.width - 1.0),
                            plot.top + plot.height
                                - 1.0
                                - layer[i].max(0.0) / largest * (plot.height - 1.0),
                        )
                    })
                    .collect()
            })
            .collect();
        let (first, last) = (edges[0][0].0, edges[0][5].0);
        // The top of everything drawn follows the highest edge.
        let mut got = column_deviation(
            target.pixels.keys().copied(),
            |x| {
                edges
                    .iter()
                    .map(|e| polyline(e, x))
                    .fold(f64::INFINITY, f64::min)
            },
            first,
            last,
            true,
        );
        for l in (0..3).filter(|&l| shows[l]) {
            got = got.max(column_deviation(
                target.of(COLORS[l]),
                |x| polyline(&edges[l], x),
                first,
                last,
                true,
            ));
        }
        report("stacked line", name, &[("layer edges", got, LINE)]);
    }

    fn check_bar_set(set: &Set) {
        check_bars(set.name, &rotated(set));
    }

    fn check_line_set(set: &Set) {
        check_lines(set.name, &rotated(set));
    }

    // The data set "negative values" is split in two, by where the negative
    // values sit.
    macro_rules! stacked_sets {
        ($check:ident, $layers:ident:
            $(#[$bottom:meta])* negative_bottom,
            $(#[$middle:meta])* negative_middle $(,)?
        ) => {
            #[test]
            fn small() {
                $check(&SMALL);
            }
            #[test]
            fn offset() {
                $check(&OFFSET);
            }
            #[test]
            fn large() {
                $check(&LARGE);
            }
            #[test]
            fn tiny() {
                $check(&TINY);
            }
            #[test]
            $(#[$bottom])*
            fn negative_bottom() {
                $layers("negative values, bottom layer", &NEGATIVE_BOTTOM);
            }
            #[test]
            $(#[$middle])*
            fn negative_middle() {
                $layers("negative values, middle layer", &NEGATIVE_MIDDLE);
            }
        };
    }

    mod bars {
        use super::*;
        stacked_sets!(check_bar_set, check_bars:
            negative_bottom,
            #[ignore = "known: stacked bar, negative values (middle layer), every backend: segment tops 33.00 px"] negative_middle
        );
    }
    mod lines {
        use super::*;
        stacked_sets!(check_line_set, check_lines:
            negative_bottom,
            #[ignore = "known: stacked line, negative values (middle layer), every backend: layer edges 33.00 px"] negative_middle
        );
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{
        traits::{Chart, ChartBuilder},
        PieChart,
    };
    use std::f64::consts::TAU;

    const COLORS: [Rgb565; 6] = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::CYAN,
        Rgb565::MAGENTA,
    ];
    const RADIUS: u32 = 100;
    /// In degrees, counter-clockwise from the x axis: no boundary of equal
    /// slices falls on an axis.
    const START: f32 = 10.0;

    /// The distance from `p` to the ray from the origin at `angle`.
    fn ray_distance(p: (f64, f64), angle: f64) -> f64 {
        let (dx, dy) = (angle.cos(), angle.sin());
        let along = (p.0 * dx + p.1 * dy).max(0.0);
        (p.0 - along * dx).hypot(p.1 - along * dy)
    }

    /// Negative values have no slice, so only the others are drawn.
    fn check(set: &Set) {
        let area = viewport(220, 220);
        let chart: PieChart<Rgb565> = PieChart::builder()
            .radius(RADIUS)
            .start_angle(START)
            .colors(&COLORS)
            .build()
            .unwrap();
        let mut target = Recorder::default();
        chart
            .draw(&series(&set.x, &set.y), chart.config(), area, &mut target)
            .unwrap();

        let values: Vec<f64> = set
            .y
            .iter()
            .map(|&v| f64::from(v))
            .filter(|&v| v >= 0.0)
            .collect();
        let total: f64 = values.iter().sum();
        let mut from = f64::from(START).to_radians();
        let slices: Vec<(f64, f64)> = values
            .iter()
            .map(|v| {
                let slice = (from, from + v / total * TAU);
                from = slice.1;
                slice
            })
            .collect();

        let centre = (ORIGIN.x + 110, ORIGIN.y + 110);
        let r = RADIUS as i32;
        let mut got = 0.0f64;
        for dy in -r - 3..=r + 3 {
            for dx in -r - 3..=r + 3 {
                let distance = f64::from(dx).hypot(f64::from(dy));
                let color = target.pixels.get(&(centre.0 + dx, centre.1 + dy));
                let Some(color) = color else {
                    // The rim may be rounded either way; the centre is left out.
                    if distance <= f64::from(r) - 1.0 && distance > 0.0 {
                        got = f64::INFINITY;
                    }
                    continue;
                };
                got = got.max(distance - f64::from(r));
                let Some(index) = COLORS[..slices.len()].iter().position(|c| c == color) else {
                    got = f64::INFINITY;
                    continue;
                };
                let (start, end) = slices[index];
                let p = (f64::from(dx), -f64::from(dy));
                if (p.1.atan2(p.0) - start).rem_euclid(TAU) > end - start {
                    got = got.max(ray_distance(p, start).min(ray_distance(p, end)));
                }
            }
        }
        for color in &COLORS[..slices.len()] {
            if target.of(*color).next().is_none() {
                got = f64::INFINITY;
            }
        }
        report("pie", set.name, &[("slice boundary", got, ONE_PIXEL)]);
    }

    data_sets!(check:
        #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: pie, small integers, integer-math: slice boundary 6.93 px at the rim")] small,
        #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: pie, large offset, small span, integer-math: slice boundary 6.78 px at the rim")] offset,
        #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: pie, above 32767, integer-math: slice boundary 6.79 px at the rim")] large,
        #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: pie, spans below 0.01, integer-math: slice boundary 6.74 px at the rim")] tiny,
        #[cfg_attr(all(feature = "integer-math", not(any(feature = "floating-point", feature = "libm-math", feature = "fixed-point", feature = "cordic-math"))), ignore = "known: pie, negative values, integer-math: slice boundary 6.78 px at the rim")] negative
    );
}
