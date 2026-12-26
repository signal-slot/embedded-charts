//! No-alloc link guard (issue #50): streaming data.
//!
//! Reaches the public paths of `data::streaming`: `UnifiedStreamingBuffer`
//! (wrapping past its capacity, bounds, statistics, reconfiguration),
//! `StreamingDataSource` (including a rejected point and an in-place reset),
//! `StreamingDataPipeline` in every `SyncMode` and `StreamingChartManager`.
//! The pipeline holds 8 sources inline and the targets have 64 KiB of RAM, so
//! the capacity is 16.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use core::hint::black_box;

use embedded_charts::data::point::Point2D;
use embedded_charts::data::streaming::{
    ChartInstanceConfig, ChartType, ManagerConfig, MonitoringLevel, PipelineConfig, SourceConfig,
    SourceState, StreamingChartManager, StreamingConfig, StreamingDataPipeline,
    StreamingDataSource, SyncMode, UnifiedStreamingBuffer,
};

const N: usize = 16;

fn fold(sum: &mut u32, value: u32) {
    *sum = sum.rotate_left(5).wrapping_add(value);
}

fn fold_point(sum: &mut u32, p: Point2D) {
    fold(sum, p.x.to_bits());
    fold(sum, p.y.to_bits());
}

fn point(i: u8) -> Point2D {
    Point2D::new(
        black_box(f32::from(i)),
        black_box(f32::from(i % 7)) * black_box(1.5),
    )
}

fn fold_buffer(sum: &mut u32, buffer: &UnifiedStreamingBuffer<N>) {
    for p in buffer.data() {
        fold_point(sum, p);
    }
    if let Some(b) = buffer.bounds() {
        fold(sum, b.min_x.to_bits());
        fold(sum, b.max_x.to_bits());
        fold(sum, b.min_y.to_bits());
        fold(sum, b.max_y.to_bits());
    }
    let stats = buffer.memory_stats();
    fold(sum, stats.used as u32);
    fold(sum, stats.utilization_percent().to_bits());
    let metrics = buffer.metrics();
    fold(sum, metrics.total_points as u32);
    fold(sum, metrics.dropped_points as u32);
    fold(sum, metrics.peak_memory_usage as u32);
    fold(sum, metrics.avg_latency_us);
    fold(sum, buffer.len() as u32);
}

fn buffer(sum: &mut u32) {
    let config = StreamingConfig::new()
        .with_buffer_capacity(black_box(N))
        .with_max_data_age(black_box(1000));
    let mut buffer: UnifiedStreamingBuffer<N> = UnifiedStreamingBuffer::with_config(config);

    fold(sum, u32::from(buffer.push(point(black_box(1))).is_ok()));
    // Past the capacity, so the oldest points are overwritten.
    for i in 0..black_box(24u8) {
        let pushed = buffer.push_with_timestamp(point(i), black_box(u32::from(i) * 10));
        fold(sum, u32::from(pushed.is_ok()));
    }
    fold_buffer(sum, &buffer);

    // A threshold below the current fill level refuses the next push.
    buffer.update_config(
        StreamingConfig::new()
            .with_auto_scale(black_box(false))
            .with_memory_threshold(black_box(50.0)),
    );
    fold(sum, u32::from(buffer.push(point(black_box(3))).is_err()));
    fold_buffer(sum, &buffer);

    buffer.clear();
    fold_buffer(sum, &buffer);
    fold(sum, u32::from(buffer.is_empty()));
}

fn fold_source(sum: &mut u32, source: &StreamingDataSource<N>) {
    for p in source.data() {
        fold_point(sum, p);
    }
    fold(sum, source.id());
    fold(sum, u32::from(source.state() == SourceState::Active));
    fold(sum, source.metrics().total_points as u32);
}

fn source(sum: &mut u32) {
    let mut source: StreamingDataSource<N> = StreamingDataSource::new(black_box(1));
    for i in 0..black_box(6u8) {
        fold(sum, u32::from(source.update(point(i)).is_ok()));
    }
    let nan = Point2D::new(black_box(f32::NAN), black_box(1.0));
    fold(sum, u32::from(source.update(nan).is_err()));
    fold_source(sum, &source);

    source.set_state(black_box(SourceState::Paused));
    fold(sum, u32::from(source.update(point(2)).is_err()));
    fold_source(sum, &source);

    source.reset_with_config(
        black_box(2),
        SourceConfig::new()
            .with_priority(black_box(3))
            .with_validate_data(black_box(false)),
    );
    fold(sum, u32::from(source.update(point(4)).is_ok()));
    fold_source(sum, &source);
}

fn pipeline(sum: &mut u32) {
    for mode in [
        SyncMode::Independent,
        SyncMode::Synchronized,
        SyncMode::FastestMaster,
    ] {
        let config = PipelineConfig::new()
            .with_sync_mode(black_box(mode))
            .with_max_sources(black_box(2));
        let mut pipeline: StreamingDataPipeline<Point2D, N> =
            StreamingDataPipeline::with_config(black_box(30), config);

        let added = pipeline.add_source(StreamingDataSource::new(black_box(10)));
        fold(sum, added.unwrap_or(usize::MAX) as u32);
        let added = pipeline.add_source_with(black_box(11), SourceConfig::new());
        fold(sum, added.unwrap_or(usize::MAX) as u32);
        // Full at `max_sources`.
        let added = pipeline.add_source_with(black_box(12), SourceConfig::new());
        fold(sum, u32::from(added.is_err()));

        for index in 0..black_box(2usize) {
            if let Some(source) = pipeline.source_mut(index) {
                fold(sum, u32::from(source.update(point(5)).is_ok()));
                fold_source(sum, source);
            }
        }

        fold(
            sum,
            u32::from(pipeline.update(black_box(16)).unwrap_or(false)),
        );
        for p in pipeline.current_data() {
            fold_point(sum, p);
        }
        let metrics = pipeline.metrics();
        fold(sum, metrics.total_processed as u32);
        fold(sum, metrics.error_count as u32);
        fold(sum, metrics.avg_pipeline_latency_us);
        fold(sum, pipeline.source_count() as u32);
    }
}

fn manager(sum: &mut u32) {
    let config = ManagerConfig::new()
        .with_enable_sync(black_box(true))
        .with_monitoring_level(black_box(MonitoringLevel::Detailed));
    let mut manager: StreamingChartManager<2> = StreamingChartManager::with_config(config);

    // The third chart does not fit.
    for chart_type in [ChartType::Line, ChartType::Bar, ChartType::Gauge] {
        let added = manager.add_chart(
            black_box(chart_type),
            black_box(1),
            ChartInstanceConfig::new(),
        );
        fold(sum, added.unwrap_or(u32::MAX));
    }
    for _ in 0..black_box(3u8) {
        fold(sum, u32::from(manager.update(black_box(16)).is_ok()));
    }

    let metrics = manager.metrics();
    fold(sum, metrics.total_charts);
    fold(sum, metrics.total_updates as u32);
    fold(sum, metrics.avg_update_latency_us);
    let sync = manager.sync_state();
    fold(sum, sync.last_sync_time());
    fold(sum, sync.pending_sync_count());
    fold(sum, sync.sync_drift_us() as u32);
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut sum = 0u32;
    buffer(&mut sum);
    source(&mut sum);
    pipeline(&mut sum);
    manager(&mut sum);
    black_box(sum);
    loop {
        core::hint::spin_loop();
    }
}
