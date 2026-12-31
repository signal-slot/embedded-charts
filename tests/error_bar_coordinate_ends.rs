//! Error bars at the ends of the `i32` coordinates look as they do anywhere
//! else: what lies outside the viewport is left out, not moved onto its edge.
#![cfg(feature = "error-bars")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

/// Records the fills. Every write is one `fill_solid`.
#[derive(Default)]
struct Fills(Vec<Rectangle>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(60, 60)
    }
}

impl DrawTarget for Fills {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
        &mut self,
        _: I,
    ) -> Result<(), Self::Error> {
        panic!("whiskers and caps are rectangles");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: BinaryColor) -> Result<(), Self::Error> {
        self.0.push(*area);
        Ok(())
    }
}

const BOUNDS: DataBounds<f32, f32> = DataBounds {
    min_x: 0.0,
    max_x: 10.0,
    min_y: 0.0,
    max_y: 10.0,
};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn renderer(line_width: u32, cap: u32, margins: Margins) -> ErrorBarRenderer<BinaryColor> {
    ErrorBarRenderer::builder()
        .color(BinaryColor::On)
        .line_width(line_width)
        .cap_width(cap)
        .margins(margins)
        .build()
}

/// The fills of one point in the bounds 0..10.
fn draw(
    renderer: &ErrorBarRenderer<BinaryColor>,
    (x, y): (f32, f32),
    error: ErrorValue,
    viewport: Rectangle,
) -> Vec<Rectangle> {
    let mut data = ErrorBarData::<1>::new();
    data.push(ErrorPoint::new(Point2D::new(x, y), error))
        .unwrap();
    let mut target = Fills::default();
    renderer
        .draw_with_bounds(&data, viewport, &BOUNDS, &mut target)
        .unwrap();
    target.0
}

const NONE: Margins = Margins {
    top: 0,
    right: 0,
    bottom: 0,
    left: 0,
};

#[test]
fn a_stroke_over_the_first_row_or_column_is_cut() {
    let none = ErrorValue::symmetric(0.0);
    // Two rows, one of them above i32::MIN.
    let fills = draw(
        &renderer(2, 0, NONE),
        (0.0, 10.0),
        none,
        rect(0, i32::MIN, 3, 3),
    );
    assert_eq!(fills, [rect(0, i32::MIN, 1, 1)]);
    // Three columns, one of them left of i32::MIN.
    let error = ErrorValue::symmetric(5.0);
    let fills = draw(
        &renderer(3, 0, NONE),
        (0.0, 5.0),
        error,
        rect(i32::MIN, 0, 3, 3),
    );
    assert_eq!(fills, [rect(i32::MIN, 0, 2, 3)]);
}

#[test]
fn a_cap_or_point_before_the_first_pixel_is_left_out() {
    let viewport = rect(0, i32::MIN, 11, 11);
    let error = ErrorValue::symmetric(100.0);
    let fills = draw(&renderer(1, 3, NONE), (5.0, 5.0), error, viewport);
    assert_eq!(fills, [rect(5, i32::MIN, 1, 11)]);
    let none = ErrorValue::symmetric(0.0);
    let fills = draw(&renderer(1, 0, NONE), (5.0, 20.0), none, viewport);
    assert_eq!(fills, []);
}

#[test]
fn a_point_past_the_last_coordinate_is_left_out() {
    let none = ErrorValue::symmetric(0.0);
    let viewport = rect(i32::MAX - 5, 0, 11, 11);
    // Column i32::MAX + 5; its cap must not reach back to the visible ones.
    assert_eq!(draw(&renderer(1, 3, NONE), (10.0, 5.0), none, viewport), []);
    // The margin alone passes i32::MAX.
    let margins = Margins { left: 11, ..NONE };
    let viewport = rect(i32::MAX - 10, 0, 12, 3);
    assert_eq!(
        draw(&renderer(1, 3, margins), (5.0, 0.0), none, viewport),
        []
    );
}

/// Points in the middle and at both ends of plots longer than 4e9 pixels.
#[test]
fn points_in_a_very_long_plot_are_in_place() {
    let none = ErrorValue::symmetric(0.0);
    let renderer = renderer(1, 0, NONE);
    let low = i64::from(i32::MIN);
    for len in [4_200_000_000, u32::MAX] {
        let last = i64::from(len) - 1;
        // `f32` holds these offsets to 256 pixels.
        for (v, offset) in [(0.0, 0), (5.0, last / 2), (10.0, last)] {
            let slack = if v == 5.0 { 256 } else { 0 };
            let fills = draw(&renderer, (v, 0.0), none, rect(i32::MIN, 0, len, 1));
            assert_eq!(fills.len(), 1, "{v} in {len} columns");
            let x = i64::from(fills[0].top_left.x);
            assert!((x - low - offset).abs() <= slack, "{v} in {len}: {x}");

            let fills = draw(&renderer, (0.0, v), none, rect(0, i32::MIN, 1, len));
            assert_eq!(fills.len(), 1, "{v} in {len} rows");
            let y = i64::from(fills[0].top_left.y);
            assert!(
                (y - low - last + offset).abs() <= slack,
                "{v} in {len}: {y}"
            );
        }
    }
}

/// The part of `r`, moved by `by`, that ends before `i32::MAX`.
fn moved(r: &Rectangle, by: (i64, i64)) -> Option<Rectangle> {
    let span = |at: i32, len: u32, by: i64| {
        let start = i64::from(at) + by;
        let len = (start + i64::from(len)).min(i64::from(i32::MAX)) - start;
        (len > 0).then_some((start as i32, len as u32))
    };
    let (x, width) = span(r.top_left.x, r.size.width, by.0)?;
    let (y, height) = span(r.top_left.y, r.size.height, by.1)?;
    Some(rect(x, y, width, height))
}

/// A chart moved to the first or over the last coordinates makes the same
/// fills, moved, without what lies past the last one.
#[test]
fn a_moved_chart_looks_the_same() {
    let side = 12;
    let places = [i32::MIN, i32::MIN + 2, i32::MAX - 20, i32::MAX - 7];
    let margins = [
        NONE,
        Margins::all(2),
        Margins { left: 9, ..NONE },
        Margins { top: 9, ..NONE },
    ];
    let mut drawn = 0;
    for margins in margins {
        for (line_width, cap) in [(1, 0), (1, 3), (2, 4), (3, 5), (8, 30)] {
            let renderer = renderer(line_width, cap, margins);
            for x in [-1.0, 0.0, 5.0, 10.0, 12.0] {
                for y in [-1.0, 0.0, 5.0, 10.0, 12.0] {
                    for e in [0.0, 3.0, 12.0, f32::INFINITY] {
                        let error = ErrorValue::symmetric(e).with_x(e);
                        let near = draw(&renderer, (x, y), error, rect(0, 0, side, side));
                        for px in places {
                            for py in places {
                                let at = rect(px, py, side, side);
                                let far = draw(&renderer, (x, y), error, at);
                                let by = (i64::from(px), i64::from(py));
                                let want: Vec<_> =
                                    near.iter().filter_map(|r| moved(r, by)).collect();
                                assert_eq!(
                                    far, want,
                                    "({x}, {y}) +- {e}, line {line_width}, cap {cap}, \
                                     {margins:?}, at {at:?}"
                                );
                                drawn += far.len();
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(drawn > 10_000, "only {drawn} fills");
}

/// `to_screen` returns the nearest `i32` for a position beyond them.
#[test]
fn to_screen_stays_within_i32() {
    let renderer = renderer(1, 0, NONE);
    let at = |v: f32, corner: i32| {
        let viewport = rect(corner, corner, 11, 11);
        renderer.to_screen(v, v, viewport, &BOUNDS)
    };
    assert_eq!(at(20.0, i32::MIN), Point::new(i32::MIN + 20, i32::MIN));
    assert_eq!(at(-5.0, i32::MIN), Point::new(i32::MIN, i32::MIN + 15));
    assert_eq!(at(10.0, i32::MAX), Point::new(i32::MAX, i32::MAX));
    // Without a plot area it still answers: here with the corner and the row
    // above it.
    let empty = renderer.to_screen(5.0, 5.0, rect(0, 0, 0, 0), &BOUNDS);
    assert_eq!(empty, Point::new(0, -1));
}

/// A point outside the viewport is left out on each side, also if its whiskers
/// reach inside.
#[test]
fn a_point_beside_the_viewport_is_left_out_with_its_whiskers() {
    let error = ErrorValue::symmetric(6.0).with_x(6.0);
    for point in [(12.0, 5.0), (-2.0, 5.0), (5.0, 12.0), (5.0, -2.0)] {
        let fills = draw(&renderer(1, 3, NONE), point, error, rect(0, 0, 11, 11));
        assert_eq!(fills, [], "{point:?}");
    }
}

/// `f32` rounds the length of this plot up. The point on the upper bound still
/// is on the last pixel, not past it.
#[test]
fn a_point_on_the_upper_bound_of_a_plot_just_over_2_to_the_24_pixels() {
    let none = ErrorValue::symmetric(0.0);
    let renderer = renderer(1, 0, NONE);
    let len = (1 << 24) + 3;
    let last = len as i32 - 1;
    let fills = draw(&renderer, (10.0, 0.0), none, rect(0, 0, len, 1));
    assert_eq!(fills, [rect(last, 0, 1, 1)]);
    let fills = draw(&renderer, (0.0, 10.0), none, rect(0, 0, 1, len));
    assert_eq!(fills, [rect(0, 0, 1, 1)]);
}

/// A whisker cut to one pixel by the viewport is drawn like any line of one
/// pixel: one column wide, with the stroke across it.
#[test]
fn a_whisker_cut_to_one_pixel_is_one_column_wide() {
    let viewport = rect(0, 0, 11, 11);
    let renderer = renderer(3, 0, NONE);
    let up = ErrorValue::asymmetric(0.0, 5.0);
    let fills = draw(&renderer, (5.0, 10.0), up, viewport);
    assert_eq!(fills, [rect(5, 0, 1, 2)]);
    let down = ErrorValue::asymmetric(5.0, 0.0);
    let fills = draw(&renderer, (5.0, 0.0), down, viewport);
    assert_eq!(fills, [rect(5, 9, 1, 2)]);
}
