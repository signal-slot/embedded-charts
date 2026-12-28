//! Regression tests for defects in `embedded_charts::animation`.
#![cfg(feature = "animations")]

use embedded_charts::animation::{
    ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator, TimeBasedProgress,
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

/// Ordinary inputs give exactly what the previous `i32` formula gave. At
/// progress 1.0 that holds only where the old result was the target: the end
/// value is now exact.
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
                let back = old(to, from, progress);
                if progress == 1.0 && (expected != to || back != from) {
                    continue;
                }
                assert_eq!(
                    from.interpolate(to, progress),
                    Some(expected),
                    "{from} -> {to} at {progress}"
                );
                assert_eq!(
                    IntPoint::new(from, to).interpolate(IntPoint::new(to, from), progress),
                    Some(IntPoint::new(expected, back)),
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

// --- millisecond clock wrap ------------------------------------------------

const HALF: u32 = u32::MAX / 2;

#[test]
fn progress_and_completion_cross_the_clock_wrap() {
    let start = u32::MAX - 249;
    let mut calc = TimeBasedProgress::new(1000);
    assert_eq!(calc.progress_from_time(&clock(start)), 0);
    assert_eq!(calc.progress_from_time(&clock(250)), 50);
    assert!(!calc.is_complete(&clock(250)));
    assert!(calc.is_complete(&clock(750)));
    assert_eq!(calc.progress_from_time(&clock(750)), 100);
}

#[test]
fn looping_progress_crosses_the_clock_wrap() {
    let mut calc = TimeBasedProgress::new_looping(1000);
    assert_eq!(calc.progress_from_time(&clock(u32::MAX - 249)), 0);
    assert_eq!(calc.progress_from_time(&clock(1000)), 25);
}

#[test]
fn clock_set_backwards_counts_as_no_time() {
    let mut calc = TimeBasedProgress::new(1000);
    assert_eq!(calc.progress_from_time(&clock(5000)), 0);
    assert_eq!(calc.progress_from_time(&clock(4000)), 0);
    assert!(!calc.is_complete(&clock(4000)));
}

#[test]
fn finished_animation_stays_finished_after_half_the_clock_range() {
    let mut calc = TimeBasedProgress::new(1000);
    assert_eq!(calc.progress_from_time(&clock(10)), 0);
    assert_eq!(calc.progress_from_time(&clock(1010)), 100);
    for now in [HALF + 100, u32::MAX, 5, 10] {
        assert_eq!(calc.progress_from_time(&clock(now)), 100, "at {now}");
        assert!(calc.is_complete(&clock(now)), "at {now}");
    }
}

#[test]
fn reset_and_longer_duration_restart_a_finished_animation() {
    let mut calc = TimeBasedProgress::new(1000);
    calc.progress_from_time(&clock(0));
    calc.progress_from_time(&clock(1000));

    calc.set_duration_ms(500);
    assert!(calc.is_complete(&clock(1000)));

    calc.set_duration_ms(4000);
    assert!(!calc.is_complete(&clock(1000)));
    assert_eq!(calc.progress_from_time(&clock(1000)), 25);

    assert_eq!(calc.progress_from_time(&clock(4000)), 100);
    calc.reset();
    assert!(!calc.is_complete(&clock(4000)));
    assert_eq!(calc.progress_from_time(&clock(4000)), 0);
    assert_eq!(calc.progress_from_time(&clock(5000)), 25);
}

/// A looping animation that is polled regularly keeps its phase for as long as
/// it runs, here over more than two wraps of the clock.
#[test]
fn looping_animation_keeps_running_past_half_the_clock_range() {
    const STEP: u32 = 86_400_007; // about a day
    let mut calc = TimeBasedProgress::new_looping(1000);
    let start = u32::MAX - 10;
    calc.progress_from_time(&clock(start));
    for i in 1..=120u64 {
        let elapsed = i * u64::from(STEP);
        let now = start.wrapping_add(elapsed as u32);
        let expected = ((elapsed % 1000) / 10) as u8;
        let actual = calc.progress_from_time(&clock(now));
        assert!(actual.abs_diff(expected) <= 1, "day {i}: {actual}");
    }
}

#[test]
fn looping_switched_to_one_shot_after_a_long_run_is_finished() {
    let mut calc = TimeBasedProgress::new_looping(1000);
    calc.progress_from_time(&clock(0));
    calc.progress_from_time(&clock(HALF - 5));
    calc.set_looping(false);
    assert!(calc.is_complete(&clock(HALF)));
    assert_eq!(calc.progress_from_time(&clock(HALF)), 100);
}

// --- progress above 100 ----------------------------------------------------

#[test]
fn chart_animator_clamps_progress_to_100() {
    for easing in [
        EasingFunction::Linear,
        EasingFunction::EaseIn,
        EasingFunction::EaseOut,
        EasingFunction::EaseInOut,
    ] {
        let animator = ChartAnimator::new(0.0f32, 16.0, easing);
        for progress in [101, 200, 255] {
            assert_eq!(animator.value_at(progress), Some(16.0), "{easing:?}");
            let mut out = -1.0f32;
            assert!(animator.value_into(progress, &mut out));
            assert_eq!(out, 16.0, "{easing:?}");
        }
    }
}
