//! Draw-call counts of a box plot render and an error bar render, pinned per
//! math backend.
//!
//! Counts `draw_iter` pixels, `fill_solid` calls and `fill_contiguous` calls on
//! a counting target. The bounds are upper bounds equal to the measured counts
//! of whichever backend is active (chosen like the library does:
//! floating-point > libm-math > fixed-point > cordic-math > integer-math).
//! Error bars with axis-aligned lines must stay at zero `draw_iter` pixels.
//! Run with `--nocapture` to print the counts.

#![cfg(all(
    any(feature = "box-plot", feature = "error-bars"),
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]
#![allow(dead_code, unused_imports)]

use embedded_charts::data::point::Point2D;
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

const BACKEND: &str = if cfg!(feature = "floating-point") {
    "floating-point"
} else if cfg!(feature = "libm-math") {
    "libm-math"
} else if cfg!(feature = "fixed-point") {
    "fixed-point"
} else if cfg!(feature = "cordic-math") {
    "cordic-math"
} else {
    "integer-math"
};

/// Upper bounds: (draw_iter pixels, fill_solid calls, fill_contiguous calls).
fn check(name: &str, c: &Counts, max: (usize, usize, usize)) {
    eprintln!(
        "{BACKEND} {name}: draw_iter(calls={}, pixels={}) fill_solid(calls={}, pixels={}) fill_contiguous(calls={}, pixels={})",
        c.draw_iter_calls,
        c.draw_iter_pixels,
        c.fill_solid_calls,
        c.fill_solid_pixels,
        c.fill_contiguous_calls,
        c.fill_contiguous_pixels,
    );
    assert!(
        c.fill_solid_calls + c.fill_contiguous_calls + c.draw_iter_calls > 0,
        "{name}: nothing drawn"
    );
    assert!(
        c.draw_iter_pixels <= max.0,
        "{name}: draw_iter pixels {} > {}",
        c.draw_iter_pixels,
        max.0
    );
    assert!(
        c.fill_solid_calls <= max.1,
        "{name}: fill_solid calls {} > {}",
        c.fill_solid_calls,
        max.1
    );
    assert!(
        c.fill_contiguous_calls <= max.2,
        "{name}: fill_contiguous calls {} > {}",
        c.fill_contiguous_calls,
        max.2
    );
}

fn full(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(w, h))
}

#[cfg(feature = "box-plot")]
#[test]
fn box_plot_backend_draw_calls() {
    use embedded_charts::chart::boxplot::{BoxPlotChart, BoxPlotData, BoxPlotStats};
    let chart = BoxPlotChart::<Rgb565>::builder().build().unwrap();
    let mut data = BoxPlotData::<8>::default();
    for i in 0..5 {
        let o = i as f32 * 2.0;
        data.push(BoxPlotStats::new(1.0 + o, 3.0 + o, 5.0 + o, 7.0 + o, 10.0 + o).unwrap())
            .unwrap();
    }
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart.draw(&data, full(320, 240), &mut t).unwrap();
    check("box plot 5 categories 320x240", &t.counts, BOX_MAX);
}

#[cfg(feature = "error-bars")]
#[test]
fn error_bars_backend_draw_calls() {
    use embedded_charts::chart::error_bar::{
        ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue,
    };
    let renderer = ErrorBarRenderer::<Rgb565>::builder()
        .color(Rgb565::WHITE)
        .build();
    let mut data = ErrorBarData::<8>::new();
    for i in 0..8 {
        let x = i as f32;
        data.push(ErrorPoint::new(
            Point2D::new(x, 20.0 + (x * 0.8).sin() * 10.0),
            ErrorValue::symmetric(3.0),
        ))
        .unwrap();
    }
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    renderer.draw(&data, full(320, 240), &mut t).unwrap();
    // Axis-aligned whiskers and caps are fills: no per-pixel draws.
    assert_eq!(t.counts.draw_iter_pixels, 0, "error bars used draw_iter");
    check("error bars 8 points 320x240", &t.counts, ERR_MAX);
}

const BOX_MAX: (usize, usize, usize) = (0, 30, 0);
const ERR_MAX: (usize, usize, usize) = (0, 24, 0);
