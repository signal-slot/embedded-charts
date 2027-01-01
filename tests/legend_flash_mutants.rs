//! Gaps that a mutation check of the smaller legend code found: `draw_marker`
//! now fills every kind of marker through one call of `fill_rows`.
//!
//! Integer geometry only, so everything holds under every maths backend.

use embedded_charts::{
    error::ChartError,
    legend::{
        types::{MarkerShape, MarkerStyle, StandardLegendEntry},
        LegendEntryType, LegendRenderer, StandardLegendRenderer,
    },
    style::LinePattern,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const MARK: Rgb565 = Rgb565::GREEN;

const SHAPES: [MarkerShape; 6] = [
    MarkerShape::Circle,
    MarkerShape::Square,
    MarkerShape::Triangle,
    MarkerShape::Diamond,
    MarkerShape::Cross,
    MarkerShape::Plus,
];

/// Records every drawing call and can make one of them fail.
#[derive(Default)]
struct Calls {
    count: usize,
    fail_at: Option<usize>,
    /// The solid fills in the marker colour, in the order they were made.
    marker: Vec<Rectangle>,
}

impl Calls {
    fn call(&mut self) -> Result<(), ()> {
        let n = self.count;
        self.count += 1;
        if self.fail_at == Some(n) {
            Err(())
        } else {
            Ok(())
        }
    }
}

impl OriginDimensions for Calls {
    fn size(&self) -> Size {
        Size::new(100, 40)
    }
}

impl DrawTarget for Calls {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, _: I) -> Result<(), ()> {
        self.call()
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), ()> {
        if color == MARK {
            self.marker.push(*area);
        }
        self.call()
    }
}

/// Draws a line entry with a marker and a label.
fn draw(shape: MarkerShape, size: u32, filled: bool, target: &mut Calls) -> Result<(), ChartError> {
    let line = LegendEntryType::Line {
        color: Rgb565::RED,
        width: 1,
        pattern: LinePattern::Solid,
        marker: Some(MarkerStyle::new(shape, MARK, size, filled)),
    };
    let entry = StandardLegendEntry::new("ab", line).unwrap();
    let bounds = Rectangle::new(Point::new(3, 4), Size::new(90, 20));
    StandardLegendRenderer::<Rgb565>::new().render_entry(&entry, bounds, target)
}

/// A target that fails while the marker is drawn gets its error back, and
/// nothing more is sent to it.
#[test]
fn an_error_while_a_marker_is_drawn_is_returned() {
    for shape in SHAPES {
        for filled in [true, false] {
            let mut whole = Calls::default();
            draw(shape, 11, filled, &mut whole).unwrap();
            assert!(!whole.marker.is_empty(), "{shape:?} {filled}");
            for n in 0..whole.count {
                let mut target = Calls {
                    fail_at: Some(n),
                    ..Calls::default()
                };
                let result = draw(shape, 11, filled, &mut target);
                let context = format!("{shape:?} {filled}: call {n} of {}", whole.count);
                assert!(
                    matches!(result, Err(ChartError::RenderingError)),
                    "{context} failed, got {result:?}"
                );
                assert_eq!(target.count, n + 1, "{context}: drawing went on");
            }
        }
    }
}

/// A marker is filled from top to bottom, and the two spans of one row from
/// left to right, as `fill_rows` receives them.
#[test]
fn marker_fills_go_from_top_to_bottom_and_left_to_right() {
    let mut two_spans = [false; 2];
    for shape in SHAPES {
        for filled in [true, false] {
            for size in 1..=16 {
                let mut target = Calls::default();
                draw(shape, size, filled, &mut target).unwrap();
                let at: Vec<(i32, i32)> = target
                    .marker
                    .iter()
                    .map(|r| (r.top_left.y, r.top_left.x))
                    .collect();
                assert!(
                    at.windows(2).all(|w| w[0] < w[1]),
                    "{shape:?} {filled} {size}: {at:?}"
                );
                two_spans[usize::from(filled)] |= at.windows(2).any(|w| w[0].0 == w[1].0);
            }
        }
    }
    // Both filled and outlined markers had rows of two spans.
    assert_eq!(two_spans, [true; 2]);
}
