//! `CurveChart` passes through large, offset and tiny data on every math
//! backend: within one pixel of each data point, at the place `f64` arithmetic
//! puts it.
//!
//! The expected positions are computed here, so no golden hashes are needed.
//! Without axes a curve is scaled to the extent of the interpolated points,
//! overshoot included. So every interpolation type is checked on fixed axes,
//! and scaled to the data only where the test knows that extent itself.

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
        CurveChart, CurveChartBuilder,
    },
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::InterpolationType,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 128;
const H: usize = 96;

const BACKGROUND: Rgb565 = Rgb565::new(0, 0, 0);
const LINE: Rgb565 = Rgb565::new(31, 0, 0);

const SUBDIVISIONS: u32 = 8;

const TYPES: [InterpolationType; 4] = [
    InterpolationType::Linear,
    InterpolationType::CubicSpline,
    InterpolationType::CatmullRom,
    InterpolationType::Bezier,
];

struct Fb(Vec<Rgb565>);

impl Fb {
    /// Whether the line is drawn at most one pixel from `at`.
    fn line_near(&self, at: Point) -> bool {
        (-1..=1).any(|dx| {
            (-1..=1).any(|dy| {
                let (x, y) = (at.x + dx, at.y + dy);
                x >= 0
                    && y >= 0
                    && (x as usize) < W
                    && (y as usize) < H
                    && self.0[y as usize * W + x as usize] == LINE
            })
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

/// Up and down, so that a flattened or clipped curve misses points.
const ZIGZAG: [(&str, Data); 4] = [
    ("8..41", with_y([8.0, 30.0, 17.0, 41.0, 23.0])),
    (
        "16000..82000",
        with_y([16000.0, 60000.0, 34000.0, 82000.0, 46000.0]),
    ),
    (
        "100008..100041",
        with_y([100008.0, 100030.0, 100017.0, 100041.0, 100023.0]),
    ),
    (
        "0.00016..0.00082",
        with_y([0.00016, 0.00060, 0.00034, 0.00082, 0.00046]),
    ),
];

/// Equal steps: a cubic spline stays within the data, however it bends.
const RAMP: [(&str, Data); 4] = [
    ("8..41", with_y([8.0, 16.25, 24.5, 32.75, 41.0])),
    (
        "16000..82000",
        with_y([16000.0, 32500.0, 49000.0, 65500.0, 82000.0]),
    ),
    (
        "100008..100041",
        with_y([100008.0, 100016.25, 100024.5, 100032.75, 100041.0]),
    ),
    (
        "0.00016..0.00082",
        with_y([0.00016, 0.000325, 0.00049, 0.000655, 0.00082]),
    ),
];

type Range = (f64, f64);

fn extent(values: impl Iterator<Item = f64>) -> Range {
    values.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

fn data_extent(data: &Data) -> (Range, Range) {
    (
        extent(data.iter().map(|p| p.0 as f64)),
        extent(data.iter().map(|p| p.1 as f64)),
    )
}

/// The extent of the textbook uniform Catmull-Rom curve through `data`, the
/// end points repeated, sampled `SUBDIVISIONS` times per segment.
fn catmull_rom_extent(data: &Data) -> (Range, Range) {
    let at = |i: isize, t: f64, v: fn(&(f32, f32)) -> f32| {
        let [p0, p1, p2, p3] =
            [-1, 0, 1, 2].map(|o| v(&data[(i + o).clamp(0, data.len() as isize - 1) as usize]));
        let [p0, p1, p2, p3] = [p0 as f64, p1 as f64, p2 as f64, p3 as f64];
        0.5 * (2.0 * p1
            + (p2 - p0) * t
            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
            + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t * t * t)
    };
    let samples = |v: fn(&(f32, f32)) -> f32| {
        (0..data.len() as isize - 1).flat_map(move |i| {
            (0..=SUBDIVISIONS).map(move |j| at(i, j as f64 / SUBDIVISIONS as f64, v))
        })
    };
    (extent(samples(|p| p.0)), extent(samples(|p| p.1)))
}

/// The pixels `data` belongs on when the plot area spans `x` and `y`. `draw`
/// gets the default config and so the default margins.
fn expected(data: &Data, x: Range, y: Range) -> [Point; 5] {
    let m = Margins::default();
    let width = W as u32 - m.left - m.right;
    let height = H as u32 - m.top - m.bottom;
    let bottom = (m.top + height) as i32 - 1;
    data.map(|(px, py)| {
        Point::new(
            m.left as i32 + ((px as f64 - x.0) / (x.1 - x.0) * (width - 1) as f64) as i32,
            bottom - ((py as f64 - y.0) / (y.1 - y.0) * (height - 1) as f64) as i32,
        )
    })
}

fn builder(kind: InterpolationType) -> CurveChartBuilder<Rgb565> {
    CurveChart::builder()
        .line_color(LINE)
        .interpolation_type(kind)
        .subdivisions(SUBDIVISIONS)
}

/// Draws `data` and reports the data points the curve misses.
fn check(
    wrong: &mut String,
    name: &str,
    builder: CurveChartBuilder<Rgb565>,
    data: &Data,
    (x, y): (Range, Range),
) {
    let chart = builder.build().unwrap();
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for &(px, py) in data {
        series.push(Point2D::new(px, py)).unwrap();
    }
    let mut fb = Fb(vec![BACKGROUND; W * H]);
    chart
        .draw(
            &series,
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
            &mut fb,
        )
        .unwrap();
    for want in expected(data, x, y) {
        if !fb.line_near(want) {
            *wrong += &format!("\n{name}: the curve misses {want:?}");
        }
    }
}

/// Fixed axes, wider than the data so that no data point is under an axis line.
/// Where the pixels belong does not depend on the interpolation.
fn on_axes(kind: InterpolationType, cases: &[(&str, Data)]) {
    let mut wrong = String::new();
    for &(name, data) in cases {
        let (_, (lo, hi)) = data_extent(&data);
        let pad = (hi - lo) * 0.25;
        let x = (-0.5, 4.5);
        let y = ((lo - pad) as f32, (hi + pad) as f32);
        let chart = builder(kind)
            .with_x_axis(LinearAxis::new(
                x.0,
                x.1,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ))
            .with_y_axis(LinearAxis::new(
                y.0,
                y.1,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ));
        let ranges = ((x.0 as f64, x.1 as f64), (y.0 as f64, y.1 as f64));
        check(&mut wrong, name, chart, &data, ranges);
    }
    assert!(wrong.is_empty(), "{kind:?}:{wrong}");
}

#[test]
fn linear_on_axes() {
    on_axes(TYPES[0], &ZIGZAG);
}

#[test]
fn cubic_spline_on_axes() {
    on_axes(TYPES[1], &ZIGZAG);
}

#[test]
fn catmull_rom_on_axes() {
    on_axes(TYPES[2], &ZIGZAG);
}

#[test]
fn bezier_on_axes() {
    let [small, _, offset, tiny] = ZIGZAG;
    on_axes(TYPES[3], &[small, offset, tiny]);
}

#[test]
#[ignore = "Bezier control points mix x and y units (curve.rs, interpolate_into): \
            with y steps of tens of thousands the x offsets are thousands of x units, \
            and line.rs skips segments that long; fix is item curve-bezier-units"]
fn bezier_on_axes_large_values() {
    let [_, large, _, _] = ZIGZAG;
    on_axes(TYPES[3], &[large]);
}

#[test]
fn linear_scaled_to_the_data() {
    let mut wrong = String::new();
    for (name, data) in ZIGZAG {
        let ranges = data_extent(&data);
        check(&mut wrong, name, builder(TYPES[0]), &data, ranges);
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn cubic_spline_scaled_to_the_data() {
    let mut wrong = String::new();
    for (name, data) in RAMP {
        let ranges = data_extent(&data);
        check(&mut wrong, name, builder(TYPES[1]), &data, ranges);
    }
    assert!(wrong.is_empty(), "{wrong}");
}

#[test]
fn catmull_rom_scaled_to_the_curve() {
    let mut wrong = String::new();
    for (name, data) in ZIGZAG {
        let ranges = catmull_rom_extent(&data);
        check(&mut wrong, name, builder(TYPES[2]), &data, ranges);
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// Without tension the control points are the midpoints of the segments.
#[test]
fn bezier_without_tension_scaled_to_the_data() {
    let mut wrong = String::new();
    for (name, data) in ZIGZAG {
        let ranges = data_extent(&data);
        check(
            &mut wrong,
            name,
            builder(TYPES[3]).tension(0.0),
            &data,
            ranges,
        );
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// On equal steps a Bezier curve should stay within the data too.
#[test]
#[ignore = "Bezier control points mix x and y units (curve.rs, interpolate_into): \
            the curve leaves the data and widens the scale; fix is item curve-bezier-units"]
fn bezier_scaled_to_the_data() {
    let mut wrong = String::new();
    for (name, data) in RAMP {
        let ranges = data_extent(&data);
        check(&mut wrong, name, builder(TYPES[3]), &data, ranges);
    }
    assert!(wrong.is_empty(), "{wrong}");
}
