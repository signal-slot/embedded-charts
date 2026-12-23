//! The line symbol of a legend entry stays inside its bounds, however narrow or
//! flat they are. Integer geometry only, so this holds under every math backend.

use embedded_charts::legend::{DefaultLegendEntry, LegendEntry, LegendEntryType, SymbolStyle};
use embedded_charts::style::LinePattern;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const PATTERNS: [LinePattern; 5] = [
    LinePattern::Solid,
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
    LinePattern::Custom,
];
const CORNERS: [(i32, i32); 5] = [(100, 100), (-100, -100), (-3, 7), (7, -3), (0, 0)];

/// Records every draw call as the rectangle it fills.
#[derive(Default)]
struct Calls(Vec<Rectangle>);

impl Dimensions for Calls {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(
            Point::new(i32::MIN / 2, i32::MIN / 2),
            Size::new_equal(1 << 31),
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
        for Pixel(point, _) in pixels {
            self.0.push(Rectangle::new(point, Size::new(1, 1)));
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        self.0.push(*area);
        Ok(())
    }
}

fn draw(bounds: Rectangle, pattern: LinePattern) -> Vec<Rectangle> {
    let entry = DefaultLegendEntry::new(
        "x",
        LegendEntryType::Line {
            color: Rgb565::RED,
            width: 1,
            pattern,
            marker: None,
        },
    )
    .unwrap();
    let mut calls = Calls::default();
    entry
        .render_symbol(bounds, &SymbolStyle::default(), &mut calls)
        .unwrap();
    calls.0
}

/// Panics unless every filled pixel lies in `bounds` (checked in `i64`).
fn assert_contained(bounds: Rectangle, pattern: LinePattern) {
    let end = |start: i32, len: u32| i64::from(start) + i64::from(len);
    for area in draw(bounds, pattern) {
        let (p, s) = (area.top_left, area.size);
        assert!(
            s.width > 0
                && s.height > 0
                && p.x >= bounds.top_left.x
                && p.y >= bounds.top_left.y
                && end(p.x, s.width) <= end(bounds.top_left.x, bounds.size.width)
                && end(p.y, s.height) <= end(bounds.top_left.y, bounds.size.height),
            "{pattern:?} in {bounds:?} drew {area:?}"
        );
    }
}

#[test]
fn every_line_pixel_is_inside_the_bounds() {
    for (x, y) in CORNERS {
        for width in 0..=24 {
            for height in 0..=20 {
                let bounds = Rectangle::new(Point::new(x, y), Size::new(width, height));
                for pattern in PATTERNS {
                    assert_contained(bounds, pattern);
                }
            }
        }
    }
}

#[test]
fn bounds_without_area_draw_nothing() {
    for (x, y) in CORNERS {
        for other in 0..=24 {
            for size in [Size::new(0, other), Size::new(other, 0)] {
                for pattern in PATTERNS {
                    let drawn = draw(Rectangle::new(Point::new(x, y), size), pattern);
                    assert_eq!(drawn, [], "{pattern:?} at ({x}, {y}), {size:?}");
                }
            }
        }
    }
}

#[test]
fn a_narrow_line_still_shows() {
    for width in 1..=2 {
        let bounds = Rectangle::new(Point::new(100, 100), Size::new(width, 10));
        let line = Rectangle::new(Point::new(100, 105), Size::new(width, 1));
        assert_eq!(draw(bounds, LinePattern::Solid), [line], "width {width}");
    }
}

/// `(first column, length)` of each draw call for widths 3 to 8, relative to
/// the left edge, as drawn before narrow bounds were handled.
#[test]
fn widths_from_three_keep_their_columns() {
    type Spans = &'static [(i32, u32)];
    let solid: [Spans; 6] = [
        &[(1, 2)],
        &[(2, 1)],
        &[(2, 2)],
        &[(2, 3)],
        &[(2, 4)],
        &[(2, 5)],
    ];
    let dashed: [Spans; 6] = [
        &[(1, 2)],
        &[(2, 1)],
        &[(2, 2)],
        &[(2, 3)],
        &[(2, 4)],
        &[(2, 4)],
    ];
    let dotted: [Spans; 6] = [
        &[(1, 1)],
        &[(2, 1)],
        &[(2, 1)],
        &[(2, 1)],
        &[(2, 1), (5, 1)],
        &[(2, 1), (5, 1)],
    ];
    let table = [
        (LinePattern::Solid, solid),
        (LinePattern::Dashed, dashed),
        (LinePattern::Dotted, dotted),
        (LinePattern::DashDot, dashed),
        (LinePattern::Custom, solid),
    ];

    for (x, y) in CORNERS {
        for height in 1..=20 {
            for (pattern, widths) in table {
                for (width, spans) in (3..).zip(widths) {
                    let bounds = Rectangle::new(Point::new(x, y), Size::new(width, height));
                    let row = y + height as i32 / 2;
                    let expected: Vec<Rectangle> = spans
                        .iter()
                        .map(|&(at, len)| {
                            Rectangle::new(Point::new(x + at, row), Size::new(len, 1))
                        })
                        .collect();
                    assert_eq!(draw(bounds, pattern), expected, "{pattern:?} in {bounds:?}");
                }
            }
        }
    }
}

#[test]
fn extreme_corners_stay_inside() {
    for x in [i32::MIN, i32::MIN + 1, i32::MAX - 2, i32::MAX] {
        for y in [i32::MIN, i32::MAX] {
            for width in [0, 1, 2, 3, 10, u32::MAX] {
                for height in [0, 1, 10, u32::MAX] {
                    let bounds = Rectangle::new(Point::new(x, y), Size::new(width, height));
                    for pattern in PATTERNS {
                        assert_contained(bounds, pattern);
                    }
                }
            }
        }
    }
}
