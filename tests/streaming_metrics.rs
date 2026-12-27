//! The streaming metrics report counted values only: evicted and refused
//! points, processed points, and no latency (there is no microsecond clock).
//!
//! The module is gated on the `animations` feature (see `src/data/mod.rs`).

#![cfg(feature = "animations")]

use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;
use embedded_charts::error::{ChartError, DataError};

const BUFFER_FULL: ChartError = ChartError::DataError(DataError::BufferFull);
const INVALID: ChartError = ChartError::DataError(DataError::InvalidDataPoint);

fn pt(i: usize) -> Point2D {
    Point2D::new(i as f32, i as f32)
}

// ------------------------------------------------------------ dropped_points

#[test]
fn each_eviction_counts_as_one_dropped_point() {
    let mut b: UnifiedStreamingBuffer<4> = UnifiedStreamingBuffer::new();
    for i in 0..4 {
        b.push(pt(i)).unwrap();
        assert_eq!(b.metrics().dropped_points, 0, "push {i}");
    }
    for i in 4..11 {
        b.push_with_timestamp(pt(i), 1).unwrap();
        assert_eq!(b.metrics().dropped_points, i as u64 - 3, "push {i}");
    }
    assert_eq!(b.metrics().total_points, 11);
}

#[test]
fn each_refusal_by_the_threshold_counts_as_one_dropped_point() {
    let config = StreamingConfig::new().with_memory_threshold(0.0);
    let mut b: UnifiedStreamingBuffer<4> = UnifiedStreamingBuffer::with_config(config);
    b.push(pt(0)).unwrap();
    assert_eq!(b.push(pt(1)), Err(BUFFER_FULL));
    assert_eq!(b.push_with_timestamp(pt(2), 1), Err(BUFFER_FULL));
    assert_eq!(b.metrics().dropped_points, 2);
    assert_eq!(b.metrics().total_points, 1);
}

#[test]
fn each_refusal_by_a_zero_capacity_counts_as_one_dropped_point() {
    let mut b: UnifiedStreamingBuffer<0> = UnifiedStreamingBuffer::new();
    assert_eq!(b.push(pt(0)), Err(BUFFER_FULL));
    assert_eq!(b.push_with_timestamp(pt(1), 1), Err(BUFFER_FULL));
    assert_eq!(b.metrics().dropped_points, 2);
    assert_eq!(b.metrics().total_points, 0);

    let mut s: StreamingDataSource<0> = StreamingDataSource::new(1);
    assert_eq!(s.update(pt(0)), Err(BUFFER_FULL));
    assert_eq!(s.metrics().dropped_points, 1);
}

#[test]
fn points_rejected_by_a_source_are_not_dropped_points() {
    let mut s: StreamingDataSource<4> = StreamingDataSource::new(1);
    assert_eq!(s.update(Point2D::new(f32::NAN, 0.0)), Err(INVALID));
    s.set_state(SourceState::Paused);
    assert_eq!(s.update(pt(0)), Err(INVALID));
    assert_eq!(s.metrics().dropped_points, 0);
}

#[test]
fn clear_and_reset_do_not_count_the_removed_points() {
    let mut b: UnifiedStreamingBuffer<4> = UnifiedStreamingBuffer::new();
    for i in 0..6 {
        b.push(pt(i)).unwrap();
    }
    b.clear();
    assert_eq!(b.metrics().dropped_points, 0);
    for i in 0..6 {
        b.push(pt(i)).unwrap();
    }
    assert_eq!(b.metrics().dropped_points, 2);
    b.reset_with_config(StreamingConfig::new());
    assert_eq!(b.metrics().dropped_points, 0);
}

// ----------------------------------------------------------- total_processed

#[test]
fn total_processed_sums_the_sources_as_of_the_last_update() {
    let mut p: StreamingDataPipeline<Point2D, 4> = StreamingDataPipeline::new(30);
    let mut early: StreamingDataSource<4> = StreamingDataSource::new(1);
    early.update(pt(0)).unwrap();
    p.add_source(early).unwrap();
    p.add_source_with(2, SourceConfig::new()).unwrap();
    // Six accepted points (two evicted again) and one rejected.
    for i in 0..6 {
        p.source_mut(1).unwrap().update(pt(i)).unwrap();
    }
    assert!(p
        .source_mut(1)
        .unwrap()
        .update(Point2D::new(f32::NAN, 0.0))
        .is_err());
    assert_eq!(p.metrics().total_processed, 0);
    p.update(16).unwrap();
    assert_eq!(p.metrics().total_processed, 7);
    // Counted once, however often the pipeline is updated.
    p.update(16).unwrap();
    assert_eq!(p.metrics().total_processed, 7);
    p.source_mut(0).unwrap().update(pt(1)).unwrap();
    assert_eq!(p.metrics().total_processed, 7);
    p.update(16).unwrap();
    assert_eq!(p.metrics().total_processed, 8);
    // It falls when a source is reset.
    p.source_mut(1)
        .unwrap()
        .reset_with_config(2, SourceConfig::new());
    p.update(16).unwrap();
    assert_eq!(p.metrics().total_processed, 2);
}

#[test]
fn total_processed_stays_zero_without_monitoring() {
    let config = PipelineConfig::new().with_monitoring_enabled(false);
    let mut p: StreamingDataPipeline<Point2D, 4> = StreamingDataPipeline::with_config(30, config);
    p.add_source_with(1, SourceConfig::new()).unwrap();
    p.source_mut(0).unwrap().update(pt(0)).unwrap();
    p.update(16).unwrap();
    assert_eq!(p.metrics().total_processed, 0);
}

// ------------------------------------------------------------------- latency

#[test]
fn all_latencies_stay_zero_after_updates() {
    let mut b: UnifiedStreamingBuffer<4> = UnifiedStreamingBuffer::new();
    let mut p: StreamingDataPipeline<Point2D, 4> = StreamingDataPipeline::new(30);
    p.add_source_with(1, SourceConfig::new()).unwrap();
    for i in 0..10 {
        b.push(pt(i)).unwrap();
        p.source_mut(0).unwrap().update(pt(i)).unwrap();
        p.update(16).unwrap();
        assert_eq!(b.metrics().avg_latency_us, 0, "push {i}");
        assert_eq!(p.source_mut(0).unwrap().metrics().avg_latency_us, 0);
        assert_eq!(p.metrics().avg_pipeline_latency_us, 0, "update {i}");
    }
    for level in [
        MonitoringLevel::None,
        MonitoringLevel::Basic,
        MonitoringLevel::Detailed,
    ] {
        let config = ManagerConfig::new().with_monitoring_level(level);
        let mut m: StreamingChartManager<2> = StreamingChartManager::with_config(config);
        for i in 0..10 {
            m.update(16).unwrap();
            assert_eq!(m.metrics().avg_update_latency_us, 0, "{level:?} {i}");
        }
    }
}
