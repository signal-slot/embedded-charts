//! Tests for mutations of src/data/streaming.rs that no other test caught.
#![cfg(feature = "animations")]

use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;

#[test]
fn pipeline_config_builders_set_their_field() {
    let c = PipelineConfig::new()
        .with_sync_mode(SyncMode::Synchronized)
        .with_error_recovery(ErrorRecovery::StopOnError)
        .with_monitoring_enabled(false);
    assert_eq!(c.sync_mode, SyncMode::Synchronized);
    assert_eq!(c.error_recovery, ErrorRecovery::StopOnError);
    assert!(!c.monitoring_enabled);
}

#[test]
fn chart_instance_config_builders_set_their_field() {
    let c = ChartInstanceConfig::new()
        .with_priority(7)
        .with_animations_enabled(false)
        .with_memory_limit_bytes(123);
    assert_eq!(c.priority, 7);
    assert!(!c.animations_enabled);
    assert_eq!(c.memory_limit_bytes, 123);
}

#[test]
fn manager_config_global_update_rate_is_set() {
    let c = ManagerConfig::new().with_global_update_rate(61);
    assert_eq!(c.global_update_rate, 61);
}

#[test]
fn nan_memory_threshold_refuses_nothing() {
    let cfg = StreamingConfig::new().with_memory_threshold(f32::NAN);
    let mut b = UnifiedStreamingBuffer::<4>::with_config(cfg);
    for i in 0..6 {
        b.push(Point2D::new(i as f32, 0.0)).unwrap();
    }
    assert!(b.data().map(|p| p.x).eq([2.0, 3.0, 4.0, 5.0]));
}

#[test]
fn full_buffer_evicts_oldest_with_auto_prune_off() {
    let cfg = StreamingConfig::new().with_auto_prune(false);
    let mut b = UnifiedStreamingBuffer::<4>::with_config(cfg);
    for i in 0..6 {
        b.push(Point2D::new(i as f32, 0.0)).unwrap();
    }
    assert!(b.data().map(|p| p.x).eq([2.0, 3.0, 4.0, 5.0]));
}

#[test]
fn max_data_age_keeps_all_points_with_auto_prune_off() {
    let cfg = StreamingConfig::new()
        .with_auto_prune(false)
        .with_max_data_age(10);
    let mut b = UnifiedStreamingBuffer::<4>::with_config(cfg);
    b.push_with_timestamp(Point2D::new(0.0, 0.0), 0).unwrap();
    b.push_with_timestamp(Point2D::new(1.0, 0.0), 1_000)
        .unwrap();
    assert!(b.data().map(|p| p.x).eq([0.0, 1.0]));
}
