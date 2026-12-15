//! Golden pixel baseline for curve charts, one hash per math backend.
//!
//! The hash constants below pin the rendering with anti-aliasing OFF (the
//! default). A default (`None`) anti-alias option must leave the output
//! byte-for-byte unchanged, so this test must pass both with and without
//! `--all-features`.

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
        curve::CurveChart,
        traits::{Chart, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::InterpolationType,
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const W: usize = 64;
const H: usize = 64;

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
    fn get(&self, x: usize, y: usize) -> Rgb565 {
        self.px[y * W + x]
    }
    /// FNV-1a over (x, y, raw color) of every pixel.
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..H {
            for x in 0..W {
                eat(x as u8);
                eat(y as u8);
                let raw: u16 = RawU16::from(self.get(x, y)).into_inner();
                eat(raw as u8);
                eat((raw >> 8) as u8);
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

const W2: u32 = W as u32;

fn data() -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (x, y) in [
        (0.0f32, 2.0f32),
        (1.0, 6.0),
        (2.0, 3.0),
        (3.0, 8.0),
        (4.0, 5.0),
        (5.0, 7.0),
    ] {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

fn render(kind: InterpolationType, width: u32) -> Fb {
    let chart = CurveChart::builder()
        .line_color(RED)
        .line_width(width)
        .interpolation_type(kind)
        .subdivisions(8)
        .build()
        .unwrap();
    let mut fb = Fb::new();
    chart
        .draw(
            &data(),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(W2, H as u32)),
            &mut fb,
        )
        .unwrap();
    fb
}

/// The hashes differ per active backend (precedence as in Cargo.toml).
#[cfg(feature = "floating-point")]
const PINS: [u64; 2] = [0x55921bd5e1c955b5, 0x28a7b96872fba052];
#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const PINS: [u64; 2] = [0x55921bd5e1c955b5, 0x28a7b96872fba052];
#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
const PINS: [u64; 2] = [0xa21ab734396f4cf9, 0x28a7b96872fba052];
#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
const PINS: [u64; 2] = [0x55921bd5e1c955b5, 0x28a7b96872fba052];
#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
const PINS: [u64; 2] = [0xdccc88989f066735, 0x3cafcb934e86910a];

#[test]
fn curve_pixels_match_baseline() {
    let a = render(InterpolationType::CubicSpline, 1);
    let b = render(InterpolationType::CatmullRom, 2);
    assert_eq!(a.hash(), PINS[0], "cubic spline, 1px");
    assert_eq!(b.hash(), PINS[1], "catmull-rom, 2px");
}
