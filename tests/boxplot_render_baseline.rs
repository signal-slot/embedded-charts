//! Golden pixel baseline for the box plot chart, one pinned set per math backend.
//!
//! Each case records `(FNV-1a hash of every pixel, lit pixel count)` on a
//! 128x64 `BinaryColor` and a 320x240 `Rgb565` target. The active backend is
//! chosen like the library does: floating-point > libm-math > fixed-point >
//! cordic-math > integer-math. Regenerate with
//! `PIN_PRINT=1 cargo test --no-default-features --features "<backend>,box-plot" --test boxplot_render_baseline -- --nocapture`.

#![cfg(feature = "box-plot")]

use embedded_charts::chart::boxplot::{BoxPlotChart, BoxPlotData, BoxPlotStats};
use embedded_charts::chart::traits::Margins;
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

fn data5() -> BoxPlotData<8> {
    // min, q1, median, q3, max. Category 3 is degenerate (a flat box) and
    // category 4 has a long upper whisker, standing in for an outlier.
    let rows = [
        (2.0, 4.0, 5.0, 7.0, 9.0),
        (1.0, 3.5, 6.0, 8.0, 10.0),
        (4.0, 5.0, 5.5, 6.5, 8.0),
        (3.0, 6.0, 6.0, 6.0, 7.0),
        (0.0, 2.0, 3.0, 4.0, 15.0),
    ];
    let mut d = BoxPlotData::new();
    for (a, b, c, e, f) in rows {
        d.push(BoxPlotStats::new(a, b, c, e, f).unwrap()).unwrap();
    }
    d
}

#[derive(Clone, Copy)]
struct Cfg {
    fixed_w: Option<u32>,
    fraction: f32,
    cap: u32,
    spacing: u32,
    margins: u32,
    range: Option<(f32, f32)>,
    background: bool,
}

const CFGS: [(&str, Cfg); 4] = [
    (
        "default",
        Cfg {
            fixed_w: None,
            fraction: 0.6,
            cap: 5,
            spacing: 2,
            margins: 0,
            range: None,
            background: false,
        },
    ),
    (
        "fixed_nocap",
        Cfg {
            fixed_w: Some(9),
            fraction: 0.6,
            cap: 0,
            spacing: 2,
            margins: 4,
            range: None,
            background: false,
        },
    ),
    (
        "wide_range_bg",
        Cfg {
            fixed_w: None,
            fraction: 0.9,
            cap: 9,
            spacing: 4,
            margins: 6,
            range: Some((-2.0, 18.0)),
            background: true,
        },
    ),
    (
        "narrow_clamped",
        Cfg {
            fixed_w: None,
            fraction: 0.2,
            cap: 3,
            spacing: 0,
            margins: 2,
            range: Some((2.0, 9.0)),
            background: false,
        },
    ),
];

fn draw_plot<C: PixelColor + From<Rgb565>>(
    fb: &mut Fb<C>,
    cols: [C; 4], // box, median, whisker, background
    cfg: Cfg,
) {
    let mut b = BoxPlotChart::<C>::builder()
        .box_color(cols[0])
        .median_color(cols[1])
        .whisker_color(cols[2])
        .cap_width(cfg.cap)
        .spacing(cfg.spacing)
        .margins(Margins::all(cfg.margins));
    b = match cfg.fixed_w {
        Some(w) => b.box_width_px(w),
        None => b.box_width_fraction(cfg.fraction),
    };
    if let Some((lo, hi)) = cfg.range {
        b = b.value_range(lo, hi);
    }
    if cfg.background {
        b = b.background_color(cols[3]);
    }
    let chart = b.build().unwrap();
    let vp = Rectangle::new(Point::zero(), fb.size());
    chart.draw(&data5(), vp, fb).unwrap();
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn run_all() -> Vec<(&'static str, (u64, u32))> {
    let mut out = Vec::new();
    for (name, cfg) in CFGS {
        let mut fb = Fb::new(128, 64, BinaryColor::Off);
        let cols = [
            BinaryColor::On,
            BinaryColor::Off,
            BinaryColor::On,
            BinaryColor::On,
        ];
        draw_plot(&mut fb, cols, cfg);
        out.push((leak(format!("bin_{name}")), fb.stats(bin_key)));
    }
    let cols = [
        Rgb565::new(5, 20, 20),
        Rgb565::WHITE,
        Rgb565::new(31, 63, 0),
        Rgb565::new(4, 8, 4),
    ];
    for (name, cfg) in CFGS {
        let mut fb = Fb::new(320, 240, Rgb565::BLACK);
        draw_plot(&mut fb, cols, cfg);
        out.push((leak(format!("rgb_{name}")), fb.stats(rgb_key)));
    }
    out
}

#[test]
fn boxplot_pixels_are_pinned() {
    check(&run_all(), &EXPECTED);
}

// ---- Pinned values per math backend ----
// Precedence: floating-point > libm-math > fixed-point > cordic-math > integer-math.
#[cfg(feature = "floating-point")]
const EXPECTED: [(u64, u32); 8] = [
    (0xbb0430b60d832365, 848),   // bin_default
    (0x9715b1be2f8c7884, 471),   // bin_fixed_nocap
    (0xf2e305a06e138df4, 8097),  // bin_wide_range_bg
    (0x2bf1922fde869044, 635),   // bin_narrow_clamped
    (0x347111c0ca5acf68, 7325),  // rgb_default
    (0x145e2126a458e1a5, 1998),  // rgb_fixed_nocap
    (0x2cef99d963b2b01a, 76800), // rgb_wide_range_bg
    (0xc6519085ae2f0ccd, 5484),  // rgb_narrow_clamped
];
#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
const EXPECTED: [(u64, u32); 8] = [
    (0xbb0430b60d832365, 848),   // bin_default
    (0x9715b1be2f8c7884, 471),   // bin_fixed_nocap
    (0xf2e305a06e138df4, 8097),  // bin_wide_range_bg
    (0x2bf1922fde869044, 635),   // bin_narrow_clamped
    (0x347111c0ca5acf68, 7325),  // rgb_default
    (0x145e2126a458e1a5, 1998),  // rgb_fixed_nocap
    (0x2cef99d963b2b01a, 76800), // rgb_wide_range_bg
    (0xc6519085ae2f0ccd, 5484),  // rgb_narrow_clamped
];
#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
const EXPECTED: [(u64, u32); 8] = [
    (0xbb0430b60d832365, 848),   // bin_default
    (0x9715b1be2f8c7884, 471),   // bin_fixed_nocap
    (0xf2e305a06e138df4, 8097),  // bin_wide_range_bg
    (0x2bf1922fde869044, 635),   // bin_narrow_clamped
    (0x347111c0ca5acf68, 7325),  // rgb_default
    (0x145e2126a458e1a5, 1998),  // rgb_fixed_nocap
    (0x2cef99d963b2b01a, 76800), // rgb_wide_range_bg
    (0xc6519085ae2f0ccd, 5484),  // rgb_narrow_clamped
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
    (0xbb0430b60d832365, 848),   // bin_default
    (0x9715b1be2f8c7884, 471),   // bin_fixed_nocap
    (0xf2e305a06e138df4, 8097),  // bin_wide_range_bg
    (0x2bf1922fde869044, 635),   // bin_narrow_clamped
    (0x347111c0ca5acf68, 7325),  // rgb_default
    (0x145e2126a458e1a5, 1998),  // rgb_fixed_nocap
    (0x2cef99d963b2b01a, 76800), // rgb_wide_range_bg
    (0xc6519085ae2f0ccd, 5484),  // rgb_narrow_clamped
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
    (0xbb0430b60d832365, 848),   // bin_default
    (0x9715b1be2f8c7884, 471),   // bin_fixed_nocap
    (0xf2e305a06e138df4, 8097),  // bin_wide_range_bg
    (0x2bf1922fde869044, 635),   // bin_narrow_clamped
    (0x347111c0ca5acf68, 7325),  // rgb_default
    (0x145e2126a458e1a5, 1998),  // rgb_fixed_nocap
    (0x2cef99d963b2b01a, 76800), // rgb_wide_range_bg
    (0xc6519085ae2f0ccd, 5484),  // rgb_narrow_clamped
];
