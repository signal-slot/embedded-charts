//! Dashed, dotted and dash-dot sloping grid lines longer than 2^31 pixels:
//! cases that a mutation check of the long sloping line code in
//! `src/grid/traits.rs` found without a test. The pixels near the end of such a
//! line are worked out here from the pattern, counted from the start: dashes of
//! 8 pixels every 12, dots every 6, and for dash-dot a dash of 8 and a dot 11
//! pixels after its start, every 16.
//!
//! Run per maths backend with
//! `cargo test --no-default-features --features "<backend>" --test grid_long_diagonal_mutants`.

use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};
use std::collections::BTreeSet;

/// A display with any corner. Keeps its lit pixels.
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

/// The first column of the display, relative to the end of the line.
const BEFORE: i32 = 300;

/// Draws a line that rises by 1 over `length` columns and ends at `(end, 1)`,
/// on a display from `BEFORE` columns before the end to 100 after it.
fn draw(end: i32, length: i64, pattern: LinePattern) -> BTreeSet<(i32, i32)> {
    let start = Point::new((end as i64 - length) as i32, 0);
    let mut target = Window {
        area: Rectangle::new(Point::new(end - BEFORE, -10), Size::new(400, 20)),
        lit: BTreeSet::new(),
    };
    let style = LineStyle::solid(BinaryColor::On).pattern(pattern);
    DefaultGridRenderer
        .draw_grid_line(start, Point::new(end, 1), &style, &mut target)
        .unwrap();
    target.lit
}

/// The pixels that [`draw`] must light. Half of `length` is exact in an `f32`,
/// so the line is `length` pixels long for the renderer too, and the pixel at
/// distance `n` from the start is in column `start + n`. All of the display is
/// past the middle of the line, so in row 1.
fn expected(end: i32, length: i64, pattern: LinePattern) -> BTreeSet<(i32, i32)> {
    let (period, dash, dot) = match pattern {
        LinePattern::Dashed => (12, Some(8), None),
        LinePattern::Dotted => (6, None, Some(0)),
        _ => (16, Some(8), Some(11)),
    };
    let column = |distance: i64| end - (length - distance.min(length)) as i32;
    let mut lit = BTreeSet::new();
    let mut base = (length - BEFORE as i64 - 100) / period * period;
    while base <= length {
        if let Some(dash) = dash {
            if base < length {
                for x in column(base)..=column(base + dash) {
                    lit.insert((x, 1));
                }
            }
        }
        if let Some(dot) = dot {
            // A dotted line may end with a dot exactly at its end.
            let at = base + dot;
            if at < length || (dash.is_none() && at == length) {
                for x in [column(at) - 1, column(at)] {
                    lit.insert((x, 0));
                    lit.insert((x, 1));
                }
            }
        }
        base += period;
    }
    lit.retain(|&(x, _)| x >= end - BEFORE);
    lit
}

/// The pattern keeps the phase it has from the start, and stops at the end.
/// The twelve lengths end at every part of the three patterns.
#[test]
fn a_long_line_ends_in_the_phase_of_its_start() {
    for k in 0..12 {
        // Above 2^31, in steps that an f32 holds exactly after halving.
        let length = (1i64 << 31) + 256 * k;
        // Far enough right for the start to fit an i32.
        let end = 4000;
        for pattern in [
            LinePattern::Dashed,
            LinePattern::Dotted,
            LinePattern::DashDot,
        ] {
            assert_eq!(
                draw(end, length, pattern),
                expected(end, length, pattern),
                "length {length}, {pattern:?}"
            );
        }
    }
}
