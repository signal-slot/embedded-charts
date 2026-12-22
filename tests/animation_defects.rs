//! Regression tests for defects in `embedded_charts::animation`.
#![cfg(feature = "animations")]

use embedded_charts::animation::{EasingFunction, MultiStateAnimator};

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
