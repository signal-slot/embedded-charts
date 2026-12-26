//! `style::colors`: palettes, interpolation, hex strings and contrast.

use super::{add_color, color};
use crate::{Frame, Rng, Sum};
use embedded_charts::style::{rgb565_palettes, ColorInterpolation, ColorPalette, ColorUtils};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    pixelcolor::{raw::RawU16, Rgb565},
    primitives::Rectangle,
};

/// Reads a palette through every accessor and draws a swatch for each colour
/// that `next_color` returns.
fn read<const N: usize>(
    palette: &mut ColorPalette<Rgb565, N>,
    rng: &mut Rng,
    frame: &mut Frame,
    sum: &mut Sum,
) {
    sum.usize(palette.len());
    sum.bool(palette.is_empty());
    for &c in palette.as_slice() {
        add_color(sum, c);
    }
    let index = rng.index(N + 2);
    match palette.get_color(index) {
        Some(c) => add_color(sum, c),
        None => sum.bool(false),
    }
    for i in 0..rng.int(1, 3 * N as i32) {
        if rng.one_in(9) {
            palette.reset();
        }
        match palette.next_color() {
            Some(c) => {
                add_color(sum, c);
                let at = Point::new(i % 16 * 8, i / 16 * 8);
                let Ok(()) = frame.fill_solid(&Rectangle::new(at, Size::new(7, 7)), c);
            }
            None => sum.bool(false),
        }
    }
}

/// The eleven predefined palettes in turn, then built palettes.
pub fn palette(number: u32, rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    use rgb565_palettes as p;
    let table = match number {
        0 => Some(p::default_palette()),
        1 => Some(p::professional_palette()),
        2 => Some(p::pastel_palette()),
        3 => Some(p::vibrant_palette()),
        4 => Some(p::nature_palette()),
        5 => Some(p::ocean_palette()),
        6 => Some(p::sunset_palette()),
        7 => Some(p::cyberpunk_palette()),
        8 => Some(p::monochrome_palette()),
        9 => Some(p::retro_palette()),
        _ => None,
    };
    if let Some(mut table) = table {
        read(&mut table, rng, frame, sum);
        return true;
    }
    if number <= 11 {
        let mut table = if number == 10 {
            p::high_contrast_palette()
        } else {
            p::minimal_palette()
        };
        read(&mut table, rng, frame, sum);
        return true;
    }
    let mut colors = [Rgb565::default(); 9];
    for c in &mut colors {
        *c = color(rng);
    }
    let colors = &colors[..rng.index(10)];
    let mut built: ColorPalette<Rgb565, 8> = if rng.flag() {
        match ColorPalette::from_colors(colors) {
            Ok(built) => built,
            // Nine colours do not fit.
            Err(_) => return false,
        }
    } else {
        let mut built = ColorPalette::default();
        for &c in colors {
            sum.bool(built.add_color(c).is_ok());
        }
        built
    };
    read(&mut built, rng, frame, sum);
    let empty = ColorPalette::<Rgb565, 8>::new();
    sum.bool(empty.is_empty());
    true
}

/// A factor: mostly in or near `0.0..=1.0`, sometimes not a number.
fn factor(rng: &mut Rng) -> f32 {
    match rng.uint(0, 15) {
        0 => f32::NAN,
        1 => f32::INFINITY,
        2 => f32::NEG_INFINITY,
        3 => 0.0,
        4 => 1.0,
        5 => rng.ratio(-3_000, 3_000, 1_000),
        _ => {
            let divisor = rng.pick(&[3, 7, 10, 31, 63, 1_000, 999_983]);
            rng.ratio(0, divisor as i32, divisor)
        }
    }
}

pub fn interpolate(_: u32, rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    for _ in 0..32 {
        let (from, to) = (color(rng), color(rng));
        add_color(sum, Rgb565::interpolate(from, to, factor(rng)));
    }
    let mut colors = [Rgb565::default(); 8];
    for c in &mut colors {
        *c = color(rng);
    }
    let count = rng.index(9);
    let steps = rng.pick(&[0, 1, 2, 3, 17, 64, 255, 256, 257, 100_000]);
    let steps = if rng.flag() { steps } else { rng.index(300) };
    let gradient = Rgb565::gradient(&colors[..count], steps);
    sum.usize(gradient.len());
    for &c in &gradient {
        add_color(sum, c);
    }
    true
}

/// `#rrggbb` in either case, or a damaged one.
pub fn hex(_: u32, rng: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    const DIGITS: &[u8; 22] = b"0123456789abcdefABCDEF";
    const OTHER: [char; 8] = ['#', '+', '-', ' ', 'g', 'G', 'é', '１'];
    let mut valid = false;
    for _ in 0..32 {
        let mut text = embedded_charts::heapless::String::<40>::new();
        let damaged = rng.one_in(3);
        if !(damaged && rng.one_in(4)) {
            // Ten characters of at most 4 bytes always fit.
            let _ = text.push('#');
        }
        let length = if damaged { rng.index(9) } else { 6 };
        for _ in 0..length {
            let c = if damaged && rng.one_in(4) {
                rng.pick(&OTHER)
            } else {
                char::from(DIGITS[rng.index(DIGITS.len())])
            };
            let _ = text.push(c);
        }
        sum.text(&text);
        match ColorUtils::from_hex(&text) {
            Some(c) => {
                add_color(sum, c);
                valid = true;
            }
            None => sum.bool(false),
        }
    }
    valid
}

/// Every colour of the case's block of 512.
pub fn contrast(number: u32, _: &mut Rng, _: &mut Frame, sum: &mut Sum) -> bool {
    for low in 0..512 {
        let raw = core::hint::black_box((number * 512 + low) as u16);
        add_color(
            sum,
            ColorUtils::contrasting_color(Rgb565::from(RawU16::new(raw))),
        );
    }
    true
}
