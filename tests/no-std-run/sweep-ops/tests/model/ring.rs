//! The model of `RingBuffer`, written from its documentation.

use crate::{check, Known, Pair, Seen};
use embedded_charts::data::RingBufferEvent::{
    self, BoundsChanged, BufferEmpty, BufferFull, DataAdded, DataOverwritten,
};
use embedded_charts::data::{OverflowMode, Point2D, PointRingBuffer};
use std::cell::RefCell;
use std::collections::VecDeque;
use sweep_ops::rng::Rng;
use sweep_ops::types::ring::{Op, Setup};

/// One wrong operation or rule each, to prove that the comparison notices it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Does not count the write
    Push,
    /// Does not extend the bounds
    PushPoint,
    /// Returns the number of values stored instead of accepted
    Extend,
    /// Takes the newest value
    Pop,
    /// Keeps the bounds
    Clear,
    /// Keeps the peak
    ResetStats,
    /// Averages the oldest values
    MovingAverage,
    /// Keeps the bits below the unit of the sum
    AverageUnit,
    /// Newest first
    Recent,
    /// In time order
    Downsample,
    /// In time order
    Find,
    /// Replaces the newest value
    Overwrite,
    /// Overwrites in `Reject` mode
    Reject,
    /// Does not recompute the bounds
    Rescan,
    /// Lets a NaN into the bounds
    Nan,
    /// `BufferFull` before `DataAdded`
    EventOrder,
}

pub const CHANGES: &[Change] = &[
    Change::Push,
    Change::PushPoint,
    Change::Extend,
    Change::Pop,
    Change::Clear,
    Change::ResetStats,
    Change::MovingAverage,
    Change::AverageUnit,
    Change::Recent,
    Change::Downsample,
    Change::Find,
    Change::Overwrite,
    Change::Reject,
    Change::Rescan,
    Change::Nan,
    Change::EventOrder,
];

/// `[min_x, max_x, min_y, max_y]`
type Bounds = [f32; 4];

struct Model {
    setup: Setup,
    change: Option<Change>,
    /// Oldest first
    values: VecDeque<Point2D>,
    /// Storage slot of the oldest value
    oldest_slot: usize,
    bounds: Option<Bounds>,
    writes: u64,
    reads: u64,
    overflows: u64,
    peak: usize,
    events: Vec<RingBufferEvent>,
}

/// NaN equals NaN: a bound is NaN while no point has a number there.
fn same(a: f32, b: f32) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

fn same_bounds(a: Option<Bounds>, b: Option<Bounds>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.iter().zip(&b).all(|(a, b)| same(*a, *b)),
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// The mean as `RingBuffer::moving_average` and `window_mean` in
/// `src/data/ring_buffer.rs` document it. No tolerance: the rule gives one
/// `f32`, which the library must return.
///
/// It was the `f32` sum divided by the count until 73a7f9e4. That left the
/// window (and overflowed), so the library was changed on purpose. Since
/// 922d55e9 the values are added as integers in units of a fraction of the last
/// bit of the largest one (1/128 since 2dc4913b). Bits below the unit are cut
/// off, so 100 next to `f32::MAX` counts as 0, and the mean of `-f32::MAX`,
/// `f32::MAX` and 100 is 0 and not 33.3. Before rounding that is less than one
/// unit away from the exact mean.
fn mean(values: &[f32], cut: bool) -> f32 {
    if values.iter().any(|v| !v.is_finite()) {
        // Finite values do not count next to an infinity. A NaN, or infinities
        // of both signs, give NaN.
        return values.iter().filter(|v| !v.is_finite()).sum();
    }
    let largest = values.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    let last_bit = f64::from(largest.max(f32::MIN_POSITIVE).to_bits() >> 23) - 150.0;
    // No unit below the smallest `f32`, of which every value is a multiple.
    let unit = (last_bit - 7.0).max(-149.0).exp2();
    let in_units = values.iter().map(|&v| f64::from(v) / unit);
    // Whole units: below 2^31 each and at most 16 of them, so `f64` adds them
    // exactly. The quotient is rounded twice, to `f64` and to `f32`; with so
    // small a count it is never so close to a tie that this matters.
    let sum: f64 = in_units.map(|v| if cut { v.trunc() } else { v }).sum();
    (sum / values.len() as f64 * unit) as f32
}

impl Model {
    fn is(&self, change: Change) -> bool {
        self.change == Some(change)
    }

    /// `bounds` with one more point. A NaN coordinate is ignored.
    fn include(&self, bounds: Bounds, p: Point2D) -> Bounds {
        let lower = |a: f32, b: f32| if a.is_nan() || b < a { b } else { a };
        let upper = |a: f32, b: f32| if a.is_nan() || b > a { b } else { a };
        if self.is(Change::Nan) && p.x.is_nan() {
            return [p.x, p.x, lower(bounds[2], p.y), upper(bounds[3], p.y)];
        }
        [
            lower(bounds[0], p.x),
            upper(bounds[1], p.x),
            lower(bounds[2], p.y),
            upper(bounds[3], p.y),
        ]
    }

    /// The bounds after `removed` is gone: recomputed from every stored point
    /// if it lay on one of them. Returns whether it did.
    fn remove_from_bounds(&mut self, removed: Point2D) -> bool {
        let Some(b) = self.bounds else {
            return false;
        };
        let on_bound = same(removed.x, b[0])
            || same(removed.x, b[1])
            || same(removed.y, b[2])
            || same(removed.y, b[3]);
        if !on_bound || self.is(Change::Rescan) {
            return false;
        }
        let nothing = [f32::NAN; 4];
        let fresh = self.values.iter().fold(nothing, |b, p| self.include(b, *p));
        self.bounds = Some(fresh);
        true
    }

    /// Returns whether the value was accepted.
    fn push(&mut self, p: Point2D, extend_bounds: bool) -> bool {
        let capacity = self.setup.capacity;
        let full = self.values.len() == capacity;
        let refuse = self.setup.mode == OverflowMode::Reject && !self.is(Change::Reject);
        if capacity == 0 || (full && refuse) {
            return false;
        }
        self.writes += u64::from(!self.is(Change::Push));
        let mut removed = None;
        if full {
            self.overflows += 1;
            self.events.push(DataOverwritten);
            if self.is(Change::Overwrite) {
                removed = self.values.pop_back();
            } else {
                removed = self.values.pop_front();
                self.oldest_slot = (self.oldest_slot + 1) % capacity;
            }
        }
        self.values.push_back(p);
        self.peak = self.peak.max(self.values.len());
        self.events.push(DataAdded);
        if !full && self.values.len() == capacity {
            self.events.push(BufferFull);
            if self.is(Change::EventOrder) {
                let n = self.events.len();
                self.events.swap(n - 1, n - 2);
            }
        }
        let before = self.bounds;
        let recomputed = removed.is_some_and(|old| self.remove_from_bounds(old));
        let extend = extend_bounds && self.setup.track_bounds && !self.is(Change::PushPoint);
        if extend && !recomputed {
            let bounds = self.bounds.unwrap_or([f32::NAN; 4]);
            self.bounds = Some(self.include(bounds, p));
        }
        self.report_bounds(before);
        true
    }

    fn report_bounds(&mut self, before: Option<Bounds>) {
        if !same_bounds(before, self.bounds) {
            self.events.push(BoundsChanged);
        }
    }

    fn pop(&mut self) -> Option<Point2D> {
        let value = if self.is(Change::Pop) {
            self.values.pop_back()?
        } else {
            self.values.pop_front()?
        };
        self.reads += 1;
        // The remaining values are in time order again.
        self.oldest_slot = 0;
        let before = self.bounds;
        if self.values.is_empty() {
            self.events.push(BufferEmpty);
            self.bounds = None;
        } else {
            self.remove_from_bounds(value);
        }
        self.report_bounds(before);
        Some(value)
    }

    fn clear(&mut self) {
        self.values.clear();
        self.oldest_slot = 0;
        self.events.push(BufferEmpty);
        let before = self.bounds;
        if !self.is(Change::Clear) {
            self.bounds = None;
        }
        self.report_bounds(before);
    }

    /// Slot by slot
    fn storage(&self) -> Vec<Point2D> {
        let mut values: Vec<_> = self.values.iter().copied().collect();
        values.rotate_right(self.oldest_slot);
        values
    }

    fn newest(&self, n: usize) -> impl Iterator<Item = Point2D> + '_ {
        let skip = self.values.len().saturating_sub(n);
        self.values.iter().copied().skip(skip)
    }

    fn moving_average(&self, window: usize) -> Option<Point2D> {
        let n = window.min(self.values.len());
        let points: Vec<_> = if self.is(Change::MovingAverage) {
            self.values.iter().copied().take(n).collect()
        } else {
            self.newest(n).collect()
        };
        let mean = |of: fn(&Point2D) -> f32| {
            let values: Vec<f32> = points.iter().map(of).collect();
            mean(&values, !self.is(Change::AverageUnit))
        };
        (n > 0).then(|| Point2D::new(mean(|p| p.x), mean(|p| p.y)))
    }

    fn rate_of_change(&self) -> Option<f32> {
        let (oldest, newest) = (self.values.front()?, self.values.back()?);
        let dx = newest.x - oldest.x;
        let rate = (newest.y - oldest.y) / dx;
        (self.values.len() >= 2 && dx != 0.0 && dx.is_finite() && rate.is_finite()).then_some(rate)
    }

    fn apply(&mut self, op: Op, seen: &mut Seen) {
        match op {
            Op::Push(p) => seen.count("push", self.push(p, false)),
            Op::PushPoint(p) => seen.count("push_point", self.push(p, true)),
            Op::Extend(n, points) => {
                // In `Reject` mode the first refused value is dropped and
                // nothing more is taken; otherwise the whole iterator is.
                let mut left = points.into_iter().take(n);
                let mut added = 0;
                for p in left.by_ref() {
                    if self.push(p, false) {
                        added += 1;
                    } else if self.setup.mode == OverflowMode::Reject {
                        break;
                    }
                }
                if self.is(Change::Extend) {
                    added = added.min(self.values.len());
                }
                seen.count("extend", added);
                seen.count("extend, not taken", left.count());
            }
            Op::Pop => {
                let popped = self.pop();
                seen.points("pop", popped);
            }
            Op::Clear => self.clear(),
            Op::ResetStats => {
                (self.writes, self.reads, self.overflows) = (0, 0, 0);
                if !self.is(Change::ResetStats) {
                    self.peak = 0;
                }
            }
            Op::MovingAverage(n) => seen.points("moving_average", self.moving_average(n)),
            Op::Recent(n) => {
                let mut recent: Vec<_> = self.newest(n).collect();
                if self.is(Change::Recent) {
                    recent.reverse();
                }
                seen.points("recent", recent);
            }
            Op::Downsample(factor) => {
                let values = if self.is(Change::Downsample) {
                    self.values.iter().copied().collect()
                } else {
                    self.storage()
                };
                let points: Vec<_> = values.into_iter().step_by(factor.max(1)).collect();
                seen.points("downsample", points.clone());
                seen.points("downsample_into", points.clone());
                seen.points("downsample_iter", points);
            }
            Op::Find(y) => {
                let values = if self.is(Change::Find) {
                    self.values.iter().copied().collect()
                } else {
                    self.storage()
                };
                seen.points("find", values.into_iter().find(|p| p.y > y));
            }
        }
    }

    fn state(&self, seen: &mut Seen) {
        let (n, capacity) = (self.values.len(), self.setup.capacity);
        seen.count("len", n);
        seen.count("capacity", capacity);
        seen.count("remaining_capacity", capacity - n);
        seen.count("is_empty", n == 0);
        seen.count("is_full", n == capacity);
        seen.points("peek", self.values.front().copied());
        seen.points("peek_newest", self.values.back().copied());
        seen.points("iter", self.storage());
        seen.points("for_each", self.storage());
        seen.points("iter_chronological", self.values.iter().copied());
        seen.numbers("bounds", self.bounds.into_iter().flatten());
        seen.numbers("rate_of_change", self.rate_of_change());
        seen.count("total_writes", self.writes);
        seen.count("total_reads", self.reads);
        seen.count("overflow_count", self.overflows);
        seen.count("peak_usage", self.peak);
    }
}

thread_local! {
    /// The handler is a plain function, and tests run in threads.
    static EVENTS: RefCell<Vec<RingBufferEvent>> = const { RefCell::new(Vec::new()) };
}

struct Ring<const N: usize> {
    ring: PointRingBuffer<N>,
    model: Model,
}

impl<const N: usize> Ring<N> {
    fn new(setup: Setup, change: Option<Change>) -> Self {
        EVENTS.take();
        Self {
            ring: setup.buffer(|event| EVENTS.with_borrow_mut(|e| e.push(event))),
            model: Model {
                setup,
                change,
                values: VecDeque::new(),
                oldest_slot: 0,
                bounds: None,
                writes: 0,
                reads: 0,
                overflows: 0,
                peak: 0,
                events: Vec::new(),
            },
        }
    }

    fn apply(&mut self, op: Op, seen: &mut Seen) {
        let ring = &mut self.ring;
        match op {
            Op::Push(p) => seen.count("push", ring.push(p).is_ok()),
            Op::PushPoint(p) => seen.count("push_point", ring.push_point(p).is_ok()),
            Op::Extend(n, points) => {
                let mut left = points.into_iter().take(n);
                let added = ring.extend(left.by_ref()).expect("extend reports no error");
                seen.count("extend", added);
                seen.count("extend, not taken", left.count());
            }
            Op::Pop => seen.points("pop", ring.pop()),
            Op::Clear => ring.clear(),
            Op::ResetStats => ring.reset_stats(),
            Op::MovingAverage(n) => seen.points("moving_average", ring.moving_average(n)),
            Op::Recent(n) => seen.points("recent", ring.recent(n).copied()),
            Op::Downsample(factor) => {
                seen.points("downsample", ring.downsample(factor));
                let mut out = heapless::Vec::new();
                ring.downsample_into(factor, &mut out);
                seen.points("downsample_into", out);
                seen.points("downsample_iter", ring.downsample_iter(factor));
            }
            Op::Find(y) => seen.points("find", ring.find(|p| p.y > y).copied()),
        }
    }

    fn state(&self, seen: &mut Seen) {
        let ring = &self.ring;
        seen.count("len", ring.len());
        seen.count("capacity", ring.capacity());
        seen.count("remaining_capacity", ring.remaining_capacity());
        seen.count("is_empty", ring.is_empty());
        seen.count("is_full", ring.is_full());
        seen.points("peek", ring.peek().copied());
        seen.points("peek_newest", ring.peek_newest().copied());
        seen.points("iter", ring.iter().copied());
        let mut all = Vec::new();
        ring.for_each(|p| all.push(*p));
        seen.points("for_each", all);
        seen.points("iter_chronological", ring.iter_chronological().copied());
        let bounds = ring.bounds().map(|b| [b.min_x, b.max_x, b.min_y, b.max_y]);
        seen.numbers("bounds", bounds.into_iter().flatten());
        seen.numbers("rate_of_change", ring.rate_of_change());
        let stats = ring.stats();
        seen.count("total_writes", stats.total_writes);
        seen.count("total_reads", stats.total_reads);
        seen.count("overflow_count", stats.overflow_count);
        seen.count("peak_usage", stats.peak_usage);
    }
}

/// `tests/ring_buffer_bounds_events.rs` of the main package has these as its
/// `known:` tests: a changed bound that no `BoundsChanged` reports.
fn known_gap(op: Op, before: Option<Bounds>, after: Option<Bounds>) -> Option<&'static str> {
    match (op, before, after) {
        (Op::Pop, Some(_), None) => Some("no BoundsChanged when pop empties the buffer"),
        (Op::Clear, Some(_), None) => Some("no BoundsChanged when clear drops the bounds"),
        (Op::PushPoint(_), Some(before), Some(after)) => {
            // Bounds that already were numbers stay as they are.
            let only_from_nan = before
                .iter()
                .zip(&after)
                .all(|(b, a)| same(*b, *a) || b.is_nan());
            only_from_nan.then_some("no BoundsChanged when a number replaces NaN bounds")
        }
        _ => None,
    }
}

impl<const N: usize> Pair for Ring<N> {
    type Op = Op;

    fn step(&mut self, op: Op, known: &mut Known) -> (Seen, Seen) {
        let (mut library, mut model) = (Seen::default(), Seen::default());
        let before = self.model.bounds;
        self.apply(op, &mut library);
        self.model.apply(op, &mut model);

        let mut expected = std::mem::take(&mut self.model.events);
        if !self.model.setup.events {
            expected.clear();
        }
        let events = EVENTS.take();
        if let Some(gap) = known_gap(op, before, self.model.bounds) {
            if expected.split_last() == Some((&BoundsChanged, &events[..])) {
                *known.entry(gap).or_default() += 1;
                expected.pop();
            }
        }
        for (seen, events) in [(&mut library, events), (&mut model, expected)] {
            seen.numbers("events", events.iter().map(|e| *e as u8 as f32));
        }

        self.state(&mut library);
        self.model.state(&mut model);
        (library, model)
    }
}

pub fn run(number: u32, change: Option<Change>, known: &mut Known) -> Result<(), String> {
    fn with<const N: usize>(
        number: u32,
        setup: Setup,
        change: Option<Change>,
        rng: &mut Rng,
        known: &mut Known,
    ) -> Result<(), String> {
        let new = || Ring::<N>::new(setup, change);
        let next_op = |rng: &mut Rng| setup.next_op(rng);
        check("ring", number, &setup, new, next_op, rng, known)
    }
    let mut rng = Rng::new("ring", number);
    let setup = Setup::new(&mut rng);
    match setup.capacity {
        0 => with::<0>(number, setup, change, &mut rng, known),
        1 => with::<1>(number, setup, change, &mut rng, known),
        2 => with::<2>(number, setup, change, &mut rng, known),
        7 => with::<7>(number, setup, change, &mut rng, known),
        16 => with::<16>(number, setup, change, &mut rng, known),
        other => panic!("capacity {other}"),
    }
}
