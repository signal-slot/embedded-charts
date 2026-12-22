//! Edge-case pixel pins for the non-anti-aliased pie / donut path.
//!
//! First pinned from the per-pixel atan2 fill and re-pinned for the span fill
//! (657d6a5). With libm-math both fills give identical pixels except for the
//! single 100% slice; with the default micromath backend the span fill also
//! adds the rim pixels and slice-edge pixels micromath's approximate sqrt and
//! atan2 got wrong. Anti-aliasing stays OFF (the default), so the test passes
//! with and without `--all-features`.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const RED: Rgb565 = Rgb565::new(31, 0, 0);
const GREEN: Rgb565 = Rgb565::new(0, 63, 0);
const BLUE: Rgb565 = Rgb565::new(0, 0, 31);
const YELLOW: Rgb565 = Rgb565::new(31, 63, 0);
/// Color no chart draws; marks pixels left untouched.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);

/// Heap-backed framebuffer (tests run on std) with a clipping `draw_iter`.
struct Fb<C: PixelColor> {
    w: usize,
    h: usize,
    px: Vec<C>,
}

impl<C: PixelColor> Fb<C> {
    fn new(w: usize, h: usize, fill: C) -> Self {
        Self {
            w,
            h,
            px: vec![fill; w * h],
        }
    }
    fn get(&self, x: usize, y: usize) -> C {
        self.px[y * self.w + x]
    }
    /// FNV-1a over (x, y, color index) of every pixel; `key` maps a color to u32.
    #[cfg(feature = "floating-point")]
    fn hash(&self, key: impl Fn(C) -> u32) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..self.h {
            for x in 0..self.w {
                eat(x as u8);
                eat(y as u8);
                for b in key(self.get(x, y)).to_le_bytes() {
                    eat(b);
                }
            }
        }
        h
    }
    fn count(&self, c: C) -> usize {
        self.px.iter().filter(|&&p| p == c).count()
    }
}

impl<C: PixelColor> OriginDimensions for Fb<C> {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
    }
}

impl<C: PixelColor> DrawTarget for Fb<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < self.w && (p.y as usize) < self.h {
                self.px[p.y as usize * self.w + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, v) in values.iter().enumerate() {
        s.push(Point2D::new(i as f32, *v)).unwrap();
    }
    s
}

#[cfg(feature = "floating-point")]
fn rgb_key(c: Rgb565) -> u32 {
    use embedded_graphics::pixelcolor::raw::RawU16;
    RawU16::from(c).into_inner() as u32
}

struct Case<'a> {
    values: &'a [f32],
    radius: u32,
    donut: Option<u32>,
    start_deg: f32,
    /// Viewport top-left and size; the pie is centred in it.
    vp: (i32, i32, u32, u32),
    /// Framebuffer size.
    fb: (usize, usize),
}

fn render(c: Case) -> Fb<Rgb565> {
    let mut b = PieChart::builder()
        .radius(c.radius)
        .colors(&[RED, GREEN, BLUE, YELLOW])
        .start_angle(c.start_deg);
    if let Some(r) = c.donut {
        b = b.donut(r);
    }
    let chart = b.build().unwrap();
    let mut fb = Fb::new(c.fb.0, c.fb.1, UNTOUCHED);
    chart
        .draw(
            &series(c.values),
            &ChartConfig::default(),
            Rectangle::new(Point::new(c.vp.0, c.vp.1), Size::new(c.vp.2, c.vp.3)),
            &mut fb,
        )
        .unwrap();
    fb
}

fn square(values: &[f32], radius: u32, donut: Option<u32>, start_deg: f32) -> Fb<Rgb565> {
    let side = 2 * radius + 8;
    render(Case {
        values,
        radius,
        donut,
        start_deg,
        vp: (0, 0, side, side),
        fb: (side as usize, side as usize),
    })
}

// ---- Pinned hashes (anti-aliasing off) ----
//
// Re-pinned for the horizontal-span fill (commit "perf: fill pie slices as
// horizontal spans"). Compared pixel by pixel with the per-pixel atan2 fill
// it replaced: with the default (micromath) backend each disc gains the rim
// pixels within `radius + 0.5` that micromath's approximate sqrt left out
// (40 at radius 28, 588 at radius 50; 10 in the clipped quadrant), and in
// the 1%/99% pie one pixel next to a slice edge changes slice (micromath's
// atan2 put it on the wrong side). No other pixel changed. With `libm-math`
// old and new output are identical in every case except the single 100%
// slice, which now fills the disc.
//
// Re-pinned again when the centre pixel got a slice colour: in the pictures
// whose hash changed, no other pixel did.
#[cfg(feature = "floating-point")]
const SINGLE_FULL: u64 = 12077707526416776390;
#[cfg(feature = "floating-point")]
const OVER_PI: u64 = 7121358834870032875;
#[cfg(feature = "floating-point")]
const THIN_ONE_PERCENT: u64 = 17739388055464421127;
#[cfg(feature = "floating-point")]
const QUARTERS: u64 = 5735108164085844355;
#[cfg(feature = "floating-point")]
const QUARTERS_START_90: u64 = 8250591446252539023;
const DONUT_28: u64 = 18174604452775070281;
const DONUT_50: u64 = 14350863625831889875;
#[cfg(feature = "floating-point")]
const PIE_R50: u64 = 12020824274440672853;
#[cfg(feature = "floating-point")]
const CLIPPED: u64 = 17388495503803604329;
#[cfg(feature = "floating-point")]
const BINARY_128X64: u64 = 7330913257955532492;

#[test]
fn single_full_slice() {
    // Radius 28: centre of a 64x64 viewport is (32, 32).
    let fb = square(&[100.0], 28, None, 0.0);
    // The centre belongs to the disc.
    assert_eq!(fb.get(32, 32), RED);

    #[cfg(feature = "floating-point")]
    {
        // A single 100% slice fills the whole disc: every pixel within
        // radius + 0.5 of the centre (dx^2 + dy^2 <= r^2 + r).
        // (Before the span rewrite it drew only the 28 pixels on its start ray.)
        let r2 = 28 * 28 + 28;
        let mut disc = 0;
        for y in 0..64i32 {
            for x in 0..64i32 {
                let (dx, dy) = (x - 32, y - 32);
                let inside = dx * dx + dy * dy <= r2;
                let want = if inside { RED } else { UNTOUCHED };
                assert_eq!(fb.get(x as usize, y as usize), want, "({x}, {y})");
                disc += inside as usize;
            }
        }
        for x in 33..=60 {
            assert_eq!(fb.get(x, 32), RED, "x={x}");
        }
        assert_eq!(disc, 2561);
        assert_eq!(fb.count(UNTOUCHED), 64 * 64 - disc);
        assert_eq!(fb.count(RED), 2561);
    }
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(rgb_key), SINGLE_FULL);
}

#[test]
fn slice_larger_than_pi() {
    // 75% / 25%: first slice spans 3pi/2 (> pi).
    let fb = square(&[75.0, 25.0], 28, None, 0.0);
    assert_eq!(fb.get(48, 28), RED); // right, upper
    assert_eq!(fb.get(16, 40), RED); // left, lower
    assert_eq!(fb.get(40, 48), GREEN); // lower-right quadrant
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(rgb_key), OVER_PI);
}

#[test]
fn very_thin_slice() {
    let fb = square(&[1.0, 99.0], 28, None, 0.0);
    assert_eq!(fb.get(32, 32), fb.get(33, 32)); // centre: as right of it
                                                // With no math backend the fallback atan2 is too coarse to reach a 1 percent
                                                // wedge: it draws no red pixels at all, so the "thin but visible" lower
                                                // bound only holds when a backend is active.
    #[cfg(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    ))]
    assert!(fb.count(RED) > 0 && fb.count(RED) < fb.count(GREEN) / 20);
    // Without a backend it must still not exceed the thin bound.
    #[cfg(not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )))]
    assert!(fb.count(RED) < fb.count(GREEN) / 20);
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(rgb_key), THIN_ONE_PERCENT);
}

#[test]
fn boundaries_on_axes() {
    // Four equal slices: boundaries at 0, pi/2, pi, 3pi/2.
    let fb = square(&[25.0, 25.0, 25.0, 25.0], 28, None, 0.0);
    assert_eq!(fb.get(48, 20), RED);
    assert_eq!(fb.get(16, 20), GREEN);
    assert_eq!(fb.get(16, 44), BLUE);
    assert_eq!(fb.get(48, 44), YELLOW);
    // Pixels exactly on the axes (angle 0, pi/2, pi, 3pi/2).
    let on_axes = [(45, 32), (32, 19), (19, 32), (32, 45)];
    let axes: Vec<Rgb565> = on_axes.iter().map(|&(x, y)| fb.get(x, y)).collect();
    assert!(axes.iter().all(|&c| c != UNTOUCHED), "{axes:?}");
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(rgb_key), QUARTERS);
}

#[test]
fn boundaries_on_axes_rotated() {
    // Start angle of 90 degrees shifts every boundary by pi/2.
    let fb = square(&[25.0, 25.0, 25.0, 25.0], 28, None, 90.0);
    assert_eq!(fb.get(32, 32), fb.get(33, 32)); // centre: as right of it
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(rgb_key), QUARTERS_START_90);
}

#[test]
fn donut_odd_and_even_radius() {
    let v = [50.0, 30.0, 20.0];
    for (radius, inner, _expect) in [(28u32, 12u32, DONUT_28), (50, 20, DONUT_50)] {
        let fb = square(&v, radius, Some(inner), 0.0);
        let c = (radius + 4) as usize;
        assert_eq!(fb.get(c, c), Rgb565::WHITE, "hole at centre r={radius}");
        assert_eq!(fb.get(0, 0), UNTOUCHED);
        #[cfg(feature = "floating-point")]
        assert_eq!(fb.hash(rgb_key), _expect, "r={radius}");
    }
}

#[test]
fn plain_radius_50() {
    let fb = square(&[50.0, 30.0, 20.0], 50, None, 0.0);
    assert_eq!(fb.get(54, 54), fb.get(55, 54)); // centre: as right of it
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(rgb_key), PIE_R50);
}

#[test]
fn clipped_at_left_and_top() {
    // Viewport (-10,-10) 20x20: centre (0, 0), radius limited to 9; only one
    // quadrant is on the target.
    let fb = render(Case {
        values: &[40.0, 35.0, 25.0],
        radius: 28,
        donut: None,
        start_deg: 0.0,
        vp: (-10, -10, 20, 20),
        fb: (40, 40),
    });
    assert_eq!(fb.get(0, 0), fb.get(1, 0)); // centre: as right of it
    assert_ne!(fb.get(6, 5), UNTOUCHED);
    assert_eq!(fb.get(39, 39), UNTOUCHED);
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(rgb_key), CLIPPED);
}

#[test]
fn binary_color_128x64() {
    let chart = PieChart::<BinaryColor>::builder()
        .radius(28)
        .colors(&[BinaryColor::On, BinaryColor::Off])
        .build()
        .unwrap();
    let mut fb = Fb::new(128, 64, BinaryColor::Off);
    chart
        .draw(
            &series(&[60.0, 40.0]),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(128, 64)),
            &mut fb,
        )
        .unwrap();
    // Centre (64, 32); slice 0 (On) covers the upper-left-through-right arc.
    assert_eq!(fb.get(80, 20), BinaryColor::On);
    assert!(fb.count(BinaryColor::On) > 500);
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(|c| c.is_on() as u32), BINARY_128X64);
}
