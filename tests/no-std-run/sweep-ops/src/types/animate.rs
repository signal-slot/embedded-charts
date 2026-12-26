//! `animation`: the value, multi-state, streaming and time-based animators.

use crate::{drive, rng::Rng, sum::Sum, Fault, Subject};
use embedded_charts::animation::{
    ChartAnimator, EasingFunction, MultiStateAnimator, StreamingAnimator, TimeBasedProgress,
};
use embedded_charts::data::{IntPoint, Point2D};
use embedded_charts::time::{Microseconds, Milliseconds, TimeProvider};

type List = heapless::Vec<f32, 4>;

/// Up to four numbers, so that two lists often have different lengths.
type Values = (usize, [f32; 4]);

fn values(rng: &mut Rng) -> Values {
    (rng.index(5), core::array::from_fn(|_| rng.value()))
}

fn list((n, values): Values) -> List {
    values.into_iter().take(n).collect()
}

fn easing(rng: &mut Rng) -> EasingFunction {
    rng.pick(&[
        EasingFunction::Linear,
        EasingFunction::EaseIn,
        EasingFunction::EaseOut,
        EasingFunction::EaseInOut,
    ])
}

/// Mostly 0 to 100, sometimes more, which counts as 100.
fn progress(rng: &mut Rng) -> u8 {
    if rng.one_in(5) {
        rng.pick(&[0, 100, 101, 255])
    } else {
        rng.below(101) as u8
    }
}

// -------------------------------------------------------------------- values

#[derive(Clone, Copy, Debug)]
enum ValueOp {
    SetTarget(Values),
    SetStates(Values, Values),
    SetEasing(EasingFunction),
    At(u8),
}

/// The same animation of four kinds of values.
struct Value {
    number: ChartAnimator<f32>,
    point: ChartAnimator<Point2D>,
    pixel: ChartAnimator<IntPoint>,
    list: ChartAnimator<List>,
    progress: u8,
    /// Reused, as from frame to frame
    out: List,
}

fn number((_, v): Values) -> f32 {
    v[0]
}

fn point((_, v): Values) -> Point2D {
    Point2D::new(v[0], v[1])
}

/// Any bits, so that differences beyond `i32` occur.
fn pixel((_, v): Values) -> IntPoint {
    IntPoint::new(v[2] as i32, v[3] as i32)
}

pub fn run_value(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    let (from, to, easing) = (values(rng), values(rng), easing(rng));
    let subject = Value {
        number: ChartAnimator::new(number(from), number(to), easing),
        point: ChartAnimator::new(point(from), point(to), easing),
        pixel: ChartAnimator::new(pixel(from), pixel(to), easing),
        list: ChartAnimator::new(list(from), list(to), easing),
        progress: 0,
        out: List::new(),
    };
    drive(subject, rng, sum, fault)
}

impl Subject for Value {
    type Op = ValueOp;

    fn next_op(&self, rng: &mut Rng) -> ValueOp {
        match rng.below(10) {
            0..=1 => ValueOp::SetTarget(values(rng)),
            2 => ValueOp::SetStates(values(rng), values(rng)),
            3 => ValueOp::SetEasing(easing(rng)),
            _ => ValueOp::At(progress(rng)),
        }
    }

    fn apply(&mut self, op: ValueOp, _sum: &mut Sum) {
        match op {
            ValueOp::SetTarget(to) => {
                self.number.set_target(number(to));
                self.point.set_target(point(to));
                self.pixel.set_target(pixel(to));
                self.list.set_target(list(to));
            }
            ValueOp::SetStates(from, to) => {
                self.number.set_states(number(from), number(to));
                self.point.set_states(point(from), point(to));
                self.pixel.set_states(pixel(from), pixel(to));
                self.list.set_states(list(from), list(to));
            }
            ValueOp::SetEasing(easing) => {
                self.number.set_easing(easing);
                self.point.set_easing(easing);
                self.pixel.set_easing(easing);
                self.list.set_easing(easing);
            }
            ValueOp::At(progress) => self.progress = progress,
        }
    }

    fn state(&mut self, sum: &mut Sum) {
        sum.debug("easing", self.number.easing());
        sum.f32("from", self.number.from_state());
        sum.f32("to", self.number.to_state());
        sum.numbers("number", self.number.value_at(self.progress));
        sum.points("point", self.point.value_at(self.progress));
        if let Some(p) = self.pixel.value_at(self.progress) {
            sum.i32("pixel", p.x);
            sum.i32("pixel", p.y);
        }
        sum.numbers("from", self.list.from_state());
        sum.numbers("to", self.list.to_state());
        let at = self.list.value_at(self.progress);
        sum.numbers("list", at.into_iter().flatten());
        let into = self.list.value_into(self.progress, &mut self.out);
        sum.int("value_into", into);
        sum.numbers("value_into", self.out.iter().copied());
    }
}

// --------------------------------------------------------------- multi-state

#[derive(Clone, Copy, Debug)]
enum MultiStateOp {
    /// Position, state and easing. Positions above 100 are accepted.
    Add(u8, Values, EasingFunction),
    Clear,
    At(u8),
}

const KEYFRAMES: usize = 6;

struct MultiState {
    number: MultiStateAnimator<f32, KEYFRAMES>,
    list: MultiStateAnimator<List, KEYFRAMES>,
    progress: u8,
    out: List,
}

pub fn run_multi_state(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    let subject = MultiState {
        number: MultiStateAnimator::new(),
        list: MultiStateAnimator::new(),
        progress: 0,
        out: List::new(),
    };
    drive(subject, rng, sum, fault)
}

impl Subject for MultiState {
    type Op = MultiStateOp;

    fn next_op(&self, rng: &mut Rng) -> MultiStateOp {
        match rng.below(20) {
            0 => MultiStateOp::Clear,
            1..=6 => {
                // Few positions, so that some keyframes share one.
                let at = if rng.one_in(2) {
                    10 * rng.below(11) as u8
                } else {
                    progress(rng)
                };
                MultiStateOp::Add(at, values(rng), easing(rng))
            }
            _ => MultiStateOp::At(progress(rng)),
        }
    }

    fn apply(&mut self, op: MultiStateOp, sum: &mut Sum) {
        match op {
            MultiStateOp::Add(at, state, easing) => {
                let added = self.number.add_keyframe(at, number(state), easing);
                sum.done("number", added);
                sum.done("list", self.list.add_keyframe(at, list(state), easing));
            }
            MultiStateOp::Clear => {
                self.number.clear();
                self.list.clear();
            }
            MultiStateOp::At(progress) => self.progress = progress,
        }
    }

    fn state(&mut self, sum: &mut Sum) {
        sum.len("keyframes", self.number.keyframe_count());
        sum.len("keyframes", self.list.keyframe_count());
        for progress in [0, 25, 50, 75, 100, self.progress] {
            sum.numbers("number", self.number.value_at(progress));
        }
        let at = self.list.value_at(self.progress);
        sum.numbers("list", at.into_iter().flatten());
        let into = self.list.value_into(self.progress, &mut self.out);
        sum.int("value_into", into);
        sum.numbers("value_into", self.out.iter().copied());
    }
}

// ----------------------------------------------------------------- streaming

#[derive(Clone, Copy, Debug)]
enum StreamingOp {
    Push(Point2D),
    /// So many values that count up from the point, to fill the window of 100
    Burst(u8, Point2D),
    SetProgress(u8),
    SetSmooth(bool),
    Update(u32),
    Clear,
}

struct Streaming(StreamingAnimator<Point2D>);

pub fn run_streaming(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    drive(Streaming(StreamingAnimator::new()), rng, sum, fault)
}

impl Subject for Streaming {
    type Op = StreamingOp;

    fn next_op(&self, rng: &mut Rng) -> StreamingOp {
        match rng.below(80) {
            0 => StreamingOp::Clear,
            1..=8 => StreamingOp::Burst(rng.below(40) as u8, rng.point()),
            9..=24 => StreamingOp::SetProgress(progress(rng)),
            25..=28 => StreamingOp::SetSmooth(rng.one_in(2)),
            29..=39 => StreamingOp::Update(rng.bits()),
            _ => StreamingOp::Push(rng.point()),
        }
    }

    fn apply(&mut self, op: StreamingOp, sum: &mut Sum) {
        match op {
            StreamingOp::Push(p) => self.0.push_data(p),
            StreamingOp::Burst(n, p) => {
                for i in 0..n {
                    self.0.push_data(Point2D::new(p.x + f32::from(i), p.y));
                }
            }
            StreamingOp::SetProgress(progress) => self.0.set_interpolation_progress(progress),
            StreamingOp::SetSmooth(smooth) => self.0.set_smooth_interpolation(smooth),
            StreamingOp::Update(delta) => match self.0.update_with_delta(delta) {
                Ok(updated) => sum.int("updated", updated),
                Err(e) => sum.debug("updated", e),
            },
            StreamingOp::Clear => self.0.clear(),
        }
    }

    fn state(&mut self, sum: &mut Sum) {
        sum.len("len", self.0.len());
        sum.int("empty", self.0.is_empty());
        sum.len("capacity", self.0.capacity());
        sum.int("progress", self.0.interpolation_progress());
        sum.int("smooth", self.0.is_smooth_interpolation_enabled());
        sum.points("data", self.0.current_data());
    }
}

// ---------------------------------------------------------------- time-based

/// A clock that the sequence sets, also backwards.
struct Clock(Milliseconds);

impl TimeProvider for Clock {
    fn current_time_ms(&self) -> Milliseconds {
        self.0
    }
    fn current_time_us(&self) -> Microseconds {
        u64::from(self.0) * 1000
    }
    fn last_time_ms(&self) -> Milliseconds {
        0
    }
    fn last_time_us(&self) -> Microseconds {
        0
    }
    fn update_last_time_ms(&mut self, _: Milliseconds) {}
    fn update_last_time_us(&mut self, _: Microseconds) {}
}

#[derive(Clone, Copy, Debug)]
enum TimeOp {
    /// Set the clock forward, across its wrap where necessary, and poll.
    Forward(u32),
    /// Set the clock forward without a poll.
    Sleep(u32),
    Back(u32),
    Elapsed(u32),
    Reset,
    Duration(u32),
    Looping(bool),
}

struct TimeBased {
    timer: TimeBasedProgress,
    clock: Clock,
    elapsed: u32,
}

fn duration(rng: &mut Rng) -> u32 {
    match rng.below(8) {
        0 => rng.pick(&[0, 1, u32::MAX / 4, u32::MAX / 2, u32::MAX / 2 + 1, u32::MAX]),
        1 => rng.bits(),
        _ => 1 + rng.below(5_000),
    }
}

pub fn run_time_based(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    let duration = duration(rng);
    let subject = TimeBased {
        timer: if rng.one_in(2) {
            TimeBasedProgress::new_looping(duration)
        } else {
            TimeBasedProgress::new(duration)
        },
        // Some sequences cross the wrap of the clock early.
        clock: Clock(rng.pick(&[0, 1_000_000, u32::MAX - 5_000])),
        elapsed: 0,
    };
    drive(subject, rng, sum, fault)
}

impl Subject for TimeBased {
    type Op = TimeOp;

    fn next_op(&self, rng: &mut Rng) -> TimeOp {
        match rng.below(40) {
            0 => TimeOp::Reset,
            1..=2 => TimeOp::Duration(duration(rng)),
            3 => TimeOp::Looping(rng.one_in(2)),
            4..=5 => TimeOp::Back(rng.below(3_000)),
            6..=9 => TimeOp::Elapsed(rng.bits() >> rng.below(32)),
            10..=13 => TimeOp::Sleep(rng.below(2_000)),
            14..=17 => TimeOp::Forward(duration(rng)),
            _ => TimeOp::Forward(rng.below(200)),
        }
    }

    fn apply(&mut self, op: TimeOp, sum: &mut Sum) {
        match op {
            TimeOp::Forward(ms) => {
                self.clock.0 = self.clock.0.wrapping_add(ms);
                sum.int("progress", self.timer.progress_from_time(&self.clock));
            }
            TimeOp::Sleep(ms) => self.clock.0 = self.clock.0.wrapping_add(ms),
            TimeOp::Back(ms) => self.clock.0 = self.clock.0.wrapping_sub(ms),
            TimeOp::Elapsed(ms) => self.elapsed = ms,
            TimeOp::Reset => self.timer.reset(),
            TimeOp::Duration(ms) => self.timer.set_duration_ms(ms),
            TimeOp::Looping(looping) => self.timer.set_looping(looping),
        }
    }

    fn state(&mut self, sum: &mut Sum) {
        sum.int("complete", self.timer.is_complete(&self.clock));
        sum.int("duration", self.timer.duration_ms());
        sum.int("looping", self.timer.is_looping());
        let elapsed = self.timer.progress_from_elapsed(self.elapsed);
        sum.int("from elapsed", elapsed);
        // On a copy: a poll changes the timer.
        let next = self.timer.clone().progress_from_time(&self.clock);
        sum.int("next poll", next);
    }
}
