//! FONT_6X10 text drawn as solid fills, with the pixels and layout of
//! embedded-graphics' `Text`.

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    image::GetPixel,
    mono_font::ascii::FONT_6X10,
    pixelcolor::{BinaryColor, PixelColor},
    primitives::Rectangle,
};

/// Glyph row on the baseline of `Text` without a `Baseline` (alphabetic).
pub(crate) const ALPHABETIC: i32 = 7;
/// Glyph row on the baseline of `Text` with `Baseline::Middle`.
pub(crate) const MIDDLE: i32 = 4;

/// Rows of one glyph; bit `x` of a row is column `x`.
fn glyph_rows(c: char) -> [u8; 10] {
    let index = FONT_6X10.glyph_mapping.index(c) as u32;
    let origin = Point::new((index % 16 * 6) as i32, (index / 16 * 10) as i32);
    let mut rows = [0u8; 10];
    for (y, row) in rows.iter_mut().enumerate() {
        for x in 0..6 {
            let p = origin + Point::new(x, y as i32);
            if FONT_6X10.image.pixel(p) == Some(BinaryColor::On) {
                *row |= 1 << x;
            }
        }
    }
    rows
}

/// Draws `text` as `Text` does. `position` is the baseline point of the first
/// line; `baseline` is the row of a glyph that lies on it, and with `centred`
/// each line is centred on `position.x`.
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
            let width = (line.chars().count() as i32).saturating_mul(6);
            x = x.saturating_sub(width.saturating_sub(1) / 2);
        }
        for c in line.strip_suffix('\r').unwrap_or(line).chars() {
            let at = Point::new(x, y);
            let cell = Rectangle::new(at, Size::new(6, 10));
            if !cell.intersection(&target.bounding_box()).is_zero_sized() {
                draw_glyph(&glyph_rows(c), at, color, target)?;
            }
            x = x.saturating_add(6);
        }
        y = y.saturating_add(10);
    }
    Ok(())
}

/// Fills the part of `area` that is on the target, if there is one.
fn fill<C, D>(area: Rectangle, color: C, target: &mut D) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let area = area.intersection(&target.bounding_box());
    if area.is_zero_sized() {
        return Ok(());
    }
    target.fill_solid(&area, color)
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
        mock_display::MockDisplay,
        mono_font::MonoTextStyle,
        text::{Alignment, Baseline, Text, TextStyleBuilder},
        Drawable, Pixel,
    };

    /// A `MockDisplay` that fails when pixels arrive other than by `fill_solid`.
    struct FillsOnly(MockDisplay<BinaryColor>);

    impl embedded_graphics::geometry::Dimensions for FillsOnly {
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
