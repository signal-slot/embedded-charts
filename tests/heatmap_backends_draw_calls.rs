//! Draw-call counts of a heatmap render, pinned for every math backend.
//!
//! Counts `draw_iter` pixels, `fill_solid` calls and `fill_contiguous` calls
//! of two heatmap renders. Each assertion is an upper bound equal to the
//! measured count. Run with `--nocapture` for the numbers; the test is not
//! gated on a backend, so it must pass under each of them.

#![cfg(feature = "heatmap")]
#![allow(dead_code, unused_imports)]

use embedded_charts::chart::heatmap::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Counts calls; draws nothing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    /// `draw_iter` calls that carried exactly one pixel.
    draw_iter_single_calls: usize,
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
        let n = pixels.into_iter().count();
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += n;
        if n == 1 {
            self.counts.draw_iter_single_calls += 1;
        }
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

fn full(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(w, h))
}

fn render<const C: usize, const R: usize>(w: u32, h: u32) -> Counts {
    let ramp =
        ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED]).unwrap();
    let chart = HeatmapChart::<Rgb565, 8>::builder()
        .ramp(ramp)
        .build()
        .unwrap();
    let mut data = HeatmapData::<C, R>::new();
    for r in 0..R {
        for c in 0..C {
            data.set(c, r, (c * 4 + r) as f32).unwrap();
        }
    }
    let mut t = CountingTarget::<Rgb565>::new(w, h);
    chart.draw(&data, full(w, h), &mut t).unwrap();
    t.counts
}

fn pin(name: &str, c: &Counts, max_iter_pixels: usize, max_solid: usize, max_contig: usize) {
    eprintln!(
        "{name}: draw_iter(calls={}, pixels={}) fill_solid(calls={}) fill_contiguous(calls={})",
        c.draw_iter_calls, c.draw_iter_pixels, c.fill_solid_calls, c.fill_contiguous_calls
    );
    assert!(c.fill_solid_calls + c.fill_contiguous_calls + c.draw_iter_pixels > 0);
    assert!(
        c.draw_iter_pixels <= max_iter_pixels,
        "{name}: draw_iter pixels {}",
        c.draw_iter_pixels
    );
    assert!(
        c.fill_solid_calls <= max_solid,
        "{name}: fill_solid calls {}",
        c.fill_solid_calls
    );
    assert!(
        c.fill_contiguous_calls <= max_contig,
        "{name}: fill_contiguous calls {}",
        c.fill_contiguous_calls
    );
}

#[test]
fn heatmap_8x4_draw_calls() {
    pin("heatmap 8x4 320x240", &render::<8, 4>(320, 240), 0, 32, 0);
}

#[test]
fn heatmap_16x12_draw_calls() {
    pin(
        "heatmap 16x12 320x240",
        &render::<16, 12>(320, 240),
        0,
        192,
        0,
    );
}
