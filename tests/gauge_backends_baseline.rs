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
// With no math backend feature enabled the crate falls back to `f32`, a backend
// this baseline does not pin, so the test below is compiled out and the helpers
// only it calls look unused.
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
        traits::{Chart, ChartConfig},
        GaugeChart, GaugeType, NeedleShape,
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

#[cfg(feature = "floating-point")]
const EXPECTED: [(u64, u32); 12] = [
    (0x0ac1799caef1ce9c, 499),  // mono semicircle default v50
    (0xe05631faa35f9c55, 498),  // mono semicircle v0
    (0x3358b09e2d2ee554, 499),  // mono semicircle v100
    (0xffa6e576396932a4, 1021), // mono full circle v50
    (0x36cec9be5df7256c, 881),  // mono three-quarter pointer v50
    (0x16849c746cb7a266, 2961), // rgb semicircle default v50
    (0x63c940844e4bac1a, 2958), // rgb semicircle v0
    (0x07fc6812bd354a6e, 2961), // rgb semicircle v100
    (0x47bac33e75366e4b, 5598), // rgb full circle v50
    (0x4c0077b6a3424b5f, 2952), // rgb semicircle 3 zones v75
    (0x0773d1e6e273d639, 4447), // rgb three-quarter 3 zones line v30
    (0xbfecfa2262ee345c, 4492), // rgb custom 45..315 3 zones arrow v60
];

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const EXPECTED: [(u64, u32); 12] = [
    (0x7716a6751a30e785, 496),  // mono semicircle default v50
    (0x1a347dddb7924f1c, 495),  // mono semicircle v0
    (0x2971aa657fae5c0d, 496),  // mono semicircle v100
    (0xa070be58f7254624, 1019), // mono full circle v50
    (0x440f3f40595e41bd, 880),  // mono three-quarter pointer v50
    (0x8ae2fbac1d2e3bf7, 2959), // rgb semicircle default v50
    (0x197869a0a296eeab, 2956), // rgb semicircle v0
    (0x9be41010292b0eb7, 2959), // rgb semicircle v100
    (0x1e23b7e614addab0, 5593), // rgb full circle v50
    (0xcf4a7d0f0d6c23a6, 2950), // rgb semicircle 3 zones v75
    (0x3f7172958e0f9460, 4380), // rgb three-quarter 3 zones line v30
    (0x46c9aeb9211f8332, 4428), // rgb custom 45..315 3 zones arrow v60
];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
const EXPECTED: [(u64, u32); 12] = [
    (0xb74a04e3a5731465, 484),  // mono semicircle default v50
    (0xa48be5a0cab6de2c, 483),  // mono semicircle v0
    (0x7ee099434e1d836d, 484),  // mono semicircle v100
    (0xa684f696deb3a085, 996),  // mono full circle v50
    (0x17bdb76ab9bd5c9d, 882),  // mono three-quarter pointer v50
    (0xc16d52b9d17343dd, 2954), // rgb semicircle default v50
    (0xd29e0860b4492b01, 2951), // rgb semicircle v0
    (0x0717beb612e573bd, 2954), // rgb semicircle v100
    (0xb8d07920eac13e94, 5589), // rgb full circle v50
    (0x1efc294edf8cdafe, 2945), // rgb semicircle 3 zones v75
    (0xbd4f309e92ec55d3, 4375), // rgb three-quarter 3 zones line v30
    (0xb26ac95dc3c6be63, 4422), // rgb custom 45..315 3 zones arrow v60
];

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
const EXPECTED: [(u64, u32); 12] = [
    (0xac2de87fb7f64fa5, 488),  // mono semicircle default v50
    (0xe3dd00494079901c, 487),  // mono semicircle v0
    (0x55d1b8a3b685209d, 488),  // mono semicircle v100
    (0xf93035da0059354c, 1003), // mono full circle v50
    (0xa508ab9e4965780c, 875),  // mono three-quarter pointer v50
    (0xa8c5af1d5280018b, 2956), // rgb semicircle default v50
    (0xbb2b7d58cbaefb1f, 2953), // rgb semicircle v0
    (0x9a7103c6aa83f763, 2956), // rgb semicircle v100
    (0x605bb0a0ec789629, 5570), // rgb full circle v50
    (0x639ee62592a4e91a, 2950), // rgb semicircle 3 zones v75
    (0x332a638a5d2c20e2, 4361), // rgb three-quarter 3 zones line v30
    (0xbdd02f74ab63bbae, 4408), // rgb custom 45..315 3 zones arrow v60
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
const EXPECTED: [(u64, u32); 12] = [
    (0x7716a6751a30e785, 496),  // mono semicircle default v50
    (0x1a347dddb7924f1c, 495),  // mono semicircle v0
    (0x2971aa657fae5c0d, 496),  // mono semicircle v100
    (0xa070be58f7254624, 1019), // mono full circle v50
    (0x440f3f40595e41bd, 880),  // mono three-quarter pointer v50
    (0x8ae2fbac1d2e3bf7, 2959), // rgb semicircle default v50
    (0x197869a0a296eeab, 2956), // rgb semicircle v0
    (0x9be41010292b0eb7, 2959), // rgb semicircle v100
    (0x1e23b7e614addab0, 5593), // rgb full circle v50
    (0xcf4a7d0f0d6c23a6, 2950), // rgb semicircle 3 zones v75
    (0x3f7172958e0f9460, 4380), // rgb three-quarter 3 zones line v30
    (0x46c9aeb9211f8332, 4428), // rgb custom 45..315 3 zones arrow v60
];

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
