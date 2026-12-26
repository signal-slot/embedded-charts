//! `data::streaming`: buffer, source, pipeline and chart manager.

use crate::{drive, rng::Rng, sum::Sum, Fault, Subject};
use embedded_charts::data::streaming::{
    ChartInstanceConfig, ChartType, ErrorRecovery, ManagerConfig, MemoryStrategy, MonitoringLevel,
    PipelineConfig, SourceConfig, SourceState, StreamingChartManager, StreamingConfig,
    StreamingDataPipeline, StreamingDataSource, StreamingMetrics, SyncMode, UnifiedStreamingBuffer,
};
use embedded_charts::data::Point2D;

fn metrics(sum: &mut Sum, m: &StreamingMetrics) {
    sum.int("total", m.total_points);
    sum.int("dropped", m.dropped_points);
    sum.int("pruned", m.pruned_points);
    sum.int("latency", m.avg_latency_us);
    sum.len("peak memory", m.peak_memory_usage);
    sum.f32("rate", m.current_update_rate);
}

// -------------------------------------------------------------------- buffer

#[derive(Clone, Copy, Debug)]
pub enum BufferOp {
    Push(Point2D),
    PushAt(Point2D, u32),
    Clear,
    Configure(StreamingConfig),
    Reset(StreamingConfig),
}

pub const BUFFER_CAPACITIES: [usize; 5] = [0, 1, 3, 8, 24];

pub fn buffer_capacity(rng: &mut Rng) -> usize {
    if rng.one_in(20) {
        0
    } else {
        rng.pick(&BUFFER_CAPACITIES[1..])
    }
}

pub fn buffer_config(rng: &mut Rng) -> StreamingConfig {
    let threshold = match rng.below(8) {
        0 => rng.pick(&[0.0, -1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY]),
        // Fill levels that the buffers reach exactly, and others.
        1..=3 => rng.pick(&[12.5, 25.0, 33.333_332, 33.25, 50.0, 80.5]),
        _ => 100.0,
    };
    StreamingConfig::new()
        .with_buffer_capacity(rng.index(200))
        .with_update_interval(rng.bits())
        .with_auto_scale(!rng.one_in(5))
        .with_auto_prune(rng.one_in(2))
        .with_max_data_age(rng.below(500))
        .with_memory_threshold(threshold)
}

pub fn next_buffer_op(rng: &mut Rng) -> BufferOp {
    match rng.below(50) {
        0 => BufferOp::Reset(buffer_config(rng)),
        1 => BufferOp::Clear,
        2..=4 => BufferOp::Configure(buffer_config(rng)),
        5..=24 => BufferOp::PushAt(rng.point(), rng.bits()),
        _ => BufferOp::Push(rng.point()),
    }
}

struct Buffer<const N: usize>(UnifiedStreamingBuffer<N>);

pub fn run_buffer(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    fn with<const N: usize>(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
        let buffer = UnifiedStreamingBuffer::<N>::with_config(buffer_config(rng));
        drive(Buffer(buffer), rng, sum, fault)
    }
    match buffer_capacity(rng) {
        0 => with::<0>(rng, sum, fault),
        1 => with::<1>(rng, sum, fault),
        3 => with::<3>(rng, sum, fault),
        8 => with::<8>(rng, sum, fault),
        24 => with::<24>(rng, sum, fault),
        other => panic!("capacity {other}"),
    }
}

impl<const N: usize> Subject for Buffer<N> {
    type Op = BufferOp;

    fn next_op(&self, rng: &mut Rng) -> BufferOp {
        next_buffer_op(rng)
    }

    fn apply(&mut self, op: BufferOp, sum: &mut Sum) {
        match op {
            BufferOp::Push(p) => sum.done("push", self.0.push(p)),
            BufferOp::PushAt(p, time) => {
                sum.done("push_with_timestamp", self.0.push_with_timestamp(p, time));
            }
            BufferOp::Clear => self.0.clear(),
            BufferOp::Configure(config) => self.0.update_config(config),
            BufferOp::Reset(config) => self.0.reset_with_config(config),
        }
    }

    fn state(&mut self, sum: &mut Sum) {
        let buffer = &self.0;
        sum.len("len", buffer.len());
        sum.int("empty", buffer.is_empty());
        sum.len("capacity", buffer.capacity());
        sum.points("data", buffer.data());
        sum.bounds("bounds", buffer.bounds());
        metrics(sum, buffer.metrics());
        let memory = buffer.memory_stats();
        sum.len("allocated", memory.total_allocated);
        sum.len("used", memory.used);
        sum.len("available", memory.available);
        sum.len("peak", memory.peak_usage);
        sum.f32("percent", memory.utilization_percent());
        let config = buffer.config();
        sum.len("config capacity", config.buffer_capacity);
        sum.int("config interval", config.update_interval);
        sum.int("config prune", config.auto_prune);
        sum.int("config age", config.max_data_age);
        sum.int("config scale", config.auto_scale);
        sum.f32("config threshold", config.memory_threshold);
    }
}

// -------------------------------------------------------------------- source

#[derive(Clone, Copy, Debug)]
enum SourceOp {
    Update(Point2D),
    SetState(SourceState),
    Reset(u32, SourceConfig),
}

const STATES: [SourceState; 5] = [
    SourceState::Active,
    SourceState::Active,
    SourceState::Paused,
    SourceState::Error,
    SourceState::Disabled,
];

fn source_config(rng: &mut Rng) -> SourceConfig {
    SourceConfig::new()
        .with_update_interval(rng.bits())
        .with_priority(rng.below(256) as u8)
        .with_validate_data(!rng.one_in(3))
        .with_max_errors(rng.below(10))
}

fn next_source_op(rng: &mut Rng) -> SourceOp {
    match rng.below(40) {
        0 => SourceOp::Reset(rng.bits(), source_config(rng)),
        1..=6 => SourceOp::SetState(rng.pick(&STATES)),
        _ => SourceOp::Update(rng.point()),
    }
}

fn apply_to_source<const N: usize>(
    source: &mut StreamingDataSource<N>,
    op: SourceOp,
    sum: &mut Sum,
) {
    match op {
        SourceOp::Update(p) => sum.done("update", source.update(p)),
        SourceOp::SetState(state) => source.set_state(state),
        SourceOp::Reset(id, config) => source.reset_with_config(id, config),
    }
}

fn source_state<const N: usize>(source: &StreamingDataSource<N>, sum: &mut Sum) {
    sum.int("id", source.id());
    sum.debug("state", source.state());
    sum.points("data", source.data());
    metrics(sum, source.metrics());
    let config = source.config();
    sum.int("config interval", config.update_interval);
    sum.int("config priority", config.priority);
    sum.int("config validate", config.validate_data);
    sum.int("config errors", config.max_errors);
}

struct Source<const N: usize>(StreamingDataSource<N>);

pub fn run_source(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    fn with<const N: usize>(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
        let source = StreamingDataSource::<N>::with_config(rng.bits(), source_config(rng));
        drive(Source(source), rng, sum, fault)
    }
    match rng.below(4) {
        0 => with::<1>(rng, sum, fault),
        1 => with::<5>(rng, sum, fault),
        _ => with::<20>(rng, sum, fault),
    }
}

impl<const N: usize> Subject for Source<N> {
    type Op = SourceOp;

    fn next_op(&self, rng: &mut Rng) -> SourceOp {
        next_source_op(rng)
    }

    fn apply(&mut self, op: SourceOp, sum: &mut Sum) {
        apply_to_source(&mut self.0, op, sum);
    }

    fn state(&mut self, sum: &mut Sum) {
        source_state(&self.0, sum);
    }
}

// ------------------------------------------------------------------ pipeline

#[derive(Clone, Copy, Debug)]
enum PipelineOp {
    /// `add_source`
    Add(u32, SourceConfig),
    AddWith(u32, SourceConfig),
    Source(usize, SourceOp),
    Update(u32),
    Reset(PipelineConfig),
}

fn pipeline_config(rng: &mut Rng) -> PipelineConfig {
    PipelineConfig::new()
        .with_max_sources(rng.index(11))
        .with_sync_mode(rng.pick(&[
            SyncMode::Independent,
            SyncMode::Synchronized,
            SyncMode::FastestMaster,
        ]))
        .with_error_recovery(rng.pick(&[
            ErrorRecovery::StopOnError,
            ErrorRecovery::ContinueOnError,
            ErrorRecovery::RetryOnError,
        ]))
        .with_monitoring_enabled(!rng.one_in(3))
}

struct Pipeline(StreamingDataPipeline<Point2D, 6>);

pub fn run_pipeline(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    let pipeline = StreamingDataPipeline::with_config(rng.below(100), pipeline_config(rng));
    drive(Pipeline(pipeline), rng, sum, fault)
}

impl Subject for Pipeline {
    type Op = PipelineOp;

    fn next_op(&self, rng: &mut Rng) -> PipelineOp {
        match rng.below(40) {
            0 => PipelineOp::Reset(pipeline_config(rng)),
            1..=2 => PipelineOp::Add(rng.bits(), source_config(rng)),
            3..=5 => PipelineOp::AddWith(rng.bits(), source_config(rng)),
            6..=12 => PipelineOp::Update(rng.bits() >> rng.below(32)),
            // Mostly the first sources, and sometimes one that cannot exist.
            _ => {
                let few = 1 + rng.below(9);
                PipelineOp::Source(rng.below(few) as usize, next_source_op(rng))
            }
        }
    }

    fn apply(&mut self, op: PipelineOp, sum: &mut Sum) {
        let mut added = |r: Result<usize, _>| match r {
            Ok(index) => sum.len("added", index),
            Err(e) => sum.debug("added", e),
        };
        match op {
            PipelineOp::Add(id, config) => added(
                self.0
                    .add_source(StreamingDataSource::with_config(id, config)),
            ),
            PipelineOp::AddWith(id, config) => added(self.0.add_source_with(id, config)),
            PipelineOp::Source(index, op) => match self.0.source_mut(index) {
                Some(source) => apply_to_source(source, op, sum),
                None => sum.debug("source", "none"),
            },
            PipelineOp::Update(delta) => match self.0.update(delta) {
                Ok(updated) => sum.int("updated", updated),
                Err(e) => sum.debug("updated", e),
            },
            PipelineOp::Reset(config) => self.0.reset_with_config(config),
        }
    }

    fn state(&mut self, sum: &mut Sum) {
        sum.points("current data", self.0.current_data());
        let m = *self.0.metrics();
        sum.int("processed", m.total_processed);
        sum.int("syncs", m.sync_events);
        sum.int("errors", m.error_count);
        sum.int("pipeline latency", m.avg_pipeline_latency_us);
        sum.f32("throughput", m.throughput_pps);
        sum.len("sources", self.0.source_count());
        for index in 0..self.0.source_count() {
            if let Some(source) = self.0.source_mut(index) {
                source_state(source, sum);
            }
        }
    }
}

// ------------------------------------------------------------------- manager

#[derive(Clone, Copy, Debug)]
enum ManagerOp {
    Add(ChartType, u32, ChartInstanceConfig),
    Update(u32),
    /// A new manager in place of the old one
    Restart(ManagerConfig),
}

fn manager_config(rng: &mut Rng) -> ManagerConfig {
    ManagerConfig::new()
        .with_global_update_rate(rng.below(100))
        .with_enable_sync(!rng.one_in(3))
        .with_memory_strategy(rng.pick(&[
            MemoryStrategy::Conservative,
            MemoryStrategy::Balanced,
            MemoryStrategy::Performance,
        ]))
        .with_monitoring_level(rng.pick(&[
            MonitoringLevel::None,
            MonitoringLevel::Basic,
            MonitoringLevel::Detailed,
        ]))
}

struct Manager<const N: usize>(StreamingChartManager<N>);

pub fn run_manager(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    fn with<const N: usize>(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
        let manager = StreamingChartManager::<N>::with_config(manager_config(rng));
        drive(Manager(manager), rng, sum, fault)
    }
    match rng.below(10) {
        0 => with::<0>(rng, sum, fault),
        1..=3 => with::<1>(rng, sum, fault),
        _ => with::<6>(rng, sum, fault),
    }
}

impl<const N: usize> Subject for Manager<N> {
    type Op = ManagerOp;

    fn next_op(&self, rng: &mut Rng) -> ManagerOp {
        match rng.below(40) {
            0 => ManagerOp::Restart(manager_config(rng)),
            1..=8 => {
                let chart = rng.pick(&[
                    ChartType::Line,
                    ChartType::Bar,
                    ChartType::Scatter,
                    ChartType::Gauge,
                    ChartType::Custom,
                ]);
                let config = ChartInstanceConfig::new()
                    .with_priority(rng.below(256) as u8)
                    .with_animations_enabled(rng.one_in(2))
                    .with_memory_limit_bytes(rng.index(10_000));
                ManagerOp::Add(chart, rng.bits(), config)
            }
            _ => ManagerOp::Update(rng.bits() >> rng.below(32)),
        }
    }

    fn apply(&mut self, op: ManagerOp, sum: &mut Sum) {
        match op {
            ManagerOp::Add(chart, pipeline, config) => {
                match self.0.add_chart(chart, pipeline, config) {
                    Ok(id) => sum.int("added", id),
                    Err(e) => sum.debug("added", e),
                }
            }
            ManagerOp::Update(delta) => sum.done("update", self.0.update(delta)),
            ManagerOp::Restart(config) => self.0 = StreamingChartManager::with_config(config),
        }
    }

    fn state(&mut self, sum: &mut Sum) {
        sum.len("active", self.0.active_chart_count());
        let m = self.0.metrics();
        sum.int("charts", m.total_charts);
        sum.int("active charts", m.active_charts);
        sum.int("updates", m.total_updates);
        sum.int("latency", m.avg_update_latency_us);
        sum.len("memory", m.total_memory_usage);
        let sync = self.0.sync_state();
        sum.int("last sync", sync.last_sync_time());
        sum.int("pending", sync.pending_sync_count());
        sum.i32("drift", sync.sync_drift_us());
    }
}
