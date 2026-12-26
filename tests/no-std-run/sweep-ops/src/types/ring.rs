//! `data::ring_buffer`.

use crate::{drive, rng::Rng, sum::Sum, Fault, Subject};
use core::sync::atomic::{AtomicU32, Ordering};
use embedded_charts::data::{
    OverflowMode, Point2D, PointRingBuffer, RingBufferConfig, RingBufferEvent,
};

/// What a sequence starts with.
#[derive(Clone, Copy, Debug)]
pub struct Setup {
    /// One of [`CAPACITIES`]
    pub capacity: usize,
    pub mode: OverflowMode,
    pub events: bool,
    pub track_bounds: bool,
    pub preallocate: bool,
    /// Share of the operations that add values, in percent. Low, so that the
    /// buffer runs empty, or high, so that it stays full.
    pub adding: u32,
}

pub const CAPACITIES: [usize; 5] = [0, 1, 2, 7, 16];

/// The largest number that a `usize` holds on every machine
const LARGE: usize = u32::MAX as usize;

#[derive(Clone, Copy, Debug)]
pub enum Op {
    Push(Point2D),
    PushPoint(Point2D),
    /// The first so many of the points
    Extend(usize, [Point2D; 4]),
    Pop,
    Clear,
    ResetStats,
    MovingAverage(usize),
    Recent(usize),
    /// `downsample`, `downsample_into` and `downsample_iter`
    Downsample(usize),
    /// The first value with a `y` above this
    Find(f32),
}

impl Setup {
    pub fn new(rng: &mut Rng) -> Self {
        Self {
            // Capacity 0 stores nothing: a few sequences are enough.
            capacity: if rng.one_in(20) {
                0
            } else {
                rng.pick(&CAPACITIES[1..])
            },
            mode: rng.pick(&[
                OverflowMode::Overwrite,
                OverflowMode::Overwrite,
                OverflowMode::Callback,
                OverflowMode::Reject,
            ]),
            events: !rng.one_in(8),
            track_bounds: !rng.one_in(6),
            preallocate: rng.one_in(2),
            adding: rng.pick(&[35, 50, 70]),
        }
    }

    pub fn buffer<const N: usize>(&self, handler: fn(RingBufferEvent)) -> PointRingBuffer<N> {
        let config = RingBufferConfig::new()
            .with_overflow_mode(self.mode)
            .with_enable_events(self.events)
            .with_track_bounds(self.track_bounds)
            .with_preallocate(self.preallocate);
        let mut ring = PointRingBuffer::with_config(config);
        ring.set_event_handler(handler);
        ring
    }

    pub fn next_op(&self, rng: &mut Rng) -> Op {
        if rng.below(100) < self.adding {
            return match rng.below(8) {
                0..=4 => Op::PushPoint(rng.point()),
                5..=6 => Op::Push(rng.point()),
                _ => Op::Extend(rng.index(5), core::array::from_fn(|_| rng.point())),
            };
        }
        match rng.below(20) {
            0..=8 => Op::Pop,
            9 => Op::Clear,
            10 => Op::ResetStats,
            11..=13 => Op::MovingAverage(rng.pick(&[0, 1, 2, 3, 5, 16, LARGE])),
            14..=15 => Op::Recent(rng.pick(&[0, 1, 2, 4, 16, LARGE])),
            16..=17 => Op::Downsample(rng.pick(&[0, 1, 2, 3, 16, LARGE])),
            _ => Op::Find(rng.value()),
        }
    }
}

/// Number and order of the events of a sequence. Load and store only:
/// Cortex-M0 has no other atomic operations.
static EVENTS: AtomicU32 = AtomicU32::new(0);

fn on_event(event: RingBufferEvent) {
    let events = EVENTS.load(Ordering::Relaxed);
    let next = events.wrapping_mul(31).wrapping_add(event as u32 + 1);
    EVENTS.store(next, Ordering::Relaxed);
}

struct Ring<const N: usize> {
    setup: Setup,
    ring: PointRingBuffer<N>,
}

pub fn run(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    let setup = Setup::new(rng);
    match setup.capacity {
        0 => run_with::<0>(setup, rng, sum, fault),
        1 => run_with::<1>(setup, rng, sum, fault),
        2 => run_with::<2>(setup, rng, sum, fault),
        7 => run_with::<7>(setup, rng, sum, fault),
        16 => run_with::<16>(setup, rng, sum, fault),
        other => panic!("capacity {other}"),
    }
}

fn run_with<const N: usize>(setup: Setup, rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    EVENTS.store(0, Ordering::Relaxed);
    let ring = setup.buffer::<N>(on_event);
    drive(Ring { setup, ring }, rng, sum, fault)
}

impl<const N: usize> Subject for Ring<N> {
    type Op = Op;

    fn next_op(&self, rng: &mut Rng) -> Op {
        self.setup.next_op(rng)
    }

    fn apply(&mut self, op: Op, sum: &mut Sum) {
        let ring = &mut self.ring;
        match op {
            Op::Push(p) => sum.done("push", ring.push(p)),
            Op::PushPoint(p) => sum.done("push_point", ring.push_point(p)),
            Op::Extend(n, points) => {
                let mut left = points.into_iter().take(n);
                match ring.extend(left.by_ref()) {
                    Ok(added) => sum.len("extend", added),
                    Err(e) => sum.debug("extend", e),
                }
                sum.len("not taken", left.count());
            }
            Op::Pop => sum.points("pop", ring.pop()),
            Op::Clear => ring.clear(),
            Op::ResetStats => ring.reset_stats(),
            Op::MovingAverage(window) => sum.points("average", ring.moving_average(window)),
            Op::Recent(n) => sum.points("recent", ring.recent(n).copied()),
            Op::Downsample(factor) => {
                sum.points("downsample", ring.downsample(factor));
                let mut out = heapless::Vec::new();
                ring.downsample_into(factor, &mut out);
                sum.points("downsample_into", out);
                sum.points("downsample_iter", ring.downsample_iter(factor));
            }
            Op::Find(y) => sum.points("find", ring.find(|p| p.y > y).copied()),
        }
    }

    fn state(&mut self, sum: &mut Sum) {
        let ring = &self.ring;
        sum.len("len", ring.len());
        sum.len("capacity", ring.capacity());
        sum.len("free", ring.remaining_capacity());
        sum.int("empty", ring.is_empty());
        sum.int("full", ring.is_full());
        sum.points("oldest", ring.peek().copied());
        sum.points("newest", ring.peek_newest().copied());
        sum.points("storage", ring.iter().copied());
        sum.points("time", ring.iter_chronological().copied());
        ring.for_each(|p| sum.point("for_each", *p));
        sum.bounds("bounds", ring.bounds());
        sum.numbers("rate", ring.rate_of_change());
        let stats = ring.stats();
        sum.int("writes", stats.total_writes);
        sum.int("reads", stats.total_reads);
        sum.int("overflows", stats.overflow_count);
        sum.len("peak", stats.peak_usage);
        sum.int("events", EVENTS.load(Ordering::Relaxed));
    }
}
