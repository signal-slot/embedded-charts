//! Draw-call counts of curve chart renders, pinned for every math backend.
//!
//! Counts `draw_iter` pixels, `fill_contiguous` calls and `fill_solid` calls
//! of three curve chart renders (cubic spline at 1 px and Catmull-Rom at 2 px
//! on 128x64, and Catmull-Rom with 4 subdivisions at 2 px on 128x96). Each
//! backend feature asserts its own exact counts; the pins are chosen by the
//! same precedence as the crate (`floating-point` > `libm-math` >
//! `fixed-point` > `cordic-math` > `integer-math`), so under `--all-features`
//! the floating-point pins apply. Run with `--nocapture` for the numbers.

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
        traits::{Chart, ChartConfig},
        CurveChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::InterpolationType,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: u32 = 128;
const H: u32 = 64;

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

/// (draw_iter calls, draw_iter pixels, fill_contiguous calls,
///  fill_contiguous pixels, fill_solid calls, fill_solid pixels)
type Pins = (usize, usize, usize, usize, usize, usize);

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

/// Eight deterministic sample points, identical for every backend.
fn data() -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for i in 0..8 {
        let x = i as f32 * 16.0;
        let y = 32.0 + (i as f32 * 0.9).sin() * 20.0;
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

fn render(kind: InterpolationType, width: u32) -> Counts {
    let chart = CurveChart::<Rgb565>::builder()
        .line_color(Rgb565::RED)
        .line_width(width)
        .interpolation_type(kind)
        .subdivisions(8)
        .build()
        .unwrap();
    let mut t = CountingTarget::<Rgb565>::new(W, H);
    chart
        .draw(&data(), &ChartConfig::default(), full(W, H), &mut t)
        .unwrap();
    t.counts
}

fn pins_of(c: &Counts) -> Pins {
    (
        c.draw_iter_calls,
        c.draw_iter_pixels,
        c.fill_contiguous_calls,
        c.fill_contiguous_pixels,
        c.fill_solid_calls,
        c.fill_solid_pixels,
    )
}

fn report(name: &str, c: &Counts) {
    eprintln!(
        "{name}: draw_iter(calls={}, pixels={}) fill_contiguous(calls={}, pixels={}) fill_solid(calls={}, pixels={})",
        c.draw_iter_calls, c.draw_iter_pixels, c.fill_contiguous_calls,
        c.fill_contiguous_pixels, c.fill_solid_calls, c.fill_solid_pixels
    );
}

fn check(name: &str, c: &Counts, pins: Pins) {
    report(name, c);
    assert_eq!(
        pins_of(c),
        pins,
        "{name}: draw-call counts differ from pins"
    );
}

// ---------------------------------------------------------------- pins
// Precedence as in Cargo.toml: floating-point > libm-math > fixed-point >
// cordic-math > integer-math. `std`/`no_std` enable floating-point and win.

#[cfg(feature = "floating-point")]
const CUBIC_PINS: Pins = (56, 172, 0, 0, 0, 0);
#[cfg(feature = "floating-point")]
const CATMULL_PINS: Pins = (56, 319, 0, 0, 0, 0);

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const CUBIC_PINS: Pins = (56, 172, 0, 0, 0, 0);
#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const CATMULL_PINS: Pins = (56, 319, 0, 0, 0, 0);

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
const CUBIC_PINS: Pins = (56, 172, 0, 0, 0, 0);
#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
const CATMULL_PINS: Pins = (56, 319, 0, 0, 0, 0);

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
const CUBIC_PINS: Pins = (56, 172, 0, 0, 0, 0);
#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
const CATMULL_PINS: Pins = (56, 319, 0, 0, 0, 0);

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
const CUBIC_PINS: Pins = (56, 171, 0, 0, 0, 0);
#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
const CATMULL_PINS: Pins = (56, 316, 0, 0, 0, 0);

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[test]
fn curve_cubic_spline_draw_calls() {
    check(
        "curve cubic-spline 1px 128x64",
        &render(InterpolationType::CubicSpline, 1),
        CUBIC_PINS,
    );
}

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[test]
fn curve_catmull_rom_draw_calls() {
    check(
        "curve catmull-rom 2px 128x64",
        &render(InterpolationType::CatmullRom, 2),
        CATMULL_PINS,
    );
}

// ---------------------------------------------------------------- 128x96
// A third scenario on a taller viewport with fewer subdivisions: Catmull-Rom
// at 4 subdivisions and a 2 px line, 8 points at x = 0..=7.

/// Viewport of the 4-subdivision render.
const SUBDIV4_W: u32 = 128;
const SUBDIV4_H: u32 = 96;

/// Eight deterministic sample points for the 4-subdivision render, identical
/// for every backend.
fn data_subdiv4() -> StaticDataSeries<Point2D, 256> {
    let ys = [10.0f32, 40.0, 25.0, 60.0, 35.0, 80.0, 55.0, 70.0];
    let mut s = StaticDataSeries::new();
    for (i, y) in ys.iter().enumerate() {
        s.push(Point2D::new(i as f32, *y)).unwrap();
    }
    s
}

fn render_subdiv4() -> Counts {
    let chart = CurveChart::<Rgb565>::builder()
        .line_color(Rgb565::RED)
        .line_width(2)
        .interpolation_type(InterpolationType::CatmullRom)
        .subdivisions(4)
        .build()
        .unwrap();
    let mut t = CountingTarget::<Rgb565>::new(SUBDIV4_W, SUBDIV4_H);
    chart
        .draw(
            &data_subdiv4(),
            &ChartConfig::default(),
            full(SUBDIV4_W, SUBDIV4_H),
            &mut t,
        )
        .unwrap();
    t.counts
}

// integer-math alone rounds one interpolated point differently: one pixel
// less. Every other active backend (floating-point, and floating-point again
// under `--all-features`) draws 473.
#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
const SUBDIV4_PINS: Pins = (28, 472, 0, 0, 0, 0);
#[cfg(not(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
)))]
const SUBDIV4_PINS: Pins = (28, 473, 0, 0, 0, 0);

#[test]
fn curve_catmull_rom_subdiv4_draw_calls() {
    check(
        "curve catmull-rom 4-subdiv 2px 128x96",
        &render_subdiv4(),
        SUBDIV4_PINS,
    );
}
