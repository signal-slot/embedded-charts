//! Tests for behaviour of the animation and time code that a mutation test
//! found unchecked.
#![cfg(feature = "animations")]

use embedded_charts::animation::{EasingFunction, MultiStateAnimator, TimeBasedProgress};
use embedded_charts::heapless::Vec;
use embedded_charts::time::ManualTimeProvider;

#[test]
fn keyframes_with_equal_progress_keep_their_insertion_order() {
    let mut animator: MultiStateAnimator<f32, 4> = MultiStateAnimator::new();
    for (progress, state) in [(0, 0.0), (50, 10.0), (50, 20.0)] {
        animator
            .add_keyframe(progress, state, EasingFunction::Linear)
            .unwrap();
    }

    // The segment before progress 50 ends at the keyframe added first, and the
    // one added last holds from there on.
    assert_eq!(animator.value_at(25), Some(5.0));
    assert_eq!(animator.value_at(50), Some(20.0));
}

#[test]
fn state_before_the_first_keyframe_is_returned_unchanged() {
    let first: Vec<f32, 4> = Vec::from_slice(&[1.0, 2.0, 3.0]).unwrap();
    let second: Vec<f32, 4> = Vec::from_slice(&[5.0]).unwrap();
    let mut animator: MultiStateAnimator<Vec<f32, 4>, 2> = MultiStateAnimator::new();
    animator
        .add_keyframe(10, first.clone(), EasingFunction::Linear)
        .unwrap();
    animator
        .add_keyframe(20, second, EasingFunction::Linear)
        .unwrap();

    assert_eq!(animator.value_at(5), Some(first.clone()));
    let mut out = Vec::new();
    assert!(animator.value_into(5, &mut out));
    assert_eq!(out, first);
}

/// The polls are 900,000,000 ms (about 10.4 days) apart, within the documented
/// 12 days, and reach past half the range of the millisecond clock.
#[test]
fn long_loop_keeps_its_phase_when_polled_within_12_days() {
    let mut clock = ManualTimeProvider::new();
    let mut calc = TimeBasedProgress::new_looping(1_000_000_000);
    assert_eq!(calc.progress_from_time(&clock), 0);

    for (now_ms, progress) in [(900_000_000, 90), (1_800_000_000, 80), (2_700_000_000, 70)] {
        clock.set_time_ms(now_ms);
        assert_eq!(calc.progress_from_time(&clock), progress, "at {now_ms} ms");
    }
}

#[cfg(feature = "std")]
#[test]
fn std_time_provider_reports_microseconds() {
    use embedded_charts::time::{StdTimeProvider, TimeProvider};

    let mut provider = StdTimeProvider::new();
    std::thread::sleep(std::time::Duration::from_millis(10));
    assert!(provider.current_time_us() >= 10_000);

    provider.update_last_time_us(123_456);
    assert_eq!(provider.last_time_us(), 123_456);
}
