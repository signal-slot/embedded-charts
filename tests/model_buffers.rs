//! `RingBuffer` and the streaming buffers against a plain queue, on random
//! operation sequences. The whole visible state is compared after every step,
//! and proptest shrinks a failure to a short sequence.
//!
//! The expected behaviour is the one in the public documentation. What the
//! documentation says differently from the code, or does not say, is left out
//! and marked "Left out" where it would have been compared.
//!
//! Points hold small integers, so ties on a bound are common, sums are exact
//! and results can be compared bit for bit. Only `f32` points are used, so
//! the expectations are the same under every math backend. The streaming
//! tests need the `animations` feature.

use embedded_charts::data::{
    OverflowMode, Point2D, PointRingBuffer, RingBufferConfig, RingBufferEvent,
};
use proptest::prelude::*;
use std::cell::RefCell;
use std::collections::VecDeque;

/// Calls `$run::<N>($args)` with `N` equal to `$capacity`, from 1 to 16.
macro_rules! with_capacity {
    ($capacity:expr, $run:ident $args:tt) => {
        with_capacity!(@arms $capacity, $run $args,
            1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16)
    };
    (@arms $capacity:expr, $run:ident $args:tt, $($n:literal)*) => {
        match $capacity {
            $($n => $run::<$n> $args,)*
            other => panic!("no capacity {other}"),
        }
    };
}

/// Capacities from 1 to 16, the smallest ones more often.
fn capacity() -> impl Strategy<Value = usize> {
    prop_oneof![1usize..=4, 1usize..=16]
}

fn number() -> impl Strategy<Value = f32> {
    (-6i8..=6).prop_map(f32::from)
}

fn point() -> impl Strategy<Value = Point2D> {
    (number(), number()).prop_map(|(x, y)| Point2D::new(x, y))
}

/// A point with a NaN coordinate now and then.
fn point_or_nan() -> impl Strategy<Value = Point2D> {
    let coordinate = || prop_oneof![9 => number(), 1 => Just(f32::NAN)];
    (coordinate(), coordinate()).prop_map(|(x, y)| Point2D::new(x, y))
}

/// Runs of the same kind of operation, so that buffers fill up, wrap around
/// and run empty often.
fn bursts<Op: core::fmt::Debug>(
    burst: impl Strategy<Value = Vec<Op>>,
) -> impl Strategy<Value = Vec<Op>> {
    proptest::collection::vec(burst, 0..24)
        .prop_map(|bursts| bursts.into_iter().flatten().collect())
}

fn bits(p: &Point2D) -> (u32, u32) {
    (p.x.to_bits(), p.y.to_bits())
}

fn all_bits<'a>(points: impl Iterator<Item = &'a Point2D>) -> Vec<(u32, u32)> {
    points.map(bits).collect()
}

/// `[min_x, max_x, min_y, max_y]`.
type Bounds = [f32; 4];

fn single(p: Point2D) -> Bounds {
    [p.x, p.x, p.y, p.y]
}

/// NaN coordinates are ignored; a bound is NaN only while there is no number.
fn include(b: Bounds, p: Point2D) -> Bounds {
    [b[0].min(p.x), b[1].max(p.x), b[2].min(p.y), b[3].max(p.y)]
}

fn scan<'a>(mut points: impl Iterator<Item = &'a Point2D>) -> Option<Bounds> {
    let first = single(*points.next()?);
    Some(points.fold(first, |b, p| include(b, *p)))
}

/// Equality in which a NaN bound equals a NaN bound.
fn same(a: f32, b: f32) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

fn same_bounds(a: Option<Bounds>, b: Option<Bounds>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.iter().zip(&b).all(|(a, b)| same(*a, *b)),
        _ => false,
    }
}

fn visible(b: Option<embedded_charts::data::bounds::DataBounds<f32, f32>>) -> Option<Bounds> {
    b.map(|b| [b.min_x, b.max_x, b.min_y, b.max_y])
}

// ------------------------------------------------------------- ring buffer

thread_local! {
    static EVENTS: RefCell<Vec<RingBufferEvent>> = const { RefCell::new(Vec::new()) };
}

fn record(event: RingBufferEvent) {
    EVENTS.with(|log| log.borrow_mut().push(event));
}

/// Which points and operations a sequence uses.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Finite points and every operation. Which points `bounds` covers then
    /// follows the rules for mixing `push_point` with `push` and `extend`.
    Mixed,
    /// NaN coordinates too, and no `push` or `extend`: `bounds` is exactly the
    /// bounds of the stored points.
    PushPointOnly,
    /// NaN coordinates too and every operation, with bound tracking off.
    ///
    /// Left out: NaN with `push` mixed into tracked bounds. The documentation
    /// does not say whether a NaN coordinate "lies on" a NaN bound.
    Untracked,
}

#[derive(Debug, Clone)]
enum RingOp {
    Push(Point2D),
    PushPoint(Point2D),
    Extend(Vec<Point2D>),
    Pop,
    Clear,
    ResetStats,
    SetHandler,
}

fn ring_burst(kind: Kind) -> impl Strategy<Value = Vec<RingOp>> {
    let value = move || match kind {
        Kind::Mixed => point().boxed(),
        _ => point_or_nan().boxed(),
    };
    let run = |op: BoxedStrategy<RingOp>| proptest::collection::vec(op, 1..20);
    let one = |op: RingOp| Just(vec![op]);
    let push = match kind {
        Kind::PushPointOnly => value().prop_map(RingOp::PushPoint).boxed(),
        _ => prop_oneof![
            value().prop_map(RingOp::Push),
            value().prop_map(RingOp::PushPoint),
        ]
        .boxed(),
    };
    let extend = match kind {
        Kind::PushPointOnly => Just(vec![RingOp::Pop]).boxed(),
        _ => proptest::collection::vec(value(), 0..36)
            .prop_map(|points| vec![RingOp::Extend(points)])
            .boxed(),
    };
    prop_oneof![
        6 => run(push),
        3 => run(Just(RingOp::Pop).boxed()),
        1 => extend,
        1 => one(RingOp::Clear),
        1 => one(RingOp::ResetStats),
        1 => one(RingOp::SetHandler),
    ]
}

#[derive(Debug, Clone)]
struct RingCase {
    capacity: usize,
    mode: OverflowMode,
    kind: Kind,
    track_bounds: bool,
    enable_events: bool,
    preallocate: bool,
    handler_from_start: bool,
    ops: Vec<RingOp>,
}

fn ring_case() -> impl Strategy<Value = RingCase> {
    let mode = prop_oneof![
        Just(OverflowMode::Overwrite),
        Just(OverflowMode::Reject),
        Just(OverflowMode::Callback),
    ];
    let kind = prop_oneof![
        3 => Just(Kind::Mixed),
        2 => Just(Kind::PushPointOnly),
        1 => Just(Kind::Untracked),
    ];
    let flags = (
        prop::bool::weighted(0.9),
        prop::bool::weighted(0.9),
        any::<bool>(),
        prop::bool::weighted(0.8),
    );
    (capacity(), mode, kind, flags).prop_flat_map(|(capacity, mode, kind, flags)| {
        let (track, enable_events, preallocate, handler_from_start) = flags;
        bursts(ring_burst(kind)).prop_map(move |ops| RingCase {
            capacity,
            mode,
            kind,
            track_bounds: track && kind != Kind::Untracked,
            enable_events,
            preallocate,
            handler_from_start,
            ops,
        })
    })
}

#[derive(Default)]
struct Counters {
    total_writes: u64,
    total_reads: u64,
    overflow_count: u64,
    peak_usage: usize,
}

struct RingModel {
    capacity: usize,
    mode: OverflowMode,
    kind: Kind,
    track_bounds: bool,
    enable_events: bool,
    handler: bool,
    /// Front is the oldest point, back the newest.
    queue: VecDeque<Point2D>,
    /// Slot that holds the oldest point; not 0 only after overwrites.
    oldest_slot: usize,
    bounds: Option<Bounds>,
    counters: Counters,
    events: Vec<RingBufferEvent>,
}

impl RingModel {
    fn new(case: &RingCase) -> Self {
        Self {
            capacity: case.capacity,
            mode: case.mode,
            kind: case.kind,
            track_bounds: case.track_bounds,
            enable_events: case.enable_events,
            handler: case.handler_from_start,
            queue: VecDeque::new(),
            oldest_slot: 0,
            bounds: None,
            counters: Counters::default(),
            events: Vec::new(),
        }
    }

    fn event(&mut self, event: RingBufferEvent) {
        if self.enable_events && self.handler {
            self.events.push(event);
        }
    }

    /// The points slot by slot.
    fn storage(&self) -> Vec<Point2D> {
        let mut slots: Vec<Point2D> = self.queue.iter().copied().collect();
        slots.rotate_right(self.oldest_slot);
        slots
    }

    fn set_bounds(&mut self, bounds: Option<Bounds>) {
        let changed = !same_bounds(self.bounds, bounds);
        self.bounds = bounds;
        if changed {
            self.event(RingBufferEvent::BoundsChanged);
        }
    }

    /// `push` (`tracked` false) or `push_point`. Whether it was accepted.
    fn push(&mut self, p: Point2D, tracked: bool) -> bool {
        let mut evicted = None;
        if self.queue.len() == self.capacity {
            if self.mode == OverflowMode::Reject {
                return false;
            }
            self.counters.overflow_count += 1;
            self.event(RingBufferEvent::DataOverwritten);
            evicted = self.queue.pop_front();
            self.oldest_slot = (self.oldest_slot + 1) % self.capacity;
        }
        self.queue.push_back(p);
        self.counters.total_writes += 1;
        self.counters.peak_usage = self.counters.peak_usage.max(self.queue.len());
        self.event(RingBufferEvent::DataAdded);
        if evicted.is_none() && self.queue.len() == self.capacity {
            self.event(RingBufferEvent::BufferFull);
        }

        if self.kind == Kind::PushPointOnly {
            if self.track_bounds {
                self.set_bounds(scan(self.queue.iter()));
            }
        } else if evicted.is_some_and(|e| self.on_bound(e)) {
            // Rescanned from every stored point, which includes the new one.
            self.set_bounds(scan(self.queue.iter()));
        } else if tracked && self.track_bounds {
            self.set_bounds(Some(self.bounds.map_or(single(p), |b| include(b, p))));
        }
        true
    }

    fn on_bound(&self, p: Point2D) -> bool {
        self.bounds.is_some_and(|b| {
            same(b[0], p.x) || same(b[1], p.x) || same(b[2], p.y) || same(b[3], p.y)
        })
    }

    fn pop(&mut self) -> Option<Point2D> {
        let p = self.queue.pop_front()?;
        self.counters.total_reads += 1;
        self.oldest_slot = 0;
        if self.queue.is_empty() {
            self.event(RingBufferEvent::BufferEmpty);
            self.set_bounds(None);
        } else if self.bounds.is_some() && (self.kind == Kind::PushPointOnly || self.on_bound(p)) {
            self.set_bounds(scan(self.queue.iter()));
        }
        Some(p)
    }

    fn clear(&mut self) {
        self.queue.clear();
        self.oldest_slot = 0;
        // Sent by every `clear`, also on an empty buffer.
        self.event(RingBufferEvent::BufferEmpty);
        self.set_bounds(None);
    }

    fn moving_average(&self, window: usize) -> Option<Point2D> {
        let window = window.min(self.queue.len());
        let newest = self.queue.iter().skip(self.queue.len() - window);
        let (x, y) = newest.fold((0.0, 0.0), |(x, y), p| (x + p.x, y + p.y));
        (window > 0).then(|| Point2D::new(x / window as f32, y / window as f32))
    }

    fn rate_of_change(&self) -> Option<f32> {
        let (old, new) = (self.queue.front()?, self.queue.back()?);
        let dx = new.x - old.x;
        if dx == 0.0 || !dx.is_finite() {
            return None;
        }
        Some((new.y - old.y) / dx).filter(|rate| rate.is_finite())
    }
}

fn check_ring<const N: usize>(ring: &PointRingBuffer<N>, model: &RingModel) {
    let len = model.queue.len();
    let storage = model.storage();

    assert_eq!(ring.len(), len, "len");
    assert_eq!(ring.is_empty(), len == 0, "is_empty");
    assert_eq!(ring.is_full(), len == N, "is_full");
    assert_eq!(ring.capacity(), N, "capacity");
    assert_eq!(ring.remaining_capacity(), N - len, "remaining_capacity");

    // Storage order.
    assert_eq!(all_bits(ring.iter()), all_bits(storage.iter()), "iter");
    let mut visited = Vec::new();
    ring.for_each(|p| visited.push(bits(p)));
    assert_eq!(visited, all_bits(storage.iter()), "for_each");
    for x in [-6.0, 0.0, 3.0] {
        assert_eq!(
            ring.find(|p| p.x == x).map(bits),
            storage.iter().find(|p| p.x == x).map(bits),
            "find x == {x}"
        );
    }

    // Time order.
    assert_eq!(
        all_bits(ring.iter_chronological()),
        all_bits(model.queue.iter()),
        "iter_chronological"
    );
    assert_eq!(ring.peek().map(bits), model.queue.front().map(bits), "peek");
    assert_eq!(
        ring.peek_newest().map(bits),
        model.queue.back().map(bits),
        "peek_newest"
    );
    for n in (0..=len + 1).chain([usize::MAX]) {
        let skip = len.saturating_sub(n);
        assert_eq!(
            all_bits(ring.recent(n)),
            all_bits(model.queue.iter().skip(skip)),
            "recent({n})"
        );
        // Left out: the average of a window with a NaN, which is not
        // documented.
        if !model
            .queue
            .iter()
            .skip(skip)
            .any(|p| p.x.is_nan() || p.y.is_nan())
        {
            assert_eq!(
                ring.moving_average(n).as_ref().map(bits),
                model.moving_average(n).as_ref().map(bits),
                "moving_average({n})"
            );
        }
    }
    assert_eq!(
        ring.rate_of_change().map(f32::to_bits),
        model.rate_of_change().map(f32::to_bits),
        "rate_of_change"
    );

    // Downsampling takes every nth slot; a factor of 0 acts like 1.
    for factor in [0, 1, 2, 3, len, len + 1, usize::MAX] {
        let expected: Vec<_> = storage.iter().step_by(factor.max(1)).map(bits).collect();
        assert_eq!(
            all_bits(ring.downsample(factor).iter()),
            expected,
            "downsample({factor})"
        );
        let mut out = heapless::Vec::<Point2D, N>::new();
        out.push(Point2D::new(99.0, 99.0)).unwrap();
        ring.downsample_into(factor, &mut out);
        assert_eq!(all_bits(out.iter()), expected, "downsample_into({factor})");
        let iterated: Vec<_> = ring.downsample_iter(factor).map(|p| bits(&p)).collect();
        assert_eq!(iterated, expected, "downsample_iter({factor})");
    }

    let bounds = visible(ring.bounds());
    assert!(
        same_bounds(bounds, model.bounds),
        "bounds {bounds:?}, model {:?}",
        model.bounds
    );

    let stats = ring.stats();
    let counters = &model.counters;
    assert_eq!(stats.total_writes, counters.total_writes, "total_writes");
    assert_eq!(stats.total_reads, counters.total_reads, "total_reads");
    assert_eq!(
        stats.overflow_count, counters.overflow_count,
        "overflow_count"
    );
    assert_eq!(stats.peak_usage, counters.peak_usage, "peak_usage");

    let events = EVENTS.with(|log| log.borrow().clone());
    assert_eq!(events, model.events, "events of the last operation");
}

fn run_ring<const N: usize>(case: &RingCase) {
    let config = RingBufferConfig::new()
        .with_overflow_mode(case.mode)
        .with_track_bounds(case.track_bounds)
        .with_enable_events(case.enable_events)
        .with_preallocate(case.preallocate);
    let mut ring = PointRingBuffer::<N>::with_config(config);
    if case.handler_from_start {
        ring.set_event_handler(record);
    }
    let mut model = RingModel::new(case);
    EVENTS.with(|log| log.borrow_mut().clear());
    check_ring(&ring, &model);

    for op in &case.ops {
        EVENTS.with(|log| log.borrow_mut().clear());
        model.events.clear();
        match op {
            RingOp::Push(p) => {
                assert_eq!(ring.push(*p).is_ok(), model.push(*p, false), "push");
            }
            RingOp::PushPoint(p) => {
                assert_eq!(
                    ring.push_point(*p).is_ok(),
                    model.push(*p, true),
                    "push_point"
                );
            }
            RingOp::Extend(points) => {
                // In `Reject` mode nothing is taken after the refused value.
                let mut taken = 0;
                let accepted = ring
                    .extend(points.iter().copied().inspect(|_| taken += 1))
                    .unwrap();
                let (mut expected, mut expected_taken) = (0, 0);
                for p in points {
                    expected_taken += 1;
                    if !model.push(*p, false) {
                        break;
                    }
                    expected += 1;
                }
                assert_eq!(accepted, expected, "extend");
                assert_eq!(taken, expected_taken, "values taken by extend");
            }
            RingOp::Pop => {
                assert_eq!(
                    ring.pop().as_ref().map(bits),
                    model.pop().as_ref().map(bits),
                    "pop"
                );
            }
            RingOp::Clear => {
                ring.clear();
                model.clear();
            }
            RingOp::ResetStats => {
                ring.reset_stats();
                model.counters = Counters::default();
            }
            RingOp::SetHandler => {
                ring.set_event_handler(record);
                model.handler = true;
            }
        }
        check_ring(&ring, &model);
    }
}

proptest! {
    #[test]
    fn ring_buffer_matches_a_queue(case in ring_case()) {
        with_capacity!(case.capacity, run_ring(&case));
    }
}

// ---------------------------------------------------------------- streaming

#[cfg(feature = "animations")]
mod streaming {
    use super::*;
    use embedded_charts::data::streaming::{
        PipelineConfig, SourceConfig, SourceState, StreamingConfig, StreamingDataPipeline,
        StreamingDataSource, UnifiedStreamingBuffer,
    };
    use embedded_charts::error::{ChartError, ChartResult, DataError};

    const BUFFER_FULL: ChartError = ChartError::DataError(DataError::BufferFull);
    const INVALID: ChartError = ChartError::DataError(DataError::InvalidDataPoint);
    const POINT_BYTES: usize = core::mem::size_of::<Point2D>();

    /// The points and counters that a buffer and a source share.
    #[derive(Default)]
    struct Window {
        points: VecDeque<Point2D>,
        total_points: u64,
        /// `StreamingMetrics::peak_memory_usage`.
        peak_memory: usize,
    }

    impl Window {
        fn push(&mut self, p: Point2D, capacity: usize) {
            if self.points.len() == capacity {
                self.points.pop_front();
            }
            self.points.push_back(p);
            self.total_points += 1;
            self.peak_memory = self.peak_memory.max(self.points.len() * POINT_BYTES);
        }
    }

    // ------------------------------------------- UnifiedStreamingBuffer

    /// Left out: `buffer_capacity`, documented as the "buffer capacity for
    /// data points", but the capacity is `N` whatever it says. It stays at its
    /// default, as do the three settings documented to have no effect on the
    /// data.
    fn config() -> impl Strategy<Value = StreamingConfig> {
        let threshold = prop_oneof![
            4 => Just(100.0f32),
            1 => prop::sample::select(vec![-1.0f32, 0.0, 25.0, 50.0, 75.0, 80.0, 101.0, 200.0]),
            // Often exactly the utilization of some length, which is allowed.
            1 => (0u8..=16, capacity())
                .prop_map(|(len, n)| f32::from(len) * 100.0 / n as f32),
        ];
        (
            threshold,
            prop::bool::weighted(0.8),
            any::<bool>(),
            any::<u32>(),
            any::<u32>(),
        )
            .prop_map(|(threshold, auto_scale, prune, interval, age)| {
                StreamingConfig::new()
                    .with_memory_threshold(threshold)
                    .with_auto_scale(auto_scale)
                    .with_auto_prune(prune)
                    .with_update_interval(interval)
                    .with_max_data_age(age)
            })
    }

    /// Left out: NaN points. The public documentation of this buffer does not
    /// say what `bounds` does with them (`tests/streaming_nan_bounds.rs` pins
    /// it).
    #[derive(Debug, Clone)]
    enum BufferOp {
        Push(Point2D),
        PushWithTimestamp(Point2D, u32),
        Clear,
        UpdateConfig(StreamingConfig),
        ResetWithConfig(StreamingConfig),
    }

    fn buffer_burst() -> impl Strategy<Value = Vec<BufferOp>> {
        let push = prop_oneof![
            point().prop_map(BufferOp::Push),
            (point(), any::<u32>()).prop_map(|(p, t)| BufferOp::PushWithTimestamp(p, t)),
        ];
        prop_oneof![
            6 => proptest::collection::vec(push, 1..24),
            1 => Just(vec![BufferOp::Clear]),
            2 => config().prop_map(|c| vec![BufferOp::UpdateConfig(c)]),
            1 => config().prop_map(|c| vec![BufferOp::ResetWithConfig(c)]),
        ]
    }

    struct BufferModel {
        window: Window,
        /// `MemoryStats::peak_usage`: it lasts as long as the statistics.
        stats_peak: usize,
        /// Left out: `bounds` after a push with `auto_scale` off, until a push
        /// with it on, a `clear` or a reset. The documentation does not say
        /// what they are then.
        bounds_known: bool,
        bounds: Option<Bounds>,
        config: StreamingConfig,
    }

    impl BufferModel {
        fn new(config: StreamingConfig) -> Self {
            Self {
                window: Window::default(),
                stats_peak: 0,
                bounds_known: true,
                bounds: None,
                config,
            }
        }

        fn push(&mut self, p: Point2D, capacity: usize) -> ChartResult<()> {
            let utilization = self.window.points.len() as f32 * 100.0 / capacity as f32;
            if utilization > self.config.memory_threshold {
                return Err(BUFFER_FULL);
            }
            self.window.push(p, capacity);
            self.stats_peak = self.stats_peak.max(self.window.points.len() * POINT_BYTES);
            self.bounds_known = self.config.auto_scale;
            if self.config.auto_scale {
                self.bounds = scan(self.window.points.iter());
            }
            Ok(())
        }

        /// The documentation of `clear` does not mention the metrics; that it
        /// resets them is taken from the code.
        fn clear(&mut self) {
            self.window = Window::default();
            self.bounds_known = true;
            self.bounds = None;
        }
    }

    fn check_buffer<const N: usize>(buffer: &UnifiedStreamingBuffer<N>, model: &BufferModel) {
        let window = &model.window;
        let len = window.points.len();
        let data: Vec<_> = buffer.data().map(|p| bits(&p)).collect();
        assert_eq!(data, all_bits(window.points.iter()), "data");
        assert_eq!(buffer.len(), len, "len");
        assert_eq!(buffer.is_empty(), len == 0, "is_empty");
        assert_eq!(buffer.capacity(), N, "capacity");

        if model.bounds_known {
            let bounds = visible(buffer.bounds());
            assert!(
                same_bounds(bounds, model.bounds),
                "bounds {bounds:?}, model {:?}",
                model.bounds
            );
        }

        let memory = buffer.memory_stats();
        assert_eq!(memory.total_allocated, N * POINT_BYTES, "total_allocated");
        assert_eq!(memory.used, len * POINT_BYTES, "used");
        assert_eq!(memory.available, (N - len) * POINT_BYTES, "available");
        assert_eq!(memory.peak_usage, model.stats_peak, "stats peak_usage");

        // Left out: `dropped_points` ("dropped due to buffer overflow", but
        // nothing counts it), `current_update_rate` (never measured) and
        // `avg_latency_us` (no clock behind it).
        let metrics = buffer.metrics();
        assert_eq!(metrics.total_points, window.total_points, "total_points");
        assert_eq!(metrics.pruned_points, 0, "pruned_points");
        assert_eq!(
            metrics.peak_memory_usage, window.peak_memory,
            "peak_memory_usage"
        );

        let (config, expected) = (buffer.config(), &model.config);
        assert_eq!(config.buffer_capacity, expected.buffer_capacity);
        assert_eq!(config.update_interval, expected.update_interval);
        assert_eq!(config.auto_prune, expected.auto_prune);
        assert_eq!(config.max_data_age, expected.max_data_age);
        assert_eq!(config.auto_scale, expected.auto_scale);
        assert_eq!(config.memory_threshold, expected.memory_threshold);
    }

    fn run_buffer<const N: usize>(start: StreamingConfig, ops: &[BufferOp]) {
        let mut buffer = UnifiedStreamingBuffer::<N>::with_config(start);
        let mut model = BufferModel::new(start);
        check_buffer(&buffer, &model);
        for op in ops {
            match *op {
                BufferOp::Push(p) => assert_eq!(buffer.push(p), model.push(p, N), "push"),
                BufferOp::PushWithTimestamp(p, t) => assert_eq!(
                    buffer.push_with_timestamp(p, t),
                    model.push(p, N),
                    "push_with_timestamp"
                ),
                BufferOp::Clear => {
                    buffer.clear();
                    model.clear();
                }
                BufferOp::UpdateConfig(config) => {
                    buffer.update_config(config);
                    model.config = config;
                }
                BufferOp::ResetWithConfig(config) => {
                    buffer.reset_with_config(config);
                    model = BufferModel::new(config);
                }
            }
            check_buffer(&buffer, &model);
        }
    }

    // ------------------------------- StreamingDataSource and the pipeline

    fn source_config() -> impl Strategy<Value = SourceConfig> {
        (any::<u32>(), any::<u8>(), any::<bool>(), any::<u32>()).prop_map(
            |(interval, priority, validate, errors)| {
                SourceConfig::new()
                    .with_update_interval(interval)
                    .with_priority(priority)
                    .with_validate_data(validate)
                    .with_max_errors(errors)
            },
        )
    }

    fn state() -> impl Strategy<Value = SourceState> {
        prop_oneof![
            3 => Just(SourceState::Active),
            1 => Just(SourceState::Paused),
            1 => Just(SourceState::Error),
            1 => Just(SourceState::Disabled),
        ]
    }

    #[derive(Debug, Clone)]
    enum SourceOp {
        Update(Point2D),
        SetState(SourceState),
        Reset(u32, SourceConfig),
    }

    fn source_burst() -> impl Strategy<Value = Vec<SourceOp>> {
        prop_oneof![
            6 => proptest::collection::vec(point_or_nan().prop_map(SourceOp::Update), 1..24),
            2 => state().prop_map(|s| vec![SourceOp::SetState(s)]),
            1 => (any::<u32>(), source_config())
                .prop_map(|(id, c)| vec![SourceOp::Reset(id, c)]),
        ]
    }

    struct SourceModel {
        window: Window,
        id: u32,
        config: SourceConfig,
        state: SourceState,
    }

    impl SourceModel {
        fn new(id: u32, config: SourceConfig) -> Self {
            Self {
                window: Window::default(),
                id,
                config,
                state: SourceState::Active,
            }
        }

        fn apply<const N: usize>(&mut self, source: &mut StreamingDataSource<N>, op: &SourceOp) {
            match *op {
                SourceOp::Update(p) => {
                    let finite = p.x.is_finite() && p.y.is_finite();
                    let expected = if self.state != SourceState::Active
                        || (self.config.validate_data && !finite)
                    {
                        Err(INVALID)
                    } else {
                        self.window.push(p, N);
                        Ok(())
                    };
                    assert_eq!(source.update(p), expected, "update");
                }
                SourceOp::SetState(state) => {
                    source.set_state(state);
                    self.state = state;
                }
                SourceOp::Reset(id, config) => {
                    source.reset_with_config(id, config);
                    *self = Self::new(id, config);
                }
            }
        }

        fn check<const N: usize>(&self, source: &StreamingDataSource<N>) {
            let data: Vec<_> = source.data().map(|p| bits(&p)).collect();
            assert_eq!(data, all_bits(self.window.points.iter()), "data");
            assert_eq!(source.id(), self.id, "id");
            assert_eq!(source.state(), self.state, "state");
            let (config, expected) = (source.config(), &self.config);
            assert_eq!(config.update_interval, expected.update_interval);
            assert_eq!(config.priority, expected.priority);
            assert_eq!(config.validate_data, expected.validate_data);
            assert_eq!(config.max_errors, expected.max_errors);
            // Left out: the same metrics as for the buffer.
            let metrics = source.metrics();
            assert_eq!(metrics.total_points, self.window.total_points);
            assert_eq!(metrics.pruned_points, 0);
            assert_eq!(metrics.peak_memory_usage, self.window.peak_memory);
        }
    }

    fn run_source<const N: usize>(id: u32, config: SourceConfig, ops: &[SourceOp]) {
        let mut source = StreamingDataSource::<N>::with_config(id, config);
        let mut model = SourceModel::new(id, config);
        model.check(&source);
        for op in ops {
            model.apply(&mut source, op);
            model.check(&source);
        }
    }

    #[derive(Debug, Clone)]
    enum PipelineOp {
        /// `add_source` of a source that was fed these operations first.
        Add(u32, SourceConfig, Vec<SourceOp>),
        AddWith(u32, SourceConfig),
        /// An operation on the source at this index, which may not exist.
        Source(usize, SourceOp),
        Update(u32),
        Reset(usize),
    }

    fn max_sources() -> impl Strategy<Value = usize> {
        prop_oneof![0usize..=3, Just(8), Just(9)]
    }

    fn pipeline_burst() -> impl Strategy<Value = Vec<PipelineOp>> {
        let fed = bursts(source_burst());
        let on_source = (0usize..9, source_burst()).prop_map(|(index, ops)| {
            ops.into_iter()
                .map(|op| PipelineOp::Source(index, op))
                .collect::<Vec<_>>()
        });
        prop_oneof![
            1 => (any::<u32>(), source_config(), fed)
                .prop_map(|(id, c, ops)| vec![PipelineOp::Add(id, c, ops)]),
            3 => (any::<u32>(), source_config())
                .prop_map(|(id, c)| vec![PipelineOp::AddWith(id, c)]),
            4 => on_source,
            1 => any::<u32>().prop_map(|dt| vec![PipelineOp::Update(dt)]),
            1 => max_sources().prop_map(|max| vec![PipelineOp::Reset(max)]),
        ]
    }

    /// Adds to the model what the pipeline accepted, and compares the result.
    ///
    /// Left out: which error a full pipeline gives. `docs/ROBUSTNESS.md` says
    /// `MemoryFull`, the code gives `DataError::BufferFull`.
    fn added(
        result: ChartResult<usize>,
        sources: &mut Vec<SourceModel>,
        max: usize,
        model: SourceModel,
    ) {
        if sources.len() < max.min(8) {
            assert_eq!(result, Ok(sources.len()), "added source");
            sources.push(model);
        } else {
            assert!(result.is_err(), "added to a full pipeline: {result:?}");
        }
    }

    fn run_pipeline<const N: usize>(mut max: usize, ops: &[PipelineOp]) {
        let config = |max| PipelineConfig::new().with_max_sources(max);
        let mut pipeline = StreamingDataPipeline::<Point2D, N>::with_config(30, config(max));
        let mut sources: Vec<SourceModel> = Vec::new();
        for op in ops {
            match op {
                PipelineOp::Add(id, source_config, fed) => {
                    let mut source = StreamingDataSource::<N>::with_config(*id, *source_config);
                    let mut model = SourceModel::new(*id, *source_config);
                    for op in fed {
                        model.apply(&mut source, op);
                    }
                    added(pipeline.add_source(source), &mut sources, max, model);
                }
                PipelineOp::AddWith(id, source_config) => {
                    let result = pipeline.add_source_with(*id, *source_config);
                    let model = SourceModel::new(*id, *source_config);
                    added(result, &mut sources, max, model);
                }
                PipelineOp::Source(index, op) => {
                    match (pipeline.source_mut(*index), sources.get_mut(*index)) {
                        (Some(source), Some(model)) => model.apply(source, op),
                        (None, None) => {}
                        (source, _) => panic!("source_mut({index}): {}", source.is_some()),
                    }
                }
                PipelineOp::Update(dt) => {
                    assert_eq!(pipeline.update(*dt), Ok(false), "pipeline update");
                }
                PipelineOp::Reset(new_max) => {
                    max = *new_max;
                    pipeline.reset_with_config(config(max));
                    sources.clear();
                }
            }
            // Left out: the pipeline's metrics. `total_processed`,
            // `error_count` and the others are documented as counts and
            // measurements, but nothing sets them.
            assert_eq!(pipeline.source_count(), sources.len(), "source_count");
            assert_eq!(pipeline.current_data().count(), 0, "current_data");
            for (index, model) in sources.iter().enumerate() {
                model.check(pipeline.source_mut(index).unwrap());
            }
            assert!(pipeline.source_mut(sources.len()).is_none());
        }
    }

    proptest! {
        #[test]
        fn unified_buffer_matches_a_queue(
            n in capacity(),
            start in config(),
            ops in bursts(buffer_burst()),
        ) {
            with_capacity!(n, run_buffer(start, &ops));
        }

        #[test]
        fn data_source_matches_a_queue(
            n in capacity(),
            id in any::<u32>(),
            config in source_config(),
            ops in bursts(source_burst()),
        ) {
            with_capacity!(n, run_source(id, config, &ops));
        }

        #[test]
        fn pipeline_sources_match_queues(
            n in capacity(),
            max in max_sources(),
            ops in bursts(pipeline_burst()),
        ) {
            with_capacity!(n, run_pipeline(max, &ops));
        }
    }
}
