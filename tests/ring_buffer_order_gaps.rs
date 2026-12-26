//! Time order of `RingBuffer` where `x` says nothing about it, and with an event
//! handler attached.
//!
//! Time order is insertion order. `tests/ring_buffer_order.rs` compares it with
//! a queue model using steadily increasing `x` and no handler; here `x` often
//! repeats and sometimes decreases, and a second set of runs checks that an
//! event handler changes no result.
//!
//! The points hold small integers, so every `f32` sum is exact and the results
//! can be compared with `==`. Nothing here depends on the math backend. A
//! failure names the capacity, mode, seed and step, which reproduce it.

use embedded_charts::data::{
    OverflowMode, Point2D, PointRingBuffer, RingBufferConfig, RingBufferEvent,
};
use std::cell::Cell;
use std::collections::VecDeque;

const MODES: [OverflowMode; 3] = [
    OverflowMode::Overwrite,
    OverflowMode::Reject,
    OverflowMode::Callback,
];

const SEEDS: u32 = 60;
const STEPS: u32 = 120;

/// Small deterministic generator (xorshift32).
struct Rng(u32);

impl Rng {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

#[derive(Debug)]
enum Op {
    Push(Point2D),
    PushPoint(Point2D),
    Pop,
    Extend(Vec<Point2D>),
    Clear,
}

/// What an operation returned.
#[derive(Debug, PartialEq)]
enum Outcome {
    Pushed(bool),
    Popped(Option<Point2D>),
    Extended(usize),
    Cleared,
}

/// The next point: `x` is one of four values, so it repeats and goes back; `y`
/// is different for every point, so it tells points with the same `x` apart.
fn point(rng: &mut Rng, next_y: &mut u32) -> Point2D {
    let x = rng.below(4);
    let y = *next_y;
    *next_y += 1;
    Point2D::new(x as f32, y as f32)
}

/// The operations of one seed, for a buffer of `capacity` slots.
fn operations(capacity: usize, seed: u32) -> Vec<Op> {
    let mut rng = Rng(seed);
    let mut next_y = 0;
    (0..STEPS)
        .map(|_| match rng.below(32) {
            0..=9 => Op::Push(point(&mut rng, &mut next_y)),
            10..=17 => Op::PushPoint(point(&mut rng, &mut next_y)),
            18..=26 => Op::Pop,
            27..=30 => {
                let count = rng.below(2 * capacity as u32 + 2);
                Op::Extend((0..count).map(|_| point(&mut rng, &mut next_y)).collect())
            }
            _ => Op::Clear,
        })
        .collect()
}

fn apply<const N: usize>(ring: &mut PointRingBuffer<N>, op: &Op) -> Outcome {
    match op {
        Op::Push(p) => Outcome::Pushed(ring.push(*p).is_ok()),
        Op::PushPoint(p) => Outcome::Pushed(ring.push_point(*p).is_ok()),
        Op::Pop => Outcome::Popped(ring.pop()),
        Op::Extend(points) => Outcome::Extended(ring.extend(points.iter().copied()).unwrap()),
        Op::Clear => {
            ring.clear();
            Outcome::Cleared
        }
    }
}

/// Reference queue: front is the oldest point, back the newest.
struct Model {
    queue: VecDeque<Point2D>,
    capacity: usize,
    mode: OverflowMode,
}

impl Model {
    fn new(capacity: usize, mode: OverflowMode) -> Self {
        Self {
            queue: VecDeque::new(),
            capacity,
            mode,
        }
    }

    /// Returns whether the point was accepted.
    fn push(&mut self, p: Point2D) -> bool {
        if self.queue.len() == self.capacity {
            if self.mode == OverflowMode::Reject {
                return false;
            }
            self.queue.pop_front();
        }
        self.queue.push_back(p);
        true
    }

    fn apply(&mut self, op: &Op) -> Outcome {
        match op {
            Op::Push(p) | Op::PushPoint(p) => Outcome::Pushed(self.push(*p)),
            Op::Pop => Outcome::Popped(self.queue.pop_front()),
            Op::Extend(points) => {
                Outcome::Extended(points.iter().filter(|p| self.push(**p)).count())
            }
            Op::Clear => {
                self.queue.clear();
                Outcome::Cleared
            }
        }
    }

    fn moving_average(&self, window: usize) -> Option<Point2D> {
        let window = window.min(self.queue.len());
        if window == 0 {
            return None;
        }
        let newest = self.queue.iter().skip(self.queue.len() - window);
        let (x, y) = newest.fold((0.0, 0.0), |(x, y), p| (x + p.x, y + p.y));
        Some(Point2D::new(x / window as f32, y / window as f32))
    }

    /// As documented: from the oldest to the newest point, `None` if both have
    /// the same `x`, whatever lies between them.
    fn rate_of_change(&self) -> Option<f32> {
        let (old, new) = (self.queue.front()?, self.queue.back()?);
        let dx = new.x - old.x;
        (dx != 0.0).then_some((new.y - old.y) / dx)
    }
}

/// Compares every time-ordered method with the model (`pop` is compared through
/// its [`Outcome`]).
fn check<const N: usize>(ring: &PointRingBuffer<N>, model: &Model, context: &str) {
    let queue = &model.queue;
    let len = queue.len();
    assert_eq!(ring.len(), len, "len {context}");
    assert!(
        ring.iter_chronological().eq(queue.iter()),
        "iter_chronological {context}: {:?}, model {queue:?}",
        ring.iter_chronological().collect::<Vec<_>>()
    );
    assert_eq!(ring.peek(), queue.front(), "peek {context}");
    assert_eq!(ring.peek_newest(), queue.back(), "peek_newest {context}");
    for n in (0..=len + 1).chain([usize::MAX]) {
        assert!(
            ring.recent(n).eq(queue.iter().skip(len.saturating_sub(n))),
            "recent({n}) {context}: {:?}, model {queue:?}",
            ring.recent(n).collect::<Vec<_>>()
        );
        assert_eq!(
            ring.moving_average(n),
            model.moving_average(n),
            "moving_average({n}) {context}, model {queue:?}"
        );
    }
    assert_eq!(
        ring.rate_of_change(),
        model.rate_of_change(),
        "rate_of_change {context}, model {queue:?}"
    );
}

fn config(mode: OverflowMode) -> RingBufferConfig {
    RingBufferConfig::new().with_overflow_mode(mode)
}

/// Mixed operations in every mode, checked after every step. Also makes sure
/// that the generated states include the cases this file is about.
fn repeated_and_unordered_x<const N: usize>() {
    for mode in MODES {
        let (mut repeated, mut decreasing, mut equal_ends) = (false, false, false);
        for seed in 1..=SEEDS {
            let mut ring = PointRingBuffer::<N>::with_config(config(mode));
            let mut model = Model::new(N, mode);
            for (step, op) in operations(N, seed).iter().enumerate() {
                let context = format!("after {op:?}, N={N} {mode:?} seed={seed} step={step}");
                assert_eq!(apply(&mut ring, op), model.apply(op), "{context}");
                check(&ring, &model, &context);

                let q = &model.queue;
                let mut pairs = q.iter().zip(q.iter().skip(1));
                repeated |= pairs.clone().any(|(a, b)| a.x == b.x);
                decreasing |= pairs.any(|(a, b)| a.x > b.x);
                if let (Some(old), Some(new)) = (q.front(), q.back()) {
                    equal_ends |= old.x == new.x && q.iter().any(|p| p.x != old.x);
                }
            }
        }
        if N >= 2 {
            assert!(repeated && decreasing, "N={N} {mode:?}");
        }
        if N >= 3 {
            assert!(equal_ends, "N={N} {mode:?}");
        }
    }
}

#[test]
fn repeated_and_unordered_x_capacity_1() {
    repeated_and_unordered_x::<1>();
}

#[test]
fn repeated_and_unordered_x_capacity_2() {
    repeated_and_unordered_x::<2>();
}

#[test]
fn repeated_and_unordered_x_capacity_3() {
    repeated_and_unordered_x::<3>();
}

#[test]
fn repeated_and_unordered_x_capacity_8() {
    repeated_and_unordered_x::<8>();
}

#[test]
fn equal_x_at_both_ends_of_a_wrapped_buffer_has_no_rate() {
    for mode in [OverflowMode::Overwrite, OverflowMode::Callback] {
        let mut ring = PointRingBuffer::<3>::with_config(config(mode));
        // The first point is overwritten: (5, 1), (9, 2), (5, 3) remain.
        for (x, y) in [(0.0, 0.0), (5.0, 1.0), (9.0, 2.0), (5.0, 3.0)] {
            ring.push(Point2D::new(x, y)).unwrap();
        }
        assert_eq!(ring.rate_of_change(), None, "{mode:?}");
        assert_eq!(ring.peek(), Some(&Point2D::new(5.0, 1.0)), "{mode:?}");
        assert_eq!(
            ring.peek_newest(),
            Some(&Point2D::new(5.0, 3.0)),
            "{mode:?}"
        );
    }
}

std::thread_local! {
    /// Number of events the handler has received on this thread.
    static EVENTS: Cell<usize> = const { Cell::new(0) };
}

fn record(_: RingBufferEvent) {
    EVENTS.with(|events| events.set(events.get() + 1));
}

/// The same operations on a buffer with a handler and on one without.
fn handler_changes_nothing<const N: usize>() {
    for mode in MODES {
        for seed in 1..=SEEDS {
            let mut plain = PointRingBuffer::<N>::with_config(config(mode));
            let mut observed =
                PointRingBuffer::<N>::with_config(config(mode).with_enable_events(true));
            observed.set_event_handler(record);
            let mut model = Model::new(N, mode);
            EVENTS.with(|events| events.set(0));

            for (step, op) in operations(N, seed).iter().enumerate() {
                let context = format!("after {op:?}, N={N} {mode:?} seed={seed} step={step}");
                let expected = model.apply(op);
                assert_eq!(apply(&mut plain, op), expected, "plain {context}");
                assert_eq!(apply(&mut observed, op), expected, "observed {context}");
                check(&plain, &model, &format!("(plain) {context}"));
                check(&observed, &model, &format!("(observed) {context}"));
                // Storage order too, not only time order.
                assert!(observed.iter().eq(plain.iter()), "iter {context}");
            }

            let events = EVENTS.with(Cell::get);
            assert!(events > 0, "no events, N={N} {mode:?} seed={seed}");
        }
    }
}

#[test]
fn event_handler_changes_nothing_capacity_1() {
    handler_changes_nothing::<1>();
}

#[test]
fn event_handler_changes_nothing_capacity_2() {
    handler_changes_nothing::<2>();
}

#[test]
fn event_handler_changes_nothing_capacity_3() {
    handler_changes_nothing::<3>();
}

#[test]
fn event_handler_changes_nothing_capacity_8() {
    handler_changes_nothing::<8>();
}
