//! Draw-call and pixel counts of the smoothed line path.
//!
//! A counting `DrawTarget` records `draw_iter`, `fill_contiguous` and
//! `fill_solid` calls and the pixels they carry for the same 128x64
//! BinaryColor and 320x240 Rgb565 `line32` scenarios as
//! `smoothed_line_backends_baseline.rs`.
//!
//! The smoothed path streams its Catmull-Rom points through
//! `InterpolationIter` (no interpolated point array). The counts are the
//! same as before that rewrite, when the points were first collected into an
//! array: the stroke and the area fill draw the same segments in the same
//! order, so the call split did not change. A later rewrite that keeps the
//! pixels identical may change it; update the numbers then, deliberately.

#![cfg(all(feature = "line", feature = "floating-point"))]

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

/// Counts the draw calls made on it and discards the pixels.
struct Counting<C: PixelColor> {
    size: Size,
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
            size: Size::new(w, h),
            draw_iter: 0,
            draw_iter_pixels: 0,
            fill_contiguous: 0,
            fill_contiguous_pixels: 0,
            fill_solid: 0,
            fill_solid_pixels: 0,
            _c: core::marker::PhantomData,
        }
    }

    /// (draw_iter, draw_iter pixels, fill_contiguous, fill_contiguous
    /// pixels, fill_solid, fill_solid pixels)
    fn counts(&self) -> [usize; 6] {
        [
            self.draw_iter,
            self.draw_iter_pixels,
            self.fill_contiguous,
            self.fill_contiguous_pixels,
            self.fill_solid,
            self.fill_solid_pixels,
        ]
    }
}

impl<C: PixelColor> OriginDimensions for Counting<C> {
    fn size(&self) -> Size {
        self.size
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

    fn fill_contiguous<I>(&mut self, _area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        self.fill_contiguous += 1;
        self.fill_contiguous_pixels += colors.into_iter().count();
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        self.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

type Series = StaticDataSeries<Point2D, 256>;

/// The 32 points of the `line32` scenario in tests/stack-usage/src/main.rs.
fn series() -> Series {
    let mut data = Series::new();
    for i in 0..32u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn count<C>(w: u32, h: u32, chart: &LineChart<C>) -> [usize; 6]
where
    C: PixelColor + From<Rgb565> + 'static,
{
    let mut t = Counting::<C>::new(w, h);
    chart
        .draw(
            &series(),
            chart.config(),
            Rectangle::new(Point::zero(), Size::new(w, h)),
            &mut t,
        )
        .unwrap();
    t.counts()
}

// Numbers before and after the streaming rewrite (unchanged):
// [draw_iter, draw_iter pixels, fill_contiguous, fill_contiguous pixels,
//  fill_solid, fill_solid pixels]

#[test]
fn smoothed_line_128x64_binary_counts() {
    let chart = LineChart::builder()
        .line_color(BinaryColor::On)
        .smooth(true)
        .build()
        .unwrap();
    let got = count(128, 64, &chart);
    assert_eq!(got, [248, 653, 0, 0, 0, 0], "observed {got:?}");
}

#[test]
fn smoothed_line_320x240_rgb565_counts() {
    let chart = LineChart::builder()
        .line_color(Rgb565::RED)
        .smooth(true)
        .build()
        .unwrap();
    let got = count(320, 240, &chart);
    assert_eq!(got, [248, 2247, 0, 0, 0, 0], "observed {got:?}");
}
