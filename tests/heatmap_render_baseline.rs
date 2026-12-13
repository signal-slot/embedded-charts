//! Golden pixel baseline for the heatmap chart, one pinned set per math backend.
//!
//! Each case records `(FNV-1a hash of every pixel, lit pixel count)` on a
//! 128x64 `BinaryColor` and a 320x240 `Rgb565` target. The active backend is
//! chosen like the library does: floating-point > libm-math > fixed-point >
//! cordic-math > integer-math. Regenerate with
//! `PIN_PRINT=1 cargo test --no-default-features --features "<backend>,heatmap" --test heatmap_render_baseline -- --nocapture`.

#![cfg(feature = "heatmap")]

use embedded_charts::chart::heatmap::{ColorRamp, HeatmapChart, HeatmapData};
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

#[derive(Clone, Copy)]
struct Cfg {
    gap: u32,
    border: bool,
    background: bool,
    margins: u32,
}

const CFGS: [(&str, Cfg); 4] = [
    (
        "plain",
        Cfg {
            gap: 0,
            border: false,
            background: false,
            margins: 0,
        },
    ),
    (
        "gap",
        Cfg {
            gap: 2,
            border: false,
            background: false,
            margins: 0,
        },
    ),
    (
        "border",
        Cfg {
            gap: 0,
            border: true,
            background: false,
            margins: 0,
        },
    ),
    (
        "gap_border_margin",
        Cfg {
            gap: 1,
            border: true,
            background: true,
            margins: 3,
        },
    ),
];

fn draw_grid<C: PixelColor, const COLS: usize, const ROWS: usize>(
    fb: &mut Fb<C>,
    pal: [C; 4],
    edge: C,
    back: C,
    cfg: Cfg,
    data: &HeatmapData<COLS, ROWS>,
) {
    let mut b = HeatmapChart::<C, 8>::builder()
        .ramp(ColorRamp::from_colors(&pal).unwrap())
        .value_range(0.0, 12.0)
        .cell_gap(cfg.gap)
        .margins(Margins::all(cfg.margins));
    if cfg.border {
        b = b.cell_border(edge, 1);
    }
    if cfg.background {
        b = b.background(back);
    }
    let chart = b.build().unwrap();
    let vp = Rectangle::new(Point::zero(), fb.size());
    chart.draw(data, vp, fb).unwrap();
}

fn data8x4() -> HeatmapData<8, 4> {
    let mut d = HeatmapData::<8, 4>::new();
    for r in 0..4 {
        for c in 0..8 {
            d.set(c, r, ((r * 8 + c) * 5 % 13) as f32).unwrap();
        }
    }
    d
}

fn data3x2() -> HeatmapData<3, 2> {
    HeatmapData::from_rows([[0.0, 6.0, 12.0], [9.0, 3.0, 7.5]])
}

fn run_all() -> Vec<(&'static str, (u64, u32))> {
    let mut out = Vec::new();
    for (name, cfg) in CFGS {
        let mut fb = Fb::new(128, 64, BinaryColor::Off);
        let pal = [
            BinaryColor::Off,
            BinaryColor::On,
            BinaryColor::Off,
            BinaryColor::On,
        ];
        draw_grid(
            &mut fb,
            pal,
            BinaryColor::On,
            BinaryColor::On,
            cfg,
            &data8x4(),
        );
        out.push((leak(format!("bin_8x4_{name}")), fb.stats(bin_key)));
        let mut fb = Fb::new(128, 64, BinaryColor::Off);
        draw_grid(
            &mut fb,
            pal,
            BinaryColor::On,
            BinaryColor::On,
            cfg,
            &data3x2(),
        );
        out.push((leak(format!("bin_3x2_{name}")), fb.stats(bin_key)));
    }
    let pal = [
        Rgb565::new(0, 0, 31),
        Rgb565::new(0, 63, 31),
        Rgb565::new(31, 63, 0),
        Rgb565::new(31, 0, 0),
    ];
    for (name, cfg) in CFGS {
        let mut fb = Fb::new(320, 240, Rgb565::BLACK);
        draw_grid(
            &mut fb,
            pal,
            Rgb565::WHITE,
            Rgb565::new(5, 10, 5),
            cfg,
            &data8x4(),
        );
        out.push((leak(format!("rgb_8x4_{name}")), fb.stats(rgb_key)));
        let mut fb = Fb::new(320, 240, Rgb565::BLACK);
        draw_grid(
            &mut fb,
            pal,
            Rgb565::WHITE,
            Rgb565::new(5, 10, 5),
            cfg,
            &data3x2(),
        );
        out.push((leak(format!("rgb_3x2_{name}")), fb.stats(rgb_key)));
    }
    out
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

#[test]
fn heatmap_pixels_are_pinned() {
    check(&run_all(), &EXPECTED);
}

// ---- Pinned values per math backend ----
// Precedence: floating-point > libm-math > fixed-point > cordic-math > integer-math.
#[cfg(feature = "floating-point")]
const EXPECTED: [(u64, u32); 16] = [
    (0x7e0f87584535cd25, 3328),  // bin_8x4_plain
    (0x94ecf6bb5bd7f425, 4032),  // bin_3x2_plain
    (0xb530e74db0d65555, 2548),  // bin_8x4_gap
    (0xf61a5163a29c3714, 3813),  // bin_3x2_gap
    (0x98d3650b85bd39c5, 4468),  // bin_8x4_border
    (0xa7f6b3fc7b011565, 4464),  // bin_3x2_border
    (0x96dd063f33660065, 5684),  // bin_8x4_gap_border_margin
    (0x77bd945aac6c7d15, 5228),  // bin_3x2_gap_border_margin
    (0x11b36a6590980a35, 76800), // rgb_8x4_plain
    (0xcd39f5f89ca6f185, 76320), // rgb_3x2_plain
    (0xd5f56283b52ebf1d, 70528), // rgb_8x4_gap
    (0x5158c5ccfa82e164, 74970), // rgb_3x2_gap
    (0x5d5aeb392602cb29, 76800), // rgb_8x4_border
    (0x4183e4e1675fe2e5, 76320), // rgb_3x2_border
    (0x2089e0adc0118759, 76800), // rgb_8x4_gap_border_margin
    (0x378a19ed7c68f0f1, 76800), // rgb_3x2_gap_border_margin
];
#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
const EXPECTED: [(u64, u32); 16] = [
    (0x7e0f87584535cd25, 3328),  // bin_8x4_plain
    (0x94ecf6bb5bd7f425, 4032),  // bin_3x2_plain
    (0xb530e74db0d65555, 2548),  // bin_8x4_gap
    (0xf61a5163a29c3714, 3813),  // bin_3x2_gap
    (0x98d3650b85bd39c5, 4468),  // bin_8x4_border
    (0xa7f6b3fc7b011565, 4464),  // bin_3x2_border
    (0x96dd063f33660065, 5684),  // bin_8x4_gap_border_margin
    (0x77bd945aac6c7d15, 5228),  // bin_3x2_gap_border_margin
    (0x11b36a6590980a35, 76800), // rgb_8x4_plain
    (0xcd39f5f89ca6f185, 76320), // rgb_3x2_plain
    (0xd5f56283b52ebf1d, 70528), // rgb_8x4_gap
    (0x5158c5ccfa82e164, 74970), // rgb_3x2_gap
    (0x5d5aeb392602cb29, 76800), // rgb_8x4_border
    (0x4183e4e1675fe2e5, 76320), // rgb_3x2_border
    (0x2089e0adc0118759, 76800), // rgb_8x4_gap_border_margin
    (0x378a19ed7c68f0f1, 76800), // rgb_3x2_gap_border_margin
];
#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
const EXPECTED: [(u64, u32); 16] = [
    (0x7e0f87584535cd25, 3328),  // bin_8x4_plain
    (0x94ecf6bb5bd7f425, 4032),  // bin_3x2_plain
    (0xb530e74db0d65555, 2548),  // bin_8x4_gap
    (0xf61a5163a29c3714, 3813),  // bin_3x2_gap
    (0x98d3650b85bd39c5, 4468),  // bin_8x4_border
    (0xa7f6b3fc7b011565, 4464),  // bin_3x2_border
    (0x96dd063f33660065, 5684),  // bin_8x4_gap_border_margin
    (0x77bd945aac6c7d15, 5228),  // bin_3x2_gap_border_margin
    (0x11b36a6590980a35, 76800), // rgb_8x4_plain
    (0xcd39f5f89ca6f185, 76320), // rgb_3x2_plain
    (0xd5f56283b52ebf1d, 70528), // rgb_8x4_gap
    (0x5158c5ccfa82e164, 74970), // rgb_3x2_gap
    (0x5d5aeb392602cb29, 76800), // rgb_8x4_border
    (0x4183e4e1675fe2e5, 76320), // rgb_3x2_border
    (0x2089e0adc0118759, 76800), // rgb_8x4_gap_border_margin
    (0x378a19ed7c68f0f1, 76800), // rgb_3x2_gap_border_margin
];
#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
const EXPECTED: [(u64, u32); 16] = [
    (0x7e0f87584535cd25, 3328),  // bin_8x4_plain
    (0x94ecf6bb5bd7f425, 4032),  // bin_3x2_plain
    (0xb530e74db0d65555, 2548),  // bin_8x4_gap
    (0xf61a5163a29c3714, 3813),  // bin_3x2_gap
    (0x98d3650b85bd39c5, 4468),  // bin_8x4_border
    (0xa7f6b3fc7b011565, 4464),  // bin_3x2_border
    (0x96dd063f33660065, 5684),  // bin_8x4_gap_border_margin
    (0x77bd945aac6c7d15, 5228),  // bin_3x2_gap_border_margin
    (0x11b36a6590980a35, 76800), // rgb_8x4_plain
    (0xcd39f5f89ca6f185, 76320), // rgb_3x2_plain
    (0xd5f56283b52ebf1d, 70528), // rgb_8x4_gap
    (0x5158c5ccfa82e164, 74970), // rgb_3x2_gap
    (0x5d5aeb392602cb29, 76800), // rgb_8x4_border
    (0x4183e4e1675fe2e5, 76320), // rgb_3x2_border
    (0x2089e0adc0118759, 76800), // rgb_8x4_gap_border_margin
    (0x378a19ed7c68f0f1, 76800), // rgb_3x2_gap_border_margin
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
const EXPECTED: [(u64, u32); 16] = [
    (0x7e0f87584535cd25, 3328),  // bin_8x4_plain
    (0x94ecf6bb5bd7f425, 4032),  // bin_3x2_plain
    (0xb530e74db0d65555, 2548),  // bin_8x4_gap
    (0xf61a5163a29c3714, 3813),  // bin_3x2_gap
    (0x98d3650b85bd39c5, 4468),  // bin_8x4_border
    (0xa7f6b3fc7b011565, 4464),  // bin_3x2_border
    (0x96dd063f33660065, 5684),  // bin_8x4_gap_border_margin
    (0x77bd945aac6c7d15, 5228),  // bin_3x2_gap_border_margin
    (0x11b36a6590980a35, 76800), // rgb_8x4_plain
    (0xcd39f5f89ca6f185, 76320), // rgb_3x2_plain
    (0xd5f56283b52ebf1d, 70528), // rgb_8x4_gap
    (0x5158c5ccfa82e164, 74970), // rgb_3x2_gap
    (0x5d5aeb392602cb29, 76800), // rgb_8x4_border
    (0x4183e4e1675fe2e5, 76320), // rgb_3x2_border
    (0x2089e0adc0118759, 76800), // rgb_8x4_gap_border_margin
    (0x378a19ed7c68f0f1, 76800), // rgb_3x2_gap_border_margin
];
