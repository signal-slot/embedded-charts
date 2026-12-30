//! Dashed, dotted and dash-dot sloping grid lines whose ends are more than
//! 2^31 pixels apart on an axis, so that the difference does not fit an `i32`.
//! They must run where the solid line runs.
//!
//! Run per maths backend with
//! `cargo test --no-default-features --features "<backend>,line" --test grid_long_diagonal`.

use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};
use std::collections::BTreeSet;

type Line = ((i32, i32), (i32, i32));

const PATTERNS: [LinePattern; 3] = [
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
];

/// The side of the display.
const SIDE: u32 = 2000;

/// A square display around any point. Keeps its lit pixels.
struct Window {
    area: Rectangle,
    lit: BTreeSet<(i32, i32)>,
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
}

/// The lit pixels of a line of one pixel width on a display around `center`.
fn draw((from, to): Line, pattern: LinePattern, center: (i32, i32)) -> BTreeSet<(i32, i32)> {
    let half = SIDE as i32 / 2;
    let corner = Point::new(center.0 - half, center.1 - half);
    let mut target = Window {
        area: Rectangle::new(corner, Size::new(SIDE, SIDE)),
        lit: BTreeSet::new(),
    };
    let style = LineStyle::solid(BinaryColor::On).pattern(pattern);
    DefaultGridRenderer
        .draw_grid_line(from.into(), to.into(), &style, &mut target)
        .unwrap();
    target.lit
}

/// Distance of a pixel from the ideal line, in pixels.
fn distance_from((from, to): Line, (x, y): (i32, i32)) -> f64 {
    let (dx, dy) = (to.0 as i128 - from.0 as i128, to.1 as i128 - from.1 as i128);
    let (px, py) = (x as i128 - from.0 as i128, y as i128 - from.1 as i128);
    // Exact in integers; each product alone is too long for an f64.
    let cross = (px * dy - py * dx).unsigned_abs() as f64;
    cross / (dx as f64).hypot(dy as f64)
}

fn swap((x, y): (i32, i32)) -> (i32, i32) {
    (y, x)
}

/// Draws the line in both directions, and with x and y swapped, in every
/// pattern. The line must cross the whole display around `center`.
fn check(line: Line, center: (i32, i32)) {
    let swapped = (swap(line.0), swap(line.1));
    for (line, center) in [(line, center), (swapped, swap(center))] {
        for line in [line, (line.1, line.0)] {
            let solid = draw(line, LinePattern::Solid, center).len();
            assert!(solid >= SIDE as usize - 2, "{line:?}: {solid} solid pixels");

            for pattern in PATTERNS {
                // Dots beyond 2^29 are left out, on lines of any length.
                let far = center.0.unsigned_abs().max(center.1.unsigned_abs()) > 1 << 29;
                if far && matches!(pattern, LinePattern::Dotted) {
                    continue;
                }
                let lit = draw(line, pattern, center);
                // The thinnest pattern has a dot of 4 pixels every 6; at 45
                // degrees 6 pixels along the line are 4.2 columns. The gaps
                // are seen in the dashes, which are as wide as the solid line.
                assert!(
                    lit.len() > solid / 2,
                    "{line:?} {pattern:?}: {} of {solid} pixels",
                    lit.len()
                );
                if matches!(pattern, LinePattern::Dashed) {
                    assert!(
                        lit.len() < solid * 9 / 10,
                        "{line:?}: no gaps, {} of {solid} pixels",
                        lit.len()
                    );
                }
                for &pixel in &lit {
                    let off = distance_from(line, pixel);
                    assert!(
                        off <= 2.0,
                        "{line:?} {pattern:?}: {pixel:?} is {off} px off"
                    );
                }
                // From one side of the display to the other, along the longer
                // axis.
                let along = |p: &(i32, i32)| {
                    if line.0 .0.abs_diff(line.1 .0) >= line.0 .1.abs_diff(line.1 .1) {
                        p.0
                    } else {
                        p.1
                    }
                };
                let first = lit.iter().map(along).min().unwrap();
                let last = lit.iter().map(along).max().unwrap();
                assert!(
                    last - first > SIDE as i32 - 40,
                    "{line:?} {pattern:?}: only {first}..={last}"
                );
            }
        }
    }
}

/// 3 * 10^9 pixels long, nearly level.
#[test]
fn a_nearly_level_line_is_drawn_on_the_display() {
    check(((-1_500_000_000, 0), (1_500_000_000, 3000)), (0, 1500));
}

/// The line between opposite corners of the `i32` range has 1.41 * 2^32
/// pixels, more than a `u32` counts. In the middle, and past pixel 2^32.
#[test]
fn a_line_between_the_corners_of_the_i32_range_is_drawn() {
    const MIN: i32 = i32::MIN;
    const MAX: i32 = i32::MAX;
    for at in [0, 1_900_000_000, -1_900_000_000] {
        check(((MIN, MIN), (MAX, MAX)), (at, at));
        check(((MIN, MAX), (MAX, MIN)), (at, -at));
    }
}

/// The two axes have different differences here, so rounding them separately
/// would move the dashes off the line. One of the lines has a single difference
/// that does not fit an `i32`.
#[test]
fn a_steeper_line_is_followed_across() {
    // Through (0, 0): the ends are multiples of (17, 11) and of (17, 7).
    for (x, y) in [(17, 11), (17, -7)] {
        let (from, to) = (-120_000_000, 110_000_000);
        check(((from * x, from * y), (to * x, to * y)), (0, 0));
        check(
            ((from * x, from * y), (to * x, to * y)),
            (100_000_000 * x, 100_000_000 * y),
        );
    }
}
