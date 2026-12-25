//! Time order of `RingBuffer` after a wrap-around.
//!
//! `pop`, `peek`, `peek_newest`, `recent`, `moving_average`, `rate_of_change`
//! and `iter_chronological` must agree on the time order (oldest to newest)
//! after any mix of `push`, `push_point`, `pop`, `extend` and `clear`. They are
//! compared after every step with a `VecDeque` reference model.
//!
//! The points hold small integers, so every `f32` sum is exact and the results
//! can be compared with `==`. Nothing here depends on the math backend.

use embedded_charts::data::{OverflowMode, Point2D, PointRingBuffer, RingBufferConfig};
use std::collections::VecDeque;

const MODES: [OverflowMode; 3] = [
    OverflowMode::Overwrite,
    OverflowMode::Reject,
    OverflowMode::Callback,
];

/// The `i`-th point of a sequence: `x` is the time stamp, `y` is not linear in
/// it, so a wrong end changes `rate_of_change`.
fn point(i: u32) -> Point2D {
    Point2D::new(i as f32, ((i * 7) % 31) as f32)
}

/// Small deterministic generator (xorshift32), so a failure is reproducible.
struct Rng(u32);

impl Rng {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

/// Reference queue: front is the oldest point, back the newest.
struct Model {
    queue: VecDeque<Point2D>,
    capacity: usize,
    mode: OverflowMode,
}

impl Model {
    /// Returns whether the point was accepted.
    fn push(&mut self, p: Point2D) -> bool {
        if self.capacity == 0 {
            return false;
        }
        if self.queue.len() == self.capacity {
            if self.mode == OverflowMode::Reject {
                return false;
            }
            self.queue.pop_front();
        }
        self.queue.push_back(p);
        true
    }

    fn moving_average(&self, window: usize) -> Option<Point2D> {
        let window = window.min(self.queue.len());
        if window == 0 {
            return None;
        }
        let tail = self.queue.iter().skip(self.queue.len() - window);
        let (x, y) = tail.fold((0.0, 0.0), |(x, y), p| (x + p.x, y + p.y));
        Some(Point2D::new(x / window as f32, y / window as f32))
    }

    fn rate_of_change(&self) -> Option<f32> {
        let (old, new) = (self.queue.front()?, self.queue.back()?);
        let dx = new.x - old.x;
        (dx != 0.0).then_some((new.y - old.y) / dx)
    }
}

/// Compares every time-ordered method with the model.
fn check<const N: usize>(ring: &PointRingBuffer<N>, model: &Model, context: &str) {
    let queue = &model.queue;
    let len = queue.len();
    assert_eq!(ring.len(), len, "len {context}");
    assert_eq!(ring.capacity(), model.capacity, "capacity {context}");
    assert_eq!(
        ring.remaining_capacity(),
        model.capacity - len,
        "remaining_capacity {context}"
    );
    assert_eq!(ring.is_empty(), len == 0, "is_empty {context}");
    assert_eq!(ring.is_full(), len == N, "is_full {context}");
    assert!(
        ring.iter_chronological().eq(queue.iter()),
        "iter_chronological {context}: {:?}, expected {queue:?}",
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
            "moving_average({n}) {context}"
        );
    }
    assert_eq!(
        ring.rate_of_change(),
        model.rate_of_change(),
        "rate_of_change {context}"
    );
    // `iter` has its own (storage) order, but must hold the same points.
    let mut stored: Vec<Point2D> = ring.iter().copied().collect();
    stored.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert!(stored.iter().eq(queue.iter()), "iter contents {context}");
}

/// One generated sequence of operations, checked after every step.
fn run<const N: usize>(mode: OverflowMode, seed: u32) {
    let config = RingBufferConfig::new().with_overflow_mode(mode);
    let mut ring = PointRingBuffer::<N>::with_config(config);
    let mut model = Model {
        queue: VecDeque::new(),
        capacity: N,
        mode,
    };
    let mut rng = Rng(seed);
    let mut next = 0;
    check(&ring, &model, "new");

    for step in 0..120 {
        let op = rng.below(32);
        let name = match op {
            0..=9 => {
                let accepted = model.push(point(next));
                assert_eq!(ring.push(point(next)).is_ok(), accepted);
                next += 1;
                "push"
            }
            10..=17 => {
                let accepted = model.push(point(next));
                assert_eq!(ring.push_point(point(next)).is_ok(), accepted);
                next += 1;
                "push_point"
            }
            18..=26 => {
                assert_eq!(
                    ring.pop(),
                    model.queue.pop_front(),
                    "pop N={N} {mode:?} seed={seed} step={step}"
                );
                "pop"
            }
            27..=30 => {
                let count = rng.below(2 * N as u32 + 2);
                let points = (next..next + count).map(point);
                let accepted = points.clone().filter(|p| model.push(*p)).count();
                assert_eq!(ring.extend(points).unwrap(), accepted);
                next += count;
                "extend"
            }
            _ => {
                ring.clear();
                model.queue.clear();
                "clear"
            }
        };
        let context = format!("after {name}, N={N} {mode:?} seed={seed} step={step}");
        check(&ring, &model, &context);
    }
}

fn run_all<const N: usize>() {
    for mode in MODES {
        for seed in 1..=60 {
            run::<N>(mode, seed);
        }
    }
}

#[test]
fn matches_a_queue_model_capacity_0() {
    run_all::<0>();
}

#[test]
fn matches_a_queue_model_capacity_1() {
    run_all::<1>();
}

#[test]
fn matches_a_queue_model_capacity_2() {
    run_all::<2>();
}

#[test]
fn matches_a_queue_model_capacity_3() {
    run_all::<3>();
}

#[test]
fn matches_a_queue_model_capacity_8() {
    run_all::<8>();
}

/// Pushes 1, 2, 3, 4 into three slots: 1 is evicted, 2 is the oldest.
fn wrapped() -> PointRingBuffer<3> {
    let mut ring = PointRingBuffer::new();
    for i in 1..=4 {
        ring.push(Point2D::new(i as f32, (i * i) as f32)).unwrap();
    }
    ring
}

fn xs<'a>(points: impl Iterator<Item = &'a Point2D>) -> Vec<f32> {
    points.map(|p| p.x).collect()
}

#[test]
fn reads_are_in_time_order_after_a_wrap() {
    let ring = wrapped();
    assert_eq!(xs(ring.iter_chronological()), [2.0, 3.0, 4.0]);
    assert_eq!(ring.peek().unwrap().x, 2.0);
    assert_eq!(ring.peek_newest().unwrap().x, 4.0);
    assert_eq!(xs(ring.recent(2)), [3.0, 4.0]);
    assert_eq!(ring.moving_average(1), Some(Point2D::new(4.0, 16.0)));
    // (16 - 4) / (4 - 2)
    assert_eq!(ring.rate_of_change(), Some(6.0));
}

#[test]
fn pop_removes_the_oldest_and_later_pushes_stay_in_order() {
    let mut ring = wrapped();
    assert_eq!(ring.pop().unwrap().x, 2.0);
    assert_eq!(xs(ring.iter_chronological()), [3.0, 4.0]);
    ring.push(Point2D::new(5.0, 25.0)).unwrap();
    assert_eq!(xs(ring.iter_chronological()), [3.0, 4.0, 5.0]);
    ring.push(Point2D::new(6.0, 36.0)).unwrap();
    assert_eq!(xs(ring.iter_chronological()), [4.0, 5.0, 6.0]);
}
