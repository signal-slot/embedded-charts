//! Patterned grid lines repeat after the length of their pattern: 12 pixels
//! for dashes (8 on, 4 off), 6 for dots and 16 for dash-dot, over the whole
//! line and with every maths backend. micromath's square root
//! (`floating-point`) made the periods up to 6 % too short.

use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

/// Keeps the pixels of every dash and dot in drawing order.
#[derive(Default)]
struct Marks(Vec<Point>);

impl OriginDimensions for Marks {
    fn size(&self) -> Size {
        Size::new(1300, 1300)
    }
}

impl DrawTarget for Marks {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        // A diagonal dash; its first pixel is enough.
        self.0.extend(pixels.into_iter().next().map(|p| p.0));
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _: BinaryColor) -> Result<(), Self::Error> {
        self.0.extend(area.points());
        Ok(())
    }
}

fn draw(pattern: LinePattern, end: Point) -> Vec<Point> {
    let style = LineStyle::solid(BinaryColor::On).pattern(pattern);
    let mut target = Marks::default();
    DefaultGridRenderer
        .draw_grid_line(Point::zero(), end, &style, &mut target)
        .unwrap();
    target.0
}

#[test]
fn axis_aligned_patterns_have_their_exact_period() {
    for (pattern, period) in [
        (LinePattern::Dashed, 12),
        (LinePattern::Dotted, 6),
        (LinePattern::DashDot, 16),
    ] {
        for length in [90, 200, 319, 480, 1000, 1279] {
            for vertical in [false, true] {
                let end = if vertical {
                    Point::new(0, length)
                } else {
                    Point::new(length, 0)
                };
                let mut on = vec![false; length as usize + 2];
                for p in draw(pattern, end) {
                    let (along, across) = if vertical { (p.y, p.x) } else { (p.x, p.y) };
                    // The dots are two pixels wide and high, and centred.
                    if along >= 0 && across == 0 {
                        on[along as usize] = true;
                    }
                }
                let name = format!("{pattern:?}, {length} pixels, vertical: {vertical}");
                assert!(on[0] && on.contains(&false), "{name}: no pattern");
                // The last period is cut by the end of the line.
                for i in 0..(length - period) as usize {
                    assert_eq!(on[i], on[i + period as usize], "{name}: pixel {i}");
                }
            }
        }
    }
}

#[test]
fn dashes_are_8_on_and_4_off() {
    // A dash covers both its ends, so 9 pixels are lit and 3 are not.
    let row: Vec<i32> = draw(LinePattern::Dashed, Point::new(200, 0))
        .iter()
        .map(|p| p.x)
        .collect();
    let expected: Vec<i32> = (0..=200).filter(|x| x % 12 <= 8).collect();
    assert_eq!(row, expected);
}

#[test]
fn diagonal_dashes_start_every_12_pixels() {
    let starts = draw(LinePattern::Dashed, Point::new(600, 800));
    assert_eq!(starts.len(), 84, "1000 pixels hold 84 dashes");
    for (i, p) in starts.iter().enumerate() {
        let distance = 12.0 * i as f64;
        let (x, y) = (0.6 * distance, 0.8 * distance);
        assert!(
            (f64::from(p.x) - x).abs() <= 1.01 && (f64::from(p.y) - y).abs() <= 1.01,
            "dash {i} starts at {p:?}, exact ({x:.1}, {y:.1})"
        );
    }
}
