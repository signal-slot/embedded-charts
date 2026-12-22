//! Whiskers and caps of error bars stay inside the viewport with their whole
//! stroke, and keep every pixel they have inside it.
#![cfg(feature = "error-bars")]

use std::collections::BTreeSet;

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_graphics::{
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};

const WIDTHS: [u32; 4] = [1, 2, 3, 8];
/// Cap length; the caps reach `BEFORE` pixels left of or above the whisker and
/// `AFTER` pixels to the other side.
const CAP: u32 = 6;
const BEFORE: i32 = 3;
const AFTER: i32 = 2;

/// Records fills without clipping them, so that pixels outside the viewport
/// are seen.
#[derive(Default)]
struct Recorder {
    fills: Vec<Rectangle>,
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new(-1000, -1000), Size::new(2000, 2000))
    }
}

impl DrawTarget for Recorder {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        panic!("every line of an error bar is one fill");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: BinaryColor) -> Result<(), Self::Error> {
        self.fills.push(*area);
        Ok(())
    }
}

/// 21×21 pixels, `x` and `y` in 20..=40.
fn viewport() -> Rectangle {
    Rectangle::new(Point::new(20, 20), Size::new(21, 21))
}

/// Over `viewport`, the value `v` is at pixel `20 + 2v` in x and `40 - 2v` in y.
fn bounds() -> DataBounds<f32, f32> {
    DataBounds {
        min_x: 0.0,
        max_x: 10.0,
        min_y: 0.0,
        max_y: 10.0,
    }
}

fn draw(width: u32, viewport: Rectangle, x: f32, y: f32, error: ErrorValue) -> Vec<Rectangle> {
    let renderer = ErrorBarRenderer::builder()
        .color(BinaryColor::On)
        .line_width(width)
        .cap_width(CAP)
        .margins(Margins::all(0))
        .build();
    let mut data = ErrorBarData::<1>::new();
    data.push(ErrorPoint::new(Point2D::new(x, y), error))
        .unwrap();
    let mut target = Recorder::default();
    renderer
        .draw_with_bounds(&data, viewport, &bounds(), &mut target)
        .unwrap();
    target.fills
}

fn pixels(rects: &[Rectangle]) -> BTreeSet<(i32, i32)> {
    rects
        .iter()
        .flat_map(|r| r.points())
        .map(|p| (p.x, p.y))
        .collect()
}

/// Start and end of a line.
type Segment = ((i32, i32), (i32, i32));

/// The pixels of the styled `Line`s that lie inside `viewport()`.
fn expected(width: u32, lines: &[Segment]) -> BTreeSet<(i32, i32)> {
    let style = PrimitiveStyle::with_stroke(BinaryColor::On, width);
    lines
        .iter()
        .flat_map(|&((ax, ay), (bx, by))| {
            Line::new(Point::new(ax, ay), Point::new(bx, by))
                .into_styled(style)
                .pixels()
        })
        .filter(|Pixel(p, _)| viewport().contains(*p))
        .map(|Pixel(p, _)| (p.x, p.y))
        .collect()
}

fn check(x: f32, y: f32, error: ErrorValue, lines: &[Segment]) {
    for width in WIDTHS {
        let fills = draw(width, viewport(), x, y, error);
        for r in &fills {
            assert_eq!(
                r.intersection(&viewport()),
                *r,
                "width {width}, point ({x}, {y}): fill leaves the viewport"
            );
        }
        assert_eq!(fills.len(), lines.len(), "width {width}, point ({x}, {y})");
        assert_eq!(
            pixels(&fills),
            expected(width, lines),
            "width {width}, point ({x}, {y})"
        );
    }
}

/// Screen position of a value pair.
fn at(x: f32, y: f32) -> (i32, i32) {
    (20 + (2.0 * x) as i32, 40 - (2.0 * y) as i32)
}

/// Lines of a y error bar of 2 units (4 pixels) each way, ends clamped to the
/// viewport and a clipped end without cap.
fn y_lines(x: f32, y: f32) -> Vec<Segment> {
    let (cx, cy) = at(x, y);
    let (top, bottom) = (cy - 4, cy + 4);
    let mut lines = vec![((cx, top.max(20)), (cx, bottom.min(40)))];
    for end in [top, bottom] {
        if (20..=40).contains(&end) {
            lines.push((((cx - BEFORE).max(20), end), ((cx + AFTER).min(40), end)));
        }
    }
    lines
}

/// The same for an x error bar.
fn x_lines(x: f32, y: f32) -> Vec<Segment> {
    let (cx, cy) = at(x, y);
    let (left, right) = (cx - 4, cx + 4);
    let mut lines = vec![((left.max(20), cy), (right.min(40), cy))];
    for end in [left, right] {
        if (20..=40).contains(&end) {
            lines.push(((end, (cy - BEFORE).max(20)), (end, (cy + AFTER).min(40))));
        }
    }
    lines
}

/// Interior, the four edges and the four corners.
const PLACES: [f32; 3] = [0.0, 5.0, 10.0];

#[test]
fn y_errors_and_caps() {
    for x in PLACES {
        for y in PLACES {
            check(x, y, ErrorValue::symmetric(2.0), &y_lines(x, y));
        }
    }
}

#[test]
fn x_errors_and_caps() {
    for x in PLACES {
        for y in PLACES {
            // The y whisker of zero length and its two caps are drawn too.
            let (cx, cy) = at(x, y);
            let cap = (((cx - BEFORE).max(20), cy), ((cx + AFTER).min(40), cy));
            let mut lines = vec![((cx, cy), (cx, cy)), cap, cap];
            lines.extend(x_lines(x, y));
            check(x, y, ErrorValue::symmetric(0.0).with_x(2.0), &lines);
        }
    }
}

/// Caps lying exactly on an edge lose the half of their stroke outside it.
#[test]
fn caps_on_the_edges() {
    let e = ErrorValue::symmetric(5.0).with_x(5.0);
    let lines = [
        ((30, 20), (30, 40)),
        ((27, 20), (32, 20)),
        ((27, 40), (32, 40)),
        ((20, 30), (40, 30)),
        ((20, 27), (20, 32)),
        ((40, 27), (40, 32)),
    ];
    check(5.0, 5.0, e, &lines);
}

#[test]
fn viewport_without_area_stays_empty() {
    for size in [Size::new(0, 0), Size::new(0, 21), Size::new(21, 0)] {
        for corner in [Point::zero(), Point::new(i32::MIN, i32::MIN)] {
            let vp = Rectangle::new(corner, size);
            for width in WIDTHS {
                let e = ErrorValue::symmetric(2.0).with_x(2.0);
                assert_eq!(draw(width, vp, 5.0, 5.0, e), [], "{vp:?}");
            }
        }
    }
}

#[test]
fn viewports_at_the_i32_limits() {
    let near_max = i32::MAX - 20;
    for corner in [
        Point::new(i32::MIN, i32::MIN),
        Point::new(near_max, near_max),
        Point::new(i32::MIN, near_max),
        Point::new(near_max, i32::MIN),
    ] {
        // The second size reaches past `i32::MAX` from the upper corner.
        for side in [21u32, 41] {
            let vp = Rectangle::new(corner, Size::new(side, side));
            let inside = |start: i32, len: u32, v0: i32| {
                let end = start as i64 + len as i64;
                let limit = (v0 as i64 + side as i64).min(i32::MAX as i64 + 1);
                start >= v0 && end <= limit
            };
            for width in WIDTHS {
                for place in PLACES {
                    let e = ErrorValue::symmetric(20.0).with_x(20.0);
                    let fills = draw(width, vp, place, place, e);
                    for r in fills {
                        assert!(
                            inside(r.top_left.x, r.size.width, corner.x)
                                && inside(r.top_left.y, r.size.height, corner.y),
                            "width {width}: {r:?} leaves {vp:?}"
                        );
                    }
                }
            }
        }
    }
}
