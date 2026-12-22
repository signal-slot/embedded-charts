//! Behaviour of `UnifiedStreamingBuffer` and `StreamingDataSource` that the
//! pins and eviction tests do not reach: in-place resets, bounds across config
//! changes and evictions, NaN points and the zero-capacity buffer.

#![cfg(feature = "animations")]

use embedded_charts::data::bounds::DataBounds;
use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;
use embedded_charts::error::{ChartError, DataError};

fn pt(x: f32, y: f32) -> Point2D {
    Point2D::new(x, y)
}

fn bounds(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> Option<DataBounds<f32, f32>> {
    Some(DataBounds {
        min_x,
        max_x,
        min_y,
        max_y,
    })
}

fn collect<const N: usize>(b: &UnifiedStreamingBuffer<N>) -> Vec<Point2D> {
    b.data().collect()
}

// ------------------------------------------------------- reset_with_config

/// A buffer with a full window, bounds and non-zero metrics.
fn used_buffer() -> UnifiedStreamingBuffer<4> {
    let mut b = UnifiedStreamingBuffer::new();
    for i in 0..6 {
        b.push(pt(i as f32, i as f32)).unwrap();
    }
    b
}

#[test]
fn buffer_reset_forgets_the_window_and_its_peak() {
    let mut b = used_buffer();
    b.reset_with_config(StreamingConfig::new());
    let fresh: UnifiedStreamingBuffer<4> = UnifiedStreamingBuffer::new();
    assert!(b.is_empty());
    assert_eq!(b.data().count(), 0);
    // Unlike `clear`, a reset also forgets the window's peak usage.
    assert_eq!(b.memory_stats(), fresh.memory_stats());
}

#[test]
fn buffer_reset_forgets_bounds() {
    let mut b = used_buffer();
    b.reset_with_config(StreamingConfig::new());
    assert_eq!(b.bounds(), None);
}

#[test]
fn buffer_reset_zeroes_counted_metrics() {
    let mut b = used_buffer();
    b.reset_with_config(StreamingConfig::new());
    assert_eq!(b.metrics().total_points, 0);
    assert_eq!(b.metrics().peak_memory_usage, 0);
}

#[test]
fn buffer_reset_installs_the_new_config() {
    let mut b = used_buffer();
    b.reset_with_config(
        StreamingConfig::new()
            .with_auto_scale(false)
            .with_memory_threshold(0.0),
    );
    assert!(!b.config().auto_scale);
    assert_eq!(b.config().memory_threshold, 0.0);
    // The new threshold is in force: one point fits, the next does not.
    assert_eq!(b.push(pt(1.0, 1.0)), Ok(()));
    assert_eq!(
        b.push(pt(2.0, 2.0)),
        Err(ChartError::DataError(DataError::BufferFull))
    );
    assert_eq!(b.bounds(), None);
}

// ------------------------------------------- source reset_with_config

#[test]
fn source_reset_takes_the_new_id() {
    let mut s: StreamingDataSource<4> = StreamingDataSource::new(1);
    s.reset_with_config(9, SourceConfig::new());
    assert_eq!(s.id(), 9);
}

#[test]
fn source_reset_reactivates_the_source() {
    for state in [
        SourceState::Paused,
        SourceState::Error,
        SourceState::Disabled,
    ] {
        let mut s: StreamingDataSource<4> = StreamingDataSource::new(1);
        s.set_state(state);
        s.reset_with_config(1, SourceConfig::new());
        assert_eq!(s.state(), SourceState::Active, "from {state:?}");
        assert_eq!(s.update(pt(1.0, 2.0)), Ok(()), "from {state:?}");
    }
}

#[test]
fn source_reset_installs_the_new_config() {
    let mut s: StreamingDataSource<4> = StreamingDataSource::new(1);
    s.reset_with_config(
        1,
        SourceConfig::new()
            .with_update_interval(20)
            .with_priority(9)
            .with_validate_data(false)
            .with_max_errors(2),
    );
    assert_eq!(s.config().update_interval, 20);
    assert_eq!(s.config().priority, 9);
    assert!(!s.config().validate_data);
    assert_eq!(s.config().max_errors, 2);
    // Validation is off now, so a non-finite point is taken.
    assert_eq!(s.update(pt(f32::INFINITY, 0.0)), Ok(()));
}

// ------------------------------------------------------------------ bounds

#[test]
fn config_copied_from_another_buffer_does_not_vouch_for_stale_bounds() {
    // `donor`'s config belongs to a buffer whose bounds are up to date.
    let mut donor: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::new();
    donor.push(pt(0.0, 0.0)).unwrap();

    // `b`'s bounds fall behind its window while auto-scaling is off.
    let mut b: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::new();
    b.push(pt(1.0, 1.0)).unwrap();
    b.update_config(StreamingConfig::new().with_auto_scale(false));
    b.push(pt(100.0, 100.0)).unwrap();

    b.update_config(*donor.config());
    b.push(pt(2.0, 2.0)).unwrap();
    assert_eq!(b.bounds(), bounds(1.0, 100.0, 1.0, 100.0));
}

#[test]
fn evicting_the_highest_point_lowers_max_y() {
    let mut b: UnifiedStreamingBuffer<3> = UnifiedStreamingBuffer::new();
    // The oldest point is on the max_y bound only: inside the x range.
    for p in [pt(5.0, 50.0), pt(0.0, 0.0), pt(10.0, 10.0)] {
        b.push(p).unwrap();
    }
    b.push(pt(6.0, 5.0)).unwrap();
    assert_eq!(b.bounds(), bounds(0.0, 10.0, 0.0, 10.0));
}

#[test]
fn nan_point_does_not_widen_bounds() {
    let mut b: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::new();
    b.push(pt(1.0, 1.0)).unwrap();
    // Each NaN point has one finite coordinate far outside the bounds.
    b.push(pt(f32::NAN, 500.0)).unwrap();
    b.push(pt(-500.0, f32::NAN)).unwrap();
    assert_eq!(b.len(), 3);
    assert_eq!(b.bounds(), bounds(1.0, 1.0, 1.0, 1.0));
}

// ----------------------------------------------------------- zero capacity

#[test]
fn zero_capacity_buffer_refuses_points() {
    let full = Err(ChartError::DataError(DataError::BufferFull));
    let mut b: UnifiedStreamingBuffer<0> = UnifiedStreamingBuffer::new();
    assert_eq!(b.push(pt(1.0, 1.0)), full);
    assert_eq!(b.push_with_timestamp(pt(1.0, 1.0), 1), full);
    assert_eq!(collect(&b), Vec::new());
    assert_eq!(b.metrics().total_points, 0);

    let mut s: StreamingDataSource<0> = StreamingDataSource::new(1);
    assert_eq!(s.update(pt(1.0, 1.0)), full);
}
