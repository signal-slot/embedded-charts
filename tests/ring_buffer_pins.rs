//! Exact-behaviour pins for `src/data/ring_buffer.rs`.
//!
//! These tests complement `ring_buffer_tests.rs` by asserting exact values
//! (bit-exact `f32` where the code is deterministic) so that later changes to
//! the implementation, for example stack cuts, cannot silently alter results.
//!
//! Some pinned behaviours are quirks of the current implementation (for
//! example `pop`, `peek` and `downsample` work in storage order, not
//! chronological order, once the buffer has wrapped). They are pinned as-is.
#![cfg(feature = "std")]

use embedded_charts::data::{
    OverflowMode, Point2D, PointRingBuffer, RingBuffer, RingBufferConfig, RingBufferEvent,
    RingBufferStats,
};
use embedded_charts::error::{ChartError, DataError};
use std::sync::Mutex;
use std::vec::Vec;

/// Define a static event log and a handler that appends to it.
macro_rules! recorder {
    ($log:ident, $handler:ident) => {
        static $log: Mutex<Vec<RingBufferEvent>> = Mutex::new(Vec::new());
        fn $handler(event: RingBufferEvent) {
            $log.lock().unwrap().push(event);
        }
    };
}

fn take(log: &Mutex<Vec<RingBufferEvent>>) -> Vec<RingBufferEvent> {
    core::mem::take(&mut *log.lock().unwrap())
}

fn cfg(mode: OverflowMode, events: bool) -> RingBufferConfig {
<<<<<<< HEAD
<<<<<<< HEAD
<<<<<<< HEAD
    let mut c = RingBufferConfig::default();
    c.overflow_mode = mode;
    c.enable_events = events;
    c.preallocate = false;
    c.track_bounds = true;
    c
=======
=======
>>>>>>> 2372c87 (test: build non-exhaustive configs without struct literals in pin tests)
=======
>>>>>>> 2372c87 (test: build non-exhaustive configs without struct literals in pin tests)
    RingBufferConfig::new()
        .with_overflow_mode(mode)
        .with_enable_events(events)
        .with_preallocate(false)
        .with_track_bounds(true)
<<<<<<< HEAD
<<<<<<< HEAD
>>>>>>> 2372c87 (test: build non-exhaustive configs without struct literals in pin tests)
=======
>>>>>>> 2372c87 (test: build non-exhaustive configs without struct literals in pin tests)
=======
>>>>>>> 2372c87 (test: build non-exhaustive configs without struct literals in pin tests)
}

fn p(i: usize) -> Point2D {
    Point2D::new(i as f32, (i * 2) as f32 + 0.5)
}

fn xs<const N: usize>(b: &RingBuffer<Point2D, N>) -> Vec<f32> {
    b.iter().map(|q| q.x).collect()
}

fn chrono_xs<const N: usize>(b: &RingBuffer<Point2D, N>) -> Vec<f32> {
    b.iter_chronological().map(|q| q.x).collect()
}

fn fv(v: &[usize]) -> Vec<f32> {
    v.iter().map(|&i| i as f32).collect()
}

fn is_buffer_full(r: Result<(), ChartError>) -> bool {
    matches!(r, Err(ChartError::DataError(DataError::BufferFull)))
}

#[test]
fn config_and_stats_defaults() {
    let c = RingBufferConfig::default();
    assert_eq!(c.overflow_mode, OverflowMode::Overwrite);
    assert!(!c.enable_events);
    assert!(!c.preallocate);
    assert!(c.track_bounds);

    let s = RingBufferStats::default();
    assert_eq!(s.total_writes, 0);
    assert_eq!(s.total_reads, 0);
    assert_eq!(s.overflow_count, 0);
    assert_eq!(s.peak_usage, 0);

    let b: RingBuffer<Point2D, 8> = RingBuffer::default();
    assert_eq!((b.len(), b.capacity(), b.remaining_capacity()), (0, 8, 8));
    assert!(b.is_empty() && !b.is_full());
    assert!(b.bounds().is_none());
    assert!(b.peek().is_none() && b.peek_newest().is_none());
}

#[test]
fn preallocate_does_not_add_elements() {
    let mut c = cfg(OverflowMode::Overwrite, false);
    c.preallocate = true;
    let b: RingBuffer<Point2D, 8> = RingBuffer::with_config(c);
    assert_eq!(b.len(), 0);
    assert_eq!(b.remaining_capacity(), 8);
    assert!(b.iter().next().is_none());
}

#[test]
fn overwrite_wraps_and_counts() {
    let mut b: RingBuffer<Point2D, 4> = RingBuffer::new();
    for i in 0..4 {
        b.push(p(i)).unwrap();
    }
    assert!(b.is_full());
    assert_eq!(b.stats().overflow_count, 0);
    assert_eq!(xs(&b), fv(&[0, 1, 2, 3]));
    assert_eq!(chrono_xs(&b), fv(&[0, 1, 2, 3]));

    // Each further push overwrites the slot at write_pos, in slot order.
    let expected_storage: [&[usize]; 6] = [
        &[4, 1, 2, 3],
        &[4, 5, 2, 3],
        &[4, 5, 6, 3],
        &[4, 5, 6, 7],
        &[8, 5, 6, 7],
        &[8, 9, 6, 7],
    ];
    let expected_chrono: [&[usize]; 6] = [
        &[1, 2, 3, 4],
        &[2, 3, 4, 5],
        &[3, 4, 5, 6],
        &[4, 5, 6, 7],
        &[5, 6, 7, 8],
        &[6, 7, 8, 9],
    ];
    for k in 0..6 {
        b.push(p(4 + k)).unwrap();
        assert_eq!(
            xs(&b),
            fv(expected_storage[k]),
            "storage after push {}",
            4 + k
        );
        assert_eq!(
            chrono_xs(&b),
            fv(expected_chrono[k]),
            "chrono after push {}",
            4 + k
        );
        assert_eq!(b.len(), 4);
        assert_eq!(b.stats().overflow_count, (k + 1) as u64);
    }
    let s = b.stats();
    assert_eq!(s.total_writes, 10);
    assert_eq!(s.total_reads, 0);
    assert_eq!(s.peak_usage, 4);
}

#[test]
fn chronological_values_are_exact_after_wrap() {
    let mut b: RingBuffer<Point2D, 5> = RingBuffer::new();
    for i in 0..13 {
        b.push(p(i)).unwrap();
    }
    let got: Vec<(u32, u32)> = b
        .iter_chronological()
        .map(|q| (q.x.to_bits(), q.y.to_bits()))
        .collect();
    let want: Vec<(u32, u32)> = (8..13)
        .map(|i| ((i as f32).to_bits(), ((i * 2) as f32 + 0.5).to_bits()))
        .collect();
    assert_eq!(got, want);
    // Iterator is exhausted exactly after len() items and stays exhausted.
    let mut it = b.iter_chronological();
    for _ in 0..5 {
        assert!(it.next().is_some());
    }
    assert!(it.next().is_none());
    assert!(it.next().is_none());
}

#[test]
fn chronological_on_empty_and_partial() {
    let mut b: RingBuffer<Point2D, 6> = RingBuffer::new();
    assert!(b.iter_chronological().next().is_none());
    for i in 0..3 {
        b.push(p(i)).unwrap();
    }
    assert_eq!(chrono_xs(&b), fv(&[0, 1, 2]));
}

#[test]
fn capacity_one_overwrite() {
    let mut b: RingBuffer<Point2D, 1> = RingBuffer::new();
    for i in 0..4 {
        b.push(p(i)).unwrap();
    }
    assert_eq!(xs(&b), fv(&[3]));
    assert_eq!(chrono_xs(&b), fv(&[3]));
    assert_eq!(b.stats().overflow_count, 3);
    assert_eq!(b.stats().total_writes, 4);
}

#[test]
fn reject_mode_exact() {
    let mut b: RingBuffer<Point2D, 3> = RingBuffer::with_config(cfg(OverflowMode::Reject, false));
    for i in 0..3 {
        b.push(p(i)).unwrap();
    }
    assert!(is_buffer_full(b.push(p(9))));
    assert!(is_buffer_full(b.push(p(10))));
    assert_eq!(xs(&b), fv(&[0, 1, 2]));
    assert_eq!(chrono_xs(&b), fv(&[0, 1, 2]));
    let s = *b.stats();
    // Rejected writes still count as writes but never as overflows.
    assert_eq!(s.total_writes, 5);
    assert_eq!(s.overflow_count, 0);
    assert_eq!(s.peak_usage, 3);

    // After a pop there is room again.
    assert_eq!(b.pop().unwrap().x, 0.0);
    b.push(p(11)).unwrap();
    assert_eq!(xs(&b), fv(&[1, 2, 11]));
    assert_eq!(b.stats().total_writes, 6);
}

#[test]
fn extend_semantics_per_mode() {
    let mut over: RingBuffer<Point2D, 4> = RingBuffer::new();
    assert_eq!(over.extend((0..10).map(p)).unwrap(), 10);
    assert_eq!(chrono_xs(&over), fv(&[6, 7, 8, 9]));
    assert_eq!(over.stats().overflow_count, 6);

    let mut rej: RingBuffer<Point2D, 4> = RingBuffer::with_config(cfg(OverflowMode::Reject, false));
    assert_eq!(rej.extend((0..10).map(p)).unwrap(), 4);
    assert_eq!(xs(&rej), fv(&[0, 1, 2, 3]));
    // Extend stops at the first rejection: exactly one failed write counted.
    assert_eq!(rej.stats().total_writes, 5);

    let mut cb: RingBuffer<Point2D, 4> =
        RingBuffer::with_config(cfg(OverflowMode::Callback, false));
    assert_eq!(cb.extend((0..10).map(p)).unwrap(), 10);
    assert_eq!(chrono_xs(&cb), fv(&[6, 7, 8, 9]));
    // Callback mode does not bump overflow_count.
    assert_eq!(cb.stats().overflow_count, 0);

    let mut empty: RingBuffer<Point2D, 4> = RingBuffer::new();
    assert_eq!(empty.extend(core::iter::empty()).unwrap(), 0);
}

recorder!(CB_LOG, cb_handler);

#[test]
fn callback_mode_events_exact() {
    let mut b: RingBuffer<Point2D, 2> = RingBuffer::with_config(cfg(OverflowMode::Callback, true));
    b.set_event_handler(cb_handler);
    take(&CB_LOG);

    b.push(p(0)).unwrap();
    assert_eq!(take(&CB_LOG), [RingBufferEvent::DataAdded]);
    b.push(p(1)).unwrap();
    assert_eq!(take(&CB_LOG), [RingBufferEvent::BufferFull]);
    b.push(p(2)).unwrap();
    assert_eq!(
        take(&CB_LOG),
        [
            RingBufferEvent::DataOverwritten,
            RingBufferEvent::BufferFull
        ]
    );
    b.push(p(3)).unwrap();
    assert_eq!(
        take(&CB_LOG),
        [
            RingBufferEvent::DataOverwritten,
            RingBufferEvent::BufferFull
        ]
    );
    assert_eq!(chrono_xs(&b), fv(&[2, 3]));
    assert_eq!(b.stats().overflow_count, 0);
    assert_eq!(b.stats().total_writes, 4);
}

recorder!(OW_LOG, ow_handler);

#[test]
fn overwrite_mode_events_exact() {
    let mut b: RingBuffer<Point2D, 2> = RingBuffer::with_config(cfg(OverflowMode::Overwrite, true));
    b.set_event_handler(ow_handler);
    take(&OW_LOG);
    for i in 0..4 {
        b.push(p(i)).unwrap();
    }
    // No DataOverwritten in Overwrite mode; BufferFull on every push once full.
    assert_eq!(
        take(&OW_LOG),
        [
            RingBufferEvent::DataAdded,
            RingBufferEvent::BufferFull,
            RingBufferEvent::BufferFull,
            RingBufferEvent::BufferFull,
        ]
    );
}

recorder!(RJ_LOG, rj_handler);

#[test]
fn reject_mode_events_exact() {
    let mut b: RingBuffer<Point2D, 2> = RingBuffer::with_config(cfg(OverflowMode::Reject, true));
    b.set_event_handler(rj_handler);
    take(&RJ_LOG);
    b.push(p(0)).unwrap();
    b.push(p(1)).unwrap();
    assert!(b.push(p(2)).is_err());
    assert_eq!(
        take(&RJ_LOG),
        [RingBufferEvent::DataAdded, RingBufferEvent::BufferFull]
    );
}

recorder!(PE_LOG, pe_handler);

#[test]
fn pop_clear_events_exact() {
    let mut b: RingBuffer<Point2D, 3> = RingBuffer::with_config(cfg(OverflowMode::Overwrite, true));
    b.set_event_handler(pe_handler);
    take(&PE_LOG);

    b.push(p(0)).unwrap();
    b.push(p(1)).unwrap();
    take(&PE_LOG);
    assert_eq!(b.pop().unwrap().x, 0.0);
    assert!(take(&PE_LOG).is_empty());
    assert_eq!(b.pop().unwrap().x, 1.0);
    assert_eq!(take(&PE_LOG), [RingBufferEvent::BufferEmpty]);
    assert!(b.pop().is_none());
    assert!(take(&PE_LOG).is_empty());

    // After emptying, the next push is DataAdded again.
    b.push(p(2)).unwrap();
    assert_eq!(take(&PE_LOG), [RingBufferEvent::DataAdded]);

    // clear always emits BufferEmpty, even on an empty buffer.
    b.clear();
    assert_eq!(take(&PE_LOG), [RingBufferEvent::BufferEmpty]);
    b.clear();
    assert_eq!(take(&PE_LOG), [RingBufferEvent::BufferEmpty]);
}

recorder!(BC_LOG, bc_handler);

#[test]
fn bounds_changed_events_exact() {
    let mut b: PointRingBuffer<8> = RingBuffer::with_config(cfg(OverflowMode::Overwrite, true));
    b.set_event_handler(bc_handler);
    take(&BC_LOG);

    // First point: DataAdded (push) then BoundsChanged (bounds init).
    b.push_point(Point2D::new(1.0, 1.0)).unwrap();
    assert_eq!(
        take(&BC_LOG),
        [RingBufferEvent::DataAdded, RingBufferEvent::BoundsChanged]
    );
    // Inside existing bounds -> no event.
    b.push_point(Point2D::new(1.0, 1.0)).unwrap();
    assert!(take(&BC_LOG).is_empty());
    // Extends max_x -> event.
    b.push_point(Point2D::new(2.0, 1.0)).unwrap();
    assert_eq!(take(&BC_LOG), [RingBufferEvent::BoundsChanged]);
    // Equal to the boundary -> no event.
    b.push_point(Point2D::new(2.0, 1.0)).unwrap();
    assert!(take(&BC_LOG).is_empty());
    // Extends min_y -> event.
    b.push_point(Point2D::new(1.5, -1.0)).unwrap();
    assert_eq!(take(&BC_LOG), [RingBufferEvent::BoundsChanged]);
    // Plain push never touches bounds or emits BoundsChanged.
    b.push(Point2D::new(100.0, 100.0)).unwrap();
    assert!(take(&BC_LOG).is_empty());
    let bd = b.bounds().unwrap();
    assert_eq!(bd.max_x, 2.0);
    assert_eq!(bd.max_y, 1.0);
}

#[test]
fn events_need_handler_and_flag() {
    recorder!(NF_LOG, nf_handler);
    // Handler set but events disabled: nothing recorded.
    let mut b: RingBuffer<Point2D, 2> = RingBuffer::new();
    b.set_event_handler(nf_handler);
    b.push(p(0)).unwrap();
    b.push(p(1)).unwrap();
    b.clear();
    assert!(take(&NF_LOG).is_empty());
    // Events enabled but no handler: must not panic.
    let mut c: RingBuffer<Point2D, 2> = RingBuffer::with_config(cfg(OverflowMode::Callback, true));
    for i in 0..5 {
        c.push(p(i)).unwrap();
    }
    c.clear();
}

#[test]
fn bounds_tracking_exact() {
    let mut b: PointRingBuffer<3> = RingBuffer::new();
    assert!(b.bounds().is_none());
    b.push_point(Point2D::new(1.0, 5.0)).unwrap();
    let bd = b.bounds().unwrap();
    assert_eq!(
        (bd.min_x, bd.max_x, bd.min_y, bd.max_y),
        (1.0, 1.0, 5.0, 5.0)
    );
    b.push_point(Point2D::new(-2.0, 7.5)).unwrap();
    b.push_point(Point2D::new(3.0, -4.0)).unwrap();
    let bd = b.bounds().unwrap();
    assert_eq!(
        (bd.min_x, bd.max_x, bd.min_y, bd.max_y),
        (-2.0, 3.0, -4.0, 7.5)
    );
    // Overwriting old extremes does not shrink the cached bounds.
    for _ in 0..3 {
        b.push_point(Point2D::new(0.0, 0.0)).unwrap();
    }
    let bd = b.bounds().unwrap();
    assert_eq!(
        (bd.min_x, bd.max_x, bd.min_y, bd.max_y),
        (-2.0, 3.0, -4.0, 7.5)
    );
    // Partial pops keep bounds; popping the last element resets them.
    b.pop().unwrap();
    b.pop().unwrap();
    assert!(b.bounds().is_some());
    b.pop().unwrap();
    assert!(b.bounds().is_none());
    // Re-initialises from the next point.
    b.push_point(Point2D::new(9.0, 9.0)).unwrap();
    let bd = b.bounds().unwrap();
    assert_eq!((bd.min_x, bd.max_x), (9.0, 9.0));
    // clear resets bounds.
    b.clear();
    assert!(b.bounds().is_none());
}

#[test]
fn bounds_track_disabled_and_reject() {
    let mut c = cfg(OverflowMode::Overwrite, false);
    c.track_bounds = false;
    let mut b: PointRingBuffer<4> = RingBuffer::with_config(c);
    b.push_point(Point2D::new(1.0, 2.0)).unwrap();
    assert!(b.bounds().is_none());
    assert_eq!(b.len(), 1);

    let mut r: PointRingBuffer<1> = RingBuffer::with_config(cfg(OverflowMode::Reject, false));
    r.push_point(Point2D::new(1.0, 1.0)).unwrap();
    assert!(is_buffer_full(r.push_point(Point2D::new(50.0, 50.0))));
    let bd = r.bounds().unwrap();
    assert_eq!((bd.max_x, bd.max_y), (1.0, 1.0));
}

#[test]
fn pop_works_in_storage_order_after_wrap() {
    let mut b: RingBuffer<Point2D, 4> = RingBuffer::new();
    for i in 0..6 {
        b.push(p(i)).unwrap();
    }
    // storage [4, 5, 2, 3]; chronological [2, 3, 4, 5]
    assert_eq!(xs(&b), fv(&[4, 5, 2, 3]));
    assert_eq!(b.peek().unwrap().x, 4.0);
    assert_eq!(b.peek_newest().unwrap().x, 3.0);
    // pop removes storage index 0 (not the chronologically oldest).
    assert_eq!(b.pop().unwrap().x, 4.0);
    assert_eq!(xs(&b), fv(&[5, 2, 3]));
    assert_eq!(chrono_xs(&b), fv(&[5, 2, 3]));
    assert_eq!(b.stats().total_reads, 1);
    // Next push goes to the end since not full.
    b.push(p(6)).unwrap();
    assert_eq!(xs(&b), fv(&[5, 2, 3, 6]));
    // Now full again with write_pos preserved from before (2 after two overwrites).
    b.push(p(7)).unwrap();
    assert_eq!(xs(&b), fv(&[5, 2, 7, 6]));
    // write_pos advanced to 3 by this push, so chronology starts at slot 3.
    assert_eq!(chrono_xs(&b), fv(&[6, 5, 2, 7]));
}

#[test]
fn pop_drains_in_order_when_not_wrapped() {
    let mut b: RingBuffer<Point2D, 8> = RingBuffer::new();
    for i in 0..5 {
        b.push(p(i)).unwrap();
    }
    for i in 0..5 {
        assert_eq!(b.peek().unwrap().x, i as f32);
        assert_eq!(b.pop().unwrap(), p(i));
        assert_eq!(b.len(), 4 - i);
    }
    assert!(b.pop().is_none());
    assert_eq!(b.stats().total_reads, 5);
    assert_eq!(b.stats().total_writes, 5);
    assert_eq!(b.stats().peak_usage, 5);
}

#[test]
fn clear_resets_position_but_not_stats() {
    let mut b: RingBuffer<Point2D, 3> = RingBuffer::new();
    for i in 0..5 {
        b.push(p(i)).unwrap();
    }
    b.clear();
    assert!(b.is_empty());
    assert_eq!(b.remaining_capacity(), 3);
    for i in 10..14 {
        b.push(p(i)).unwrap();
    }
    // Write position restarts at slot 0 after clear.
    assert_eq!(xs(&b), fv(&[13, 11, 12]));
    assert_eq!(chrono_xs(&b), fv(&[11, 12, 13]));
    let s = b.stats();
    assert_eq!(s.total_writes, 9);
    assert_eq!(s.overflow_count, 3);
    assert_eq!(s.peak_usage, 3);
}

#[test]
fn stats_reset_and_peak() {
    let mut b: RingBuffer<Point2D, 4> = RingBuffer::new();
    b.push(p(0)).unwrap();
    b.push(p(1)).unwrap();
    b.pop();
    b.pop();
    b.pop();
    let s = *b.stats();
    assert_eq!(
        (
            s.total_writes,
            s.total_reads,
            s.overflow_count,
            s.peak_usage
        ),
        (2, 2, 0, 2)
    );
    // Iteration and peeking do not count as reads.
    b.push(p(2)).unwrap();
    let _ = b.iter().count();
    let _ = b.iter_chronological().count();
    let _ = b.recent(1).count();
    let _ = b.peek();
    assert_eq!(b.stats().total_reads, 2);
    b.reset_stats();
    let s = *b.stats();
    assert_eq!(
        (
            s.total_writes,
            s.total_reads,
            s.overflow_count,
            s.peak_usage
        ),
        (0, 0, 0, 0)
    );
    // Peak restarts from the current length on the next push.
    b.push(p(3)).unwrap();
    assert_eq!(b.stats().peak_usage, 2);
}

#[test]
fn recent_find_for_each_exact() {
    let mut b: RingBuffer<Point2D, 5> = RingBuffer::new();
    for i in 0..8 {
        b.push(p(i)).unwrap();
    }
    // storage [5, 6, 7, 3, 4]
    assert_eq!(xs(&b), fv(&[5, 6, 7, 3, 4]));
    let r = |n| b.recent(n).map(|q| q.x).collect::<Vec<_>>();
    assert_eq!(r(0), fv(&[]));
    assert_eq!(r(1), fv(&[4]));
    assert_eq!(r(3), fv(&[7, 3, 4]));
    assert_eq!(r(5), fv(&[5, 6, 7, 3, 4]));
    assert_eq!(r(99), fv(&[5, 6, 7, 3, 4]));

    // find / for_each walk storage order.
    assert_eq!(b.find(|q| q.x > 5.5).unwrap().x, 6.0);
    assert_eq!(b.find(|q| q.x < 5.0).unwrap().x, 3.0);
    assert!(b.find(|q| q.x > 100.0).is_none());
    let mut seen = Vec::new();
    b.for_each(|q| seen.push(q.y));
    assert_eq!(seen, [10.5, 12.5, 14.5, 6.5, 8.5]);
}

#[test]
fn generic_non_point_type() {
    // RingBuffer is generic over DataPoint; Point2D is the only built-in Copy
    // type here, so just pin that a second capacity instantiates identically.
    let mut a: RingBuffer<Point2D, 2> = RingBuffer::new();
    a.push(Point2D::new(1.0, 2.0)).unwrap();
    a.push(Point2D::new(3.0, 4.0)).unwrap();
    a.push(Point2D::new(5.0, 6.0)).unwrap();
    assert_eq!(a.peek().unwrap(), &Point2D::new(5.0, 6.0));
    assert_eq!(a.peek_newest().unwrap(), &Point2D::new(3.0, 4.0));
}

#[test]
fn moving_average_exact() {
    let mut b: PointRingBuffer<8> = RingBuffer::new();
    assert!(b.moving_average(3).is_none());
    assert!(b.moving_average(0).is_none());
    for i in 1..=4 {
        b.push_point(Point2D::new(i as f32, (i * 10) as f32))
            .unwrap();
    }
    assert!(b.moving_average(0).is_none());
    let m = b.moving_average(1).unwrap();
    assert_eq!(
        (m.x.to_bits(), m.y.to_bits()),
        (4.0f32.to_bits(), 40.0f32.to_bits())
    );
    let m = b.moving_average(2).unwrap();
    assert_eq!(
        (m.x.to_bits(), m.y.to_bits()),
        (3.5f32.to_bits(), 35.0f32.to_bits())
    );
    let m = b.moving_average(4).unwrap();
    assert_eq!(
        (m.x.to_bits(), m.y.to_bits()),
        (2.5f32.to_bits(), 25.0f32.to_bits())
    );
    // Window larger than len is clamped to len.
    let m = b.moving_average(1000).unwrap();
    assert_eq!(
        (m.x.to_bits(), m.y.to_bits()),
        (2.5f32.to_bits(), 25.0f32.to_bits())
    );
}

#[test]
fn moving_average_uses_storage_tail_after_wrap() {
    let mut b: PointRingBuffer<4> = RingBuffer::new();
    for i in 0..6 {
        b.push_point(Point2D::new(i as f32, i as f32 * 2.0))
            .unwrap();
    }
    // storage [4, 5, 2, 3]: the "last n" are the storage tail.
    let m = b.moving_average(2).unwrap();
    assert_eq!((m.x, m.y), (2.5, 5.0));
    let m = b.moving_average(4).unwrap();
    assert_eq!((m.x, m.y), (3.5, 7.0));
}

#[test]
fn rate_of_change_exact() {
    let mut b: PointRingBuffer<4> = RingBuffer::new();
    assert!(b.rate_of_change().is_none());
    b.push_point(Point2D::new(1.0, 1.0)).unwrap();
    // Single point: dx == 0 -> None.
    assert!(b.rate_of_change().is_none());
    b.push_point(Point2D::new(3.0, 9.0)).unwrap();
    assert_eq!(b.rate_of_change().unwrap().to_bits(), 4.0f32.to_bits());
    b.push_point(Point2D::new(5.0, -3.0)).unwrap();
    assert_eq!(b.rate_of_change().unwrap().to_bits(), (-1.0f32).to_bits());

    // Identical x at both ends -> None; differences below EPSILON also None.
    let mut c: PointRingBuffer<4> = RingBuffer::new();
    c.push_point(Point2D::new(2.0, 0.0)).unwrap();
    c.push_point(Point2D::new(2.0, 5.0)).unwrap();
    assert!(c.rate_of_change().is_none());
    let mut d: PointRingBuffer<4> = RingBuffer::new();
    d.push_point(Point2D::new(1.0, 0.0)).unwrap();
    d.push_point(Point2D::new(1.0 + f32::EPSILON / 2.0, 5.0))
        .unwrap();
    assert!(d.rate_of_change().is_none());
    // Newest x at exactly EPSILON from oldest is accepted.
    let mut e: PointRingBuffer<4> = RingBuffer::new();
    e.push_point(Point2D::new(0.0, 0.0)).unwrap();
    e.push_point(Point2D::new(f32::EPSILON, 1.0)).unwrap();
    assert_eq!(e.rate_of_change().unwrap(), 1.0 / f32::EPSILON);
}

#[test]
fn rate_of_change_uses_storage_ends_after_wrap() {
    let mut b: PointRingBuffer<3> = RingBuffer::new();
    for i in 0..4 {
        b.push_point(Point2D::new(i as f32, (i * i) as f32))
            .unwrap();
    }
    // storage [3, 1, 2] -> peek x=3,y=9; newest x=2,y=4: (4-9)/(2-3) = 5
    assert_eq!(b.rate_of_change().unwrap(), 5.0);
}

/// Reference model of storage order for a buffer of capacity `n` after `m`
/// sequential pushes in Overwrite mode starting from empty.
fn model_storage(n: usize, m: usize) -> Vec<usize> {
    let len = m.min(n);
    (0..len)
        .map(|slot| {
            if m <= n {
                slot
            } else {
                // latest i < m with i % n == slot
                let mut i = m - 1 - ((m - 1 + n - slot) % n);
                if i % n != slot {
                    i = slot;
                }
                i
            }
        })
        .collect()
}

fn check_downsample<const N: usize>(pushes: usize) {
    let mut b: PointRingBuffer<N> = RingBuffer::new();
    for i in 0..pushes {
        b.push_point(p(i)).unwrap();
    }
    let storage = model_storage(N, pushes);
    assert_eq!(xs(&b), fv(&storage), "N={N} pushes={pushes}");
    let factors = [
        1usize,
        2,
        3,
        4,
        5,
        7,
        8,
        15,
        16,
        17,
        63,
        64,
        100,
        255,
        256,
        257,
        1000,
        usize::MAX,
    ];
    for &f in &factors {
        let d = b.downsample(f);
        let want: Vec<usize> = storage
            .iter()
            .enumerate()
            .filter(|(i, _)| i % f == 0)
            .map(|(_, &v)| v)
            .collect();
        let got: Vec<(u32, u32)> = d.iter().map(|q| (q.x.to_bits(), q.y.to_bits())).collect();
        let want_bits: Vec<(u32, u32)> = want
            .iter()
            .map(|&i| ((i as f32).to_bits(), ((i * 2) as f32 + 0.5).to_bits()))
            .collect();
        assert_eq!(got, want_bits, "N={N} pushes={pushes} factor={f}");
        // Source buffer is unchanged.
        assert_eq!(b.len(), storage.len());
    }
}

#[test]
fn downsample_matrix_16_64_256() {
    check_downsample::<16>(0);
    check_downsample::<16>(1);
    check_downsample::<16>(10);
    check_downsample::<16>(16);
    check_downsample::<16>(40);
    check_downsample::<64>(0);
    check_downsample::<64>(33);
    check_downsample::<64>(64);
    check_downsample::<64>(150);
    check_downsample::<256>(0);
    check_downsample::<256>(100);
    check_downsample::<256>(256);
    check_downsample::<256>(600);
}

#[test]
fn downsample_literal_pins() {
    let mut b: PointRingBuffer<16> = RingBuffer::new();
    for i in 0..16 {
        b.push_point(p(i)).unwrap();
    }
    let d = b.downsample(1);
    assert_eq!(d.len(), 16);
    assert_eq!(d[15], Point2D::new(15.0, 30.5));
    let d = b.downsample(4);
    let v: Vec<(f32, f32)> = d.iter().map(|q| (q.x, q.y)).collect();
    assert_eq!(v, [(0.0, 0.5), (4.0, 8.5), (8.0, 16.5), (12.0, 24.5)]);
    let d = b.downsample(5);
    let v: Vec<f32> = d.iter().map(|q| q.x).collect();
    assert_eq!(v, [0.0, 5.0, 10.0, 15.0]);
    // Factor larger than len keeps only the first point.
    let d = b.downsample(17);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0], Point2D::new(0.0, 0.5));
    let d = b.downsample(1000);
    assert_eq!(d.len(), 1);
    assert_eq!(d.capacity(), 16);
}

#[test]
fn downsample_empty_is_empty() {
    let b: PointRingBuffer<16> = RingBuffer::new();
    assert!(b.downsample(1).is_empty());
    assert!(b.downsample(3).is_empty());
}

#[test]
#[should_panic(expected = "divisor of zero")]
fn downsample_factor_zero_panics_when_non_empty() {
    let mut b: PointRingBuffer<16> = RingBuffer::new();
    b.push_point(p(0)).unwrap();
    let _ = b.downsample(0);
}

#[test]
fn downsample_factor_zero_on_empty_returns_empty() {
    // The modulo is only evaluated per element, so an empty buffer never panics.
    let b: PointRingBuffer<64> = RingBuffer::new();
    assert!(b.downsample(0).is_empty());
}

#[test]
fn downsample_after_wrap_is_storage_order() {
    let mut b: PointRingBuffer<4> = RingBuffer::new();
    for i in 0..6 {
        b.push_point(p(i)).unwrap();
    }
    // storage [4, 5, 2, 3]
    let v: Vec<f32> = b.downsample(2).iter().map(|q| q.x).collect();
    assert_eq!(v, [4.0, 2.0]);
    let v: Vec<f32> = b.downsample(3).iter().map(|q| q.x).collect();
    assert_eq!(v, [4.0, 3.0]);
}

#[test]
fn pointring_alias_matches_ring_buffer() {
    let mut a: PointRingBuffer<4> = PointRingBuffer::new();
    let mut b: RingBuffer<Point2D, 4> = RingBuffer::new();
    for i in 0..7 {
        a.push_point(p(i)).unwrap();
        b.push_point(p(i)).unwrap();
    }
    assert_eq!(xs(&a), xs(&b));
    assert_eq!(chrono_xs(&a), chrono_xs(&b));
}
