//! Exact-behaviour pins for `src/data/streaming.rs`.
//!
//! These tests record the current observable behaviour of
//! `UnifiedStreamingBuffer`, `StreamingDataPipeline`, `StreamingDataSource`
//! and `StreamingChartManager` (results, order, counters, errors) so that
//! later stack-use cuts in the module can be checked against them.
//!
//! The module is gated on the `animations` feature (see `src/data/mod.rs`).

#![cfg(feature = "animations")]

use embedded_charts::data::bounds::DataBounds;
use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;
use embedded_charts::error::{ChartError, DataError};

const BUFFER_FULL: ChartError = ChartError::DataError(DataError::BufferFull);
const INVALID: ChartError = ChartError::DataError(DataError::InvalidDataPoint);

fn pt(i: usize) -> Point2D {
    Point2D::new(i as f32, (i * 2) as f32 + 0.5)
}

fn collect<const N: usize>(b: &UnifiedStreamingBuffer<N>) -> Vec<Point2D> {
    b.data().collect()
}

fn bounds_of(v: &[Point2D]) -> DataBounds<f32, f32> {
    DataBounds {
        min_x: v.iter().map(|p| p.x).fold(f32::MAX, f32::min),
        max_x: v.iter().map(|p| p.x).fold(f32::MIN, f32::max),
        min_y: v.iter().map(|p| p.y).fold(f32::MAX, f32::min),
        max_y: v.iter().map(|p| p.y).fold(f32::MIN, f32::max),
    }
}

// ---------------------------------------------------------------- config

#[test]
fn streaming_config_default_values() {
    let c = StreamingConfig::default();
    assert_eq!(c.buffer_capacity, 100);
    assert_eq!(c.update_interval, 100);
    assert!(c.auto_prune);
    assert_eq!(c.max_data_age, 0);
    assert!(c.auto_scale);
    assert_eq!(c.memory_threshold, 80.0);
}

#[test]
fn metrics_default_is_zero() {
    let m = StreamingMetrics::default();
    assert_eq!(m.total_points, 0);
    assert_eq!(m.dropped_points, 0);
    assert_eq!(m.pruned_points, 0);
    assert_eq!(m.avg_latency_us, 0);
    assert_eq!(m.peak_memory_usage, 0);
    assert_eq!(m.current_update_rate, 0.0);
}

#[test]
fn buffer_new_state() {
    let b: UnifiedStreamingBuffer<64> = UnifiedStreamingBuffer::new();
    assert!(b.is_empty());
    assert_eq!(b.len(), 0);
    assert_eq!(b.capacity(), 64);
    assert!(b.bounds().is_none());
    assert_eq!(b.data().count(), 0);
    assert_eq!(b.config().buffer_capacity, 100);
    let s = b.memory_stats();
    assert_eq!(s.total_allocated, 64 * 8);
    assert_eq!(s.used, 0);
    assert_eq!(s.available, 64 * 8);
    assert_eq!(s.peak_usage, 0);
    let d: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::default();
    assert_eq!(d.capacity(), 8);
    assert!(d.is_empty());
}

#[test]
fn buffer_with_config_and_update_config() {
    let cfg = StreamingConfig {
        buffer_capacity: 7,
        update_interval: 33,
        auto_prune: false,
        max_data_age: 500,
        auto_scale: false,
        memory_threshold: 50.0,
    };
    let mut b: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::with_config(cfg);
    assert_eq!(b.config().buffer_capacity, 7);
    assert_eq!(b.config().update_interval, 33);
    assert!(!b.config().auto_prune);
    assert_eq!(b.config().max_data_age, 500);
    assert!(!b.config().auto_scale);
    assert_eq!(b.config().memory_threshold, 50.0);
    // capacity() is the const parameter, not the config field
    assert_eq!(b.capacity(), 8);
    b.update_config(StreamingConfig::default());
    assert_eq!(b.config().buffer_capacity, 100);
    assert!(b.config().auto_scale);
}

// ------------------------------------------------------------------ push

/// With the default 80 % threshold the buffer refuses the push that would
/// follow the first count whose utilization is above 80 %.
fn default_threshold_limit<const N: usize>(limit: usize) {
    let mut b: UnifiedStreamingBuffer<N> = UnifiedStreamingBuffer::new();
    for i in 0..limit {
        assert_eq!(b.push(pt(i)), Ok(()), "push {i} of N={N}");
    }
    assert_eq!(b.len(), limit);
    // Every further push is rejected and leaves state untouched.
    for i in limit..limit + 5 {
        assert_eq!(b.push(pt(i)), Err(BUFFER_FULL), "push {i} of N={N}");
    }
    assert_eq!(b.len(), limit);
    let expected: Vec<Point2D> = (0..limit).map(pt).collect();
    assert_eq!(collect(&b), expected);
    let m = b.metrics();
    assert_eq!(m.total_points, limit as u64);
    assert_eq!(m.dropped_points, 0);
    assert_eq!(m.pruned_points, 0);
    assert_eq!(m.avg_latency_us, 1000);
    assert_eq!(m.peak_memory_usage, limit * 8);
    assert_eq!(m.current_update_rate, 0.0);
    let s = b.memory_stats();
    assert_eq!(s.total_allocated, N * 8);
    assert_eq!(s.used, limit * 8);
    assert_eq!(s.available, (N - limit) * 8);
    assert_eq!(s.peak_usage, limit * 8);
    assert_eq!(b.bounds(), Some(bounds_of(&expected)));
}

#[test]
fn push_default_threshold_n8() {
    default_threshold_limit::<8>(7);
}

#[test]
fn push_default_threshold_n64() {
    default_threshold_limit::<64>(52);
}

#[test]
fn push_default_threshold_n256() {
    default_threshold_limit::<256>(205);
}

/// With the threshold at 100 % the window fills and then wraps, dropping the
/// oldest points (without counting them as dropped).
fn wrap_past_capacity<const N: usize>() {
    let cfg = StreamingConfig {
        memory_threshold: 100.0,
        ..Default::default()
    };
    let mut b: UnifiedStreamingBuffer<N> = UnifiedStreamingBuffer::with_config(cfg);
    let total = N + N / 2 + 3;
    for i in 0..total {
        assert_eq!(b.push(pt(i)), Ok(()));
        let len = (i + 1).min(N);
        assert_eq!(b.len(), len);
        let first = (i + 1) - len;
        let expected: Vec<Point2D> = (first..=i).map(pt).collect();
        assert_eq!(collect(&b), expected, "after push {i}, N={N}");
        assert_eq!(b.bounds(), Some(bounds_of(&expected)));
    }
    let m = b.metrics();
    assert_eq!(m.total_points, total as u64);
    assert_eq!(m.dropped_points, 0);
    assert_eq!(m.avg_latency_us, 1000);
    assert_eq!(m.peak_memory_usage, N * 8);
    let s = b.memory_stats();
    assert_eq!(s.used, N * 8);
    assert_eq!(s.available, 0);
    assert_eq!(s.peak_usage, N * 8);
    assert_eq!(b.len(), N);
    assert!(!b.is_empty());
}

#[test]
fn push_wraps_n8() {
    wrap_past_capacity::<8>();
}

#[test]
fn push_wraps_n64() {
    wrap_past_capacity::<64>();
}

#[test]
fn push_wraps_n256() {
    wrap_past_capacity::<256>();
}

#[test]
fn push_with_timestamp_does_not_change_results() {
    let mut a: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::new();
    let mut b: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::new();
    for i in 0..5 {
        a.push(pt(i)).unwrap();
        b.push_with_timestamp(pt(i), 10_000 + i as u32 * 7).unwrap();
    }
    assert_eq!(collect(&a), collect(&b));
    assert_eq!(a.metrics().total_points, b.metrics().total_points);
    assert_eq!(a.metrics().avg_latency_us, b.metrics().avg_latency_us);
    assert_eq!(a.bounds(), b.bounds());
    // A rejected timestamped push has the same error.
    let mut c: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::new();
    for i in 0..7 {
        c.push_with_timestamp(pt(i), 1).unwrap();
    }
    assert_eq!(c.push_with_timestamp(pt(7), 2), Err(BUFFER_FULL));
}

#[test]
fn max_data_age_with_auto_prune_keeps_all_points() {
    // Pruning is a placeholder: nothing is removed and no counter moves.
    let cfg = StreamingConfig {
        max_data_age: 10,
        auto_prune: true,
        ..Default::default()
    };
    let mut b: UnifiedStreamingBuffer<64> = UnifiedStreamingBuffer::with_config(cfg);
    for i in 0..20 {
        b.push_with_timestamp(pt(i), (i as u32) * 1000).unwrap();
    }
    assert_eq!(b.len(), 20);
    assert_eq!(b.metrics().pruned_points, 0);
    assert_eq!(collect(&b), (0..20).map(pt).collect::<Vec<_>>());
}

#[test]
fn bounds_follow_data_and_auto_scale_flag() {
    let mut b: UnifiedStreamingBuffer<64> = UnifiedStreamingBuffer::new();
    b.push(Point2D::new(3.0, -2.0)).unwrap();
    assert_eq!(
        b.bounds(),
        Some(DataBounds {
            min_x: 3.0,
            max_x: 3.0,
            min_y: -2.0,
            max_y: -2.0
        })
    );
    b.push(Point2D::new(-1.0, 8.0)).unwrap();
    b.push(Point2D::new(5.0, 0.0)).unwrap();
    assert_eq!(
        b.bounds(),
        Some(DataBounds {
            min_x: -1.0,
            max_x: 5.0,
            min_y: -2.0,
            max_y: 8.0
        })
    );

    let cfg = StreamingConfig {
        auto_scale: false,
        ..Default::default()
    };
    let mut n: UnifiedStreamingBuffer<64> = UnifiedStreamingBuffer::with_config(cfg);
    n.push(Point2D::new(1.0, 1.0)).unwrap();
    assert!(n.bounds().is_none());
    assert_eq!(n.len(), 1);
    // Enabling auto-scale later starts tracking at the next push.
    n.update_config(StreamingConfig::default());
    n.push(Point2D::new(4.0, 9.0)).unwrap();
    assert_eq!(
        n.bounds(),
        Some(DataBounds {
            min_x: 1.0,
            max_x: 4.0,
            min_y: 1.0,
            max_y: 9.0
        })
    );
}

#[test]
fn bounds_track_window_after_wrap() {
    let cfg = StreamingConfig {
        memory_threshold: 100.0,
        ..Default::default()
    };
    let mut b: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::with_config(cfg);
    // A large early point falls out of the window and out of the bounds.
    b.push(Point2D::new(1000.0, 1000.0)).unwrap();
    for i in 0..8 {
        b.push(pt(i)).unwrap();
    }
    assert_eq!(collect(&b), (0..8).map(pt).collect::<Vec<_>>());
    assert_eq!(b.bounds().unwrap().max_x, 7.0);
    assert_eq!(b.bounds().unwrap().max_y, 14.5);
}

#[test]
fn nan_and_infinite_points_pass_through_buffer() {
    let mut b: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::new();
    assert_eq!(b.push(Point2D::new(f32::INFINITY, 1.0)), Ok(()));
    assert_eq!(b.len(), 1);
}

#[test]
fn clear_resets_everything_but_peak_stats() {
    let mut b: UnifiedStreamingBuffer<64> = UnifiedStreamingBuffer::new();
    for i in 0..10 {
        b.push(pt(i)).unwrap();
    }
    b.clear();
    assert!(b.is_empty());
    assert_eq!(b.len(), 0);
    assert!(b.bounds().is_none());
    assert_eq!(b.data().count(), 0);
    let m = b.metrics();
    assert_eq!(m.total_points, 0);
    assert_eq!(m.avg_latency_us, 0);
    assert_eq!(m.peak_memory_usage, 0);
    let s = b.memory_stats();
    assert_eq!(s.used, 0);
    assert_eq!(s.available, 64 * 8);
    // The window's own peak survives a clear.
    assert_eq!(s.peak_usage, 10 * 8);
    // Re-fill works and restarts the order.
    b.push(pt(100)).unwrap();
    b.push(pt(101)).unwrap();
    assert_eq!(collect(&b), vec![pt(100), pt(101)]);
    assert_eq!(b.metrics().total_points, 2);
}

#[test]
fn threshold_change_takes_effect_immediately() {
    let mut b: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::new();
    for i in 0..7 {
        b.push(pt(i)).unwrap();
    }
    assert_eq!(b.push(pt(7)), Err(BUFFER_FULL));
    b.update_config(StreamingConfig {
        memory_threshold: 95.0,
        ..Default::default()
    });
    assert_eq!(b.push(pt(7)), Ok(()));
    assert_eq!(b.len(), 8);
    // Now 100 % > 95 %: rejected again.
    assert_eq!(b.push(pt(8)), Err(BUFFER_FULL));
    assert_eq!(collect(&b), (0..8).map(pt).collect::<Vec<_>>());
    // Threshold 0 rejects as soon as one point is stored.
    let mut z: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::with_config(StreamingConfig {
        memory_threshold: 0.0,
        ..Default::default()
    });
    assert_eq!(z.push(pt(0)), Ok(()));
    assert_eq!(z.push(pt(1)), Err(BUFFER_FULL));
    assert_eq!(z.len(), 1);
}

#[test]
fn single_slot_buffer() {
    let mut b: UnifiedStreamingBuffer<1> = UnifiedStreamingBuffer::new();
    assert_eq!(b.push(pt(0)), Ok(()));
    assert_eq!(b.push(pt(1)), Err(BUFFER_FULL));
    assert_eq!(collect(&b), vec![pt(0)]);
}

// -------------------------------------------------------------- pipeline

#[test]
fn pipeline_config_defaults() {
    let c = PipelineConfig::default();
    assert_eq!(c.max_sources, 8);
    assert_eq!(c.sync_mode, SyncMode::Independent);
    assert_eq!(c.error_recovery, ErrorRecovery::ContinueOnError);
    assert!(c.monitoring_enabled);
    let m = PipelineMetrics::default();
    assert_eq!(m.total_processed, 0);
    assert_eq!(m.sync_events, 0);
    assert_eq!(m.error_count, 0);
    assert_eq!(m.avg_pipeline_latency_us, 0);
    assert_eq!(m.throughput_pps, 0.0);
}

#[test]
fn pipeline_add_source_indices_and_limit() {
    let mut p: StreamingDataPipeline<Point2D, 8> = StreamingDataPipeline::new(30);
    assert_eq!(p.source_count(), 0);
    for i in 0..8 {
        assert_eq!(p.add_source(StreamingDataSource::new(i as u32)), Ok(i));
        assert_eq!(p.source_count(), i + 1);
    }
    assert_eq!(p.add_source(StreamingDataSource::new(99)), Err(BUFFER_FULL));
    assert_eq!(p.source_count(), 8);
}

#[test]
fn pipeline_max_sources_config_limits_and_vec_cap() {
    let cfg = PipelineConfig {
        max_sources: 2,
        ..Default::default()
    };
    let mut p: StreamingDataPipeline<Point2D, 64> = StreamingDataPipeline::with_config(60, cfg);
    assert_eq!(p.add_source(StreamingDataSource::new(1)), Ok(0));
    assert_eq!(p.add_source(StreamingDataSource::new(2)), Ok(1));
    assert_eq!(p.add_source(StreamingDataSource::new(3)), Err(BUFFER_FULL));
    assert_eq!(p.source_count(), 2);

    // max_sources above the internal capacity of 8 is still capped at 8.
    let cfg = PipelineConfig {
        max_sources: 100,
        ..Default::default()
    };
    let mut q: StreamingDataPipeline<Point2D, 8> = StreamingDataPipeline::with_config(60, cfg);
    for i in 0..8 {
        assert_eq!(q.add_source(StreamingDataSource::new(i)), Ok(i as usize));
    }
    assert_eq!(q.add_source(StreamingDataSource::new(8)), Err(BUFFER_FULL));

    // max_sources of 0 rejects the first source.
    let cfg = PipelineConfig {
        max_sources: 0,
        ..Default::default()
    };
    let mut z: StreamingDataPipeline<Point2D, 8> = StreamingDataPipeline::with_config(60, cfg);
    assert_eq!(z.add_source(StreamingDataSource::new(0)), Err(BUFFER_FULL));
    assert_eq!(z.source_count(), 0);
}

#[test]
fn pipeline_update_all_sync_and_recovery_modes() {
    let modes = [
        SyncMode::Independent,
        SyncMode::Synchronized,
        SyncMode::FastestMaster,
    ];
    let recoveries = [
        ErrorRecovery::StopOnError,
        ErrorRecovery::ContinueOnError,
        ErrorRecovery::RetryOnError,
    ];
    for &sync_mode in &modes {
        for &error_recovery in &recoveries {
            for monitoring_enabled in [true, false] {
                let cfg = PipelineConfig {
                    max_sources: 4,
                    sync_mode,
                    error_recovery,
                    monitoring_enabled,
                };
                let mut p: StreamingDataPipeline<Point2D, 8> =
                    StreamingDataPipeline::with_config(10, cfg);
                p.add_source(StreamingDataSource::new(1)).unwrap();
                for dt in [0u32, 1, 16, 1000, u32::MAX] {
                    // The animator never reports completion.
                    assert_eq!(p.update(dt), Ok(false));
                }
                assert_eq!(p.current_data().count(), 0);
                let m = p.metrics();
                assert_eq!(m.total_processed, 0);
                assert_eq!(m.sync_events, 0);
                assert_eq!(m.error_count, 0);
                assert_eq!(m.avg_pipeline_latency_us, 0);
                assert_eq!(m.throughput_pps, 0.0);
                assert_eq!(p.source_count(), 1);
            }
        }
    }
}

#[test]
fn pipeline_sources_are_independent_of_animation_data() {
    // Data pushed to a source is not visible through the pipeline output.
    let mut src: StreamingDataSource<8> = StreamingDataSource::new(5);
    src.update(pt(1)).unwrap();
    let mut p: StreamingDataPipeline<Point2D, 8> = StreamingDataPipeline::new(30);
    assert_eq!(p.add_source(src), Ok(0));
    assert_eq!(p.update(16), Ok(false));
    assert_eq!(p.current_data().count(), 0);
}

#[test]
fn pipeline_capacities() {
    let mut a: StreamingDataPipeline<Point2D, 64> = StreamingDataPipeline::new(1);
    let mut b: StreamingDataPipeline<Point2D, 256> = StreamingDataPipeline::new(1);
    assert_eq!(a.add_source(StreamingDataSource::new(0)), Ok(0));
    assert_eq!(b.add_source(StreamingDataSource::new(0)), Ok(0));
    assert_eq!(a.update(1), Ok(false));
    assert_eq!(b.update(1), Ok(false));
}

// ---------------------------------------------------------------- source

#[test]
fn source_config_defaults_and_construction() {
    let c = SourceConfig::default();
    assert_eq!(c.update_interval, 100);
    assert_eq!(c.priority, 1);
    assert!(c.validate_data);
    assert_eq!(c.max_errors, 5);

    let s: StreamingDataSource<8> = StreamingDataSource::new(42);
    assert_eq!(s.id(), 42);
    assert_eq!(s.state(), SourceState::Active);
    assert_eq!(s.config().update_interval, 100);
    assert_eq!(s.config().priority, 1);
    assert_eq!(s.data().count(), 0);
    assert_eq!(s.metrics().total_points, 0);

    let cfg = SourceConfig {
        update_interval: 20,
        priority: 9,
        validate_data: false,
        max_errors: 1,
    };
    let s: StreamingDataSource<8> = StreamingDataSource::with_config(7, cfg);
    assert_eq!(s.id(), 7);
    assert_eq!(s.state(), SourceState::Active);
    assert_eq!(s.config().update_interval, 20);
    assert_eq!(s.config().priority, 9);
    assert!(!s.config().validate_data);
    assert_eq!(s.config().max_errors, 1);
}

#[test]
fn source_state_transitions_gate_updates() {
    let mut s: StreamingDataSource<64> = StreamingDataSource::new(1);
    assert_eq!(s.update(pt(0)), Ok(()));
    for st in [
        SourceState::Paused,
        SourceState::Error,
        SourceState::Disabled,
    ] {
        s.set_state(st);
        assert_eq!(s.state(), st);
        assert_eq!(s.update(pt(1)), Err(INVALID));
        assert_eq!(s.data().count(), 1);
        assert_eq!(s.metrics().total_points, 1);
    }
    // Any state can go straight back to Active.
    s.set_state(SourceState::Active);
    assert_eq!(s.update(pt(2)), Ok(()));
    assert_eq!(s.data().collect::<Vec<_>>(), vec![pt(0), pt(2)]);
    assert_eq!(s.metrics().total_points, 2);
}

#[test]
fn source_validation_rejects_non_finite() {
    let mut s: StreamingDataSource<64> = StreamingDataSource::new(1);
    for bad in [
        Point2D::new(f32::NAN, 0.0),
        Point2D::new(0.0, f32::NAN),
        Point2D::new(f32::INFINITY, 0.0),
        Point2D::new(0.0, f32::NEG_INFINITY),
    ] {
        assert_eq!(s.update(bad), Err(INVALID));
    }
    assert_eq!(s.data().count(), 0);
    assert_eq!(s.metrics().total_points, 0);
    assert_eq!(s.update(Point2D::new(f32::MAX, f32::MIN)), Ok(()));
    assert_eq!(s.data().count(), 1);

    let cfg = SourceConfig {
        validate_data: false,
        ..Default::default()
    };
    let mut u: StreamingDataSource<64> = StreamingDataSource::with_config(2, cfg);
    assert_eq!(u.update(Point2D::new(f32::INFINITY, 0.0)), Ok(()));
    assert_eq!(u.data().count(), 1);
}

fn source_limit<const N: usize>(limit: usize) {
    let mut s: StreamingDataSource<N> = StreamingDataSource::new(3);
    for i in 0..limit {
        assert_eq!(s.update(pt(i)), Ok(()));
    }
    for i in limit..limit + 3 {
        assert_eq!(s.update(pt(i)), Err(BUFFER_FULL));
    }
    assert_eq!(
        s.data().collect::<Vec<_>>(),
        (0..limit).map(pt).collect::<Vec<_>>()
    );
    assert_eq!(s.metrics().total_points, limit as u64);
    assert_eq!(s.metrics().peak_memory_usage, limit * 8);
    assert_eq!(s.metrics().avg_latency_us, 1000);
}

#[test]
fn source_buffer_limits() {
    source_limit::<8>(7);
    source_limit::<64>(52);
    source_limit::<256>(205);
}

// --------------------------------------------------------------- manager

#[test]
fn manager_config_defaults() {
    let c = ManagerConfig::default();
    assert_eq!(c.global_update_rate, 30);
    assert!(c.enable_sync);
    assert_eq!(c.memory_strategy, MemoryStrategy::Balanced);
    assert_eq!(c.monitoring_level, MonitoringLevel::Basic);
    let i = ChartInstanceConfig::default();
    assert_eq!(i.priority, 1);
    assert!(i.animations_enabled);
    assert_eq!(i.memory_limit_bytes, 4096);
    let m = ManagerMetrics::default();
    assert_eq!(m.total_charts, 0);
    assert_eq!(m.active_charts, 0);
    assert_eq!(m.total_updates, 0);
    assert_eq!(m.avg_update_latency_us, 0);
    assert_eq!(m.total_memory_usage, 0);
    let s = SyncState::default();
    assert_eq!(s.last_sync_time, 0);
    assert_eq!(s.pending_sync_count, 0);
    assert_eq!(s.sync_drift_us, 0);
}

#[test]
fn manager_add_chart_ids_limit_and_counts() {
    let mut m: StreamingChartManager<5> = StreamingChartManager::new();
    assert_eq!(m.active_chart_count(), 0);
    let types = [
        ChartType::Line,
        ChartType::Bar,
        ChartType::Scatter,
        ChartType::Gauge,
        ChartType::Custom,
    ];
    for (i, t) in types.iter().enumerate() {
        let id = m
            .add_chart(*t, 100 + i as u32, ChartInstanceConfig::default())
            .unwrap();
        assert_eq!(id, i as u32);
        assert_eq!(m.active_chart_count(), i + 1);
        assert_eq!(m.metrics().total_charts, i as u32 + 1);
        assert_eq!(m.metrics().active_charts, i as u32 + 1);
    }
    assert_eq!(
        m.add_chart(ChartType::Line, 0, ChartInstanceConfig::default()),
        Err(BUFFER_FULL)
    );
    assert_eq!(m.active_chart_count(), 5);
    assert_eq!(m.metrics().total_charts, 5);
    // Failed adds leave the other metrics alone.
    assert_eq!(m.metrics().total_updates, 0);
    assert_eq!(m.metrics().total_memory_usage, 0);
}

#[test]
fn manager_zero_capacity_and_large_capacity() {
    let mut z: StreamingChartManager<0> = StreamingChartManager::default();
    assert_eq!(
        z.add_chart(ChartType::Line, 0, ChartInstanceConfig::default()),
        Err(BUFFER_FULL)
    );
    assert_eq!(z.active_chart_count(), 0);
    assert_eq!(z.update(1), Ok(()));

    let mut m: StreamingChartManager<64> = StreamingChartManager::new();
    for i in 0..64u32 {
        let cfg = ChartInstanceConfig {
            priority: (i % 256) as u8,
            animations_enabled: i % 2 == 0,
            memory_limit_bytes: 100 * i as usize,
        };
        assert_eq!(m.add_chart(ChartType::Bar, i, cfg), Ok(i));
    }
    assert_eq!(m.active_chart_count(), 64);
    assert_eq!(
        m.add_chart(ChartType::Bar, 0, ChartInstanceConfig::default()),
        Err(BUFFER_FULL)
    );
}

#[test]
fn manager_update_metrics_and_sync_state() {
    let mut m: StreamingChartManager<4> = StreamingChartManager::new();
    m.add_chart(ChartType::Line, 1, ChartInstanceConfig::default())
        .unwrap();
    for n in 0..10u64 {
        assert_eq!(m.update(16), Ok(()));
        assert_eq!(m.metrics().total_updates, n + 1);
        // last_sync_time is the update counter before this update.
        assert_eq!(m.sync_state().last_sync_time, n as u32);
        assert_eq!(m.metrics().avg_update_latency_us, 1000);
    }
    assert_eq!(m.sync_state().pending_sync_count, 0);
    assert_eq!(m.sync_state().sync_drift_us, 0);
    assert_eq!(m.metrics().total_charts, 1);
    assert_eq!(m.metrics().active_charts, 1);
    assert_eq!(m.metrics().total_memory_usage, 0);
}

#[test]
fn manager_sync_and_monitoring_flags() {
    let mk = |enable_sync, monitoring_level| ManagerConfig {
        global_update_rate: 60,
        enable_sync,
        memory_strategy: MemoryStrategy::Conservative,
        monitoring_level,
    };
    for level in [
        MonitoringLevel::None,
        MonitoringLevel::Basic,
        MonitoringLevel::Detailed,
    ] {
        for sync in [true, false] {
            let mut m: StreamingChartManager<2> =
                StreamingChartManager::with_config(mk(sync, level));
            for _ in 0..4 {
                m.update(0).unwrap();
            }
            assert_eq!(m.metrics().total_updates, 4);
            assert_eq!(m.sync_state().last_sync_time, if sync { 3 } else { 0 });
            let lat = if level == MonitoringLevel::None {
                0
            } else {
                1000
            };
            assert_eq!(m.metrics().avg_update_latency_us, lat);
        }
    }
    for strat in [
        MemoryStrategy::Conservative,
        MemoryStrategy::Balanced,
        MemoryStrategy::Performance,
    ] {
        let cfg = ManagerConfig {
            memory_strategy: strat,
            ..Default::default()
        };
        let mut m: StreamingChartManager<2> = StreamingChartManager::with_config(cfg);
        assert_eq!(
            m.add_chart(ChartType::Gauge, 0, ChartInstanceConfig::default()),
            Ok(0)
        );
    }
}
