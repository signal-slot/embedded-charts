//! Golden pixel baseline for the heatmap chart, one pinned set per math backend.
//!
//! Each case records `(FNV-1a hash of every pixel, lit pixel count)` on a
//! 128x64 `BinaryColor` and a 320x240 `Rgb565` target. The active backend is
//! chosen like the library does: floating-point > libm-math > fixed-point >
//! cordic-math > integer-math. Regenerate with
//! `PIN_PRINT=1 cargo test --no-default-features --features "<backend>,heatmap" --test heatmap_render_baseline -- --nocapture`.

#![cfg(all(
    feature = "heatmap",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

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

// Baselines already on main (frame hashes and per-colour counts).
mod main_baseline {
    //! Golden pixel baseline for heatmap charts.
    //!
    //! Pins frame hashes and per-colour pixel counts for auto range, fixed range,
    //! NaN cells, constant grids, gaps, borders and non-square grids. Drawing
    //! refactors (such as computing the value range once per draw) must leave all
    //! of them unchanged.

    #![cfg(feature = "heatmap")]

    use embedded_charts::chart::heatmap::{ColorRamp, HeatmapChart, HeatmapData};
    use embedded_charts::chart::traits::Margins;
    use embedded_graphics::{
        pixelcolor::{raw::RawU16, Rgb565},
        prelude::*,
        primitives::Rectangle,
    };

    const W: usize = 64;
    const H: usize = 64;

    /// Color no chart draws; marks pixels left untouched.
    const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
    const BLACK: Rgb565 = Rgb565::new(0, 0, 0);
    const RED: Rgb565 = Rgb565::new(31, 0, 0);
    const GREEN: Rgb565 = Rgb565::new(0, 63, 0);
    const BLUE: Rgb565 = Rgb565::new(0, 0, 31);
    const WHITE: Rgb565 = Rgb565::new(31, 63, 31);
    const GRAY: Rgb565 = Rgb565::new(10, 20, 10);

    struct Fb {
        px: [Rgb565; W * H],
    }

    impl Fb {
        fn new() -> Self {
            Self {
                px: [UNTOUCHED; W * H],
            }
        }
        /// FNV-1a over (x, y, raw color) of every pixel.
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
                    let raw: u16 = RawU16::from(self.px[y * W + x]).into_inner();
                    eat(raw as u8);
                    eat((raw >> 8) as u8);
                }
            }
            h
        }
        fn count(&self, c: Rgb565) -> usize {
            self.px.iter().filter(|&&p| p == c).count()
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

    fn ramp() -> ColorRamp<Rgb565, 4> {
        ColorRamp::from_colors(&[BLACK, RED, GREEN, BLUE]).unwrap()
    }

    fn builder() -> embedded_charts::chart::heatmap::HeatmapChartBuilder<Rgb565, 4> {
        HeatmapChart::builder().ramp(ramp())
    }

    fn render<const C: usize, const R: usize>(
        chart: &HeatmapChart<Rgb565, 4>,
        data: &HeatmapData<C, R>,
    ) -> Fb {
        let mut fb = Fb::new();
        chart
            .draw(
                data,
                Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
                &mut fb,
            )
            .unwrap();
        fb
    }

    fn gradient<const C: usize, const R: usize>() -> HeatmapData<C, R> {
        let mut d = HeatmapData::<C, R>::new();
        for r in 0..R {
            for c in 0..C {
                d.set(c, r, (r * C + c) as f32 - 3.0).unwrap();
            }
        }
        d
    }

    /// (hash, [black, red, green, blue, white, gray, untouched]) of a frame.
    fn summary(fb: &Fb) -> (u64, [usize; 7]) {
        (
            fb.hash(),
            [
                fb.count(BLACK),
                fb.count(RED),
                fb.count(GREEN),
                fb.count(BLUE),
                fb.count(WHITE),
                fb.count(GRAY),
                fb.count(UNTOUCHED),
            ],
        )
    }

    fn check(name: &str, fb: &Fb, hash: u64, counts: [usize; 7]) {
        let got = summary(fb);
        assert_eq!(
            (got.0, got.1),
            (hash, counts),
            "{name}: got hash {:#018x}, counts {:?}",
            got.0,
            got.1
        );
    }

    #[test]
    fn auto_range_8x8() {
        let chart = builder().build().unwrap();
        let fb = render(&chart, &gradient::<8, 8>());
        check(
            "auto 8x8",
            &fb,
            0x8abcc7bb1056f7e5,
            [1344, 1344, 1344, 64, 0, 0, 0],
        );
    }

    #[test]
    fn auto_range_16x4_with_gap_and_background() {
        let chart = builder()
            .cell_gap(1)
            .background(GRAY)
            .margins(Margins::new(2, 3, 2, 3))
            .build()
            .unwrap();
        let fb = render(&chart, &gradient::<16, 4>());
        check(
            "auto 16x4",
            &fb,
            0x2dfc3f8ef1c3db89,
            [588, 588, 588, 28, 0, 2304, 0],
        );
    }

    #[test]
    fn bordered_8x8() {
        let chart = builder()
            .cell_gap(1)
            .cell_border(WHITE, 1)
            .background(GRAY)
            .build()
            .unwrap();
        let fb = render(&chart, &gradient::<8, 8>());
        check(
            "border 8x8",
            &fb,
            0x7abbb8e4c1d6e037,
            [525, 525, 525, 25, 1536, 960, 0],
        );
    }

    #[test]
    fn fixed_range_clamps() {
        let chart = builder()
            .value_range(0.0, 30.0)
            .cell_gap(2)
            .build()
            .unwrap();
        let fb = render(&chart, &gradient::<8, 8>());
        check(
            "fixed 8x8",
            &fb,
            0x206fec84f6bba47d,
            [468, 360, 360, 1116, 0, 0, 1792],
        );
    }

    #[test]
    fn nan_cells() {
        let mut d = gradient::<8, 8>();
        d.set(2, 3, f32::NAN).unwrap();
        d.set(5, 5, f32::INFINITY).unwrap();
        let chart = builder().build().unwrap();
        let fb = render(&chart, &d);
        check(
            "nan auto",
            &fb,
            0x5d045ff418ff2385,
            [1408, 1280, 1280, 128, 0, 0, 0],
        );
        let chart = builder().value_range(0.0, 60.0).build().unwrap();
        let fb = render(&chart, &d);
        check(
            "nan fixed",
            &fb,
            0x3534b4404215d0c5,
            [1536, 1216, 1216, 128, 0, 0, 0],
        );
    }

    #[test]
    fn constant_grid() {
        let chart = builder().cell_gap(1).build().unwrap();
        let mut d = HeatmapData::<8, 8>::new();
        for r in 0..8 {
            for c in 0..8 {
                d.set(c, r, 7.0).unwrap();
            }
        }
        let fb = render(&chart, &d);
        check(
            "constant",
            &fb,
            0x672a20c765162425,
            [0, 3136, 0, 0, 0, 0, 960],
        );
    }

    #[test]
    fn all_nan_auto_range_is_error() {
        let chart = builder().build().unwrap();
        let mut d = HeatmapData::<2, 2>::new();
        for r in 0..2 {
            for c in 0..2 {
                d.set(c, r, f32::NAN).unwrap();
            }
        }
        let mut fb = Fb::new();
        let res = chart.draw(
            &d,
            Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
            &mut fb,
        );
        assert!(res.is_err());
    }
}
