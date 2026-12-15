//! Per-pixel reference test for the anti-aliased polyline.
//!
//! `draw_aa_polyline` and `draw_aa_polyline_iter` are compared, pixel by
//! pixel, against an independent implementation of today's algorithm
//! written in this file. It guards later changes of the drawing strategy
//! (for example row spans), which must stay pixel-identical.

#![cfg(feature = "anti-aliasing")]

use embedded_charts::math::{Math, NumericConversion};
use embedded_charts::render::aa::{draw_aa_polyline, draw_aa_polyline_iter, AntiAlias};
use embedded_graphics::{
    pixelcolor::{Rgb565, Rgb888, RgbColor},
    prelude::*,
    primitives::Rectangle,
    Pixel,
};

const W: i32 = 48;
const H: i32 = 40;

/// Heap-backed frame buffer that counts the writes to each pixel.
struct Frame<C: PixelColor> {
    px: Vec<C>,
    writes: Vec<u32>,
}

impl<C: PixelColor> Frame<C> {
    fn new(bg: C) -> Self {
        Self {
            px: vec![bg; (W * H) as usize],
            writes: vec![0; (W * H) as usize],
        }
    }
    fn put(&mut self, x: i32, y: i32, c: C) {
        assert!(
            (0..W).contains(&x) && (0..H).contains(&y),
            "write outside target"
        );
        let i = (y * W + x) as usize;
        self.px[i] = c;
        self.writes[i] += 1;
    }
}

impl<C: PixelColor> OriginDimensions for Frame<C> {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl<C: PixelColor> DrawTarget for Frame<C> {
    type Color = C;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(&mut self, it: I) -> Result<(), Self::Error> {
        for Pixel(p, c) in it {
            self.put(p.x, p.y, c);
        }
        Ok(())
    }
    fn fill_solid(&mut self, area: &Rectangle, c: C) -> Result<(), Self::Error> {
        for p in area.points() {
            self.put(p.x, p.y, c);
        }
        Ok(())
    }
}

type P = (f32, f32);

fn sqrt(x: f32) -> f32 {
    // The square root primitive is the configured math backend's; the
    // Newton step and everything else is reimplemented here.
    let e = f32::from_number(Math::sqrt(x.to_number()));
    if e <= f32::EPSILON {
        return 0.0;
    }
    0.5 * (e + x / e)
}

fn dist(p: P, a: P, b: P) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq <= f32::EPSILON {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len_sq).clamp(0.0, 1.0)
    };
    let (ex, ey) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    sqrt(ex * ex + ey * ey)
}

fn cov(p: P, a: P, b: P, half: f32) -> f32 {
    (half + 0.5 - dist(p, a, b)).clamp(0.0, 1.0)
}

fn mix(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t + 0.5) as u8
}

/// Reference render; returns the frame (with per-pixel write counts).
fn reference<C>(pts: &[P], width: f32, color: C, bg: C) -> Frame<C>
where
    C: PixelColor + Into<Rgb888> + From<Rgb888>,
{
    let mut f = Frame::new(bg);
    if pts.len() < 2 {
        return f;
    }
    let half = width.max(1.0) * 0.5;
    let pad = half + 1.0;
    let (b3, f3): (Rgb888, Rgb888) = (bg.into(), color.into());
    for i in 0..pts.len() - 1 {
        let (a, b) = (pts[i], pts[i + 1]);
        let prev = if i > 0 { Some(pts[i - 1]) } else { None };
        let next = pts.get(i + 2).copied();
        let x0 = ((a.0.min(b.0) - pad) as i32).max(0);
        let x1 = ((a.0.max(b.0) + pad) as i32 + 1).min(W - 1);
        let y0 = ((a.1.min(b.1) - pad) as i32).max(0);
        let y1 = ((a.1.max(b.1) + pad) as i32 + 1).min(H - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = (x as f32, y as f32);
                let c = cov(p, a, b, half);
                if c <= 0.0 {
                    continue;
                }
                if prev.is_some_and(|q| cov(p, q, a, half) > c) {
                    continue;
                }
                if next.is_some_and(|n| cov(p, b, n, half) >= c) {
                    continue;
                }
                let out = if c >= 1.0 {
                    color
                } else {
                    C::from(Rgb888::new(
                        mix(b3.r(), f3.r(), c),
                        mix(b3.g(), f3.g(), c),
                        mix(b3.b(), f3.b(), c),
                    ))
                };
                f.put(x, y, out);
            }
        }
    }
    f
}

struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 >> 8
    }
    /// Uniform in `[lo, hi)` with quarter-pixel steps.
    fn coord(&mut self, lo: f32, hi: f32) -> f32 {
        let steps = ((hi - lo) * 4.0) as u32;
        lo + (self.next() % steps) as f32 / 4.0
    }
}

fn cases() -> Vec<(Vec<P>, f32)> {
    let widths = [1.0, 1.5, 2.0, 3.0, 5.0];
    let mut rng = Lcg(12345);
    let mut v: Vec<(Vec<P>, f32)> = Vec::new();
    // Random polylines, inside and partly outside the target.
    for i in 0..22 {
        let n = 2 + (rng.next() % 9) as usize;
        let outside = i % 3 == 2;
        let (lx, hx, ly, hy) = if outside {
            (-15.0, W as f32 + 15.0, -15.0, H as f32 + 15.0)
        } else {
            (0.0, W as f32, 0.0, H as f32)
        };
        let pts = (0..n)
            .map(|_| (rng.coord(lx, hx), rng.coord(ly, hy)))
            .collect();
        v.push((pts, widths[i % widths.len()]));
    }
    for &w in &widths {
        // Sharp turns (hairpin), collinear, repeated points, single segment.
        v.push((vec![(5.0, 5.0), (40.0, 20.0), (6.0, 21.5), (30.0, 35.0)], w));
        v.push((
            vec![(3.0, 10.0), (12.0, 10.0), (25.0, 10.0), (44.0, 10.0)],
            w,
        ));
        v.push((
            vec![
                (3.0, 3.0),
                (20.0, 20.0),
                (20.0, 20.0),
                (20.0, 20.0),
                (40.0, 8.0),
            ],
            w,
        ));
        v.push((vec![(4.5, 7.25), (41.0, 30.5)], w));
    }
    // Fewer than two points, and a fully clipped line.
    v.push((vec![], 2.0));
    v.push((vec![(10.0, 10.0)], 3.0));
    v.push((vec![(-40.0, -40.0), (-30.0, -35.0), (-20.0, -30.0)], 2.0));
    v
}

fn check<C>(bg: C, color: C)
where
    C: PixelColor + Into<Rgb888> + From<Rgb888> + core::fmt::Debug,
    Rgb888: From<C>,
{
    let aa = AntiAlias::over(bg);
    let list = cases();
    assert!(list.len() >= 30);
    for (idx, (pts, w)) in list.iter().enumerate() {
        let want = reference(pts, *w, color, bg);

        let mut got = Frame::new(bg);
        draw_aa_polyline(pts, *w, color, &aa, &mut got).unwrap();
        let mut got_iter = Frame::new(bg);
        draw_aa_polyline_iter(pts.iter().copied(), *w, color, &aa, &mut got_iter).unwrap();

        for (name, g) in [("slice", &got), ("iter", &got_iter)] {
            for i in 0..(W * H) as usize {
                assert_eq!(
                    g.px[i],
                    want.px[i],
                    "case {idx} ({name}) w={w}: pixel ({}, {}) differs",
                    i as i32 % W,
                    i as i32 / W
                );
                // A pixel is never written more often than the reference
                // does, and a lone segment writes each pixel at most once.
                assert!(
                    g.writes[i] <= want.writes[i],
                    "case {idx} ({name}): extra write"
                );
                if pts.len() == 2 {
                    assert!(g.writes[i] <= 1, "case {idx} ({name}): pixel written twice");
                }
            }
        }
    }
}

#[test]
fn polyline_matches_reference_rgb888() {
    check(Rgb888::new(10, 20, 30), Rgb888::new(250, 120, 40));
}

#[test]
fn polyline_matches_reference_rgb565() {
    check(Rgb565::BLACK, Rgb565::new(31, 20, 5));
}

#[test]
fn reference_draws_something() {
    let r = reference(
        &[(5.0, 5.0), (40.0, 30.0)],
        2.0,
        Rgb888::WHITE,
        Rgb888::BLACK,
    );
    assert!(r.writes.iter().any(|&w| w > 0));
}
