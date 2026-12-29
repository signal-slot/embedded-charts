//! Robustness properties for `embedded_charts::animation`: easing,
//! interpolation, the animators and time-based progress.
//!
//! Nothing here draws, so there is no viewport assertion: every property asserts
//! "no panic" plus what the doc comments promise. Floats are compared bit for
//! bit, with every NaN equal to every other NaN.
//!
//! The animation code is plain `f32` arithmetic, so the same properties hold on
//! every math backend.
//!
//! Exact values at the end of an animation (progress 100 against the target) and
//! progress just short of a very long duration are subject to `f32` rounding,
//! which the docs say nothing about, so neither is pinned here.

#![cfg(feature = "animations")]

mod robustness_support;

use core::cell::Cell;
use core::cmp::Ordering;
use embedded_charts::animation::{
    ChartAnimator, EasingFunction, Interpolatable, MultiStateAnimator, Progress, StreamingAnimator,
    TimeBasedProgress,
};
use embedded_charts::data::point::{IntPoint, Point2D};
use embedded_charts::data::series::StaticDataSeries;
use embedded_charts::data::DataSeries;
use embedded_charts::time::{Milliseconds, TimeProvider};
use proptest::collection::vec;
use proptest::prelude::*;
use robustness_support::*;

type Series = StaticDataSeries<Point2D, 256>;
type FVec = heapless::Vec<f32, 8>;

const HALF: u32 = u32::MAX / 2;

// ---------------------------------------------------------------- strategies

fn easing() -> impl Strategy<Value = EasingFunction> {
    prop_oneof![
        Just(EasingFunction::Linear),
        Just(EasingFunction::EaseIn),
        Just(EasingFunction::EaseOut),
        Just(EasingFunction::EaseInOut),
    ]
}

/// The whole `u8` range, leaning on the ends of 0-100.
fn progress() -> impl Strategy<Value = Progress> {
    prop_oneof![
        Just(0u8),
        Just(1),
        Just(99),
        Just(100),
        Just(101),
        Just(u8::MAX),
        any::<u8>(),
    ]
}

fn extreme_i32() -> impl Strategy<Value = i32> {
    prop_oneof![
        Just(i32::MIN),
        Just(i32::MAX),
        Just(0),
        -1000i32..1000,
        any::<i32>(),
    ]
}

fn int_point() -> impl Strategy<Value = IntPoint> {
    (extreme_i32(), extreme_i32()).prop_map(|(x, y)| IntPoint::new(x, y))
}

/// Any length up to the capacity, with empty, one and full picked often.
fn series_len() -> impl Strategy<Value = usize> {
    prop_oneof![
        2 => Just(0usize),
        2 => Just(1),
        4 => 2usize..8,
        1 => 8usize..256,
        1 => Just(256),
    ]
}

fn series() -> impl Strategy<Value = Series> {
    (series_len().prop_flat_map(series_of), any::<bool>()).prop_map(|(points, labelled)| {
        let mut s = if labelled {
            Series::with_label("label")
        } else {
            Series::new()
        };
        for p in points {
            s.push(p).unwrap();
        }
        s
    })
}

fn fvec() -> impl Strategy<Value = FVec> {
    vec(adversarial_f32(), 0..=8).prop_map(|v| v.into_iter().collect())
}

fn milliseconds() -> impl Strategy<Value = Milliseconds> {
    prop_oneof![
        Just(0u32),
        Just(1),
        Just(2),
        Just(HALF - 1),
        Just(HALF),
        Just(HALF + 1),
        Just(u32::MAX - 1),
        Just(u32::MAX),
        0u32..5000,
        any::<u32>(),
    ]
}

// ------------------------------------------------------------------- helpers

fn same(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

/// Equality in which NaN equals NaN.
trait Same: core::fmt::Debug {
    fn same_as(&self, other: &Self) -> bool;
}

impl Same for f32 {
    fn same_as(&self, other: &Self) -> bool {
        same(*self, *other)
    }
}

impl Same for i32 {
    fn same_as(&self, other: &Self) -> bool {
        self == other
    }
}

impl Same for IntPoint {
    fn same_as(&self, other: &Self) -> bool {
        self == other
    }
}

impl Same for Point2D {
    fn same_as(&self, other: &Self) -> bool {
        same(self.x, other.x) && same(self.y, other.y)
    }
}

impl Same for Series {
    fn same_as(&self, other: &Self) -> bool {
        self.label() == other.label()
            && self.len() == other.len()
            && self
                .as_slice()
                .iter()
                .zip(other.as_slice())
                .all(|(a, b)| a.same_as(b))
    }
}

impl Same for FVec {
    fn same_as(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().zip(other).all(|(a, b)| same(*a, *b))
    }
}

macro_rules! assert_same {
    ($a:expr, $b:expr) => {{
        let (a, b) = (&$a, &$b);
        prop_assert!(Same::same_as(a, b), "{:?} != {:?}", a, b);
    }};
}

/// `interpolate_into` writes what `interpolate` returns, whatever `out` held.
fn check_interpolate<T: Interpolatable + Same>(
    from: &T,
    to: &T,
    t: f32,
    mut out: T,
) -> Result<T, TestCaseError> {
    let value = from.clone().interpolate(to.clone(), t);
    prop_assert!(value.is_some());
    let value = value.unwrap();
    prop_assert!(from.interpolate_into(to, t, &mut out));
    assert_same!(out, value);
    Ok(value)
}

/// `value_at` and `value_into` agree with each other and with interpolating at
/// the eased progress, and progress above 100 counts as 100.
fn check_animator<T: Interpolatable + Same>(
    animator: &ChartAnimator<T>,
    progress: Progress,
    mut out: T,
) -> Result<(), TestCaseError> {
    let t = animator
        .easing()
        .apply(f32::from(progress.min(100)) / 100.0);
    let expected = animator
        .from_state()
        .interpolate(animator.to_state(), t)
        .unwrap();
    let value = animator.value_at(progress);
    prop_assert!(value.is_some());
    assert_same!(value.unwrap(), expected);
    prop_assert!(animator.value_into(progress, &mut out));
    assert_same!(out, expected);
    assert_same!(
        animator.value_at(progress.min(100)).unwrap(),
        animator.value_at(progress).unwrap()
    );
    Ok(())
}

/// Runs one animator through a new target and then two new states.
fn check_animator_updates<T: Interpolatable + Same>(
    states: [T; 4],
    easing: EasingFunction,
    progress: Progress,
    out: T,
) -> Result<(), TestCaseError> {
    let [a, b, c, d] = states;
    let mut animator = ChartAnimator::new(a.clone(), b.clone(), easing);
    assert_same!(animator.from_state(), a);
    assert_same!(animator.to_state(), b);
    check_animator(&animator, progress, out.clone())?;

    animator.set_target(c.clone());
    assert_same!(animator.from_state(), a);
    assert_same!(animator.to_state(), c);
    check_animator(&animator, progress, out.clone())?;

    animator.set_states(d.clone(), a.clone());
    assert_same!(animator.from_state(), d);
    assert_same!(animator.to_state(), a);
    check_animator(&animator, progress, out)
}

// ------------------------------------------------------- easing, interpolate

proptest! {
    #[test]
    fn easing_accepts_any_f32(e in easing(), t in adversarial_f32()) {
        let value = e.apply(t);
        if t.is_nan() {
            prop_assert!(value.is_nan());
        }
        if (0.0..=1.0).contains(&t) {
            prop_assert!((0.0..=1.0).contains(&value), "{e:?}({t}) = {value}");
        }
    }

    #[test]
    fn interpolate_f32(
        a in adversarial_f32(),
        b in adversarial_f32(),
        t in adversarial_f32(),
        out in adversarial_f32(),
    ) {
        check_interpolate(&a, &b, t, out)?;
    }

    #[test]
    fn interpolate_i32(
        a in extreme_i32(),
        b in extreme_i32(),
        t in adversarial_f32(),
        out in extreme_i32(),
    ) {
        let value = check_interpolate(&a, &b, t, out)?;
        // Within 0..=1 the result stays between the ends, give or take the
        // rounding of a difference above 2^24 to `f32`.
        if (0.0..=1.0).contains(&t) {
            let slack = (i64::from(b) - i64::from(a)).abs() >> 23;
            prop_assert!(i64::from(value) >= i64::from(a.min(b)) - slack);
            prop_assert!(i64::from(value) <= i64::from(a.max(b)) + slack);
        }
    }

    #[test]
    fn interpolate_i32_saturates(a in extreme_i32(), b in extreme_i32()) {
        // Where a huge positive and a huge negative progress end up. Equal
        // ends have no difference to scale, so the value stays where it is.
        let (up, down) = match b.cmp(&a) {
            Ordering::Greater => (i32::MAX, i32::MIN),
            Ordering::Less => (i32::MIN, i32::MAX),
            Ordering::Equal => (a, a),
        };
        for huge in [f32::MAX, f32::INFINITY] {
            prop_assert_eq!(a.interpolate(b, huge), Some(up));
            prop_assert_eq!(a.interpolate(b, -huge), Some(down));
        }
    }

    #[test]
    fn interpolate_point(
        a in adversarial_point(),
        b in adversarial_point(),
        t in adversarial_f32(),
        out in adversarial_point(),
    ) {
        let value = check_interpolate(&a, &b, t, out)?;
        assert_same!(value.x, a.x.interpolate(b.x, t).unwrap());
        assert_same!(value.y, a.y.interpolate(b.y, t).unwrap());
    }

    #[test]
    fn interpolate_int_point(
        a in int_point(),
        b in int_point(),
        t in adversarial_f32(),
        out in int_point(),
    ) {
        let value = check_interpolate(&a, &b, t, out)?;
        prop_assert_eq!(Some(value.x), a.x.interpolate(b.x, t));
        prop_assert_eq!(Some(value.y), a.y.interpolate(b.y, t));
    }

    #[test]
    fn interpolate_series(
        a in series(),
        b in series(),
        t in adversarial_f32(),
        out in series(),
    ) {
        let value = check_interpolate(&a, &b, t, out)?;
        prop_assert_eq!(value.len(), a.len().min(b.len()));
        prop_assert_eq!(value.label(), None);
        for ((p, from), to) in value.as_slice().iter().zip(a.as_slice()).zip(b.as_slice()) {
            assert_same!(*p, from.interpolate(*to, t).unwrap());
        }
    }

    #[test]
    fn interpolate_heapless_vec(
        a in fvec(),
        b in fvec(),
        t in adversarial_f32(),
        out in fvec(),
    ) {
        let value = check_interpolate(&a, &b, t, out)?;
        prop_assert_eq!(value.len(), a.len().min(b.len()));
        for ((v, from), to) in value.iter().zip(&a).zip(&b) {
            assert_same!(*v, from.interpolate(*to, t).unwrap());
        }
    }
}

// ------------------------------------------------------------- ChartAnimator

proptest! {
    #[test]
    fn animator_f32(
        states in proptest::array::uniform4(adversarial_f32()),
        e in easing(),
        p in progress(),
    ) {
        check_animator_updates(states, e, p, 0.0)?;
    }

    #[test]
    fn animator_i32(
        states in proptest::array::uniform4(extreme_i32()),
        e in easing(),
        p in progress(),
    ) {
        check_animator_updates(states, e, p, 0)?;
    }

    #[test]
    fn animator_point(
        states in proptest::array::uniform4(adversarial_point()),
        e in easing(),
        p in progress(),
    ) {
        check_animator_updates(states, e, p, Point2D::new(1.0, 2.0))?;
    }

    #[test]
    fn animator_int_point(
        states in proptest::array::uniform4(int_point()),
        e in easing(),
        p in progress(),
    ) {
        check_animator_updates(states, e, p, IntPoint::new(1, 2))?;
    }

    #[test]
    fn animator_series(
        states in proptest::array::uniform4(series()),
        e in easing(),
        p in progress(),
        out in series(),
    ) {
        // The states keep their labels, the interpolated values have none.
        check_animator_updates(states, e, p, out)?;
    }

    #[test]
    fn animator_heapless_vec(
        states in proptest::array::uniform4(fvec()),
        e in easing(),
        p in progress(),
        out in fvec(),
    ) {
        check_animator_updates(states, e, p, out)?;
    }
}

// -------------------------------------------------------- MultiStateAnimator

/// Keyframes as added: position (often duplicated, not sorted), state, easing.
fn keyframes(max: usize) -> impl Strategy<Value = Vec<(Progress, FVec, EasingFunction)>> {
    let position = prop_oneof![
        Just(0u8),
        Just(50),
        Just(100),
        Just(u8::MAX),
        0u8..=100,
        any::<u8>(),
    ];
    vec((position, fvec(), easing()), 0..=max)
}

/// The documented result for keyframes in the order they were added.
fn expected_value(added: &[(Progress, FVec, EasingFunction)], at: Progress) -> Option<FVec> {
    let mut sorted = added.to_vec();
    // Stable: equal positions stay in insertion order.
    sorted.sort_by_key(|k| k.0);
    if sorted.len() < 2 {
        return sorted.first().map(|k| k.1.clone());
    }
    // The last keyframe at or before `at` and the one after it.
    let next = sorted.iter().position(|k| k.0 > at);
    match next {
        None => sorted.last().map(|k| k.1.clone()),
        Some(0) => Some(sorted[0].1.clone()),
        Some(next) => {
            let (from, to) = (&sorted[next - 1], &sorted[next]);
            let local = f32::from(at - from.0) / f32::from(to.0 - from.0);
            from.1.clone().interpolate(to.1.clone(), to.2.apply(local))
        }
    }
}

fn check_keyframes<const N: usize>(
    animator: &mut MultiStateAnimator<FVec, N>,
    added: &[(Progress, FVec, EasingFunction)],
    at: Progress,
    out: &FVec,
) -> Result<(), TestCaseError> {
    for (i, (position, state, e)) in added.iter().enumerate() {
        let result = animator.add_keyframe(*position, state.clone(), *e);
        prop_assert_eq!(result.is_ok(), i < N);
    }
    let kept = &added[..added.len().min(N)];
    prop_assert_eq!(animator.keyframe_count(), kept.len());

    let expected = expected_value(kept, at);
    let value = animator.value_at(at);
    let mut into = out.clone();
    let written = animator.value_into(at, &mut into);
    prop_assert_eq!(value.is_some(), expected.is_some());
    prop_assert_eq!(written, expected.is_some());
    match expected {
        Some(expected) => {
            assert_same!(value.unwrap(), expected);
            assert_same!(into, expected);
        }
        // With no keyframes `out` is left alone.
        None => assert_same!(into, *out),
    }
    Ok(())
}

/// Fills an animator, clears it and fills it again.
fn check_multi_state<const N: usize>(
    first: &[(Progress, FVec, EasingFunction)],
    second: &[(Progress, FVec, EasingFunction)],
    at: Progress,
    out: &FVec,
) -> Result<(), TestCaseError> {
    let mut animator = MultiStateAnimator::<FVec, N>::new();
    check_keyframes(&mut animator, first, at, out)?;
    animator.clear();
    check_keyframes(&mut animator, &[], at, out)?;
    check_keyframes(&mut animator, second, at, out)
}

proptest! {
    #[test]
    fn multi_state_capacity_0(a in keyframes(3), b in keyframes(3), p in progress(), out in fvec()) {
        check_multi_state::<0>(&a, &b, p, &out)?;
    }

    #[test]
    fn multi_state_capacity_1(a in keyframes(3), b in keyframes(3), p in progress(), out in fvec()) {
        check_multi_state::<1>(&a, &b, p, &out)?;
    }

    /// Also goes past the capacity.
    #[test]
    fn multi_state_capacity_8(a in keyframes(11), b in keyframes(11), p in progress(), out in fvec()) {
        check_multi_state::<8>(&a, &b, p, &out)?;
    }

    #[test]
    fn multi_state_series(
        added in vec((progress(), series(), easing()), 0..=4),
        p in progress(),
        out in series(),
    ) {
        let mut animator = MultiStateAnimator::<Series, 4>::new();
        for (position, state, e) in &added {
            prop_assert!(animator.add_keyframe(*position, state.clone(), *e).is_ok());
        }
        let value = animator.value_at(p);
        let mut into = out;
        prop_assert_eq!(animator.value_into(p, &mut into), !added.is_empty());
        prop_assert_eq!(value.is_some(), !added.is_empty());
        if let Some(value) = value {
            assert_same!(into, value);
        }
    }
}

// --------------------------------------------------------- StreamingAnimator

#[derive(Debug, Clone)]
enum StreamOp {
    Push(Vec<Point2D>),
    Progress(Progress),
    Smooth(bool),
    Delta(Milliseconds),
    Clear,
}

fn stream_op() -> impl Strategy<Value = StreamOp> {
    prop_oneof![
        4 => series_of(0..130).prop_map(StreamOp::Push),
        1 => progress().prop_map(StreamOp::Progress),
        1 => any::<bool>().prop_map(StreamOp::Smooth),
        2 => prop_oneof![Just(0u32), Just(u32::MAX), any::<u32>()].prop_map(StreamOp::Delta),
        1 => Just(StreamOp::Clear),
    ]
}

proptest! {
    #[test]
    fn streaming_keeps_the_newest_points(ops in vec(stream_op(), 0..12)) {
        let mut animator = StreamingAnimator::<Point2D>::new();
        let mut window: Vec<Point2D> = Vec::new();
        let mut at = 0;
        let mut smooth = true;
        for op in ops {
            match op {
                StreamOp::Push(points) => {
                    for p in points {
                        animator.push_data(p);
                        window.push(p);
                        at = 0;
                    }
                    let excess = window.len().saturating_sub(animator.capacity());
                    window.drain(..excess);
                }
                StreamOp::Progress(p) => {
                    animator.set_interpolation_progress(p);
                    at = p;
                }
                StreamOp::Smooth(s) => {
                    animator.set_smooth_interpolation(s);
                    smooth = s;
                }
                StreamOp::Delta(d) => {
                    prop_assert_eq!(animator.update_with_delta(d).ok(), Some(false));
                }
                StreamOp::Clear => {
                    animator.clear();
                    window.clear();
                    at = 0;
                }
            }
            prop_assert_eq!(animator.len(), window.len());
            prop_assert_eq!(animator.is_empty(), window.is_empty());
            prop_assert_eq!(animator.interpolation_progress(), at);
            prop_assert_eq!(animator.is_smooth_interpolation_enabled(), smooth);
            prop_assert_eq!(animator.current_data().count(), window.len());
            for (a, b) in animator.current_data().zip(&window) {
                assert_same!(a, *b);
            }
        }
    }
}

// --------------------------------------------------------- TimeBasedProgress

/// A clock set to any reading, so it can wrap and step backwards.
#[derive(Default)]
struct Clock(Cell<Milliseconds>);

impl TimeProvider for Clock {
    fn current_time_ms(&self) -> Milliseconds {
        self.0.get()
    }
    fn current_time_us(&self) -> u64 {
        u64::from(self.0.get()) * 1000
    }
    fn last_time_ms(&self) -> Milliseconds {
        0
    }
    fn last_time_us(&self) -> u64 {
        0
    }
    fn update_last_time_ms(&mut self, _: Milliseconds) {}
    fn update_last_time_us(&mut self, _: u64) {}
}

#[derive(Debug, Clone)]
enum TimeOp {
    /// Move the clock by a wrapping step (a large one is a step backwards).
    Step(Milliseconds),
    /// Set the clock to the start time plus this.
    FromStart(Milliseconds),
    Poll,
    Reset,
    Duration(Milliseconds),
    Looping(bool),
}

fn time_op() -> impl Strategy<Value = TimeOp> {
    prop_oneof![
        3 => milliseconds().prop_map(TimeOp::Step),
        3 => milliseconds().prop_map(TimeOp::FromStart),
        5 => Just(TimeOp::Poll),
        1 => Just(TimeOp::Reset),
        1 => milliseconds().prop_map(TimeOp::Duration),
        1 => any::<bool>().prop_map(TimeOp::Looping),
    ]
}

proptest! {
    #[test]
    fn progress_from_elapsed_is_a_percentage(
        duration in milliseconds(),
        elapsed in milliseconds(),
        looping in any::<bool>(),
    ) {
        let mut timer = TimeBasedProgress::new(duration);
        timer.set_looping(looping);
        prop_assert_eq!(timer.duration_ms(), duration);
        prop_assert_eq!(timer.is_looping(), looping);

        let value = timer.progress_from_elapsed(elapsed);
        prop_assert!(value <= 100);
        if duration == 0 || (!looping && elapsed >= duration) {
            prop_assert_eq!(value, 100);
        }
        if duration != 0 && elapsed == 0 {
            prop_assert_eq!(value, 0);
        }
        if duration != 0 && looping && elapsed % duration == 0 {
            prop_assert_eq!(value, 0);
        }
    }

    #[test]
    fn progress_from_any_clock(
        duration in milliseconds(),
        looping in any::<bool>(),
        first in milliseconds(),
        ops in vec(time_op(), 0..40),
    ) {
        let clock = Clock(Cell::new(first));
        let mut timer = if looping {
            TimeBasedProgress::new_looping(duration)
        } else {
            TimeBasedProgress::new(duration)
        };
        prop_assert!(!timer.is_complete(&clock));

        // The clock reading of the call that started the animation, and
        // whether a one-shot animation has been seen to finish.
        let mut start = None;
        let mut finished = false;
        for op in ops {
            match op {
                TimeOp::Step(d) => clock.0.set(clock.0.get().wrapping_add(d)),
                TimeOp::FromStart(d) => clock.0.set(start.unwrap_or(first).wrapping_add(d)),
                TimeOp::Reset => {
                    timer.reset();
                    start = None;
                    finished = false;
                    prop_assert!(!timer.is_complete(&clock));
                }
                TimeOp::Duration(d) => {
                    if d > timer.duration_ms() {
                        finished = false;
                    }
                    timer.set_duration_ms(d);
                    prop_assert_eq!(timer.duration_ms(), d);
                }
                TimeOp::Looping(l) => {
                    timer.set_looping(l);
                    prop_assert_eq!(timer.is_looping(), l);
                }
                TimeOp::Poll => {
                    let value = timer.progress_from_time(&clock);
                    prop_assert!(value <= 100);
                    let complete = timer.is_complete(&clock);
                    if timer.is_looping() {
                        prop_assert!(!complete);
                    }
                    if start.is_none() {
                        prop_assert_eq!(value, 0);
                        start = Some(clock.0.get());
                    } else if timer.duration_ms() == 0 {
                        prop_assert_eq!(value, 100);
                    } else if !timer.is_looping() {
                        if finished || complete {
                            prop_assert_eq!(value, 100);
                        }
                        if timer.duration_ms() > HALF {
                            prop_assert!(!complete);
                        }
                    }
                    finished |= complete;
                }
            }
            if finished && !timer.is_looping() {
                prop_assert!(timer.is_complete(&clock));
            }
        }
    }

    /// One start and one reading: a wrapped clock counts the step, a clock set
    /// back gives 0.
    #[test]
    fn elapsed_time_across_wrap_and_backwards(
        duration in prop_oneof![Just(1u32), Just(HALF), 1u32..=HALF],
        start in milliseconds(),
        delta in milliseconds(),
    ) {
        let clock = Clock(Cell::new(start));
        let mut timer = TimeBasedProgress::new(duration);
        prop_assert_eq!(timer.progress_from_time(&clock), 0);
        clock.0.set(start.wrapping_add(delta));
        let elapsed = if delta <= HALF { delta } else { 0 };
        prop_assert_eq!(timer.is_complete(&clock), elapsed >= duration);
        prop_assert_eq!(
            timer.progress_from_time(&clock),
            timer.progress_from_elapsed(elapsed)
        );
    }
}
