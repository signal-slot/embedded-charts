//! `ScatterChart` connection lines on a small or clipped draw target: a
//! segment that crosses the target is drawn however far away its ends are.
//!
//! Every picture drawn through a clip is compared with the full picture, so
//! the tests hold for every math backend.
#![cfg(feature = "scatter")]

use embedded_charts::chart::traits::{Chart, Margins};
use embedded_charts::chart::{ConnectionStyle, LinePattern, ScatterChart};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    draw_target::{DrawTarget, DrawTargetExt},
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
    Pixel,
};

const N: usize = 100;
const LINE: Rgb565 = Rgb565::GREEN;
const WIDTHS: [u32; 3] = [1, 2, 8];
const PATTERNS: [LinePattern; 3] = [LinePattern::Solid, LinePattern::Dashed, LinePattern::Dotted];

/// A point with no place: it breaks the line.
const BREAK: (f32, f32) = (f32::NAN, f32::NAN);

struct Fb {
    px: [bool; N * N],
    /// Draw calls that reached the target, with or without pixels.
    calls: usize,
}

impl Fb {
    fn new() -> Self {
        Fb {
            px: [false; N * N],
            calls: 0,
        }
    }

    fn pixels(&self) -> impl Iterator<Item = Point> + '_ {
        (0..N * N)
            .filter(move |i| self.px[*i])
            .map(|i| Point::new((i % N) as i32, (i / N) as i32))
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(N as u32, N as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Self::Error> {
        self.calls += 1;
        for Pixel(p, c) in it {
            if c == LINE && p.x >= 0 && p.y >= 0 && (p.x as usize) < N && (p.y as usize) < N {
                self.px[p.y as usize * N + p.x as usize] = true;
            }
        }
        Ok(())
    }
}

/// Draw the connection lines alone: markers of size 0, no margins.
fn draw_into<D>(points: &[(f32, f32)], pattern: LinePattern, width: u32, target: &mut D)
where
    D: DrawTarget<Color = Rgb565>,
{
    let chart = ScatterChart::<Rgb565>::builder()
        .point_size(0)
        .point_color(Rgb565::RED)
        .with_connections(ConnectionStyle {
            color: LINE,
            width,
            pattern,
        })
        .build()
        .unwrap();
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (x, y) in points {
        data.push(Point2D::new(*x, *y)).unwrap();
    }
    let mut config = chart.config().clone();
    config.margins = Margins::all(0);
    config.background_color = None;
    let viewport = Rectangle::new(Point::zero(), Size::new(N as u32, N as u32));
    assert!(chart.draw(&data, &config, viewport, target).is_ok());
}

fn full(points: &[(f32, f32)], pattern: LinePattern, width: u32) -> Fb {
    let mut fb = Fb::new();
    draw_into(points, pattern, width, &mut fb);
    fb
}

fn through_clip(points: &[(f32, f32)], pattern: LinePattern, width: u32, area: Rectangle) -> Fb {
    let mut fb = Fb::new();
    draw_into(points, pattern, width, &mut fb.clipped(&area));
    fb
}

/// The clipped picture is the full one inside `area` and empty outside.
fn check_area(
    points: &[(f32, f32)],
    pattern: LinePattern,
    width: u32,
    whole: &Fb,
    area: Rectangle,
) {
    let clipped = through_clip(points, pattern, width, area);
    let expected = whole.pixels().filter(|p| area.contains(*p));
    assert!(
        clipped.pixels().eq(expected),
        "{pattern:?}, width {width}, area {area:?}, points {points:?}"
    );
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

fn check_all_areas(points: &[(f32, f32)]) {
    let n = N as u32;
    for width in WIDTHS {
        for pattern in PATTERNS {
            let whole = full(points, pattern, width);
            assert!(whole.pixels().next().is_some());
            let check = |area| check_area(points, pattern, width, &whole, area);
            for i in 0..N as i32 {
                // Whole rows and columns, and short strips through the middle.
                check(rect(0, i, n, 1));
                check(rect(i, 0, 1, n));
                check(rect(45, i, 10, 1));
                check(rect(i, 45, 1, 10));
            }
            check(rect(45, 45, 10, 10));
        }
    }
}

#[test]
fn diagonals_in_all_directions() {
    check_all_areas(&[(0.0, 0.0), (99.0, 99.0)]);
    check_all_areas(&[(99.0, 99.0), (0.0, 0.0)]);
    check_all_areas(&[(0.0, 99.0), (99.0, 0.0)]);
    check_all_areas(&[(99.0, 0.0), (0.0, 99.0)]);
}

#[test]
fn horizontal_and_vertical_through_the_middle() {
    check_all_areas(&[(0.0, 50.0), (99.0, 50.0), BREAK, (50.0, 0.0), (50.0, 99.0)]);
}

#[test]
fn zigzag_keeps_the_dash_phase_over_skipped_segments() {
    check_all_areas(&[
        (0.0, 0.0),
        (17.0, 99.0),
        (31.0, 4.0),
        (52.0, 88.0),
        (68.0, 11.0),
        (83.0, 95.0),
        (99.0, 37.0),
    ]);
}

#[test]
fn edge_of_a_wide_stroke() {
    // The points around the breaks only set the data bounds.
    let points = [
        (0.0, 0.0),
        BREAK,
        (99.0, 99.0),
        BREAK,
        (0.0, 50.0),
        (99.0, 50.0),
    ];
    let thin = full(&points, LinePattern::Solid, 1);
    let center = thin.pixels().map(|p| p.y).next().unwrap();
    let whole = full(&points, LinePattern::Solid, 8);
    let top = whole.pixels().map(|p| p.y).min().unwrap();
    let bottom = whole.pixels().map(|p| p.y).max().unwrap();
    assert!(top < center - 1 && bottom > center + 1);
    for row in [top, bottom] {
        let area = rect(45, row, 10, 1);
        assert!(whole.pixels().any(|p| area.contains(p)));
        check_area(&points, LinePattern::Solid, 8, &whole, area);
    }
}

#[test]
fn far_segment_makes_no_draw_calls() {
    // A short segment near the bottom left corner.
    let points = [
        (0.0, 0.0),
        BREAK,
        (99.0, 99.0),
        BREAK,
        (10.0, 10.0),
        (30.0, 20.0),
    ];
    for width in WIDTHS {
        for pattern in PATTERNS {
            let whole = full(&points, pattern, width);
            let far = rect(60, 10, 10, 10);
            assert_eq!(through_clip(&points, pattern, width, far).calls, 0);

            let near = rect(15, 75, 10, 20);
            assert!(whole.pixels().any(|p| near.contains(p)));
            assert!(through_clip(&points, pattern, width, near).calls > 0);
            check_area(&points, pattern, width, &whole, near);
        }
    }
}
