//! Regression tests for defects in `embedded_charts::animation`.
#![cfg(feature = "animations")]

use embedded_charts::animation::{
    EasingFunction, Interpolatable, MultiStateAnimator, TimeBasedProgress,
};
use embedded_charts::data::IntPoint;
use embedded_charts::time::ManualTimeProvider;

fn clock(ms: u32) -> ManualTimeProvider {
    let mut clock = ManualTimeProvider::new();
    clock.set_time_ms(ms);
    clock
}

// --- keyframe easing order -------------------------------------------------

#[test]
fn easing_follows_its_keyframe_when_added_out_of_order() {
    let mut animator: MultiStateAnimator<f32, 4> = MultiStateAnimator::new();
    animator
        .add_keyframe(100, 100.0, EasingFunction::EaseIn)
        .unwrap();
    animator
        .add_keyframe(0, 0.0, EasingFunction::Linear)
        .unwrap();

    assert_eq!(animator.value_at(50), Some(25.0));
}

#[test]
fn insertion_order_does_not_change_the_animation() {
    let keyframes = [
        (0u8, 0.0f32, EasingFunction::Linear),
        (25, 16.0, EasingFunction::EaseIn),
        (50, 32.0, EasingFunction::EaseOut),
        (100, 64.0, EasingFunction::EaseInOut),
    ];
    let mut sorted: MultiStateAnimator<f32, 4> = MultiStateAnimator::new();
    for (progress, state, easing) in keyframes {
        sorted.add_keyframe(progress, state, easing).unwrap();
    }
    for order in [[3, 2, 1, 0], [2, 0, 3, 1], [1, 3, 0, 2]] {
        let mut shuffled: MultiStateAnimator<f32, 4> = MultiStateAnimator::new();
        for i in order {
            let (progress, state, easing) = keyframes[i];
            shuffled.add_keyframe(progress, state, easing).unwrap();
        }
        for progress in 0..=100 {
            assert_eq!(shuffled.value_at(progress), sorted.value_at(progress));
        }
    }
}

#[test]
fn rejected_keyframe_leaves_the_easings_alone() {
    let mut animator: MultiStateAnimator<f32, 2> = MultiStateAnimator::new();
    animator
        .add_keyframe(100, 100.0, EasingFunction::EaseIn)
        .unwrap();
    animator
        .add_keyframe(0, 0.0, EasingFunction::Linear)
        .unwrap();
    assert!(animator
        .add_keyframe(50, 9.0, EasingFunction::EaseOut)
        .is_err());
    assert_eq!(animator.keyframe_count(), 2);
    assert_eq!(animator.value_at(50), Some(25.0));
}

// --- integer interpolation -------------------------------------------------

#[test]
fn i32_interpolation_over_wide_ranges_does_not_overflow() {
    assert_eq!(i32::MIN.interpolate(i32::MAX, 0.0), Some(i32::MIN));
    assert_eq!(i32::MIN.interpolate(i32::MAX, 0.5), Some(0));
    assert_eq!(i32::MIN.interpolate(i32::MAX, 1.0), Some(i32::MAX));
    assert_eq!(i32::MAX.interpolate(i32::MIN, 0.0), Some(i32::MAX));
    assert_eq!(i32::MAX.interpolate(i32::MIN, 1.0), Some(i32::MIN));
}

#[test]
fn i32_interpolation_outside_the_range_saturates() {
    assert_eq!(0i32.interpolate(i32::MAX, 2.0), Some(i32::MAX));
    assert_eq!(0i32.interpolate(i32::MIN, 2.0), Some(i32::MIN));
    assert_eq!(10i32.interpolate(20, f32::INFINITY), Some(i32::MAX));
    assert_eq!((-10i32).interpolate(-20, f32::INFINITY), Some(i32::MIN));
}

#[test]
fn int_point_interpolation_over_wide_ranges_does_not_overflow() {
    let from = IntPoint::new(i32::MIN, i32::MAX);
    let to = IntPoint::new(i32::MAX, i32::MIN);
    assert_eq!(from.interpolate(to, 0.0), Some(from));
    assert_eq!(from.interpolate(to, 0.5), Some(IntPoint::new(0, -1)));
    assert_eq!(from.interpolate(to, 1.0), Some(to));
}

/// Ordinary inputs give exactly what the previous `i32` formula gave.
#[test]
fn ordinary_integer_results_match_the_old_formula() {
    fn old(from: i32, to: i32, progress: f32) -> i32 {
        from + ((to - from) as f32 * progress) as i32
    }

    const VALUES: [i32; 19] = [
        -1_000_000_000,
        -100_000_001,
        -16_777_217,
        -65_536,
        -1000,
        -101,
        -7,
        -1,
        0,
        1,
        3,
        10,
        99,
        320,
        4097,
        65_535,
        16_777_219,
        123_456_789,
        1_000_000_000,
    ];
    let easings = [
        EasingFunction::Linear,
        EasingFunction::EaseIn,
        EasingFunction::EaseOut,
        EasingFunction::EaseInOut,
    ];
    let mut progresses = [0.0f32; 101 * 4 + 3];
    for (i, progress) in progresses.iter_mut().enumerate().take(101 * 4) {
        *progress = easings[i / 101].apply((i % 101) as f32 / 100.0);
    }
    progresses[404..].copy_from_slice(&[-0.5, 1.0 / 3.0, 1.5]);

    for from in VALUES {
        for to in VALUES {
            for progress in progresses {
                // Extrapolating past `i32` is not ordinary: the old formula
                // saturated the product before adding `from`.
                if ((to - from) as f32 * progress).abs() >= i32::MAX as f32 {
                    continue;
                }
                let expected = old(from, to, progress);
                assert_eq!(
                    from.interpolate(to, progress),
                    Some(expected),
                    "{from} -> {to} at {progress}"
                );
                assert_eq!(
                    IntPoint::new(from, to).interpolate(IntPoint::new(to, from), progress),
                    Some(IntPoint::new(expected, old(to, from, progress))),
                    "point {from} <-> {to} at {progress}"
                );
            }
        }
    }
}

// --- zero duration ---------------------------------------------------------

#[test]
fn looping_with_zero_duration_reports_complete_progress() {
    let calc = TimeBasedProgress::new_looping(0);
    assert_eq!(calc.progress_from_elapsed(0), 100);
    assert_eq!(calc.progress_from_elapsed(1234), 100);

    let mut calc = TimeBasedProgress::new_looping(0);
    assert_eq!(calc.progress_from_time(&clock(5)), 0);
    assert_eq!(calc.progress_from_time(&clock(5)), 100);
    assert_eq!(calc.progress_from_time(&clock(99)), 100);
    assert!(!calc.is_complete(&clock(99)));
}
