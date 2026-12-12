//! Golden pixel baseline for scatter chart markers.
//!
//! The hash constants below pin the scatter rendering with anti-aliasing OFF.
//! They are recorded from the current code; any change to default marker
//! output must be deliberate. Anti-aliased output is covered elsewhere and is
//! not expected to match these constants.
#![cfg(all(feature = "scatter", not(feature = "anti-aliasing")))]

use embedded_charts::chart::scatter::{BorderStyle, PointShape, PointStyle, ScatterChart};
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
    fn get(&self, x: i32, y: i32) -> Rgb565 {
        self.px[y as usize * W + x as usize]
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

fn render(shape: PointShape, size: u32, border: Option<BorderStyle<Rgb565>>) -> Fb {
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (x, y) in [(0.0, 0.0), (5.0, 8.0), (10.0, 3.0)] {
        series.push(Point2D::new(x, y)).unwrap();
    }
    let mut chart: ScatterChart<Rgb565> = ScatterChart::new();
    let mut style = chart.style().clone();
    style.point_style = PointStyle {
        shape,
        size,
        color: Rgb565::RED,
        border,
        opacity: 1.0,
    };
    chart.set_style(style);
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
    let mut fb = Fb::new();
    chart
        .draw(&series, chart.config(), viewport, &mut fb)
        .unwrap();
    fb
}

fn border() -> Option<BorderStyle<Rgb565>> {
    Some(BorderStyle {
        color: Rgb565::BLUE,
        width: 1,
    })
}

#[test]
fn scatter_marker_pixels_are_pinned() {
    let cases: [(&str, Fb, u64); 6] = [
        (
            "circle4",
            render(PointShape::Circle, 4, None),
            0xb23ef562261e7425,
        ),
        (
            "circle7",
            render(PointShape::Circle, 7, None),
            0xcd42422e628c32a7,
        ),
        (
            "circle4_border",
            render(PointShape::Circle, 4, border()),
            0xabf7ed1a4e4d85d5,
        ),
        (
            "circle7_border",
            render(PointShape::Circle, 7, border()),
            0xc80056ddbf467867,
        ),
        (
            "star",
            render(PointShape::Star, 7, None),
            0xcd42422e628c32a7,
        ),
        (
            "square",
            render(PointShape::Square, 7, None),
            0x94fbba4a79e135a7,
        ),
    ];
    for (name, fb, want) in &cases {
        assert_eq!(fb.hash(), *want, "{name}");
    }
}

#[test]
fn scatter_marker_explicit_pixels() {
    let fb = render(PointShape::Circle, 7, border());
    // Marker centers (data points 5,8 / 10,3 / 0,0) are the fill color.
    assert_eq!(fb.get(31, 10), Rgb565::RED);
    assert_eq!(fb.get(53, 37), Rgb565::RED);
    assert_eq!(fb.get(10, 53), Rgb565::RED);
    // The border ring is drawn in the border color.
    assert_eq!(fb.get(31, 7), Rgb565::BLUE);
    // Far from every marker nothing is drawn.
    assert_eq!(fb.get(0, 0), BG);
    assert_eq!(fb.get(63, 63), BG);
    assert_eq!(fb.get(32, 30), BG);
}
