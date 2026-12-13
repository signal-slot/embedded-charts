//! Pins colour and gradient outputs of `src/style` (FNV-1a hashes), so any
//! change to stack temporaries in those paths must keep the output identical.
#![cfg(all(feature = "floating-point", feature = "color-support"))]

use embedded_charts::style::colors::ColorInterpolation;
use embedded_charts::style::gradient::{GradientDirection, LinearGradient};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
use embedded_graphics::prelude::*;

fn fnv(h: &mut u64, v: u64) {
    for i in 0..8 {
        *h ^= (v >> (i * 8)) & 0xFF;
        *h = h.wrapping_mul(0x100000001b3);
    }
}

fn hash_colors(colors: &[Rgb565]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    fnv(&mut h, colors.len() as u64);
    for c in colors {
        fnv(&mut h, c.into_storage() as u64);
    }
    h
}

fn gradient_hash(colors: &[Rgb565], steps: usize) -> u64 {
    hash_colors(&Rgb565::gradient(colors, steps))
}

#[test]
fn gradient_outputs_are_stable() {
    let three = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE];
    let two = [Rgb565::BLACK, Rgb565::WHITE];
    let one = [Rgb565::CYAN];

    // Lengths are exact; hashes pin every colour produced.
    assert_eq!(Rgb565::gradient(&three, 7).len(), 7);
    assert_eq!(Rgb565::gradient(&two, 300).len(), 256);
    assert_eq!(Rgb565::gradient(&one, 300).len(), 256);
    assert!(Rgb565::gradient(&two, 0).is_empty());
    assert!(Rgb565::gradient(&[], 5).is_empty());

    let got = [
        gradient_hash(&three, 7),
        gradient_hash(&two, 256),
        gradient_hash(&three, 100),
        gradient_hash(&one, 5),
        gradient_hash(&two, 1),
        gradient_hash(&three, 300),
    ];
    println!("{:#x?}", got);
    assert_eq!(got, EXPECTED_GRADIENTS);
}

#[test]
fn linear_gradient_color_at_is_stable() {
    let mut g = LinearGradient::<Rgb565, 4>::new(GradientDirection::Horizontal);
    g.add_stop(0.0, Rgb565::RED).unwrap();
    g.add_stop(0.4, Rgb565::GREEN).unwrap();
    g.add_stop(1.0, Rgb565::BLUE).unwrap();
    let mut samples = [Rgb565::BLACK; 101];
    for (i, s) in samples.iter_mut().enumerate() {
        *s = g.color_at(i as f32 / 100.0).unwrap();
    }
    let h = hash_colors(&samples);
    println!("{h:#x}");
    assert_eq!(h, EXPECTED_LINEAR);
}

const EXPECTED_GRADIENTS: [u64; 6] = [
    0xd0ecb439282314f2,
    0x5abcd81b3cb64725,
    0xcfb277c1502db372,
    0xb3bf6a2b487b4086,
    0x392209f14dea4c24,
    0x8484b47bac94e9ec,
];
const EXPECTED_LINEAR: u64 = 806117878770692829;
