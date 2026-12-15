//! Golden pixel baseline for smoothed line charts, one expected value set per
//! math backend.
//!
//! Each scenario renders a `LineChart` with `.smooth(true)` into a
//! framebuffer and pins an FNV-1a hash over (x, y, color) of every pixel plus
//! the lit-pixel count (pixels that differ from the untouched sentinel). The
//! Catmull-Rom interpolation differs between math backends, so the expected
//! values are chosen by cfg with the backend precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`.
//!
//! The long series is the 32 points of the `line32` scenario in
//! `tests/stack-usage/src/main.rs`. Smoothing is available under all five
//! backends, so none is gated out.
//!
//! To regenerate a backend's values, run the test with that backend; the
//! failure message prints the observed table.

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
        line::LineChart,
        traits::{Chart, ChartBuilder},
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

type Series = StaticDataSeries<Point2D, 256>;

/// The `line32` series of tests/stack-usage/src/main.rs, first `n` points.
fn series(n: u8) -> Series {
    let mut data = Series::new();
    for i in 0..n {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn render<C>(w: usize, h: usize, init: C, chart: &LineChart<C>, data: &Series) -> (u64, u32)
where
    C: Key + From<Rgb565> + 'static,
{
    let mut fb = Fb::new(w, h, init);
    chart
        .draw(
            data,
            chart.config(),
            Rectangle::new(Point::zero(), Size::new(w as u32, h as u32)),
            &mut fb,
        )
        .unwrap();
    fb.summary()
}

const MONO_SENTINEL: BinaryColor = BinaryColor::Off;
const RGB_SENTINEL: Rgb565 = Rgb565::new(1, 2, 3);

fn mono(n: u8) -> (u64, u32) {
    let chart = LineChart::builder()
        .line_color(BinaryColor::On)
        .smooth(true)
        .build()
        .unwrap();
    render(128, 64, MONO_SENTINEL, &chart, &series(n))
}

fn color(n: u8, fill: bool, subdivisions: Option<u32>) -> (u64, u32) {
    let mut b = LineChart::builder().line_color(Rgb565::RED).smooth(true);
    if fill {
        b = b.fill_area(Rgb565::BLUE);
    }
    if let Some(s) = subdivisions {
        b = b.smooth_subdivisions(s);
    }
    let chart = b.build().unwrap();
    render(320, 240, RGB_SENTINEL, &chart, &series(n))
}

// 32 points at 16 subdivisions would exceed the 256-point capacity of the
// interpolated curve, so that scenario uses 16 points (241 curve points).
const NAMES: [&str; 6] = [
    "mono 32 points",
    "rgb 32 points",
    "rgb 32 points fill_area",
    "rgb 16 points subdivisions 16",
    "mono 3 points",
    "rgb 3 points",
];

fn all() -> [(u64, u32); 6] {
    [
        mono(32),
        color(32, false, None),
        color(32, true, None),
        color(16, false, Some(16)),
        mono(3),
        color(3, false, None),
    ]
}

// ---- Pinned values, one table per active math backend ----
//
// The Catmull-Rom interpolation uses no trigonometry, so the floating-point,
// libm, fixed-point and cordic tables are identical; integer-math rounds
// differently and has its own.

#[cfg(feature = "floating-point")]
const EXPECTED: [(u64, u32); 6] = [
    (0x0319b762bb64dc2c, 403),   // mono 32 points
    (0x1462d0e6fc146f8d, 2000),  // rgb 32 points
    (0x23cf9e67ea72d73d, 37188), // rgb 32 points fill_area
    (0x64acb4a2d73284cd, 1148),  // rgb 16 points subdivisions 16
    (0x9a22a1edd6522645, 108),   // mono 3 points
    (0xc110fff952c188b5, 300),   // rgb 3 points
];

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const EXPECTED: [(u64, u32); 6] = [
    (0x0319b762bb64dc2c, 403),   // mono 32 points
    (0x1462d0e6fc146f8d, 2000),  // rgb 32 points
    (0x23cf9e67ea72d73d, 37188), // rgb 32 points fill_area
    (0x64acb4a2d73284cd, 1148),  // rgb 16 points subdivisions 16
    (0x9a22a1edd6522645, 108),   // mono 3 points
    (0xc110fff952c188b5, 300),   // rgb 3 points
];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
const EXPECTED: [(u64, u32); 6] = [
    (0x0319b762bb64dc2c, 403),   // mono 32 points
    (0x1462d0e6fc146f8d, 2000),  // rgb 32 points
    (0x23cf9e67ea72d73d, 37188), // rgb 32 points fill_area
    (0x64acb4a2d73284cd, 1148),  // rgb 16 points subdivisions 16
    (0x9a22a1edd6522645, 108),   // mono 3 points
    (0xc110fff952c188b5, 300),   // rgb 3 points
];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
const EXPECTED: [(u64, u32); 6] = [
    (0x0319b762bb64dc2c, 403),   // mono 32 points
    (0x1462d0e6fc146f8d, 2000),  // rgb 32 points
    (0x23cf9e67ea72d73d, 37188), // rgb 32 points fill_area
    (0x64acb4a2d73284cd, 1148),  // rgb 16 points subdivisions 16
    (0x9a22a1edd6522645, 108),   // mono 3 points
    (0xc110fff952c188b5, 300),   // rgb 3 points
];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
const EXPECTED: [(u64, u32); 6] = [
    (0xbe5354174838f065, 402),   // mono 32 points
    (0x77b9e4d2efc0777d, 2000),  // rgb 32 points
    (0xd99a5fe62ba85b4d, 37086), // rgb 32 points fill_area
    (0x068acc9846596cb6, 1149),  // rgb 16 points subdivisions 16
    (0x9a22a1edd6522645, 108),   // mono 3 points
    (0x9e76869f955139d5, 300),   // rgb 3 points
];

#[test]
fn smoothed_line_pixels_are_pinned() {
    let got = all();
    let mut table = std::string::String::new();
    for (i, g) in got.iter().enumerate() {
        table += &std::format!("    ({:#018x}, {}), // {}\n", g.0, g.1, NAMES[i]);
    }
    assert!(got == EXPECTED, "observed table:\n{table}");
}

/// 32 points at 16 subdivisions overflow the 256-point curve capacity; the
/// smoothed path reports `MemoryFull` instead of drawing.
#[test]
fn smoothed_line_over_capacity_is_memory_full() {
    let chart = LineChart::builder()
        .line_color(BinaryColor::On)
        .smooth(true)
        .smooth_subdivisions(16)
        .build()
        .unwrap();
    let mut fb = Fb::new(128, 64, MONO_SENTINEL);
    let r = chart.draw(
        &series(32),
        chart.config(),
        Rectangle::new(Point::zero(), Size::new(128, 64)),
        &mut fb,
    );
    assert_eq!(r, Err(embedded_charts::error::ChartError::MemoryFull));
}
