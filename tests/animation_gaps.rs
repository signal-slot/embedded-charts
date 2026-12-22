//! Behaviour of `src/animation.rs` that a mutation survey found unchecked by
//! the other animation tests.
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
