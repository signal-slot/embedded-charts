//! Draw-call counts of the smoothed (`smooth(true)`) line chart with an
//! area fill, without and with anti-aliasing.
//!
//! A counting `DrawTarget` records `draw_iter` calls and pixels,
//! `fill_solid` calls and `fill_contiguous` calls. The counts depend on the
//! interpolation and rasterisation math, so the exact values are pinned for
//! the `floating-point` backend only; with another backend the file
//! compiles to nothing.

#![cfg(all(feature = "line", feature = "floating-point"))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// Counts draw calls; draws nothing.
struct Counting<C> {
    size: Size,
    draw_iter: usize,
    draw_iter_pixels: usize,
    fill_solid: usize,
    fill_contiguous: usize,
    _c: core::marker::PhantomData<C>,
}

impl<C> Counting<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            draw_iter: 0,
            draw_iter_pixels: 0,
            fill_solid: 0,
            fill_contiguous: 0,
            _c: core::marker::PhantomData,
        }
    }

    /// `(draw_iter, draw_iter pixels, fill_solid, fill_contiguous)`
    fn counts(&self) -> (usize, usize, usize, usize) {
        (
            self.draw_iter,
            self.draw_iter_pixels,
            self.fill_solid,
            self.fill_contiguous,
        )
    }
}

impl<C> OriginDimensions for Counting<C> {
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
        let _ = colors.into_iter().count();
        Ok(())
    }

    fn fill_solid(&mut self, _area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        Ok(())
    }
}

/// 12 points of a wavy series spread over the width.
fn data() -> StaticDataSeries<Point2D, 256> {
    let ys = [
        10.0f32, 40.0, 25.0, 60.0, 35.0, 80.0, 55.0, 90.0, 45.0, 70.0, 30.0, 50.0,
    ];
    let mut s = StaticDataSeries::new();
    for (i, y) in ys.iter().enumerate() {
        s.push(Point2D::new(i as f32, *y)).unwrap();
    }
    s
}

fn count<C>(chart: &LineChart<C>, w: u32, h: u32) -> (usize, usize, usize, usize)
where
    C: PixelColor + 'static + From<Rgb565>,
{
    let mut t = Counting::<C>::new(w, h);
    chart
        .draw(
            &data(),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(w, h)),
            &mut t,
        )
        .unwrap();
    t.counts()
}

fn plain<C: PixelColor + 'static + From<Rgb565>>(line: C, fill: C) -> LineChart<C> {
    LineChart::builder()
        .line_color(line)
        .smooth(true)
        .fill_area(fill)
        .build()
        .unwrap()
}

#[test]
fn smoothed_fill_binary_128x64() {
    let chart = plain(BinaryColor::On, BinaryColor::On);
    let c = count(&chart, 128, 64);
    assert_eq!(c, EXPECT_BIN);
}

#[test]
fn smoothed_fill_rgb565_320x240() {
    let chart = plain(Rgb565::new(31, 0, 0), Rgb565::new(0, 20, 8));
    let c = count(&chart, 320, 240);
    assert_eq!(c, EXPECT_RGB);
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn smoothed_fill_anti_aliased_rgb565_320x240() {
    let chart = LineChart::builder()
        .line_color(Rgb565::new(31, 0, 0))
        .smooth(true)
        .fill_area(Rgb565::new(0, 20, 8))
        .anti_alias(Rgb565::BLACK)
        .build()
        .unwrap();
    let c = count(&chart, 320, 240);
    assert_eq!(c, EXPECT_AA_RGB);
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn smoothed_fill_anti_aliased_binary_128x64() {
    let chart = LineChart::builder()
        .line_color(BinaryColor::On)
        .smooth(true)
        .fill_area(BinaryColor::On)
        .anti_alias(BinaryColor::Off)
        .build()
        .unwrap();
    let c = count(&chart, 128, 64);
    assert_eq!(c, EXPECT_AA_BIN);
}

// (draw_iter calls, draw_iter pixels, fill_solid, fill_contiguous), current code.
const EXPECT_BIN: (usize, usize, usize, usize) = (196, 2724, 0, 0);
const EXPECT_RGB: (usize, usize, usize, usize) = (388, 34926, 0, 0);
// The anti-aliased counts moved when `draw_aa_polyline_iter` switched to row
// spans (see `src/render/aa.rs`): the blended pixels between full runs are
// batched into fewer `draw_iter` calls, and the fully covered runs go out as
// `fill_solid` (here one run of one pixel per scenario, which leaves the
// `draw_iter` pixel count). The pixels themselves are pinned unchanged by
// `tests/smoothed_fill_baseline.rs`. Since then each line row goes out
// through the emitter needing fewer calls, ties to one `fill_contiguous` per
// stretch of covered pixels; that moves most line pixels out of `draw_iter`
// and saves one call per scenario.
// Before row spans: AA_RGB (2244, 35826, 0, 0), AA_BIN (533, 2862, 0, 0).
// Runs only: AA_RGB (1244, 35825, 1, 0), AA_BIN (305, 2861, 1, 0).
// The anti-aliased line then began to follow the smoothed curve instead of
// the straight segments between the data points (before: AA_RGB
// (300, 33882, 0, 944), AA_BIN (108, 2437, 0, 197)). The curve line is
// collected row by row across all its segments, so a row stretch that two
// segments share is one call.
#[cfg(feature = "anti-aliasing")]
const EXPECT_AA_RGB: (usize, usize, usize, usize) = (300, 33882, 0, 931);
#[cfg(feature = "anti-aliasing")]
const EXPECT_AA_BIN: (usize, usize, usize, usize) = (108, 2437, 0, 184);
