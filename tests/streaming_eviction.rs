//! A full default streaming buffer drops its oldest point; a lower
//! `memory_threshold` set by the caller still refuses points.

#![cfg(feature = "animations")]

use embedded_charts::data::bounds::calculate_bounds;
use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;
use embedded_charts::error::{ChartError, DataError};

const BUFFER_FULL: ChartError = ChartError::DataError(DataError::BufferFull);

/// Rises and falls, so evicted points often lie on a bound.
fn pt(i: usize) -> Point2D {
    Point2D::new(i as f32, ((i * 37) % 101) as f32 - 50.0)
}

/// The newest `n` of the first `pushed` points, oldest first.
fn newest(pushed: usize, n: usize) -> Vec<Point2D> {
    (pushed.saturating_sub(n)..pushed).map(pt).collect()
}

fn buffer_keeps_newest<const N: usize>(mut b: UnifiedStreamingBuffer<N>) {
    for i in 0..3 * N + 3 {
        // Alternate between the two push methods.
        let result = if i % 2 == 0 {
            b.push(pt(i))
        } else {
            b.push_with_timestamp(pt(i), i as u32 * 10)
        };
        assert_eq!(result, Ok(()), "push {i} of N={N}");
        let window = newest(i + 1, N);
        assert_eq!(b.data().collect::<Vec<_>>(), window, "push {i} of N={N}");
        assert_eq!(
            b.bounds(),
            Some(calculate_bounds(window.iter().copied()).unwrap()),
            "push {i} of N={N}"
        );
    }
    assert_eq!(b.len(), N);
    assert_eq!(b.metrics().total_points, 3 * N as u64 + 3);
}

#[test]
fn default_buffer_evicts_oldest() {
    buffer_keeps_newest::<8>(UnifiedStreamingBuffer::new());
    buffer_keeps_newest::<64>(UnifiedStreamingBuffer::default());
    buffer_keeps_newest::<256>(UnifiedStreamingBuffer::with_config(StreamingConfig::new()));
}

fn source_keeps_newest<const N: usize>() {
    let mut s: StreamingDataSource<N> = StreamingDataSource::new(1);
    for i in 0..3 * N + 3 {
        assert_eq!(s.update(pt(i)), Ok(()), "update {i} of N={N}");
        assert_eq!(s.data().collect::<Vec<_>>(), newest(i + 1, N));
    }
    assert_eq!(s.metrics().total_points, 3 * N as u64 + 3);
}

#[test]
fn default_source_evicts_oldest() {
    source_keeps_newest::<8>();
    source_keeps_newest::<64>();
    source_keeps_newest::<256>();
}

/// `accepted` is the first count whose utilization is above `threshold`.
fn explicit_threshold_refuses<const N: usize>(threshold: f32, accepted: usize) {
    let config = StreamingConfig::new().with_memory_threshold(threshold);
    let mut b: UnifiedStreamingBuffer<N> = UnifiedStreamingBuffer::with_config(config);
    for i in 0..accepted {
        assert_eq!(b.push(pt(i)), Ok(()), "push {i} of N={N} at {threshold}");
    }
    for i in accepted..accepted + N {
        assert_eq!(b.push(pt(i)), Err(BUFFER_FULL), "push {i} of N={N}");
        assert_eq!(b.push_with_timestamp(pt(i), 1), Err(BUFFER_FULL));
    }
    let window = newest(accepted, N);
    assert_eq!(b.data().collect::<Vec<_>>(), window);
    assert_eq!(
        b.bounds(),
        Some(calculate_bounds(window.iter().copied()).unwrap())
    );
    assert_eq!(b.metrics().total_points, accepted as u64);
}

#[test]
fn explicit_threshold_50_still_refuses() {
    explicit_threshold_refuses::<8>(50.0, 5);
    explicit_threshold_refuses::<64>(50.0, 33);
    explicit_threshold_refuses::<256>(50.0, 129);
}

#[test]
fn explicit_threshold_80_still_refuses() {
    explicit_threshold_refuses::<8>(80.0, 7);
    explicit_threshold_refuses::<64>(80.0, 52);
    explicit_threshold_refuses::<256>(80.0, 205);
}
