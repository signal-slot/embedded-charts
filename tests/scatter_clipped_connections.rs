//! Connection lines on a clipped target: the pixels inside the clipped area are
//! those of the full picture, however far away the ends of a segment are.
//!
//! Everything compared here is placed with `f32` and integer arithmetic only,
//! so the tests hold for every math backend.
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

struct Fb {
    px: [bool; N * N],
    /// Calls of any of the drawing methods
    calls: usize,
}

impl Fb {
    fn new() -> Self {
        Self {
            px: [false; N * N],
            calls: 0,
        }
    }

    fn at(&self, x: i32, y: i32) -> bool {
        self.px[y as usize * N + x as usize]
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

/// The connection lines alone: markers of size 0, no axes, no margins. The
/// data is scaled to its own bounds.
fn draw_on<D>(points: &[(f32, f32)], pattern: LinePattern, width: u32, target: &mut D)
where
    D: DrawTarget<Color = Rgb565>,
{
    let chart = ScatterChart::<Rgb565>::builder()
        .point_size(0)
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

fn area(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn draw_full(points: &[(f32, f32)], pattern: LinePattern, width: u32) -> Fb {
    let mut fb = Fb::new();
    draw_on(points, pattern, width, &mut fb);
    fb
}

/// Draw to the clipped area and require the pixels of the full picture there.
fn assert_clip(full: &Fb, points: &[(f32, f32)], pattern: LinePattern, width: u32, at: Rectangle) {
    let mut fb = Fb::new();
    draw_on(points, pattern, width, &mut fb.clipped(&at));
    for y in 0..N as i32 {
        for x in 0..N as i32 {
            let expected = full.at(x, y) && at.contains(Point::new(x, y));
            assert_eq!(
                fb.at(x, y),
                expected,
                "pixel ({x},{y}), clip {at:?}, {pattern:?} width {width}, {points:?}"
            );
        }
    }
}

/// Every one-row and one-column strip, short strips and a small rectangle in
/// the middle of the display.
fn assert_clips(points: &[(f32, f32)]) {
    for width in WIDTHS {
        for pattern in PATTERNS {
            let full = draw_full(points, pattern, width);
            assert!(full.px.contains(&true));
            let check = |at| assert_clip(&full, points, pattern, width, at);
            for i in 0..N as i32 {
                check(area(0, i, N as u32, 1));
                check(area(i, 0, 1, N as u32));
                check(area(45, i, 10, 1));
                check(area(i, 45, 1, 10));
            }
            check(area(45, 45, 10, 10));
        }
    }
}

#[test]
fn diagonal_down_right() {
    assert_clips(&[(0.0, 99.0), (99.0, 0.0)]);
}

#[test]
fn diagonal_up_right() {
    assert_clips(&[(0.0, 0.0), (99.0, 99.0)]);
}

#[test]
fn diagonal_up_left() {
    assert_clips(&[(99.0, 0.0), (0.0, 99.0)]);
}

#[test]
fn diagonal_down_left() {
    assert_clips(&[(99.0, 99.0), (0.0, 0.0)]);
}

/// A horizontal and a vertical segment through the middle; the corner points
/// only set the data bounds, NaN breaks the line.
#[test]
fn straight_segments() {
    const BREAK: (f32, f32) = (f32::NAN, 0.0);
    assert_clips(&[
        (0.0, 0.0),
        BREAK,
        (99.0, 99.0),
        BREAK,
        (0.0, 50.0),
        (99.0, 50.0),
        BREAK,
        (50.0, 0.0),
        (50.0, 99.0),
    ]);
}

/// Several segments: the dash phase carries over segments that the clipped
/// area does not touch.
#[test]
fn zigzag_keeps_the_dash_phase() {
    assert_clips(&[
        (0.0, 0.0),
        (7.0, 99.0),
        (31.0, 3.0),
        (99.0, 64.0),
        (2.0, 71.0),
        (88.0, 99.0),
    ]);
}

#[test]
fn strip_touched_only_by_the_edge_of_a_thick_stroke() {
    let points = [(0.0, 0.0), (99.0, 99.0), (f32::NAN, 0.0), (0.0, 50.0)];
    let mut points = points.to_vec();
    points.push((99.0, 50.0));
    let thin = draw_full(&points, LinePattern::Solid, 1);
    let thick = draw_full(&points, LinePattern::Solid, 8);
    let centre = (0..N as i32).find(|y| thin.at(90, *y)).unwrap();
    let rows = (centre - 8..=centre + 8).filter(|y| thick.at(90, *y));
    let (top, bottom) = (rows.clone().min().unwrap(), rows.max().unwrap());
    assert!(top < centre && bottom > centre);
    for row in [top, bottom] {
        let at = area(85, row, 10, 1);
        assert!(!at.contains(Point::new(90, centre)));
        for pattern in PATTERNS {
            let full = draw_full(&points, pattern, 8);
            assert_clip(&full, &points, pattern, 8, at);
        }
    }
}

#[test]
fn far_segment_causes_no_draw_call() {
    // Along the bottom edge; the other point only sets the data bounds.
    let points = [(0.0, 99.0), (f32::NAN, 0.0), (0.0, 0.0), (99.0, 0.0)];
    for width in WIDTHS {
        for pattern in PATTERNS {
            let mut fb = Fb::new();
            draw_on(
                &points,
                pattern,
                width,
                &mut fb.clipped(&area(40, 40, 10, 10)),
            );
            assert_eq!(fb.calls, 0, "{pattern:?} width {width}");
            // The same segment is drawn when the area reaches it.
            draw_on(
                &points,
                pattern,
                width,
                &mut fb.clipped(&area(40, 90, 10, 10)),
            );
            assert_ne!(fb.calls, 0, "{pattern:?} width {width}");
        }
    }
}
