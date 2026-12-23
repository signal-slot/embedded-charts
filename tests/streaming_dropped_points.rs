//! `StreamingMetrics::dropped_points` counts every point lost to the buffer
//! limit, at most one per push: a refused push and an overwritten point.

#![cfg(feature = "animations")]

use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;
use embedded_charts::error::{ChartError, DataError};

const BUFFER_FULL: ChartError = ChartError::DataError(DataError::BufferFull);

fn pt(i: usize) -> Point2D {
    Point2D::new(i as f32, i as f32)
}

fn config(threshold: f32) -> StreamingConfig {
    StreamingConfig::new().with_memory_threshold(threshold)
}

/// Six pushes into a four-slot buffer; returns how many were accepted.
fn push_six(buffer: &mut UnifiedStreamingBuffer<4>) -> usize {
    (0..6).filter(|&i| buffer.push(pt(i)).is_ok()).count()
}

#[test]
fn refused_pushes_are_counted() {
    let mut b: UnifiedStreamingBuffer<4> = UnifiedStreamingBuffer::with_config(config(80.0));
    assert_eq!(push_six(&mut b), 4);
    assert_eq!(b.metrics().total_points, 4);
    assert_eq!(b.metrics().dropped_points, 2);
}

#[test]
fn overwritten_points_are_counted() {
    let mut b: UnifiedStreamingBuffer<4> = UnifiedStreamingBuffer::with_config(config(100.0));
    assert_eq!(push_six(&mut b), 6);
    assert_eq!(b.metrics().total_points, 6);
    assert_eq!(b.metrics().dropped_points, 2);
}

#[test]
fn overwritten_points_are_counted_without_auto_scale() {
    let cfg = config(100.0).with_auto_scale(false);
    let mut b: UnifiedStreamingBuffer<4> = UnifiedStreamingBuffer::with_config(cfg);
    assert_eq!(push_six(&mut b), 6);
    assert_eq!(b.metrics().dropped_points, 2);
}

#[test]
fn push_into_zero_capacity_buffer_is_counted() {
    let mut b: UnifiedStreamingBuffer<0> = UnifiedStreamingBuffer::with_config(config(100.0));
    assert_eq!(b.push(pt(0)), Err(BUFFER_FULL));
    assert_eq!(b.metrics().total_points, 0);
    assert_eq!(b.metrics().dropped_points, 1);
}

#[test]
fn clear_and_reset_restart_the_count() {
    let mut b: UnifiedStreamingBuffer<4> = UnifiedStreamingBuffer::with_config(config(80.0));
    push_six(&mut b);
    assert_eq!(b.metrics().dropped_points, 2);
    b.clear();
    assert_eq!(b.metrics().dropped_points, 0);
    push_six(&mut b);
    assert_eq!(b.metrics().dropped_points, 2);
    b.reset_with_config(config(100.0));
    assert_eq!(b.metrics().dropped_points, 0);
    push_six(&mut b);
    assert_eq!(b.metrics().dropped_points, 2);
}

#[test]
fn source_counts_a_full_buffer_but_not_rejected_input() {
    let mut s: StreamingDataSource<1> = StreamingDataSource::new(1);
    assert_eq!(s.update(pt(0)), Ok(()));
    let _ = s.update(pt(1));
    assert_eq!(s.metrics().dropped_points, 1);

    // Input the source rejects itself never reaches the buffer.
    assert!(s.update(Point2D::new(f32::NAN, 0.0)).is_err());
    s.set_state(SourceState::Paused);
    assert!(s.update(pt(2)).is_err());
    assert_eq!(s.metrics().dropped_points, 1);
}
