//! Draw-call counts of the anti-aliased line scenarios.
//!
//! Row-span numbers of `draw_aa_polyline_iter` (see `src/render/aa.rs`):
//! runs of fully covered pixels go out as `fill_solid` of a one-pixel-high
//! rectangle, the blended pixels between them as batched `draw_iter` calls.
//! Scenarios match `tests/aa_chart_baseline.rs`, where
//! the pixel output is pinned. `anti-aliasing` implies `floating-point`, the
//! only backend these paths run under. `BinaryColor` satisfies
//! `AntiAlias::over`, so the 128x64 scenario is real monochrome.

#![cfg(all(feature = "anti-aliasing", feature = "line"))]

use embedded_charts::{
    chart::{
        line::LineChart,
        traits::{Chart, ChartBuilder},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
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
    draw_iter: usize,
    draw_iter_pixels: usize,
    fill_contiguous: usize,
    fill_contiguous_pixels: usize,
    fill_solid: usize,
    fill_solid_pixels: usize,
    _c: core::marker::PhantomData<C>,
}

impl<C: PixelColor> Counting<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            draw_iter: 0,
            draw_iter_pixels: 0,
            fill_contiguous: 0,
            fill_contiguous_pixels: 0,
            fill_solid: 0,
            fill_solid_pixels: 0,
            _c: core::marker::PhantomData,
        }
    }

    fn counts(&self) -> Counts {
        (
            self.draw_iter,
            self.draw_iter_pixels,
            self.fill_contiguous,
            self.fill_contiguous_pixels,
            self.fill_solid,
            self.fill_solid_pixels,
        )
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
        self.draw_iter += 1;
        self.draw_iter_pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        self.fill_contiguous += 1;
        self.fill_contiguous_pixels += colors.into_iter().count();
        let _ = area;
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        self.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

type Series = StaticDataSeries<Point2D, 256>;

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

fn render<C: PixelColor + Copy>(
    w: u32,
    h: u32,
    draw: impl FnOnce(&mut Counting<C>, Rectangle) -> embedded_charts::error::ChartResult<()>,
) -> Counts {
    let mut t = Counting::new(w, h);
    draw(&mut t, Rectangle::new(Point::zero(), Size::new(w, h))).unwrap();
    t.counts()
}

fn aa_line_bw() -> Counts {
    let c = LineChart::builder()
        .line_color(BinaryColor::On)
        .line_width(2)
        .anti_alias(BinaryColor::Off)
        .build()
        .unwrap();
    render(128, 64, |fb, vp| c.draw(&line32(), c.config(), vp, fb))
}

fn aa_line_565(width: u32) -> Counts {
    let c = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(width)
        .anti_alias(RGB_BG)
        .build()
        .unwrap();
    render(320, 240, |fb, vp| c.draw(&line32(), c.config(), vp, fb))
}

/// Counts of row-span drawing, in order: aa_line_bw, aa_line_565 (width 2),
/// aa_line_w1_565.
///
/// Before (one draw_iter call per pixel): aa_line_bw (1114, 1114, 0, 0, 0, 0),
/// aa_line_565 (5736, 5736, 0, 0, 0, 0), aa_line_w1_565 (3881, 3881, 0, 0, 0, 0).
const EXPECTED: [Counts; 3] = [
    (669, 724, 0, 0, 377, 390),
    (3714, 3785, 0, 0, 1937, 1951),
    (1981, 3880, 0, 0, 1, 1),
];

#[test]
fn aa_line_draw_calls_spans() {
    let got = [aa_line_bw(), aa_line_565(2), aa_line_565(1)];
    assert_eq!(got, EXPECTED, "observed: {got:?}");
    // Total pixels written are unchanged by the span rewrite.
    for (g, before) in got.iter().zip([1114, 5736, 3881]) {
        assert_eq!(g.1 + g.3 + g.5, before);
    }
}
