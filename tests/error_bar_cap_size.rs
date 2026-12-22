//! `cap_width` is the exact length of a cap in pixels.
#![cfg(feature = "error-bars")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

/// Records every fill; error bars draw nothing else.
#[derive(Default)]
struct Recorder {
    fills: Vec<Rectangle>,
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new(-100, -100), Size::new(300, 300))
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

/// Over the 41×41 viewport the value `v` is at column `v` and row `40 - v`.
fn bounds() -> DataBounds<f32, f32> {
    DataBounds {
        min_x: 0.0,
        max_x: 40.0,
        min_y: 0.0,
        max_y: 40.0,
    }
}

/// One point with errors of 10 in every direction.
fn draw(cap: u32, line_width: u32, x: f32, y: f32) -> Vec<Rectangle> {
    let renderer = ErrorBarRenderer::builder()
        .color(BinaryColor::On)
        .line_width(line_width)
        .cap_width(cap)
        .margins(Margins::all(0))
        .build();
    let mut data = ErrorBarData::<1>::new();
    let error = ErrorValue::symmetric(10.0).with_x(10.0);
    data.push(ErrorPoint::new(Point2D::new(x, y), error))
        .unwrap();
    let viewport = Rectangle::new(Point::zero(), Size::new(41, 41));
    let mut target = Recorder::default();
    renderer
        .draw_with_bounds(&data, viewport, &bounds(), &mut target)
        .unwrap();
    target.fills
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// The point (20, 20): its whiskers end at columns and rows 10 and 30. The
/// fills are y whisker, top cap, bottom cap, x whisker, left cap, right cap.
/// The extra pixel of an even cap is on the left or above.
#[test]
fn caps_are_exactly_as_long_as_asked() {
    for line_width in [1, 2, 3] {
        // A thick stroke as `embedded-graphics` places it for these directions.
        let above = (line_width / 2) as i32;
        let left = ((line_width - 1) / 2) as i32;
        for cap in 1..=9u32 {
            let start = 20 - (cap / 2) as i32;
            let fills = draw(cap, line_width, 20.0, 20.0);
            assert_eq!(fills.len(), 6, "cap {cap}");
            for (i, end) in [(1, 10), (2, 30)] {
                let want = rect(start, end - above, cap, line_width);
                assert_eq!(fills[i], want, "horizontal cap {cap}, line {line_width}");
            }
            for (i, end) in [(4, 10), (5, 30)] {
                let want = rect(end - left, start, line_width, cap);
                assert_eq!(fills[i], want, "vertical cap {cap}, line {line_width}");
            }
        }
    }
}

#[test]
fn cap_widths_zero_one_and_two() {
    // 0: the two whiskers only.
    let whiskers = [rect(20, 10, 1, 21), rect(10, 20, 21, 1)];
    assert_eq!(draw(0, 1, 20.0, 20.0), whiskers);
    // 1: the pixel at each whisker end.
    let fills = draw(1, 1, 20.0, 20.0);
    let caps = [fills[1], fills[2], fills[4], fills[5]];
    let ends = [(20, 10), (20, 30), (10, 20), (30, 20)];
    assert_eq!(caps, ends.map(|(x, y)| rect(x, y, 1, 1)));
    // 2: that pixel and the one left of it or above it.
    let fills = draw(2, 1, 20.0, 20.0);
    let caps = [fills[1], fills[2], fills[4], fills[5]];
    assert_eq!(
        caps,
        [
            rect(19, 10, 2, 1),
            rect(19, 30, 2, 1),
            rect(10, 19, 1, 2),
            rect(30, 19, 1, 2),
        ]
    );
}

/// A cap over a viewport edge keeps the pixels it has inside.
#[test]
fn caps_are_cut_at_the_viewport_edges() {
    // Whiskers past the edges have no cap, so two caps are left per direction.
    // Left and bottom edge: the point (0, 0).
    let fills = draw(4, 1, 0.0, 0.0);
    assert_eq!(fills[1], rect(0, 30, 2, 1));
    assert_eq!(fills[3], rect(10, 38, 1, 3));
    // Right and top edge: the point (40, 40).
    let fills = draw(4, 1, 40.0, 40.0);
    assert_eq!(fills[1], rect(38, 10, 3, 1));
    assert_eq!(fills[3], rect(30, 0, 1, 2));
}

#[test]
fn huge_caps_span_the_viewport() {
    for cap in [1000, 1001, u32::MAX - 1, u32::MAX] {
        let fills = draw(cap, 1, 20.0, 20.0);
        assert_eq!(fills[1], rect(0, 10, 41, 1), "cap {cap}");
        assert_eq!(fills[4], rect(10, 0, 1, 41), "cap {cap}");
    }
}
