//! End values of the interpolation and rounding of the time-based progress.
#![cfg(feature = "animations")]

use embedded_charts::animation::{
    ChartAnimator, EasingFunction, Interpolatable, TimeBasedProgress,
};
use embedded_charts::data::{IntPoint, Point2D, StaticDataSeries};
use embedded_charts::time::ManualTimeProvider;

const EASINGS: [EasingFunction; 4] = [
    EasingFunction::Linear,
    EasingFunction::EaseIn,
    EasingFunction::EaseOut,
    EasingFunction::EaseInOut,
];

fn clock(ms: u32) -> ManualTimeProvider {
    let mut clock = ManualTimeProvider::new();
    clock.set_time_ms(ms);
    clock
}

/// Pairs for which `from + (to - from)` is not `to`, or is not a number.
const F32_ENDS: [(f32, f32); 8] = [
    (-0.2, 0.1),
    (33_554_432.0, 1.0),
    (1e20, 1.0),
    (f32::MIN, f32::MAX),
    (0.0, f32::INFINITY),
    (f32::INFINITY, f32::INFINITY),
    (f32::NEG_INFINITY, 1.0),
    (2.0, f32::NAN),
];

fn assert_bits(actual: f32, expected: f32, from: f32, to: f32) {
    assert_eq!(
        actual.to_bits(),
        expected.to_bits(),
        "{from} -> {to}: {actual} instead of {expected}"
    );
}

#[test]
fn f32_ends_are_exact() {
    for (from, to) in F32_ENDS {
        for (from, to) in [(from, to), (to, from)] {
            assert_bits(from.interpolate(to, 0.0).unwrap(), from, from, to);
            assert_bits(from.interpolate(to, 1.0).unwrap(), to, from, to);
            for easing in EASINGS {
                let animator = ChartAnimator::new(from, to, easing);
                assert_bits(animator.value_at(0).unwrap(), from, from, to);
                assert_bits(animator.value_at(100).unwrap(), to, from, to);
            }
        }
    }
}

#[test]
fn point_vector_and_series_ends_are_exact() {
    let from = Point2D::new(-0.2, 1e20);
    let to = Point2D::new(0.1, 1.0);
    assert_eq!(from.interpolate(to, 1.0), Some(to));

    let from_vec: heapless::Vec<f32, 2> = heapless::Vec::from_slice(&[-0.2, 1e20]).unwrap();
    let to_vec: heapless::Vec<f32, 2> = heapless::Vec::from_slice(&[0.1, 1.0]).unwrap();
    assert_eq!(
        from_vec.clone().interpolate(to_vec.clone(), 1.0),
        Some(to_vec)
    );

    let mut from_series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    from_series.push(from).unwrap();
    let mut to_series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    to_series.push(to).unwrap();
    let end = from_series.interpolate(to_series, 1.0).unwrap();
    assert_eq!(end.as_slice(), &[to]);
}

#[test]
fn finite_ends_with_an_overflowing_difference_stay_finite() {
    assert_eq!(f32::MIN.interpolate(f32::MAX, 0.5), Some(0.0));
    assert_eq!(f32::MAX.interpolate(f32::MIN, 0.5), Some(0.0));
    for progress in 1..100u8 {
        let value = ChartAnimator::new(-2e38f32, 2e38, EasingFunction::Linear)
            .value_at(progress)
            .unwrap();
        assert!(value.is_finite(), "at {progress}: {value}");
    }
}

/// Strictly between the ends, ordinary input gives the bits of the old formula.
#[test]
fn f32_results_between_the_ends_are_unchanged() {
    let values = [-1e6f32, -3.5, -0.2, 0.0, 0.1, 7.0, 320.0, 33_554_432.0];
    for from in values {
        for to in values {
            for percent in 1..100u8 {
                let t = f32::from(percent) / 100.0;
                assert_bits(
                    from.interpolate(to, t).unwrap(),
                    from + (to - from) * t,
                    from,
                    to,
                );
            }
        }
    }
}

#[test]
fn integer_ends_are_exact_for_large_differences() {
    for (from, to) in [
        (0, 16_777_217),
        (0, 16_777_219),
        (i32::MIN, -1),
        (i32::MAX, 1),
    ] {
        assert_eq!(from.interpolate(to, 1.0), Some(to), "{from} -> {to}");
        let start = IntPoint::new(from, to);
        let end = IntPoint::new(to, from);
        assert_eq!(start.interpolate(end, 1.0), Some(end), "{from} <-> {to}");
        for easing in EASINGS {
            let animator = ChartAnimator::new(from, to, easing);
            assert_eq!(animator.value_at(100), Some(to), "{easing:?}");
        }
    }
}

#[test]
fn progress_is_rounded_down_exactly() {
    for (duration, elapsed, expected) in [
        (100, 53, 53),
        (16_777_217, 16_777_216, 99),
        (u32::MAX, u32::MAX - 1, 99),
    ] {
        let one_shot = TimeBasedProgress::new(duration);
        assert_eq!(one_shot.progress_from_elapsed(elapsed), expected);
        let looping = TimeBasedProgress::new_looping(duration);
        assert_eq!(looping.progress_from_elapsed(elapsed), expected);
    }
}

#[test]
fn progress_from_time_is_not_100_before_completion() {
    for mut calc in [
        TimeBasedProgress::new(16_777_217),
        TimeBasedProgress::new_looping(16_777_217),
    ] {
        calc.progress_from_time(&clock(0));
        assert_eq!(calc.progress_from_time(&clock(16_777_216)), 99);
        assert!(!calc.is_complete(&clock(16_777_216)));
    }

    // A duration that is never reached.
    let mut calc = TimeBasedProgress::new(1 << 31);
    calc.progress_from_time(&clock(0));
    assert_eq!(calc.progress_from_time(&clock(u32::MAX / 2)), 99);
}
