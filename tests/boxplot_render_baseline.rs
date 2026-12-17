//! Golden pixel baseline for the box plot chart, one pinned set per math backend.
//!
//! Each case records `(FNV-1a hash of every pixel, lit pixel count)` on a
//! 128x64 `BinaryColor` and a 320x240 `Rgb565` target. The active backend is
//! chosen like the library does: floating-point > libm-math > fixed-point >
//! cordic-math > integer-math. Regenerate with
//! `PIN_PRINT=1 cargo test --no-default-features --features "<backend>,box-plot" --test boxplot_render_baseline -- --nocapture`.

#![cfg(all(
    feature = "box-plot",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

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

// Baselines already on main (frame hashes and per-colour counts).
mod main_baseline {
    //! Golden pixel and draw-call baseline for the box plot.
    //!
    //! Each scenario renders into an in-memory frame buffer that also counts the
    //! `DrawTarget` calls, then asserts an FNV-1a hash of the frame, the number of
    //! lit (non-background) pixels and the call counts. The hashes must stay the
    //! same when the draw path changes; the counts are expected to change only
    //! deliberately. Run with `--nocapture` to print the recorded values.
    //!
    //! The rendered output is identical under every math backend (verified for
    //! each backend alone and fixed-point + cordic-math), so one set of values
    //! serves them all and the module is gated only by the file-level cfg.

    use embedded_charts::chart::boxplot::{BoxPlotChart, BoxPlotData, BoxPlotStats};
    use embedded_charts::chart::traits::Margins;
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

    const W: u32 = 64;
    const H: u32 = 48;

    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    struct Counts {
        draw_iter_calls: usize,
        draw_iter_pixels: usize,
        fill_contiguous_calls: usize,
        fill_contiguous_pixels: usize,
        fill_solid_calls: usize,
        fill_solid_pixels: usize,
    }

    /// Frame buffer that counts every draw call.
    struct Target {
        buf: Vec<u16>,
        counts: Counts,
    }

    impl Target {
        fn new() -> Self {
            Self {
                buf: vec![0; (W * H) as usize],
                counts: Counts::default(),
            }
        }
        fn put(&mut self, p: Point, c: Rgb565) {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < W && (p.y as u32) < H {
                self.buf[(p.y as u32 * W + p.x as u32) as usize] = c.into_storage();
            }
        }
        fn hash(&self) -> u64 {
            let mut h: u64 = 0xcbf29ce484222325;
            for v in &self.buf {
                for b in v.to_le_bytes() {
                    h ^= b as u64;
                    h = h.wrapping_mul(0x100000001b3);
                }
            }
            h
        }
        fn lit(&self) -> usize {
            self.buf.iter().filter(|v| **v != 0).count()
        }
    }

    impl OriginDimensions for Target {
        fn size(&self) -> Size {
            Size::new(W, H)
        }
    }

    impl DrawTarget for Target {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
            &mut self,
            px: I,
        ) -> Result<(), Self::Error> {
            self.counts.draw_iter_calls += 1;
            for Pixel(p, c) in px {
                self.counts.draw_iter_pixels += 1;
                self.put(p, c);
            }
            Ok(())
        }

        fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
            &mut self,
            area: &Rectangle,
            colors: I,
        ) -> Result<(), Self::Error> {
            self.counts.fill_contiguous_calls += 1;
            let mut it = colors.into_iter();
            for p in area.points() {
                if let Some(c) = it.next() {
                    self.counts.fill_contiguous_pixels += 1;
                    self.put(p, c);
                }
            }
            Ok(())
        }

        fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
            self.counts.fill_solid_calls += 1;
            let a = area.intersection(&Rectangle::new(Point::zero(), Size::new(W, H)));
            self.counts.fill_solid_pixels += (a.size.width * a.size.height) as usize;
            for p in a.points() {
                self.put(p, color);
            }
            Ok(())
        }
    }

    fn stats(min: f32, q1: f32, med: f32, q3: f32, max: f32) -> BoxPlotStats {
        BoxPlotStats::new(min, q1, med, q3, max).unwrap()
    }

    fn data<const N: usize>(v: &[BoxPlotStats]) -> BoxPlotData<N> {
        let mut d = BoxPlotData::new();
        for s in v {
            d.push(*s).unwrap();
        }
        d
    }

    fn chart(bg: Option<Rgb565>, range: Option<(f32, f32)>, cap: u32) -> BoxPlotChart<Rgb565> {
        let mut b = BoxPlotChart::builder()
            .box_color(Rgb565::BLUE)
            .median_color(Rgb565::RED)
            .whisker_color(Rgb565::GREEN)
            .box_width_px(5)
            .cap_width(cap)
            .spacing(1)
            .margins(Margins::all(2));
        if let Some(c) = bg {
            b = b.background_color(c);
        }
        if let Some((lo, hi)) = range {
            b = b.value_range(lo, hi);
        }
        b.build().unwrap()
    }

    fn run<const N: usize>(c: &BoxPlotChart<Rgb565>, d: &BoxPlotData<N>) -> Target {
        let mut t = Target::new();
        c.draw(d, Rectangle::new(Point::zero(), Size::new(W, H)), &mut t)
            .unwrap();
        t
    }

    #[allow(clippy::too_many_arguments)]
    fn check(name: &str, t: &Target, hash: u64, lit: usize, counts: Counts) {
        eprintln!(
            "{name}: hash={:#018x} lit={} counts={:?}",
            t.hash(),
            t.lit(),
            t.counts
        );
        assert_eq!(t.hash(), hash, "{name}: frame hash");
        assert_eq!(t.lit(), lit, "{name}: lit pixels");
        assert_eq!(t.counts, counts, "{name}: draw-call counts");
    }

    fn solid(calls: usize, pixels: usize) -> Counts {
        Counts {
            fill_solid_calls: calls,
            fill_solid_pixels: pixels,
            ..Counts::default()
        }
    }

    #[test]
    fn one_category() {
        let d = data::<8>(&[stats(1.0, 3.0, 5.0, 7.0, 9.0)]);
        let t = run(&chart(None, Some((0.0, 10.0)), 3), &d);
        check(
            "one_category",
            &t,
            HASH_ONE,
            LIT_ONE,
            solid(CALLS_ONE.0, CALLS_ONE.1),
        );
    }

    #[test]
    fn four_categories_auto_range_background() {
        let d = data::<8>(&[
            stats(1.0, 2.0, 3.0, 4.0, 5.0),
            stats(0.0, 4.0, 5.0, 6.0, 10.0),
            stats(2.0, 3.0, 3.5, 5.0, 8.0),
            stats(3.0, 4.0, 4.5, 5.5, 6.0),
        ]);
        let t = run(&chart(Some(Rgb565::new(3, 3, 3)), None, 3), &d);
        check(
            "four",
            &t,
            HASH_FOUR,
            LIT_FOUR,
            solid(CALLS_FOUR.0, CALLS_FOUR.1),
        );
    }

    #[test]
    fn eight_categories() {
        let mut v = Vec::new();
        for i in 0..8 {
            let b = i as f32;
            v.push(stats(b, b + 1.0, b + 2.0, b + 3.0, b + 4.0));
        }
        let d = data::<8>(&v);
        let t = run(&chart(None, Some((0.0, 12.0)), 3), &d);
        check(
            "eight",
            &t,
            HASH_EIGHT,
            LIT_EIGHT,
            solid(CALLS_EIGHT.0, CALLS_EIGHT.1),
        );
    }

    #[test]
    fn degenerate_min_equals_max() {
        let d = data::<8>(&[
            stats(5.0, 5.0, 5.0, 5.0, 5.0),
            stats(2.0, 2.0, 2.0, 2.0, 2.0),
        ]);
        let t = run(&chart(None, Some((0.0, 10.0)), 3), &d);
        check(
            "degenerate",
            &t,
            HASH_DEG,
            LIT_DEG,
            solid(CALLS_DEG.0, CALLS_DEG.1),
        );
        // Auto range with all values equal.
        let d = data::<8>(&[stats(5.0, 5.0, 5.0, 5.0, 5.0)]);
        let t = run(&chart(None, None, 0), &d);
        check(
            "degenerate_auto",
            &t,
            HASH_DEG2,
            LIT_DEG2,
            solid(CALLS_DEG2.0, CALLS_DEG2.1),
        );
    }

    #[test]
    fn values_outside_range() {
        let d = data::<8>(&[
            stats(-5.0, 1.0, 5.0, 9.0, 20.0),
            stats(-3.0, -2.0, -1.0, 0.0, 1.0),
            stats(9.0, 10.0, 11.0, 12.0, 13.0),
        ]);
        let t = run(&chart(Some(Rgb565::new(1, 2, 1)), Some((0.0, 10.0)), 5), &d);
        check(
            "outside",
            &t,
            HASH_OUT,
            LIT_OUT,
            solid(CALLS_OUT.0, CALLS_OUT.1),
        );
    }

    #[test]
    fn no_caps_no_background_wide() {
        let d = data::<8>(&[
            stats(0.0, 2.0, 4.0, 6.0, 8.0),
            stats(1.0, 3.0, 5.0, 7.0, 9.0),
        ]);
        let t = run(&chart(None, Some((0.0, 10.0)), 0), &d);
        check(
            "nocaps",
            &t,
            HASH_NOCAP,
            LIT_NOCAP,
            solid(CALLS_NOCAP.0, CALLS_NOCAP.1),
        );
    }

    const HASH_ONE: u64 = 0xba56e441a1f49d0e;
    const LIT_ONE: usize = 112;
    const CALLS_ONE: (usize, usize) = (6, 119);
    const HASH_FOUR: u64 = 0x44b716b8098ee6bd;
    const LIT_FOUR: usize = 3072;
    const CALLS_FOUR: (usize, usize) = (25, 3367);
    const HASH_EIGHT: u64 = 0x466cf5dbd9b07c73;
    const LIT_EIGHT: usize = 414;
    const CALLS_EIGHT: (usize, usize) = (48, 470);
    const HASH_DEG: u64 = 0x413223ab18507d45;
    const LIT_DEG: usize = 10;
    const CALLS_DEG: (usize, usize) = (8, 32);
    const HASH_DEG2: u64 = 0x9a08751f2d8fc43d;
    const LIT_DEG2: usize = 5;
    const CALLS_DEG2: (usize, usize) = (2, 10);
    const HASH_OUT: u64 = 0x5982af00d5bb2c6e;
    const LIT_OUT: usize = 3072;
    const CALLS_OUT: (usize, usize) = (17, 3323);
    const HASH_NOCAP: u64 = 0x3e350be8cfc3a1a0;
    const LIT_NOCAP: usize = 215;
    const CALLS_NOCAP: (usize, usize) = (8, 225);
}
