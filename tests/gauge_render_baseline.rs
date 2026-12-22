//! Pixel baseline for gauge charts (lit-pixel count and FNV-1a frame hash).
//!
//! Pins the arcs and zones as the thick `Line` segments of 0.4.0 (60 for the
//! background, one per 3 degrees or more for each zone) plus the `Line`
//! needle and `Circle` hub. The `floating-point` table is the one pinned in
//! 967579d, before the arcs were written as runs; the `libm-math` and
//! `cordic-math` tables equal what that commit's tree renders under those
//! backends. The `fixed-point` table was taken again when that backend's sine
//! became accurate. Set `GAUGE_DUMP=1` and run with `--nocapture` to dump
//! every scenario's frame as text (`.` untouched, otherwise the raw color in
//! hex) on stderr.
//!
//! Every math backend has its own table, picked with the backend precedence
//! of `embedded_charts::math` (`floating-point` > `libm-math` > `fixed-point`
//! > `cordic-math` > `integer-math`).
//!
//! Not covered: hub off and an empty zone list, since the builder offers no
//! way to set them.

#![cfg(all(
    feature = "gauge",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig},
        GaugeChart, GaugeType, NeedleShape,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

const W: usize = 128;
const H: usize = 96;

/// Color no chart draws; marks pixels left untouched.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);

struct Fb {
    px: [Rgb565; W * H],
}

impl Fb {
    fn new() -> Self {
        Self {
            px: [UNTOUCHED; W * H],
        }
    }
    fn lit(&self) -> usize {
        self.px.iter().filter(|&&c| c != UNTOUCHED).count()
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
                let raw: u16 = RawU16::from(self.px[y * W + x]).into_inner();
                eat(x as u8);
                eat(y as u8);
                eat(raw as u8);
                eat((raw >> 8) as u8);
            }
        }
        h
    }
    /// Per-pixel dump, one row per line.
    fn dump(&self, name: &str) {
        eprintln!("--- frame {name} ({W}x{H}) ---");
        for y in 0..H {
            let mut row = String::new();
            for x in 0..W {
                let c = self.px[y * W + x];
                if c == UNTOUCHED {
                    row.push_str("....");
                } else {
                    row.push_str(&format!("{:04x}", RawU16::from(c).into_inner()));
                }
                row.push(' ');
            }
            eprintln!("{row}");
        }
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

#[derive(Clone, Copy)]
struct Scenario {
    name: &'static str,
    gauge_type: GaugeType,
    value: f32,
    extra_zone: bool,
    background: bool,
    shape: NeedleShape,
}

const fn sc(
    name: &'static str,
    gauge_type: GaugeType,
    value: f32,
    extra_zone: bool,
    background: bool,
    shape: NeedleShape,
) -> Scenario {
    Scenario {
        name,
        gauge_type,
        value,
        extra_zone,
        background,
        shape,
    }
}

use GaugeType::{FullCircle, Semicircle, ThreeQuarter};
use NeedleShape::{Arrow, Line};

const SCENARIOS: [Scenario; 12] = [
    sc("semi_min", Semicircle, 0.0, false, false, Arrow),
    sc("semi_mid", Semicircle, 50.0, false, false, Arrow),
    sc("semi_max", Semicircle, 100.0, false, false, Arrow),
    sc("semi_mid_bg", Semicircle, 50.0, false, true, Arrow),
    sc("semi_mid_extra_zone", Semicircle, 50.0, true, false, Arrow),
    sc("semi_mid_line_needle", Semicircle, 50.0, false, false, Line),
    sc("threeq_min", ThreeQuarter, 0.0, false, false, Arrow),
    sc("threeq_mid", ThreeQuarter, 50.0, false, false, Arrow),
    sc(
        "threeq_max_bg_extra",
        ThreeQuarter,
        100.0,
        true,
        true,
        Arrow,
    ),
    sc("full_min", FullCircle, 0.0, false, false, Arrow),
    sc("full_mid", FullCircle, 50.0, false, false, Arrow),
    sc("full_max_bg", FullCircle, 100.0, false, true, Arrow),
];

fn render(s: &Scenario) -> Fb {
    let mut b = GaugeChart::<Rgb565>::builder()
        .gauge_type(s.gauge_type)
        .radius(40)
        .needle_style(s.shape, Rgb565::BLUE, 0.8, 2);
    if s.extra_zone {
        b = b.add_threshold_zone(10.0, 40.0, Rgb565::CYAN);
    }
    let chart = b.build().unwrap();
    let mut config = ChartConfig::default();
    if s.background {
        config.background_color = Some(Rgb565::WHITE);
    }
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, s.value)).unwrap();
    let mut fb = Fb::new();
    chart
        .draw(
            &data,
            &config,
            Rectangle::new(Point::zero(), Size::new(W as u32, H as u32)),
            &mut fb,
        )
        .unwrap();
    if std::env::var_os("GAUGE_DUMP").is_some() {
        fb.dump(s.name);
    }
    fb
}

/// (name, lit pixels, frame hash) under `floating-point`.
#[cfg(feature = "floating-point")]
const PINNED: [(&str, usize, u64); 12] = [
    ("semi_min", 1225, 0x1a1db005cc50877e),
    ("semi_mid", 1227, 0x8b2f8bb1bbe70906),
    ("semi_max", 1227, 0x539a934d1e01f0d6),
    ("semi_mid_bg", 12288, 0x5bd014bca3da538b),
    ("semi_mid_extra_zone", 1227, 0x92c1a09ee3d1fc11),
    ("semi_mid_line_needle", 1207, 0x25ee2bc5d6bf6976),
    ("threeq_min", 1790, 0x64a7f1106484bb84),
    ("threeq_mid", 1806, 0x004bb05dda3cce74),
    ("threeq_max_bg_extra", 12288, 0x0463a200e59baa98),
    ("full_min", 2332, 0x65befbab48ff4f3d),
    ("full_mid", 2330, 0x72928494c81694ed),
    ("full_max_bg", 12288, 0x2902d45465ee1569),
];

/// Same under `libm-math`.
#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
const PINNED: [(&str, usize, u64); 12] = [
    ("semi_min", 1224, 0x27c32a6bde7016a5),
    ("semi_mid", 1226, 0xfd7b3d54f79cc2bd),
    ("semi_max", 1226, 0x2b6bf869689bd9ed),
    ("semi_mid_bg", 12288, 0x03ec11d1aba4822d),
    ("semi_mid_extra_zone", 1226, 0x11e193e3ba653632),
    ("semi_mid_line_needle", 1206, 0xe9713ed26edba15d),
    ("threeq_min", 1773, 0x7529353b3d374213),
    ("threeq_mid", 1789, 0x6c5d6a75fa7bdf83),
    ("threeq_max_bg_extra", 12288, 0x3b52802a41393b02),
    ("full_min", 2332, 0xa53981cc43a2c0b9),
    ("full_mid", 2330, 0xa6588b14edec1ab9),
    ("full_max_bg", 12288, 0xf8f70023d9fe30e1),
];

/// Same under `fixed-point`.
#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
const PINNED: [(&str, usize, u64); 12] = [
    ("semi_min", 1222, 0x7718283c7eff90ed),
    ("semi_mid", 1224, 0x7c25ac2a205a283d),
    ("semi_max", 1224, 0xfaa13022079efc35),
    ("semi_mid_bg", 12288, 0xc5aa2361a495f975),
    ("semi_mid_extra_zone", 1224, 0xd8414f97a4c8117a),
    ("semi_mid_line_needle", 1204, 0x75100bc81790465d),
    ("threeq_min", 1771, 0x6194b21b485ff257),
    ("threeq_mid", 1787, 0x5c80bd31e8e4b297),
    ("threeq_max_bg_extra", 12288, 0x2bf8cb34a9622cbe),
    ("full_min", 2332, 0xfccc6b684c94fd4d),
    ("full_mid", 2330, 0x7640c0e898dd70bd),
    ("full_max_bg", 12288, 0xb7b61ed5d932a0fd),
];

/// Same under `cordic-math`.
#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
const PINNED: [(&str, usize, u64); 12] = [
    ("semi_min", 1214, 0x9612a3015feba098),
    ("semi_mid", 1216, 0xf88052e455c4db60),
    ("semi_max", 1216, 0x3aee798562734e40),
    ("semi_mid_bg", 12288, 0x89eea37b80cd86ac),
    ("semi_mid_extra_zone", 1216, 0xdf286674cc6ad637),
    ("semi_mid_line_needle", 1196, 0xdfa668df3230eac0),
    ("threeq_min", 1767, 0xf5897ebb9fae6fd7),
    ("threeq_mid", 1781, 0xdd141ae31acf7a47),
    ("threeq_max_bg_extra", 12288, 0x8f4fe32c6bcfefc6),
    ("full_min", 2318, 0x81cc7784de3de6a8),
    ("full_mid", 2316, 0x395e08268fa91ca8),
    ("full_max_bg", 12288, 0x827439b84711ccb0),
];

/// Same under `integer-math`.
///
/// Every frame equals the `libm-math` one: under this backend the gauge takes
/// the arc end points from a correctly rounded `f32` sine and cosine and the
/// needle's direction from an `f32` polynomial, and the needle end is scaled
/// once. (Earlier the needle end was scaled by 1000 twice, which panicked in
/// `embedded-graphics`; fixed by 0c09897, 368605d and 7744db8.)
#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
const PINNED: [(&str, usize, u64); 12] = [
    ("semi_min", 1224, 0x27c32a6bde7016a5),
    ("semi_mid", 1226, 0xfd7b3d54f79cc2bd),
    ("semi_max", 1226, 0x2b6bf869689bd9ed),
    ("semi_mid_bg", 12288, 0x03ec11d1aba4822d),
    ("semi_mid_extra_zone", 1226, 0x11e193e3ba653632),
    ("semi_mid_line_needle", 1206, 0xe9713ed26edba15d),
    ("threeq_min", 1773, 0x7529353b3d374213),
    ("threeq_mid", 1789, 0x6c5d6a75fa7bdf83),
    ("threeq_max_bg_extra", 12288, 0x3b52802a41393b02),
    ("full_min", 2332, 0xa53981cc43a2c0b9),
    ("full_mid", 2330, 0xa6588b14edec1ab9),
    ("full_max_bg", 12288, 0xf8f70023d9fe30e1),
];

#[test]
fn gauge_pixels_are_pinned() {
    assert_eq!(SCENARIOS.len(), PINNED.len());
    let mut bad = false;
    for (s, &(name, lit, hash)) in SCENARIOS.iter().zip(PINNED.iter()) {
        assert_eq!(s.name, name);
        let fb = render(s);
        eprintln!("(\"{}\", {}, {:#018x}),", s.name, fb.lit(), fb.hash());
        bad |= fb.lit() != lit || fb.hash() != hash;
    }
    assert!(!bad, "frames differ from pinned values");
}

#[test]
fn background_covers_whole_viewport() {
    let fb = render(&SCENARIOS[3]);
    assert_eq!(fb.lit(), W * H);
}
