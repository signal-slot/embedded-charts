//! `TimestampedPoint::interpolate`: `t` = 0.0 gives `self` and `t` = 1.0 gives
//! `other`, exactly, and a `t` in between stays between the two.
#![cfg(feature = "animations")]

use embedded_charts::data::{Interpolatable, TimestampedPoint};

/// Ends that rounding, overflow or a non-finite number can spoil.
const ENDS: [f32; 17] = [
    0.0,
    1.0,
    -1.0,
    0.1,
    0.7,
    10.0,
    1.0e8,
    -1.0e8,
    16_777_216.0,
    1.000_000_1,
    f32::MIN_POSITIVE,
    1.0e-45,
    f32::MAX,
    -f32::MAX,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::NAN,
];

/// Factors strictly between 0 and 1, up to the closest to either end.
const BETWEEN: [f32; 8] = [1.0e-45, 1.0e-7, 0.1, 0.25, 0.5, 0.75, 0.9, 0.999_999_94];

/// The interpolated timestamp and value, each from its own pair of ends.
fn interpolate(timestamp: (f32, f32), value: (f32, f32), t: f32) -> (f32, f32) {
    let from = TimestampedPoint::new(timestamp.0, value.0);
    let to = TimestampedPoint::new(timestamp.1, value.1);
    let point = from.interpolate(&to, t);
    (point.timestamp, point.value)
}

/// Every pair of ends, used for the timestamp as `(a, b)` and for the value as
/// `(b, a)`, so that a mix-up of the two shows.
fn pairs() -> impl Iterator<Item = (f32, f32)> {
    ENDS.into_iter()
        .flat_map(|a| ENDS.into_iter().map(move |b| (a, b)))
}

#[test]
fn t_zero_returns_self_and_t_one_returns_other() {
    for (a, b) in pairs() {
        let (timestamp, value) = interpolate((a, b), (b, a), 0.0);
        assert_eq!(
            (timestamp.to_bits(), value.to_bits()),
            (a.to_bits(), b.to_bits()),
            "from {a:e} to {b:e} at t = 0 gave {timestamp:e}, {value:e}"
        );

        let (timestamp, value) = interpolate((a, b), (b, a), 1.0);
        assert_eq!(
            (timestamp.to_bits(), value.to_bits()),
            (b.to_bits(), a.to_bits()),
            "from {a:e} to {b:e} at t = 1 gave {timestamp:e}, {value:e}"
        );
    }
}

#[test]
fn finite_ends_give_a_finite_result_between_them() {
    for (a, b) in pairs().filter(|(a, b)| a.is_finite() && b.is_finite()) {
        let range = a.min(b)..=a.max(b);
        for t in BETWEEN {
            let (timestamp, value) = interpolate((a, b), (b, a), t);
            // A NaN or infinite result is in no finite range.
            assert!(
                range.contains(&timestamp) && range.contains(&value),
                "from {a:e} to {b:e} at t = {t:e} gave {timestamp:e}, {value:e}"
            );
        }
    }
}

#[test]
fn equal_ends_give_that_number() {
    for a in ENDS.into_iter().filter(|a| a.is_finite()) {
        for t in BETWEEN {
            assert_eq!(interpolate((a, a), (a, a), t), (a, a), "{a:e} at t = {t:e}");
        }
    }
}

#[test]
fn halfway_between_the_extremes_is_zero() {
    let max = f32::MAX;
    assert_eq!(interpolate((-max, max), (max, -max), 0.5), (0.0, 0.0));
}

#[test]
fn ordinary_cases() {
    assert_eq!(
        interpolate((10.0, 30.0), (100.0, 500.0), 0.25),
        (15.0, 200.0)
    );
}

#[test]
fn t_outside_zero_to_one_extrapolates() {
    assert_eq!(interpolate((0.0, 10.0), (10.0, 0.0), 2.0), (20.0, -10.0));
    assert_eq!(interpolate((0.0, 10.0), (10.0, 0.0), -1.0), (-10.0, 20.0));

    // The distance between these ends overflows `f32`, the result does not.
    let ends = (-f32::MAX * 0.6, f32::MAX * 0.6);
    let (timestamp, value) = interpolate(ends, ends, 1.25);
    assert!(timestamp > ends.1 && timestamp.is_finite(), "{timestamp:e}");
    assert_eq!(timestamp, value);
}

#[test]
fn nan_t_gives_nan() {
    for ends in [(0.0, 10.0), (3.0, 3.0), (-f32::MAX, f32::MAX)] {
        let (timestamp, value) = interpolate(ends, ends, f32::NAN);
        assert!(timestamp.is_nan() && value.is_nan(), "{ends:?}");
    }
}
