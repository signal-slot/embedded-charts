//! Golden pixel baseline for long curve charts under every math backend.
//!
//! `curve_render_baseline` only draws curves of a few dozen interpolated
//! points. These cases sit just below, at, just above and far above 128
//! interpolated points, up to the 256-point limit, over the interpolation types,
//! open and closed curves and the two-point fallback. A curve of one point over
//! the limit fails and draws nothing.
//!
//! An open curve through `n` points has `(n - 1) * s + 1` interpolated points,
//! a closed one `n * s + 1`, with `s = max(subdivisions, 1)`.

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
    chart::{
        traits::{Chart, ChartConfig},
        CurveChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartError,
    math::interpolation::{InterpolationConfig, InterpolationType},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const W: usize = 160;
const H: usize = 96;

/// Color no chart draws; marks pixels left untouched.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
const RED: Rgb565 = Rgb565::new(31, 0, 0);

/// Fixed-size, alloc-free framebuffer.
struct Fb {
    px: [Rgb565; W * H],
}

impl Fb {
    fn new() -> Self {
        Self {
            px: [UNTOUCHED; W * H],
        }
    }
    /// FNV-1a over the raw color of every pixel, row by row.
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &color in &self.px {
            for byte in RawU16::from(color).into_inner().to_le_bytes() {
                h ^= u64::from(byte);
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        h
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
                self.px[p.y as usize * W + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    kind: InterpolationType,
    /// Number of data points
    points: u16,
    subdivisions: u32,
    closed: bool,
    /// Repeat the first data point as the last one
    repeat_first: bool,
}

const fn case(name: &'static str, kind: InterpolationType, points: u16, subdivisions: u32) -> Case {
    Case {
        name,
        kind,
        points,
        subdivisions,
        closed: false,
        repeat_first: false,
    }
}

const fn closed(c: Case, repeat_first: bool) -> Case {
    Case {
        closed: true,
        repeat_first,
        ..c
    }
}

use InterpolationType::{Bezier, CatmullRom, CubicSpline, Linear};

const CASES: [Case; 16] = [
    case("127 points, cubic", CubicSpline, 19, 7),
    case("127 points, one subdivision", CubicSpline, 127, 1),
    case("128 points, one subdivision", CubicSpline, 128, 1),
    case("128 points, no subdivision", Linear, 128, 0),
    case("129 points, cubic", CubicSpline, 17, 8),
    case("129 points, catmull-rom", CatmullRom, 17, 8),
    case("129 points, bezier", Bezier, 17, 8),
    case("129 points, linear", Linear, 17, 8),
    closed(case("121 points, closed cubic", CubicSpline, 15, 8), false),
    closed(case("129 points, closed cubic", CubicSpline, 16, 8), false),
    closed(case("129 points, closed bezier", Bezier, 16, 8), false),
    closed(case("129 points, closed ring", CatmullRom, 17, 8), true),
    closed(case("129 points, closed pair", CubicSpline, 2, 64), false),
    case("129 points, open pair", CubicSpline, 2, 128),
    case("249 points, cubic", CubicSpline, 32, 8),
    case("256 points, cubic", CubicSpline, 18, 15),
];

fn draw(c: Case, fb: &mut Fb) -> Result<(), ChartError> {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    let distinct = c.points - u16::from(c.repeat_first);
    for i in 0..c.points {
        let k = i % distinct;
        let y = f32::from((k * 7) % 23) + f32::from(k) * 0.125;
        data.push(Point2D::new(f32::from(k), y)).unwrap();
    }
    let mut chart = CurveChart::builder().line_color(RED).build().unwrap();
    // Not through the builder, which limits the subdivisions to 2..=32.
    chart.set_interpolation_config(
        InterpolationConfig::new(c.kind)
            .with_subdivisions(c.subdivisions)
            .with_closed(c.closed),
    );
    chart.draw(
        &data,
        &ChartConfig::default(),
        Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
        fb,
    )
}

/// Frame hashes in the order of [`CASES`]. One table for every math backend:
/// the interpolation computes in `f32`, and all five gave these values.
const PINS: [u64; 16] = [
    0x8c1c_565d_3f1d_7fe6,
    0xc248_aaf4_aa96_4126,
    0x8d96_2a09_24b4_6f05,
    0x8d96_2a09_24b4_6f05,
    0xd2c7_14e0_1009_f01d,
    0xf324_41da_97e2_ac9d,
    0xb3ce_e0f4_e850_8235,
    0x8edc_acd2_4659_1d5e,
    0xd424_4999_5379_6286,
    0xd837_f3fc_00d5_9235,
    0x1411_3dcb_476c_e00d,
    0xd837_f3fc_00d5_9235,
    0xd225_d482_272c_2dbe,
    0xa470_6c96_d268_7195,
    0x368b_deac_b4c8_49ed,
    0xd01c_028f_1c22_5716,
];

#[test]
fn long_curve_pixels_match_baseline() {
    let hashes = CASES.map(|c| {
        let mut fb = Fb::new();
        assert_eq!(draw(c, &mut fb), Ok(()), "{}", c.name);
        assert!(fb.px.contains(&RED), "{}: nothing drawn", c.name);
        fb.hash()
    });
    for ((c, hash), pin) in CASES.iter().zip(hashes).zip(PINS) {
        assert_eq!(hash, pin, "{}; all hashes: {hashes:#018x?}", c.name);
    }
}

#[test]
fn curves_over_the_limit_fail_and_draw_nothing() {
    for c in [
        case("257 points, open", CubicSpline, 33, 8),
        case("257 points, open pair", Linear, 2, 256),
        closed(case("257 points, closed", CubicSpline, 32, 8), false),
        case("huge subdivisions", CubicSpline, 3, u32::MAX),
    ] {
        let mut fb = Fb::new();
        assert_eq!(draw(c, &mut fb), Err(ChartError::MemoryFull), "{}", c.name);
        assert!(fb.px.iter().all(|&p| p == UNTOUCHED), "{}", c.name);
    }
}
