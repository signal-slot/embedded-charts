//! Wider golden pixel baseline for anti-aliased pie, donut and scatter
//! variants that the fixed scenarios of `aa_chart_baseline.rs` do not cover.
//!
//! Each scenario renders into a heap-free framebuffer and pins an FNV-1a
//! hash over (x, y, color) of every pixel plus the lit-pixel count (pixels
//! that differ from the untouched sentinel).
//!
//! Anti-aliasing implies the `floating-point` backend, which has the top
//! backend precedence, so no other math backend can render these paths and
//! a single expected table suffices. To regenerate it, run the test with
//! `--all-features`; the failure message prints the observed table.

#![cfg(all(feature = "anti-aliasing", feature = "pie", feature = "scatter"))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        BorderStyle, PieChart, PointShape, ScatterChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

const W: usize = 64;
const H: usize = 64;
const SENTINEL: Rgb565 = Rgb565::new(1, 2, 3);
const BG: Rgb565 = Rgb565::BLACK;
const PALETTE: [Rgb565; 4] = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE, Rgb565::YELLOW];

/// Heap-free framebuffer.
struct Fb {
    px: [Rgb565; W * H],
}

impl Fb {
    fn new() -> Self {
        Self {
            px: [SENTINEL; W * H],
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
        for y in 0..H {
            for x in 0..W {
                let c = self.px[y * W + x];
                if c != SENTINEL {
                    lit += 1;
                }
                eat(x as u8);
                eat((x >> 8) as u8);
                eat(y as u8);
                eat((y >> 8) as u8);
                let k = RawU16::from(c).into_inner();
                eat(k as u8);
                eat((k >> 8) as u8);
            }
        }
        (hash, lit)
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

fn series(points: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for &(x, y) in points {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

fn whole() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(W as u32, H as u32))
}

fn pie(
    radius: u32,
    donut: Option<u32>,
    values: &[f32],
    viewport: Rectangle,
    config_bg: Option<Rgb565>,
) -> (u64, u32) {
    let mut b = PieChart::builder()
        .radius(radius)
        .colors(&PALETTE)
        .anti_alias(BG);
    if let Some(inner) = donut {
        b = b.donut(inner);
    }
    let chart = b.build().unwrap();
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (i, &v) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, v)).unwrap();
    }
    let config: ChartConfig<Rgb565> = ChartConfig {
        background_color: config_bg,
        ..ChartConfig::default()
    };
    let mut fb = Fb::new();
    chart.draw(&data, &config, viewport, &mut fb).unwrap();
    fb.summary()
}

fn scatter(shape: PointShape, size: u32, border: Option<u32>, points: &[(f32, f32)]) -> (u64, u32) {
    let mut b = ScatterChart::builder()
        .point_shape(shape)
        .point_size(size)
        .point_color(Rgb565::RED)
        .anti_alias(Rgb565::WHITE);
    if let Some(width) = border {
        b = b.point_border(BorderStyle {
            color: Rgb565::BLUE,
            width,
        });
    }
    let chart = b.build().unwrap();
    let data = series(points);
    let config: ChartConfig<Rgb565> = ChartConfig {
        background_color: None,
        ..ChartConfig::default()
    };
    let mut fb = Fb::new();
    chart.draw(&data, &config, whole(), &mut fb).unwrap();
    fb.summary()
}

const THREE: [f32; 3] = [1.0, 2.0, 3.0];
/// Markers spread over the viewport, including the extreme corners so the
/// auto-scaled bounds put some of them on the target edge.
const SPREAD: [(f32, f32); 4] = [(0.0, 0.0), (10.0, 10.0), (5.0, 3.0), (2.0, 8.0)];

fn scenarios() -> [(&'static str, (u64, u32)); 30] {
    let sixteen = [1.0f32; 16];
    let zero_mid = [3.0f32, 0.0, 2.0, 1.0];
    let clipped = Rectangle::new(Point::new(-10, -10), Size::new(40, 40));
    [
        ("pie_r1", pie(1, None, &THREE, whole(), None)),
        ("pie_r2", pie(2, None, &THREE, whole(), None)),
        ("pie_r5", pie(5, None, &THREE, whole(), None)),
        ("pie_r60", pie(60, None, &THREE, whole(), None)),
        ("pie_one_slice", pie(24, None, &[5.0], whole(), None)),
        ("pie_16_slices", pie(24, None, &sixteen, whole(), None)),
        ("pie_zero_slice", pie(24, None, &zero_mid, whole(), None)),
        ("donut_inner1", pie(24, Some(1), &THREE, whole(), None)),
        (
            "donut_inner_r_minus_2",
            pie(24, Some(22), &THREE, whole(), None),
        ),
        ("pie_clipped", pie(24, None, &THREE, clipped, None)),
        ("donut_clipped", pie(24, Some(10), &THREE, clipped, None)),
        (
            "pie_config_bg",
            pie(24, None, &THREE, whole(), Some(Rgb565::new(5, 10, 15))),
        ),
        (
            "donut_config_bg",
            pie(24, Some(10), &THREE, whole(), Some(Rgb565::new(5, 10, 15))),
        ),
        ("sc_size1", scatter(PointShape::Circle, 1, None, &SPREAD)),
        ("sc_size2", scatter(PointShape::Circle, 2, None, &SPREAD)),
        ("sc_size5", scatter(PointShape::Circle, 5, None, &SPREAD)),
        ("sc_size6", scatter(PointShape::Circle, 6, None, &SPREAD)),
        ("sc_size11", scatter(PointShape::Circle, 11, None, &SPREAD)),
        (
            "sc_size6_border1",
            scatter(PointShape::Circle, 6, Some(1), &SPREAD),
        ),
        (
            "sc_size11_border2",
            scatter(PointShape::Circle, 11, Some(2), &SPREAD),
        ),
        (
            "sc_size6_border_eq_r",
            scatter(PointShape::Circle, 6, Some(3), &SPREAD),
        ),
        (
            "sc_size6_border_gt_r",
            scatter(PointShape::Circle, 6, Some(8), &SPREAD),
        ),
        (
            "sc_size2_border_gt_r",
            scatter(PointShape::Circle, 2, Some(5), &SPREAD),
        ),
        // Auto bounds put the extreme points on the viewport edge, so half
        // of each marker falls outside the target.
        (
            "sc_edge_size11",
            scatter(PointShape::Circle, 11, None, &[(0.0, 0.0), (10.0, 10.0)]),
        ),
        (
            "sc_edge_size6_border",
            scatter(PointShape::Circle, 6, Some(2), &[(0.0, 0.0), (10.0, 10.0)]),
        ),
        ("sc_square", scatter(PointShape::Square, 6, None, &SPREAD)),
        ("sc_diamond", scatter(PointShape::Diamond, 6, None, &SPREAD)),
        (
            "sc_triangle",
            scatter(PointShape::Triangle, 6, None, &SPREAD),
        ),
        ("sc_cross", scatter(PointShape::Cross, 6, None, &SPREAD)),
        (
            "sc_square_border",
            scatter(PointShape::Square, 6, Some(1), &SPREAD),
        ),
    ]
}

/// Expected (name, hash, lit) table, filled from the current code.
const EXPECTED: &[(&str, u64, u32)] = &[
    ("pie_r1", 0xb801c4a71907a995, 9),
    ("pie_r2", 0x1cc9fca49ceb71af, 21),
    ("pie_r5", 0xbab3306affac7ed4, 97),
    ("pie_r60", 0x9ac1112c1a2a43eb, 3125),
    ("pie_one_slice", 0x53baba395e910ef6, 1885),
    ("pie_16_slices", 0xcb256ae5b3861f58, 1885),
    ("pie_zero_slice", 0x322a850db27cadb7, 1885),
    // Re-pinned when the centre, the one pixel of the hole, was no longer left
    // undrawn (was 0x0d79edf7cc18deeb, 1884); no other pixel changed.
    ("donut_inner1", 0xbf9be0d8d79b49ca, 1885),
    ("donut_inner_r_minus_2", 0xa49291483d8b70b4, 1885),
    ("pie_clipped", 0xaece31755895845c, 800),
    ("donut_clipped", 0x00138c3d983dfc47, 800),
    ("pie_config_bg", 0x55e0ef96d12bcde8, 4096),
    ("donut_config_bg", 0x3ffbe2e94fd6adc6, 4096),
    ("sc_size1", 0x897db2697fa5c665, 4),
    ("sc_size2", 0x68d21426f3471271, 16),
    ("sc_size5", 0x758640f30caacf35, 100),
    ("sc_size6", 0xcacb05d0fc83ea2d, 128),
    ("sc_size11", 0x1e4f2d703fa13485, 436),
    ("sc_size6_border1", 0xf2cb809fe364c1fd, 128),
    ("sc_size11_border2", 0x448c930ce229adcd, 436),
    ("sc_size6_border_eq_r", 0xf3b1478daf42fd5d, 128),
    ("sc_size6_border_gt_r", 0xf3b1478daf42fd5d, 128),
    ("sc_size2_border_gt_r", 0xfd4d26c616ea1f61, 16),
    ("sc_edge_size11", 0xfb9cc7e2ebbb0c7d, 218),
    ("sc_edge_size6_border", 0xabc9054f3f12cb0d, 64),
    ("sc_square", 0x60efebd1ca723fb5, 144),
    ("sc_diamond", 0x43330b48a72016c5, 100),
    ("sc_triangle", 0x0cb914bb71054505, 72),
    ("sc_cross", 0x3c50518bc1081025, 96),
    ("sc_square_border", 0x4dc728bc912a3e45, 144),
];

#[test]
fn aa_pie_scatter_variants_match_baseline() {
    let observed = scenarios();
    let ok = observed.len() == EXPECTED.len()
        && observed
            .iter()
            .zip(EXPECTED.iter())
            .all(|(o, e)| o.0 == e.0 && o.1 .0 == e.1 && o.1 .1 == e.2);
    if !ok {
        let mut table = String::new();
        for (name, (hash, lit)) in observed.iter() {
            table.push_str(&format!("    (\"{name}\", {hash:#018x}, {lit}),\n"));
        }
        panic!("anti-aliased variants changed; observed table:\n{table}");
    }
}

#[test]
fn non_circle_shapes_differ_from_aa_circles() {
    // Only circles take the anti-aliased path: a square marker must not
    // render like the circle of the same size.
    let circle = scatter(PointShape::Circle, 6, None, &SPREAD);
    let square = scatter(PointShape::Square, 6, None, &SPREAD);
    assert_ne!(circle.0, square.0);
}
