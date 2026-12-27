//! An anti-aliased line must not depend on where its viewport is, and must
//! have the exact coverage. See `README.md` next to this file; `check.sh`
//! copies it to `tests/` of a scratch copy of the library.

#![cfg(all(feature = "line", feature = "anti-aliasing"))]

use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig, Margins};
use embedded_charts::chart::LineChart;
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    pixelcolor::{Rgb565, Rgb888},
    prelude::*,
    primitives::Rectangle,
    Pixel,
};

/// Records the pixels of `area`; `None` was not drawn.
struct Frame {
    area: Rectangle,
    px: Vec<Option<Rgb565>>,
}

impl Dimensions for Frame {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in it {
            if self.area.contains(p) {
                let d = p - self.area.top_left;
                self.px[d.y as usize * self.area.size.width as usize + d.x as usize] = Some(c);
            }
        }
        Ok(())
    }
}

/// The picture of the chart in `viewport` on a target that covers `area`.
fn draw(
    data: &[(f32, f32)],
    color: Rgb565,
    width: u32,
    margin: u32,
    viewport: Rectangle,
    area: Rectangle,
) -> Vec<Option<Rgb565>> {
    let mut series = StaticDataSeries::<Point2D, 256>::new();
    for &(x, y) in data {
        series.push(Point2D::new(x, y)).unwrap();
    }
    let chart = LineChart::builder()
        .line_color(color)
        .line_width(width)
        .anti_alias(Rgb565::BLACK)
        .build()
        .unwrap();
    let config = ChartConfig {
        background_color: None,
        margins: Margins::all(margin),
        ..ChartConfig::default()
    };
    let mut frame = Frame {
        area,
        px: vec![None; (area.size.width * area.size.height) as usize],
    };
    chart.draw(&series, &config, viewport, &mut frame).unwrap();
    frame.px
}

fn different<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a != b).count()
}

#[test]
fn moved_viewport_gives_the_same_picture() {
    let data = [(0.0, 0.0), (3.0, 1.0), (7.0, 0.0)];
    let size = Size::new(100, 30);
    // Two pixels more on each side, for the half of the line outside.
    let at = |origin: Point| {
        let area = Rectangle::new(origin - Point::new(2, 2), size + Size::new(4, 4));
        draw(
            &data,
            Rgb565::WHITE,
            1,
            0,
            Rectangle::new(origin, size),
            area,
        )
    };
    let home = at(Point::zero());
    assert!(home.iter().flatten().count() > 200);
    let mut bad = 0;
    for (x, y) in [
        (100, 0),
        (-7, 5),
        (991, 533),
        (3000, 0),
        (10_000, 0),
        (100_000, 0),
        (0, 100_000),
        (-100_000, -100_000),
        (1_000_000, 1_000_000),
    ] {
        let n = different(&home, &at(Point::new(x, y)));
        println!("moved by ({x}, {y}): {n} pixels differ");
        bad += n;
    }
    assert_eq!(bad, 0);
}

/// Passes without the patch too: moving such a target would overflow, so the
/// patch must not.
#[test]
fn target_at_the_ends_of_i32_does_not_panic() {
    for (first, x) in [(i32::MIN, 90), (i32::MAX - 64, -90)] {
        for swap in [false, true] {
            let point = |a, b| {
                if swap {
                    Point::new(b, a)
                } else {
                    Point::new(a, b)
                }
            };
            let viewport = Rectangle::new(point(x, 0), Size::new(100, 100));
            let area = Rectangle::new(point(first, 0), Size::new(64, 64));
            let data = [(0.0, 0.0), (3.0, 1.0), (7.0, 0.0)];
            let px = draw(&data, Rgb565::WHITE, 1, 0, viewport, area);
            assert!(px.iter().all(|c| c.is_none()));
        }
    }
}

/// The chart of `aa_line_rgb565` in `tests/aa_clipped_targets.rs`.
const LINE_PTS: [(f32, f32); 8] = [
    (0.0, 2.0),
    (1.0, 9.0),
    (2.0, 3.0),
    (3.0, 8.0),
    (4.0, 1.0),
    (5.0, 10.0),
    (6.0, 4.0),
    (7.0, 7.0),
];

/// Coverage of the chart above at `p`, in `f64` from the definition: the
/// distance to the nearest segment on a unit ramp. Everything is relative to
/// the viewport, 360x260 with margins of 10; y runs from 1 to 10.
fn exact_coverage(p: Point) -> f64 {
    let place = |(x, y): (f32, f32)| {
        (
            10.0 + f64::from(x) / 7.0 * 339.0,
            249.0 - (f64::from(y) - 1.0) / 9.0 * 239.0,
        )
    };
    let (px, py) = (f64::from(p.x), f64::from(p.y));
    let distance = LINE_PTS
        .windows(2)
        .map(|w| {
            let (a, b) = (place(w[0]), place(w[1]));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = ((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy);
            let t = t.clamp(0.0, 1.0);
            (a.0 + t * dx - px).hypot(a.1 + t * dy - py)
        })
        .fold(f64::INFINITY, f64::min);
    (1.5 - distance).clamp(0.0, 1.0)
}

/// The baseline's viewport reaches over the frame on all sides. Its picture must
/// be the one of the same chart at (0, 0), where no fraction is lost. The whole
/// viewport is compared, so this covers the baseline's three views.
#[test]
fn baseline_chart_is_the_unmoved_picture() {
    let origin = Point::new(-20, -10);
    let size = Size::new(360, 260);
    let at = |origin: Point| {
        draw(
            &LINE_PTS,
            Rgb565::RED,
            2,
            10,
            Rectangle::new(origin, size),
            Rectangle::new(origin, size),
        )
    };
    let moved = at(origin);
    let home = at(Point::zero());
    let red = |c: Option<Rgb565>| c.unwrap_or(Rgb565::BLACK).r();
    let (mut bad, mut inexact, mut inexact_home) = (0, 0, 0);
    let viewport = Rectangle::new(origin, size);
    for ((p, &moved), &home) in viewport.points().zip(&moved).zip(&home) {
        let value = 255.0 * exact_coverage(p - origin);
        // The library's blend: 8 bits per channel, rounded, then Rgb565.
        let exact = Rgb565::from(Rgb888::new((value + 0.5) as u8, 0, 0)).r();
        inexact += usize::from(red(moved) != exact);
        inexact_home += usize::from(red(home) != exact);
        // The rest is the approximate square root of `render::aa`.
        assert!(red(moved).abs_diff(exact) <= 1, "{p:?}");
        if moved != home {
            bad += 1;
            println!(
                "{p:?}: red {}, unmoved {}, exact {exact} (255 * coverage = {value:.4})",
                red(moved),
                red(home)
            );
        }
    }
    println!("not the exact colour: {inexact} pixels, unmoved {inexact_home}");
    assert_eq!(bad, 0);
}
