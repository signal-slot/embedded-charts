//! Results that must not change: conversions, pictures and sorted series, all
//! from fixed seeds. One line per block, so that a difference can be found.

use core::cmp::Ordering;
use core::fmt;

use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::math::NumericConversion;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::BinaryColor;

use crate::frame::{Frame, Rng, Sum, VIEWPORT};

type Series = StaticDataSeries<Point2D, 256>;

/// Runs everything.
///
/// # Errors
///
/// Only those of `out`.
pub fn run(out: &mut impl fmt::Write, frame: &mut Frame) -> fmt::Result {
    conversions(out)?;
    pictures(out, frame)?;
    sorts(out)
}

/// `f32` to `Number` and back, for the edges and 100,000 random bit patterns.
fn conversions(out: &mut impl fmt::Write) -> fmt::Result {
    const EDGES: [f32; 16] = [
        0.0,
        -0.0,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        f32::MIN,
        f32::MIN_POSITIVE,
        32_767.0,
        32_767.996,
        32_768.0,
        -32_768.0,
        -32_769.0,
        1.0 / 65_536.0,
        1.0 / 131_072.0,
        2_147_483.6,
    ];
    let mut rng = Rng::new(1);
    let mut sum = Sum::new();
    let mut count = 0;
    let random = (0..100_000).map(|i| {
        let bits = rng.next();
        // Every second one between 2^-20 and 2^20, where the backends round.
        f32::from_bits(if i % 2 == 0 {
            bits
        } else {
            (bits & 0x807f_ffff) | (107 + (bits >> 8) % 40) << 23
        })
    });
    for v in EDGES.into_iter().chain(random) {
        sum.add_f32(f32::from_number(core::hint::black_box(v).to_number()));
        count += 1;
    }
    writeln!(out, "SAME conversions count={count} sum={:08x}", sum.0)
}

/// A value of one of four sizes; now and then one that no chart can show.
fn value(rng: &mut Rng, size: u32) -> f32 {
    match rng.below(200) {
        0 => return f32::NAN,
        1 => return f32::INFINITY,
        2 => return -1.0e9,
        _ => {}
    }
    let v = rng.below(20_001) as f32 - 10_000.0;
    v * [0.000_1, 0.01, 1.0, 37.0][size as usize]
}

fn series(rng: &mut Rng) -> Series {
    let mut data = Series::new();
    let size = rng.below(4);
    let sorted = rng.below(4) != 0;
    for i in 0..1 + rng.below(40) {
        let x = if sorted {
            i as f32 * 1.25
        } else {
            value(rng, size)
        };
        let y = value(rng, size);
        let _ = data.push(Point2D::new(x, y));
    }
    data
}

fn axis(rng: &mut Rng, orientation: AxisOrientation) -> LinearAxis<f32, BinaryColor> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    let min = rng.below(100) as f32 - 50.0;
    LinearAxis::new(min, min + 0.5 + rng.below(90) as f32, orientation, position)
}

fn line(rng: &mut Rng, frame: &mut Frame) -> bool {
    let data = series(rng);
    let mut chart = LineChart::builder()
        .line_color(BinaryColor::On)
        .line_width(1 + rng.below(4))
        .smooth(rng.below(3) == 0)
        .smooth_subdivisions(2 + rng.below(8));
    if rng.below(3) == 0 {
        chart = chart.fill_area(BinaryColor::On);
    }
    if rng.below(3) == 0 {
        chart = chart.with_markers(MarkerStyle {
            shape: MarkerShape::Circle,
            size: 5,
            color: BinaryColor::On,
            visible: true,
        });
    }
    if rng.below(4) == 0 {
        chart = chart
            .with_x_axis(axis(rng, AxisOrientation::Horizontal))
            .with_y_axis(axis(rng, AxisOrientation::Vertical));
    }
    let Ok(chart) = chart.build() else {
        return false;
    };
    chart.draw(&data, chart.config(), VIEWPORT, frame).is_ok()
}

fn curve(rng: &mut Rng, frame: &mut Frame) -> bool {
    let data = series(rng);
    let kind = [
        InterpolationType::Linear,
        InterpolationType::CubicSpline,
        InterpolationType::CatmullRom,
        InterpolationType::Bezier,
    ][rng.below(4) as usize];
    let Ok(chart) = CurveChart::builder()
        .line_color(BinaryColor::On)
        .interpolation_type(kind)
        .subdivisions(2 + rng.below(8))
        .build()
    else {
        return false;
    };
    chart.draw(&data, chart.config(), VIEWPORT, frame).is_ok()
}

fn scatter(rng: &mut Rng, frame: &mut Frame) -> bool {
    let data = series(rng);
    let Ok(chart) = ScatterChart::builder()
        .point_color(BinaryColor::On)
        .point_size(1 + rng.below(6))
        .build()
    else {
        return false;
    };
    chart.draw(&data, chart.config(), VIEWPORT, frame).is_ok()
}

fn gauge(rng: &mut Rng, frame: &mut Frame) -> bool {
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    let _ = data.push(Point2D::new(0.0, rng.below(1200) as f32 * 0.1 - 10.0));
    let split = 1.0 + rng.below(98) as f32;
    let Ok(chart) = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(0.0, 100.0)
        .radius(10 + rng.below(22))
        .add_threshold_zone(0.0, split, BinaryColor::On)
        .add_threshold_zone(split, 100.0, BinaryColor::On)
        .build()
    else {
        return false;
    };
    chart.draw(&data, chart.config(), VIEWPORT, frame).is_ok()
}

fn error_bars(rng: &mut Rng, frame: &mut Frame) -> bool {
    let mut data = ErrorBarData::<16>::new();
    let size = rng.below(4);
    for i in 0..1 + rng.below(16) {
        let p = Point2D::new(i as f32, value(rng, size));
        let error = ErrorValue::symmetric(rng.below(500) as f32 * 0.01);
        let _ = data.push(ErrorPoint::new(p, error));
    }
    let Ok(bounds) = data.bounds() else {
        return false;
    };
    ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .build()
        .draw_with_bounds(&data, VIEWPORT, &bounds, frame)
        .is_ok()
}

/// 1,000 random pictures. A refused chart counts too, by its flag.
fn pictures(out: &mut impl fmt::Write, frame: &mut Frame) -> fmt::Result {
    type Draw = fn(&mut Rng, &mut Frame) -> bool;
    const KINDS: [(&str, Draw, u32); 5] = [
        ("line", line, 400),
        ("curve", curve, 200),
        ("scatter", scatter, 150),
        ("gauge", gauge, 100),
        ("error_bars", error_bars, 150),
    ];
    for (name, draw, count) in KINDS {
        let (mut sum, mut drawn) = (Sum::new(), 0);
        for case in 0..count {
            frame.clear();
            let ok = draw(&mut Rng::new(case), frame);
            sum.add(u32::from(ok));
            sum.add(frame.sum());
            drawn += u32::from(ok && frame.lit() > 0);
        }
        writeln!(
            out,
            "SAME {name} count={count} drawn={drawn} sum={:08x}",
            sum.0
        )?;
    }
    Ok(())
}

/// An x coordinate in the total order of IEEE 754: NaN has a place in it, and
/// -0 comes before 0.
#[derive(Clone, Copy)]
struct Total(f32);

impl Ord for Total {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// An x coordinate whose NaN equals everything. That is no valid `Ord`, so there
/// is no right result; it is only compared before and after the patch.
#[derive(Clone, Copy)]
struct Loose(f32);

impl Ord for Loose {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.partial_cmp(&other.0).unwrap_or(Ordering::Equal)
    }
}

macro_rules! from_ord {
    ($($t:ty)*) => {$(
        impl PartialOrd for $t {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }
        impl PartialEq for $t {
            fn eq(&self, other: &Self) -> bool {
                self.cmp(other) == Ordering::Equal
            }
        }
        impl Eq for $t {}
    )*};
}
from_ord!(Total Loose);

/// `y` holds the place before sorting, so that a swap of equal x shows.
#[derive(Clone, Copy, PartialEq)]
struct Sample<X>(X, u32);

impl<X: PartialOrd + Copy> DataPoint for Sample<X> {
    type X = X;
    type Y = u32;
    fn x(&self) -> X {
        self.0
    }
    fn y(&self) -> u32 {
        self.1
    }
    fn new(x: X, y: u32) -> Self {
        Self(x, y)
    }
}

/// Sorts `count` series of 0 to 256 points and prints their checksum. On the
/// host every result is also compared with the stable sort of the standard
/// library, unless `reference` is false.
fn sort_series<X: Ord + Copy>(
    out: &mut impl fmt::Write,
    name: &str,
    count: u32,
    reference: bool,
    make: fn(&mut Rng, u32) -> X,
    bits: fn(X) -> u32,
) -> fmt::Result {
    let mut sum = Sum::new();
    let mut wrong = 0;
    for case in 0..count {
        let mut rng = Rng::new(case);
        // Half of the series have few different x, so many equal ones.
        let range = [2, 5, 40, 1000, 1 << 20, 1 << 24][rng.below(6) as usize];
        let mut data = StaticDataSeries::<Sample<X>, 256>::new();
        for i in 0..rng.below(257) {
            let _ = data.push(Sample(make(&mut rng, range), i));
        }
        #[cfg(not(target_os = "none"))]
        let expected = {
            let mut points = data.as_slice().to_vec();
            if reference {
                points.sort_by_key(|p| p.0);
            }
            points
        };
        data.sort_by_x();
        #[cfg(not(target_os = "none"))]
        {
            let same = expected.iter().map(|p| p.1).eq(data.iter().map(|p| p.1));
            wrong += u32::from(reference && !same);
        }
        #[cfg(target_os = "none")]
        {
            wrong += u32::from(reference && !data.as_slice().is_sorted_by_key(|p| (p.0, p.1)));
        }
        for p in data.iter() {
            sum.add(bits(p.0));
            sum.add(p.1);
        }
    }
    writeln!(
        out,
        "SAME {name} count={count} wrong={wrong} sum={:08x}",
        sum.0
    )
}

/// 12,000 series in total, 10,000 of them with a defined order.
fn sorts(out: &mut impl fmt::Write) -> fmt::Result {
    fn float(rng: &mut Rng, range: u32) -> f32 {
        match rng.below(16) {
            0 => f32::NAN,
            1 => -f32::NAN,
            2 => -0.0,
            3 => 0.0,
            4 => f32::NEG_INFINITY,
            _ => rng.below(range) as f32 - range as f32 / 2.0,
        }
    }
    sort_series(
        out,
        "sort_i32",
        6000,
        true,
        |rng, range| rng.below(range) as i32 - 1,
        |x| x as u32,
    )?;
    sort_series(
        out,
        "sort_total_nan",
        4000,
        true,
        |rng, range| Total(float(rng, range)),
        |x| x.0.to_bits(),
    )?;
    sort_series(
        out,
        "sort_loose_nan",
        2000,
        false,
        |rng, range| Loose(float(rng, range)),
        |x| x.0.to_bits(),
    )
}
