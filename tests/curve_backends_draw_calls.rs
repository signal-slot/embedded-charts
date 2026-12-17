//! Draw-call counts of the curve chart (`src/chart/curve.rs`) under every
//! math backend, one exact assertion set per backend.
//!
//! The curve chart builds a `LineChart` over Catmull-Rom/CubicSpline/Bezier
//! interpolation, and the interpolation code differs between math backends,
//! so the number of `draw_iter` / `fill_solid` / `fill_contiguous` calls the
//! curve produces can differ per backend. This file pins those counts exactly,
//! per backend, so a rendering change that alters the call pattern is caught.
//!
//! The module is gated on `line`, the feature that gates `pub mod curve`
//! (`src/chart/mod.rs`); the `smooth-curves` feature only selects the
//! floating-point backend and would defeat the per-backend split below.
//!
//! Counts are read with a recording `DrawTarget` that draws nothing, following
//! `tests/chart_draw_call_counts.rs`. Run with `--nocapture` to see the table.

#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]
#![allow(dead_code, unused_imports)]

use embedded_charts::{
    chart::{
        curve::CurveChart,
        traits::{Chart, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::InterpolationType,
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

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, v) in values.iter().enumerate() {
        s.push(Point2D::new(i as f32, *v)).unwrap();
    }
    s
}

fn wave(n: usize) -> StaticDataSeries<Point2D, 256> {
    let v: Vec<f32> = (0..n)
        .map(|i| 20.0 + (i as f32 * 0.4).sin() * 15.0)
        .collect();
    series(&v)
}

/// Scenario 1: the default curve chart (same setup as the curve row of
/// `tests/chart_draw_call_counts.rs`): 8-point sine wave, 128x64,
/// BinaryColor, default interpolation.
fn curve8_binary() -> Counts {
    let chart = CurveChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .build()
        .unwrap();
    let mut t = CountingTarget::<BinaryColor>::new(128, 64);
    chart
        .draw(&wave(8), &ChartConfig::default(), full(128, 64), &mut t)
        .unwrap();
    t.counts
}

/// Scenario 2: Rgb565, 32 points on 320x240, explicit CubicSpline
/// interpolation with 8 subdivisions, which exercises the interpolation
/// resampling path rather than the linear fallback.
fn curve32_spline() -> Counts {
    let chart = CurveChart::<Rgb565>::builder()
        .line_color(Rgb565::RED)
        .line_width(2)
        .interpolation_type(InterpolationType::CubicSpline)
        .subdivisions(8)
        .build()
        .unwrap();
    let mut t = CountingTarget::<Rgb565>::new(320, 240);
    chart
        .draw(&wave(32), &ChartConfig::default(), full(320, 240), &mut t)
        .unwrap();
    t.counts
}

fn report(name: &str, c: &Counts) {
    eprintln!(
        "{name}: total_calls={} draw_iter(calls={}, pixels={}, single_px_calls={}) fill_contiguous(calls={}, pixels={}) fill_solid(calls={}, pixels={})",
        c.total_calls(),
        c.draw_iter_calls,
        c.draw_iter_pixels,
        c.draw_iter_single_calls,
        c.fill_contiguous_calls,
        c.fill_contiguous_pixels,
        c.fill_solid_calls,
        c.fill_solid_pixels,
    );
}

// ------------------------------------------------------- pinned counts
//
// Measured with `cargo test --no-default-features --features
// "<backend>,line" --test curve_backends_draw_calls -- --nocapture`, one run
// per backend. The four floating-capable backends (floating-point, libm-math,
// fixed-point, cordic-math) produce identical call and pixel counts;
// integer-math rounds the interpolated points slightly differently and adds
// one `draw_iter` pixel to each scenario. The counts below do not depend on
// the active backend's precedence when several features are on at once: the
// condition picks the floating-capable value whenever any of them is enabled,
// which is exactly when integer-math is not the active backend.

const CURVE8_TOTAL_CALLS: usize = 56;
const CURVE8_ITER_PIXELS: usize = if any_floating_capable() { 171 } else { 172 };
const CURVE32_TOTAL_CALLS: usize = 248;
const CURVE32_ITER_PIXELS: usize = if any_floating_capable() { 2244 } else { 2247 };

/// True when at least one floating-capable backend is enabled, i.e. when the
/// active backend (precedence floating-point > libm-math > fixed-point >
/// cordic-math > integer-math) is not integer-only.
const fn any_floating_capable() -> bool {
    cfg!(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
}

#[test]
fn pin_curve_draw_calls() {
    let c8 = curve8_binary();
    let c32 = curve32_spline();

    assert_eq!(
        c8.total_calls(),
        CURVE8_TOTAL_CALLS,
        "curve8 total calls; observed {c8:?}"
    );
    assert_eq!(
        c8.draw_iter_calls, CURVE8_TOTAL_CALLS,
        "curve8: every call goes through draw_iter; observed {c8:?}"
    );
    assert_eq!(
        c8.draw_iter_pixels, CURVE8_ITER_PIXELS,
        "curve8 draw_iter pixels; observed {c8:?}"
    );
    assert_eq!(
        c8.fill_solid_calls + c8.fill_contiguous_calls,
        0,
        "curve8 draws no fills; observed {c8:?}"
    );

    assert_eq!(
        c32.total_calls(),
        CURVE32_TOTAL_CALLS,
        "curve32 total calls; observed {c32:?}"
    );
    assert_eq!(
        c32.draw_iter_calls, CURVE32_TOTAL_CALLS,
        "curve32: every call goes through draw_iter; observed {c32:?}"
    );
    assert_eq!(
        c32.draw_iter_pixels, CURVE32_ITER_PIXELS,
        "curve32 draw_iter pixels; observed {c32:?}"
    );
    assert_eq!(
        c32.fill_solid_calls + c32.fill_contiguous_calls,
        0,
        "curve32 draws no fills; observed {c32:?}"
    );
}

#[test]
fn measure_curve_draw_calls() {
    report("curve8 BinaryColor 128x64", &curve8_binary());
    report("curve32 CubicSpline Rgb565 320x240", &curve32_spline());
}
