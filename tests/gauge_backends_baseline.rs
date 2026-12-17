//! Golden pixel baseline for gauge charts, one expected value set per math
//! backend.
//!
//! Each scenario renders into a framebuffer and pins an FNV-1a hash over
//! (x, y, color) of every pixel plus the lit-pixel count (pixels that differ
//! from the untouched sentinel). Trigonometry differs between math backends,
//! so the expected values are chosen by cfg with the backend precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`.
//!
//! The gauge does not draw ticks or a value label (`tick_style` and
//! `value_display` are style data only), so those are not covered here.
//! To regenerate a backend's values, run the test with that backend; the
//! failure message prints the observed table.

#![cfg(feature = "gauge")]
// With no math backend feature enabled the crate uses an f32 fallback backend
// that this baseline does not pin, so the test below is compiled out and the
// helpers that only it calls look unused.
#![cfg_attr(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )),
    allow(dead_code)
)]

use embedded_charts::{
    chart::{
        gauge::{GaugeChart, GaugeType, NeedleShape},
        traits::{Chart, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// Raw color value used for hashing.
trait Key: PixelColor {
    fn key(self) -> u32;
}
impl Key for Rgb565 {
    fn key(self) -> u32 {
        RawU16::from(self).into_inner() as u32
    }
}
impl Key for BinaryColor {
    fn key(self) -> u32 {
        (self == BinaryColor::On) as u32
    }
}

/// Heap-free framebuffer sized for the largest scenario (320x240).
struct Fb<C: Key> {
    px: [C; 320 * 240],
    w: usize,
    h: usize,
    init: C,
}

impl<C: Key> Fb<C> {
    fn new(w: usize, h: usize, init: C) -> Self {
        Self {
            px: [init; 320 * 240],
            w,
            h,
            init,
        }
    }
    /// (FNV-1a over x, y, raw color of every pixel, lit-pixel count).
    fn summary(&self) -> (u64, u32) {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut lit = 0;
        let mut eat = |b: u8| {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.px[y * self.w + x];
                if c != self.init {
                    lit += 1;
                }
                eat(x as u8);
                eat((x >> 8) as u8);
                eat(y as u8);
                eat((y >> 8) as u8);
                let k = c.key();
                eat(k as u8);
                eat((k >> 8) as u8);
            }
        }
        (hash, lit)
    }
}

impl<C: Key> OriginDimensions for Fb<C> {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
    }
}

impl<C: Key> DrawTarget for Fb<C> {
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

fn render<C>(w: usize, h: usize, init: C, chart: &GaugeChart<C>, value: f32) -> (u64, u32)
where
    C: Key + From<Rgb565>,
{
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, value)).unwrap();
    let mut fb = Fb::new(w, h, init);
    chart
        .draw(
            &data,
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(w as u32, h as u32)),
            &mut fb,
        )
        .unwrap();
    fb.summary()
}

const MONO_SENTINEL: BinaryColor = BinaryColor::Off;
const RGB_SENTINEL: Rgb565 = Rgb565::new(1, 2, 3);

fn mono(gt: GaugeType, shape: NeedleShape, value: f32) -> (u64, u32) {
    let chart = GaugeChart::<BinaryColor>::builder()
        .gauge_type(gt)
        .radius(28)
        .needle_style(shape, BinaryColor::On, 0.8, 1)
        .build()
        .unwrap();
    render(128, 64, MONO_SENTINEL, &chart, value)
}

fn color(gt: GaugeType, shape: NeedleShape, zones: bool, value: f32) -> (u64, u32) {
    let mut b = GaugeChart::<Rgb565>::builder()
        .gauge_type(gt)
        .radius(100)
        .needle_style(shape, Rgb565::BLUE, 0.8, 3);
    if zones {
        // Three extra zones covering parts of the range, drawn over the
        // default zones.
        b = b
            .add_threshold_zone(10.0, 25.0, Rgb565::CYAN)
            .add_threshold_zone(40.0, 55.0, Rgb565::MAGENTA)
            .add_threshold_zone(80.0, 95.0, Rgb565::WHITE);
    }
    let chart = b.build().unwrap();
    render(320, 240, RGB_SENTINEL, &chart, value)
}

const NAMES: [&str; 12] = [
    "mono semicircle default v50",
    "mono semicircle v0",
    "mono semicircle v100",
    "mono full circle v50",
    "mono three-quarter pointer v50",
    "rgb semicircle default v50",
    "rgb semicircle v0",
    "rgb semicircle v100",
    "rgb full circle v50",
    "rgb semicircle 3 zones v75",
    "rgb three-quarter 3 zones line v30",
    "rgb custom 45..315 3 zones arrow v60",
];

fn all() -> [(u64, u32); 12] {
    use GaugeType::*;
    use NeedleShape::*;
    [
        mono(Semicircle, Arrow, 50.0),
        mono(Semicircle, Arrow, 0.0),
        mono(Semicircle, Arrow, 100.0),
        mono(FullCircle, Line, 50.0),
        mono(ThreeQuarter, Pointer, 50.0),
        color(Semicircle, Arrow, false, 50.0),
        color(Semicircle, Arrow, false, 0.0),
        color(Semicircle, Arrow, false, 100.0),
        color(FullCircle, Line, false, 50.0),
        color(Semicircle, Arrow, true, 75.0),
        color(ThreeQuarter, Line, true, 30.0),
        color(
            Custom {
                start_angle: 45.0,
                end_angle: 315.0,
            },
            Arrow,
            true,
            60.0,
        ),
    ]
}

// ---- Pinned values, one table per active math backend ----
//
#[cfg(feature = "floating-point")]
const EXPECTED: [(u64, u32); 12] = [
    (0x1eb226b2f27910c4, 531),  // mono semicircle default v50
    (0x750f3e895342b30d, 530),  // mono semicircle v0
    (0x632e525330313d2c, 531),  // mono semicircle v100
    (0x1a2bec71e7ed4e15, 1006), // mono full circle v50
    (0x067bbea14b73ea9c, 779),  // mono three-quarter pointer v50
    (0xbf9e53e79857093a, 2859), // rgb semicircle default v50
    (0x5a908bbdd6ff3496, 2856), // rgb semicircle v0
    (0xa1a28ba024c717ca, 2859), // rgb semicircle v100
    (0xf38246c8e267c95c, 5341), // rgb full circle v50
    (0xa6623c605ff6def5, 2850), // rgb semicircle 3 zones v75
    (0x730d2cef349544e4, 4104), // rgb three-quarter 3 zones line v30
    (0xd15ebff390f72f0c, 4151), // rgb custom 45..315 3 zones arrow v60
];

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const EXPECTED: [(u64, u32); 12] = [
    (0x1eb226b2f27910c4, 531),  // mono semicircle default v50
    (0x750f3e895342b30d, 530),  // mono semicircle v0
    (0x632e525330313d2c, 531),  // mono semicircle v100
    (0x1a2bec71e7ed4e15, 1006), // mono full circle v50
    (0x067bbea14b73ea9c, 779),  // mono three-quarter pointer v50
    (0xbf9e53e79857093a, 2859), // rgb semicircle default v50
    (0x5a908bbdd6ff3496, 2856), // rgb semicircle v0
    (0xa1a28ba024c717ca, 2859), // rgb semicircle v100
    (0xf38246c8e267c95c, 5341), // rgb full circle v50
    (0xde58d5c213dc4ded, 2850), // rgb semicircle 3 zones v75
    (0xb843558aeb18dfba, 4104), // rgb three-quarter 3 zones line v30
    (0xb222ffa932e50c3e, 4151), // rgb custom 45..315 3 zones arrow v60
];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
const EXPECTED: [(u64, u32); 12] = [
    (0x4c5db8b488121df4, 531),  // mono semicircle default v50
    (0xd3ad0368fe9531cd, 530),  // mono semicircle v0
    (0x69a70ce986c2a8f4, 531),  // mono semicircle v100
    (0xa6b5bbe33e40ab94, 1005), // mono full circle v50
    (0xfbc3ed1687959d34, 771),  // mono three-quarter pointer v50
    (0xc8e64905eba771e7, 2856), // rgb semicircle default v50
    (0x369e84c01b82993b, 2853), // rgb semicircle v0
    (0x1a93ef10d192f81b, 2855), // rgb semicircle v100
    (0xc5f7b1ca3cb34540, 5338), // rgb full circle v50
    (0xcb48a24907ebfd7e, 2852), // rgb semicircle 3 zones v75
    (0xd71d89787fe9bb5f, 4098), // rgb three-quarter 3 zones line v30
    (0x530c5b9e1f9768cf, 4083), // rgb custom 45..315 3 zones arrow v60
];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
const EXPECTED: [(u64, u32); 12] = [
    (0x7c0a3c8664cc91e5, 530),  // mono semicircle default v50
    (0x7d8555101e248d3c, 529),  // mono semicircle v0
    (0xc9470c58cf2253cd, 530),  // mono semicircle v100
    (0x8f34bec87af8fad4, 1005), // mono full circle v50
    (0x0898b421380878a5, 772),  // mono three-quarter pointer v50
    (0xc5b8f88ae7701416, 2856), // rgb semicircle default v50
    (0x79db0ae61b150e72, 2853), // rgb semicircle v0
    (0x720c339d1a1ee91e, 2856), // rgb semicircle v100
    (0xde5c4f26d9525c98, 5338), // rgb full circle v50
    (0xde58d5c213dc4ded, 2850), // rgb semicircle 3 zones v75
    (0x9ee9cdf2572d5252, 4098), // rgb three-quarter 3 zones line v30
    (0xf021564e751f383e, 4145), // rgb custom 45..315 3 zones arrow v60
];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
const EXPECTED: [(u64, u32); 12] = [
    (0x1eb226b2f27910c4, 531),  // mono semicircle default v50
    (0x750f3e895342b30d, 530),  // mono semicircle v0
    (0x632e525330313d2c, 531),  // mono semicircle v100
    (0x1a2bec71e7ed4e15, 1006), // mono full circle v50
    (0x067bbea14b73ea9c, 779),  // mono three-quarter pointer v50
    (0xbf9e53e79857093a, 2859), // rgb semicircle default v50
    (0x5a908bbdd6ff3496, 2856), // rgb semicircle v0
    (0xa1a28ba024c717ca, 2859), // rgb semicircle v100
    (0xf38246c8e267c95c, 5341), // rgb full circle v50
    (0xde58d5c213dc4ded, 2850), // rgb semicircle 3 zones v75
    (0xb843558aeb18dfba, 4104), // rgb three-quarter 3 zones line v30
    (0xb222ffa932e50c3e, 4151), // rgb custom 45..315 3 zones arrow v60
];

// Compiled out when no math backend is active (see the cfg_attr above): the
// f32 fallback renders differently and is not pinned here.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[test]
fn gauge_pixels_are_pinned() {
    let got = all();
    let mut table = std::string::String::new();
    for (i, g) in got.iter().enumerate() {
        table += &std::format!("    ({:#018x}, {}), // {}\n", g.0, g.1, NAMES[i]);
    }
    assert!(got == EXPECTED, "observed table:\n{table}");
}
