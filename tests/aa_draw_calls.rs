//! Draw-call counts of the anti-aliased disc, ring and sector fills.
//!
//! On an SPI panel every draw call costs a window setup, so the fills
//! send each row's stretch of covered pixels as one `fill_contiguous`
//! (blended edges and solid interior together), merge consecutive rows
//! with the same stretch into one rectangle, and fall back to a
//! `fill_solid` run plus `draw_iter` edge batches only where a row with
//! gaps needs fewer calls that way. These tests count the calls on a
//! wrapping `DrawTarget` and check the pixels against an independent
//! per-pixel reference.

#![cfg(feature = "anti-aliasing")]

use embedded_charts::render::aa::{draw_aa_ring, fill_aa_circle, fill_aa_sector, AntiAlias};
use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::{Rgb888, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

const FG: Rgb888 = Rgb888::new(200, 40, 10);
const BG: Rgb888 = Rgb888::BLACK;

/// Counts the draw calls made on it and forwards them to a `MockDisplay`.
struct Counting {
    inner: MockDisplay<Rgb888>,
    draw_iter: usize,
    draw_iter_pixels: usize,
    fill_contiguous: usize,
    fill_contiguous_pixels: usize,
    fill_solid: usize,
    fill_solid_pixels: usize,
}

impl Counting {
    fn new() -> Self {
        Self {
            inner: MockDisplay::new(),
            draw_iter: 0,
            draw_iter_pixels: 0,
            fill_contiguous: 0,
            fill_contiguous_pixels: 0,
            fill_solid: 0,
            fill_solid_pixels: 0,
        }
    }

    fn calls(&self) -> usize {
        self.draw_iter + self.fill_contiguous + self.fill_solid
    }
}

impl OriginDimensions for Counting {
    fn size(&self) -> Size {
        self.inner.size()
    }
}

impl DrawTarget for Counting {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.draw_iter += 1;
        let mut n = 0;
        let r = self.inner.draw_iter(pixels.into_iter().inspect(|_| n += 1));
        self.draw_iter_pixels += n;
        r
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        self.fill_contiguous += 1;
        let mut n = 0;
        let r = self
            .inner
            .fill_contiguous(area, colors.into_iter().inspect(|_| n += 1));
        self.fill_contiguous_pixels += n;
        r
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        self.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        self.inner.fill_solid(area, color)
    }
}

/// Same blend as `render::aa`: round-half-up channel mix.
fn blend(t: f32) -> Rgb888 {
    let mix = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * t + 0.5) as u8 };
    Rgb888::new(
        mix(BG.r(), FG.r()),
        mix(BG.g(), FG.g()),
        mix(BG.b(), FG.b()),
    )
}

/// Within the library's sqrt error: micromath plus one Newton step is
/// about 2e-3 px off at distance 20, a few steps of the 200-wide red ramp.
fn close(a: Rgb888, b: Rgb888) -> bool {
    let d = |x: u8, y: u8| (x as i16 - y as i16).abs();
    d(a.r(), b.r()) <= 4 && d(a.g(), b.g()) <= 4 && d(a.b(), b.b()) <= 4
}

#[test]
fn radius_20_circle_uses_row_spans() {
    let aa = AntiAlias::over(BG);
    let mut t = Counting::new();
    fill_aa_circle((30.0, 30.0), 20.0, FG, &aa, &mut t).unwrap();

    // At most one call per row (43 rows), fewer where consecutive rows
    // share their stretch: 25 `fill_contiguous` calls. Before rows were
    // merged it took 119 (39 `fill_solid` runs of 1201 pixels and 80
    // `draw_iter` edge batches of 112 pixels), against the ~1300 one call
    // per pixel would take.
    assert_eq!(t.calls(), 25);
    assert_eq!(t.draw_iter, 0);
    assert_eq!(t.fill_solid, 0);
    assert_eq!(t.fill_contiguous_pixels, 1201 + 112);
}

#[test]
fn radius_20_circle_matches_per_pixel_reference() {
    let aa = AntiAlias::over(BG);
    let mut t = Counting::new();
    fill_aa_circle((30.0, 30.0), 20.0, FG, &aa, &mut t).unwrap();

    // Independent reference: coverage (r + 0.5 - d).clamp(0, 1) per pixel.
    // With an integer center, d² is an integer, so the full (d² <= 380.25)
    // and empty (d² >= 420.25) thresholds are never ties; blended colors
    // may differ by a few steps from the library's sqrt approximation.
    // The exact match against the former per-pixel loop is the unit test
    // `row_spans_match_per_pixel_loop` in `src/render/aa.rs`.
    for y in 0..64 {
        for x in 0..64 {
            let (dx, dy) = (x as f32 - 30.0, y as f32 - 30.0);
            let cov = (20.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let got = t.inner.get_pixel(Point::new(x, y));
            if cov <= 0.0 {
                assert_eq!(got, None, "({x}, {y}) should be untouched");
            } else if cov >= 1.0 {
                assert_eq!(got, Some(FG), "({x}, {y}) should be solid");
            } else {
                let got = got.unwrap_or_else(|| panic!("({x}, {y}) should be drawn"));
                assert!(
                    close(got, blend(cov)),
                    "({x}, {y}): {got:?} vs {:?}",
                    blend(cov)
                );
            }
        }
    }
}

#[test]
fn clipped_circle_spans_stay_inside_target() {
    // MockDisplay panics on out-of-bounds pixels, so this checks the spans
    // are clipped like the per-pixel loop was.
    let aa = AntiAlias::over(BG);
    let mut t = Counting::new();
    fill_aa_circle((2.0, 60.0), 20.0, FG, &aa, &mut t).unwrap();
    assert!(t.calls() > 0);
    // 13 calls; 47 (23 fill_solid, 24 draw_iter) before rows were merged.
    assert!(t.calls() <= 13, "{} draw calls", t.calls());
}

#[test]
fn ring_and_sector_use_row_spans() {
    let aa = AntiAlias::over(BG);

    let mut ring = Counting::new();
    draw_aa_ring((30.0, 30.0), 20.0, 10.0, FG, &aa, &mut ring).unwrap();
    // One call per stretch of the row (two across the hole), fewer where
    // rows merge: 58 calls. Before, up to two solid runs and three edge
    // batches per row: 161 calls (60 fill_solid of 852 pixels, 101
    // draw_iter of 168 pixels).
    assert_eq!(ring.calls(), 58, "ring: {} draw calls", ring.calls());
    assert_eq!(
        ring.fill_contiguous_pixels + ring.fill_solid_pixels + ring.draw_iter_pixels,
        852 + 168
    );
    assert_eq!(ring.inner.get_pixel(Point::new(30, 30)), None);

    let mut sector = Counting::new();
    fill_aa_sector(
        (30.0, 30.0),
        20.0,
        0.0,
        0.0,
        core::f32::consts::FRAC_PI_2 * 3.0,
        FG,
        &aa,
        &mut sector,
    )
    .unwrap();
    // 26 calls; 119 (39 fill_solid of 881 pixels, 80 draw_iter of 124
    // pixels) before rows were merged.
    assert_eq!(sector.calls(), 26, "sector: {} draw calls", sector.calls());
    assert_eq!(
        sector.fill_contiguous_pixels + sector.fill_solid_pixels + sector.draw_iter_pixels,
        881 + 124
    );
}
