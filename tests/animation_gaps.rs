//! Behaviour of `src/animation.rs` that mutation surveys found unchecked by
//! the other animation tests, including limits: extrapolation, adjacent
//! keyframes, a full animator, and the `TimeBasedProgress` rules around the
//! millisecond clock.
//!
//! The animation code is plain `f32` arithmetic and every expected value is
//! exactly representable, so the comparisons are exact on every math backend.

#![cfg(feature = "animations")]

use embedded_charts::animation::{
    ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator, TimeBasedProgress,
};
use embedded_charts::data::point::IntPoint;
use embedded_charts::error::{ChartError, DataError};
use embedded_charts::time::ManualTimeProvider;

/// A state whose interpolation always fails.
#[derive(Debug, Clone, PartialEq)]
struct Uninterpolatable;

impl Interpolatable for Uninterpolatable {
    fn interpolate(self, _other: Self, _progress: f32) -> Option<Self> {
        None
    }
}

fn linear_animator<const N: usize>(keyframes: &[(u8, f32)]) -> MultiStateAnimator<f32, N> {
    let mut animator = MultiStateAnimator::new();
    for &(progress, state) in keyframes {
        animator
            .add_keyframe(progress, state, EasingFunction::Linear)
            .unwrap();
    }
    animator
}

#[test]
fn ease_in_out_second_half() {
    assert_eq!(EasingFunction::EaseInOut.apply(0.625), 0.71875);
}

#[test]
fn int_point_interpolates_from_a_non_zero_start() {
    let mid = IntPoint::new(10, 100).interpolate(IntPoint::new(20, 200), 0.5);
    assert_eq!(mid, Some(IntPoint::new(15, 150)));
}

#[test]
fn two_state_value_into_past_100_matches_value_at() {
    let animator = ChartAnimator::new(0.0f32, 10.0, EasingFunction::Linear);
    let mut out = -1.0;
    assert!(animator.value_into(200, &mut out));
    assert_eq!(out, 10.0);
    assert_eq!(animator.value_at(200), Some(10.0));
}

#[test]
fn two_state_reports_failed_interpolation() {
    let animator = ChartAnimator::new(Uninterpolatable, Uninterpolatable, EasingFunction::Linear);
    assert_eq!(animator.value_at(50), None);
    assert!(!animator.value_into(50, &mut Uninterpolatable));
}

#[test]
fn multi_state_reports_failed_interpolation() {
    let mut animator = MultiStateAnimator::<Uninterpolatable, 2>::new();
    for progress in [0, 100] {
        animator
            .add_keyframe(progress, Uninterpolatable, EasingFunction::Linear)
            .unwrap();
    }
    assert_eq!(animator.value_at(50), None);
    assert!(!animator.value_into(50, &mut Uninterpolatable));
}

#[test]
fn keyframes_with_equal_progress_keep_insertion_order() {
    let animator = linear_animator::<3>(&[(0, 0.0), (50, 1.0), (50, 2.0)]);
    assert_eq!(animator.value_at(50), Some(2.0));
}

#[test]
fn keyframes_added_out_of_order_are_fully_sorted() {
    let animator = linear_animator::<3>(&[(50, 10.0), (100, 30.0), (0, 0.0)]);
    assert_eq!(animator.value_at(25), Some(5.0));
    assert_eq!(animator.value_at(75), Some(20.0));
}

#[test]
fn vector_before_first_keyframe_keeps_its_own_length() {
    type Values = heapless::Vec<f32, 4>;
    let first = Values::from_slice(&[1.0, 2.0, 3.0]).unwrap();
    let second = Values::from_slice(&[5.0]).unwrap();

    let mut animator = MultiStateAnimator::<Values, 2>::new();
    animator
        .add_keyframe(20, first.clone(), EasingFunction::Linear)
        .unwrap();
    animator
        .add_keyframe(60, second, EasingFunction::Linear)
        .unwrap();

    assert_eq!(animator.value_at(0), Some(first));
}

#[test]
fn full_multi_state_animator_returns_buffer_full() {
    let mut animator = linear_animator::<1>(&[(0, 0.0)]);
    let result = animator.add_keyframe(100, 1.0, EasingFunction::Linear);
    assert!(
        matches!(result, Err(ChartError::DataError(DataError::BufferFull))),
        "{result:?}"
    );
}

#[test]
fn short_looping_timeline_agrees_between_time_and_elapsed() {
    let mut clock = ManualTimeProvider::new();
    let mut timeline = TimeBasedProgress::new_looping(3);
    assert_eq!(timeline.progress_from_time(&clock), 0);
    clock.advance_ms(2);
    assert_eq!(timeline.progress_from_time(&clock), 66);
    assert_eq!(timeline.progress_from_elapsed(2), 66);
}

#[test]
fn zero_duration_timeline_is_complete_at_once() {
    let clock = ManualTimeProvider::new();
    let mut timeline = TimeBasedProgress::new(0);
    assert_eq!(timeline.progress_from_elapsed(0), 100);
    assert_eq!(timeline.progress_from_time(&clock), 0);
    assert_eq!(timeline.progress_from_time(&clock), 100);
}

#[test]
fn reset_keeps_a_timeline_looping() {
    let clock = ManualTimeProvider::new();
    let mut timeline = TimeBasedProgress::new_looping(100);
    timeline.progress_from_time(&clock);
    timeline.reset();
    assert!(timeline.is_looping());
    assert_eq!(timeline.progress_from_elapsed(150), 50);
}

/// The longest time from the start that the clock can tell.
const HALF_RANGE: u32 = u32::MAX / 2;

fn clock_at(ms: u32) -> ManualTimeProvider {
    let mut clock = ManualTimeProvider::new();
    clock.set_time_ms(ms);
    clock
}

#[test]
fn f32_interpolation_extrapolates_outside_the_unit_range() {
    assert_eq!(10.0f32.interpolate(20.0, 2.0), Some(30.0));
    assert_eq!(10.0f32.interpolate(20.0, -0.5), Some(5.0));
}

#[test]
fn keyframes_one_percent_apart_are_still_interpolated() {
    type Values = heapless::Vec<f32, 4>;
    let mut animator = MultiStateAnimator::<Values, 2>::new();
    for (progress, values) in [(10, &[1.0, 2.0, 3.0][..]), (11, &[5.0])] {
        let values = Values::from_slice(values).unwrap();
        animator
            .add_keyframe(progress, values, EasingFunction::Linear)
            .unwrap();
    }

    // At the first of the pair this is an interpolation at 0, so the result
    // has the shorter length, as between any two keyframes.
    assert_eq!(animator.value_at(10).unwrap(), [1.0]);
    let mut out = Values::new();
    assert!(animator.value_into(10, &mut out));
    assert_eq!(out, [1.0]);
}

#[test]
fn animator_filled_to_capacity_keeps_every_keyframe() {
    let keyframes = [0u8, 10, 20, 30, 40, 50, 60, 70];
    let mut animator = MultiStateAnimator::<f32, 8>::new();
    for progress in keyframes.into_iter().rev() {
        animator
            .add_keyframe(progress, f32::from(progress), EasingFunction::Linear)
            .unwrap();
    }

    assert_eq!(animator.keyframe_count(), 8);
    for progress in keyframes {
        assert_eq!(animator.value_at(progress), Some(f32::from(progress)));
    }
}

/// The documented limit: a loop polled at least every 12 days keeps its phase,
/// here with 1e9 ms (11.6 days) between polls over three wraps of the clock.
#[test]
fn loop_polled_every_eleven_days_keeps_its_phase() {
    let start = u32::MAX - 10;
    let mut timeline = TimeBasedProgress::new_looping(1000);
    timeline.progress_from_time(&clock_at(start));

    // The first poll makes the later ones fall between the multiples of the
    // step. Every elapsed time is half way through a cycle.
    let first = 400_000_500u64;
    for i in 0..13u64 {
        let elapsed = first + i * 1_000_000_000;
        let now = start.wrapping_add(elapsed as u32);
        assert_eq!(
            timeline.progress_from_time(&clock_at(now)),
            50,
            "{elapsed} ms after the start"
        );
    }
}

#[test]
fn zero_duration_is_not_complete_before_it_starts() {
    assert!(!TimeBasedProgress::new(0).is_complete(&clock_at(0)));
}

#[test]
fn keeping_or_shortening_the_duration_keeps_an_animation_finished() {
    let start = u32::MAX - 499;
    let mut timeline = TimeBasedProgress::new(1000);
    timeline.progress_from_time(&clock_at(start));
    assert_eq!(timeline.progress_from_time(&clock_at(500)), 100);

    // More than half the clock range after the start only the memory of having
    // finished can tell that the animation is over.
    let late = clock_at(start.wrapping_add(HALF_RANGE + 100));
    for duration in [1000, 400] {
        timeline.set_duration_ms(duration);
        assert!(timeline.is_complete(&late), "duration {duration}");
        assert_eq!(timeline.progress_from_time(&late), 100);
    }
}

#[test]
fn time_since_the_start_is_counted_up_to_half_the_clock_range() {
    let start = u32::MAX - 99;
    let last_counted = clock_at(start.wrapping_add(HALF_RANGE));
    let first_ignored = clock_at(start.wrapping_add(HALF_RANGE + 1));

    let mut longest = TimeBasedProgress::new(HALF_RANGE);
    longest.progress_from_time(&clock_at(start));
    assert!(longest.is_complete(&last_counted));

    let mut short = TimeBasedProgress::new(1000);
    short.progress_from_time(&clock_at(start));
    assert!(!short.is_complete(&first_ignored));
    assert_eq!(short.progress_from_time(&first_ignored), 0);
}
