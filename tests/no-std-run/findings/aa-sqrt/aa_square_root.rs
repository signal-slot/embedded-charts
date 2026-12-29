//! Anti-aliased edges must have the colour of their exact coverage. See
//! `README.md` next to this file; `check.sh` copies it to `tests/` of a scratch
//! copy of the library.
//!
//! The exact coverage is `width / 2 + 0.5 - distance` (a disc: `radius + 0.5 -
//! distance`), limited to 0..=1, in `f64`.

#![cfg(all(feature = "line", feature = "pie", feature = "anti-aliasing"))]

use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig, Margins};
use embedded_charts::chart::{LineChart, PieChart};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_charts::math::{Math, NumericConversion};
use embedded_charts::render::aa::{draw_aa_ring, fill_aa_circle, AntiAlias};
use embedded_graphics::{
    pixelcolor::{Rgb565, Rgb888},
    prelude::*,
    primitives::Rectangle,
    Pixel,
};

struct Frame<C> {
    size: Size,
    px: Vec<C>,
}

impl<C: RgbColor> Frame<C> {
    fn new(width: u32, height: u32) -> Self {
        Self {
            size: Size::new(width, height),
            px: vec![C::BLACK; (width * height) as usize],
        }
    }

    /// Every position with its colour.
    fn pixels(&self) -> impl Iterator<Item = (Point, C)> + '_ {
        let area = Rectangle::new(Point::zero(), self.size);
        area.points().zip(self.px.iter().copied())
    }
}

impl<C> OriginDimensions for Frame<C> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<C: RgbColor> DrawTarget for Frame<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(&mut self, it: I) -> Result<(), Self::Error> {
        let area = Rectangle::new(Point::zero(), self.size);
        for Pixel(p, c) in it {
            if area.contains(p) {
                self.px[p.y as usize * self.size.width as usize + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

/// The chart of `aa_line_rgb565` in `tests/aa_clipped_targets.rs`, with its
/// viewport at (0, 0): 360x260, margins of 10, width 2, red on black.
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

/// The points on the screen. y runs from 1 to 10.
fn screen() -> Vec<(f64, f64)> {
    let place = |&(x, y): &(f32, f32)| {
        (
            10.0 + f64::from(x) / 7.0 * 339.0,
            249.0 - (f64::from(y) - 1.0) / 9.0 * 239.0,
        )
    };
    LINE_PTS.iter().map(place).collect()
}

fn line_chart() -> Frame<Rgb565> {
    let mut series = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in LINE_PTS {
        series.push(Point2D::new(x, y)).unwrap();
    }
    let chart = LineChart::builder()
        .line_color(Rgb565::RED)
        .line_width(2)
        .anti_alias(Rgb565::BLACK)
        .build()
        .unwrap();
    let config = ChartConfig {
        background_color: None,
        margins: Margins::all(10),
        ..ChartConfig::default()
    };
    let mut frame = Frame::new(360, 260);
    let viewport = Rectangle::new(Point::zero(), frame.size);
    chart.draw(&series, &config, viewport, &mut frame).unwrap();
    frame
}

fn exact_coverage(p: Point) -> f64 {
    let (px, py) = (f64::from(p.x), f64::from(p.y));
    let distance = screen()
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = ((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy);
            let t = t.clamp(0.0, 1.0);
            (a.0 + t * dx - px).hypot(a.1 + t * dy - py)
        })
        .fold(f64::INFINITY, f64::min);
    (1.5 - distance).clamp(0.0, 1.0)
}

/// The library's coverage in its own `f32` arithmetic, but with `root` as the
/// square root.
fn coverage_with(root: fn(f32) -> f32, p: Point) -> f32 {
    let (px, py) = (p.x as f32, p.y as f32);
    let points: Vec<_> = screen().iter().map(|p| (p.0 as f32, p.1 as f32)).collect();
    points
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = ((px - a.0) * dx + (py - a.1) * dy) / (dx * dx + dy * dy);
            let t = t.clamp(0.0, 1.0);
            let (ex, ey) = (a.0 + t * dx - px, a.1 + t * dy - py);
            (1.5 - root(ex * ex + ey * ey)).clamp(0.0, 1.0)
        })
        .fold(0.0, f32::max)
}

/// The square root of `render::aa` before the patch.
fn one_step(x: f32) -> f32 {
    let estimate = f32::from_number(Math::sqrt(x.to_number()));
    if estimate <= f32::EPSILON {
        return 0.0;
    }
    0.5 * (estimate + x / estimate)
}

/// The red of the library's blend: 8 bits, rounded, then `Rgb565`.
fn red(coverage: f64) -> u8 {
    Rgb565::from(Rgb888::new((255.0 * coverage + 0.5) as u8, 0, 0)).r()
}

/// Also says where each wrong pixel comes from: the square root, if one Newton
/// step gives the drawn colour and an exact root the right one.
#[test]
fn line_has_the_exact_colours() {
    let frame = line_chart();
    let (mut wrong, mut root, mut rounding) = (0, 0, 0);
    for (p, c) in frame.pixels() {
        let exact = exact_coverage(p);
        let one_step = coverage_with(one_step, p);
        let exact_root = coverage_with(f32::sqrt, p);
        // Rounding alone, in any pixel of the chart.
        rounding += u32::from(red(exact_root.into()) != red(exact));
        if c.r() != red(exact) {
            wrong += 1;
            let caused = c.r() == red(one_step.into()) && red(exact_root.into()) == red(exact);
            root += u32::from(caused);
            println!(
                "wrong ({}, {}): red {} for {}, 255 * coverage {:.4}; one step {:.4}, exact root {:.4}{}",
                p.x,
                p.y,
                c.r(),
                red(exact),
                255.0 * exact,
                255.0 * one_step,
                255.0 * exact_root,
                if caused { ": square root" } else { "" }
            );
        }
    }
    println!("line: {wrong} wrong pixels, {root} from the square root; rounding alone: {rounding}");
    assert_eq!(wrong, 0);
}

/// The largest error in steps of 255, and the number of pixels more than one
/// step off, of a white disc or ring on black.
fn round_error(frame: &Frame<Rgb888>, center: i32, radius: f64, inner: f64) -> (i32, u32) {
    let (mut largest, mut wrong) = (0, 0);
    for (p, c) in frame.pixels() {
        let distance = f64::from(p.x - center).hypot(f64::from(p.y - center));
        let mut coverage = (radius + 0.5 - distance).clamp(0.0, 1.0);
        if inner > 0.0 {
            coverage = coverage.min((distance - inner + 0.5).clamp(0.0, 1.0));
        }
        let off = (i32::from(c.r()) - (255.0 * coverage + 0.5) as i32).abs();
        largest = largest.max(off);
        wrong += u32::from(off > 1);
    }
    (largest, wrong)
}

#[test]
fn discs_and_rings_have_the_exact_colours() {
    let aa = AntiAlias::over(Rgb888::BLACK);
    let mut good = true;
    for radius in [3, 5, 20, 45, 90] {
        for inner in [0, radius / 2] {
            let center = radius + 2;
            let side = 2 * center as u32 + 1;
            let mut frame = Frame::new(side, side);
            let (at, r) = ((center as f32, center as f32), radius as f32);
            if inner == 0 {
                fill_aa_circle(at, r, Rgb888::WHITE, &aa, &mut frame).unwrap();
            } else {
                draw_aa_ring(at, r, inner as f32, Rgb888::WHITE, &aa, &mut frame).unwrap();
            }
            let (largest, wrong) = round_error(&frame, center, radius.into(), inner.into());
            println!("disc {radius} hole {inner}: up to {largest} of 255 off, {wrong} pixels by more than 1");
            good &= largest <= 1;
        }
    }
    assert!(good);
}

/// A pie has its own renderer. With one slice only its outline is blended.
#[test]
fn pie_has_the_exact_colours() {
    let mut good = true;
    for radius in [5, 20, 45, 90] {
        let center = radius + 2;
        let side = 2 * center as u32 + 1;
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        series.push(Point2D::new(0.0, 1.0)).unwrap();
        let chart = PieChart::builder()
            .center(Point::new(center, center))
            .radius(radius as u32)
            .colors(&[Rgb888::WHITE])
            .anti_alias(Rgb888::BLACK)
            .build()
            .unwrap();
        let config = ChartConfig {
            background_color: None,
            margins: Margins::all(0),
            ..ChartConfig::default()
        };
        let mut frame = Frame::new(side, side);
        let viewport = Rectangle::new(Point::zero(), frame.size);
        chart.draw(&series, &config, viewport, &mut frame).unwrap();
        assert!(frame.px.contains(&Rgb888::WHITE));
        let (largest, wrong) = round_error(&frame, center, radius.into(), 0.0);
        println!("pie {radius}: up to {largest} of 255 off, {wrong} pixels by more than 1");
        good &= largest <= 1;
    }
    assert!(good);
}
