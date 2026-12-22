//! High-performance ring buffer implementation for real-time data streaming.
//!
//! This module provides a cache-efficient ring buffer designed for
//! embedded systems with real-time constraints. Features include:
//! - Efficient circular buffer operations
//! - Configurable overflow behavior
//! - Event notifications for data changes
//! - Memory-efficient storage with compile-time bounds
//!
//! # Order
//!
//! Two orders exist once the buffer has wrapped around:
//!
//! - **Time order** (oldest to newest): [`pop`](RingBuffer::pop),
//!   [`peek`](RingBuffer::peek), [`peek_newest`](RingBuffer::peek_newest),
//!   [`recent`](RingBuffer::recent),
//!   [`iter_chronological`](RingBuffer::iter_chronological),
//!   [`moving_average`](RingBuffer::moving_average) and
//!   [`rate_of_change`](RingBuffer::rate_of_change).
//! - **Storage order** (slot by slot, so the newest values can come before the
//!   oldest): [`iter`](RingBuffer::iter), [`find`](RingBuffer::find),
//!   [`for_each`](RingBuffer::for_each) and the `downsample` methods.
//!
//! The two are the same until the first overwrite.
//!
//! # Stability
//!
//! [`RingBufferConfig`] and [`OverflowMode`] are `#[non_exhaustive]`, so
//! downstream crates cannot build the config with a struct literal or match the
//! enum without a wildcard arm. Use the constructors and add a `_ =>` arm:
//!
//! ```compile_fail,E0639
//! use embedded_charts::data::ring_buffer::{OverflowMode, RingBufferConfig};
//!
//! let _config = RingBufferConfig {
//!     overflow_mode: OverflowMode::Overwrite,
//!     enable_events: false,
//!     preallocate: false,
//!     track_bounds: false,
//! };
//! ```
//!
//! ```
//! use embedded_charts::data::ring_buffer::{OverflowMode, RingBufferConfig};
//!
//! let config = RingBufferConfig::new().with_overflow_mode(OverflowMode::Reject);
//! assert_eq!(config.overflow_mode, OverflowMode::Reject);
//! ```
//!
//! ```compile_fail,E0004
//! use embedded_charts::data::ring_buffer::OverflowMode;
//!
//! fn name(m: OverflowMode) -> &'static str {
//!     match m {
//!         OverflowMode::Overwrite => "overwrite",
//!         OverflowMode::Reject => "reject",
//!         OverflowMode::Callback => "callback",
//!     }
//! }
//! ```
//!
//! ```
//! use embedded_charts::data::ring_buffer::OverflowMode;
//!
//! fn name(m: OverflowMode) -> &'static str {
//!     match m {
//!         OverflowMode::Overwrite => "overwrite",
//!         _ => "other",
//!     }
//! }
//! assert_eq!(name(OverflowMode::Overwrite), "overwrite");
//! ```

use crate::data::{DataPoint, Point2D};
use crate::error::{ChartError, ChartResult, DataError};
use heapless::Vec as HeaplessVec;

/// Configuration for ring buffer behavior
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct RingBufferConfig {
    /// Behavior when buffer is full
    pub overflow_mode: OverflowMode,
    /// Enable event notifications
    pub enable_events: bool,
    /// Pre-allocate full capacity
    pub preallocate: bool,
    /// Track min/max values for efficient bounds calculation
    pub track_bounds: bool,
}

/// Overflow behavior when buffer is full
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OverflowMode {
    /// Overwrite oldest data (default)
    Overwrite,
    /// Reject new data
    Reject,
    /// Trigger callback before overwriting
    Callback,
}

/// Event types for ring buffer notifications
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RingBufferEvent {
    /// New data added
    DataAdded,
    /// Data overwritten due to overflow
    DataOverwritten,
    /// Buffer became full
    BufferFull,
    /// Buffer became empty
    BufferEmpty,
    /// Bounds changed significantly
    BoundsChanged,
}

/// High-performance ring buffer optimized for real-time data
pub struct RingBuffer<T: DataPoint + Copy, const N: usize> {
    /// Internal storage using heapless Vec
    data: HeaplessVec<T, N>,
    /// Slot of the oldest value, which the next overwrite replaces.
    ///
    /// Invariant: 0 unless the buffer is full, so `data[write_pos..]` followed
    /// by `data[..write_pos]` is always in time order.
    write_pos: usize,
    /// Configuration
    config: RingBufferConfig,
    /// Cached bounds for fast access (only for Point2D)
    bounds: Option<DataBounds>,
    /// Event handler
    event_handler: Option<fn(RingBufferEvent)>,
    /// Performance counters
    stats: RingBufferStats,
}

/// Cached data bounds for efficient access
#[derive(Debug, Clone, Copy)]
struct DataBounds {
    min_x: f32,
    max_x: f32,
    min_y: f32,
    max_y: f32,
}

/// Performance statistics for the ring buffer
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct RingBufferStats {
    /// Total writes
    pub total_writes: u64,
    /// Total reads
    pub total_reads: u64,
    /// Overflow count
    pub overflow_count: u64,
    /// Peak usage
    pub peak_usage: usize,
}

impl RingBufferConfig {
    /// Creates a configuration with default values (same as [`Default::default`]).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `overflow_mode`.
    #[must_use]
    pub fn with_overflow_mode(mut self, overflow_mode: OverflowMode) -> Self {
        self.overflow_mode = overflow_mode;
        self
    }

    /// Sets `enable_events`.
    #[must_use]
    pub fn with_enable_events(mut self, enable_events: bool) -> Self {
        self.enable_events = enable_events;
        self
    }

    /// Sets `preallocate`.
    #[must_use]
    pub fn with_preallocate(mut self, preallocate: bool) -> Self {
        self.preallocate = preallocate;
        self
    }

    /// Sets `track_bounds`.
    #[must_use]
    pub fn with_track_bounds(mut self, track_bounds: bool) -> Self {
        self.track_bounds = track_bounds;
        self
    }
}

impl Default for RingBufferConfig {
    fn default() -> Self {
        Self {
            overflow_mode: OverflowMode::Overwrite,
            enable_events: false,
            preallocate: false,
            track_bounds: true,
        }
    }
}

impl<T: DataPoint + Copy, const N: usize> RingBuffer<T, N> {
    /// Create a new ring buffer with default configuration
    pub fn new() -> Self {
        Self::with_config(RingBufferConfig::default())
    }

    /// Create a new ring buffer with custom configuration
    pub fn with_config(config: RingBufferConfig) -> Self {
        let mut data = HeaplessVec::new();

        if config.preallocate {
            // Pre-fill to capacity to ensure allocation
            for _ in 0..N {
                if let Some(default) = Self::default_value() {
                    let _ = data.push(default);
                }
            }
            data.clear();
        }

        Self {
            data,
            write_pos: 0,
            config,
            bounds: None,
            event_handler: None,
            stats: RingBufferStats::default(),
        }
    }

    /// Get a default value for the type (if possible)
    fn default_value() -> Option<T> {
        // This is a placeholder - in practice we'd need a better way
        None
    }

    /// Set event handler for notifications
    pub fn set_event_handler(&mut self, handler: fn(RingBufferEvent)) {
        self.event_handler = Some(handler);
    }

    /// Push a new value into the ring buffer
    pub fn push(&mut self, value: T) -> ChartResult<()> {
        // A zero-capacity buffer can store nothing (and `% N` would divide by zero).
        if N == 0 {
            return Err(ChartError::DataError(DataError::BufferFull));
        }
        self.stats.total_writes += 1;

        if self.is_full() {
            match self.config.overflow_mode {
                OverflowMode::Reject => {
                    return Err(ChartError::DataError(DataError::BufferFull));
                }
                OverflowMode::Callback => {
                    self.trigger_event(RingBufferEvent::DataOverwritten);
                }
                OverflowMode::Overwrite => {
                    self.stats.overflow_count += 1;
                }
            }
        }

        // Handle buffer operations
        let was_empty = self.is_empty();

        if self.data.len() < N {
            // Buffer not full, just push
            self.data
                .push(value)
                .map_err(|_| ChartError::DataError(DataError::BufferFull))?;
        } else {
            // Buffer full, overwrite oldest
            self.data[self.write_pos] = value;
            self.write_pos = (self.write_pos + 1) % N;
        }

        // Update statistics
        if self.data.len() > self.stats.peak_usage {
            self.stats.peak_usage = self.data.len();
        }

        // Trigger events
        if was_empty {
            self.trigger_event(RingBufferEvent::DataAdded);
        }
        if self.is_full() {
            self.trigger_event(RingBufferEvent::BufferFull);
        }

        Ok(())
    }

    /// Push multiple values efficiently
    pub fn extend<I>(&mut self, iter: I) -> ChartResult<usize>
    where
        I: IntoIterator<Item = T>,
    {
        let mut count = 0;
        for value in iter {
            match self.push(value) {
                Ok(()) => count += 1,
                Err(_) if self.config.overflow_mode == OverflowMode::Reject => break,
                _ => {}
            }
        }
        Ok(count)
    }

    /// Pop the oldest value (time order) from the ring buffer
    ///
    /// After a wrap-around this re-orders the storage so that the remaining
    /// values are in time order again, which changes what the storage-order
    /// methods such as [`iter`](Self::iter) return. Takes O(N) time.
    pub fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }

        self.stats.total_reads += 1;

        // Bring the oldest value to the front, so that slot order is time order
        // while the buffer is not full.
        if self.write_pos != 0 {
            self.data.rotate_left(self.write_pos);
            self.write_pos = 0;
        }
        let value = self.data.remove(0);

        if self.is_empty() {
            self.trigger_event(RingBufferEvent::BufferEmpty);
            self.bounds = None; // Reset bounds when empty
        }

        Some(value)
    }

    /// Peek at the oldest value (time order) without removing it
    pub fn peek(&self) -> Option<&T> {
        self.data.get(self.write_pos)
    }

    /// Peek at the newest value (time order) without removing it
    pub fn peek_newest(&self) -> Option<&T> {
        // The newest value is in the slot before the oldest one.
        match self.write_pos {
            0 => self.data.last(),
            pos => self.data.get(pos - 1),
        }
    }

    /// Get an iterator over all values in the buffer, in storage order
    ///
    /// After a wrap-around the newest values can come before the oldest ones,
    /// and [`pop`](Self::pop) may re-order the storage. Use
    /// [`iter_chronological`](Self::iter_chronological) for time order.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.data.iter()
    }

    /// Get an iterator over all values in time order (oldest to newest)
    ///
    /// This properly handles the wrap-around case when the buffer is full
    pub fn iter_chronological(&self) -> ChronologicalIter<'_, T, N> {
        ChronologicalIter {
            buffer: self,
            index: 0,
        }
    }

    /// Get an iterator over the most recent n values, in time order (oldest of
    /// them first)
    ///
    /// Yields all values when `n` is larger than [`len`](Self::len).
    pub fn recent(&self, n: usize) -> impl Iterator<Item = &T> {
        let (newer, older) = self.data.split_at(self.write_pos);
        let skip = self.data.len().saturating_sub(n);
        older.iter().chain(newer).skip(skip)
    }

    /// Clear all data from the buffer
    pub fn clear(&mut self) {
        self.data.clear();
        self.write_pos = 0;
        self.bounds = None;

        self.trigger_event(RingBufferEvent::BufferEmpty);
    }

    /// Get the number of elements in the buffer
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Check if the buffer is empty
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Check if the buffer is full
    pub fn is_full(&self) -> bool {
        self.data.len() >= N
    }

    /// Get the capacity of the buffer
    pub fn capacity(&self) -> usize {
        N
    }

    /// Get remaining capacity
    pub fn remaining_capacity(&self) -> usize {
        N - self.data.len()
    }

    /// Get current bounds (if tracking is enabled and T is Point2D)
    pub fn bounds(&self) -> Option<crate::data::bounds::DataBounds<f32, f32>> {
        self.bounds.map(|b| crate::data::bounds::DataBounds {
            min_x: b.min_x,
            max_x: b.max_x,
            min_y: b.min_y,
            max_y: b.max_y,
        })
    }

    /// Get performance statistics
    pub fn stats(&self) -> &RingBufferStats {
        &self.stats
    }

    /// Reset performance statistics
    pub fn reset_stats(&mut self) {
        self.stats = RingBufferStats::default();
    }

    /// Apply a function to all elements in the buffer, in storage order (see
    /// [`iter`](Self::iter))
    pub fn for_each<F>(&self, mut f: F)
    where
        F: FnMut(&T),
    {
        for item in self.data.iter() {
            f(item);
        }
    }

    /// Find the first element in storage order (see [`iter`](Self::iter))
    /// matching a predicate
    ///
    /// After a wrap-around this is not necessarily the oldest match; use
    /// `iter_chronological().find(..)` for that.
    pub fn find<F>(&self, mut predicate: F) -> Option<&T>
    where
        F: FnMut(&T) -> bool,
    {
        self.data.iter().find(|item| predicate(item))
    }

    /// Trigger an event if handler is set
    fn trigger_event(&self, event: RingBufferEvent) {
        if self.config.enable_events {
            if let Some(handler) = self.event_handler {
                handler(event);
            }
        }
    }
}

impl<T: DataPoint + Copy, const N: usize> Default for RingBuffer<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// Specialized ring buffer for Point2D with additional features
pub type PointRingBuffer<const N: usize> = RingBuffer<Point2D, N>;

impl<const N: usize> RingBuffer<Point2D, N> {
    /// Update bounds for a Point2D value
    fn update_bounds_for_point(&mut self, point: &Point2D) {
        match &mut self.bounds {
            Some(bounds) => {
                let changed = point.x < bounds.min_x
                    || point.x > bounds.max_x
                    || point.y < bounds.min_y
                    || point.y > bounds.max_y;

                bounds.min_x = bounds.min_x.min(point.x);
                bounds.max_x = bounds.max_x.max(point.x);
                bounds.min_y = bounds.min_y.min(point.y);
                bounds.max_y = bounds.max_y.max(point.y);

                if changed {
                    self.trigger_event(RingBufferEvent::BoundsChanged);
                }
            }
            None => {
                self.bounds = Some(DataBounds {
                    min_x: point.x,
                    max_x: point.x,
                    min_y: point.y,
                    max_y: point.y,
                });
                self.trigger_event(RingBufferEvent::BoundsChanged);
            }
        }
    }

    /// Push a Point2D with bounds tracking
    pub fn push_point(&mut self, point: Point2D) -> ChartResult<()> {
        self.push(point)?;
        if self.config.track_bounds {
            self.update_bounds_for_point(&point);
        }
        Ok(())
    }

    /// Calculate moving average over the newest n points (time order, see
    /// [`recent`](Self::recent))
    pub fn moving_average(&self, window_size: usize) -> Option<Point2D> {
        let window_size = window_size.min(self.len());
        if window_size == 0 {
            return None;
        }

        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        let mut count = 0;

        for point in self.recent(window_size) {
            sum_x += point.x;
            sum_y += point.y;
            count += 1;
        }

        if count > 0 {
            Some(Point2D::new(sum_x / count as f32, sum_y / count as f32))
        } else {
            None
        }
    }

    /// Downsample data by taking every nth point, in storage order (see
    /// [`iter`](Self::iter))
    ///
    /// Returns the result by value; see [`downsample_into`](Self::downsample_into)
    /// to fill a caller-owned buffer instead.
    ///
    /// A factor of 0 means "no downsampling" (and would be `% 0`); it behaves
    /// like a factor of 1.
    pub fn downsample(&self, factor: usize) -> heapless::Vec<Point2D, N> {
        let mut result = heapless::Vec::new();
        self.downsample_into(factor, &mut result);
        result
    }

    /// Downsample into a caller-owned buffer, which is cleared first
    ///
    /// Same points and (storage) order as [`downsample`](Self::downsample), without
    /// returning a capacity-sized `Vec` by value. A factor of 0 means "no
    /// downsampling" and behaves like a factor of 1.
    pub fn downsample_into(&self, factor: usize, out: &mut heapless::Vec<Point2D, N>) {
        out.clear();
        for point in self.downsample_iter(factor) {
            let _ = out.push(point);
        }
    }

    /// Iterate over every nth point (storage order) without materialising it
    ///
    /// A factor of 0 means "no downsampling" and behaves like a factor of 1.
    pub fn downsample_iter(&self, factor: usize) -> impl Iterator<Item = Point2D> + '_ {
        // Factor 0 means "no downsampling" (and `% 0` would panic).
        let factor = factor.max(1);
        self.iter()
            .enumerate()
            .filter(move |(i, _)| i % factor == 0)
            .map(|(_, p)| *p)
    }

    /// Get the rate of change from the oldest to the newest point (time order)
    ///
    /// `None` when the buffer is empty or both points have the same `x`.
    pub fn rate_of_change(&self) -> Option<f32> {
        let oldest = self.peek()?;
        let newest = self.peek_newest()?;

        let dx = newest.x - oldest.x;
        if dx.abs() < f32::EPSILON {
            None
        } else {
            Some((newest.y - oldest.y) / dx)
        }
    }
}

/// Iterator that returns ring buffer elements in time order (oldest to newest)
pub struct ChronologicalIter<'a, T: DataPoint + Copy, const N: usize> {
    buffer: &'a RingBuffer<T, N>,
    index: usize,
}

impl<'a, T: DataPoint + Copy, const N: usize> Iterator for ChronologicalIter<'a, T, N> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.buffer.len() {
            return None;
        }

        // Start at the oldest value and wrap around at the end of the storage.
        let slot = (self.buffer.write_pos + self.index) % self.buffer.data.len();
        let item = self.buffer.data.get(slot);

        self.index += 1;
        item
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ring_buffer_basic() {
        let mut buffer: RingBuffer<Point2D, 5> = RingBuffer::new();

        assert!(buffer.is_empty());
        assert_eq!(buffer.len(), 0);
        assert_eq!(buffer.capacity(), 5);

        // Add some points
        buffer.push(Point2D::new(1.0, 2.0)).unwrap();
        buffer.push(Point2D::new(2.0, 3.0)).unwrap();

        assert_eq!(buffer.len(), 2);
        assert!(!buffer.is_empty());
        assert!(!buffer.is_full());

        // Check oldest and newest
        assert_eq!(buffer.peek().unwrap(), &Point2D::new(1.0, 2.0));
        assert_eq!(buffer.peek_newest().unwrap(), &Point2D::new(2.0, 3.0));
    }

    #[test]
    fn test_ring_buffer_overflow() {
        let config = RingBufferConfig::new().with_overflow_mode(OverflowMode::Overwrite);
        let mut buffer: RingBuffer<Point2D, 3> = RingBuffer::with_config(config);

        // Fill the buffer
        for i in 0..5 {
            buffer.push(Point2D::new(i as f32, i as f32)).unwrap();
        }

        assert_eq!(buffer.len(), 3);
        assert!(buffer.is_full());

        // Check that we have 3 values
        let values: heapless::Vec<Point2D, 3> = buffer.iter().copied().collect();
        assert_eq!(values.len(), 3);
        // Note: with our implementation, we might not maintain perfect FIFO order on overflow
        // but we ensure the buffer contains valid recent data
    }

    #[test]
    fn test_ring_buffer_reject_mode() {
        let config = RingBufferConfig::new().with_overflow_mode(OverflowMode::Reject);
        let mut buffer: RingBuffer<Point2D, 2> = RingBuffer::with_config(config);

        // Fill the buffer
        buffer.push(Point2D::new(1.0, 1.0)).unwrap();
        buffer.push(Point2D::new(2.0, 2.0)).unwrap();

        // This should fail
        let result = buffer.push(Point2D::new(3.0, 3.0));
        assert!(result.is_err());
        assert_eq!(buffer.len(), 2);
    }

    #[test]
    fn test_point_ring_buffer_features() {
        let mut buffer: PointRingBuffer<10> = PointRingBuffer::new();

        // Add some data
        for i in 0..5 {
            buffer.push(Point2D::new(i as f32, (i * 2) as f32)).unwrap();
        }

        // Test moving average
        let avg = buffer.moving_average(3).unwrap();
        assert_eq!(avg.x, 3.0); // (2 + 3 + 4) / 3
        assert_eq!(avg.y, 6.0); // (4 + 6 + 8) / 3

        // Test downsampling
        let downsampled = buffer.downsample(2);
        assert_eq!(downsampled.len(), 3); // Points at indices 0, 2, 4

        // Test rate of change
        let rate = buffer.rate_of_change().unwrap();
        assert_eq!(rate, 2.0); // dy/dx = 8/4 = 2
    }
}
