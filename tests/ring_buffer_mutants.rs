//! Gaps found by mutation testing of `src/data/ring_buffer.rs`: the error of a
//! zero-capacity buffer, the peak and overflow counters, a replaced event
//! handler and the search order of `find`.
//!
//! Only `f32` points are involved, so this runs unchanged under every math
//! backend.

use std::cell::Cell;

use embedded_charts::data::{
    OverflowMode, Point2D, PointRingBuffer, RingBufferConfig, RingBufferEvent,
};
use embedded_charts::error::{ChartError, DataError};

const MODES: [OverflowMode; 3] = [
    OverflowMode::Overwrite,
    OverflowMode::Reject,
    OverflowMode::Callback,
];

fn ring<const N: usize>(mode: OverflowMode) -> PointRingBuffer<N> {
    PointRingBuffer::with_config(RingBufferConfig::new().with_overflow_mode(mode))
}

fn point(i: u16) -> Point2D {
    Point2D::new(f32::from(i), f32::from(i))
}

/// Capacity 0 has no room for any value, so every mode refuses it with the same
/// error as a full buffer in `Reject` mode.
#[test]
fn a_capacity_0_buffer_reports_buffer_full() {
    for mode in MODES {
        let mut buffer = ring::<0>(mode);
        for result in [buffer.push(point(1)), buffer.push_point(point(2))] {
            assert!(
                matches!(result, Err(ChartError::DataError(DataError::BufferFull))),
                "{mode:?}: {result:?}"
            );
        }
    }
}

#[test]
fn peak_usage_stays_when_the_buffer_shrinks() {
    let mut buffer = ring::<4>(OverflowMode::Overwrite);
    for i in 0..3 {
        buffer.push(point(i)).unwrap();
    }

    buffer.pop();
    buffer.pop();
    buffer.push(point(3)).unwrap();
    assert_eq!(buffer.stats().peak_usage, 3, "after pop");

    buffer.clear();
    buffer.push(point(4)).unwrap();
    assert_eq!(buffer.stats().peak_usage, 3, "after clear");
}

#[test]
fn reset_stats_restarts_the_overflow_count() {
    for mode in [OverflowMode::Overwrite, OverflowMode::Callback] {
        let mut buffer = ring::<2>(mode);
        for i in 0..5 {
            buffer.push(point(i)).unwrap();
        }
        assert_eq!(buffer.stats().overflow_count, 3, "{mode:?}");

        buffer.reset_stats();
        assert_eq!(buffer.stats().overflow_count, 0, "{mode:?}");

        buffer.push(point(5)).unwrap();
        assert_eq!(buffer.stats().overflow_count, 1, "{mode:?}");
    }
}

thread_local! {
    static FIRST_HANDLER_CALLS: Cell<usize> = const { Cell::new(0) };
    static SECOND_HANDLER_CALLS: Cell<usize> = const { Cell::new(0) };
}

fn first_handler(_: RingBufferEvent) {
    FIRST_HANDLER_CALLS.set(FIRST_HANDLER_CALLS.get() + 1);
}

fn second_handler(_: RingBufferEvent) {
    SECOND_HANDLER_CALLS.set(SECOND_HANDLER_CALLS.get() + 1);
}

#[test]
fn a_new_event_handler_replaces_the_old_one() {
    let config = RingBufferConfig::new().with_enable_events(true);
    let mut buffer = PointRingBuffer::<4>::with_config(config);

    buffer.set_event_handler(first_handler);
    buffer.push(point(0)).unwrap(); // DataAdded
    buffer.set_event_handler(second_handler);
    buffer.push(point(1)).unwrap(); // DataAdded

    assert_eq!(FIRST_HANDLER_CALLS.get(), 1);
    assert_eq!(SECOND_HANDLER_CALLS.get(), 1);
}

/// `find` is documented to search in storage order, so after a wrap-around it
/// can return a newer value although an older one matches too.
#[test]
fn find_returns_the_first_match_in_storage_order() {
    let mut buffer = ring::<3>(OverflowMode::Overwrite);
    for i in 0..4 {
        buffer.push(point(i)).unwrap();
    }

    // Stored as 3, 1, 2; in time order 1, 2, 3.
    assert_eq!(buffer.find(|p| p.x >= 2.0), Some(&point(3)));
}
