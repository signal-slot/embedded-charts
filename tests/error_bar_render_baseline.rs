//! Golden pixel baseline for the error bar renderer, one pinned set per math backend.
//!
//! Each case records `(FNV-1a hash of every pixel, lit pixel count)` on a
//! 128x64 `BinaryColor` and a 320x240 `Rgb565` target. The active backend is
//! chosen like the library does: floating-point > libm-math > fixed-point >
//! cordic-math > integer-math. Regenerate with
//! `PIN_PRINT=1 cargo test --no-default-features --features "<backend>,error-bars" --test error_bar_render_baseline -- --nocapture`.
//!
//! The renderer is drawn alone over the viewport a line chart would use (same
//! margins and bounds); it needs no line chart to render.

#![cfg(feature = "error-bars")]

use embedded_charts::chart::error_bar::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::chart::traits::Margins;
use embedded_charts::data::{bounds::DataBounds, point::Point2D};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

// ---- Harness ----

/// Frame buffer over any pixel colour, with a background marker.
struct Fb<C: PixelColor> {
    w: usize,
    h: usize,
    bg: C,
    px: Vec<C>,
}

impl<C: PixelColor> Fb<C> {
    fn new(w: usize, h: usize, bg: C) -> Self {
        Self {
            w,
            h,
            bg,
            px: vec![bg; w * h],
        }
    }

    /// (FNV-1a over (x, y, raw colour) of every pixel, number of pixels != background).
    fn stats(&self, key: impl Fn(C) -> u32) -> (u64, u32) {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |b: u8| {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        let mut lit = 0;
        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.px[y * self.w + x];
                for b in (x as u16).to_le_bytes() {
                    eat(b);
                }
                for b in (y as u16).to_le_bytes() {
                    eat(b);
                }
                for b in key(c).to_le_bytes() {
                    eat(b);
                }
                if c != self.bg {
                    lit += 1;
                }
            }
        }
        (hash, lit)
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

fn bin_key(c: BinaryColor) -> u32 {
    c.is_on() as u32
}

fn rgb_key(c: Rgb565) -> u32 {
    RawU16::from(c).into_inner() as u32
}

/// Check `got` against the pinned values of the active math backend.
/// Run with `PIN_PRINT=1 cargo test -- --nocapture` to print new values.
fn check(got: &[(&str, (u64, u32))], want: &[(u64, u32)]) {
    if std::env::var_os("PIN_PRINT").is_some() {
        for (name, (h, l)) in got {
            eprintln!("PIN {name}: ({h:#018x}, {l}),");
        }
        return;
    }
    assert_eq!(got.len(), want.len());
    for ((name, g), w) in got.iter().zip(want) {
        assert_eq!(g, w, "{name}");
    }
}

fn data8() -> ErrorBarData<8> {
    let mut d = ErrorBarData::new();
    for i in 0..8 {
        let x = i as f32;
        let y = 5.0 + ((i * 3) % 5) as f32;
        let e = match i % 4 {
            0 => ErrorValue::symmetric(1.5),
            1 => ErrorValue::asymmetric(0.5, 2.5),
            2 => ErrorValue::asymmetric(2.0, 0.0).with_x(0.4),
            _ => ErrorValue::symmetric(1.0).with_x_asymmetric(0.2, 0.6),
        };
        d.push(ErrorPoint::new(Point2D::new(x, y), e)).unwrap();
    }
    d
}

#[derive(Clone, Copy)]
struct Cfg {
    width: u32,
    cap: u32,
    margins: u32,
    /// Fixed bounds that clip the larger errors (y range 6..10).
    clipped: bool,
}

const CFGS: [(&str, Cfg); 4] = [
    (
        "caps5",
        Cfg {
            width: 1,
            cap: 5,
            margins: 10,
            clipped: false,
        },
    ),
    (
        "nocap",
        Cfg {
            width: 1,
            cap: 0,
            margins: 4,
            clipped: false,
        },
    ),
    (
        "thick_cap8",
        Cfg {
            width: 3,
            cap: 8,
            margins: 8,
            clipped: false,
        },
    ),
    (
        "clipped",
        Cfg {
            width: 1,
            cap: 6,
            margins: 6,
            clipped: true,
        },
    ),
];

fn draw_bars<C: PixelColor + From<Rgb565>>(fb: &mut Fb<C>, color: C, cfg: Cfg) {
    let mut b = ErrorBarRenderer::<C>::builder()
        .color(color)
        .line_width(cfg.width)
        .cap_width(cfg.cap)
        .margins(Margins::all(cfg.margins));
    if cfg.clipped {
        b = b.bounds(DataBounds::new(-0.5, 7.5, 6.0, 10.0).unwrap());
    }
    let r = b.build();
    let vp = Rectangle::new(Point::zero(), fb.size());
    r.draw(&data8(), vp, fb).unwrap();
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn run_all() -> Vec<(&'static str, (u64, u32))> {
    let mut out = Vec::new();
    for (name, cfg) in CFGS {
        let mut fb = Fb::new(128, 64, BinaryColor::Off);
        draw_bars(&mut fb, BinaryColor::On, cfg);
        out.push((leak(format!("bin_{name}")), fb.stats(bin_key)));
    }
    for (name, cfg) in CFGS {
        let mut fb = Fb::new(320, 240, Rgb565::BLACK);
        draw_bars(&mut fb, Rgb565::new(31, 20, 0), cfg);
        out.push((leak(format!("rgb_{name}")), fb.stats(rgb_key)));
    }
    out
}

#[test]
fn error_bar_pixels_are_pinned() {
    check(&run_all(), &EXPECTED);
}

// ---- Pinned values per math backend ----
// Precedence: floating-point > libm-math > fixed-point > cordic-math > integer-math.
#[cfg(feature = "floating-point")]
const EXPECTED: [(u64, u32); 8] = [
    (0x2336433d3a4e7e94, 263),  // bin_caps5
    (0x7e82401ec2733ba5, 218),  // bin_nocap
    (0x521b4dffe369b145, 1014), // bin_thick_cap8
    (0x578f1eaed91c9635, 298),  // bin_clipped
    (0xc8e07a8c988625ed, 848),  // rgb_caps5
    (0x56613df07db470d3, 799),  // rgb_nocap
    (0x3ec5c8d62decc097, 2769), // rgb_thick_cap8
    (0xcd8ac7e564d95c71, 802),  // rgb_clipped
];
#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
const EXPECTED: [(u64, u32); 8] = [
    (0x2336433d3a4e7e94, 263),  // bin_caps5
    (0x7e82401ec2733ba5, 218),  // bin_nocap
    (0x521b4dffe369b145, 1014), // bin_thick_cap8
    (0x578f1eaed91c9635, 298),  // bin_clipped
    (0xc8e07a8c988625ed, 848),  // rgb_caps5
    (0x56613df07db470d3, 799),  // rgb_nocap
    (0x3ec5c8d62decc097, 2769), // rgb_thick_cap8
    (0xcd8ac7e564d95c71, 802),  // rgb_clipped
];
#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
const EXPECTED: [(u64, u32); 8] = [
    (0x2336433d3a4e7e94, 263),  // bin_caps5
    (0x7e82401ec2733ba5, 218),  // bin_nocap
    (0x521b4dffe369b145, 1014), // bin_thick_cap8
    (0x578f1eaed91c9635, 298),  // bin_clipped
    (0xc8e07a8c988625ed, 848),  // rgb_caps5
    (0x56613df07db470d3, 799),  // rgb_nocap
    (0x3ec5c8d62decc097, 2769), // rgb_thick_cap8
    (0xcd8ac7e564d95c71, 802),  // rgb_clipped
];
#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
const EXPECTED: [(u64, u32); 8] = [
    (0x2336433d3a4e7e94, 263),  // bin_caps5
    (0x7e82401ec2733ba5, 218),  // bin_nocap
    (0x521b4dffe369b145, 1014), // bin_thick_cap8
    (0x578f1eaed91c9635, 298),  // bin_clipped
    (0xc8e07a8c988625ed, 848),  // rgb_caps5
    (0x56613df07db470d3, 799),  // rgb_nocap
    (0x3ec5c8d62decc097, 2769), // rgb_thick_cap8
    (0xcd8ac7e564d95c71, 802),  // rgb_clipped
];
#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
const EXPECTED: [(u64, u32); 8] = [
    (0x2336433d3a4e7e94, 263),  // bin_caps5
    (0x7e82401ec2733ba5, 218),  // bin_nocap
    (0x521b4dffe369b145, 1014), // bin_thick_cap8
    (0x578f1eaed91c9635, 298),  // bin_clipped
    (0xc8e07a8c988625ed, 848),  // rgb_caps5
    (0x56613df07db470d3, 799),  // rgb_nocap
    (0x3ec5c8d62decc097, 2769), // rgb_thick_cap8
    (0xcd8ac7e564d95c71, 802),  // rgb_clipped
];
