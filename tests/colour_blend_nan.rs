//! `Rgb565::interpolate`: a NaN factor gives the first colour, and every other
//! factor is clamped to 0..=1 and blended as before.

#![cfg(feature = "color-support")]

use embedded_charts::style::ColorInterpolation;
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
};

const FROM: Rgb565 = Rgb565::new(3, 50, 29);
const TO: Rgb565 = Rgb565::new(30, 7, 2);
const PAIRS: [(Rgb565, Rgb565); 4] = [
    (Rgb565::RED, Rgb565::RED),
    (Rgb565::WHITE, Rgb565::WHITE),
    (FROM, TO),
    (TO, FROM),
];

fn blend(from: Rgb565, to: Rgb565, t: f32) -> Rgb565 {
    <Rgb565 as ColorInterpolation<Rgb565>>::interpolate(from, to, t)
}

#[test]
fn nan_gives_the_first_colour() {
    for (from, to) in PAIRS {
        for t in [f32::NAN, -f32::NAN] {
            assert_eq!(blend(from, to, t), from, "{from:?} -> {to:?} at {t}");
        }
    }
}

#[test]
fn factors_outside_the_range_are_clamped() {
    for (from, to) in PAIRS {
        for t in [-0.0, -1e-9, -0.5, -1.0, f32::MIN, f32::NEG_INFINITY] {
            assert_eq!(blend(from, to, t), from, "{from:?} -> {to:?} at {t}");
        }
        for t in [1.0, 1.000_001, 2.0, f32::MAX, f32::INFINITY] {
            assert_eq!(blend(from, to, t), to, "{from:?} -> {to:?} at {t}");
        }
    }
}

#[test]
fn factors_inside_the_range_truncate_each_channel() {
    let channel = |a: u8, b: u8, t: f32| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) as u8;
    let raw = |v: u16| Rgb565::from(RawU16::new(v));
    for (a, b) in [(0x0000, 0xFFFF), (0xFFFF, 0x0000), (0x1E5D, 0xF0E2)] {
        let (from, to) = (raw(a), raw(b));
        for i in 0..=1000 {
            let t = i as f32 / 1000.0;
            let expected = Rgb565::new(
                channel(from.r(), to.r(), t),
                channel(from.g(), to.g(), t),
                channel(from.b(), to.b(), t),
            );
            assert_eq!(blend(from, to, t), expected, "{from:?} -> {to:?} at {t}");
        }
    }
}
