//! Lines one pixel wide are the pixels of embedded-graphics' styled `Line`, in
//! the same order and in one `draw_iter` call each: segments of the data and
//! columns of the area fill.
#![cfg(feature = "line")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, Margins},
        LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};

const LINE: Rgb565 = Rgb565::RED;
const FILL: Rgb565 = Rgb565::BLUE;

/// Charts draw nothing in a viewport that reaches beyond this coordinate.
const LIMIT: i32 = 1 << 20;

/// Keeps the pixels of every `draw_iter` call; the other drawing methods end up
/// there too.
#[derive(Default)]
struct Calls(Vec<Vec<Pixel<Rgb565>>>);

impl Dimensions for Calls {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(
            Point::new_equal(-2 * LIMIT),
            Size::new_equal(4 * LIMIT as u32),
        )
    }
}

impl DrawTarget for Calls {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0.push(pixels.into_iter().collect());
        Ok(())
    }
}

/// The calls of a chart without margins through `points`.
fn chart_calls(points: &[(f32, f32)], viewport: Rectangle, filled: bool) -> Calls {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let mut builder = LineChart::builder()
        .line_color(LINE)
        .line_width(1)
        .margins(Margins::all(0));
    if filled {
        builder = builder.fill_area(FILL);
    }
    let chart = builder.build().unwrap();
    let mut calls = Calls::default();
    chart
        .draw(&data, chart.config(), viewport, &mut calls)
        .unwrap();
    calls
}

/// Adds the calls of embedded-graphics for the line `a`-`b`.
fn add_styled(calls: &mut Calls, a: Point, b: Point, color: Rgb565) {
    Line::new(a, b)
        .into_styled(PrimitiveStyle::with_stroke(color, 1))
        .draw(calls)
        .unwrap();
}

/// Both diagonals of `viewport`, in both directions.
fn assert_diagonals(viewport: Rectangle) {
    let (left, top) = (viewport.top_left.x, viewport.top_left.y);
    let right = left + viewport.size.width as i32 - 1;
    let bottom = top + viewport.size.height as i32 - 1;
    let at = |(x, y): (f32, f32)| {
        Point::new(
            if x == 0.0 { left } else { right },
            if y == 0.0 { bottom } else { top },
        )
    };
    for (a, b) in [
        ((0.0, 0.0), (1.0, 1.0)),
        ((1.0, 1.0), (0.0, 0.0)),
        ((0.0, 1.0), (1.0, 0.0)),
        ((1.0, 0.0), (0.0, 1.0)),
    ] {
        let mut expected = Calls::default();
        add_styled(&mut expected, at(a), at(b), LINE);
        let drawn = chart_calls(&[a, b], viewport, false);
        assert!(
            drawn.0 == expected.0,
            "{a:?} to {b:?} in {viewport:?}:\n{:?}\ninstead of\n{:?}",
            drawn.0,
            expected.0
        );
    }
}

#[test]
fn segments_are_styled_lines() {
    for width in 1..=40 {
        for height in 1..=40 {
            assert_diagonals(Rectangle::new(Point::new(3, 5), Size::new(width, height)));
        }
    }
}

/// Rising, falling, flat, and flat on the baseline. A unit is 10 pixels in both
/// directions, and 0 to 4 the range of both.
const FILLED: [(f32, f32); 5] = [(0.0, 1.0), (1.0, 4.0), (2.0, 2.0), (3.0, 2.0), (4.0, 0.0)];

fn assert_filled(top_left: Point) {
    let baseline = top_left.y + 40;
    let corners = FILLED.map(|(x, y)| top_left + Point::new(x as i32 * 10, 40 - y as i32 * 10));

    let mut expected = Calls::default();
    for column in 0..=40 {
        let [a, b] = [0, 1].map(|i| corners[(column as usize / 10).min(3) + i]);
        let x = top_left.x + column;
        let top = a.y + ((x - a.x) * (b.y - a.y)).div_euclid(10);
        add_styled(
            &mut expected,
            Point::new(x, top),
            Point::new(x, baseline),
            FILL,
        );
    }
    for ends in corners.windows(2) {
        add_styled(&mut expected, ends[0], ends[1], LINE);
    }
    assert_eq!(expected.0.len(), 41 + 4);

    let drawn = chart_calls(&FILLED, Rectangle::new(top_left, Size::new_equal(41)), true);
    assert_eq!(drawn.0.len(), expected.0.len());
    for (i, (drawn, expected)) in drawn.0.iter().zip(&expected.0).enumerate() {
        assert_eq!(drawn, expected, "call {i} at {top_left:?}");
    }
}

#[test]
fn fill_columns_are_styled_lines() {
    assert_filled(Point::zero());
    assert_filled(Point::new(-20, -25));
}

/// The farthest coordinates a chart draws at, far from the limits of `i32`.
#[test]
fn farthest_viewports() {
    for x in [-LIMIT, LIMIT - 41] {
        for y in [-LIMIT, LIMIT - 41] {
            assert_diagonals(Rectangle::new(Point::new(x, y), Size::new_equal(41)));
            assert_filled(Point::new(x, y));
        }
    }
}

/// Segments and fill columns that reach the limits of `i32` are not drawn.
#[test]
fn nothing_at_the_i32_limits() {
    for start in [i32::MIN, -LIMIT - 1, LIMIT - 40, i32::MAX - 40, i32::MAX] {
        for top_left in [
            Point::new(start, 0),
            Point::new(0, start),
            Point::new_equal(start),
        ] {
            let viewport = Rectangle::new(top_left, Size::new_equal(41));
            let calls = chart_calls(&FILLED, viewport, true);
            assert!(calls.0.is_empty(), "{viewport:?}");
        }
    }
    let everything = Rectangle::new(Point::new_equal(i32::MIN), Size::new_equal(u32::MAX));
    assert!(chart_calls(&FILLED, everything, true).0.is_empty());
}

/// The longest segment and fill column have 2^13 steps; longer ones are left
/// out.
#[test]
fn longest_segments() {
    const LONGEST: u32 = 1 << 13;
    for size in [Size::new(LONGEST + 1, 1), Size::new(1, LONGEST + 1)] {
        assert_diagonals(Rectangle::new(Point::zero(), size));
        let longer = Rectangle::new(Point::zero(), size + size - Size::new_equal(1));
        let calls = chart_calls(&[(0.0, 0.0), (1.0, 1.0)], longer, false);
        assert!(calls.0.is_empty(), "{longer:?}");
    }

    // A falling line, so that its first column has the full height.
    for (height, drawn) in [(LONGEST + 1, true), (LONGEST + 2, false)] {
        let viewport = Rectangle::new(Point::zero(), Size::new(2, height));
        let calls = chart_calls(&[(0.0, 1.0), (1.0, 0.0)], viewport, true);
        let mut expected = Calls::default();
        add_styled(
            &mut expected,
            Point::zero(),
            Point::new(0, height as i32 - 1),
            FILL,
        );
        assert_eq!(calls.0.first() == expected.0.first(), drawn, "{height}");
    }
}
