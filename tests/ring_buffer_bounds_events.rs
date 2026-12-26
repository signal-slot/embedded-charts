//! When `RingBuffer` sends `BoundsChanged`: exactly when [`bounds`] differs
//! before and after the call, checked for each of the four bounds on its own.
//!
//! Only `push_point`, `pop` and `clear` are used, so the bounds must also equal
//! a fresh scan of the stored points after every step. Nothing here depends on
//! the math backend.
//!
//! The tests marked `known:` state what the documentation says where the code
//! does otherwise.
//!
//! [`bounds`]: embedded_charts::data::RingBuffer::bounds

use embedded_charts::data::{
    OverflowMode, Point2D, PointRingBuffer, RingBufferConfig, RingBufferEvent,
};
use std::cell::RefCell;

use RingBufferEvent::{BoundsChanged, BufferEmpty, DataAdded, DataOverwritten};

/// `[min_x, max_x, min_y, max_y]`
type Bounds = [f32; 4];

const NAN: f32 = f32::NAN;
const NAMES: [&str; 4] = ["min_x", "max_x", "min_y", "max_y"];
/// The modes in which a full buffer overwrites.
const OVERWRITING: [OverflowMode; 2] = [OverflowMode::Overwrite, OverflowMode::Callback];

fn pt(x: f32, y: f32) -> Point2D {
    Point2D::new(x, y)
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

fn recording<const N: usize>(mode: OverflowMode) -> PointRingBuffer<N> {
    let config = RingBufferConfig::new()
        .with_overflow_mode(mode)
        .with_enable_events(true);
    let mut ring = PointRingBuffer::with_config(config);
    ring.set_event_handler(record);
    events();
    ring
}

fn bounds<const N: usize>(ring: &PointRingBuffer<N>) -> Option<Bounds> {
    ring.bounds().map(|b| [b.min_x, b.max_x, b.min_y, b.max_y])
}

/// Bounds of the stored points from scratch; `f32::min`/`max` ignore NaN.
fn fresh_scan<const N: usize>(ring: &PointRingBuffer<N>) -> Option<Bounds> {
    ring.iter().map(|p| [p.x, p.x, p.y, p.y]).reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].max(b[1]),
            a[2].min(b[2]),
            a[3].max(b[3]),
        ]
    })
}

/// Equality in which NaN equals NaN.
fn same_value(a: f32, b: f32) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

fn same(a: Option<Bounds>, b: Option<Bounds>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (0..4).all(|i| same_value(a[i], b[i])),
        (None, None) => true,
        _ => false,
    }
}

/// What one call did.
struct Step {
    before: Option<Bounds>,
    after: Option<Bounds>,
    events: Vec<RingBufferEvent>,
}

impl Step {
    fn reported(&self) -> bool {
        self.events.contains(&BoundsChanged)
    }

    /// The names of the bounds that differ; both sides must be `Some`.
    fn moved(&self) -> Vec<&'static str> {
        let (before, after) = (self.before.unwrap(), self.after.unwrap());
        (0..4)
            .filter(|&i| !same_value(before[i], after[i]))
            .map(|i| NAMES[i])
            .collect()
    }
}

/// Run one call and record what it did, without checking anything.
fn run<const N: usize>(
    ring: &mut PointRingBuffer<N>,
    call: impl FnOnce(&mut PointRingBuffer<N>),
) -> Step {
    events();
    let before = bounds(ring);
    call(ring);
    Step {
        before,
        after: bounds(ring),
        events: events(),
    }
}

/// [`run`] one call and check the bounds against a fresh scan and
/// `BoundsChanged` against the difference in `bounds()`.
///
/// A call that leaves no bounds (the buffer is emptied) is expected to send no
/// `BoundsChanged` here, so the `known:` tests for that use [`run`].
#[track_caller]
fn step<const N: usize>(
    ring: &mut PointRingBuffer<N>,
    call: impl FnOnce(&mut PointRingBuffer<N>),
) -> Step {
    let step = run(ring, call);
    let scan = fresh_scan(ring);
    assert!(
        same(step.after, scan),
        "bounds {:?}, fresh scan {scan:?}",
        step.after
    );
    let expected = step.after.is_some() && !same(step.before, step.after);
    assert_eq!(
        step.events.iter().filter(|&&e| e == BoundsChanged).count(),
        usize::from(expected),
        "bounds {:?} -> {:?}, events {:?}",
        step.before,
        step.after,
        step.events
    );
    step
}

#[track_caller]
fn push<const N: usize>(ring: &mut PointRingBuffer<N>, point: Point2D) -> Step {
    step(ring, |r| r.push_point(point).unwrap())
}

#[track_caller]
fn pop<const N: usize>(ring: &mut PointRingBuffer<N>) -> Step {
    step(ring, |r| {
        r.pop().unwrap();
    })
}

/// Two corners of the box `0..10` in both coordinates.
const LOW: (f32, f32) = (0.0, 0.0);
const HIGH: (f32, f32) = (10.0, 10.0);
/// A point inside the box.
const INSIDE: (f32, f32) = (5.0, 5.0);

/// For one bound: a point that lies outside the box on that side only, and a
/// second point sharing exactly that bound with it.
struct Side {
    name: &'static str,
    extreme: (f32, f32),
    twin: (f32, f32),
}

const SIDES: [Side; 4] = [
    Side {
        name: "min_x",
        extreme: (-5.0, 4.0),
        twin: (-5.0, 6.0),
    },
    Side {
        name: "max_x",
        extreme: (15.0, 4.0),
        twin: (15.0, 6.0),
    },
    Side {
        name: "min_y",
        extreme: (4.0, -5.0),
        twin: (6.0, -5.0),
    },
    Side {
        name: "max_y",
        extreme: (4.0, 15.0),
        twin: (6.0, 15.0),
    },
];

fn p((x, y): (f32, f32)) -> Point2D {
    pt(x, y)
}

#[test]
fn push_point_that_extends_one_bound_reports_it() {
    for side in &SIDES {
        let mut ring = recording::<8>(OverflowMode::Overwrite);
        push(&mut ring, p(LOW));
        push(&mut ring, p(HIGH));
        let extended = push(&mut ring, p(side.extreme));
        assert_eq!(extended.moved(), [side.name]);
        assert!(extended.reported(), "{}", side.name);
        // On the bound, and inside: nothing moves.
        assert!(!push(&mut ring, p(side.twin)).reported(), "{}", side.name);
        assert!(!push(&mut ring, p(INSIDE)).reported(), "{}", side.name);
    }
}

#[test]
fn pop_of_the_only_holder_of_one_bound_reports_it() {
    for side in &SIDES {
        let mut ring = recording::<8>(OverflowMode::Overwrite);
        for point in [side.extreme, LOW, HIGH] {
            push(&mut ring, p(point));
        }
        let popped = pop(&mut ring);
        assert_eq!(popped.moved(), [side.name]);
        assert!(popped.reported(), "{}", side.name);
    }
}

#[test]
fn pop_of_a_shared_bound_reports_nothing() {
    for side in &SIDES {
        let mut ring = recording::<8>(OverflowMode::Overwrite);
        for point in [side.extreme, side.twin, LOW, HIGH] {
            push(&mut ring, p(point));
        }
        let shared = pop(&mut ring);
        assert!(shared.moved().is_empty(), "{}", side.name);
        assert!(shared.events.is_empty(), "{}", side.name);
        // The twin was the last holder.
        let last = pop(&mut ring);
        assert_eq!(last.moved(), [side.name]);
        assert!(last.reported(), "{}", side.name);
    }
}

#[test]
fn overwrite_of_the_only_holder_of_one_bound_reports_it() {
    for mode in OVERWRITING {
        for side in &SIDES {
            let mut ring = recording::<3>(mode);
            for point in [side.extreme, LOW, HIGH] {
                push(&mut ring, p(point));
            }
            let evicting = push(&mut ring, p(INSIDE));
            assert_eq!(evicting.moved(), [side.name], "{mode:?}");
            assert_eq!(
                evicting.events,
                [DataOverwritten, DataAdded, BoundsChanged],
                "{mode:?} {}",
                side.name
            );
        }
    }
}

#[test]
fn overwrite_of_a_shared_bound_reports_nothing() {
    for mode in OVERWRITING {
        for side in &SIDES {
            let mut ring = recording::<4>(mode);
            for point in [side.extreme, side.twin, LOW, HIGH] {
                push(&mut ring, p(point));
            }
            let shared = push(&mut ring, p(INSIDE));
            assert!(shared.moved().is_empty(), "{mode:?} {}", side.name);
            assert_eq!(
                shared.events,
                [DataOverwritten, DataAdded],
                "{mode:?} {}",
                side.name
            );
            let last = push(&mut ring, p(INSIDE));
            assert_eq!(last.moved(), [side.name], "{mode:?}");
            assert!(last.reported(), "{mode:?} {}", side.name);
        }
    }
}

/// The new point takes over the bound of the point it overwrites.
#[test]
fn overwrite_that_restores_the_bound_reports_nothing() {
    for side in &SIDES {
        let mut ring = recording::<3>(OverflowMode::Overwrite);
        for point in [side.extreme, LOW, HIGH] {
            push(&mut ring, p(point));
        }
        let replaced = push(&mut ring, p(side.twin));
        assert!(replaced.moved().is_empty(), "{}", side.name);
        assert!(!replaced.reported(), "{}", side.name);
    }
}

#[test]
fn a_refused_point_reports_nothing() {
    let mut ring = recording::<2>(OverflowMode::Reject);
    push(&mut ring, p(LOW));
    push(&mut ring, p(HIGH));
    for side in &SIDES {
        let refused = step(&mut ring, |r| {
            assert!(r.push_point(p(side.extreme)).is_err());
        });
        assert!(refused.events.is_empty(), "{}", side.name);
    }
}

#[test]
fn a_first_nan_point_reports_the_new_bounds() {
    let mut ring = recording::<2>(OverflowMode::Overwrite);
    assert!(push(&mut ring, pt(NAN, NAN)).reported());
    assert!(!push(&mut ring, pt(NAN, NAN)).reported());
}

/// The bounds themselves are right after NaN; only the event is missing (see
/// the `known:` tests).
#[test]
fn a_finite_point_after_nan_updates_the_bounds() {
    let mut ring = recording::<3>(OverflowMode::Overwrite);
    ring.push_point(pt(NAN, NAN)).unwrap();
    ring.push_point(pt(2.0, 3.0)).unwrap();
    assert_eq!(bounds(&ring), Some([2.0, 2.0, 3.0, 3.0]));
    assert_eq!(bounds(&ring), fresh_scan(&ring));
}

#[test]
fn removing_a_nan_point_beside_finite_ones_reports_nothing() {
    for mode in OVERWRITING {
        for nan in [pt(NAN, NAN), pt(NAN, 7.0), pt(7.0, NAN)] {
            // The NaN point comes second, so no first-number step is involved.
            let points = [p(LOW), nan, p(HIGH), p(INSIDE)];
            let has_nan = |q: &Point2D| q.x.is_nan() || q.y.is_nan();

            let mut evicted = recording::<4>(mode);
            for point in points {
                push(&mut evicted, point);
            }
            push(&mut evicted, p(INSIDE)); // overwrites LOW
            assert!(!push(&mut evicted, p(INSIDE)).reported()); // overwrites NaN
            assert!(!evicted.iter().any(has_nan));

            let mut popped = recording::<4>(mode);
            for point in points {
                push(&mut popped, point);
            }
            pop(&mut popped); // LOW
            assert!(!pop(&mut popped).reported()); // NaN
            assert!(!popped.iter().any(has_nan));
        }
    }
}

/// A point with one NaN coordinate can still be the only holder of a bound.
#[test]
fn removing_a_nan_point_that_holds_a_bound_reports_it() {
    for (nan, name) in [
        (pt(-5.0, NAN), "min_x"),
        (pt(15.0, NAN), "max_x"),
        (pt(NAN, -5.0), "min_y"),
        (pt(NAN, 15.0), "max_y"),
    ] {
        let mut evicted = recording::<3>(OverflowMode::Overwrite);
        for point in [nan, p(LOW), p(HIGH)] {
            // Not `step`: LOW may bring the first number in one coordinate.
            evicted.push_point(point).unwrap();
        }
        let gone = push(&mut evicted, p(INSIDE));
        assert_eq!(gone.moved(), [name]);
        assert!(gone.reported(), "{name}");

        let mut popped = recording::<3>(OverflowMode::Overwrite);
        for point in [nan, p(LOW), p(HIGH)] {
            popped.push_point(point).unwrap();
        }
        let gone = pop(&mut popped);
        assert_eq!(gone.moved(), [name]);
        assert!(gone.reported(), "{name}");
    }
}

/// An overwrite of a NaN point rescans, so the first number is reported.
#[test]
fn overwriting_the_only_nan_point_reports_the_first_number() {
    let mut ring = recording::<1>(OverflowMode::Overwrite);
    push(&mut ring, pt(NAN, NAN));
    assert!(push(&mut ring, p(INSIDE)).reported());

    let mut ring = recording::<2>(OverflowMode::Overwrite);
    push(&mut ring, pt(NAN, NAN));
    push(&mut ring, pt(NAN, NAN));
    assert!(push(&mut ring, p(INSIDE)).reported());
    // The other NaN point goes: the bounds stay.
    assert!(!push(&mut ring, p(INSIDE)).reported());
}

#[test]
fn removing_the_last_number_reports_the_nan_bounds() {
    let mut evicted = recording::<2>(OverflowMode::Overwrite);
    push(&mut evicted, p(INSIDE));
    push(&mut evicted, pt(NAN, NAN));
    assert!(push(&mut evicted, pt(NAN, NAN)).reported());

    let mut popped = recording::<2>(OverflowMode::Overwrite);
    push(&mut popped, p(INSIDE));
    push(&mut popped, pt(NAN, NAN));
    assert!(pop(&mut popped).reported());
}

#[test]
fn tracking_off_never_reports() {
    for mode in [
        OverflowMode::Overwrite,
        OverflowMode::Reject,
        OverflowMode::Callback,
    ] {
        let config = RingBufferConfig::new()
            .with_overflow_mode(mode)
            .with_enable_events(true)
            .with_track_bounds(false);
        let mut ring = PointRingBuffer::<3>::with_config(config);
        ring.set_event_handler(record);
        events();

        let check = |ring: &PointRingBuffer<3>| {
            assert_eq!(bounds(ring), None, "{mode:?}");
            assert!(!events().contains(&BoundsChanged), "{mode:?}");
        };
        for side in &SIDES {
            for point in [side.extreme, side.twin, LOW, HIGH] {
                let _ = ring.push_point(p(point));
                check(&ring);
            }
        }
        ring.push_point(pt(NAN, NAN)).ok();
        check(&ring);
        while ring.pop().is_some() {
            check(&ring);
        }
        ring.clear();
        check(&ring);
    }
}

#[test]
#[ignore = "known: no BoundsChanged when the first number replaces NaN bounds without a rescan"]
fn first_finite_point_after_nan_reports_a_change() {
    let mut ring = recording::<3>(OverflowMode::Overwrite);
    push(&mut ring, pt(NAN, NAN));
    assert!(push(&mut ring, pt(2.0, 3.0)).reported());
}

#[test]
#[ignore = "known: no BoundsChanged when the first x replaces NaN x bounds without a rescan"]
fn first_x_after_nan_x_reports_a_change() {
    let mut ring = recording::<3>(OverflowMode::Overwrite);
    push(&mut ring, pt(NAN, 3.0));
    // y stays, only min_x and max_x get a number.
    assert!(push(&mut ring, pt(2.0, 3.0)).reported());
}

#[test]
#[ignore = "known: no BoundsChanged when the first y replaces NaN y bounds without a rescan"]
fn first_y_after_nan_y_reports_a_change() {
    let mut ring = recording::<3>(OverflowMode::Overwrite);
    push(&mut ring, pt(2.0, NAN));
    assert!(push(&mut ring, pt(2.0, 3.0)).reported());
}

/// `bounds()` goes from `Some` to `None`, but only `BufferEmpty` is sent.
/// `tests/ring_buffer_bounds.rs` pins that, so it may be intended.
#[test]
#[ignore = "known: no BoundsChanged when pop empties the buffer and bounds() becomes None"]
fn pop_of_the_last_point_reports_a_change() {
    let mut ring = recording::<2>(OverflowMode::Overwrite);
    push(&mut ring, p(INSIDE));
    let last = run(&mut ring, |r| {
        r.pop().unwrap();
    });
    assert_eq!(last.after, None);
    assert_eq!(last.events, [BufferEmpty, BoundsChanged]);
}

#[test]
#[ignore = "known: no BoundsChanged when clear drops the bounds"]
fn clear_of_a_bounded_buffer_reports_a_change() {
    let mut ring = recording::<2>(OverflowMode::Overwrite);
    push(&mut ring, p(INSIDE));
    let cleared = run(&mut ring, |r| r.clear());
    assert_eq!(cleared.after, None);
    assert!(cleared.reported(), "events {:?}", cleared.events);
}
