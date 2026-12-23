//! `ColorUtils::contrasting_color` returns whichever of black and white has the
//! higher WCAG contrast ratio against the given colour.
//!
//! The expected ratios are computed here in `f64` from the sRGB formula, and do
//! not use the library's table.

#![cfg(feature = "color-support")]

use embedded_charts::style::ColorUtils;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

/// Linear value of a channel level `level` out of `max` (sRGB).
fn linear(level: u8, max: u8) -> f64 {
    let c = f64::from(level) / f64::from(max);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance.
fn luminance(color: Rgb565) -> f64 {
    0.2126 * linear(color.r(), 31) + 0.7152 * linear(color.g(), 63) + 0.0722 * linear(color.b(), 31)
}

/// WCAG contrast ratio of two colours.
fn contrast(a: Rgb565, b: Rgb565) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn all_colors() -> impl Iterator<Item = Rgb565> {
    (0..32u8)
        .flat_map(|r| (0..64u8).flat_map(move |g| (0..32u8).map(move |b| Rgb565::new(r, g, b))))
}

#[test]
fn every_color_gets_the_option_with_more_contrast() {
    let mut checked = 0u32;
    // Wrong choice, but the two ratios differ by less than 1 percent.
    let mut near_ties = 0u32;
    let mut wrong = 0u32;
    let mut worst: Option<(f64, Rgb565)> = None;

    for color in all_colors() {
        let chosen = ColorUtils::contrasting_color(color);
        let other = if chosen == Rgb565::BLACK {
            Rgb565::WHITE
        } else {
            assert_eq!(chosen, Rgb565::WHITE, "neither black nor white: {color:?}");
            Rgb565::BLACK
        };
        checked += 1;

        let (got, best) = (contrast(color, chosen), contrast(color, other));
        if got >= best {
            continue;
        }
        if (best - got) / best < 0.01 {
            near_ties += 1;
        } else {
            wrong += 1;
            if worst.is_none_or(|(loss, _)| best - got > loss) {
                worst = Some((best - got, color));
            }
        }
    }

    assert_eq!(checked, 65_536);
    assert_eq!(
        wrong, 0,
        "{wrong} colours get the weaker option (near ties: {near_ties}), worst: {worst:?}"
    );
    // The integer table is exact enough for every Rgb565 colour.
    assert_eq!(near_ties, 0);
}

#[test]
fn named_colors() {
    let cases = [
        (Rgb565::BLACK, Rgb565::WHITE),
        (Rgb565::WHITE, Rgb565::BLACK),
        (Rgb565::RED, Rgb565::BLACK),
        (Rgb565::GREEN, Rgb565::BLACK),
        (Rgb565::BLUE, Rgb565::WHITE),
        (Rgb565::YELLOW, Rgb565::BLACK),
        (Rgb565::new(0, 54, 1), Rgb565::BLACK),
    ];
    for (color, expected) in cases {
        assert_eq!(ColorUtils::contrasting_color(color), expected, "{color:?}");
    }
}
