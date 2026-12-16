//! Edge-case pixel baselines for the smoothed line (`LineChart::smooth(true)`),
//! one expected value set per math backend.
//!
//! Complements `smoothed_line_backends_baseline.rs` with cases it does not
//! cover: the 3-point minimum, 2 points (smoothing skipped), a series whose
//! interpolated length passes the 256-point limit, clipped spikes, markers,
//! area fill on a small target and (with `anti-aliasing`) AA over the raw
//! points. Each case pins an FNV-1a hash over (x, y, color) of every pixel and
//! the lit-pixel count, in a heap-free framebuffer. Expected values are chosen
//! by cfg with the precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`.
//! To regenerate a backend's values, run the test with that backend; the
//! failure message prints the observed table.

#![cfg(feature = "line")]
#![cfg_attr(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )),
    allow(dead_code)
)]

use embedded_charts::{
    chart::{
        line::{LineChart, MarkerShape, MarkerStyle},
        traits::{Chart, ChartBuilder, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartError,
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

fn series(pts: &[(f32, f32)]) -> Series {
    let mut s = Series::new();
    for &(x, y) in pts {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

/// Render and return (hash, lit, whether draw returned an error, and that
/// error's variant name).
fn render<C: Key + From<Rgb565> + 'static>(
    w: usize,
    h: usize,
    init: C,
    chart: &LineChart<C>,
    data: &Series,
) -> ((u64, u32), Option<&'static str>) {
    let mut fb = Fb::new(w, h, init);
    let r = chart.draw(
        data,
        &ChartConfig::default(),
        Rectangle::new(Point::zero(), Size::new(w as u32, h as u32)),
        &mut fb,
    );
    let err = match r {
        Ok(()) => None,
        Err(ChartError::MemoryFull) => Some("MemoryFull"),
        Err(_) => Some("other"),
    };
    (fb.summary(), err)
}

const MONO_SENTINEL: BinaryColor = BinaryColor::Off;
const RGB_SENTINEL: Rgb565 = Rgb565::new(1, 2, 3);

fn mono_chart(subdiv: u32) -> LineChart<BinaryColor> {
    LineChart::builder()
        .line_color(BinaryColor::On)
        .smooth(true)
        .smooth_subdivisions(subdiv)
        .build()
        .unwrap()
}

fn rgb_chart(subdiv: u32) -> LineChart<Rgb565> {
    LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .smooth(true)
        .smooth_subdivisions(subdiv)
        .build()
        .unwrap()
}

const THREE: [(f32, f32); 3] = [(0.0, 5.0), (1.0, 30.0), (2.0, 10.0)];
const SPIKES: [(f32, f32); 8] = [
    (0.0, 10.0),
    (1.0, 12.0),
    (2.0, 900.0),
    (3.0, 11.0),
    (4.0, -800.0),
    (5.0, 13.0),
    (6.0, 400.0),
    (7.0, 10.0),
];

fn long_series() -> Series {
    let mut s = Series::new();
    for i in 0..40 {
        let y = ((i * 37) % 23) as f32;
        s.push(Point2D::new(i as f32, y)).unwrap();
    }
    s
}

fn marker<C: PixelColor>(shape: MarkerShape, size: u32, color: C) -> MarkerStyle<C> {
    MarkerStyle {
        shape,
        size,
        color,
        visible: true,
    }
}

/// Number of cases that always exist.
const BASE: usize = 11;

fn base() -> [((u64, u32), Option<&'static str>); BASE] {
    let spikes = series(&SPIKES);
    [
        render(128, 64, MONO_SENTINEL, &mono_chart(8), &series(&THREE)),
        render(320, 240, RGB_SENTINEL, &rgb_chart(8), &series(&THREE)),
        render(128, 64, MONO_SENTINEL, &mono_chart(8), &series(&THREE[..2])),
        render(320, 240, RGB_SENTINEL, &rgb_chart(8), &series(&THREE[..2])),
        render(128, 64, MONO_SENTINEL, &mono_chart(8), &long_series()),
        render(320, 240, RGB_SENTINEL, &rgb_chart(8), &long_series()),
        render(128, 64, MONO_SENTINEL, &mono_chart(8), &spikes),
        render(320, 240, RGB_SENTINEL, &rgb_chart(4), &spikes),
        {
            let chart = LineChart::builder()
                .line_color(BinaryColor::On)
                .smooth(true)
                .with_markers(marker(MarkerShape::Circle, 5, BinaryColor::On))
                .build()
                .unwrap();
            render(128, 64, MONO_SENTINEL, &chart, &series(&SPIKES[..5]))
        },
        {
            let chart = LineChart::builder()
                .line_color(Rgb565::GREEN)
                .smooth(true)
                .smooth_subdivisions(6)
                .with_markers(marker(MarkerShape::Diamond, 7, Rgb565::RED))
                .build()
                .unwrap();
            render(320, 240, RGB_SENTINEL, &chart, &series(&THREE))
        },
        {
            let chart = LineChart::builder()
                .line_color(Rgb565::GREEN)
                .smooth(true)
                .fill_area(Rgb565::BLUE)
                .build()
                .unwrap();
            render(
                64,
                32,
                RGB_SENTINEL,
                &chart,
                &series(&[(0.0, 2.0), (1.0, 20.0), (2.0, 8.0), (3.0, 25.0), (4.0, 5.0)]),
            )
        },
    ]
}

const BASE_NAMES: [&str; BASE] = [
    "mono 3 points",
    "rgb 3 points",
    "mono 2 points (not smoothed)",
    "rgb 2 points (not smoothed)",
    "mono 40 points x8 (>256 interpolated)",
    "rgb 40 points x8 (>256 interpolated)",
    "mono spikes x8 (clipped)",
    "rgb spikes x4 (clipped)",
    "mono circle markers",
    "rgb diamond markers",
    "rgb 64x32 fill_area",
];

#[cfg(feature = "anti-aliasing")]
fn aa() -> [((u64, u32), Option<&'static str>); 2] {
    let pts = series(&[
        (0.0, 5.0),
        (1.0, 30.0),
        (2.0, 10.0),
        (3.0, 25.0),
        (4.0, 8.0),
    ]);
    let chart = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .smooth(true)
        .anti_alias(RGB_SENTINEL)
        .build()
        .unwrap();
    let a = render(320, 240, RGB_SENTINEL, &chart, &pts);
    let chart = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .smooth(true)
        .fill_area(Rgb565::BLUE)
        .anti_alias(RGB_SENTINEL)
        .build()
        .unwrap();
    let b = render(128, 64, RGB_SENTINEL, &chart, &pts);
    [a, b]
}

#[cfg(feature = "anti-aliasing")]
const AA_NAMES: [&str; 2] = [
    "rgb smooth + anti_alias",
    "rgb smooth + anti_alias + fill_area",
];

// ---- Pinned values, one table per active math backend ----

#[cfg(feature = "floating-point")]
const EXPECTED: [((u64, u32), Option<&str>); BASE] = [
    ((0xc88a81cfabe443c4, 109), None),             // mono 3 points
    ((0x376ae3da3376e779, 850), None),             // rgb 3 points
    ((0x30885c35de2cb015, 108), None),             // mono 2 points (not smoothed)
    ((0xe3322d28513ef167, 599), None),             // rgb 2 points (not smoothed)
    ((0xc78af9896c038725, 0), Some("MemoryFull")), // mono 40 points x8 (>256 interpolated)
    ((0xbf9dd537b0808ca5, 0), Some("MemoryFull")), // rgb 40 points x8 (>256 interpolated)
    ((0x826438ac4f66b91c, 139), None),             // mono spikes x8 (clipped)
    ((0x2fcd1db4760352ff, 1183), None),            // rgb spikes x4 (clipped)
    ((0x3588bc6c45d440a4, 197), None),             // mono circle markers
    ((0xda95ee9f3948208a, 489), None),             // rgb diamond markers
    ((0x96d654baa4fa9bd7, 297), None),             // rgb 64x32 fill_area
];
#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const EXPECTED: [((u64, u32), Option<&str>); BASE] = [
    ((0xc88a81cfabe443c4, 109), None),             // mono 3 points
    ((0x376ae3da3376e779, 850), None),             // rgb 3 points
    ((0x30885c35de2cb015, 108), None),             // mono 2 points (not smoothed)
    ((0xe3322d28513ef167, 599), None),             // rgb 2 points (not smoothed)
    ((0xc78af9896c038725, 0), Some("MemoryFull")), // mono 40 points x8 (>256 interpolated)
    ((0xbf9dd537b0808ca5, 0), Some("MemoryFull")), // rgb 40 points x8 (>256 interpolated)
    ((0x826438ac4f66b91c, 139), None),             // mono spikes x8 (clipped)
    ((0x2fcd1db4760352ff, 1183), None),            // rgb spikes x4 (clipped)
    ((0x3588bc6c45d440a4, 197), None),             // mono circle markers
    ((0xda95ee9f3948208a, 489), None),             // rgb diamond markers
    ((0x96d654baa4fa9bd7, 297), None),             // rgb 64x32 fill_area
];
#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
const EXPECTED: [((u64, u32), Option<&str>); BASE] = [
    ((0xc88a81cfabe443c4, 109), None),             // mono 3 points
    ((0x376ae3da3376e779, 850), None),             // rgb 3 points
    ((0x30885c35de2cb015, 108), None),             // mono 2 points (not smoothed)
    ((0xe3322d28513ef167, 599), None),             // rgb 2 points (not smoothed)
    ((0xc78af9896c038725, 0), Some("MemoryFull")), // mono 40 points x8 (>256 interpolated)
    ((0xbf9dd537b0808ca5, 0), Some("MemoryFull")), // rgb 40 points x8 (>256 interpolated)
    ((0x826438ac4f66b91c, 139), None),             // mono spikes x8 (clipped)
    ((0x2fcd1db4760352ff, 1183), None),            // rgb spikes x4 (clipped)
    ((0x3588bc6c45d440a4, 197), None),             // mono circle markers
    ((0xda95ee9f3948208a, 489), None),             // rgb diamond markers
    ((0x96d654baa4fa9bd7, 297), None),             // rgb 64x32 fill_area
];
#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
const EXPECTED: [((u64, u32), Option<&str>); BASE] = [
    ((0xc88a81cfabe443c4, 109), None),             // mono 3 points
    ((0x376ae3da3376e779, 850), None),             // rgb 3 points
    ((0x30885c35de2cb015, 108), None),             // mono 2 points (not smoothed)
    ((0xe3322d28513ef167, 599), None),             // rgb 2 points (not smoothed)
    ((0xc78af9896c038725, 0), Some("MemoryFull")), // mono 40 points x8 (>256 interpolated)
    ((0xbf9dd537b0808ca5, 0), Some("MemoryFull")), // rgb 40 points x8 (>256 interpolated)
    ((0x826438ac4f66b91c, 139), None),             // mono spikes x8 (clipped)
    ((0x2fcd1db4760352ff, 1183), None),            // rgb spikes x4 (clipped)
    ((0x3588bc6c45d440a4, 197), None),             // mono circle markers
    ((0xda95ee9f3948208a, 489), None),             // rgb diamond markers
    ((0x96d654baa4fa9bd7, 297), None),             // rgb 64x32 fill_area
];
#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
const EXPECTED: [((u64, u32), Option<&str>); BASE] = [
    ((0xc88a81cfabe443c4, 109), None),             // mono 3 points
    ((0xaac2fa3000b25eed, 850), None),             // rgb 3 points
    ((0x30885c35de2cb015, 108), None),             // mono 2 points (not smoothed)
    ((0xe3322d28513ef167, 599), None),             // rgb 2 points (not smoothed)
    ((0xc78af9896c038725, 0), Some("MemoryFull")), // mono 40 points x8 (>256 interpolated)
    ((0xbf9dd537b0808ca5, 0), Some("MemoryFull")), // rgb 40 points x8 (>256 interpolated)
    ((0xafd6dbf79ffabc75, 140), None),             // mono spikes x8 (clipped)
    ((0x722f40700092776f, 1183), None),            // rgb spikes x4 (clipped)
    ((0x03256981cdc25a45, 196), None),             // mono circle markers
    ((0x5f066cb4a2a94ae6, 489), None),             // rgb diamond markers
    ((0x96d654baa4fa9bd7, 297), None),             // rgb 64x32 fill_area
];

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[test]
fn smoothed_line_edge_cases_are_pinned() {
    let got = base();
    let mut table = std::string::String::new();
    for (i, g) in got.iter().enumerate() {
        table += &std::format!(
            "    (({:#018x}, {}), {:?}), // {}\n",
            (g.0).0,
            (g.0).1,
            g.1,
            BASE_NAMES[i]
        );
    }
    assert!(got == EXPECTED, "observed table:\n{table}");
}

/// The smoothed curve passing 256 interpolated points is rejected, not
/// truncated: `LineChart::draw` returns `MemoryFull` (pinned in the table
/// above too).
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[test]
fn smoothed_line_over_256_is_memory_full() {
    let got = base();
    assert_eq!(got[4].1, Some("MemoryFull"));
    assert_eq!(got[5].1, Some("MemoryFull"));
    // Everything else draws fine.
    for (i, g) in got.iter().enumerate() {
        if i != 4 && i != 5 {
            assert_eq!(g.1, None, "{}", BASE_NAMES[i]);
        }
    }
}

#[cfg(feature = "anti-aliasing")]
const AA_EXPECTED: [((u64, u32), Option<&str>); 2] = [
    ((0xa13d43f3226c7dc1, 2229), None), // rgb smooth + anti_alias
    ((0x7c827c42f4828db7, 2718), None), // rgb smooth + anti_alias + fill_area
];

/// With `anti_alias` the curve follows the raw points (not the Catmull-Rom
/// samples). Anti-aliasing implies `floating-point`.
#[cfg(feature = "anti-aliasing")]
#[test]
fn smoothed_line_anti_alias_is_pinned() {
    let got = aa();
    let mut table = std::string::String::new();
    for (i, g) in got.iter().enumerate() {
        table += &std::format!(
            "    (({:#018x}, {}), {:?}), // {}\n",
            (g.0).0,
            (g.0).1,
            g.1,
            AA_NAMES[i]
        );
    }
    assert!(got == AA_EXPECTED, "observed table:\n{table}");
}
