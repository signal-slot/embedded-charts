//! Pins the exact observable behaviour of `src/animation.rs`: easing curves,
//! every `Interpolatable` implementation, `ChartAnimator`,
//! `MultiStateAnimator`, `StreamingAnimator` and `TimeBasedProgress`.
//!
//! These are guards for later changes that remove whole-state clones from the
//! animation paths. Nothing here touches the math backends: the animation code
//! is plain `f32` arithmetic, and every input and expected value below is
//! exactly representable, so all float comparisons are bit-exact on every
//! backend. Cases already covered by `animation_comprehensive.rs`,
//! `animation_integration_tests.rs` and `animation_interpolate_into.rs` (the
//! series types through `value_at`/`value_into`) are not repeated.

#![cfg(feature = "animations")]

use core::cell::Cell;
use embedded_charts::animation::{
    ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator, StreamingAnimator,
    TimeBasedProgress,
};
use embedded_charts::data::point::{IntPoint, Point2D};
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::time::TimeProvider;

type FVec<const N: usize> = heapless::Vec<f32, N>;

fn fvec<const N: usize>(values: &[f32]) -> FVec<N> {
    let mut v = FVec::<N>::new();
    for &x in values {
        v.push(x).unwrap();
    }
    v
}

fn assert_bits_eq(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert_eq!(a.to_bits(), e.to_bits(), "{actual:?} vs {expected:?}");
    }
}

fn assert_f32(actual: f32, expected: f32) {
    assert_eq!(
        actual.to_bits(),
        expected.to_bits(),
        "{actual} vs {expected}"
    );
}

// ---------------------------------------------------------------- easing

#[test]
fn easing_apply_pinned_for_every_variant() {
    let ts = [0.0f32, 0.25, 0.5, 0.75, 1.0];
    let cases: [(EasingFunction, [f32; 5]); 4] = [
        (EasingFunction::Linear, [0.0, 0.25, 0.5, 0.75, 1.0]),
        (EasingFunction::EaseIn, [0.0, 0.0625, 0.25, 0.5625, 1.0]),
        (EasingFunction::EaseOut, [0.0, 0.4375, 0.75, 0.9375, 1.0]),
        (EasingFunction::EaseInOut, [0.0, 0.125, 0.5, 0.875, 1.0]),
    ];
    for (easing, expected) in cases {
        let actual: [f32; 5] = ts.map(|t| easing.apply(t));
        assert_bits_eq(&actual, &expected);
    }
}

#[test]
fn easing_is_not_clamped_outside_unit_range() {
    assert_f32(EasingFunction::Linear.apply(2.0), 2.0);
    assert_f32(EasingFunction::EaseIn.apply(-2.0), 4.0);
    assert_f32(EasingFunction::EaseOut.apply(2.0), 0.0);
    // t >= 0.5 branch of EaseInOut: 1 - 2 * (1 - 2)^2
    assert_f32(EasingFunction::EaseInOut.apply(2.0), -1.0);
    // t < 0.5 branch: 2 * t * t
    assert_f32(EasingFunction::EaseInOut.apply(-1.0), 2.0);
}

// ------------------------------------------------------- Interpolatable

#[test]
fn interpolate_f32_and_i32() {
    assert_f32(10.0f32.interpolate(20.0, 0.25).unwrap(), 12.5);
    assert_f32(20.0f32.interpolate(10.0, 0.5).unwrap(), 15.0);
    assert_f32(1.0f32.interpolate(3.0, 0.0).unwrap(), 1.0);
    assert_f32(1.0f32.interpolate(3.0, 1.0).unwrap(), 3.0);

    assert_eq!(0i32.interpolate(10, 0.5), Some(5));
    // The scaled difference is truncated toward zero, not rounded.
    assert_eq!(0i32.interpolate(10, 0.25), Some(2));
    assert_eq!(0i32.interpolate(-10, 0.25), Some(-2));
    assert_eq!(10i32.interpolate(0, 0.75), Some(3));
    assert_eq!(5i32.interpolate(9, 1.0), Some(9));
    assert_eq!(5i32.interpolate(9, 0.0), Some(5));
}

#[test]
fn interpolate_points() {
    let p = Point2D::new(0.0, 10.0)
        .interpolate(Point2D::new(8.0, 2.0), 0.25)
        .unwrap();
    assert_f32(p.x, 2.0);
    assert_f32(p.y, 8.0);

    let q = IntPoint::new(0, 10)
        .interpolate(IntPoint::new(10, -10), 0.25)
        .unwrap();
    // 10 * 0.25 = 2.5 -> 2 ; -20 * 0.25 = -5 -> -5
    assert_eq!((q.x, q.y), (2, 5));

    let r = IntPoint::new(0, 0)
        .interpolate(IntPoint::new(-7, 7), 0.5)
        .unwrap();
    // truncation toward zero: -3.5 -> -3, 3.5 -> 3
    assert_eq!((r.x, r.y), (-3, 3));
}

#[test]
fn interpolate_static_series_truncates_to_shorter_and_drops_label() {
    let mut a = StaticDataSeries::<Point2D, 256>::with_label("from");
    a.push(Point2D::new(0.0, 0.0)).unwrap();
    a.push(Point2D::new(2.0, 4.0)).unwrap();
    a.push(Point2D::new(9.0, 9.0)).unwrap();
    let mut b = StaticDataSeries::<Point2D, 256>::new();
    b.push(Point2D::new(4.0, 8.0)).unwrap();
    b.push(Point2D::new(6.0, 0.0)).unwrap();

    let out = a.clone().interpolate(b.clone(), 0.5).unwrap();
    assert!(out.label().is_none());
    let pts: Vec<(f32, f32)> = out.as_slice().iter().map(|p| (p.x, p.y)).collect();
    assert_eq!(pts, vec![(2.0, 4.0), (4.0, 2.0)]);

    // Swapped lengths give the same shorter length.
    let out = b.interpolate(a, 0.25).unwrap();
    assert_eq!(out.as_slice().len(), 2);

    let empty = StaticDataSeries::<Point2D, 256>::new();
    let out = empty
        .clone()
        .interpolate(StaticDataSeries::<Point2D, 256>::new(), 0.5)
        .unwrap();
    assert!(out.as_slice().is_empty());
}

#[test]
fn interpolate_heapless_vec_equal_and_unequal_lengths() {
    let a: FVec<8> = fvec(&[0.0, 10.0, 20.0]);
    let b: FVec<8> = fvec(&[4.0, 20.0, 0.0]);
    let out = a.clone().interpolate(b.clone(), 0.25).unwrap();
    assert_bits_eq(&out, &[1.0, 12.5, 15.0]);

    // Progress endpoints.
    assert_bits_eq(
        &a.clone().interpolate(b.clone(), 0.0).unwrap(),
        &[0.0, 10.0, 20.0],
    );
    assert_bits_eq(
        &a.clone().interpolate(b.clone(), 1.0).unwrap(),
        &[4.0, 20.0, 0.0],
    );

    // Unequal lengths: result has the shorter length, either way round.
    let short: FVec<8> = fvec(&[100.0, 200.0]);
    assert_bits_eq(
        &a.clone().interpolate(short.clone(), 0.5).unwrap(),
        &[50.0, 105.0],
    );
    assert_bits_eq(&short.interpolate(a, 0.5).unwrap(), &[50.0, 105.0]);

    // Empty on either side gives an empty result.
    let empty = FVec::<8>::new();
    assert!(b.interpolate(empty, 0.5).unwrap().is_empty());
}

#[test]
fn interpolate_into_matches_interpolate_and_overwrites_out() {
    let a: FVec<8> = fvec(&[0.0, 10.0, 20.0]);
    let b: FVec<8> = fvec(&[4.0, 20.0]);
    let mut out: FVec<8> = fvec(&[9.0, 9.0, 9.0, 9.0, 9.0]);
    assert!(a.interpolate_into(&b, 0.5, &mut out));
    assert_bits_eq(&out, &[2.0, 15.0]);

    // Default (clone-based) implementation for the scalar types.
    let mut f = 0.0f32;
    assert!(10.0f32.interpolate_into(&20.0, 0.5, &mut f));
    assert_f32(f, 15.0);
    let mut i = 0i32;
    assert!(0i32.interpolate_into(&10, 0.25, &mut i));
    assert_eq!(i, 2);
}

// --------------------------------------------------------- ChartAnimator

#[test]
fn chart_animator_value_at_all_easings_f32() {
    // progress 0, 25, 50, 75, 100 over 0.0 -> 16.0
    let progresses = [0u8, 25, 50, 75, 100];
    let cases: [(EasingFunction, [f32; 5]); 4] = [
        (EasingFunction::Linear, [0.0, 4.0, 8.0, 12.0, 16.0]),
        (EasingFunction::EaseIn, [0.0, 1.0, 4.0, 9.0, 16.0]),
        (EasingFunction::EaseOut, [0.0, 7.0, 12.0, 15.0, 16.0]),
        (EasingFunction::EaseInOut, [0.0, 2.0, 8.0, 14.0, 16.0]),
    ];
    for (easing, expected) in cases {
        let anim = ChartAnimator::new(0.0f32, 16.0, easing);
        let actual = progresses.map(|p| anim.value_at(p).unwrap());
        assert_bits_eq(&actual, &expected);
        for (p, e) in progresses.iter().zip(expected) {
            let mut out = -1.0f32;
            assert!(anim.value_into(*p, &mut out));
            assert_f32(out, e);
        }
    }
}

#[test]
fn chart_animator_progress_above_100_extrapolates() {
    let anim = ChartAnimator::new(0.0f32, 10.0, EasingFunction::Linear);
    assert_f32(anim.value_at(200).unwrap(), 20.0);
    assert_f32(anim.value_at(255).unwrap(), 25.5);
}

#[test]
fn chart_animator_setters_and_getters() {
    let mut anim = ChartAnimator::new(0.0f32, 10.0, EasingFunction::Linear);
    assert_f32(anim.from_state(), 0.0);
    assert_f32(anim.to_state(), 10.0);
    assert_eq!(anim.easing(), EasingFunction::Linear);

    anim.set_target(20.0);
    assert_f32(anim.from_state(), 0.0);
    assert_f32(anim.to_state(), 20.0);
    assert_f32(anim.value_at(50).unwrap(), 10.0);

    anim.set_states(100.0, 200.0);
    assert_f32(anim.from_state(), 100.0);
    assert_f32(anim.to_state(), 200.0);
    assert_f32(anim.value_at(25).unwrap(), 125.0);

    anim.set_easing(EasingFunction::EaseIn);
    assert_eq!(anim.easing(), EasingFunction::EaseIn);
    assert_f32(anim.value_at(50).unwrap(), 125.0);
    assert_f32(anim.value_at(100).unwrap(), 200.0);
}

#[test]
fn chart_animator_heapless_vec_states() {
    let from: FVec<4> = fvec(&[0.0, 8.0]);
    let to: FVec<4> = fvec(&[8.0, 0.0, 5.0]);
    let mut anim = ChartAnimator::new(from.clone(), to.clone(), EasingFunction::EaseIn);

    assert_bits_eq(&anim.value_at(50).unwrap(), &[2.0, 6.0]);
    let mut out = FVec::<4>::new();
    assert!(anim.value_into(50, &mut out));
    assert_bits_eq(&out, &[2.0, 6.0]);

    assert_bits_eq(&anim.from_state(), &from);
    assert_bits_eq(&anim.to_state(), &to);

    // set_target / set_states replace the stored vectors.
    anim.set_target(fvec(&[16.0]));
    assert_bits_eq(&anim.to_state(), &[16.0]);
    assert_bits_eq(&anim.value_at(100).unwrap(), &[16.0]);
    anim.set_states(fvec(&[1.0, 2.0, 3.0]), fvec(&[3.0, 4.0, 5.0]));
    assert_bits_eq(&anim.from_state(), &[1.0, 2.0, 3.0]);
    assert_bits_eq(&anim.to_state(), &[3.0, 4.0, 5.0]);
    assert_bits_eq(&anim.value_at(0).unwrap(), &[1.0, 2.0, 3.0]);
    assert_bits_eq(&anim.value_at(100).unwrap(), &[3.0, 4.0, 5.0]);
}

#[test]
fn chart_animator_clone_is_independent() {
    let a = ChartAnimator::new(0.0f32, 10.0, EasingFunction::Linear);
    let mut b = a.clone();
    b.set_target(100.0);
    assert_f32(a.to_state(), 10.0);
    assert_f32(b.to_state(), 100.0);
}

// ---------------------------------------------------- MultiStateAnimator

fn three_keyframes() -> MultiStateAnimator<f32, 4> {
    let mut m = MultiStateAnimator::<f32, 4>::new();
    m.add_keyframe(0, 0.0, EasingFunction::Linear).unwrap();
    m.add_keyframe(50, 10.0, EasingFunction::EaseIn).unwrap();
    m.add_keyframe(100, 30.0, EasingFunction::EaseOut).unwrap();
    m
}

fn both(m: &MultiStateAnimator<f32, 4>, p: u8) -> Option<f32> {
    let at = m.value_at(p);
    let mut out = -77.0f32;
    let ok = m.value_into(p, &mut out);
    assert_eq!(ok, at.is_some(), "progress {p}");
    if let Some(v) = at {
        assert_f32(out, v);
    }
    at
}

#[test]
fn multi_state_values_at_and_between_keyframes() {
    let m = three_keyframes();
    assert_eq!(m.keyframe_count(), 3);
    // (progress, expected)
    let expected = [
        (0u8, 0.0f32),
        // segment 0..50 uses EaseIn (easing of the target keyframe):
        // local 0.5 -> 0.25 -> 2.5
        (25, 2.5),
        (50, 10.0),
        // segment 50..100 uses EaseOut: local 0.5 -> 0.75 -> 10 + 20*0.75
        (75, 25.0),
        (100, 30.0),
        // past the last keyframe the last state is held
        (200, 30.0),
    ];
    for (p, e) in expected {
        assert_f32(both(&m, p).unwrap(), e);
    }
}

#[test]
fn multi_state_empty_and_single_keyframe() {
    let mut m = MultiStateAnimator::<f32, 4>::new();
    assert_eq!(m.keyframe_count(), 0);
    assert_eq!(both(&m, 0), None);
    assert_eq!(both(&m, 50), None);

    // value_into leaves `out` unchanged when no keyframes are set.
    let mut out = 123.0f32;
    assert!(!m.value_into(10, &mut out));
    assert_f32(out, 123.0);

    m.add_keyframe(40, 7.0, EasingFunction::EaseOut).unwrap();
    for p in [0u8, 39, 40, 41, 100] {
        assert_f32(both(&m, p).unwrap(), 7.0);
    }
}

#[test]
fn multi_state_before_first_keyframe_holds_first_state() {
    let mut m = MultiStateAnimator::<f32, 4>::new();
    m.add_keyframe(20, 4.0, EasingFunction::Linear).unwrap();
    m.add_keyframe(60, 8.0, EasingFunction::Linear).unwrap();
    assert_f32(both(&m, 0).unwrap(), 4.0);
    assert_f32(both(&m, 19).unwrap(), 4.0);
    assert_f32(both(&m, 20).unwrap(), 4.0);
    assert_f32(both(&m, 40).unwrap(), 6.0);
    assert_f32(both(&m, 60).unwrap(), 8.0);
    assert_f32(both(&m, 100).unwrap(), 8.0);
}

#[test]
fn multi_state_keyframes_are_sorted_stably_on_insert() {
    let mut m = MultiStateAnimator::<f32, 4>::new();
    m.add_keyframe(100, 30.0, EasingFunction::Linear).unwrap();
    m.add_keyframe(0, 0.0, EasingFunction::Linear).unwrap();
    m.add_keyframe(50, 10.0, EasingFunction::Linear).unwrap();
    assert_f32(both(&m, 25).unwrap(), 5.0);
    assert_f32(both(&m, 75).unwrap(), 20.0);

    // Equal progress: the earlier-inserted keyframe stays first, so at the
    // shared progress the later one is the `from` state.
    let mut d = MultiStateAnimator::<f32, 4>::new();
    d.add_keyframe(0, 0.0, EasingFunction::Linear).unwrap();
    d.add_keyframe(50, 1.0, EasingFunction::Linear).unwrap();
    d.add_keyframe(50, 2.0, EasingFunction::Linear).unwrap();
    d.add_keyframe(100, 4.0, EasingFunction::Linear).unwrap();
    assert_f32(both(&d, 49).unwrap(), 0.98);
    assert_f32(both(&d, 50).unwrap(), 2.0);
    assert_f32(both(&d, 75).unwrap(), 3.0);
}

#[test]
fn multi_state_capacity_error_and_clear() {
    let mut m = MultiStateAnimator::<f32, 2>::new();
    m.add_keyframe(0, 0.0, EasingFunction::Linear).unwrap();
    m.add_keyframe(100, 1.0, EasingFunction::Linear).unwrap();
    assert!(m.add_keyframe(50, 9.0, EasingFunction::Linear).is_err());
    assert_eq!(m.keyframe_count(), 2);
    assert_f32(m.value_at(50).unwrap(), 0.5);

    m.clear();
    assert_eq!(m.keyframe_count(), 0);
    assert!(m.value_at(50).is_none());
    let mut out = 5.0f32;
    assert!(!m.value_into(50, &mut out));
    assert_f32(out, 5.0);

    // Usable again after clear, including its full capacity.
    m.add_keyframe(0, 10.0, EasingFunction::Linear).unwrap();
    m.add_keyframe(100, 20.0, EasingFunction::Linear).unwrap();
    assert_f32(m.value_at(50).unwrap(), 15.0);
}

#[test]
fn multi_state_default_is_empty() {
    let m = MultiStateAnimator::<f32, 3>::default();
    assert_eq!(m.keyframe_count(), 0);
    assert!(m.value_at(0).is_none());
}

#[test]
fn multi_state_heapless_vec_keyframes() {
    let mut m = MultiStateAnimator::<FVec<4>, 3>::new();
    m.add_keyframe(0, fvec(&[0.0, 0.0]), EasingFunction::Linear)
        .unwrap();
    m.add_keyframe(100, fvec(&[8.0, 4.0, 1.0]), EasingFunction::EaseIn)
        .unwrap();

    assert_bits_eq(&m.value_at(0).unwrap(), &[0.0, 0.0]);
    // 50 -> local 0.5 -> EaseIn 0.25; shorter state length wins
    assert_bits_eq(&m.value_at(50).unwrap(), &[2.0, 1.0]);
    assert_bits_eq(&m.value_at(100).unwrap(), &[8.0, 4.0, 1.0]);

    let mut out: FVec<4> = fvec(&[9.0; 4]);
    assert!(m.value_into(50, &mut out));
    assert_bits_eq(&out, &[2.0, 1.0]);
    // At a keyframe the stored state is cloned over `out` as is.
    assert!(m.value_into(100, &mut out));
    assert_bits_eq(&out, &[8.0, 4.0, 1.0]);
}

// -------------------------------------------------------- StreamingAnimator

#[test]
fn streaming_animator_defaults() {
    let s = StreamingAnimator::<f32>::new();
    assert_eq!(s.capacity(), 100);
    assert_eq!(s.len(), 0);
    assert!(s.is_empty());
    assert_eq!(s.interpolation_progress(), 0);
    assert!(s.is_smooth_interpolation_enabled());
    assert_eq!(s.current_data().count(), 0);

    let d = StreamingAnimator::<f32>::default();
    assert_eq!(d.len(), 0);
    assert!(d.is_smooth_interpolation_enabled());
}

#[test]
fn streaming_animator_push_resets_progress_and_keeps_order() {
    let mut s = StreamingAnimator::<f32>::new();
    s.set_interpolation_progress(60);
    assert_eq!(s.interpolation_progress(), 60);
    s.push_data(1.0);
    assert_eq!(s.interpolation_progress(), 0);
    s.push_data(2.0);
    s.set_interpolation_progress(30);
    s.push_data(3.0);
    assert_eq!(s.interpolation_progress(), 0);
    assert_eq!(s.len(), 3);
    assert!(!s.is_empty());
    let data: Vec<f32> = s.current_data().collect();
    assert_eq!(data, vec![1.0, 2.0, 3.0]);

    // set_interpolation_progress stores any u8 without clamping.
    s.set_interpolation_progress(250);
    assert_eq!(s.interpolation_progress(), 250);
}

#[test]
fn streaming_animator_window_slides_at_capacity() {
    let mut s = StreamingAnimator::<f32>::new();
    for i in 0..100 {
        s.push_data(i as f32);
    }
    assert_eq!(s.len(), 100);
    let data: Vec<f32> = s.current_data().collect();
    assert_eq!(data.first(), Some(&0.0));
    assert_eq!(data.last(), Some(&99.0));

    for i in 100..130 {
        s.push_data(i as f32);
    }
    assert_eq!(s.len(), 100);
    assert_eq!(s.capacity(), 100);
    let data: Vec<f32> = s.current_data().collect();
    let expected: Vec<f32> = (30..130).map(|i| i as f32).collect();
    assert_eq!(data, expected);
}

#[test]
fn streaming_animator_clear_flags_and_delta() {
    let mut s = StreamingAnimator::<Point2D>::new();
    s.push_data(Point2D::new(1.0, 2.0));
    s.set_interpolation_progress(80);
    s.set_smooth_interpolation(false);
    assert!(!s.is_smooth_interpolation_enabled());

    assert!(!s.update_with_delta(16).unwrap());
    assert!(!s.update_with_delta(0).unwrap());
    assert_eq!(s.interpolation_progress(), 80);

    s.clear();
    assert!(s.is_empty());
    assert_eq!(s.interpolation_progress(), 0);
    // clear does not touch the smooth flag
    assert!(!s.is_smooth_interpolation_enabled());
    s.set_smooth_interpolation(true);
    assert!(s.is_smooth_interpolation_enabled());
}

// ------------------------------------------------------ TimeBasedProgress

/// Mock clock: the test sets the time, nothing advances on its own.
struct MockTime {
    now_ms: Cell<u32>,
}

impl MockTime {
    fn new(ms: u32) -> Self {
        Self {
            now_ms: Cell::new(ms),
        }
    }
    fn set(&self, ms: u32) {
        self.now_ms.set(ms);
    }
}

impl TimeProvider for MockTime {
    fn current_time_ms(&self) -> u32 {
        self.now_ms.get()
    }
    fn current_time_us(&self) -> u64 {
        self.now_ms.get() as u64 * 1000
    }
    fn last_time_ms(&self) -> u32 {
        0
    }
    fn last_time_us(&self) -> u64 {
        0
    }
    fn update_last_time_ms(&mut self, _time_ms: u32) {}
    fn update_last_time_us(&mut self, _time_us: u64) {}
}

#[test]
fn time_progress_from_elapsed_non_looping() {
    let t = TimeBasedProgress::new(1000);
    assert_eq!(t.duration_ms(), 1000);
    assert!(!t.is_looping());
    let cases = [
        (0u32, 0u8),
        (1, 0),
        (10, 1),
        (250, 25),
        (500, 50),
        (999, 99),
        (1000, 100),
        (5000, 100),
        (u32::MAX, 100),
    ];
    for (elapsed, expected) in cases {
        assert_eq!(
            t.progress_from_elapsed(elapsed),
            expected,
            "elapsed {elapsed}"
        );
    }
}

#[test]
fn time_progress_from_elapsed_looping_wraps() {
    let t = TimeBasedProgress::new_looping(1000);
    assert!(t.is_looping());
    let cases = [
        (0u32, 0u8),
        (250, 25),
        (999, 99),
        (1000, 0),
        (1250, 25),
        (2500, 50),
        (10_999, 99),
    ];
    for (elapsed, expected) in cases {
        assert_eq!(
            t.progress_from_elapsed(elapsed),
            expected,
            "elapsed {elapsed}"
        );
    }
}

#[test]
fn time_progress_truncates_rather_than_rounds() {
    let t = TimeBasedProgress::new(3);
    // 1/3 -> 33.33, 2/3 -> 66.66 (truncated to 66)
    assert_eq!(t.progress_from_elapsed(1), 33);
    assert_eq!(t.progress_from_elapsed(2), 66);
    assert_eq!(t.progress_from_elapsed(3), 100);
}

#[test]
fn time_progress_from_time_first_call_starts_clock() {
    let clock = MockTime::new(5000);
    let mut t = TimeBasedProgress::new(1000);
    assert!(!t.is_complete(&clock)); // not started

    assert_eq!(t.progress_from_time(&clock), 0); // starts at 5000
    clock.set(5250);
    assert_eq!(t.progress_from_time(&clock), 25);
    assert!(!t.is_complete(&clock));
    clock.set(5999);
    assert_eq!(t.progress_from_time(&clock), 99);
    assert!(!t.is_complete(&clock));
    clock.set(6000);
    assert_eq!(t.progress_from_time(&clock), 100);
    assert!(t.is_complete(&clock));
    clock.set(9000);
    assert_eq!(t.progress_from_time(&clock), 100);
    assert!(t.is_complete(&clock));

    // A reading before the start cannot be told apart from one more than half
    // the clock range later, so a finished animation stays finished.
    clock.set(100);
    assert_eq!(t.progress_from_time(&clock), 100);
    assert!(t.is_complete(&clock));

    // Before the end, a clock that goes backwards gives no elapsed time.
    t.reset();
    clock.set(5000);
    assert_eq!(t.progress_from_time(&clock), 0);
    clock.set(100);
    assert_eq!(t.progress_from_time(&clock), 0);
    assert!(!t.is_complete(&clock));
}

#[test]
fn time_progress_looping_from_time_never_completes() {
    let clock = MockTime::new(0);
    let mut t = TimeBasedProgress::new_looping(200);
    assert_eq!(t.progress_from_time(&clock), 0);
    clock.set(100);
    assert_eq!(t.progress_from_time(&clock), 50);
    clock.set(200);
    assert_eq!(t.progress_from_time(&clock), 0);
    assert!(!t.is_complete(&clock));
    clock.set(350);
    assert_eq!(t.progress_from_time(&clock), 75);
    assert!(!t.is_complete(&clock));
}

#[test]
fn time_progress_reset_restarts_from_next_call() {
    let clock = MockTime::new(0);
    let mut t = TimeBasedProgress::new(100);
    t.progress_from_time(&clock);
    clock.set(100);
    assert_eq!(t.progress_from_time(&clock), 100);
    assert!(t.is_complete(&clock));

    t.reset();
    assert!(!t.is_complete(&clock)); // not started again
    assert_eq!(t.progress_from_time(&clock), 0); // restarts at t = 100
    clock.set(150);
    assert_eq!(t.progress_from_time(&clock), 50);
    assert!(!t.is_complete(&clock));
}

#[test]
fn time_progress_setters_take_effect() {
    let mut t = TimeBasedProgress::new(1000);
    t.set_duration_ms(200);
    assert_eq!(t.duration_ms(), 200);
    assert_eq!(t.progress_from_elapsed(100), 50);

    t.set_looping(true);
    assert!(t.is_looping());
    assert_eq!(t.progress_from_elapsed(300), 50);
    t.set_looping(false);
    assert_eq!(t.progress_from_elapsed(300), 100);

    let c = t.clone();
    t.set_duration_ms(10);
    assert_eq!(c.duration_ms(), 200);
}
