//! Cached bounds of `RingBuffer` after evictions and pops.
//!
//! When every point came in through `push_point`, `bounds()` is exactly the
//! bounds of the stored points. Points added with `push` or `extend` do not
//! extend the bounds, but a rescan (after a point on a bound was removed) sees
//! every stored point.
//!
//! Nothing here depends on the math backend.

use embedded_charts::data::{
    OverflowMode, Point2D, PointRingBuffer, RingBufferConfig, RingBufferEvent,
};
use std::cell::RefCell;
use std::collections::VecDeque;

/// `(min_x, max_x, min_y, max_y)`
type Bounds = (f32, f32, f32, f32);

fn pt(x: f32, y: f32) -> Point2D {
    Point2D::new(x, y)
}

fn bounds<const N: usize>(ring: &PointRingBuffer<N>) -> Option<Bounds> {
    ring.bounds().map(|b| (b.min_x, b.max_x, b.min_y, b.max_y))
}

/// Bounds of the stored points from scratch; `f32::min`/`max` ignore NaN.
fn fresh_scan<const N: usize>(ring: &PointRingBuffer<N>) -> Option<Bounds> {
    ring.iter()
        .map(|p| (p.x, p.x, p.y, p.y))
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1), a.2.min(b.2), a.3.max(b.3)))
}

/// Equality in which NaN equals NaN.
fn same(a: Option<Bounds>, b: Option<Bounds>) -> bool {
    let eq = |a: f32, b: f32| a == b || (a.is_nan() && b.is_nan());
    match (a, b) {
        (Some(a), Some(b)) => eq(a.0, b.0) && eq(a.1, b.1) && eq(a.2, b.2) && eq(a.3, b.3),
        (None, None) => true,
        _ => false,
    }
}

thread_local! {
    /// Each test runs on its own thread, so each has its own event log.
    static EVENTS: RefCell<Vec<RingBufferEvent>> = const { RefCell::new(Vec::new()) };
}

fn record(event: RingBufferEvent) {
    EVENTS.with(|log| log.borrow_mut().push(event));
}

/// The events since the last call.
fn events() -> Vec<RingBufferEvent> {
    EVENTS.with(|log| log.take())
}

/// A buffer that records its events.
fn recording<const N: usize>(mode: OverflowMode) -> PointRingBuffer<N> {
    let config = RingBufferConfig::new()
        .with_overflow_mode(mode)
        .with_enable_events(true);
    let mut ring = PointRingBuffer::with_config(config);
    ring.set_event_handler(record);
    ring
}

#[test]
fn evicted_minimum_leaves_the_bounds() {
    let mut ring = PointRingBuffer::<3>::new();
    for i in 1..=4 {
        ring.push_point(pt(i as f32, i as f32 * 10.0)).unwrap();
    }
    assert_eq!(bounds(&ring), Some((2.0, 4.0, 20.0, 40.0)));
}

#[test]
fn eviction_on_each_bound_shrinks_it() {
    // The first point is the only extreme on one side; the rest is a unit box.
    for (first, name) in [
        (pt(-9.0, 0.5), "min_x"),
        (pt(9.0, 0.5), "max_x"),
        (pt(0.5, -9.0), "min_y"),
        (pt(0.5, 9.0), "max_y"),
    ] {
        let mut ring = PointRingBuffer::<3>::new();
        for p in [first, pt(0.0, 0.0), pt(1.0, 1.0)] {
            ring.push_point(p).unwrap();
        }
        assert_ne!(bounds(&ring), Some((0.0, 1.0, 0.0, 1.0)), "{name}");
        ring.push_point(pt(0.5, 0.5)).unwrap();
        assert_eq!(bounds(&ring), Some((0.0, 1.0, 0.0, 1.0)), "{name}");
    }
}

#[test]
fn pop_on_a_bound_shrinks_it() {
    let mut ring = PointRingBuffer::<4>::new();
    for p in [pt(-5.0, 7.0), pt(1.0, 2.0), pt(3.0, 1.0)] {
        ring.push_point(p).unwrap();
    }
    assert_eq!(bounds(&ring), Some((-5.0, 3.0, 1.0, 7.0)));
    ring.pop().unwrap();
    assert_eq!(bounds(&ring), Some((1.0, 3.0, 1.0, 2.0)));
    ring.pop().unwrap();
    assert_eq!(bounds(&ring), Some((3.0, 3.0, 1.0, 1.0)));
    ring.pop().unwrap();
    assert_eq!(bounds(&ring), None);
}

/// A plain-pushed point outside the bounds makes a rescan visible: it is only
/// picked up when a rescan runs.
#[test]
fn removing_a_point_off_the_bounds_does_not_rescan() {
    let fill = |ring: &mut PointRingBuffer<5>| {
        for p in [pt(1.0, 1.0), pt(0.0, 0.0), pt(2.0, 2.0)] {
            ring.push_point(p).unwrap();
        }
        ring.push(pt(50.0, 50.0)).unwrap();
        assert_eq!(bounds(ring), Some((0.0, 2.0, 0.0, 2.0)));
    };
    // (1, 1) is the oldest point and lies inside the bounds.
    let mut popped = PointRingBuffer::new();
    fill(&mut popped);
    assert_eq!(popped.pop(), Some(pt(1.0, 1.0)));
    assert_eq!(bounds(&popped), Some((0.0, 2.0, 0.0, 2.0)));

    let mut evicted = PointRingBuffer::new();
    fill(&mut evicted);
    evicted.push_point(pt(1.5, 1.5)).unwrap();
    evicted.push_point(pt(1.5, 1.5)).unwrap(); // evicts (1, 1)
    assert_eq!(evicted.peek(), Some(&pt(0.0, 0.0)));
    assert_eq!(bounds(&evicted), Some((0.0, 2.0, 0.0, 2.0)));

    // The next removal takes (0, 0), which lies on a bound: rescan.
    popped.pop().unwrap();
    assert_eq!(bounds(&popped), Some((2.0, 50.0, 2.0, 50.0)));
}

#[test]
fn a_duplicate_of_an_extreme_keeps_the_bound() {
    let mut ring = recording::<3>(OverflowMode::Overwrite);
    for p in [pt(0.0, 0.0), pt(0.0, 0.0), pt(5.0, 5.0)] {
        ring.push_point(p).unwrap();
    }
    events();
    ring.push_point(pt(2.0, 2.0)).unwrap();
    assert_eq!(bounds(&ring), Some((0.0, 5.0, 0.0, 5.0)));
    // Rescanned, but nothing changed.
    assert_eq!(
        events(),
        [RingBufferEvent::DataOverwritten, RingBufferEvent::DataAdded]
    );
    ring.push_point(pt(3.0, 3.0)).unwrap();
    assert_eq!(bounds(&ring), Some((2.0, 5.0, 2.0, 5.0)));
    assert_eq!(
        events(),
        [
            RingBufferEvent::DataOverwritten,
            RingBufferEvent::DataAdded,
            RingBufferEvent::BoundsChanged,
        ]
    );
}

#[test]
fn bounds_changed_is_emitted_at_most_once_per_operation() {
    let mut ring = recording::<2>(OverflowMode::Callback);
    ring.push_point(pt(0.0, 0.0)).unwrap();
    ring.push_point(pt(1.0, 1.0)).unwrap();
    events();
    // Evicts the minimum and adds a new maximum: one event, after the others.
    ring.push_point(pt(2.0, 2.0)).unwrap();
    assert_eq!(bounds(&ring), Some((1.0, 2.0, 1.0, 2.0)));
    assert_eq!(
        events(),
        [
            RingBufferEvent::DataOverwritten,
            RingBufferEvent::DataAdded,
            RingBufferEvent::BoundsChanged,
        ]
    );
    ring.pop().unwrap();
    assert_eq!(bounds(&ring), Some((2.0, 2.0, 2.0, 2.0)));
    assert_eq!(events(), [RingBufferEvent::BoundsChanged]);
    // Popping the last point resets the bounds without a scan.
    ring.pop().unwrap();
    assert_eq!(bounds(&ring), None);
    assert_eq!(
        events(),
        [RingBufferEvent::BufferEmpty, RingBufferEvent::BoundsChanged]
    );
}

#[test]
fn a_rejected_point_changes_nothing() {
    let mut ring = recording::<2>(OverflowMode::Reject);
    ring.push_point(pt(0.0, 0.0)).unwrap();
    ring.push_point(pt(1.0, 1.0)).unwrap();
    events();
    assert!(ring.push_point(pt(9.0, 9.0)).is_err());
    assert!(ring.push(pt(9.0, 9.0)).is_err());
    assert_eq!(bounds(&ring), Some((0.0, 1.0, 0.0, 1.0)));
    assert!(events().is_empty());
}

#[test]
fn plain_push_and_extend_do_not_extend_the_bounds() {
    let mut ring = PointRingBuffer::<4>::new();
    ring.push(pt(9.0, 9.0)).unwrap();
    assert_eq!(bounds(&ring), None);
    ring.push_point(pt(1.0, 1.0)).unwrap();
    assert_eq!(bounds(&ring), Some((1.0, 1.0, 1.0, 1.0)));
    ring.extend([pt(-9.0, -9.0), pt(20.0, 20.0)]).unwrap();
    assert_eq!(bounds(&ring), Some((1.0, 1.0, 1.0, 1.0)));
}

#[test]
fn an_eviction_by_plain_push_or_extend_drops_a_stale_extreme() {
    let mut ring = recording::<2>(OverflowMode::Overwrite);
    ring.push_point(pt(-5.0, -5.0)).unwrap();
    ring.push_point(pt(1.0, 1.0)).unwrap();
    events();
    // The rescan sees every stored point, also the one just pushed.
    ring.push(pt(3.0, 3.0)).unwrap();
    assert_eq!(bounds(&ring), Some((1.0, 3.0, 1.0, 3.0)));
    assert_eq!(
        events(),
        [
            RingBufferEvent::DataOverwritten,
            RingBufferEvent::DataAdded,
            RingBufferEvent::BoundsChanged,
        ]
    );
    ring.extend([pt(4.0, 4.0), pt(6.0, 6.0)]).unwrap();
    assert_eq!(bounds(&ring), Some((4.0, 6.0, 4.0, 6.0)));
}

#[test]
fn popping_the_last_tracked_point_leaves_the_plain_ones() {
    let mut ring = PointRingBuffer::<4>::new();
    ring.push_point(pt(f32::NAN, f32::NAN)).unwrap();
    ring.push(pt(5.0, 6.0)).unwrap();
    ring.pop().unwrap();
    // The NaN bounds came from the popped point and must not stay.
    assert_eq!(bounds(&ring), Some((5.0, 5.0, 6.0, 6.0)));
}

#[test]
fn nan_is_ignored_like_in_the_incremental_update() {
    let nan = f32::NAN;
    let mut ring = PointRingBuffer::<3>::new();
    for p in [pt(-1.0, -1.0), pt(nan, 4.0), pt(2.0, nan)] {
        ring.push_point(p).unwrap();
    }
    assert_eq!(bounds(&ring), Some((-1.0, 2.0, -1.0, 4.0)));
    // The rescan starts from points with NaN in either coordinate.
    ring.pop().unwrap();
    assert_eq!(bounds(&ring), Some((2.0, 2.0, 4.0, 4.0)));
    // Only (2, NaN) is left: no y at all.
    ring.pop().unwrap();
    assert!(same(bounds(&ring), Some((2.0, 2.0, nan, nan))));
    ring.push_point(pt(3.0, 3.0)).unwrap();
    assert_eq!(bounds(&ring), Some((2.0, 3.0, 3.0, 3.0)));
}

#[test]
fn all_nan_points_do_not_report_a_change() {
    let mut ring = recording::<2>(OverflowMode::Overwrite);
    ring.push_point(pt(f32::NAN, f32::NAN)).unwrap();
    ring.push_point(pt(f32::NAN, f32::NAN)).unwrap();
    events();
    ring.push_point(pt(f32::NAN, f32::NAN)).unwrap();
    assert_eq!(
        events(),
        [RingBufferEvent::DataOverwritten, RingBufferEvent::DataAdded]
    );
}

#[test]
fn tracking_off_never_has_bounds() {
    let config = RingBufferConfig::new().with_track_bounds(false);
    let mut ring = PointRingBuffer::<2>::with_config(config);
    for i in 0..5 {
        ring.push_point(pt(i as f32, 0.0)).unwrap();
        assert_eq!(bounds(&ring), None);
    }
    ring.pop().unwrap();
    assert_eq!(bounds(&ring), None);
}

#[test]
fn capacity_one_follows_the_only_point() {
    let mut ring = PointRingBuffer::<1>::new();
    for i in [3.0, -2.0, 8.0] {
        ring.push_point(pt(i, -i)).unwrap();
        assert_eq!(bounds(&ring), Some((i, i, -i, -i)));
    }
}

/// Random `push_point`, `pop` and `clear` with few distinct coordinates (so
/// duplicates of an extreme are common), NaN and infinities: the bounds always
/// equal a fresh scan.
fn matches_fresh_scan<const N: usize>() {
    const VALUES: [f32; 8] = [-3.0, -1.0, 0.0, 1.5, 2.0, 7.0, f32::NAN, f32::NEG_INFINITY];
    for mode in [
        OverflowMode::Overwrite,
        OverflowMode::Reject,
        OverflowMode::Callback,
    ] {
        for seed in 1..=60u32 {
            // xorshift32, so a failure is reproducible.
            let mut state = seed;
            let mut below = |n: u32| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state % n
            };
            let mut ring =
                PointRingBuffer::<N>::with_config(RingBufferConfig::new().with_overflow_mode(mode));
            for step in 0..200 {
                match below(32) {
                    0..=20 => {
                        let mut value = || VALUES[below(8) as usize];
                        let _ = ring.push_point(pt(value(), value()));
                    }
                    21..=30 => {
                        ring.pop();
                    }
                    _ => ring.clear(),
                }
                let (got, want) = (bounds(&ring), fresh_scan(&ring));
                assert!(
                    same(got, want),
                    "N={N} {mode:?} seed={seed} step={step}: {got:?}, expected {want:?}"
                );
            }
        }
    }
}

#[test]
fn push_point_only_matches_a_fresh_scan() {
    matches_fresh_scan::<0>();
    matches_fresh_scan::<1>();
    matches_fresh_scan::<2>();
    matches_fresh_scan::<3>();
    matches_fresh_scan::<8>();
}

/// What the documentation of `bounds`, `push`, `push_point`, `extend` and `pop`
/// promises, computed from a queue of the stored points (oldest first) alone.
struct Model {
    queue: VecDeque<Point2D>,
    capacity: usize,
    mode: OverflowMode,
    bounds: Option<Bounds>,
}

impl Model {
    fn scan(&self) -> Option<Bounds> {
        self.queue
            .iter()
            .map(|p| (p.x, p.x, p.y, p.y))
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1), a.2.min(b.2), a.3.max(b.3)))
    }

    /// `removed` is no longer stored: recompute the bounds if it lay on one of
    /// them, and tell whether it did.
    fn rescan_without(&mut self, removed: Point2D) -> bool {
        let on_bound = self.bounds.is_some_and(|b| {
            removed.x == b.0 || removed.x == b.1 || removed.y == b.2 || removed.y == b.3
        });
        if on_bound {
            self.bounds = self.scan();
        }
        on_bound
    }

    /// `push` (`tracked` false) or `push_point` (`tracked` true). Returns
    /// whether the point was accepted.
    fn push(&mut self, p: Point2D, tracked: bool) -> bool {
        let mut evicted = None;
        if self.queue.len() == self.capacity {
            if self.mode == OverflowMode::Reject {
                return false;
            }
            evicted = self.queue.pop_front();
        }
        self.queue.push_back(p);
        let rescanned = evicted.is_some_and(|old| self.rescan_without(old));
        // A rescan sees the new point. Otherwise only `push_point` adds it.
        if tracked && !rescanned {
            self.bounds = Some(match self.bounds {
                Some(b) => (b.0.min(p.x), b.1.max(p.x), b.2.min(p.y), b.3.max(p.y)),
                None => (p.x, p.x, p.y, p.y),
            });
        }
        true
    }

    fn pop(&mut self) -> Option<Point2D> {
        let p = self.queue.pop_front()?;
        if self.queue.is_empty() {
            self.bounds = None;
        } else {
            self.rescan_without(p);
        }
        Some(p)
    }

    fn clear(&mut self) {
        self.queue.clear();
        self.bounds = None;
    }
}

/// Random `push_point`, `push`, `extend`, `pop` and `clear`, compared with the
/// [`Model`] after every step.
///
/// Few distinct coordinates, so duplicates of an extreme are common. No NaN:
/// the documentation does not say whether a NaN coordinate "lies on" a NaN
/// bound once plain pushes are mixed in (`matches_fresh_scan` covers NaN).
fn matches_documented_bounds<const N: usize>() {
    const VALUES: [f32; 8] = [-9.0, -3.0, -1.0, 0.0, 1.5, 2.0, 7.0, f32::NEG_INFINITY];
    for mode in [
        OverflowMode::Overwrite,
        OverflowMode::Reject,
        OverflowMode::Callback,
    ] {
        for seed in 1..=100u32 {
            // xorshift32, so a failure is reproducible.
            let mut state = seed;
            let mut below = |n: u32| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                state % n
            };
            let mut ring =
                PointRingBuffer::<N>::with_config(RingBufferConfig::new().with_overflow_mode(mode));
            let mut model = Model {
                queue: VecDeque::new(),
                capacity: N,
                mode,
                bounds: None,
            };
            for step in 0..200 {
                let context = format!("N={N} {mode:?} seed={seed} step={step}");
                let mut random = || {
                    let x = VALUES[below(8) as usize];
                    pt(x, VALUES[below(8) as usize])
                };
                let first = random();
                let more = [first, random(), random(), random()];
                let name = match below(32) {
                    0..=9 => {
                        let accepted = model.push(first, true);
                        assert_eq!(ring.push_point(first).is_ok(), accepted, "{context}");
                        "push_point"
                    }
                    10..=17 => {
                        let accepted = model.push(first, false);
                        assert_eq!(ring.push(first).is_ok(), accepted, "{context}");
                        "push"
                    }
                    18..=21 => {
                        let points = &more[..1 + below(4) as usize];
                        let accepted = points.iter().filter(|&&p| model.push(p, false)).count();
                        let got = ring.extend(points.iter().copied()).unwrap();
                        assert_eq!(got, accepted, "{context}");
                        "extend"
                    }
                    22..=30 => {
                        assert_eq!(ring.pop(), model.pop(), "{context}");
                        "pop"
                    }
                    _ => {
                        ring.clear();
                        model.clear();
                        "clear"
                    }
                };
                assert!(
                    ring.iter_chronological().eq(model.queue.iter()),
                    "points after {name}, {context}"
                );
                let got = bounds(&ring);
                assert_eq!(got, model.bounds, "bounds after {name}, {context}");
            }
        }
    }
}

#[test]
fn mixed_pushes_match_the_documented_bounds() {
    matches_documented_bounds::<1>();
    matches_documented_bounds::<3>();
    matches_documented_bounds::<8>();
}
