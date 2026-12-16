//! Pins and counts anti-aliased scatter markers with and without a border.
//!
//! `draw_circle_anti_aliased` draws a border disc and then the fill disc over
//! it, so a bordered marker costs two `fill_aa_circle` passes. Each case
//! draws 32 circle markers and records the FNV-1a 64-bit hash of the frame and
//! the draw calls reaching the target. The expected values come from the
//! current code. A later change that lowers the counts updates the `EXPECTED`
//! entry of the case it affects.

#![cfg(all(feature = "anti-aliasing", feature = "scatter"))]

use embedded_charts::chart::scatter::{BorderStyle, ScatterChart};
use embedded_charts::chart::traits::{Chart, ChartConfig};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565, Rgb888, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

/// Frame buffer that hashes its content and counts draw calls.
struct Counting<C: PixelColor> {
    w: u32,
    h: u32,
    bg: C,
    px: Vec<C>,
    draw_iter: usize,
    draw_iter_pixels: usize,
    fill_solid: usize,
    fill_contiguous: usize,
}

impl<C: PixelColor + IntoStorage> Counting<C>
where
    C::Storage: Into<u64>,
{
    fn new(w: u32, h: u32, bg: C) -> Self {
        Self {
            w,
            h,
            bg,
            px: vec![bg; (w * h) as usize],
            draw_iter: 0,
            draw_iter_pixels: 0,
            fill_solid: 0,
            fill_contiguous: 0,
        }
    }

    fn put(&mut self, p: Point, c: C) {
        if p.x >= 0 && p.y >= 0 && (p.x as u32) < self.w && (p.y as u32) < self.h {
            self.px[(p.y as u32 * self.w + p.x as u32) as usize] = c;
        }
    }

    /// FNV-1a over (x, y, raw color) of every pixel that differs from the background.
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut feed = |v: u64| {
            for b in v.to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        };
        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.px[(y * self.w + x) as usize];
                if c != self.bg {
                    feed(x as u64);
                    feed(y as u64);
                    feed(c.into_storage().into());
                }
            }
        }
        h
    }
}

impl<C: PixelColor> OriginDimensions for Counting<C> {
    fn size(&self) -> Size {
        Size::new(self.w, self.h)
    }
}

impl<C: PixelColor + IntoStorage> DrawTarget for Counting<C>
where
    C::Storage: Into<u64>,
{
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(&mut self, it: I) -> Result<(), Self::Error> {
        self.draw_iter += 1;
        for Pixel(p, c) in it {
            self.draw_iter_pixels += 1;
            self.put(p, c);
        }
        Ok(())
    }

    fn fill_contiguous<I: IntoIterator<Item = C>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        self.fill_contiguous += 1;
        let mut it = colors.into_iter();
        for p in area.points() {
            if let Some(c) = it.next() {
                self.put(p, c);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: C) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        for p in area.points() {
            self.put(p, color);
        }
        Ok(())
    }
}

/// (hash, draw_iter calls, draw_iter pixels, fill_solid calls, fill_contiguous calls)
type Result5 = (u64, usize, usize, usize, usize);

fn render<C>(w: u32, h: u32, bg: C, fg: C, edge: C, size: u32, border: bool) -> Result5
where
    C: 'static + PixelColor + IntoStorage + Default + From<Rgb565> + From<Rgb888> + Into<Rgb888>,
    C::Storage: Into<u64>,
    embedded_charts::chart::traits::ChartConfig<C>: Default,
{
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    // 32 deterministic points, spread over a 8x4 grid with a small shift
    // per row so neighbouring markers fall on different sub-pixel offsets.
    for i in 0..32u32 {
        let x = (i % 8) as f32 * 10.0 + (i / 8) as f32 * 0.37;
        let y = (i / 8) as f32 * 10.0 + (i % 8) as f32 * 0.21;
        series.push(Point2D::new(x, y)).unwrap();
    }
    let mut builder = ScatterChart::builder()
        .point_size(size)
        .point_color(fg)
        .anti_alias(bg);
    if border {
        builder = builder.point_border(BorderStyle {
            color: edge,
            width: 2,
        });
    }
    let chart = builder.build().unwrap();
    let config: ChartConfig<C> = ChartConfig {
        background_color: None,
        ..ChartConfig::default()
    };
    let viewport = Rectangle::new(Point::zero(), Size::new(w, h));
    let mut t = Counting::new(w, h, bg);
    chart.draw(&series, &config, viewport, &mut t).unwrap();
    (
        t.hash(),
        t.draw_iter,
        t.draw_iter_pixels,
        t.fill_solid,
        t.fill_contiguous,
    )
}

fn binary(size: u32, border: bool) -> Result5 {
    render(
        128,
        64,
        BinaryColor::Off,
        BinaryColor::On,
        BinaryColor::On,
        size,
        border,
    )
}

fn rgb565(size: u32, border: bool) -> Result5 {
    render(
        320,
        240,
        Rgb565::BLACK,
        Rgb565::RED,
        Rgb565::BLUE,
        size,
        border,
    )
}

/// (case, size, border, expected). Order: hash, draw_iter calls, draw_iter
/// pixels, fill_solid calls, fill_contiguous calls. On BinaryColor the border
/// and fill are both `On`, so the border changes the calls but not the hash.
#[test]
fn binary_128x64_counts() {
    // 128x64 BinaryColor, 32 circle markers size 6, no border.
    // Before rows were merged into rectangles: 320, 512, 128, 0.
    assert_eq!(binary(6, false), (4271174500571147173, 0, 0, 0, 96));
    // 128x64 BinaryColor, size 6, with border.
    // Before: 384, 640, 128, 0.
    assert_eq!(binary(6, true), (4271174500571147173, 0, 0, 0, 128));
    // 128x64 BinaryColor, size 12, no border.
    // Before: 704, 1152, 320, 0.
    assert_eq!(binary(12, false), (10721673102701660453, 0, 0, 0, 160));
    // 128x64 BinaryColor, size 12, with border.
    // Before: 1152, 2048, 512, 0.
    assert_eq!(binary(12, true), (10721673102701660453, 0, 0, 0, 256));
}

#[test]
fn rgb565_320x240_counts() {
    // 320x240 Rgb565, size 6, no border.
    // Before rows were merged into rectangles: 320, 512, 128, 0.
    assert_eq!(rgb565(6, false), (3273162071770396333, 0, 0, 0, 96));
    // 320x240 Rgb565, size 6, with border.
    // Before: 384, 640, 128, 0.
    assert_eq!(rgb565(6, true), (5203742810414865509, 0, 0, 0, 128));
    // 320x240 Rgb565, size 12, no border.
    // Before: 704, 1152, 320, 0.
    assert_eq!(rgb565(12, false), (3146537561963499417, 0, 0, 0, 160));
    // 320x240 Rgb565, size 12, with border.
    // Before: 1152, 2048, 512, 0.
    assert_eq!(rgb565(12, true), (1317638501553688001, 0, 0, 0, 256));
}
