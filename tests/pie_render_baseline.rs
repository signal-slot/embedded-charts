//! Golden pixel baseline for pie and donut charts.
//!
//! The hash constants below pin the rendering with anti-aliasing OFF (the
//! default). A default (`None`) anti-alias option must leave the output
//! byte-for-byte unchanged, so this test must pass both with and without
//! `--all-features`.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 64;
const H: usize = 64;

/// Color no chart draws; marks pixels left untouched.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
const RED: Rgb565 = Rgb565::new(31, 0, 0);
const GREEN: Rgb565 = Rgb565::new(0, 63, 0);
const BLUE: Rgb565 = Rgb565::new(0, 0, 31);

/// Fixed-size, alloc-free framebuffer.
struct Fb {
    px: [Rgb565; W * H],
}

impl Fb {
    fn new() -> Self {
        Self {
            px: [UNTOUCHED; W * H],
        }
    }
    fn get(&self, x: usize, y: usize) -> Rgb565 {
        self.px[y * W + x]
    }
    /// FNV-1a over (x, y, raw color) of every pixel.
    #[cfg(feature = "floating-point")]
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..H {
            for x in 0..W {
                eat(x as u8);
                eat(y as u8);
                let raw: u16 =
                    embedded_graphics::pixelcolor::raw::RawU16::from(self.get(x, y)).into_inner();
                eat(raw as u8);
                eat((raw >> 8) as u8);
            }
        }
        h
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.px[p.y as usize * W + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

fn data() -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, v) in [50.0f32, 30.0, 20.0].iter().enumerate() {
        s.push(Point2D::new(i as f32, *v)).unwrap();
    }
    s
}

fn render(donut: Option<u32>) -> Fb {
    let mut b = PieChart::builder().radius(28).colors(&[RED, GREEN, BLUE]);
    if let Some(r) = donut {
        b = b.donut(r);
    }
    let chart = b.build().unwrap();
    let mut fb = Fb::new();
    chart
        .draw(
            &data(),
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
            &mut fb,
        )
        .unwrap();
    fb
}

// Pinned with anti-aliasing off.
//
// Re-pinned when slices became horizontal spans: the disc is now exactly the
// pixels whose centre is within `radius + 0.5` of the centre (integer test),
// where the per-pixel micromath `sqrt` of the default backend used to leave
// out 40 rim pixels. No pixel changed slice.
//
// PIE_HASH was re-pinned again when the centre pixel got a slice colour (was
// 0x9c1a_4b48_e4af_cb13); no other pixel changed.
#[cfg(feature = "floating-point")]
const PIE_HASH: u64 = 0x21c1_693a_602d_7177;
#[cfg(feature = "floating-point")]
const DONUT_HASH: u64 = 0x38e8_c2c2_6c35_43b9;

/// Pixels with `dx² + dy² <= r² + r` (distance at most `r + 0.5`)
/// around the viewport centre (32, 32).
fn disc_pixels(r: i32) -> usize {
    let mut n = 0;
    for y in 0..H as i32 {
        for x in 0..W as i32 {
            let d2 = (x - 32) * (x - 32) + (y - 32) * (y - 32);
            if d2 <= r * r + r {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn pie_pixels_are_pinned() {
    let fb = render(None);
    // Viewport center is (32, 32); slices run counter-clockwise from 0 rad.
    assert_eq!(fb.get(48, 28), RED); // right, upper half: slice 0
    assert_eq!(fb.get(16, 40), GREEN); // left/lower-left: slice 1
    assert_eq!(fb.get(40, 48), BLUE); // lower-right: slice 2
    assert_eq!(fb.get(32, 32), fb.get(33, 32)); // center: as right of it
    assert_eq!(fb.get(2, 2), UNTOUCHED); // outside radius
    assert_eq!(fb.get(32, 3), UNTOUCHED); // just outside radius 28
    let drawn = fb.px.iter().filter(|&&c| c != UNTOUCHED).count();
    assert_eq!(drawn, disc_pixels(28));
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(), PIE_HASH);
}

#[test]
fn donut_pixels_are_pinned() {
    let fb = render(Some(12));
    assert_eq!(fb.get(48, 28), RED);
    assert_eq!(fb.get(16, 40), GREEN);
    assert_eq!(fb.get(40, 48), BLUE);
    assert_eq!(fb.get(32, 32), Rgb565::WHITE); // donut hole
    assert_eq!(fb.get(2, 2), UNTOUCHED);
    #[cfg(feature = "floating-point")]
    assert_eq!(fb.hash(), DONUT_HASH);
}
