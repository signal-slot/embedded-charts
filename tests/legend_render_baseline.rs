//! Golden pixel baseline for legends and a line chart with axes, grid and legend.
//!
//! Every case is rendered into a framebuffer that records whether a pixel was
//! touched, then pinned as (FNV-1a hash of x, y and raw colour, lit-pixel
//! count). Cases run on 128x64 `BinaryColor` and 320x240 `Rgb565`.
//!
//! The hashes are pinned per math backend, chosen with the precedence
//! floating-point > libm-math > fixed-point > cordic-math > integer-math (the
//! one the library itself uses). To regenerate a table, run
//!
//! ```text
//! PRINT_PINS=1 cargo test --no-default-features --features "<backend>,line" \
//!     --test legend_render_baseline -- --nocapture
//! ```
//!
//! and paste the printed `const` lines into the matching `mod pins`.
//! If a hash changes, explain why in the change that updates it.

#![cfg(feature = "line")]

use embedded_charts::{
    chart::traits::{Chart, ChartBuilder},
    chart::LineChart,
    data::{Point2D, StaticDataSeries},
    legend::{
        position::{LegendMargins, PositionCalculator},
        traits::{LegendRenderer, StandardLegendRenderer},
        types::{LegendEntryType, MarkerShape, MarkerStyle, StandardLegend, SymbolShape},
        Legend, LegendBuilder, LegendOrientation, LegendPosition, StandardLegendBuilder,
    },
    style::LinePattern,
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// Colour handling that differs between the two pinned display types.
trait Px: PixelColor + From<Rgb565> + 'static {
    /// Colour no legend or chart draws; marks pixels left untouched.
    const UNTOUCHED: Self;
    /// Three distinguishable entry colours.
    fn palette() -> [Self; 3];
    fn key(self) -> u32;
}

impl Px for BinaryColor {
    const UNTOUCHED: Self = BinaryColor::Off;
    fn palette() -> [Self; 3] {
        [BinaryColor::On, BinaryColor::On, BinaryColor::On]
    }
    fn key(self) -> u32 {
        self.is_on() as u32
    }
}

impl Px for Rgb565 {
    const UNTOUCHED: Self = Rgb565::new(1, 2, 3);
    fn palette() -> [Self; 3] {
        [
            Rgb565::new(31, 0, 0),
            Rgb565::new(0, 63, 0),
            Rgb565::new(0, 0, 31),
        ]
    }
    fn key(self) -> u32 {
        RawU16::from(self).into_inner() as u32
    }
}

struct Fb<C: Px> {
    w: usize,
    h: usize,
    px: Vec<C>,
}

impl<C: Px> Fb<C> {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![C::UNTOUCHED; w * h],
        }
    }

    /// (FNV-1a over x, y and colour of every pixel, number of lit pixels).
    fn digest(&self) -> (u64, u32) {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut lit = 0;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.px[y * self.w + x];
                eat(x as u8);
                eat((x >> 8) as u8);
                eat(y as u8);
                let k = c.key();
                eat(k as u8);
                eat((k >> 8) as u8);
                if c != C::UNTOUCHED {
                    lit += 1;
                }
            }
        }
        (h, lit)
    }
}

impl<C: Px> OriginDimensions for Fb<C> {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
    }
}

impl<C: Px> DrawTarget for Fb<C> {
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

const LABELS: [&str; 3] = ["Alpha", "Beta", "Gamma"];

/// Entry kinds: 0 line, 1 bar, 2 pie, 3 custom symbols, 4 mixed.
const KINDS: usize = 5;

fn entry<C: Px>(kind: usize, i: usize) -> LegendEntryType<C> {
    let c = C::palette()[i];
    match kind {
        0 => LegendEntryType::Line {
            color: c,
            width: 2,
            pattern: LinePattern::Solid,
            marker: None,
        },
        1 => LegendEntryType::Bar {
            color: c,
            border_color: None,
            border_width: 0,
        },
        2 => LegendEntryType::Pie {
            color: c,
            border_color: None,
            border_width: 0,
        },
        3 => LegendEntryType::Custom {
            color: c,
            shape: [
                SymbolShape::Circle,
                SymbolShape::Square,
                SymbolShape::Diamond,
            ][i],
            size: 8,
        },
        _ => match i {
            0 => LegendEntryType::Line {
                color: c,
                width: 1,
                pattern: LinePattern::Solid,
                marker: Some(MarkerStyle::new(MarkerShape::Circle, c, 5, true)),
            },
            1 => LegendEntryType::Bar {
                color: c,
                border_color: Some(C::palette()[0]),
                border_width: 1,
            },
            _ => LegendEntryType::Custom {
                color: c,
                shape: SymbolShape::Star,
                size: 6,
            },
        },
    }
}

/// Background variants: 0 transparent, 1 filled, 2 filled with border.
fn legend<C: Px>(
    kind: usize,
    orientation: LegendOrientation,
    position: LegendPosition,
    background: usize,
) -> StandardLegend<C> {
    let mut style = embedded_charts::legend::LegendStyle::<C>::new();
    if background >= 1 {
        style.background.color = Some(C::from(Rgb565::new(28, 56, 28)));
    }
    if background >= 2 {
        style.background.border_color = Some(C::from(Rgb565::new(8, 16, 8)));
        style.background.border_width = 1;
    }
    let mut b = StandardLegendBuilder::<C>::new()
        .position(position)
        .orientation(orientation)
        .style(style);
    for (i, label) in LABELS.iter().enumerate() {
        b = b.add_entry(label, entry(kind, i)).unwrap();
    }
    b.build().unwrap()
}

fn render_legend<C: Px>(w: usize, h: usize, legend: &StandardLegend<C>, fb: &mut Fb<C>) {
    let area = Rectangle::new(Point::zero(), Size::new(w as u32, h as u32));
    let plot = Rectangle::new(
        Point::new(w as i32 / 8, h as i32 / 8),
        Size::new(w as u32 * 3 / 4, h as u32 * 3 / 4),
    );
    let rect = PositionCalculator::new(area, plot)
        .with_margins(LegendMargins::default())
        .calculate_legend_rect(legend.position(), legend.calculate_size())
        .unwrap();
    StandardLegendRenderer::new()
        .render(legend, rect, fb)
        .unwrap();
}

fn series() -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for i in 0..10 {
        let x = i as f32;
        let y = ((i * 7) % 11) as f32 * 3.0 + x;
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

fn line_chart<C: Px>(w: usize, h: usize, with_legend: bool, fb: &mut Fb<C>) {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxisBuilder};
    let x_axis =
        LinearAxisBuilder::<f32, C>::new(AxisOrientation::Horizontal, AxisPosition::Bottom)
            .range(0.0, 10.0)
            .professional_style()
            .with_minor_ticks(4)
            .tick_count(5)
            .show_grid(true)
            .build()
            .unwrap();
    let y_axis = LinearAxisBuilder::<f32, C>::new(AxisOrientation::Vertical, AxisPosition::Left)
        .range(0.0, 40.0)
        .professional_style()
        .with_minor_ticks(4)
        .tick_count(5)
        .show_grid(true)
        .build()
        .unwrap();
    let mut margins = embedded_charts::chart::traits::Margins::all(4);
    margins.right += w as u32 / 4;
    let chart = LineChart::builder()
        .line_color(C::palette()[0])
        .line_width(1)
        .margins(margins)
        .with_x_axis(x_axis)
        .with_y_axis(y_axis)
        .build()
        .unwrap();
    let viewport = Rectangle::new(Point::zero(), Size::new(w as u32, h as u32));
    chart.draw(&series(), chart.config(), viewport, fb).unwrap();
    if with_legend {
        let l = legend::<C>(0, LegendOrientation::Vertical, LegendPosition::Right, 0);
        render_legend(w, h, &l, fb);
    }
}

const POSITIONS: [LegendPosition; 10] = [
    LegendPosition::Top,
    LegendPosition::Bottom,
    LegendPosition::Left,
    LegendPosition::Right,
    LegendPosition::TopLeft,
    LegendPosition::TopRight,
    LegendPosition::BottomLeft,
    LegendPosition::BottomRight,
    LegendPosition::Custom(Point::new(10, 6)),
    LegendPosition::Floating(Point::new(20, 12)),
];
const ORIENTATIONS: [LegendOrientation; 2] =
    [LegendOrientation::Vertical, LegendOrientation::Horizontal];

/// 5 kinds x 2 orientations x 3 backgrounds, 10 positions x 2 orientations,
/// then line chart without and with legend.
///
/// The line chart cases run on every math backend: the arithmetic overflow in
/// `LinearTickGenerator::calculate_nice_step` that once made them panic under
/// the fixed-point, cordic-math and integer-math backends is fixed, and each
/// backend now pins them with its own hashes.
const CASES: usize = KINDS * 2 * 3 + POSITIONS.len() * 2 + 2;

fn run<C: Px>(w: usize, h: usize) -> [(u64, u32); CASES] {
    let mut out = [(0, 0); CASES];
    let mut n = 0;
    let mut push = |fb: Fb<C>| {
        out[n] = fb.digest();
        n += 1;
    };
    for kind in 0..KINDS {
        for o in ORIENTATIONS {
            for bg in 0..3 {
                let mut fb = Fb::new(w, h);
                render_legend(
                    w,
                    h,
                    &legend::<C>(kind, o, LegendPosition::TopLeft, bg),
                    &mut fb,
                );
                push(fb);
            }
        }
    }
    for p in POSITIONS {
        for o in ORIENTATIONS {
            let mut fb = Fb::new(w, h);
            render_legend(w, h, &legend::<C>(4, o, p, 2), &mut fb);
            push(fb);
        }
    }
    for with_legend in [false, true] {
        let mut fb = Fb::new(w, h);
        line_chart(w, h, with_legend, &mut fb);
        push(fb);
    }
    assert_eq!(n, CASES);
    out
}

fn check(name: &str, got: [(u64, u32); CASES], want: [(u64, u32); CASES]) {
    if std::env::var_os("PRINT_PINS").is_some() {
        println!("const {name}: [(u64, u32); {CASES}] = [");
        for (h, l) in got {
            println!("    ({h:#018x}, {l}),");
        }
        println!("];");
        return;
    }
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        assert_eq!(g, w, "{name} case {i}");
    }
}

#[test]
fn legends_binary_128x64_are_pinned() {
    check(
        "BINARY_128X64",
        run::<BinaryColor>(128, 64),
        pins::BINARY_128X64,
    );
}

#[test]
fn legends_rgb565_320x240_are_pinned() {
    check(
        "RGB565_320X240",
        run::<Rgb565>(320, 240),
        pins::RGB565_320X240,
    );
}

#[test]
fn legends_draw_something() {
    // Guards against a pin table full of blanks.
    let r = run::<Rgb565>(320, 240);
    assert!(r.iter().all(|&(_, lit)| lit > 0));
}

// ---- Pinned values, one table per math backend ----
// Generated; see the header for the command.

#[cfg(feature = "floating-point")]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0xe3b4ff95380e528e, 51),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x6936427e0a058b19, 34),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x1136588098a65a99, 156),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0xf0f684922631b401, 116),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x5f27b966d5516862, 245),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x5f3f8dc655ede70a, 225),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x8060735006ee2a6d, 2824),
        (0x8152412a9cfdfc7b, 1536),
        (0x6c304a8ca9444899, 2824),
        (0x283e884ec18c3232, 1509),
        (0xb3f76b8606420581, 2656),
        (0xfcc22bccd21902f1, 1376),
        (0x795b932fcfba294e, 749),
        (0x05322fd336a1e3be, 785),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x6b8242ac11b9ad3a, 251),
        (0x212bdc864740dc80, 3248),
        (0xec43504044741918, 3248),
        (0x22e89559030760e2, 251),
        (0x6eee15d44d9c883c, 2816),
        (0x05a91f0753626f00, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0xd2b3b11a13378581, 356),
        (0x4e9306b6fcb9cce9, 3248),
        (0x4163ff24131757a9, 3248),
        (0xa9e0bb69fc000595, 356),
        (0xbc586574d30c0f99, 2816),
        (0xc0bab02f37ff430d, 2816),
        (0xb1bfac885e88dc08, 445),
        (0xb4ea5895df2793a2, 3248),
        (0xcc24fff394db209a, 3248),
        (0x23bf078e2b5160b8, 445),
        (0x91b6378931ba302e, 2816),
        (0xf7654333d9189e1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0x9046b352d79bed7a, 3248),
        (0x42555ffd0ab369ba, 2816),
        (0x99596093169f103a, 3248),
        (0xf9a1310a2cf1ad42, 2816),
        (0xfce7af69bc9a2a9e, 3248),
        (0x3a8807b091547e2e, 2816),
        (0xbca514e50810b9bc, 2777),
        (0xa66d366ba33a516f, 3028),
    ];
}

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0xe3b4ff95380e528e, 51),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x6936427e0a058b19, 34),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x1136588098a65a99, 156),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0xf0f684922631b401, 116),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x5f27b966d5516862, 245),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x5f3f8dc655ede70a, 225),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x8060735006ee2a6d, 2824),
        (0x8152412a9cfdfc7b, 1536),
        (0x6c304a8ca9444899, 2824),
        (0x283e884ec18c3232, 1509),
        (0xb3f76b8606420581, 2656),
        (0xfcc22bccd21902f1, 1376),
        (0x795b932fcfba294e, 749),
        (0x05322fd336a1e3be, 785),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x6b8242ac11b9ad3a, 251),
        (0x212bdc864740dc80, 3248),
        (0xec43504044741918, 3248),
        (0x22e89559030760e2, 251),
        (0x6eee15d44d9c883c, 2816),
        (0x05a91f0753626f00, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0xd2b3b11a13378581, 356),
        (0x4e9306b6fcb9cce9, 3248),
        (0x4163ff24131757a9, 3248),
        (0xa9e0bb69fc000595, 356),
        (0xbc586574d30c0f99, 2816),
        (0xc0bab02f37ff430d, 2816),
        (0xb1bfac885e88dc08, 445),
        (0xb4ea5895df2793a2, 3248),
        (0xcc24fff394db209a, 3248),
        (0x23bf078e2b5160b8, 445),
        (0x91b6378931ba302e, 2816),
        (0xf7654333d9189e1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0x9046b352d79bed7a, 3248),
        (0x42555ffd0ab369ba, 2816),
        (0x99596093169f103a, 3248),
        (0xf9a1310a2cf1ad42, 2816),
        (0xfce7af69bc9a2a9e, 3248),
        (0x3a8807b091547e2e, 2816),
        (0xbca514e50810b9bc, 2777),
        (0xa66d366ba33a516f, 3028),
    ];
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0xe3b4ff95380e528e, 51),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x6936427e0a058b19, 34),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x1136588098a65a99, 156),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0xf0f684922631b401, 116),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x5f27b966d5516862, 245),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x5f3f8dc655ede70a, 225),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x8060735006ee2a6d, 2824),
        (0x8152412a9cfdfc7b, 1536),
        (0x6c304a8ca9444899, 2824),
        (0x283e884ec18c3232, 1509),
        (0xb3f76b8606420581, 2656),
        (0xfcc22bccd21902f1, 1376),
        (0x795b932fcfba294e, 749),
        (0x05322fd336a1e3be, 785),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x6b8242ac11b9ad3a, 251),
        (0x212bdc864740dc80, 3248),
        (0xec43504044741918, 3248),
        (0x22e89559030760e2, 251),
        (0x6eee15d44d9c883c, 2816),
        (0x05a91f0753626f00, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0xd2b3b11a13378581, 356),
        (0x4e9306b6fcb9cce9, 3248),
        (0x4163ff24131757a9, 3248),
        (0xa9e0bb69fc000595, 356),
        (0xbc586574d30c0f99, 2816),
        (0xc0bab02f37ff430d, 2816),
        (0xb1bfac885e88dc08, 445),
        (0xb4ea5895df2793a2, 3248),
        (0xcc24fff394db209a, 3248),
        (0x23bf078e2b5160b8, 445),
        (0x91b6378931ba302e, 2816),
        (0xf7654333d9189e1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0x9046b352d79bed7a, 3248),
        (0x42555ffd0ab369ba, 2816),
        (0x99596093169f103a, 3248),
        (0xf9a1310a2cf1ad42, 2816),
        (0xfce7af69bc9a2a9e, 3248),
        (0x3a8807b091547e2e, 2816),
        (0xbca514e50810b9bc, 2777),
        (0xa66d366ba33a516f, 3028),
    ];
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0xe3b4ff95380e528e, 51),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x6936427e0a058b19, 34),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x1136588098a65a99, 156),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0xf0f684922631b401, 116),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x5f27b966d5516862, 245),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x5f3f8dc655ede70a, 225),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x8060735006ee2a6d, 2824),
        (0x8152412a9cfdfc7b, 1536),
        (0x6c304a8ca9444899, 2824),
        (0x283e884ec18c3232, 1509),
        (0xb3f76b8606420581, 2656),
        (0xfcc22bccd21902f1, 1376),
        (0x795b932fcfba294e, 749),
        (0x05322fd336a1e3be, 785),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x6b8242ac11b9ad3a, 251),
        (0x212bdc864740dc80, 3248),
        (0xec43504044741918, 3248),
        (0x22e89559030760e2, 251),
        (0x6eee15d44d9c883c, 2816),
        (0x05a91f0753626f00, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0xd2b3b11a13378581, 356),
        (0x4e9306b6fcb9cce9, 3248),
        (0x4163ff24131757a9, 3248),
        (0xa9e0bb69fc000595, 356),
        (0xbc586574d30c0f99, 2816),
        (0xc0bab02f37ff430d, 2816),
        (0xb1bfac885e88dc08, 445),
        (0xb4ea5895df2793a2, 3248),
        (0xcc24fff394db209a, 3248),
        (0x23bf078e2b5160b8, 445),
        (0x91b6378931ba302e, 2816),
        (0xf7654333d9189e1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0x9046b352d79bed7a, 3248),
        (0x42555ffd0ab369ba, 2816),
        (0x99596093169f103a, 3248),
        (0xf9a1310a2cf1ad42, 2816),
        (0xfce7af69bc9a2a9e, 3248),
        (0x3a8807b091547e2e, 2816),
        (0xbca514e50810b9bc, 2777),
        (0xa66d366ba33a516f, 3028),
    ];
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math")
))]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0xe3b4ff95380e528e, 51),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x6936427e0a058b19, 34),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0xa75113bd9999e3f5, 576),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x926cc2e734d59fc5, 384),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x1136588098a65a99, 156),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0xf0f684922631b401, 116),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x5f27b966d5516862, 245),
        (0xc9c3ffdadbaffded, 3048),
        (0x2cd60ea2c3a15f31, 2824),
        (0x5f3f8dc655ede70a, 225),
        (0xb986c6a2e0af26de, 1791),
        (0xda72efa3eb7167f6, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x2cd60ea2c3a15f31, 2824),
        (0xda72efa3eb7167f6, 1537),
        (0x49fb4b18705ba80d, 2824),
        (0xf463e0dee906447b, 1536),
        (0x572fa0eaf5e0f591, 2824),
        (0x2a36adbeabdde376, 1537),
        (0x8060735006ee2a6d, 2824),
        (0x8152412a9cfdfc7b, 1536),
        (0x6c304a8ca9444899, 2824),
        (0x283e884ec18c3232, 1509),
        (0xb3f76b8606420581, 2656),
        (0xfcc22bccd21902f1, 1376),
        (0x795b932fcfba294e, 749),
        (0x05322fd336a1e3be, 785),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x6b8242ac11b9ad3a, 251),
        (0x212bdc864740dc80, 3248),
        (0xec43504044741918, 3248),
        (0x22e89559030760e2, 251),
        (0x6eee15d44d9c883c, 2816),
        (0x05a91f0753626f00, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0x5e4bfd36af12d08d, 776),
        (0x00d6ba10578b0015, 3248),
        (0xff53074dab2b2c05, 3248),
        (0xaefc8deec9bac5b1, 776),
        (0xa84579a2c3b4e9a5, 2816),
        (0x6aaeae327a28cff9, 2816),
        (0xd2b3b11a13378581, 356),
        (0x4e9306b6fcb9cce9, 3248),
        (0x4163ff24131757a9, 3248),
        (0xa9e0bb69fc000595, 356),
        (0xbc586574d30c0f99, 2816),
        (0xc0bab02f37ff430d, 2816),
        (0xb1bfac885e88dc08, 445),
        (0xb4ea5895df2793a2, 3248),
        (0xcc24fff394db209a, 3248),
        (0x23bf078e2b5160b8, 445),
        (0x91b6378931ba302e, 2816),
        (0xf7654333d9189e1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xcc24fff394db209a, 3248),
        (0xf7654333d9189e1a, 2816),
        (0x681e0b742d56125a, 3248),
        (0x90a03a076ea733fa, 2816),
        (0xe614e9ddff3b7aaa, 3248),
        (0x14bfe20f94b95f1a, 2816),
        (0x9046b352d79bed7a, 3248),
        (0x42555ffd0ab369ba, 2816),
        (0x99596093169f103a, 3248),
        (0xf9a1310a2cf1ad42, 2816),
        (0xfce7af69bc9a2a9e, 3248),
        (0x3a8807b091547e2e, 2816),
        (0xbca514e50810b9bc, 2777),
        (0xa66d366ba33a516f, 3028),
    ];
}
