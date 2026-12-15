//! Golden pixel baseline for the anti-aliased line, pie, donut and scatter
//! paths (`.anti_alias(background)` on the builders).
//!
//! Each scenario renders into a heap-free framebuffer and pins an FNV-1a
//! hash over (x, y, color) of every pixel plus the lit-pixel count (pixels
//! that differ from the untouched sentinel).
//!
//! Only one backend's values exist: the `anti-aliasing` feature implies
//! `floating-point`, which has top math-backend precedence, so these paths
//! can only ever run under the micromath floating-point backend and the test
//! is gated on `anti-aliasing` (plus `line`/`pie`/`scatter`).
//!
//! `BinaryColor` satisfies `AntiAlias::over` (`Into<Rgb888>` and
//! `Rgb888: Into<C>`), so the 128x64 scenarios use real `BinaryColor` with
//! Off as background. Data: `line32` and `pie5` of `tests/stack-usage`.
//! To regenerate, run the test; the failure message prints the table.

#![cfg(all(
    feature = "anti-aliasing",
    feature = "line",
    feature = "pie",
    feature = "scatter"
))]

use embedded_charts::{
    chart::{
        line::LineChart,
        pie::PieChart,
        scatter::{BorderStyle, PointShape, ScatterChart},
        traits::{Chart, ChartBuilder},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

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

const MONO_SENTINEL: BinaryColor = BinaryColor::Off;
const RGB_SENTINEL: Rgb565 = Rgb565::new(1, 2, 3);
/// Background the anti-aliasing blends against in the Rgb565 scenarios.
const RGB_BG: Rgb565 = Rgb565::new(0, 0, 0);

fn line32() -> Series {
    let mut data = Series::new();
    for i in 0..32u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn pie5() -> Series {
    let mut data = Series::new();
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        data.push(Point2D::new(i as f32 + 1.0, *v)).unwrap();
    }
    data
}

fn render<C: Key>(
    w: usize,
    h: usize,
    init: C,
    draw: impl FnOnce(&mut Fb<C>, Rectangle) -> embedded_charts::error::ChartResult<()>,
) -> (u64, u32) {
    let mut fb = Fb::new(w, h, init);
    let vp = Rectangle::new(Point::zero(), Size::new(w as u32, h as u32));
    draw(&mut fb, vp).unwrap();
    fb.summary()
}

fn aa_line_bw() -> (u64, u32) {
    let c = LineChart::builder()
        .line_color(BinaryColor::On)
        .line_width(2)
        .anti_alias(BinaryColor::Off)
        .build()
        .unwrap();
    render(128, 64, MONO_SENTINEL, |fb, vp| {
        c.draw(&line32(), c.config(), vp, fb)
    })
}

fn aa_line_565(width: u32) -> (u64, u32) {
    let c = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(width)
        .anti_alias(RGB_BG)
        .build()
        .unwrap();
    render(320, 240, RGB_SENTINEL, |fb, vp| {
        c.draw(&line32(), c.config(), vp, fb)
    })
}

fn aa_pie_bw(inner: Option<u32>) -> (u64, u32) {
    let mut b = PieChart::builder()
        .radius(28)
        .colors(&[BinaryColor::On, BinaryColor::Off])
        .anti_alias(BinaryColor::Off);
    if let Some(i) = inner {
        b = b.donut(i);
    }
    render(128, 64, MONO_SENTINEL, |fb, vp| {
        let c = b.build().unwrap();
        c.draw(&pie5(), c.config(), vp, fb)
    })
}

fn aa_pie_565(inner: Option<u32>) -> (u64, u32) {
    let mut b = PieChart::builder()
        .radius(100)
        .colors(&[
            Rgb565::RED,
            Rgb565::GREEN,
            Rgb565::BLUE,
            Rgb565::YELLOW,
            Rgb565::CYAN,
        ])
        .anti_alias(RGB_BG);
    if let Some(i) = inner {
        b = b.donut(i);
    }
    render(320, 240, RGB_SENTINEL, |fb, vp| {
        let c = b.build().unwrap();
        c.draw(&pie5(), c.config(), vp, fb)
    })
}

fn aa_scatter_bw() -> (u64, u32) {
    let c = ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_size(6)
        .point_color(BinaryColor::On)
        .point_border(BorderStyle {
            color: BinaryColor::On,
            width: 1,
        })
        .anti_alias(BinaryColor::Off)
        .build()
        .unwrap();
    render(128, 64, MONO_SENTINEL, |fb, vp| {
        c.draw(&line32(), c.config(), vp, fb)
    })
}

fn aa_scatter_565(border: bool) -> (u64, u32) {
    let mut b = ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_size(6)
        .point_color(Rgb565::RED)
        .anti_alias(RGB_BG);
    if border {
        b = b.point_border(BorderStyle {
            color: Rgb565::WHITE,
            width: 1,
        });
    }
    render(320, 240, RGB_SENTINEL, |fb, vp| {
        let c = b.build().unwrap();
        c.draw(&line32(), c.config(), vp, fb)
    })
}

const NAMES: [&str; 12] = [
    "aa_line_bw",
    "aa_line_565",
    "aa_line_w1_565",
    "aa_pie_bw",
    "aa_pie_565",
    "aa_donut_bw",
    "aa_donut_565",
    "aa_scatter_bw",
    "aa_scatter_565",
    "aa_scatter_noborder_565",
    "aa_pie_bw_again",
    "aa_scatter_bw_again",
];

fn all() -> [(u64, u32); 12] {
    [
        aa_line_bw(),
        aa_line_565(2),
        aa_line_565(1),
        aa_pie_bw(None),
        aa_pie_565(None),
        aa_pie_bw(Some(14)),
        aa_pie_565(Some(50)),
        aa_scatter_bw(),
        aa_scatter_565(true),
        aa_scatter_565(false),
        // Determinism check: the same scenario twice must hash equally.
        aa_pie_bw(None),
        aa_scatter_bw(),
    ]
}

/// Expected (hash, lit) per scenario, in `NAMES` order. The two trailing
/// entries repeat `aa_pie_bw` and `aa_scatter_bw`.
const EXPECTED: [(u64, u32); 12] = [
    (0x8785a87fa45498b5, 764),   // aa_line_bw
    (0x5592364f7297f8cc, 5736),  // aa_line_565
    (0x5b2dbd7dcd9c68da, 3881),  // aa_line_w1_565
    (0xad9aa8f0d540bd44, 1481),  // aa_pie_bw
    (0x82d1d8672c3fc278, 31725), // aa_pie_565
    (0xb9675a74789a8885, 1718),  // aa_donut_bw
    (0x5ed6b5a56ff2149c, 31725), // aa_donut_565
    (0x8d5f127caa343be5, 1024),  // aa_scatter_bw
    (0xba4b7ed312101c65, 1024),  // aa_scatter_565
    (0x8bb073d4b563baf5, 1024),  // aa_scatter_noborder_565
    (0xad9aa8f0d540bd44, 1481),  // aa_pie_bw_again
    (0x8d5f127caa343be5, 1024),  // aa_scatter_bw_again
];

#[test]
fn aa_chart_output_is_pinned() {
    let got = all();
    if got != EXPECTED {
        let mut table = String::new();
        for (n, (h, l)) in NAMES.iter().zip(got.iter()) {
            table.push_str(&format!("    (0x{h:016x}, {l}), // {n}\n"));
        }
        panic!("anti-aliased chart output changed; observed:\n{table}");
    }
}
