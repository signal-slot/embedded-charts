//! Golden pixel baseline for heatmap charts.
//!
//! Pins frame hashes and per-colour pixel counts for auto range, fixed range,
//! NaN cells, constant grids, gaps, borders and non-square grids. Drawing
//! refactors (such as computing the value range once per draw) must leave all
//! of them unchanged.

#![cfg(feature = "heatmap")]

use embedded_charts::chart::heatmap::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_charts::chart::traits::Margins;
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const W: usize = 64;
const H: usize = 64;

/// Color no chart draws; marks pixels left untouched.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
const BLACK: Rgb565 = Rgb565::new(0, 0, 0);
const RED: Rgb565 = Rgb565::new(31, 0, 0);
const GREEN: Rgb565 = Rgb565::new(0, 63, 0);
const BLUE: Rgb565 = Rgb565::new(0, 0, 31);
const WHITE: Rgb565 = Rgb565::new(31, 63, 31);
const GRAY: Rgb565 = Rgb565::new(10, 20, 10);

struct Fb {
    px: [Rgb565; W * H],
}

impl Fb {
    fn new() -> Self {
        Self {
            px: [UNTOUCHED; W * H],
        }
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
                let raw: u16 = RawU16::from(self.px[y * W + x]).into_inner();
                eat(raw as u8);
                eat((raw >> 8) as u8);
            }
        }
        h
    }
    fn count(&self, c: Rgb565) -> usize {
        self.px.iter().filter(|&&p| p == c).count()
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

fn ramp() -> ColorRamp<Rgb565, 4> {
    ColorRamp::from_colors(&[BLACK, RED, GREEN, BLUE]).unwrap()
}

fn builder() -> embedded_charts::chart::heatmap::HeatmapChartBuilder<Rgb565, 4> {
    HeatmapChart::builder().ramp(ramp())
}

fn render<const C: usize, const R: usize>(
    chart: &HeatmapChart<Rgb565, 4>,
    data: &HeatmapData<C, R>,
) -> Fb {
    let mut fb = Fb::new();
    chart
        .draw(
            data,
            Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
            &mut fb,
        )
        .unwrap();
    fb
}

fn gradient<const C: usize, const R: usize>() -> HeatmapData<C, R> {
    let mut d = HeatmapData::<C, R>::new();
    for r in 0..R {
        for c in 0..C {
            d.set(c, r, (r * C + c) as f32 - 3.0).unwrap();
        }
    }
    d
}

/// (hash, [black, red, green, blue, white, gray, untouched]) of a frame.
fn summary(fb: &Fb) -> (u64, [usize; 7]) {
    (
        fb.hash(),
        [
            fb.count(BLACK),
            fb.count(RED),
            fb.count(GREEN),
            fb.count(BLUE),
            fb.count(WHITE),
            fb.count(GRAY),
            fb.count(UNTOUCHED),
        ],
    )
}

fn check(name: &str, fb: &Fb, hash: u64, counts: [usize; 7]) {
    let got = summary(fb);
    assert_eq!(
        (got.0, got.1),
        (hash, counts),
        "{name}: got hash {:#018x}, counts {:?}",
        got.0,
        got.1
    );
}

#[test]
fn auto_range_8x8() {
    let chart = builder().build().unwrap();
    let fb = render(&chart, &gradient::<8, 8>());
    check(
        "auto 8x8",
        &fb,
        0x8abcc7bb1056f7e5,
        [1344, 1344, 1344, 64, 0, 0, 0],
    );
}

#[test]
fn auto_range_16x4_with_gap_and_background() {
    let chart = builder()
        .cell_gap(1)
        .background(GRAY)
        .margins(Margins::new(2, 3, 2, 3))
        .build()
        .unwrap();
    let fb = render(&chart, &gradient::<16, 4>());
    check(
        "auto 16x4",
        &fb,
        0x2dfc3f8ef1c3db89,
        [588, 588, 588, 28, 0, 2304, 0],
    );
}

#[test]
fn bordered_8x8() {
    let chart = builder()
        .cell_gap(1)
        .cell_border(WHITE, 1)
        .background(GRAY)
        .build()
        .unwrap();
    let fb = render(&chart, &gradient::<8, 8>());
    check(
        "border 8x8",
        &fb,
        0x7abbb8e4c1d6e037,
        [525, 525, 525, 25, 1536, 960, 0],
    );
}

#[test]
fn fixed_range_clamps() {
    let chart = builder()
        .value_range(0.0, 30.0)
        .cell_gap(2)
        .build()
        .unwrap();
    let fb = render(&chart, &gradient::<8, 8>());
    check(
        "fixed 8x8",
        &fb,
        0x206fec84f6bba47d,
        [468, 360, 360, 1116, 0, 0, 1792],
    );
}

#[test]
fn nan_cells() {
    let mut d = gradient::<8, 8>();
    d.set(2, 3, f32::NAN).unwrap();
    d.set(5, 5, f32::INFINITY).unwrap();
    let chart = builder().build().unwrap();
    let fb = render(&chart, &d);
    check(
        "nan auto",
        &fb,
        0x5d045ff418ff2385,
        [1408, 1280, 1280, 128, 0, 0, 0],
    );
    let chart = builder().value_range(0.0, 60.0).build().unwrap();
    let fb = render(&chart, &d);
    check(
        "nan fixed",
        &fb,
        0x3534b4404215d0c5,
        [1536, 1216, 1216, 128, 0, 0, 0],
    );
}

#[test]
fn constant_grid() {
    let chart = builder().cell_gap(1).build().unwrap();
    let mut d = HeatmapData::<8, 8>::new();
    for r in 0..8 {
        for c in 0..8 {
            d.set(c, r, 7.0).unwrap();
        }
    }
    let fb = render(&chart, &d);
    check(
        "constant",
        &fb,
        0x672a20c765162425,
        [0, 3136, 0, 0, 0, 0, 960],
    );
}

#[test]
fn all_nan_auto_range_is_error() {
    let chart = builder().build().unwrap();
    let mut d = HeatmapData::<2, 2>::new();
    for r in 0..2 {
        for c in 0..2 {
            d.set(c, r, f32::NAN).unwrap();
        }
    }
    let mut fb = Fb::new();
    let res = chart.draw(
        &d,
        Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
        &mut fb,
    );
    assert!(res.is_err());
}
