//! FONT_6X10 text drawn as solid fills, with the pixels and layout of
//! embedded-graphics' `Text`.

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    pixelcolor::PixelColor,
    primitives::Rectangle,
};

/// Glyph row on the baseline of `Text` without a `Baseline` (alphabetic).
pub(crate) const ALPHABETIC: i32 = 7;
/// Glyph row on the baseline of `Text` with `Baseline::Middle`.
pub(crate) const MIDDLE: i32 = 4;

/// `text.chars().count()`, in less flash: the bytes that do not continue a
/// UTF-8 sequence.
pub(crate) fn char_count(text: &str) -> usize {
    text.bytes().filter(|&b| (b as i8) >= -0x40).count()
}

/// Index of `c` in the font image: `FONT_6X10.glyph_mapping.index(c)` for its
/// ASCII mapping, without the flash the general mapping code takes.
fn glyph_index(c: char) -> u32 {
    match c {
        ' '..='\u{7f}' => c as u32 - 32,
        _ => '?' as u32 - 32,
    }
}

/// Rows of the glyphs of `FONT_6X10`, in the order of its image; bit `x` of a
/// row is column `x`. A copy, because the image can only be read one pixel at a
/// time, which takes over a thousand instructions per character.
#[rustfmt::skip]
static GLYPH_ROWS: [[u8; 10]; 96] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 4, 4, 4, 4, 4, 0, 4, 0, 0],
    [0, 10, 10, 10, 0, 0, 0, 0, 0, 0],
    [0, 10, 10, 31, 10, 31, 10, 10, 0, 0],
    [0, 4, 14, 5, 14, 20, 14, 4, 0, 0],
    [0, 18, 21, 10, 4, 10, 21, 9, 0, 0],
    [0, 2, 5, 5, 2, 21, 9, 22, 0, 0],
    [0, 4, 4, 4, 0, 0, 0, 0, 0, 0],
    [0, 8, 4, 2, 2, 2, 4, 8, 0, 0],
    [0, 2, 4, 8, 8, 8, 4, 2, 0, 0],
    [0, 0, 17, 10, 31, 10, 17, 0, 0, 0],
    [0, 0, 4, 4, 31, 4, 4, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 12, 4, 2, 0],
    [0, 0, 0, 0, 31, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 4, 14, 4, 0],
    [0, 16, 16, 8, 4, 2, 1, 1, 0, 0],
    [0, 4, 10, 17, 17, 17, 10, 4, 0, 0],
    [0, 4, 6, 5, 4, 4, 4, 31, 0, 0],
    [0, 14, 17, 16, 12, 2, 1, 31, 0, 0],
    [0, 31, 16, 8, 12, 16, 17, 14, 0, 0],
    [0, 8, 12, 10, 9, 31, 8, 8, 0, 0],
    [0, 31, 1, 13, 19, 16, 17, 14, 0, 0],
    [0, 12, 2, 1, 13, 19, 17, 14, 0, 0],
    [0, 31, 16, 8, 8, 4, 2, 2, 0, 0],
    [0, 14, 17, 17, 14, 17, 17, 14, 0, 0],
    [0, 14, 17, 25, 22, 16, 8, 6, 0, 0],
    [0, 0, 4, 14, 4, 0, 4, 14, 4, 0],
    [0, 0, 4, 14, 4, 0, 12, 4, 2, 0],
    [0, 16, 8, 4, 2, 4, 8, 16, 0, 0],
    [0, 0, 0, 31, 0, 31, 0, 0, 0, 0],
    [0, 2, 4, 8, 16, 8, 4, 2, 0, 0],
    [0, 14, 17, 8, 4, 4, 0, 4, 0, 0],
    [0, 14, 17, 25, 21, 13, 1, 14, 0, 0],
    [0, 4, 10, 17, 17, 31, 17, 17, 0, 0],
    [0, 15, 18, 18, 14, 18, 18, 15, 0, 0],
    [0, 14, 17, 1, 1, 1, 17, 14, 0, 0],
    [0, 15, 18, 18, 18, 18, 18, 15, 0, 0],
    [0, 31, 1, 1, 15, 1, 1, 31, 0, 0],
    [0, 31, 1, 1, 15, 1, 1, 1, 0, 0],
    [0, 14, 17, 1, 1, 25, 17, 14, 0, 0],
    [0, 17, 17, 17, 31, 17, 17, 17, 0, 0],
    [0, 14, 4, 4, 4, 4, 4, 14, 0, 0],
    [0, 28, 8, 8, 8, 8, 9, 6, 0, 0],
    [0, 17, 9, 5, 3, 5, 9, 17, 0, 0],
    [0, 1, 1, 1, 1, 1, 1, 31, 0, 0],
    [0, 17, 17, 27, 21, 17, 17, 17, 0, 0],
    [0, 17, 17, 19, 21, 25, 17, 17, 0, 0],
    [0, 14, 17, 17, 17, 17, 17, 14, 0, 0],
    [0, 15, 17, 17, 15, 1, 1, 1, 0, 0],
    [0, 14, 17, 17, 17, 17, 21, 14, 16, 0],
    [0, 15, 17, 17, 15, 5, 9, 17, 0, 0],
    [0, 14, 17, 1, 14, 16, 17, 14, 0, 0],
    [0, 31, 4, 4, 4, 4, 4, 4, 0, 0],
    [0, 17, 17, 17, 17, 17, 17, 14, 0, 0],
    [0, 17, 17, 17, 10, 10, 10, 4, 0, 0],
    [0, 17, 17, 17, 21, 21, 27, 17, 0, 0],
    [0, 17, 17, 10, 4, 10, 17, 17, 0, 0],
    [0, 17, 17, 10, 4, 4, 4, 4, 0, 0],
    [0, 31, 16, 8, 4, 2, 1, 31, 0, 0],
    [0, 14, 2, 2, 2, 2, 2, 14, 0, 0],
    [0, 1, 1, 2, 4, 8, 16, 16, 0, 0],
    [0, 14, 8, 8, 8, 8, 8, 14, 0, 0],
    [0, 4, 10, 17, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 31, 0],
    [4, 8, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 14, 16, 30, 17, 30, 0, 0],
    [0, 1, 1, 13, 19, 17, 19, 13, 0, 0],
    [0, 0, 0, 14, 17, 1, 17, 14, 0, 0],
    [0, 16, 16, 22, 25, 17, 25, 22, 0, 0],
    [0, 0, 0, 14, 17, 31, 1, 14, 0, 0],
    [0, 12, 18, 2, 15, 2, 2, 2, 0, 0],
    [0, 0, 0, 30, 17, 17, 30, 16, 17, 14],
    [0, 1, 1, 13, 19, 17, 17, 17, 0, 0],
    [0, 4, 0, 6, 4, 4, 4, 14, 0, 0],
    [0, 16, 0, 24, 16, 16, 16, 18, 18, 12],
    [0, 1, 1, 17, 9, 7, 9, 17, 0, 0],
    [0, 6, 4, 4, 4, 4, 4, 14, 0, 0],
    [0, 0, 0, 11, 21, 21, 21, 17, 0, 0],
    [0, 0, 0, 13, 19, 17, 17, 17, 0, 0],
    [0, 0, 0, 14, 17, 17, 17, 14, 0, 0],
    [0, 0, 0, 13, 19, 17, 19, 13, 1, 1],
    [0, 0, 0, 22, 25, 17, 25, 22, 16, 16],
    [0, 0, 0, 13, 19, 1, 1, 1, 0, 0],
    [0, 0, 0, 14, 1, 14, 16, 15, 0, 0],
    [0, 2, 2, 15, 2, 2, 18, 12, 0, 0],
    [0, 0, 0, 17, 17, 17, 25, 22, 0, 0],
    [0, 0, 0, 17, 17, 10, 10, 4, 0, 0],
    [0, 0, 0, 17, 17, 21, 21, 10, 0, 0],
    [0, 0, 0, 17, 10, 4, 10, 17, 0, 0],
    [0, 0, 0, 17, 17, 25, 22, 16, 17, 14],
    [0, 0, 0, 31, 8, 4, 2, 31, 0, 0],
    [0, 24, 4, 8, 6, 8, 4, 24, 0, 0],
    [0, 4, 4, 4, 4, 4, 4, 4, 0, 0],
    [0, 6, 8, 4, 24, 4, 8, 6, 0, 0],
    [0, 18, 21, 9, 0, 0, 0, 0, 0, 0],
    [0, 14, 17, 8, 4, 4, 0, 4, 0, 0],
];

/// Rows of one glyph; bit `x` of a row is column `x`.
fn glyph_rows(c: char) -> &'static [u8; 10] {
    GLYPH_ROWS
        .get(glyph_index(c) as usize)
        .unwrap_or(&GLYPH_ROWS[0])
}

/// Draws `text` as `Text` does. `position` is the baseline point of the first
/// line; `baseline` is the row of a glyph that lies on it, and with `centred`
/// each line is centred on `position.x`.
// Out of line: inlined into its callers it grew a legend program by 370 bytes.
#[inline(never)]
pub(crate) fn draw_text<C, D>(
    text: &str,
    position: Point,
    baseline: i32,
    centred: bool,
    color: C,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let mut y = position.y.saturating_sub(baseline);
    for line in text.split('\n') {
        let mut x = position.x;
        if centred {
            // Counts a trailing '\r', as `Text` does.
            let width = (char_count(line) as i32).saturating_mul(6);
            x = x.saturating_sub(width.saturating_sub(1) / 2);
        }
        for c in line.strip_suffix('\r').unwrap_or(line).chars() {
            let at = Point::new(x, y);
            let cell = Rectangle::new(at, Size::new(6, 10));
            // The blank has no pixels to draw.
            if c != ' ' && clip(cell, target.bounding_box()).is_some() {
                draw_glyph(glyph_rows(c), at, color, target)?;
            }
            x = x.saturating_add(6);
        }
        y = y.saturating_add(10);
    }
    Ok(())
}

/// The part of `area` inside `bounds`, if it is not empty.
///
/// As `Rectangle::intersection`, in less flash. The one difference: an
/// (exclusive) end past `i32::MAX` saturates to it, so such a rectangle loses
/// its pixels at coordinate `i32::MAX`.
fn clip(area: Rectangle, bounds: Rectangle) -> Option<Rectangle> {
    let axis = |a: i32, a_length: u32, b: i32, b_length: u32| {
        let start = a.max(b);
        let end = a
            .saturating_add_unsigned(a_length)
            .min(b.saturating_add_unsigned(b_length));
        (end > start).then(|| (start, end.abs_diff(start)))
    };
    let (x, width) = axis(
        area.top_left.x,
        area.size.width,
        bounds.top_left.x,
        bounds.size.width,
    )?;
    let (y, height) = axis(
        area.top_left.y,
        area.size.height,
        bounds.top_left.y,
        bounds.size.height,
    )?;
    Some(Rectangle::new(Point::new(x, y), Size::new(width, height)))
}

/// Fills the part of `area` that is on the target, if there is one.
fn fill<C, D>(area: Rectangle, color: C, target: &mut D) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    match clip(area, target.bounding_box()) {
        Some(area) => target.fill_solid(&area, color),
        None => Ok(()),
    }
}

/// Covers the set pixels with rectangles: at the first pixel not yet covered,
/// the run of its row is extended downwards while the glyph has all of it.
/// Rectangles may overlap, which is harmless in one colour.
fn draw_glyph<C, D>(rows: &[u8; 10], at: Point, color: C, target: &mut D) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let mut left = *rows;
    for y in 0..10 {
        while left[y] != 0 {
            let x = left[y].trailing_zeros();
            let width = (u32::from(rows[y]) >> x).trailing_ones();
            let mask = (((1u32 << width) - 1) << x) as u8;
            let height = rows[y..].iter().take_while(|&&r| r & mask == mask).count();
            for row in &mut left[y..y + height] {
                *row &= !mask;
            }
            let area = Rectangle::new(
                Point::new(at.x.saturating_add(x as i32), at.y.saturating_add(y as i32)),
                Size::new(width, height as u32),
            );
            fill(area, color, target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{
        geometry::Dimensions,
        image::GetPixel,
        mock_display::MockDisplay,
        mono_font::{ascii::FONT_6X10, MonoTextStyle},
        pixelcolor::BinaryColor,
        text::{Alignment, Baseline, Text, TextStyleBuilder},
        Drawable, Pixel,
    };

    /// A `MockDisplay` that fails when pixels arrive other than by `fill_solid`.
    struct FillsOnly(MockDisplay<BinaryColor>);

    impl Dimensions for FillsOnly {
        fn bounding_box(&self) -> Rectangle {
            self.0.bounding_box()
        }
    }

    impl DrawTarget for FillsOnly {
        type Color = BinaryColor;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<BinaryColor>>,
        {
            panic!("text must be drawn with fill_solid");
        }

        fn fill_solid(&mut self, area: &Rectangle, color: BinaryColor) -> Result<(), Self::Error> {
            self.0.fill_solid(area, color)
        }
    }

    #[test]
    fn glyph_index_is_the_fonts_mapping() {
        for c in '\0'..='\u{ffff}' {
            let mapped = FONT_6X10.glyph_mapping.index(c);
            assert_eq!(glyph_index(c) as usize, mapped, "{c:?}");
        }
    }

    #[test]
    fn glyph_rows_are_the_fonts_image() {
        // The image is 16 glyphs wide, so these are all of it.
        assert_eq!(
            FONT_6X10.image.bounding_box().size,
            Size::new(16 * 6, GLYPH_ROWS.len() as u32 / 16 * 10)
        );
        for (i, rows) in (0i32..).zip(&GLYPH_ROWS) {
            for (y, row) in (0i32..).zip(rows) {
                for x in 0..8 {
                    let p = Point::new(i % 16 * 6 + x, i / 16 * 10 + y);
                    let set = x < 6 && FONT_6X10.image.pixel(p) == Some(BinaryColor::On);
                    assert_eq!(row >> x & 1 == 1, set, "glyph {i}, column {x}, row {y}");
                }
            }
        }
    }

    #[test]
    fn char_count_is_the_number_of_chars() {
        // One to four bytes each, and the ends of each length.
        let text = "a\0\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}é€";
        for (end, _) in text.char_indices() {
            let part = &text[..end];
            assert_eq!(char_count(part), part.chars().count(), "{part:?}");
        }
        assert_eq!(char_count(text), text.chars().count());
    }

    #[track_caller]
    fn check_clip(area: Rectangle, bounds: Rectangle) {
        let expected = area.intersection(&bounds);
        let expected = (!expected.is_zero_sized()).then_some(expected);
        assert_eq!(clip(area, bounds), expected, "{area:?} in {bounds:?}");
    }

    #[test]
    fn clip_is_the_non_empty_intersection() {
        let rect = |x, y, w, h| Rectangle::new(Point::new(x, y), Size::new(w, h));
        let bounds = rect(0, 0, 10, 10);
        for area in [
            rect(2, 3, 4, 5),      // inside
            rect(-4, -4, 20, 20),  // around
            rect(-3, 7, 6, 10),    // overlapping two edges
            rect(9, 9, 6, 10),     // one shared pixel
            rect(10, 0, 6, 10),    // touching on the right
            rect(-6, 0, 6, 10),    // touching on the left
            rect(0, 10, 6, 10),    // touching below
            rect(30, 30, 6, 10),   // disjoint
            rect(3, 3, 0, 4),      // zero width inside
            rect(3, 3, 4, 0),      // zero height inside
            rect(-50, -60, 6, 10), // negative, disjoint
        ] {
            check_clip(area, bounds);
            check_clip(bounds, area);
        }
        check_clip(rect(-20, -20, 8, 8), rect(-17, -25, 8, 8));
        check_clip(
            rect(i32::MIN, i32::MIN, 6, 10),
            rect(i32::MIN + 3, i32::MIN, 6, 10),
        );
        check_clip(rect(i32::MAX - 6, 0, 6, 10), rect(i32::MAX - 9, 0, 6, 10));

        // Every pair of small rectangles around the origin, one axis at a time
        // against a fixed other one and then both together.
        let spans = || (-3..=3).flat_map(|start| (0..=4u32).map(move |length| (start, length)));
        for (a, al) in spans() {
            for (b, bl) in spans() {
                check_clip(rect(a, 0, al, 2), rect(b, 1, bl, 2));
                check_clip(rect(0, a, 2, al), rect(1, b, 2, bl));
                check_clip(rect(a, b, al, bl), rect(b, a, bl, al));
            }
        }
    }

    #[test]
    fn draws_the_pixels_of_embedded_graphics_text() {
        let style = MonoTextStyle::new(&FONT_6X10, BinaryColor::On);
        let cases = [
            (ALPHABETIC, Baseline::Alphabetic, true, Alignment::Center),
            (MIDDLE, Baseline::Middle, false, Alignment::Left),
        ];
        let check = |text: &str, position: Point| {
            for (row, baseline, centred, alignment) in cases {
                let text_style = TextStyleBuilder::new()
                    .baseline(baseline)
                    .alignment(alignment)
                    .build();
                let mut expected = MockDisplay::new();
                expected.set_allow_out_of_bounds_drawing(true);
                Text::with_text_style(text, position, style, text_style)
                    .draw(&mut expected)
                    .unwrap();

                // No overdraw check: rectangles of one glyph may overlap.
                let mut actual = FillsOnly(MockDisplay::new());
                actual.0.set_allow_overdraw(true);
                draw_text(text, position, row, centred, BinaryColor::On, &mut actual).unwrap();
                actual.0.assert_eq(&expected);
            }
        };
        // Every ASCII character and some the font replaces, eight at a time.
        let mut buffer = [0u8; 32];
        let mut length = 0;
        let characters = (0u8..128)
            .map(char::from)
            .chain("\u{a0}\u{ff}€漢éß→\u{7f}".chars());
        for (i, c) in characters.enumerate() {
            length += c.encode_utf8(&mut buffer[length..]).len();
            if i % 8 == 7 {
                check(
                    core::str::from_utf8(&buffer[..length]).unwrap(),
                    Point::new(30, 30),
                );
                length = 0;
            }
        }
        assert_eq!(length, 0, "the last group was not checked");
        for text in ["", "a\nbc", "ab\r\ncd\r", "\n\n7", "1234567890123"] {
            for position in [(30, 30), (0, 0), (-7, 3), (61, 62), (33, -4)] {
                check(text, Point::from(position));
            }
        }
    }
}
