//! Rectangle equivalent of an axis-aligned styled `Line`.
//!
//! embedded-graphics draws a styled `Line` through per-pixel `draw_iter`.
//! For a horizontal or vertical line the covered pixels form exactly one
//! rectangle, which can be drawn with a single `fill_solid`.

use embedded_graphics::{geometry::Point, geometry::Size, primitives::Rectangle};

/// Start and length of `w` cells that begin `before` cells before `at`, without
/// the cells below `i32::MIN`: a start that only saturates would move the rest.
fn across(at: i32, before: i32, w: i32) -> (i32, u32) {
    let start = at.saturating_sub(before);
    let lost = before - at.abs_diff(start) as i32;
    (start, (w - lost) as u32)
}

/// Returns the rectangle covering the same pixels as
/// `Line::new(a, b).into_styled(PrimitiveStyle::with_stroke(c, width))`.
///
/// Returns `None` for `width == 0` and for lines that are neither horizontal
/// nor vertical. A zero-length line (`a == b`) is treated as horizontal.
///
/// For even widths embedded-graphics shifts the stroke to one side depending
/// on the drawing direction, so the offset is derived from the endpoint order:
/// - horizontal: the extra row lies above the line when drawn left to right
///   (`a.x <= b.x`), below it when drawn right to left;
/// - vertical: the extra column lies to the right of the line when drawn top
///   to bottom (`a.y < b.y`), to the left of it when drawn bottom to top.
///
/// Cells of the stroke that would lie below `i32::MIN` are cut off, so there
/// the rectangle is narrower than `width`.
///
/// Uses plain `i32` arithmetic only, so it is independent of the math backend.
pub(crate) fn axis_line_rect(a: Point, b: Point, width: u32) -> Option<Rectangle> {
    if width == 0 {
        return None;
    }
    // Widths beyond i32::MAX/2 are not meaningful; keep the offset math in range.
    let w = width.min(i32::MAX as u32 / 2) as i32;
    let before_fwd = w / 2; // cells before the centre line, "forward" direction
    let before_rev = (w - 1) / 2; // cells before the centre line, reverse direction

    if a.y == b.y {
        let before = if a.x <= b.x { before_fwd } else { before_rev };
        let x0 = a.x.min(b.x);
        let len = a.x.abs_diff(b.x).saturating_add(1);
        let (y0, height) = across(a.y, before, w);
        Some(Rectangle::new(Point::new(x0, y0), Size::new(len, height)))
    } else if a.x == b.x {
        let before = if a.y < b.y { before_rev } else { before_fwd };
        let y0 = a.y.min(b.y);
        let len = a.y.abs_diff(b.y).saturating_add(1);
        let (x0, width) = across(a.x, before, w);
        Some(Rectangle::new(Point::new(x0, y0), Size::new(width, len)))
    } else {
        None
    }
}

/// The part of `rect` to hand to a target with the bounding box `bounds`:
/// `rect` itself, unless embedded-graphics cannot hold it.
///
/// It computes the bottom right corner in `i32`, and so does a display that
/// clips fills. A rectangle that touches the last `i32` coordinate or has a
/// side above `i32::MAX` is clipped to `bounds` instead; `None` if nothing is
/// left of it.
pub(crate) fn drawable_rect(rect: Rectangle, bounds: Rectangle) -> Option<Rectangle> {
    const MAX: i64 = i32::MAX as i64;
    let fits = |start: i32, len: u32| len as i64 <= MAX && start as i64 + len as i64 <= MAX;
    let (at, size) = (rect.top_left, rect.size);
    if fits(at.x, size.width) && fits(at.y, size.height) {
        return Some(rect);
    }
    let clip = |start: i32, len: u32, low: i32, extent: u32| {
        let end = (start as i64 + len as i64)
            .min(low as i64 + extent as i64)
            .min(MAX);
        let start = start.max(low);
        ((start as i64) < end).then(|| (start, (end - start as i64).min(MAX) as u32))
    };
    let (x, width) = clip(at.x, size.width, bounds.top_left.x, bounds.size.width)?;
    let (y, height) = clip(at.y, size.height, bounds.top_left.y, bounds.size.height)?;
    Some(Rectangle::new(Point::new(x, y), Size::new(width, height)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{
        pixelcolor::BinaryColor,
        prelude::*,
        primitives::{Line, PrimitiveStyle},
    };

    const N: usize = 32;

    /// Array-backed frame buffer; out-of-bounds pixels are clipped.
    struct Fb([[bool; N]; N]);

    impl Fb {
        fn new() -> Self {
            Fb([[false; N]; N])
        }
    }

    impl OriginDimensions for Fb {
        fn size(&self) -> Size {
            Size::new(N as u32, N as u32)
        }
    }

    impl DrawTarget for Fb {
        type Color = BinaryColor;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<BinaryColor>>,
        {
            for Pixel(p, _) in pixels {
                if p.x >= 0 && p.y >= 0 && (p.x as usize) < N && (p.y as usize) < N {
                    self.0[p.y as usize][p.x as usize] = true;
                }
            }
            Ok(())
        }
    }

    fn check(a: Point, b: Point, w: u32) {
        let mut line = Fb::new();
        Line::new(a, b)
            .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, w))
            .draw(&mut line)
            .unwrap();

        let mut rect = Fb::new();
        let r = axis_line_rect(a, b, w).expect("axis-aligned, width > 0");
        rect.fill_solid(&r, BinaryColor::On).unwrap();

        assert!(line.0 == rect.0, "mismatch for {a:?} -> {b:?}, width {w}");
    }

    #[test]
    fn horizontal_and_vertical_match_line() {
        for w in 1..=6u32 {
            for len in 0..=5i32 {
                for (x, y) in [(10, 10), (11, 9), (2, 3)] {
                    let p = Point::new(x, y);
                    let h = Point::new(x + len, y);
                    let v = Point::new(x, y + len);
                    check(p, h, w);
                    check(h, p, w);
                    check(p, v, w);
                    check(v, p, w);
                }
            }
        }
    }

    #[test]
    fn partly_off_screen() {
        let n = N as i32;
        for w in 1..=6u32 {
            for (a, b) in [
                (Point::new(-5, 10), Point::new(8, 10)),
                (Point::new(n - 4, 10), Point::new(n + 6, 10)),
                (Point::new(10, -5), Point::new(10, 8)),
                (Point::new(10, n - 4), Point::new(10, n + 6)),
                (Point::new(-10, -2), Point::new(-3, -2)),
                (Point::new(-1, -1), Point::new(-1, -1)),
                (Point::new(0, 0), Point::new(0, 0)),
                (Point::new(n - 1, n - 1), Point::new(n - 1, n - 1)),
                (Point::new(-3, 5), Point::new(n + 3, 5)),
                (Point::new(5, n + 3), Point::new(5, -3)),
            ] {
                check(a, b, w);
                check(b, a, w);
            }
        }
    }

    #[test]
    fn a_stroke_over_the_lower_end_of_i32_is_cut_not_moved() {
        let y = i32::MIN + 1;
        let rect = axis_line_rect(Point::new(3, y), Point::new(9, y), 5);
        let cut = Rectangle::new(Point::new(3, i32::MIN), Size::new(7, 4));
        assert_eq!(rect, Some(cut));
        let rect = axis_line_rect(Point::new(y, 3), Point::new(y, 9), 5);
        let cut = Rectangle::new(Point::new(i32::MIN, 3), Size::new(4, 7));
        assert_eq!(rect, Some(cut));
    }

    #[test]
    fn rejects_zero_width_and_diagonals() {
        let a = Point::new(3, 3);
        assert_eq!(axis_line_rect(a, Point::new(8, 3), 0), None);
        assert_eq!(axis_line_rect(a, a, 0), None);
        assert_eq!(axis_line_rect(a, Point::new(8, 4), 2), None);
        assert_eq!(axis_line_rect(a, Point::new(4, 9), 1), None);
        assert_eq!(axis_line_rect(a, Point::new(1, 1), 3), None);
    }

    #[test]
    fn drawable_rect_clips_only_what_does_not_fit() {
        let rect = |x, y, w, h| Rectangle::new(Point::new(x, y), Size::new(w, h));
        const MAX: i32 = i32::MAX;
        let screen = rect(0, 0, 240, 240);
        // Whatever fits is left alone, also off the target.
        for r in [
            rect(-5, -5, 500, 1),
            rect(300, 0, 1, 1),
            rect(MAX - 1, 0, 1, 1),
            rect(i32::MIN, 0, MAX as u32, 1),
        ] {
            assert_eq!(drawable_rect(r, screen), Some(r));
        }
        assert_eq!(
            drawable_rect(rect(-9, 7, u32::MAX, 2), screen),
            Some(rect(0, 7, 240, 2))
        );
        assert_eq!(drawable_rect(rect(MAX, 0, 1, 1), screen), None);
        // The last coordinate itself is out of reach.
        let last = rect(MAX - 240, MAX - 240, 240, 240);
        assert_eq!(
            drawable_rect(rect(MAX - 1, MAX - 1, 5, 5), last),
            Some(rect(MAX - 1, MAX - 1, 1, 1))
        );
        assert_eq!(drawable_rect(rect(MAX, MAX, 1, 1), last), None);
    }
}
