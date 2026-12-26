//! `LineChart` keeps the shape of large, offset and tiny data on every math
//! backend: each value must reach the screen at the pixel `f32` arithmetic
//! puts it on, within one pixel.
//!
//! The expected positions are computed here, so no golden hashes are needed.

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
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 128;
const H: usize = 96;

const BACKGROUND: Rgb565 = Rgb565::new(0, 0, 0);
const LINE: Rgb565 = Rgb565::new(31, 0, 0);
const FILL: Rgb565 = Rgb565::new(0, 0, 31);
const MARKER: Rgb565 = Rgb565::new(0, 63, 0);

/// A 101x81 plot area at (12, 6).
const MARGINS: Margins = Margins::new(6, 15, 9, 12);
const LEFT: i32 = 12;
const BOTTOM: i32 = 86;
const WIDTH: f32 = 101.0;
const HEIGHT: f32 = 81.0;

struct Fb(Vec<Rgb565>);

impl Fb {
    fn has(&self, at: Point, wanted: impl Fn(Rgb565) -> bool) -> bool {
        at.x >= 0
            && at.y >= 0
            && (at.x as usize) < W
            && (at.y as usize) < H
            && wanted(self.0[at.y as usize * W + at.x as usize])
    }
    fn pixels(&self, wanted: Rgb565) -> Vec<Point> {
        (0..W * H)
            .filter(|&i| self.0[i] == wanted)
            .map(|i| Point::new((i % W) as i32, (i / W) as i32))
            .collect()
    }
    /// Whether a `wanted` pixel is at most one pixel from `at`.
    fn near(&self, at: Point, wanted: impl Fn(Rgb565) -> bool + Copy) -> bool {
        (-1..=1).any(|dx| (-1..=1).any(|dy| self.has(at + Point::new(dx, dy), wanted)))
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

type Data = [(f32, f32); 5];

const fn with_y(y: [f32; 5]) -> Data {
    [
        (0.0, y[0]),
        (1.0, y[1]),
        (2.0, y[2]),
        (3.0, y[3]),
        (4.0, y[4]),
    ]
}

const SMALL: Data = with_y([8.0, 30.0, 17.0, 41.0, 23.0]);
const LARGE: Data = with_y([16000.0, 60000.0, 34000.0, 82000.0, 46000.0]);
const OFFSET: Data = with_y([100008.0, 100030.0, 100017.0, 100041.0, 100023.0]);
const TINY: Data = with_y([0.00016, 0.00060, 0.00034, 0.00082, 0.00046]);
/// The same for x: a large offset, and steps below a thousandth.
const OFFSET_X: Data = [
    (100000.0, 8.0),
    (100001.0, 30.0),
    (100002.0, 17.0),
    (100003.0, 41.0),
    (100004.0, 23.0),
];
const TINY_X: Data = [
    (0.0001, 8.0),
    (0.0002, 30.0),
    (0.0003, 17.0),
    (0.0004, 41.0),
    (0.0005, 23.0),
];

const ALL: [(&str, Data); 6] = [
    ("8..41", SMALL),
    ("16000..82000", LARGE),
    ("100008..100041", OFFSET),
    ("0.00016..0.00082", TINY),
    ("x 100000..100004", OFFSET_X),
    ("x 0.0001..0.0005", TINY_X),
];

type Range = (f32, f32);

fn extent(values: impl Iterator<Item = f32> + Clone) -> Range {
    (
        values.clone().fold(f32::MAX, f32::min),
        values.fold(f32::MIN, f32::max),
    )
}

/// The pixels `data` belongs on when the axes span `x` and `y`.
fn expected(data: &Data, x: Range, y: Range) -> [Point; 5] {
    data.map(|(px, py)| {
        Point::new(
            LEFT + ((px - x.0) / (x.1 - x.0) * (WIDTH - 1.0)) as i32,
            BOTTOM - ((py - y.0) / (y.1 - y.0) * (HEIGHT - 1.0)) as i32,
        )
    })
}

fn expected_from_data(data: &Data) -> [Point; 5] {
    expected(
        data,
        extent(data.iter().map(|p| p.0)),
        extent(data.iter().map(|p| p.1)),
    )
}

fn builder() -> LineChartBuilder<Rgb565> {
    LineChart::builder().line_color(LINE).margins(MARGINS)
}

fn markers() -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape: MarkerShape::Square,
        size: 1,
        color: MARKER,
        visible: true,
    }
}

fn render(builder: LineChartBuilder<Rgb565>, data: &Data) -> Fb {
    let chart = builder.build().unwrap();
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(x, y) in data {
        series.push(Point2D::new(x, y)).unwrap();
    }
    let config: &ChartConfig<Rgb565> = chart.config();
    let mut fb = Fb(vec![BACKGROUND; W * H]);
    chart
        .draw(
            &series,
            config,
            Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
            &mut fb,
        )
        .unwrap();
    fb
}

/// Collects every case whose markers are not where expected, then fails once.
fn check_markers(cases: &[(&str, Fb, [Point; 5])]) {
    let mut wrong = String::new();
    for (name, fb, want) in cases {
        let got = fb.pixels(MARKER);
        let close = |a: &Point, b: &Point| (a.x - b.x).abs() <= 1 && (a.y - b.y).abs() <= 1;
        // The points are far apart, so this pairs them one to one.
        let ok = got.len() == want.len() && want.iter().all(|w| got.iter().any(|g| close(g, w)));
        if !ok {
            wrong += &format!("\n{name}: markers {got:?}, expected {want:?}");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn markers_sit_where_the_values_belong() {
    let cases = ALL.map(|(name, data)| {
        let fb = render(builder().with_markers(markers()), &data);
        (name, fb, expected_from_data(&data))
    });
    check_markers(&cases);
}

#[test]
fn axis_ranges_keep_their_precision() {
    let x_axis =
        |min, max| LinearAxis::new(min, max, AxisOrientation::Horizontal, AxisPosition::Bottom);
    let y_axis =
        |min, max| LinearAxis::new(min, max, AxisOrientation::Vertical, AxisPosition::Left);
    // Wider than the data, so no marker is under an axis line.
    let cases = [
        ("16000..82000", LARGE, (-1.0, 5.0), (10000.0, 90000.0)),
        ("100008..100041", OFFSET, (-1.0, 5.0), (100000.0, 100050.0)),
        ("0.00016..0.00082", TINY, (-1.0, 5.0), (0.0001, 0.0009)),
        (
            "x 100000..100004",
            OFFSET_X,
            (99999.0, 100005.0),
            (0.0, 50.0),
        ),
    ]
    .map(|(name, data, x, y)| {
        let chart = builder()
            .with_markers(markers())
            .with_x_axis(x_axis(x.0, x.1))
            .with_y_axis(y_axis(y.0, y.1));
        (name, render(chart, &data), expected(&data, x, y))
    });
    check_markers(&cases);
}

/// Checks that the line, smoothed or not, goes through every data point.
fn check_line(make: impl Fn() -> LineChartBuilder<Rgb565>) {
    let mut wrong = String::new();
    for (name, data) in ALL {
        let fb = render(make(), &data);
        for want in expected_from_data(&data) {
            // Anti-aliased pixels are blends of the line colour.
            if !fb.near(want, |c| c.r() > 8) {
                wrong += &format!("\n{name}: the line misses {want:?}");
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn line_goes_through_the_values() {
    check_line(builder);
}

#[test]
fn smoothed_line_goes_through_the_values() {
    check_line(|| builder().smooth(true));
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_line_goes_through_the_values() {
    check_line(|| builder().anti_alias(BACKGROUND));
}

#[test]
fn area_fill_reaches_up_to_the_values() {
    let mut wrong = String::new();
    for (name, data) in ALL {
        let fb = render(builder().fill_area(FILL), &data);
        for want in expected_from_data(&data) {
            let top = (0..H as i32).find(|&y| fb.has(Point::new(want.x, y), |c| c != BACKGROUND));
            // Above a low point the line itself climbs up to two rows within
            // the column.
            if !top.is_some_and(|y| (want.y - 2..=want.y + 1).contains(&y)) {
                wrong += &format!(
                    "\n{name}: column {} starts at {top:?}, not {want:?}",
                    want.x
                );
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// NaN, infinite values, ranges wider than `f32` and a zero range draw
/// without a panic.
#[test]
fn non_finite_and_overflowing_values_do_not_panic() {
    for data in [
        with_y([1.0, f32::NAN, 2.0, 3.0, 4.0]),
        with_y([1.0, f32::INFINITY, 2.0, f32::NEG_INFINITY, 4.0]),
        with_y([f32::MIN, f32::MAX, 0.0, 1.0, 2.0]),
        with_y([7.0; 5]),
    ] {
        render(builder().with_markers(markers()), &data);
        render(builder().smooth(true).fill_area(FILL), &data);
    }
}
