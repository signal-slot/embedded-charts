//! Draw-call counts of the anti-aliased disc and ring fills behind the
//! scatter markers (`fill_coverage` in `src/render/aa.rs`).
//!
//! Each case draws 32 markers of size 6 (radius 3, centred between pixels
//! like an even-sized embedded-graphics circle) on a 128x64 `BinaryColor`
//! and a 320x240 `Rgb565` target: through `ScatterChart` (with and without
//! a 1-px border, as in `tests/aa_pie_scatter_draw_calls.rs`), and
//! directly through `fill_aa_circle` and `draw_aa_ring`. The pixels are
//! pinned elsewhere (`tests/aa_chart_baseline.rs`,
//! `tests/aa_scatter_border.rs` and the unit tests in `src/render/aa.rs`).
//!
//! Before, each row was sent as one `fill_solid` per fully covered run and
//! one `draw_iter` per stretch of partial pixels: 22 calls for a bordered
//! marker (16 `draw_iter`) and 14 for a plain one (10 `draw_iter`, 8 of
//! them single-pixel). Now consecutive rows whose covered pixels are the
//! same single stretch are sent as one rectangle (`fill_contiguous` when
//! any pixel is blended, `fill_solid` otherwise): 4 calls for a bordered
//! marker, 3 for a plain one. The pixels written are the same.

#![cfg(all(feature = "anti-aliasing", feature = "scatter"))]

use embedded_charts::{
    chart::{
        scatter::{BorderStyle, PointShape, ScatterChart},
        traits::Chart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    render::aa::{draw_aa_ring, fill_aa_circle, AntiAlias},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565, Rgb888},
    prelude::*,
    primitives::Rectangle,
};

/// (draw_iter calls, draw_iter pixels, fill_contiguous calls,
/// fill_contiguous pixels, fill_solid calls, fill_solid pixels).
type Counts = (usize, usize, usize, usize, usize, usize);

/// Counts the draw calls made on it; pixels are discarded.
struct Counting<C: PixelColor> {
    w: u32,
    h: u32,
    counts: Counts,
    _c: core::marker::PhantomData<C>,
}

impl<C: PixelColor> Counting<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            counts: (0, 0, 0, 0, 0, 0),
            _c: core::marker::PhantomData,
        }
    }
}

impl<C: PixelColor> OriginDimensions for Counting<C> {
    fn size(&self) -> Size {
        Size::new(self.w, self.h)
    }
}

impl<C: PixelColor> DrawTarget for Counting<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        self.counts.0 += 1;
        self.counts.1 += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        self.counts.2 += 1;
        let n = colors.into_iter().count();
        assert_eq!(n as u32, area.size.width * area.size.height);
        self.counts.3 += n;
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        self.counts.4 += 1;
        self.counts.5 += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

type Series = StaticDataSeries<Point2D, 256>;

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

fn scatter_bw() -> Counts {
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
    let mut t = Counting::new(128, 64);
    let vp = Rectangle::new(Point::zero(), Size::new(128, 64));
    c.draw(&line32(), c.config(), vp, &mut t).unwrap();
    t.counts
}

fn scatter_565(border: bool) -> Counts {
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
    let c = b.build().unwrap();
    let mut t = Counting::new(320, 240);
    let vp = Rectangle::new(Point::zero(), Size::new(320, 240));
    c.draw(&line32(), c.config(), vp, &mut t).unwrap();
    t.counts
}

/// 32 marker centres on an 8x4 grid over a `w`x`h` target, shifted by
/// half a pixel as for an even-sized marker.
fn centres(w: u32, h: u32) -> impl Iterator<Item = (f32, f32)> {
    let (sx, sy) = (w as f32 / 8.0, h as f32 / 4.0);
    (0..32).map(move |i| {
        let (col, row) = ((i % 8) as f32, (i / 8) as f32);
        (
            (sx * (col + 0.5)).floor() - 0.5,
            (sy * (row + 0.5)).floor() - 0.5,
        )
    })
}

/// 32 discs of radius 3 (`ring` false) or rings 3..2, the 1-px border
/// band of a size-6 marker (`ring` true).
fn markers<C>(w: u32, h: u32, color: C, bg: C, ring: bool) -> Counts
where
    C: PixelColor + Into<Rgb888>,
    Rgb888: Into<C>,
{
    let aa = AntiAlias::over(bg);
    let mut t = Counting::new(w, h);
    for c in centres(w, h) {
        if ring {
            draw_aa_ring(c, 3.0, 2.0, color, &aa, &mut t).unwrap();
        } else {
            fill_aa_circle(c, 3.0, color, &aa, &mut t).unwrap();
        }
    }
    t.counts
}

/// 32 discs of radius 3 (a size-6 marker without border): 3 calls each.
/// Before: (320, 512, 0, 0, 128, 512), 448 calls, 14 per marker.
const CIRCLE: Counts = (0, 0, 96, 1024, 0, 0);

/// 32 rings 3..2 (the border band of a size-6 marker): 6 calls each, as
/// before, but 4 of them `fill_contiguous` rectangles of merged rows and
/// only the 2 rows across the hole still one `draw_iter` each (one call
/// across the gap beats one per stretch).
/// Before: (192, 896, 0, 0, 0, 0), 192 calls.
const RING: Counts = (64, 256, 128, 640, 0, 0);

#[test]
fn scatter_128x64_binary() {
    // Bordered markers: 4 calls each.
    // Before: (512, 896, 0, 0, 192, 640), 704 calls, 14 per marker.
    assert_eq!(scatter_bw(), (0, 0, 128, 1536, 0, 0));
}

#[test]
fn scatter_320x240_rgb565() {
    // Before: (512, 896, 0, 0, 192, 640), 704 calls.
    assert_eq!(scatter_565(true), (0, 0, 128, 1536, 0, 0));
    // Before: (320, 512, 0, 0, 128, 512), 448 calls.
    assert_eq!(scatter_565(false), (0, 0, 96, 1024, 0, 0));
}

#[test]
fn circle_and_ring_128x64_binary() {
    let (on, off) = (BinaryColor::On, BinaryColor::Off);
    assert_eq!(markers(128, 64, on, off, false), CIRCLE);
    assert_eq!(markers(128, 64, on, off, true), RING);
}

#[test]
fn circle_and_ring_320x240_rgb565() {
    assert_eq!(markers(320, 240, Rgb565::RED, RGB_BG, false), CIRCLE);
    assert_eq!(markers(320, 240, Rgb565::RED, RGB_BG, true), RING);
}
