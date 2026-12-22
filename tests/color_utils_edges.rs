//! Edge cases of `ColorUtils::from_hex` and `ColorInterpolation::gradient`.
#![cfg(feature = "color-support")]

use embedded_charts::style::colors::{ColorInterpolation, ColorUtils};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

#[test]
fn from_hex_rejects_multi_byte_characters_without_panic() {
    // Each is 7 bytes long, so only the content can reject it.
    for input in ["#aéaaa", "#éaaaa", "#aaaéa", "#aaaaé", "#€€", "#😀aa"] {
        assert_eq!(input.len(), 7, "{input}");
        assert_eq!(ColorUtils::from_hex(input), None, "{input}");
    }
    assert_eq!(ColorUtils::from_hex("é00000"), None);
}

#[test]
fn from_hex_rejects_signs() {
    for input in ["#+1+2+3", "#+10000", "#00+100", "#0000+1", "#-00000"] {
        assert_eq!(ColorUtils::from_hex(input), None, "{input}");
    }
}

#[test]
fn from_hex_rejects_short_long_and_non_hex() {
    for input in [
        "", "#", "#12345", "#1234567", "123456", "1234567", "##12345", "#12345g", "#12 456",
        " #12345", "#12345 ", "0x12345", "#12345\0",
    ] {
        assert_eq!(ColorUtils::from_hex(input), None, "{input:?}");
    }
}

#[test]
fn from_hex_accepts_six_hex_digits_in_either_case() {
    let expected = Some(Rgb565::new(0x12 >> 3, 0xAB >> 2, 0xEF >> 3));
    assert_eq!(ColorUtils::from_hex("#12abef"), expected);
    assert_eq!(ColorUtils::from_hex("#12ABEF"), expected);
    assert_eq!(ColorUtils::from_hex("#12aBeF"), expected);
}

const RGB: [Rgb565; 3] = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];

#[test]
fn gradient_of_three_colors_starts_and_ends_on_the_outer_colors() {
    for steps in [2, 3, 4, 7, 300] {
        let gradient = Rgb565::gradient(&RGB, steps);
        assert_eq!(gradient.len(), steps.min(256), "steps {steps}");
        assert_eq!(gradient.first(), Some(&Rgb565::RED), "steps {steps}");
        assert_eq!(gradient.last(), Some(&Rgb565::BLUE), "steps {steps}");
    }
}

#[test]
fn gradient_samples_the_whole_range_evenly() {
    assert_eq!(Rgb565::gradient(&RGB, 3).as_slice(), RGB);
    assert_eq!(
        Rgb565::gradient(&RGB, 5).as_slice(),
        [
            Rgb565::RED,
            Rgb565::interpolate(Rgb565::RED, Rgb565::GREEN, 0.5),
            Rgb565::GREEN,
            Rgb565::interpolate(Rgb565::GREEN, Rgb565::BLUE, 0.5),
            Rgb565::BLUE,
        ]
    );
}

#[test]
fn gradient_of_two_colors_is_cut_to_256_entries_that_reach_the_end() {
    let gradient = Rgb565::gradient(&[Rgb565::BLACK, Rgb565::WHITE], 300);
    assert_eq!(gradient.len(), 256);
    assert_eq!(gradient.first(), Some(&Rgb565::BLACK));
    assert_eq!(gradient.last(), Some(&Rgb565::WHITE));
    assert_eq!(
        gradient,
        Rgb565::gradient(&[Rgb565::BLACK, Rgb565::WHITE], 256)
    );
}

#[test]
fn gradient_of_two_colors_interpolates_each_step() {
    let (from, to) = (Rgb565::new(3, 60, 7), Rgb565::new(29, 2, 31));
    for steps in 2..=256usize {
        let gradient = Rgb565::gradient(&[from, to], steps);
        assert_eq!(gradient.len(), steps);
        for (i, color) in gradient.iter().enumerate() {
            let t = i as f32 / (steps - 1) as f32;
            assert_eq!(*color, Rgb565::interpolate(from, to, t), "{i}/{steps}");
        }
    }
}

#[test]
fn gradient_with_one_entry_is_the_first_color() {
    assert_eq!(Rgb565::gradient(&RGB, 1).as_slice(), [Rgb565::RED]);
}

#[test]
fn gradient_with_more_colors_than_entries_keeps_the_ends() {
    let mut colors = [Rgb565::BLACK; 1000];
    colors[0] = Rgb565::RED;
    colors[999] = Rgb565::BLUE;
    for steps in [2, 256, 300] {
        let gradient = Rgb565::gradient(&colors, steps);
        assert_eq!(gradient.first(), Some(&Rgb565::RED), "steps {steps}");
        assert_eq!(gradient.last(), Some(&Rgb565::BLUE), "steps {steps}");
    }
}
