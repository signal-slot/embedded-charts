//! Events, counters and `rate_of_change` of `RingBuffer` do what they say.
//!
//! Only `f32` points are involved, so this runs unchanged under every math
//! backend.

use embedded_charts::data::{
    OverflowMode, Point2D, PointRingBuffer, RingBufferConfig, RingBufferEvent,
};
use std::cell::RefCell;
use std::vec::Vec;

use RingBufferEvent::{BoundsChanged, BufferEmpty, BufferFull, DataAdded, DataOverwritten};

const MODES: [OverflowMode; 3] = [
    OverflowMode::Overwrite,
    OverflowMode::Reject,
    OverflowMode::Callback,
];

std::thread_local! {
    static LOG: RefCell<Vec<RingBufferEvent>> = const { RefCell::new(Vec::new()) };
}

fn record(event: RingBufferEvent) {
    LOG.with(|log| log.borrow_mut().push(event));
}

fn take() -> Vec<RingBufferEvent> {
    LOG.with(|log| core::mem::take(&mut *log.borrow_mut()))
}

fn buffer<const N: usize>(mode: OverflowMode) -> PointRingBuffer<N> {
    let config = RingBufferConfig::new()
        .with_overflow_mode(mode)
        .with_enable_events(true);
    let mut buffer = PointRingBuffer::with_config(config);
    buffer.set_event_handler(record);
    take();
    buffer
}

fn p(i: usize) -> Point2D {
    Point2D::new(i as f32, i as f32)
}

/// What one accepted or refused push must report, given the length before it
fn push_events(mode: OverflowMode, len: usize, capacity: usize) -> Vec<RingBufferEvent> {
    let mut events = Vec::new();
    if len == capacity {
        if mode == OverflowMode::Reject {
            return events;
        }
        events.push(DataOverwritten);
    }
    events.push(DataAdded);
    if len + 1 == capacity {
        events.push(BufferFull);
    }
    events
}

/// Push `count` values one by one, checking the events of each
fn push_and_check<const N: usize>(
    buffer: &mut PointRingBuffer<N>,
    mode: OverflowMode,
    count: usize,
) {
    for i in 0..count {
        let len = buffer.len();
        let accepted = len < N || mode != OverflowMode::Reject;
        assert_eq!(buffer.push(p(i)).is_ok(), accepted, "{mode:?} push {i}");
        assert_eq!(take(), push_events(mode, len, N), "{mode:?} len {len}");
    }
}

#[test]
fn push_events_in_every_mode() {
    for mode in MODES {
        push_and_check(&mut buffer::<3>(mode), mode, 7);
        // Capacity 1: the first value fills the buffer, later ones replace it.
        push_and_check(&mut buffer::<1>(mode), mode, 4);
    }
}

#[test]
fn literal_sequence_of_a_wrapping_buffer() {
    for mode in [OverflowMode::Overwrite, OverflowMode::Callback] {
        let mut b = buffer::<2>(mode);
        for i in 0..4 {
            b.push(p(i)).unwrap();
        }
        assert_eq!(
            take(),
            [
                DataAdded,
                DataAdded,
                BufferFull,
                DataOverwritten,
                DataAdded,
                DataOverwritten,
                DataAdded,
            ],
            "{mode:?}"
        );
    }
}

#[test]
fn bounds_changed_comes_last() {
    for mode in [OverflowMode::Overwrite, OverflowMode::Callback] {
        let mut b = buffer::<2>(mode);
        b.push_point(p(0)).unwrap();
        assert_eq!(take(), [DataAdded, BoundsChanged]);
        b.push_point(p(1)).unwrap();
        assert_eq!(take(), [DataAdded, BufferFull, BoundsChanged]);
        b.push_point(p(2)).unwrap();
        assert_eq!(take(), [DataOverwritten, DataAdded, BoundsChanged]);
    }
}

#[test]
fn extend_reports_every_value() {
    for mode in MODES {
        let mut b = buffer::<3>(mode);
        b.extend((0..5).map(p)).unwrap();
        let mut want = Vec::new();
        for i in 0..5 {
            want.extend(push_events(mode, i.min(3), 3));
        }
        assert_eq!(take(), want, "{mode:?}");
    }
}

#[test]
fn refilling_after_clear_and_pop() {
    for mode in MODES {
        let mut b = buffer::<3>(mode);
        push_and_check(&mut b, mode, 5);
        b.clear();
        assert_eq!(take(), [BufferEmpty]);
        push_and_check(&mut b, mode, 5);

        // One free slot: the next push fills the buffer again.
        b.pop().unwrap();
        assert_eq!(take(), []);
        push_and_check(&mut b, mode, 2);

        while b.pop().is_some() {}
        assert_eq!(take(), [BufferEmpty]);
        push_and_check(&mut b, mode, 5);
    }
}

#[test]
fn zero_capacity_and_disabled_events_report_nothing() {
    for mode in MODES {
        let mut b = buffer::<0>(mode);
        assert!(b.push(p(0)).is_err());
        assert_eq!(take(), []);

        let config = RingBufferConfig::new().with_overflow_mode(mode);
        let mut quiet: PointRingBuffer<2> = PointRingBuffer::with_config(config);
        quiet.set_event_handler(record);
        for i in 0..4 {
            let _ = quiet.push(p(i));
        }
        assert_eq!(take(), []);
    }
}

/// `(total_writes, overflow_count)`
fn counters<const N: usize>(buffer: &PointRingBuffer<N>) -> (u64, u64) {
    (buffer.stats().total_writes, buffer.stats().overflow_count)
}

#[test]
fn writes_and_overwrites_are_counted_in_every_mode() {
    for (mode, after_five, after_refill) in [
        (OverflowMode::Overwrite, (5, 2), (11, 4)),
        (OverflowMode::Reject, (3, 0), (7, 0)),
        (OverflowMode::Callback, (5, 2), (11, 4)),
    ] {
        let mut b = buffer::<3>(mode);
        push_and_check(&mut b, mode, 5);
        assert_eq!(counters(&b), after_five, "{mode:?}");

        // Neither clear nor pop touches the two counters.
        b.clear();
        take();
        assert_eq!(counters(&b), after_five, "{mode:?}");
        push_and_check(&mut b, mode, 3);
        b.pop().unwrap();
        // One free slot: one plain write, then two overwrites or refusals.
        push_and_check(&mut b, mode, 3);
        assert_eq!(counters(&b), after_refill, "{mode:?}");
        assert_eq!(b.stats().total_reads, 1);
        assert_eq!(b.stats().peak_usage, 3);
    }
}

#[test]
fn extend_counts_accepted_values_only() {
    for (mode, want) in [
        (OverflowMode::Overwrite, (7, 4)),
        (OverflowMode::Reject, (3, 0)),
        (OverflowMode::Callback, (7, 4)),
    ] {
        let mut b = buffer::<3>(mode);
        b.extend((0..7).map(p)).unwrap();
        assert_eq!(counters(&b), want, "{mode:?}");
    }
}

#[test]
fn a_refused_push_leaves_every_counter_alone() {
    let mut b = buffer::<2>(OverflowMode::Reject);
    b.push_point(p(0)).unwrap();
    b.push_point(p(1)).unwrap();
    b.reset_stats();
    take();
    assert!(b.push(p(2)).is_err());
    assert!(b.push_point(p(2)).is_err());
    let s = b.stats();
    assert_eq!(
        (
            s.total_writes,
            s.total_reads,
            s.overflow_count,
            s.peak_usage
        ),
        (0, 0, 0, 0)
    );
    assert_eq!(take(), []);

    let mut none = buffer::<0>(OverflowMode::Overwrite);
    assert!(none.push(p(0)).is_err());
    assert_eq!(counters(&none), (0, 0));
}

/// Rate of change of a buffer holding exactly these two points
fn rate(oldest: (f32, f32), newest: (f32, f32)) -> Option<f32> {
    let mut b: PointRingBuffer<2> = PointRingBuffer::new();
    b.push(Point2D::new(oldest.0, oldest.1)).unwrap();
    b.push(Point2D::new(newest.0, newest.1)).unwrap();
    b.rate_of_change()
}

#[test]
fn rate_of_change_of_x_values_closer_than_epsilon() {
    let (x0, x1) = (1e-9_f32, 2e-9_f32);
    assert_eq!(rate((x0, 0.0), (x1, 1.0)), Some(1.0 / (x1 - x0)));
    assert_eq!(rate((x1, 0.0), (x0, 1.0)), Some(1.0 / (x0 - x1)));
    assert_eq!(rate((0.0, 0.0), (1e-30, 1e-30)), Some(1.0));
}

#[test]
fn rate_of_change_is_none_without_a_finite_result() {
    // dx is zero
    assert_eq!(rate((2.0, 0.0), (2.0, 5.0)), None);
    assert_eq!(rate((0.0, 0.0), (-0.0, 0.0)), None);
    // the quotient overflows
    assert_eq!(rate((0.0, 0.0), (1e-30, 1e30)), None);
    // non-finite input
    assert_eq!(rate((f32::NAN, 0.0), (1.0, 1.0)), None);
    assert_eq!(rate((0.0, 0.0), (1.0, f32::NAN)), None);
    assert_eq!(rate((0.0, 0.0), (1.0, f32::INFINITY)), None);
}
