//! Pins the draw-call counts of the line and bar board scenarios.
//!
//! On an SPI panel without a frame buffer every draw call costs bus time, so
//! the number of calls (and pixels pushed one by one through `draw_iter`) must
//! not grow back. Each scenario asserts an upper bound of today's measured
//! value plus about 10 %, so regressions fail and improvements pass. Counts
//! are printed with `--nocapture`.
//!
//! Measured (total_calls / draw_iter calls / draw_iter pixels / fill_contiguous
//! calls / fill_solid calls):
//! line 32 pts 128x64 BinaryColor: 31 / 31 / 214 px / 0 / 0
//! line 48 pts 320x240 Rgb565:     47 / 47 / 1367 px / 0 / 0
//! bar 6 Fixed(12) 128x64 Binary:   6 / 0 / 0 / 0 / 6 (1572 px by fill_solid)
//! bar 6 Fixed(12) 320x240 Rgb565:  6 / 0 / 0 / 0 / 6 (7932 px by fill_solid)
//!
//! A change that lowers a count should lower the bound in the same commit.

#![cfg(all(feature = "line", feature = "bar", feature = "floating-point"))]

use embedded_charts::{
    chart::{
        bar::{BarChart, BarWidth},
        line::LineChart,
        traits::{Chart, ChartBuilder, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// Counts calls; draws nothing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

impl Counts {
    fn total_calls(&self) -> usize {
        self.draw_iter_calls + self.fill_contiguous_calls + self.fill_solid_calls
    }
}

struct CountingTarget<C> {
    size: Size,
    counts: Counts,
    _c: core::marker::PhantomData<C>,
}

impl<C> CountingTarget<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            counts: Counts::default(),
            _c: core::marker::PhantomData,
        }
    }
}

impl<C> OriginDimensions for CountingTarget<C> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<C: PixelColor> DrawTarget for CountingTarget<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_contiguous_calls += 1;
        self.counts.fill_contiguous_pixels += colors
            .into_iter()
            .count()
            .min((area.size.width * area.size.height) as usize);
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

fn report(name: &str, c: &Counts) {
    eprintln!(
        "{name}: total_calls={} draw_iter(calls={}, pixels={}) fill_contiguous(calls={}, pixels={}) fill_solid(calls={}, pixels={})",
        c.total_calls(),
        c.draw_iter_calls,
        c.draw_iter_pixels,
        c.fill_contiguous_calls,
        c.fill_contiguous_pixels,
        c.fill_solid_calls,
        c.fill_solid_pixels,
    );
}

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, v) in values.iter().enumerate() {
        s.push(Point2D::new(i as f32, *v)).unwrap();
    }
    s
}

fn sine(n: usize) -> StaticDataSeries<Point2D, 256> {
    let v: Vec<f32> = (0..n)
        .map(|i| 20.0 + (i as f32 * 0.4).sin() * 15.0)
        .collect();
    series(&v)
}

fn bars() -> StaticDataSeries<Point2D, 256> {
    series(&[10.0, 25.0, 15.0, 30.0, 20.0, 5.0])
}

fn line<C: PixelColor + From<Rgb565> + 'static>(n: usize, color: C, w: u32, h: u32) -> Counts {
    let chart = LineChart::builder().line_color(color).build().unwrap();
    let mut t = CountingTarget::<C>::new(w, h);
    chart
        .draw(
            &sine(n),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(w, h)),
            &mut t,
        )
        .unwrap();
    t.counts
}

fn bar<C: PixelColor + From<Rgb565> + 'static>(color: C, w: u32, h: u32) -> Counts {
    let chart = BarChart::builder()
        .bar_width(BarWidth::Fixed(12))
        .colors(&[color])
        .build()
        .unwrap();
    let mut t = CountingTarget::<C>::new(w, h);
    chart
        .draw(
            &bars(),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(w, h)),
            &mut t,
        )
        .unwrap();
    t.counts
}

/// Asserts `c` stays within `max` calls and `max_iter_pixels` draw_iter pixels.
fn check(name: &str, c: Counts, max_calls: usize, max_iter_pixels: usize) {
    report(name, &c);
    assert!(
        c.draw_iter_pixels + c.fill_contiguous_pixels + c.fill_solid_pixels > 0,
        "{name}: nothing drawn"
    );
    assert!(
        c.total_calls() <= max_calls,
        "{name}: {} draw calls exceed {max_calls}",
        c.total_calls()
    );
    assert!(
        c.draw_iter_pixels <= max_iter_pixels,
        "{name}: {} draw_iter pixels exceed {max_iter_pixels}",
        c.draw_iter_pixels
    );
}

#[test]
fn line_32_points_128x64_binary() {
    check(
        "line 32 128x64 BinaryColor",
        line(32, BinaryColor::On, 128, 64),
        35,
        236,
    );
}

#[test]
fn line_48_points_320x240_rgb565() {
    check(
        "line 48 320x240 Rgb565",
        line(48, Rgb565::RED, 320, 240),
        52,
        1504,
    );
}

#[test]
fn bar_6_fixed12_128x64_binary() {
    check(
        "bar 6 128x64 BinaryColor",
        bar(BinaryColor::On, 128, 64),
        7,
        0,
    );
}

#[test]
fn bar_6_fixed12_320x240_rgb565() {
    check("bar 6 320x240 Rgb565", bar(Rgb565::BLUE, 320, 240), 7, 0);
}
