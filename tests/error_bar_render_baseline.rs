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

#![cfg(all(
    feature = "error-bars",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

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

// Baselines already on main (frame hashes and per-colour counts).
mod main_baseline {
    //! Pixel and draw-call baseline for the error bar renderer.
    //!
    //! Frame hashes (FNV-1a over every lit pixel) pin the output; the counting
    //! target pins how many draw calls it takes to produce it.
    #![cfg(feature = "error-bars")]

    use embedded_charts::chart::error_bar::{
        ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue,
    };
    use embedded_charts::data::{DataBounds, Point2D};
    use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

    const W: usize = 64;
    const H: usize = 64;

    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    struct Counts {
        draw_iter_calls: usize,
        draw_iter_pixels: usize,
        fill_contiguous_calls: usize,
        fill_contiguous_pixels: usize,
        fill_solid_calls: usize,
        fill_solid_pixels: usize,
    }

    /// Framebuffer that also counts draw calls. No alloc.
    struct Target {
        px: [bool; W * H],
        counts: Counts,
    }

    impl Target {
        fn new() -> Self {
            Self {
                px: [false; W * H],
                counts: Counts::default(),
            }
        }
        fn set(&mut self, p: Point) {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.px[p.y as usize * W + p.x as usize] = true;
            }
        }
        fn lit(&self) -> usize {
            self.px.iter().filter(|&&b| b).count()
        }
        fn hash(&self) -> u64 {
            let mut h: u64 = 0xcbf29ce484222325;
            let mut feed = |v: u64| {
                h ^= v;
                h = h.wrapping_mul(0x100000001b3);
            };
            for y in 0..H {
                for x in 0..W {
                    if self.px[y * W + x] {
                        feed(x as u64);
                        feed(y as u64);
                    }
                }
            }
            h
        }
    }

    impl OriginDimensions for Target {
        fn size(&self) -> Size {
            Size::new(W as u32, H as u32)
        }
    }

    impl DrawTarget for Target {
        type Color = BinaryColor;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<BinaryColor>>,
        {
            self.counts.draw_iter_calls += 1;
            for Pixel(p, c) in pixels {
                self.counts.draw_iter_pixels += 1;
                if c == BinaryColor::On {
                    self.set(p);
                }
            }
            Ok(())
        }

        fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = BinaryColor>,
        {
            self.counts.fill_contiguous_calls += 1;
            let clipped = area.intersection(&self.bounding_box());
            let mut it = colors.into_iter();
            for p in area.points() {
                let Some(c) = it.next() else { break };
                if clipped.contains(p) {
                    self.counts.fill_contiguous_pixels += 1;
                    if c == BinaryColor::On {
                        self.set(p);
                    }
                }
            }
            Ok(())
        }

        fn fill_solid(&mut self, area: &Rectangle, color: BinaryColor) -> Result<(), Self::Error> {
            self.counts.fill_solid_calls += 1;
            let clipped = area.intersection(&self.bounding_box());
            for p in clipped.points() {
                self.counts.fill_solid_pixels += 1;
                if color == BinaryColor::On {
                    self.set(p);
                }
            }
            Ok(())
        }
    }

    fn bounds() -> DataBounds<f32, f32> {
        DataBounds {
            min_x: 0.0,
            max_x: 4.0,
            min_y: 0.0,
            max_y: 4.0,
        }
    }

    fn pt(x: f32, y: f32, e: ErrorValue) -> ErrorPoint {
        ErrorPoint::new(Point2D::new(x, y), e)
    }

    #[derive(Clone, Copy)]
    enum Kind {
        Vertical,
        Horizontal,
        Both,
        /// Whiskers run past the viewport edges; caps there are dropped.
        OffScreen,
    }

    fn run(kind: Kind, cap: u32, width: u32) -> (u64, usize, Counts) {
        let mut data = ErrorBarData::<8>::new();
        match kind {
            Kind::Vertical => {
                data.push(pt(1.0, 2.0, ErrorValue::symmetric(1.0))).unwrap();
                data.push(pt(3.0, 1.5, ErrorValue::asymmetric(0.5, 1.5)))
                    .unwrap();
            }
            Kind::Horizontal => {
                data.push(pt(1.5, 1.0, ErrorValue::symmetric(0.0).with_x(1.0)))
                    .unwrap();
                data.push(pt(
                    2.5,
                    3.0,
                    ErrorValue::symmetric(0.0).with_x_asymmetric(0.5, 1.0),
                ))
                .unwrap();
            }
            Kind::Both => {
                data.push(pt(2.0, 2.0, ErrorValue::symmetric(1.0).with_x(1.0)))
                    .unwrap();
            }
            Kind::OffScreen => {
                data.push(pt(0.0, 0.5, ErrorValue::symmetric(3.0).with_x(2.0)))
                    .unwrap();
                data.push(pt(4.0, 3.5, ErrorValue::symmetric(3.0).with_x(2.0)))
                    .unwrap();
            }
        }
        let r = ErrorBarRenderer::<BinaryColor>::builder()
            .color(BinaryColor::On)
            .line_width(width)
            .cap_width(cap)
            .bounds(bounds())
            .build();
        let mut t = Target::new();
        r.draw(
            &data,
            Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
            &mut t,
        )
        .unwrap();
        (t.hash(), t.lit(), t.counts)
    }

    fn report(name: &str, r: &(u64, usize, Counts)) {
        eprintln!("{name}: hash={:#018x} lit={} {:?}", r.0, r.1, r.2);
    }

    // (name, kind, cap, width)
    const CASES: [(&str, Kind, u32, u32); 18] = [
        ("vert_cap_w1", Kind::Vertical, 7, 1),
        ("vert_nocap_w1", Kind::Vertical, 0, 1),
        ("vert_cap_w3", Kind::Vertical, 7, 3),
        ("vert_nocap_w3", Kind::Vertical, 0, 3),
        ("horiz_cap_w1", Kind::Horizontal, 7, 1),
        ("horiz_nocap_w1", Kind::Horizontal, 0, 1),
        ("horiz_cap_w3", Kind::Horizontal, 7, 3),
        ("horiz_nocap_w3", Kind::Horizontal, 0, 3),
        ("both_cap_w1", Kind::Both, 7, 1),
        ("both_cap_w3", Kind::Both, 7, 3),
        ("off_cap_w1", Kind::OffScreen, 7, 1),
        ("off_nocap_w1", Kind::OffScreen, 0, 1),
        ("off_cap_w3", Kind::OffScreen, 7, 3),
        ("off_nocap_w3", Kind::OffScreen, 0, 3),
        ("both_cap_w2", Kind::Both, 6, 2),
        ("off_cap_w2", Kind::OffScreen, 6, 2),
        ("horiz_cap_w2", Kind::Horizontal, 6, 2),
        ("vert_cap_w4", Kind::Vertical, 8, 4),
    ];

    /// (name, frame hash, lit pixels, draw_iter calls, draw_iter pixels, fill_solid calls, fill_solid pixels)
    const EXPECTED: [(&str, u64, usize, usize, usize, usize, usize); 18] = [
        ("vert_cap_w1", 0xe0516b117f099843, 70, 0, 0, 6, 74),
        ("vert_nocap_w1", 0x9b6b4caad14774cb, 46, 0, 0, 2, 46),
        ("vert_cap_w3", 0x04324bf424b43217, 198, 0, 0, 6, 222),
        ("vert_nocap_w3", 0xdf414e5ca3095a97, 138, 0, 0, 2, 138),
        ("horiz_cap_w1", 0x45eba94688006a4e, 63, 0, 0, 12, 97),
        ("horiz_nocap_w1", 0xd3821ca32b412b9e, 39, 0, 0, 4, 41),
        ("horiz_cap_w3", 0xaa35bcb5e2141241, 177, 0, 0, 12, 291),
        ("horiz_nocap_w3", 0xac5f87350a30f26c, 117, 0, 0, 4, 123),
        ("both_cap_w1", 0x1fa289d9a988b386, 69, 0, 0, 6, 74),
        ("both_cap_w3", 0x643d1240971b1a26, 189, 0, 0, 6, 222),
        ("off_cap_w1", 0x12d0c39e7fab6e44, 184, 0, 0, 8, 190),
        ("off_nocap_w1", 0xd0ccc82ca7272660, 160, 0, 0, 4, 162),
        ("off_cap_w3", 0x35680a9034645d63, 528, 0, 0, 8, 570),
        ("off_nocap_w3", 0x9b3592c6c54986d4, 468, 0, 0, 4, 486),
        ("both_cap_w2", 0x4f46e34d3816e00d, 132, 0, 0, 6, 148),
        ("off_cap_w2", 0x1c0fcbd81273090b, 360, 0, 0, 8, 380),
        ("horiz_cap_w2", 0x586caf6ed2726b94, 122, 0, 0, 12, 194),
        ("vert_cap_w4", 0x6f517f8c767914dd, 288, 0, 0, 6, 328),
    ];

    #[test]
    fn error_bar_frames_and_draw_calls() {
        for (i, (name, kind, cap, width)) in CASES.iter().enumerate() {
            let (hash, lit, c) = run(*kind, *cap, *width);
            report(name, &(hash, lit, c));
            let e = EXPECTED[i];
            assert_eq!(e.0, *name);
            assert_eq!(hash, e.1, "{name}: frame hash");
            assert_eq!(lit, e.2, "{name}: lit pixels");
            assert_eq!(c.draw_iter_calls, e.3, "{name}: draw_iter calls");
            assert_eq!(c.draw_iter_pixels, e.4, "{name}: draw_iter pixels");
            assert_eq!(c.fill_solid_calls, e.5, "{name}: fill_solid calls");
            assert_eq!(c.fill_solid_pixels, e.6, "{name}: fill_solid pixels");
            assert_eq!(c.fill_contiguous_calls, 0, "{name}: fill_contiguous calls");
        }
    }
}
