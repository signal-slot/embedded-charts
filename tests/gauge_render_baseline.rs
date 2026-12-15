//! Pixel baseline for gauge charts (lit-pixel count and FNV-1a frame hash).
//!
//! Pins the span-filled arcs (exact ring `radius ± width / 2`, zone edges by
//! integer cross products) plus the `Line` needle and `Circle` hub, so a later
//! rewrite can report exactly which pixels change. Set `GAUGE_DUMP=1` and run with `--nocapture` to dump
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
        gauge::{GaugeChart, GaugeType, NeedleShape},
        traits::{Chart, ChartConfig},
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
    ("semi_min", 1177, 0xe9d5c33dabec6dff),
    ("semi_mid", 1179, 0xfb893c00a35dd757),
    ("semi_max", 1179, 0x8126731741f5ebcf),
    ("semi_mid_bg", 12288, 0x8f2b1e1fac1e8112),
    ("semi_mid_extra_zone", 1179, 0x6afdfca98b30d57f),
    ("semi_mid_line_needle", 1159, 0xa27b77cd56e788ff),
    ("threeq_min", 1667, 0xd624d1a67dc0cbd7),
    ("threeq_mid", 1683, 0x2e6c8568314038d7),
    ("threeq_max_bg_extra", 12288, 0x3a0b318385acb519),
    ("full_min", 2184, 0x527104feb766f609),
    ("full_mid", 2182, 0x1dbcd03e3f08bff9),
    ("full_max_bg", 12288, 0x47923004272add49),
];

/// Same under `libm-math`.
#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
const PINNED: [(&str, usize, u64); 12] = [
    ("semi_min", 1177, 0xe9d5c33dabec6dff),
    ("semi_mid", 1179, 0xfb893c00a35dd757),
    ("semi_max", 1179, 0x8126731741f5ebcf),
    ("semi_mid_bg", 12288, 0x8f2b1e1fac1e8112),
    ("semi_mid_extra_zone", 1179, 0x16dbf186fd6df1b3),
    ("semi_mid_line_needle", 1159, 0xa27b77cd56e788ff),
    ("threeq_min", 1667, 0xd624d1a67dc0cbd7),
    ("threeq_mid", 1683, 0x2e6c8568314038d7),
    ("threeq_max_bg_extra", 12288, 0xcfb52bfd45e7d85a),
    ("full_min", 2184, 0x1371fd2c56bde66c),
    ("full_mid", 2182, 0x27ba92b9b293f554),
    ("full_max_bg", 12288, 0x6629a747c1389a74),
];

/// Same under `fixed-point`.
#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
const PINNED: [(&str, usize, u64); 12] = [
    ("semi_min", 1175, 0xb6a5a952562f9c5e),
    ("semi_mid", 1177, 0xb57fbd1a0554e206),
    ("semi_max", 1177, 0xe2d90ee4c69e546e),
    ("semi_mid_bg", 12288, 0xbc0b708228063cc3),
    ("semi_mid_extra_zone", 1177, 0xf875d9179e0b5736),
    ("semi_mid_line_needle", 1157, 0x1255dcc9eff5dd56),
    ("threeq_min", 1661, 0x21b8a5839971a44a),
    ("threeq_mid", 1675, 0x172999c8a17170e2),
    ("threeq_max_bg_extra", 12288, 0x9c78efea3e0ad098),
    ("full_min", 2182, 0x3f26ffde4f350591),
    ("full_mid", 2180, 0x270e227e2be7d721),
    ("full_max_bg", 12288, 0xdc5ec1d341113785),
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
    ("semi_min", 1175, 0x07b05b7edee2506f),
    ("semi_mid", 1177, 0x035d6625968f90d7),
    ("semi_max", 1177, 0x6565caa2353484a7),
    ("semi_mid_bg", 12288, 0x76589c5d232e63aa),
    ("semi_mid_extra_zone", 1177, 0x51506d2a5d8550e3),
    ("semi_mid_line_needle", 1157, 0x2ec748f48043edc7),
    ("threeq_min", 1661, 0x77741e8af07a2abf),
    ("threeq_mid", 1675, 0x778eb827bbd2ae3f),
    ("threeq_max_bg_extra", 12288, 0x81306d86805a68ce),
    ("full_min", 2182, 0x7a463de054866b04),
    ("full_mid", 2180, 0x58e53bc7ac4f02e4),
    ("full_max_bg", 12288, 0x9a9fa22b67092d78),
];

/// Same under `integer-math`.
///
/// Re-pinned by the gauge integer-math fix (`fix: correct gauge integer-math
/// scaling`). Before it the needle end was scaled by 1000 twice over
/// (`Number * Number` of two x1000 values, unscaled once), so every scenario
/// panicked in `embedded-graphics` drawing a needle tens of thousands of
/// pixels long, and the zone edges used the backend's piecewise-linear
/// `sin`/`cos`. The gauge now takes its directions from an `f32` polynomial
/// under this backend, and every frame equals the `libm-math` one.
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
    ("semi_min", 1177, 0xe9d5c33dabec6dff),
    ("semi_mid", 1179, 0xfb893c00a35dd757),
    ("semi_max", 1179, 0x8126731741f5ebcf),
    ("semi_mid_bg", 12288, 0x8f2b1e1fac1e8112),
    ("semi_mid_extra_zone", 1179, 0x16dbf186fd6df1b3),
    ("semi_mid_line_needle", 1159, 0xa27b77cd56e788ff),
    ("threeq_min", 1667, 0xd624d1a67dc0cbd7),
    ("threeq_mid", 1683, 0x2e6c8568314038d7),
    ("threeq_max_bg_extra", 12288, 0xcfb52bfd45e7d85a),
    ("full_min", 2184, 0x1371fd2c56bde66c),
    ("full_mid", 2182, 0x27ba92b9b293f554),
    ("full_max_bg", 12288, 0x6629a747c1389a74),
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
