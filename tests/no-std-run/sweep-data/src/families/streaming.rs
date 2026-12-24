//! `data::streaming`: the buffer, and sources in a pipeline.

use crate::input::Input;
use crate::sum::Sum;
use embedded_charts::data::{
    ErrorRecovery, PipelineConfig, Point2D, SourceConfig, SourceState, StreamingConfig,
    StreamingDataPipeline, StreamingMetrics, SyncMode, UnifiedStreamingBuffer,
};
use embedded_charts::error::ChartResult;

fn metrics(sum: &mut Sum, m: &StreamingMetrics) {
    sum.int("total", m.total_points);
    sum.int("dropped", m.dropped_points);
    sum.int("pruned", m.pruned_points);
    sum.int("latency", u64::from(m.avg_latency_us));
    sum.len("peak", m.peak_memory_usage);
    sum.f32("rate", m.current_update_rate);
}

pub fn buffer(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    if input.chance(3) {
        fill_buffer::<4>(input, sum)
    } else {
        fill_buffer::<24>(input, sum)
    }
}

fn config(input: &mut Input) -> StreamingConfig {
    StreamingConfig::new()
        .with_auto_scale(!input.chance(4))
        .with_auto_prune(input.chance(2))
        .with_max_data_age(input.below(500))
        .with_memory_threshold(input.pick(&[100.0, 100.0, 80.5, 33.25]))
}

fn fill_buffer<const N: usize>(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    let mut buffer = UnifiedStreamingBuffer::<N>::with_config(config(input));
    // The clock wraps around during some cases.
    let mut time = u32::MAX - input.below(2000);
    let series = input.series();
    for p in series.iter() {
        time = time.wrapping_add(input.below(100));
        let pushed = if input.chance(4) {
            buffer.push(p)
        } else {
            buffer.push_with_timestamp(p, time)
        };
        sum.result("push", pushed, |_, ()| {});
        sum.option_bounds("bounds", buffer.bounds());
        if input.chance(25) {
            buffer.update_config(config(input));
        }
        if input.chance(60) {
            buffer.clear();
        }
    }
    sum.points("data", buffer.data());
    metrics(sum, buffer.metrics());
    let memory = buffer.memory_stats();
    sum.len("used", memory.used);
    sum.len("available", memory.available);
    sum.len("peak", memory.peak_usage);
    sum.f32("percent", memory.utilization_percent());
    buffer.reset_with_config(config(input));
    metrics(sum, buffer.metrics());
    sum.len("len", buffer.len());
    Ok(())
}

pub fn pipeline(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    let config = PipelineConfig::new()
        .with_max_sources(input.index(10))
        .with_sync_mode(input.pick(&[
            SyncMode::Independent,
            SyncMode::Synchronized,
            SyncMode::FastestMaster,
        ]))
        .with_error_recovery(
            input.pick(&[ErrorRecovery::StopOnError, ErrorRecovery::ContinueOnError]),
        )
        .with_monitoring_enabled(!input.chance(3));
    let mut pipeline = StreamingDataPipeline::<Point2D, 16>::with_config(30, config);
    for id in 0..input.below(10) {
        let source = SourceConfig::new()
            .with_update_interval(input.below(1000))
            .with_validate_data(!input.chance(3));
        let added = pipeline.add_source_with(id, source);
        sum.result("source", added, |sum, i| sum.len("source", i));
    }
    sum.len("sources", pipeline.source_count());

    let series = input.series();
    for p in series.iter() {
        let index = input.index(9);
        if let Some(source) = pipeline.source_mut(index) {
            if input.chance(20) {
                source.set_state(input.pick(&[SourceState::Active, SourceState::Paused]));
            }
            let updated = source.update(p);
            sum.result("update", updated, |_, ()| {});
        }
        let ticked = pipeline.update(input.below(100))?;
        sum.int("ticked", u64::from(ticked));
    }

    sum.points("animated", pipeline.current_data());
    let m = *pipeline.metrics();
    sum.int("processed", m.total_processed);
    sum.int("syncs", m.sync_events);
    sum.int("errors", m.error_count);
    sum.int("latency", u64::from(m.avg_pipeline_latency_us));
    sum.f32("throughput", m.throughput_pps);
    for index in 0..pipeline.source_count() {
        if let Some(source) = pipeline.source_mut(index) {
            sum.int("id", u64::from(source.id()));
            sum.debug("state", source.state());
            sum.points("data", source.data());
            metrics(sum, source.metrics());
        }
    }
    Ok(())
}
