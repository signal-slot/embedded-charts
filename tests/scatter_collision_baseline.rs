//! Golden pixel baseline for scatter charts with collision detection on.
//!
//! Hashes are recorded from the code before the collision buffer was slimmed
//! down; the draw path must keep producing identical pixels.
#![cfg(all(feature = "scatter", feature = "floating-point"))]

use embedded_charts::chart::scatter::{
    BorderStyle, CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy,
    ConnectionStyle, LinePattern, PointShape, PointStyle, ScatterChart, SizeMapping, SizeScaling,
};
use embedded_charts::chart::traits::Chart;
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::raw::{RawData, RawU16},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
    Pixel,
};

const W: usize = 64;
const H: usize = 64;
const BG: Rgb565 = Rgb565::BLACK;

/// Fixed-size framebuffer, no alloc.
struct Fb {
    px: [Rgb565; W * H],
}

impl Fb {
    fn new() -> Self {
        Self { px: [BG; W * H] }
    }
    fn lit(&self) -> usize {
        self.px.iter().filter(|c| **c != BG).count()
    }
    /// FNV-1a over (x, y, raw color) of every pixel that differs from the background.
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut feed = |v: u64| {
            for b in v.to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        };
        for y in 0..H {
            for x in 0..W {
                let c = self.px[y * W + x];
                if c != BG {
                    feed(x as u64);
                    feed(y as u64);
                    feed(RawU16::from(c).into_inner() as u64);
                }
            }
        }
        h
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
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in it {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.px[p.y as usize * W + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

fn render(
    strategy: CollisionStrategy,
    overlapping: bool,
    n: usize,
    mapped: bool,
    connect: bool,
) -> Fb {
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..n {
        let (x, y) = if overlapping && n <= 10 {
            // Coincident pairs along a diagonal.
            (
                (i / 2) as f32 * 10.0,
                (i / 2) as f32 * 10.0 + (i % 2) as f32 * 0.1,
            )
        } else if overlapping {
            // Clustered points: many land within each other's radius.
            (
                (i % 7) as f32 * 0.3 + (i / 7) as f32 * 0.05,
                (i % 5) as f32 * 0.4 + (i / 5) as f32 * 0.02,
            )
        } else {
            // Spread on a grid-ish lattice, far apart for n = 10.
            (
                (i % 20) as f32 * 5.0,
                (i / 20) as f32 * 40.0 + (i % 3) as f32,
            )
        };
        series.push(Point2D::new(x, y)).unwrap();
    }
    let mut chart: ScatterChart<Rgb565> = ScatterChart::new();
    let mut style = chart.style().clone();
    style.point_style = PointStyle {
        shape: PointShape::Circle,
        size: 5,
        color: Rgb565::RED,
        border: Some(BorderStyle {
            color: Rgb565::BLUE,
            width: 1,
        }),
        opacity: 1.0,
    };
    style.collision_detection = CollisionSettings {
        enabled: true,
        min_distance: 2,
        strategy,
    };
    if mapped {
        style.size_mapping = Some(SizeMapping {
            min_size: 3,
            max_size: 9,
            scaling: SizeScaling::Linear,
        });
        let mut colors = heapless::Vec::new();
        colors.push(Rgb565::GREEN).unwrap();
        colors.push(Rgb565::YELLOW).unwrap();
        colors.push(Rgb565::CYAN).unwrap();
        style.color_mapping = Some(ColorMapping {
            colors,
            strategy: ColorMappingStrategy::IndexBased,
        });
    }
    if connect {
        style.show_connections = true;
        style.connection_style = Some(ConnectionStyle {
            color: Rgb565::WHITE,
            width: 1,
            pattern: LinePattern::Solid,
        });
    }
    chart.set_style(style);
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
    let mut fb = Fb::new();
    chart
        .draw(&series, chart.config(), viewport, &mut fb)
        .unwrap();
    fb
}

const STRATEGIES: [(&str, CollisionStrategy); 4] = [
    ("hide", CollisionStrategy::Hide),
    ("offset", CollisionStrategy::Offset),
    ("merge", CollisionStrategy::Merge),
    ("none", CollisionStrategy::None),
];

#[test]
fn scatter_collision_pixels_are_pinned() {
    let mut out = std::vec::Vec::new();
    for (name, s) in STRATEGIES {
        for (overlap, n, mapped, connect) in [
            (false, 10, false, false),
            (true, 10, false, false),
            (false, 200, false, false),
            (true, 200, false, false),
            (true, 10, true, false),
            (false, 200, true, false),
            (true, 200, true, true),
        ] {
            let fb = render(s, overlap, n, mapped, connect);
            out.push((
                std::format!("{name}/overlap={overlap}/n={n}/mapped={mapped}/conn={connect}"),
                fb.hash(),
                fb.lit(),
            ));
        }
    }
    for (i, (label, h, lit)) in out.iter().enumerate() {
        let (wh, wl) = EXPECTED[i];
        assert_eq!((*h, *lit), (wh, wl), "{label}: got {h:#018x}, {lit}");
    }
}

const EXPECTED: [(u64, usize); 28] = [
    (0xa3db0ca0a0c2c548, 210), // hide/overlap=false/n=10/mapped=false/conn=false
    (0x5903445e523a47c7, 105), // hide/overlap=true/n=10/mapped=false/conn=false
    (0x279d352c2c68cfc6, 630), // hide/overlap=false/n=200/mapped=false/conn=false
    (0xae25f5473347cbe7, 567), // hide/overlap=true/n=200/mapped=false/conn=false
    (0xcfa2bdee64cce91f, 127), // hide/overlap=true/n=10/mapped=true/conn=false
    (0x2a2f745b7acfa0b1, 866), // hide/overlap=false/n=200/mapped=true/conn=false
    (0x554fa194567c8b1e, 806), // hide/overlap=true/n=200/mapped=true/conn=true
    (0xa3db0ca0a0c2c548, 210), // offset/overlap=false/n=10/mapped=false/conn=false
    (0x62a2ab56ce383ea6, 172), // offset/overlap=true/n=10/mapped=false/conn=false
    (0x7a4b71fb1f0f788a, 2267), // offset/overlap=false/n=200/mapped=false/conn=false
    (0x45ddac461e886c4c, 1695), // offset/overlap=true/n=200/mapped=false/conn=false
    (0xd22e32fe4129cc2f, 212), // offset/overlap=true/n=10/mapped=true/conn=false
    (0xf190c00c6374a176, 2078), // offset/overlap=false/n=200/mapped=true/conn=false
    (0x04e9f7cbdf8f36d6, 1712), // offset/overlap=true/n=200/mapped=true/conn=true
    (0xa3db0ca0a0c2c548, 210), // merge/overlap=false/n=10/mapped=false/conn=false
    (0x5903445e523a47c7, 105), // merge/overlap=true/n=10/mapped=false/conn=false
    (0x279d352c2c68cfc6, 630), // merge/overlap=false/n=200/mapped=false/conn=false
    (0xae25f5473347cbe7, 567), // merge/overlap=true/n=200/mapped=false/conn=false
    (0xcfa2bdee64cce91f, 127), // merge/overlap=true/n=10/mapped=true/conn=false
    (0x2a2f745b7acfa0b1, 866), // merge/overlap=false/n=200/mapped=true/conn=false
    (0x554fa194567c8b1e, 806), // merge/overlap=true/n=200/mapped=true/conn=true
    (0xa3db0ca0a0c2c548, 210), // none/overlap=false/n=10/mapped=false/conn=false
    (0x53b9fb309ef0dcc3, 110), // none/overlap=true/n=10/mapped=false/conn=false
    (0xd57d2930ef8ed8ee, 2240), // none/overlap=false/n=200/mapped=false/conn=false
    (0x16799a3f887054e6, 1710), // none/overlap=true/n=200/mapped=false/conn=false
    (0xa3635865e91d0ecb, 155), // none/overlap=true/n=10/mapped=true/conn=false
    (0xcabcdec794010f70, 2071), // none/overlap=false/n=200/mapped=true/conn=false
    (0xc1564a921a952aa1, 1743), // none/overlap=true/n=200/mapped=true/conn=true
];
