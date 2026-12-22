//! Edge cases of `ColorUtils::from_hex`.
#![cfg(feature = "color-support")]

use embedded_charts::style::colors::ColorUtils;
use embedded_graphics::pixelcolor::Rgb565;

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
