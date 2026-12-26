//! `render::text::TextRenderer` with generated strings, fonts and places.

use super::{area, color};
use crate::{Frame, Rng, Sum};
use embedded_charts::heapless::String;
use embedded_charts::render::text::TextRenderer;
use embedded_graphics::{
    geometry::Point,
    mono_font::{
        ascii::{FONT_10X20, FONT_4X6, FONT_5X8, FONT_6X10, FONT_9X15_BOLD},
        MonoFont, MonoTextStyle, MonoTextStyleBuilder,
    },
    pixelcolor::Rgb565,
};

/// Digits, letters, spaces, line breaks and characters that the fonts lack.
fn string(rng: &mut Rng) -> String<96> {
    const OTHER: [char; 9] = [' ', '-', '.', '%', '\n', '\r', '°', 'é', '€'];
    let mut text = String::new();
    for _ in 0..rng.pick(&[0, 1, 2, 5, 9, 20]) {
        let c = match rng.uint(0, 3) {
            0 => char::from(b'0' + rng.uint(0, 9) as u8),
            1 => char::from(b' ' + rng.uint(0, 94) as u8),
            2 => rng.pick(&OTHER),
            _ => char::from(b'A' + rng.uint(0, 25) as u8),
        };
        // At most 20 characters of 3 bytes fit.
        let _ = text.push(c);
    }
    text
}

fn style(rng: &mut Rng, font: &'static MonoFont<'static>) -> MonoTextStyle<'static, Rgb565> {
    let mut style = MonoTextStyleBuilder::new()
        .font(font)
        .text_color(color(rng));
    if rng.one_in(4) {
        style = style.background_color(color(rng));
    }
    style.build()
}

pub fn text(_: u32, rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let mut ok = true;
    for _ in 0..rng.uint(1, 3) {
        let font: &'static MonoFont = rng.pick(&[
            &FONT_4X6,
            &FONT_5X8,
            &FONT_6X10,
            &FONT_9X15_BOLD,
            &FONT_10X20,
        ]);
        let text = string(rng);
        let style = style(rng, font);
        let size = TextRenderer::text_size::<Rgb565>(&text, font);
        sum.u32(size.width);
        sum.u32(size.height);
        ok &= if rng.flag() {
            // Also outside the frame, and partly.
            let position = Point::new(rng.int(-60, 140), rng.int(-30, 70));
            TextRenderer::draw_text(&text, position, &style, frame).is_ok()
        } else {
            // Often narrower than the text.
            let container = area(rng, 1, 1);
            sum.rect(container);
            TextRenderer::draw_centered_text(&text, container, &style, font, frame).is_ok()
        };
    }
    ok
}
