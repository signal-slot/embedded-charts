//! Golden pixel baseline for the smoothed, area-filled line chart, one
//! expected value set per math backend, with and without anti-aliased lines.
//!
//! Each scenario renders into a framebuffer and pins an FNV-1a hash over
//! (x, y, color) of every pixel plus the lit-pixel count (pixels that differ
//! from the untouched sentinel). The expected values are chosen by cfg with
//! the backend precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`.
//! The anti-aliased scenarios need feature `anti-aliasing`, which implies
//! `floating-point`, so they have a single table. To regenerate values, run
//! the test; the failure message prints the observed table.

// Every test here needs a math backend; without one the helpers would be dead
// code, so the whole file is compiled out.
#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// Raw color value used for hashing.
trait Key: PixelColor {
    fn key(self) -> u32;
}
impl Key for Rgb565 {
    fn key(self) -> u32 {
        RawU16::from(self).into_inner() as u32
    }
}
impl Key for BinaryColor {
    fn key(self) -> u32 {
        (self == BinaryColor::On) as u32
    }
}

/// Heap-free framebuffer sized for the largest scenario (320x240).
struct Fb<C: Key> {
    px: [C; 320 * 240],
    w: usize,
    h: usize,
    init: C,
}

impl<C: Key> Fb<C> {
    fn new(w: usize, h: usize, init: C) -> Self {
        Self {
            px: [init; 320 * 240],
            w,
            h,
            init,
        }
    }
    /// (FNV-1a over x, y, raw color of every pixel, lit-pixel count).
    fn summary(&self) -> (u64, u32) {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut lit = 0;
        let mut eat = |b: u8| {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.px[y * self.w + x];
                if c != self.init {
                    lit += 1;
                }
                eat(x as u8);
                eat((x >> 8) as u8);
                eat(y as u8);
                eat((y >> 8) as u8);
                let k = c.key();
                eat(k as u8);
                eat((k >> 8) as u8);
            }
        }
        (hash, lit)
    }
}

impl<C: Key> OriginDimensions for Fb<C> {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
    }
}

impl<C: Key> DrawTarget for Fb<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < self.w && (p.y as usize) < self.h {
                self.px[p.y as usize * self.w + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

/// Twelve points with ups and downs, so the curve overshoots and the fill
/// has varying height.
const YS: [f32; 12] = [
    10.0, 40.0, 25.0, 60.0, 35.0, 80.0, 55.0, 20.0, 45.0, 90.0, 65.0, 30.0,
];

fn data() -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, y) in YS.iter().enumerate() {
        s.push(Point2D::new(i as f32, *y)).unwrap();
    }
    s
}

fn render<C>(w: usize, h: usize, init: C, chart: &LineChart<C>) -> (u64, u32)
where
    C: Key + From<Rgb565> + 'static,
{
    let mut fb = Fb::new(w, h, init);
    chart
        .draw(
            &data(),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(w as u32, h as u32)),
            &mut fb,
        )
        .unwrap();
    fb.summary()
}

const MONO_SENTINEL: BinaryColor = BinaryColor::Off;
const RGB_SENTINEL: Rgb565 = Rgb565::new(1, 2, 3);

fn mono(aa: bool) -> (u64, u32) {
    let b = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .smooth(true)
        .smooth_subdivisions(8)
        .fill_area(BinaryColor::On);
    #[cfg(feature = "anti-aliasing")]
    let b = if aa {
        b.anti_alias(BinaryColor::Off)
    } else {
        b
    };
    #[cfg(not(feature = "anti-aliasing"))]
    let _ = aa;
    render(128, 64, MONO_SENTINEL, &b.build().unwrap())
}

fn color(aa: bool) -> (u64, u32) {
    let b = LineChart::<Rgb565>::builder()
        .line_color(Rgb565::RED)
        .line_width(2)
        .smooth(true)
        .smooth_subdivisions(8)
        .fill_area(Rgb565::CSS_LIGHT_BLUE);
    #[cfg(feature = "anti-aliasing")]
    let b = if aa { b.anti_alias(RGB_SENTINEL) } else { b };
    #[cfg(not(feature = "anti-aliasing"))]
    let _ = aa;
    render(320, 240, RGB_SENTINEL, &b.build().unwrap())
}

const NAMES: [&str; 2] = ["mono 128x64 smoothed fill", "rgb 320x240 smoothed fill"];

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
fn plain() -> [(u64, u32); 2] {
    [mono(false), color(false)]
}

#[cfg(feature = "floating-point")]
const EXPECTED: [(u64, u32); 2] = [(0x7385e8cd40cb3ba4, 2369), (0xdc2001f74aa51b81, 33524)];

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const EXPECTED: [(u64, u32); 2] = [(0x7385e8cd40cb3ba4, 2369), (0xdc2001f74aa51b81, 33524)];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
const EXPECTED: [(u64, u32); 2] = [(0x7385e8cd40cb3ba4, 2369), (0xdc2001f74aa51b81, 33524)];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
const EXPECTED: [(u64, u32); 2] = [(0x7385e8cd40cb3ba4, 2369), (0xdc2001f74aa51b81, 33524)];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
const EXPECTED: [(u64, u32); 2] = [(0x7385e8cd40cb3ba4, 2369), (0xdc2001f74aa51b81, 33524)];

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[test]
fn smoothed_fill_pixels_are_pinned() {
    let got = plain();
    let mut table = std::string::String::new();
    for (i, g) in got.iter().enumerate() {
        table += &std::format!("    ({:#018x}, {}), // {}\n", g.0, g.1, NAMES[i]);
    }
    assert!(got == EXPECTED, "observed table:\n{table}");
}

#[cfg(feature = "anti-aliasing")]
const EXPECTED_AA: [(u64, u32); 2] = [(0x76e749e5e8952db5, 2422), (0x631f3b07f8722cde, 33700)];

#[cfg(feature = "anti-aliasing")]
#[test]
fn smoothed_fill_anti_aliased_pixels_are_pinned() {
    let got = [mono(true), color(true)];
    let mut table = std::string::String::new();
    for (i, g) in got.iter().enumerate() {
        table += &std::format!("    ({:#018x}, {}), // aa {}\n", g.0, g.1, NAMES[i]);
    }
    assert!(got == EXPECTED_AA, "observed table:\n{table}");
}
