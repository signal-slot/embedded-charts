//! Dashed and dotted grid lines: cases that a mutation survey of
//! `src/grid/traits.rs` found without a test. The expected values are worked
//! out from the pattern: dashes of 8 pixels every 12, dots every 6, and for
//! dash-dot a dash of 8 and a dot 11 pixels after its start, every 16.
//!
//! Run per maths backend with
//! `cargo test --no-default-features --features <backend> --test grid_pattern_mutants`.

use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};
use std::collections::BTreeSet;

/// A display with any corner. Keeps its lit pixels and counts the fills, also
/// those outside.
struct Window {
    area: Rectangle,
    lit: BTreeSet<(i32, i32)>,
    fills: usize,
}

impl Window {
    fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            area: Rectangle::new(Point::new(x, y), Size::new(width, height)),
            lit: BTreeSet::new(),
            fills: 0,
        }
    }

    /// Draws a line of one pixel width on this display.
    fn line(&mut self, (from, to): ((i32, i32), (i32, i32)), pattern: LinePattern) {
        let style = LineStyle::solid(BinaryColor::On).pattern(pattern);
        DefaultGridRenderer
            .draw_grid_line(from.into(), to.into(), &style, self)
            .unwrap();
    }
}

impl Dimensions for Window {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Window {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, _) in pixels {
            if self.area.contains(p) {
                self.lit.insert((p.x, p.y));
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _: BinaryColor) -> Result<(), Self::Error> {
        self.fills += 1;
        for p in area.intersection(&self.area).points() {
            self.lit.insert((p.x, p.y));
        }
        Ok(())
    }
}

fn swap((x, y): (i32, i32)) -> (i32, i32) {
    (y, x)
}

/// The ends are 2^31 pixels apart, one more than an `i32` holds. The line still
/// runs towards its end. It sinks 8 pixels over its whole length, so near the
/// start it stays on its first row.
#[test]
fn a_sloping_line_of_2_to_the_31_pixels_runs_towards_its_end() {
    const START: i32 = -(1 << 30);
    let line = ((START, 9), (1 << 30, 17));
    let expected: BTreeSet<_> = (0..60)
        .filter(|at| at % 12 <= 8)
        .map(|at| (START + at, 9))
        .collect();

    let mut target = Window::new(START - 30, 0, 90, 20);
    target.line(line, LinePattern::Dashed);
    assert_eq!(target.lit, expected);

    let mut target = Window::new(0, START - 30, 20, 90);
    let line = (swap(line.0), swap(line.1));
    target.line(line, LinePattern::Dashed);
    assert_eq!(target.lit, expected.into_iter().map(swap).collect());
}

/// Distances from the start of a line are rounded to the 24 bits of an `f32`,
/// which between 2^25 and 2^27 pixels are multiples of 4 and of 8.
///
/// This line has 134_989_202 pixels, rounded to 134_989_200. The display ends
/// at its middle. The dot of period 4_218_412 is at 16 * 4_218_412 + 11 =
/// 67_494_603, rounded to 67_494_600, the last pixel of the display. A dot
/// covers its centre and the pixels before and above it. The line itself is
/// one pixel wide, so the pixels beside it belong to the dot.
#[test]
fn a_dot_rounded_onto_the_last_pixel_of_the_display_is_seen() {
    const LAST: i32 = 67_494_600;
    let line = ((0, 10), (134_989_202, 10));

    let mut target = Window::new(LAST - 39, 0, 40, 20);
    target.line(line, LinePattern::DashDot);
    assert!(target.lit.contains(&(LAST, 9)), "{:?}", target.lit);
    assert!(target.lit.contains(&(LAST - 1, 9)), "{:?}", target.lit);

    let mut target = Window::new(0, LAST - 39, 20, 40);
    let line = (swap(line.0), swap(line.1));
    target.line(line, LinePattern::DashDot);
    assert!(target.lit.contains(&(9, LAST)), "{:?}", target.lit);
    assert!(target.lit.contains(&(9, LAST - 1)), "{:?}", target.lit);
}

/// A dotted line has a dot every 6 pixels from its start on, and none after its
/// end. The components 1024 and 2048 are 32 after some halvings, the most that
/// the backends without `f32` square: halving once more loses a bit of the
/// length, and with it the last dot of these lines, which is less than 0.1
/// pixels before the end.
#[test]
fn a_dotted_line_has_its_last_dot_in_every_direction() {
    // 1074.04 = 179 * 6 + 0.04 and 2136.06 = 356 * 6 + 0.06 pixels.
    for (long, short, dots) in [(1024, 324, 180), (2048, 607, 357)] {
        for (dx, dy) in [(long, short), (-long, short), (long, -short)] {
            for to in [(dx, dy), (dy, dx)] {
                let mut target = Window::new(-3000, -3000, 6000, 6000);
                target.line(((0, 0), to), LinePattern::Dotted);
                // A dot is two fills of one row.
                assert_eq!(target.fills, 2 * dots, "{to:?}");
            }
        }
    }
}

/// A line is followed until 3 pixels after the place where it leaves the
/// display (grown by one pixel), and no further.
///
/// The sides are 3 * 176 and 4 * 176, so the line has 5 * 176 pixels. It
/// leaves the grown display at (3 * 93, 4 * 93), after 5 * 93 = 465 pixels. The
/// last dot is at 468.
#[test]
fn a_line_is_followed_until_3_pixels_after_the_display() {
    let dots = 468 / 6 + 1;
    let mut target = Window::new(-10, -10, 400, 382);
    target.line(((0, 0), (528, 704)), LinePattern::Dotted);
    assert_eq!(target.fills, 2 * dots);

    let mut target = Window::new(-10, -10, 382, 400);
    target.line(((0, 0), (704, 528)), LinePattern::Dotted);
    assert_eq!(target.fills, 2 * dots);
}

/// The same for a line at 45 degrees, which starts outside the display too.
///
/// It enters the display (grown by one pixel) after 4 columns and leaves it
/// after 15, which is 5.7 and 21.2 pixels after the start. In whole pixels, and
/// with 2 pixels before and 3 after, that is 3 to 24: the dots at 6, 12, 18
/// and 24, but not those at 0 and 30.
#[test]
fn a_line_at_45_degrees_is_followed_as_far() {
    let mut target = Window::new(-28, 0, 14, 11);
    target.line(((-10, 14), (-32, -8)), LinePattern::Dotted);
    assert_eq!(target.fills, 2 * 4);
}
