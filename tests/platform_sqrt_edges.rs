//! `GenericPlatform::fast_sqrt` on input outside the positive finite numbers,
//! and unchanged results inside them.

use embedded_charts::platform::{GenericPlatform, PlatformOptimized};

fn sqrt(x: f32) -> f32 {
    GenericPlatform::fast_sqrt(x)
}

#[test]
fn zero_and_negative_input_give_positive_zero() {
    for x in [
        0.0,
        -0.0,
        -f32::from_bits(1),
        -f32::MIN_POSITIVE,
        -1.0,
        -4.0,
        f32::MIN,
        f32::NEG_INFINITY,
    ] {
        assert_eq!(sqrt(x).to_bits(), 0.0f32.to_bits(), "fast_sqrt({x:e})");
    }
}

#[test]
fn infinity_passes_through() {
    assert_eq!(sqrt(f32::INFINITY), f32::INFINITY);
}

#[test]
fn nan_gives_nan() {
    // quiet and signalling payloads, with either sign bit
    for bits in [
        0x7fc0_0000,
        0x7f80_0001,
        0x7fff_ffff,
        0xffc0_0000,
        0xff80_0001,
        0xffff_ffff,
    ] {
        assert!(sqrt(f32::from_bits(bits)).is_nan(), "NaN bits {bits:#010x}");
    }
}

/// The formula `fast_sqrt` used before the edge cases were handled.
fn old_formula(x: f32) -> f32 {
    let i = x.to_bits();
    let i = 0x5f3759df - (i >> 1);
    let y = f32::from_bits(i);
    let y = y * (1.5 - 0.5 * x * y * y);
    x * y
}

#[test]
fn positive_finite_results_are_bit_identical() {
    fn check(bits: u32) {
        let x = f32::from_bits(bits);
        assert_eq!(
            sqrt(x).to_bits(),
            old_formula(x).to_bits(),
            "fast_sqrt({x:e}), bits {bits:#010x}"
        );
    }

    let max = f32::MAX.to_bits();
    let normal = f32::MIN_POSITIVE.to_bits();

    // the whole positive finite range, every 1009th bit pattern (about 2 million)
    (1..=max).step_by(1009).for_each(check);
    // every pattern next to the smallest subnormal, the smallest normal,
    // 1.0 and f32::MAX
    (1..=4096).for_each(check);
    (normal - 4096..=normal + 4096).for_each(check);
    (1.0f32.to_bits() - 4096..=1.0f32.to_bits() + 4096).for_each(check);
    (max - 4096..=max).for_each(check);
}
