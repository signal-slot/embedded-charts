//! Fixed-capacity buffers for streaming data.
//!
//! [`UnifiedStreamingBuffer`] keeps the newest points and their bounds,
//! [`StreamingDataSource`] adds a state and validation to it,
//! [`StreamingDataPipeline`] holds several sources, and
//! [`StreamingChartManager`] records charts. None of them draws anything.

use crate::data::point::{DataPoint, Point2D};
use crate::error::{ChartError, ChartResult, DataError};
use crate::memory::ManagedSlidingWindow;
pub use crate::memory::MemoryStats;
use heapless::Vec;

/// Configuration for streaming data behavior
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct StreamingConfig {
    /// Buffer capacity for data points.
    /// Stored, but has no effect: the capacity of a
    /// [`UnifiedStreamingBuffer<N>`] is `N`, whatever this value is.
    pub buffer_capacity: usize,
    /// Update interval in milliseconds.
    /// Stored, but has no effect: nothing reads it.
    pub update_interval: u32,
    /// Has no effect today: the value is stored, and nothing reads it to
    /// change the data.
    ///
    /// It was meant to switch on pruning by
    /// [`max_data_age`](Self::max_data_age), which is not implemented. It does
    /// not control what a full buffer does, which is decided by
    /// [`memory_threshold`](Self::memory_threshold).
    pub auto_prune: bool,
    /// Has no effect today: the value is stored, and no point is ever removed
    /// because of its age, whatever [`auto_prune`](Self::auto_prune) says.
    ///
    /// It was meant as the maximum age of a data point in milliseconds (0 = no
    /// age limit). The points' timestamps are not stored.
    pub max_data_age: u32,
    /// Enable auto-scaling of chart bounds. When off,
    /// [`bounds`](UnifiedStreamingBuffer::bounds) is `None`: a push calculates
    /// none, and switching this off drops those there were.
    pub auto_scale: bool,
    /// Fill level, in percent of the buffer's capacity, above which a push is
    /// refused with [`DataError::BufferFull`]. It is a limit, not a warning.
    ///
    /// The check is made before the point is stored: a push is refused once
    /// utilization is above this value, and it is allowed when utilization
    /// equals it. The default is 100.0, which utilization is never above, so
    /// no push is refused and a full buffer overwrites its oldest point. With
    /// a lower value the buffer stops taking points at that level and keeps
    /// the ones it has (80.0 was the default in 0.4).
    pub memory_threshold: f32,
    /// Private to [`UnifiedStreamingBuffer`]: the cached bounds are exactly
    /// `calculate_bounds` of the window, so a push may update them
    /// incrementally. It sits here, in the padding next to the other flags, so
    /// the buffer does not grow. The buffer clears it whenever a config is
    /// installed; it is false in every config built by this module.
    bounds_exact: bool,
    /// Private, meaningful only with `bounds_exact`: x of the NaN-free points
    /// never decreases in window order.
    x_sorted: bool,
}

/// Whether neither coordinate is NaN. Other points do not count for bounds.
#[allow(clippy::eq_op)]
fn valid(p: &Point2D) -> bool {
    p.x == p.x && p.y == p.y
}

impl StreamingConfig {
    /// Create a configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set `buffer_capacity`.
    ///
    /// Stored, but has no effect. See
    /// [`buffer_capacity`](Self::buffer_capacity).
    #[must_use]
    pub fn with_buffer_capacity(mut self, buffer_capacity: usize) -> Self {
        self.buffer_capacity = buffer_capacity;
        self
    }

    /// Set `update_interval`.
    ///
    /// Stored, but has no effect. See
    /// [`update_interval`](Self::update_interval).
    #[must_use]
    pub fn with_update_interval(mut self, update_interval: u32) -> Self {
        self.update_interval = update_interval;
        self
    }

    /// Set `auto_prune`.
    ///
    /// Has no effect today. See [`auto_prune`](Self::auto_prune).
    #[must_use]
    pub fn with_auto_prune(mut self, auto_prune: bool) -> Self {
        self.auto_prune = auto_prune;
        self
    }

    /// Set `max_data_age`.
    ///
    /// Has no effect today: points are not removed by age. See
    /// [`max_data_age`](Self::max_data_age).
    #[must_use]
    pub fn with_max_data_age(mut self, max_data_age: u32) -> Self {
        self.max_data_age = max_data_age;
        self
    }

    /// Set `auto_scale`.
    #[must_use]
    pub fn with_auto_scale(mut self, auto_scale: bool) -> Self {
        self.auto_scale = auto_scale;
        self
    }

    /// Set `memory_threshold`, the fill level in percent above which a push
    /// is refused with [`DataError::BufferFull`].
    ///
    /// The default, 100.0, refuses nothing: a full buffer overwrites its
    /// oldest point. A lower value refuses points once utilization is above
    /// it. See [`memory_threshold`](Self::memory_threshold).
    #[must_use]
    pub fn with_memory_threshold(mut self, memory_threshold: f32) -> Self {
        self.memory_threshold = memory_threshold;
        self
    }
}

impl Default for StreamingConfig {
    fn default() -> Self {
        Self {
            buffer_capacity: 100,
            update_interval: 100, // 10 Hz
            auto_prune: true,
            max_data_age: 0,
            auto_scale: true,
            memory_threshold: 100.0,
            bounds_exact: false,
            x_sorted: false,
        }
    }
}

/// A unified streaming data buffer that combines efficient memory management
/// with real-time data handling capabilities.
pub struct UnifiedStreamingBuffer<const N: usize> {
    /// Primary data buffer using managed sliding window
    buffer: ManagedSlidingWindow<Point2D, N>,
    /// Configuration for streaming behavior
    config: StreamingConfig,
    /// Last update timestamp
    last_update: u32,
    /// Data bounds for auto-scaling
    bounds: Option<crate::data::bounds::DataBounds<f32, f32>>,
    /// Performance metrics
    metrics: StreamingMetrics,
}

/// Performance metrics for streaming operations
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct StreamingMetrics {
    /// Number of points stored by pushes since the buffer was created, cleared
    /// or reset, including points that were evicted later.
    pub total_points: u64,
    /// Number of points lost to a full buffer: 1 for each point evicted by a
    /// push into a full buffer, and 1 for each push refused with
    /// [`DataError::BufferFull`] (by
    /// [`memory_threshold`](StreamingConfig::memory_threshold), or because `N`
    /// is 0).
    ///
    /// Points that a [`StreamingDataSource`] rejects (inactive source,
    /// non-finite value) are not counted, and neither are points removed by
    /// [`clear`](UnifiedStreamingBuffer::clear) or
    /// [`reset_with_config`](UnifiedStreamingBuffer::reset_with_config), which
    /// both set this back to 0.
    pub dropped_points: u64,
    /// Has no effect today: always 0, because no point is removed by age (see
    /// [`StreamingConfig::max_data_age`]).
    pub pruned_points: u64,
    /// Not measured: the library has no microsecond clock, so this is always 0.
    pub avg_latency_us: u32,
    /// Largest number of bytes taken by stored points since the buffer was
    /// created, cleared or reset.
    pub peak_memory_usage: usize,
    /// Not measured: the buffer has no clock, so this is always 0.0.
    pub current_update_rate: f32,
}

impl<const N: usize> UnifiedStreamingBuffer<N> {
    /// Create a new unified streaming buffer with default configuration
    pub fn new() -> Self {
        Self::with_config(StreamingConfig::default())
    }

    /// Create a new unified streaming buffer with custom configuration
    #[inline(always)]
    pub fn with_config(mut config: StreamingConfig) -> Self {
        config.bounds_exact = false;
        Self {
            buffer: ManagedSlidingWindow::new(),
            config,
            last_update: 0,
            bounds: None,
            metrics: StreamingMetrics::default(),
        }
    }

    /// Reset the buffer in place to the state of
    /// [`with_config(config)`](Self::with_config).
    ///
    /// Same result as `*self = Self::with_config(config)`, but no
    /// full-capacity temporary buffer is built on the stack and moved in.
    pub fn reset_with_config(&mut self, config: StreamingConfig) {
        self.buffer.reset();
        self.config = config;
        self.config.bounds_exact = false;
        self.last_update = 0;
        self.bounds = None;
        self.metrics = StreamingMetrics::default();
    }

    /// Add a new data point to the buffer with timestamp
    ///
    /// `timestamp` has no effect: it is not stored with the point, and nothing
    /// reads it.
    ///
    /// With the default [`memory_threshold`](StreamingConfig::memory_threshold)
    /// of 100.0, a push into a full buffer overwrites the oldest point.
    ///
    /// # Errors
    ///
    /// Returns [`DataError::BufferFull`], and stores nothing, if the buffer's
    /// utilization is above `memory_threshold` (possible only with a threshold
    /// below 100.0) or if `N` is 0.
    pub fn push_with_timestamp(&mut self, point: Point2D, timestamp: u32) -> ChartResult<()> {
        // A zero-capacity window cannot hold a point (its push indexes `buffer[0]`).
        if N == 0 {
            self.metrics.dropped_points += 1;
            return Err(ChartError::DataError(DataError::BufferFull));
        }
        // Check memory usage
        if self.buffer.memory_stats().utilization_percent() > self.config.memory_threshold {
            self.metrics.dropped_points += 1;
            return Err(ChartError::DataError(DataError::BufferFull));
        }

        // The oldest point is overwritten by a push into a full window.
        let evicted = if self.buffer.is_full() {
            self.buffer.iter().next()
        } else {
            None
        };

        // Add the point
        self.buffer.push(point);
        self.metrics.total_points += 1;
        self.metrics.dropped_points += u64::from(evicted.is_some());

        // Update bounds if auto-scaling is enabled
        if self.config.auto_scale {
            self.update_bounds(point, evicted);
        } else {
            self.config.bounds_exact = false;
        }

        // Update performance metrics
        self.update_memory_metrics();

        self.last_update = timestamp;
        Ok(())
    }

    /// Add a new data point to the buffer, without a timestamp
    ///
    /// The buffer has no clock. Otherwise the same as
    /// [`push_with_timestamp`](Self::push_with_timestamp).
    ///
    /// With the default [`memory_threshold`](StreamingConfig::memory_threshold)
    /// of 100.0, a push into a full buffer overwrites the oldest point.
    ///
    /// # Errors
    ///
    /// Returns [`DataError::BufferFull`], and stores nothing, if the buffer's
    /// utilization is above `memory_threshold` (possible only with a threshold
    /// below 100.0) or if `N` is 0.
    pub fn push(&mut self, point: Point2D) -> ChartResult<()> {
        let timestamp = self.get_current_time_ms();
        self.push_with_timestamp(point, timestamp)
    }

    /// Get the current data points in the buffer
    pub fn data(&self) -> impl Iterator<Item = Point2D> + '_ {
        self.buffer.iter()
    }

    /// Get the number of points currently in the buffer
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Check if the buffer is empty
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Clear all data from the buffer
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.bounds = None;
        self.config.bounds_exact = false;
        self.metrics = StreamingMetrics::default();
    }

    /// Get the buffer capacity
    pub fn capacity(&self) -> usize {
        N
    }

    /// Get current memory statistics
    pub fn memory_stats(&self) -> &MemoryStats {
        self.buffer.memory_stats()
    }

    /// Get performance metrics
    pub fn metrics(&self) -> &StreamingMetrics {
        &self.metrics
    }

    /// Get current data bounds
    ///
    /// `None` without `auto_scale`, while no bounds have been calculated, and
    /// while no point in the window has two coordinates that are numbers.
    pub fn bounds(&self) -> Option<crate::data::bounds::DataBounds<f32, f32>> {
        self.bounds
    }

    /// Update streaming configuration
    pub fn update_config(&mut self, config: StreamingConfig) {
        let auto_scale_changed = self.config.auto_scale != config.auto_scale;
        self.config = config;
        // The caller's cache flags may describe another buffer's window.
        self.config.bounds_exact = false;
        self.config.x_sorted = false;
        // With `auto_scale` unchanged the bounds stay as they are.
        if auto_scale_changed {
            self.bounds = None;
            if config.auto_scale {
                if let Ok(bounds) = crate::data::bounds::calculate_bounds(self.buffer.iter()) {
                    self.bounds = Some(bounds);
                    self.config.bounds_exact = true;
                }
            }
        }
    }

    /// Get current configuration
    pub fn config(&self) -> &StreamingConfig {
        &self.config
    }

    /// Update data bounds for auto-scaling after `added` was pushed and
    /// `evicted` (if any) was overwritten.
    ///
    /// The result is always what `calculate_bounds` over the window gives,
    /// or `None` when no point in the window is free of NaN coordinates.
    /// The window is rescanned only when the cached bounds are not known to
    /// be exact, or when [`keep_bounds`](Self::keep_bounds) cannot update
    /// them.
    //
    // The two steps stay out of line: the stack peak of a push depends on it.
    fn update_bounds(&mut self, added: Point2D, evicted: Option<Point2D>) {
        // No evicted point is passed on as a NaN point: neither is on a bound.
        let gone = evicted.unwrap_or(Point2D::new(f32::NAN, f32::NAN));
        if self.config.bounds_exact && self.keep_bounds(added, gone) {
            return;
        }
        self.rescan_bounds();
    }

    /// Update the cached, exact bounds without reading the whole window.
    /// Returns false when that is not possible: `gone` was on a y bound, or on
    /// an x bound of a window that is not sorted by x. In a sorted window a
    /// lost x bound is taken from the oldest NaN-free point.
    #[inline(never)]
    fn keep_bounds(&mut self, added: Point2D, gone: Point2D) -> bool {
        let Some(b) = self.bounds.as_mut() else {
            return false;
        };
        let mut sorted = self.config.x_sorted && (!valid(&added) || added.x >= b.max_x);
        // An evicted point with a NaN coordinate never was part of the bounds.
        if valid(&gone) {
            if gone.y == b.min_y || gone.y == b.max_y {
                return false;
            }
            if gone.x == b.min_x || gone.x == b.max_x {
                if !sorted {
                    return false;
                }
                let Some(p) = self.buffer.iter().find(valid) else {
                    return false;
                };
                // On `max_x` too: all x are equal, so the oldest has that one
                // as well. Its bits are taken, as 0.0 and -0.0 compare equal.
                if gone.x == b.max_x {
                    b.max_x = p.x;
                }
                b.min_x = p.x;
                sorted = true;
            }
        }
        if valid(&added) {
            b.expand_unchecked(&added);
        }
        self.config.x_sorted = sorted;
        true
    }

    /// Compute the bounds from the whole window, as `calculate_bounds` does,
    /// and note whether the window is sorted by x.
    #[inline(never)]
    fn rescan_bounds(&mut self) {
        self.config.x_sorted = true;
        self.bounds = None;
        for p in self.buffer.iter().filter(valid) {
            match self.bounds.as_mut() {
                Some(b) => {
                    if p.x < b.max_x {
                        self.config.x_sorted = false;
                    }
                    b.expand_unchecked(&p);
                }
                None => {
                    self.bounds = Some(crate::data::bounds::DataBounds {
                        min_x: p.x,
                        max_x: p.x,
                        min_y: p.y,
                        max_y: p.y,
                    });
                }
            }
        }
        self.config.bounds_exact = self.bounds.is_some();
    }

    /// Update memory usage metrics
    fn update_memory_metrics(&mut self) {
        let current_usage = self.buffer.memory_stats().used;
        if current_usage > self.metrics.peak_memory_usage {
            self.metrics.peak_memory_usage = current_usage;
        }
    }

    /// Get current time in milliseconds (placeholder implementation)
    fn get_current_time_ms(&self) -> u32 {
        // In a real embedded system, this would use a hardware timer
        // For now, we'll use a simple counter based on updates
        self.metrics.total_points as u32
    }
}

impl<const N: usize> Default for UnifiedStreamingBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

/// A holder for up to 8 streaming data sources.
///
/// # Source points are not passed on
///
/// The pipeline does not pass the points of its sources to its animator, so
/// [`current_data`](Self::current_data) is always empty, whatever `T` is. The
/// sources hold [`Point2D`], and the pipeline has no way to turn one into a
/// `T`. Read each source instead: get it with
/// [`source_mut`](Self::source_mut) and call
/// [`data`](StreamingDataSource::data) on it.
///
/// # Size
///
/// The pipeline holds up to 8 [`StreamingDataSource<N>`] **inline**, so it is
/// large: 18352 B at `N = 256` (2184 B per source) and 2992 B at `N = 16`,
/// with `Point2D` as `T` (`size_of` on `thumbv6m-none-eabi`, features
/// `no_std`, `basic-charts`, `animations` and `floating-point`). Do not build
/// it as a local on a small stack: put it in a `static` (for example behind a
/// mutex) or use a small `N`. Prefer
/// [`add_source_with`](Self::add_source_with) to
/// [`add_source`](Self::add_source) so a source is never built on the caller's
/// frame and moved in.
pub struct StreamingDataPipeline<T: Copy + Clone + DataPoint, const N: usize> {
    /// Data sources feeding the pipeline
    sources: Vec<StreamingDataSource<N>, 8>,
    /// Holds the items of `current_data`; nothing pushes into it
    animation: crate::animation::StreamingAnimator<T>,
    /// Pipeline configuration
    config: PipelineConfig,
    /// Pipeline metrics
    metrics: PipelineMetrics,
}

/// Configuration for the streaming data pipeline
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct PipelineConfig {
    /// Maximum number of data sources. At most 8 fit, whatever the value.
    pub max_sources: usize,
    /// Synchronization mode for multiple sources.
    /// Stored, but has no effect: no sources are synchronised. See
    /// [`SyncMode`].
    pub sync_mode: SyncMode,
    /// Error recovery strategy.
    /// Stored, but has no effect: nothing reads it. See [`ErrorRecovery`].
    pub error_recovery: ErrorRecovery,
    /// Performance monitoring enabled. When false,
    /// [`update`](StreamingDataPipeline::update) does not set
    /// [`PipelineMetrics::total_processed`].
    pub monitoring_enabled: bool,
}

/// Synchronization mode for multiple data sources
///
/// The pipeline stores this value, but it has no effect: nothing is
/// synchronised, whichever variant is set.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum SyncMode {
    /// No synchronization - sources update independently. Stored, but has no
    /// effect: this is what happens with every variant.
    Independent,
    /// Meant to synchronize updates across all sources. Stored, but has no
    /// effect: nothing is synchronised.
    Synchronized,
    /// Meant to use the fastest source as the master clock. Stored, but has no
    /// effect: nothing is synchronised.
    FastestMaster,
}

/// Error recovery strategy
///
/// The pipeline stores this value, but it has no effect.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ErrorRecovery {
    /// Meant to stop the pipeline on the first error. Stored, but has no effect.
    StopOnError,
    /// Meant to continue with the other sources on error. Stored, but has no
    /// effect.
    ContinueOnError,
    /// Meant to retry failed operations. Stored, but has no effect.
    RetryOnError,
}

/// Pipeline performance metrics
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct PipelineMetrics {
    /// Number of points accepted by the current sources as of the last
    /// [`update`](StreamingDataPipeline::update): the sum of their
    /// [`total_points`](StreamingMetrics::total_points). It can fall when a
    /// source is reset. With
    /// [`monitoring_enabled`](PipelineConfig::monitoring_enabled) false,
    /// `update` does not set it.
    pub total_processed: u64,
    /// Not measured: the pipeline does not synchronize its sources, so this is
    /// always 0.
    pub sync_events: u64,
    /// Not measured: errors are returned to the caller and not counted, so
    /// this is always 0.
    pub error_count: u64,
    /// Not measured: the library has no microsecond clock, so this is always 0.
    pub avg_pipeline_latency_us: u32,
    /// Not measured: the pipeline keeps no elapsed time, so this is always
    /// 0.0.
    pub throughput_pps: f32,
}

impl PipelineConfig {
    /// Create a configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set `max_sources`.
    #[must_use]
    pub fn with_max_sources(mut self, max_sources: usize) -> Self {
        self.max_sources = max_sources;
        self
    }

    /// Set `sync_mode`.
    ///
    /// Stored, but has no effect. See [`SyncMode`].
    #[must_use]
    pub fn with_sync_mode(mut self, sync_mode: SyncMode) -> Self {
        self.sync_mode = sync_mode;
        self
    }

    /// Set `error_recovery`.
    ///
    /// Stored, but has no effect. See [`ErrorRecovery`].
    #[must_use]
    pub fn with_error_recovery(mut self, error_recovery: ErrorRecovery) -> Self {
        self.error_recovery = error_recovery;
        self
    }

    /// Set `monitoring_enabled`.
    #[must_use]
    pub fn with_monitoring_enabled(mut self, monitoring_enabled: bool) -> Self {
        self.monitoring_enabled = monitoring_enabled;
        self
    }
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            max_sources: 8,
            sync_mode: SyncMode::Independent,
            error_recovery: ErrorRecovery::ContinueOnError,
            monitoring_enabled: true,
        }
    }
}

impl<T: Copy + Clone + DataPoint, const N: usize> StreamingDataPipeline<T, N> {
    /// Create a new streaming data pipeline.
    /// `update_rate_hz` is not used.
    pub fn new(update_rate_hz: u32) -> Self {
        Self::with_config(update_rate_hz, PipelineConfig::default())
    }

    /// Create a new streaming data pipeline with custom configuration.
    /// The update rate argument is not used.
    pub fn with_config(_update_rate_hz: u32, config: PipelineConfig) -> Self {
        Self {
            sources: Vec::new(),
            animation: crate::animation::StreamingAnimator::new(),
            config,
            metrics: PipelineMetrics::default(),
        }
    }

    /// Reset the pipeline in place to the state of
    /// [`with_config(_, config)`](Self::with_config): no sources, no animation
    /// data, fresh metrics.
    ///
    /// Same observable result as `*self = Self::with_config(rate, config)`,
    /// but no pipeline-sized temporary (18 KB at `N = 256`) is built on the
    /// stack and moved in, so a pipeline kept in a `static` can be
    /// re-initialised cheaply.
    pub fn reset_with_config(&mut self, config: PipelineConfig) {
        self.sources.clear();
        self.animation.clear();
        self.animation.set_smooth_interpolation(true);
        self.config = config;
        self.metrics = PipelineMetrics::default();
    }

    /// Add a data source to the pipeline
    ///
    /// Points the source already holds, or receives later, are not passed on:
    /// [`current_data`](Self::current_data) stays empty. Read them with
    /// [`source_mut`](Self::source_mut) and
    /// [`StreamingDataSource::data`].
    pub fn add_source(&mut self, source: StreamingDataSource<N>) -> ChartResult<usize> {
        if self.sources.len() >= self.config.max_sources {
            return Err(ChartError::DataError(DataError::BufferFull));
        }

        let index = self.sources.len();
        self.sources
            .push(source)
            .map_err(|_| ChartError::DataError(DataError::BufferFull))?;

        Ok(index)
    }

    /// Add a data source built directly inside the pipeline.
    ///
    /// Equivalent to `add_source(StreamingDataSource::with_config(id, config))`
    /// (same index, same error when the pipeline is full) but the source is
    /// constructed in the pipeline's storage, so the caller's frame does not
    /// hold a `StreamingDataSource<N>` (2184 B at `N = 256` on
    /// `thumbv6m-none-eabi`, features `no_std`, `basic-charts`, `animations`
    /// and `floating-point`) and the source is
    /// not moved from hop to hop. The source is not built at all when the
    /// pipeline is already full.
    pub fn add_source_with(&mut self, id: u32, config: SourceConfig) -> ChartResult<usize> {
        if self.sources.len() >= self.config.max_sources {
            return Err(ChartError::DataError(DataError::BufferFull));
        }

        let index = self.sources.len();
        self.sources
            .push(StreamingDataSource::with_config(id, config))
            .map_err(|_| ChartError::DataError(DataError::BufferFull))?;

        Ok(index)
    }

    /// Mutable access to the source at `index`, for feeding a source that was
    /// added with [`add_source_with`](Self::add_source_with).
    pub fn source_mut(&mut self, index: usize) -> Option<&mut StreamingDataSource<N>> {
        self.sources.get_mut(index)
    }

    /// Update the pipeline
    ///
    /// No source point is read or passed to the animator, so
    /// [`current_data`](Self::current_data) stays empty. `delta_time` changes
    /// no data, and the result is always `Ok(false)`.
    pub fn update(&mut self, delta_time: crate::time::Milliseconds) -> ChartResult<bool> {
        let mut updated = false;

        // Update animation
        if self.animation.update_with_delta(delta_time)? {
            updated = true;
        }

        // Update metrics if monitoring is enabled
        if self.config.monitoring_enabled {
            self.metrics.total_processed =
                self.sources.iter().map(|s| s.metrics().total_points).sum();
        }

        Ok(updated)
    }

    /// The pipeline's animator data: **always empty**
    ///
    /// Nothing adds points to the animator, so the iterator yields no item,
    /// also after points were fed to the sources and
    /// [`update`](Self::update) was called. To read the points, take each
    /// source with [`source_mut`](Self::source_mut) (indices `0` to
    /// [`source_count`](Self::source_count)` - 1`) and call
    /// [`StreamingDataSource::data`].
    pub fn current_data(&self) -> impl Iterator<Item = T> + '_ {
        self.animation.current_data()
    }

    /// Get pipeline metrics
    pub fn metrics(&self) -> &PipelineMetrics {
        &self.metrics
    }

    /// Get number of active sources
    pub fn source_count(&self) -> usize {
        self.sources.len()
    }
}

/// A streaming buffer with an identifier, a state and optional validation
///
/// A source cannot be given a [`StreamingConfig`]: its buffer uses the default
/// one, including `memory_threshold`, except that it gets the source's
/// `update_interval`, which has no effect.
pub struct StreamingDataSource<const N: usize> {
    /// Unified streaming buffer
    buffer: UnifiedStreamingBuffer<N>,
    /// Source identifier
    id: u32,
    /// Source configuration
    config: SourceConfig,
    /// Source state
    state: SourceState,
}

/// Configuration for a streaming data source
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct SourceConfig {
    /// Update interval in milliseconds.
    ///
    /// Stored, but has no effect: the source takes a point whenever
    /// [`update`](StreamingDataSource::update) is called.
    pub update_interval: u32,
    /// Source priority.
    ///
    /// Stored, but has no effect: no source is preferred over another.
    pub priority: u8,
    /// Refuse points with a NaN or infinite coordinate
    pub validate_data: bool,
    /// Stored, but has no effect: errors are not counted and a source never
    /// changes its state by itself.
    pub max_errors: u32,
}

/// State of a streaming data source
///
/// Only `Active` accepts points. `Paused`, `Error` and `Disabled` behave the
/// same: [`update`](StreamingDataSource::update) returns
/// [`DataError::InvalidDataPoint`]. The library never changes the state by
/// itself; use [`set_state`](StreamingDataSource::set_state).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum SourceState {
    /// Source is active and receiving data
    Active,
    /// Source is temporarily paused
    Paused,
    /// Marked as failed by the caller.
    Error,
    /// Source is disabled. Set only by the caller.
    Disabled,
}

impl SourceConfig {
    /// Create a configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set `update_interval`.
    ///
    /// Stored, but has no effect.
    #[must_use]
    pub fn with_update_interval(mut self, update_interval: u32) -> Self {
        self.update_interval = update_interval;
        self
    }

    /// Set `priority`.
    ///
    /// Stored, but has no effect.
    #[must_use]
    pub fn with_priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }

    /// Set `validate_data`.
    #[must_use]
    pub fn with_validate_data(mut self, validate_data: bool) -> Self {
        self.validate_data = validate_data;
        self
    }

    /// Set `max_errors`.
    ///
    /// Stored, but has no effect.
    #[must_use]
    pub fn with_max_errors(mut self, max_errors: u32) -> Self {
        self.max_errors = max_errors;
        self
    }
}

impl Default for SourceConfig {
    fn default() -> Self {
        Self {
            update_interval: 100,
            priority: 1,
            validate_data: true,
            max_errors: 5,
        }
    }
}

impl<const N: usize> StreamingDataSource<N> {
    /// Create a new streaming data source
    pub fn new(id: u32) -> Self {
        Self::with_config(id, SourceConfig::default())
    }

    /// Create a new streaming data source with custom configuration
    #[inline(always)]
    pub fn with_config(id: u32, config: SourceConfig) -> Self {
        Self {
            buffer: UnifiedStreamingBuffer::with_config(StreamingConfig {
                update_interval: config.update_interval,
                ..StreamingConfig::new()
            }),
            id,
            config,
            state: SourceState::Active,
        }
    }

    /// Reset the source in place to the state of
    /// [`with_config(id, config)`](Self::with_config): no points, fresh
    /// metrics, state [`SourceState::Active`].
    ///
    /// Same result as `*self = Self::with_config(id, config)`, but no
    /// full-capacity temporary source is built on the stack and moved in. Use
    /// it with [`StreamingDataPipeline::source_mut`] to reuse a pipeline slot.
    pub fn reset_with_config(&mut self, id: u32, config: SourceConfig) {
        self.buffer.reset_with_config(StreamingConfig {
            update_interval: config.update_interval,
            ..StreamingConfig::new()
        });
        self.id = id;
        self.config = config;
        self.state = SourceState::Active;
    }

    /// Update the data source with a new point
    ///
    /// The source's buffer uses the default
    /// [`memory_threshold`](StreamingConfig::memory_threshold) of 100.0, so a
    /// full source overwrites its oldest point.
    ///
    /// # Errors
    ///
    /// Returns [`DataError::InvalidDataPoint`] if the source is not
    /// [`SourceState::Active`], or if `validate_data` is set and a coordinate
    /// is not finite. Returns [`DataError::BufferFull`] only if `N` is 0.
    pub fn update(&mut self, point: Point2D) -> ChartResult<()> {
        if self.state != SourceState::Active {
            return Err(ChartError::DataError(DataError::InvalidDataPoint));
        }

        // Validate data if enabled
        if self.config.validate_data && !self.is_valid_point(&point) {
            return Err(ChartError::DataError(DataError::InvalidDataPoint));
        }

        self.buffer.push(point)
    }

    /// Get the current data from the source
    pub fn data(&self) -> impl Iterator<Item = Point2D> + '_ {
        self.buffer.data()
    }

    /// Get source ID
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Get source state
    pub fn state(&self) -> SourceState {
        self.state
    }

    /// Set source state
    pub fn set_state(&mut self, state: SourceState) {
        self.state = state;
    }

    /// Get source configuration
    pub fn config(&self) -> &SourceConfig {
        &self.config
    }

    /// Get source metrics
    pub fn metrics(&self) -> &StreamingMetrics {
        self.buffer.metrics()
    }

    /// Validate a data point
    fn is_valid_point(&self, point: &Point2D) -> bool {
        // Basic validation - check for NaN and infinite values
        point.x.is_finite() && point.y.is_finite()
    }
}

/// A registry of up to `MAX_CHARTS` chart entries with update counters.
///
/// It holds no data and draws, animates and synchronizes nothing.
pub struct StreamingChartManager<const MAX_CHARTS: usize> {
    /// Active streaming charts
    charts: Vec<ChartInstance, MAX_CHARTS>,
    /// Global configuration
    config: ManagerConfig,
    /// Manager metrics
    metrics: ManagerMetrics,
    /// Synchronization state
    sync_state: SyncState,
}

/// Configuration for the streaming chart manager
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct ManagerConfig {
    /// Intended update rate in Hz.
    ///
    /// Stored, but has no effect.
    pub global_update_rate: u32,
    /// Cross-chart synchronization flag.
    ///
    /// Nothing is synchronized. If true (the default),
    /// [`update`](StreamingChartManager::update) only writes
    /// [`SyncState::last_sync_time`].
    pub enable_sync: bool,
    /// Memory management strategy.
    ///
    /// Stored, but has no effect.
    pub memory_strategy: MemoryStrategy,
    /// Performance monitoring level.
    ///
    /// Stored, but has no effect.
    pub monitoring_level: MonitoringLevel,
}

/// Memory management strategy
///
/// The manager stores this value, but it has no effect.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum MemoryStrategy {
    /// Stored, but has no effect.
    Conservative,
    /// Stored, but has no effect.
    Balanced,
    /// Stored, but has no effect.
    Performance,
}

/// Performance monitoring level
///
/// The manager stores this value, but it has no effect.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum MonitoringLevel {
    /// Stored, but has no effect.
    None,
    /// Stored, but has no effect.
    Basic,
    /// Stored, but has no effect.
    Detailed,
}

/// The manager's record of one chart.
///
/// The manager does not currently give access to these records.
#[derive(Debug)]
pub struct ChartInstance {
    /// Chart identifier
    id: u32,
    /// Chart type identifier
    chart_type: ChartType,
    /// Associated data pipeline
    pipeline_id: u32,
    /// Chart-specific configuration
    config: ChartInstanceConfig,
}

/// Type of chart
///
/// The manager records it with the chart; it has no effect.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ChartType {
    /// Line chart type
    Line,
    /// Bar chart type
    Bar,
    /// Scatter plot chart type
    Scatter,
    /// Gauge chart type
    Gauge,
    /// Custom chart type
    Custom,
}

/// Configuration for a chart instance.
///
/// The fields are stored only, and the manager does not hand instances out.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct ChartInstanceConfig {
    /// Update priority.
    ///
    /// Stored, but has no effect.
    pub priority: u8,
    /// Animation flag.
    ///
    /// Stored, but has no effect: the manager animates nothing.
    pub animations_enabled: bool,
    /// Memory limit for this chart.
    ///
    /// Stored, but has no effect: no limit is enforced.
    pub memory_limit_bytes: usize,
}

/// Manager performance metrics
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct ManagerMetrics {
    /// Total charts managed
    pub total_charts: u32,
    /// Number of charts added.
    ///
    /// Charts cannot be removed or deactivated, so this equals
    /// [`total_charts`](Self::total_charts).
    pub active_charts: u32,
    /// Number of [`update`](StreamingChartManager::update) calls.
    pub total_updates: u64,
    /// Not measured: the library has no microsecond clock, so this is always 0.
    pub avg_update_latency_us: u32,
    /// Not measured; always 0.
    pub total_memory_usage: usize,
}

/// Synchronization state for the manager
#[derive(Debug, Clone, Copy, Default)]
pub struct SyncState {
    /// Update count at the last sync, not a time
    last_sync_time: u32,
    /// Number of charts waiting for sync
    pending_sync_count: u32,
    /// Sync drift in microseconds
    sync_drift_us: i32,
}

impl ManagerConfig {
    /// Create a configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set `global_update_rate`.
    ///
    /// Stored, but has no effect.
    #[must_use]
    pub fn with_global_update_rate(mut self, global_update_rate: u32) -> Self {
        self.global_update_rate = global_update_rate;
        self
    }

    /// Set `enable_sync`.
    ///
    /// Nothing is synchronized. See
    /// [`enable_sync`](Self::enable_sync).
    #[must_use]
    pub fn with_enable_sync(mut self, enable_sync: bool) -> Self {
        self.enable_sync = enable_sync;
        self
    }

    /// Set `memory_strategy`.
    ///
    /// Stored, but has no effect.
    #[must_use]
    pub fn with_memory_strategy(mut self, memory_strategy: MemoryStrategy) -> Self {
        self.memory_strategy = memory_strategy;
        self
    }

    /// Set `monitoring_level`.
    ///
    /// Stored, but has no effect.
    #[must_use]
    pub fn with_monitoring_level(mut self, monitoring_level: MonitoringLevel) -> Self {
        self.monitoring_level = monitoring_level;
        self
    }
}

impl ChartInstance {
    /// Chart identifier.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Chart type.
    pub fn chart_type(&self) -> ChartType {
        self.chart_type
    }

    /// Associated data pipeline identifier.
    pub fn pipeline_id(&self) -> u32 {
        self.pipeline_id
    }

    /// Chart-specific configuration.
    pub fn config(&self) -> &ChartInstanceConfig {
        &self.config
    }
}

impl SyncState {
    /// Not a time: the number of earlier
    /// [`update`](StreamingChartManager::update) calls (truncated to `u32`)
    /// at the last update with [`enable_sync`](ManagerConfig::enable_sync) set.
    pub fn last_sync_time(&self) -> u32 {
        self.last_sync_time
    }

    /// Not implemented; always 0.
    pub fn pending_sync_count(&self) -> u32 {
        self.pending_sync_count
    }

    /// Not implemented; always 0.
    pub fn sync_drift_us(&self) -> i32 {
        self.sync_drift_us
    }
}

impl Default for ManagerConfig {
    fn default() -> Self {
        Self {
            global_update_rate: 30,
            enable_sync: true,
            memory_strategy: MemoryStrategy::Balanced,
            monitoring_level: MonitoringLevel::Basic,
        }
    }
}

impl ChartInstanceConfig {
    /// Create a configuration with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set `priority`.
    ///
    /// Stored, but has no effect.
    #[must_use]
    pub fn with_priority(mut self, priority: u8) -> Self {
        self.priority = priority;
        self
    }

    /// Set `animations_enabled`.
    ///
    /// Stored, but has no effect.
    #[must_use]
    pub fn with_animations_enabled(mut self, animations_enabled: bool) -> Self {
        self.animations_enabled = animations_enabled;
        self
    }

    /// Set `memory_limit_bytes`.
    ///
    /// Stored, but has no effect.
    #[must_use]
    pub fn with_memory_limit_bytes(mut self, memory_limit_bytes: usize) -> Self {
        self.memory_limit_bytes = memory_limit_bytes;
        self
    }
}

impl Default for ChartInstanceConfig {
    fn default() -> Self {
        Self {
            priority: 1,
            animations_enabled: true,
            memory_limit_bytes: 4096,
        }
    }
}

impl<const MAX_CHARTS: usize> StreamingChartManager<MAX_CHARTS> {
    /// Create a new streaming chart manager
    pub fn new() -> Self {
        Self::with_config(ManagerConfig::default())
    }

    /// Create a new streaming chart manager with custom configuration
    pub fn with_config(config: ManagerConfig) -> Self {
        Self {
            charts: Vec::new(),
            config,
            metrics: ManagerMetrics::default(),
            sync_state: SyncState::default(),
        }
    }

    /// Add a chart to the manager
    ///
    /// `pipeline_id` is stored, but has no effect.
    pub fn add_chart(
        &mut self,
        chart_type: ChartType,
        pipeline_id: u32,
        config: ChartInstanceConfig,
    ) -> ChartResult<u32> {
        if self.charts.len() >= MAX_CHARTS {
            return Err(ChartError::DataError(DataError::BufferFull));
        }

        let chart_id = self.metrics.total_charts;
        let instance = ChartInstance {
            id: chart_id,
            chart_type,
            pipeline_id,
            config,
        };

        self.charts
            .push(instance)
            .map_err(|_| ChartError::DataError(DataError::BufferFull))?;

        self.metrics.total_charts += 1;
        self.metrics.active_charts += 1;

        Ok(chart_id)
    }

    /// Count one update.
    ///
    /// No chart is updated and `delta_time` is ignored. Always returns `Ok`.
    pub fn update(&mut self, delta_time: crate::time::Milliseconds) -> ChartResult<()> {
        // Update synchronization state if enabled
        if self.config.enable_sync {
            self.update_sync_state(delta_time)?;
        }

        // Update metrics
        self.metrics.total_updates += 1;

        Ok(())
    }

    /// Get manager metrics
    pub fn metrics(&self) -> &ManagerMetrics {
        &self.metrics
    }

    /// Number of charts added.
    ///
    /// Charts cannot be removed or deactivated.
    pub fn active_chart_count(&self) -> usize {
        self.metrics.active_charts as usize
    }

    /// Get synchronization state
    pub fn sync_state(&self) -> &SyncState {
        &self.sync_state
    }

    /// Update synchronization state
    fn update_sync_state(&mut self, _delta_time: crate::time::Milliseconds) -> ChartResult<()> {
        // Placeholder for synchronization logic
        self.sync_state.last_sync_time = self.get_current_time_ms();
        Ok(())
    }

    /// Get current time in milliseconds (placeholder)
    fn get_current_time_ms(&self) -> u32 {
        self.metrics.total_updates as u32
    }
}

impl<const MAX_CHARTS: usize> Default for StreamingChartManager<MAX_CHARTS> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unified_streaming_buffer() {
        let mut buffer: UnifiedStreamingBuffer<10> = UnifiedStreamingBuffer::new();
        assert!(buffer.is_empty());
        assert_eq!(buffer.capacity(), 10);

        // Add some data points
        buffer.push(Point2D::new(1.0, 2.0)).unwrap();
        buffer.push(Point2D::new(2.0, 3.0)).unwrap();

        assert_eq!(buffer.len(), 2);
        assert!(!buffer.is_empty());

        // Test data retrieval
        let data: Vec<Point2D, 10> = buffer.data().collect();
        assert_eq!(data.len(), 2);
    }

    #[test]
    fn test_streaming_data_source() {
        let mut source: StreamingDataSource<5> = StreamingDataSource::new(1);
        assert_eq!(source.id(), 1);
        assert_eq!(source.state(), SourceState::Active);

        // Add data
        source.update(Point2D::new(1.0, 2.0)).unwrap();
        assert_eq!(source.data().count(), 1);

        // Test state changes
        source.set_state(SourceState::Paused);
        assert_eq!(source.state(), SourceState::Paused);

        // Should fail when not active
        let result = source.update(Point2D::new(2.0, 3.0));
        assert!(result.is_err());
    }

    #[test]
    fn test_streaming_chart_manager() {
        let mut manager: StreamingChartManager<5> = StreamingChartManager::new();
        assert_eq!(manager.active_chart_count(), 0);

        // Add a chart
        let chart_id = manager
            .add_chart(ChartType::Line, 1, ChartInstanceConfig::default())
            .unwrap();

        assert_eq!(chart_id, 0);
        assert_eq!(manager.active_chart_count(), 1);

        // Test update
        manager.update(16).unwrap(); // ~60 FPS
        assert!(manager.metrics().total_updates > 0);
    }

    #[test]
    fn test_streaming_config() {
        let config = StreamingConfig {
            buffer_capacity: 50,
            update_interval: 50,
            auto_prune: false,
            ..Default::default()
        };

        let buffer: UnifiedStreamingBuffer<50> = UnifiedStreamingBuffer::with_config(config);
        assert_eq!(buffer.config().buffer_capacity, 50);
        assert_eq!(buffer.config().update_interval, 50);
        assert!(!buffer.config().auto_prune);
    }

    #[test]
    fn test_performance_metrics() {
        let mut buffer: UnifiedStreamingBuffer<10> = UnifiedStreamingBuffer::new();

        // Add multiple points to generate metrics
        for i in 0..5 {
            buffer.push(Point2D::new(i as f32, (i * 2) as f32)).unwrap();
        }

        let metrics = buffer.metrics();
        assert_eq!(metrics.total_points, 5);
        assert_eq!(metrics.dropped_points, 0);
    }
}

#[cfg(test)]
mod nan_eviction_tests {
    use super::*;
    use crate::data::bounds::DataBounds;

    /// Whether overwriting `first` rescans the window: the cached bounds are
    /// set wider than the window, so only a rescan narrows them again.
    fn rescans_on_evicting(first: Point2D) -> bool {
        let mut buf = UnifiedStreamingBuffer::<4>::with_config(StreamingConfig::new());
        for p in [
            first,
            Point2D::new(0.0, 0.0),
            Point2D::new(10.0, 10.0),
            Point2D::new(5.0, 5.0),
        ] {
            buf.push_with_timestamp(p, 0).unwrap();
        }
        let wide = DataBounds {
            max_x: 100.0,
            ..buf.bounds.unwrap()
        };
        buf.bounds = Some(wide);
        buf.push_with_timestamp(Point2D::new(6.0, 6.0), 0).unwrap();
        buf.bounds.unwrap().max_x != 100.0
    }

    #[test]
    fn evicting_a_nan_point_does_not_rescan() {
        // The last two have one coordinate equal to a bound, but a point with a
        // NaN coordinate never contributed to the bounds.
        for (x, y) in [
            (f32::NAN, f32::NAN),
            (f32::NAN, 5.0),
            (5.0, f32::NAN),
            (f32::NAN, 0.0),
            (0.0, f32::NAN),
        ] {
            assert!(!rescans_on_evicting(Point2D::new(x, y)), "({x}, {y})");
        }
    }

    #[test]
    fn evicting_a_valid_point_rescans_only_on_a_bound() {
        assert!(!rescans_on_evicting(Point2D::new(5.0, 5.0)));
        assert!(rescans_on_evicting(Point2D::new(0.0, 5.0)));
    }
}
