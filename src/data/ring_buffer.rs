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
//! # Events
//!
//! With [`RingBufferConfig::enable_events`] set, the handler given to
//! [`set_event_handler`](RingBuffer::set_event_handler) is told about every
//! change. One accepted value can cause several events, always in this order:
//!
//! 1. [`DataOverwritten`](RingBufferEvent::DataOverwritten): the buffer was
//!    full and the oldest value is being replaced
//!    ([`Overwrite`](OverflowMode::Overwrite) and
//!    [`Callback`](OverflowMode::Callback) mode).
//! 2. [`DataAdded`](RingBufferEvent::DataAdded): for every accepted value.
//! 3. [`BufferFull`](RingBufferEvent::BufferFull): only when this value made
//!    the buffer full, not for the overwrites that follow.
//! 4. [`BoundsChanged`](RingBufferEvent::BoundsChanged): see below.
//!
//! A value refused in [`Reject`](OverflowMode::Reject) mode causes no event.
//!
//! [`BoundsChanged`](RingBufferEvent::BoundsChanged) is sent, at most once per
//! value or call, whenever [`bounds`](RingBuffer::bounds) differs before and
//! after it (a NaN bound counts as equal to a NaN bound). This includes the
//! change to `None` when [`pop`](RingBuffer::pop) removes the last value or
//! [`clear`](RingBuffer::clear) drops the bounds. It is not sent when nothing
//! changed, for example by `pop` or `clear` on a buffer without bounds, or
//! with [`track_bounds`](RingBufferConfig::track_bounds) off.
//!
//! [`BufferEmpty`](RingBufferEvent::BufferEmpty) is sent when `pop` removes the
//! last value, and by every `clear`, also on a buffer that is already empty. It
//! comes before `BoundsChanged`.
//!
//! # Counters
//!
//! [`stats`](RingBuffer::stats) counts accepted values only. A refused push
//! (full buffer in `Reject` mode, or a capacity of 0) changes no counter, so
//! count the `Err` results if the number of refusals is needed.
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
    /// Has no effect: the storage for all `N` values is part of the buffer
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
    ///
    /// Behaves like `Overwrite`: both report
    /// [`DataOverwritten`](RingBufferEvent::DataOverwritten) to the event
    /// handler.
    Callback,
}

/// Event types for ring buffer notifications
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RingBufferEvent {
    /// New data added (every accepted value)
    DataAdded,
    /// Data overwritten due to overflow
    DataOverwritten,
    /// Buffer became full (not repeated while it stays full)
    BufferFull,
    /// Buffer became empty
    BufferEmpty,
    /// [`bounds`](RingBuffer::bounds) changed, also to `None`
    BoundsChanged,
}

/// High-performance ring buffer optimized for real-time data
pub struct RingBuffer<T: DataPoint + Copy, const N: usize> {
    /// Internal storage using heapless Vec
    data: HeaplessVec<T, N>,
    /// Slot of the oldest value, which the next overwrite replaces.
    ///
    /// Invariant: 0 unless the buffer is full, so `data[write_pos..]` followed
    /// by `data[..write_pos]` is always in time order. A `u32` keeps the struct
    /// free of padding on 64-bit targets; `with_config` checks that `N` fits.
    write_pos: u32,
    /// Configuration
    config: RingBufferConfig,
    /// Cached bounds for fast access (set by `push_point` only)
    bounds: Option<TrackedBounds<T>>,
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

impl DataBounds {
    /// Bounds of a single point
    fn of(point: &Point2D) -> Self {
        Self {
            min_x: point.x,
            max_x: point.x,
            min_y: point.y,
            max_y: point.y,
        }
    }

    /// Extend the bounds to `point`; a NaN coordinate is ignored
    fn include(&mut self, point: &Point2D) {
        self.min_x = self.min_x.min(point.x);
        self.max_x = self.max_x.max(point.x);
        self.min_y = self.min_y.min(point.y);
        self.max_y = self.max_y.max(point.y);
    }

    /// Extend the bounds to every point of `points`
    ///
    /// Not inlined, as a rescan calls it four times.
    #[inline(never)]
    fn include_all(&mut self, points: &[Point2D]) {
        for point in points {
            self.include(point);
        }
    }

    /// Whether `point` lies on one of the four bounds
    fn touches(&self, point: &Point2D) -> bool {
        same(self.min_x, point.x)
            || same(self.max_x, point.x)
            || same(self.min_y, point.y)
            || same(self.max_y, point.y)
    }

    /// Whether all four bounds are the same
    fn matches(&self, other: &Self) -> bool {
        same(self.min_x, other.min_x)
            && same(self.max_x, other.max_x)
            && same(self.min_y, other.min_y)
            && same(self.max_y, other.max_y)
    }
}

/// Equality in which NaN equals NaN: a bound is NaN while no tracked point has
/// a number in that coordinate.
fn same(a: f32, b: f32) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

/// `+0.0` for a zero of either sign, any other value unchanged.
///
/// Which zero `f32::min` and `f32::max` keep is unspecified and differs between
/// targets, so the sign of a cached bound depends on the target and on the
/// order of the points. Apply this wherever a cached bound leaves the buffer.
fn positive_zero(value: f32) -> f32 {
    value + 0.0
}

/// The bounds together with the way to recompute them.
///
/// `push` and `pop` are generic over the point type and cannot read `f32`
/// coordinates, so `push_point` stores the function that can. As the function
/// pointer is never null, `Option<TrackedBounds<T>>` needs no separate tag.
struct TrackedBounds<T> {
    cache: BoundsCache,
    /// See [`BoundsCache::rescan_after_removal`]
    rescan: fn(&mut BoundsCache, &T, &[T], usize) -> Option<bool>,
}

/// The bounds, and those of the newer points alone.
///
/// With the second set only the older points must be scanned when one of them
/// is removed. In a time series that is every overwrite, because the oldest
/// point has the smallest `x`.
struct BoundsCache {
    bounds: DataBounds,
    /// Bounds of every stored point but the `older` oldest ones; without
    /// meaning while `older` is 0, when `push_point` leaves it alone and the
    /// next rescan builds it afresh
    newer: DataBounds,
    /// Number of oldest points that `newer` leaves out. 0 when `newer` is not
    /// known, so that the next scan looks at every point.
    older: u32,
}

impl BoundsCache {
    /// Recompute the bounds if `removed` lay on them, and return whether they
    /// changed; else `None` (the bounds are still right and nothing is scanned).
    ///
    /// `removed` was the oldest value. `stored` are the slots without it, the
    /// oldest value in slot `oldest`; the newest may have been stored just now.
    fn rescan_after_removal(
        &mut self,
        removed: &Point2D,
        stored: &[Point2D],
        oldest: usize,
    ) -> Option<bool> {
        self.older = self.older.saturating_sub(1);
        // `front` is older than `wrapped`.
        let (wrapped, front) = stored.split_at(oldest);
        let newest = wrapped.last().or(front.last())?;
        if !self.bounds.touches(removed) {
            // `push` does not extend `bounds`, so `newer`, while it is in use,
            // has to cover the newest point here.
            if self.older != 0 {
                self.newer.include(newest);
            }
            return None;
        }

        let rebuild = self.older == 0;
        if rebuild {
            // Leaving out this many costs the fewest visits per removal: about
            // `len / older` for this scan and `older / 2` for the ones between.
            // It is never more than `len`.
            //
            // The square root is counted up, as `isqrt` links a table and, on
            // chips without a divider, a division. The scan is longer anyway.
            let mut older = 0;
            while (older + 1) * (older + 1) <= 2 * stored.len() {
                older += 1;
            }
            self.older = older as u32;
        }
        let in_front = front.len().min(self.older as usize);
        let (older_front, newer_front) = front.split_at(in_front);
        let (older_wrapped, newer_wrapped) = wrapped.split_at(self.older as usize - in_front);

        if rebuild {
            self.newer = DataBounds::of(newest);
            self.newer.include_all(newer_front);
            self.newer.include_all(newer_wrapped);
        } else {
            self.newer.include(newest);
        }
        let mut fresh = self.newer;
        fresh.include_all(older_front);
        fresh.include_all(older_wrapped);
        let changed = !fresh.matches(&self.bounds);
        self.bounds = fresh;
        Some(changed)
    }
}

/// Performance statistics for the ring buffer
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct RingBufferStats {
    /// Total writes (accepted values; a refused push is not one)
    pub total_writes: u64,
    /// Total reads
    pub total_reads: u64,
    /// Overflow count: values overwritten, in
    /// [`Overwrite`](OverflowMode::Overwrite) and
    /// [`Callback`](OverflowMode::Callback) mode
    pub overflow_count: u64,
    /// Peak usage: the largest length seen after a successful push. After
    /// [`reset_stats`](RingBuffer::reset_stats) it stays 0 until the next
    /// successful push, even if the buffer holds values.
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
        const {
            assert!(
                N as u64 <= u32::MAX as u64,
                "RingBuffer capacity must fit in u32"
            )
        };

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
    ///
    /// The value does not extend [`bounds`](Self::bounds); only
    /// [`push_point`](RingBuffer::push_point) does that. If it overwrites a point that
    /// lay on a bound, the bounds are recomputed from every stored point, and
    /// from then on they may include values added with `push` or
    /// [`extend`](Self::extend).
    pub fn push(&mut self, value: T) -> ChartResult<()> {
        if let Some(old) = self.store(value)? {
            self.rescan_bounds_without(&old);
        } else if let Some(tracked) = &mut self.bounds {
            // The bounds of the newer points do not cover the new value.
            tracked.cache.older = 0;
        }
        Ok(())
    }

    /// Store a value and return the one it overwrote, without touching the bounds
    fn store(&mut self, value: T) -> ChartResult<Option<T>> {
        // A zero-capacity buffer can store nothing (and `% N` would divide by zero).
        if N == 0 {
            return Err(ChartError::DataError(DataError::BufferFull));
        }

        let was_full = self.is_full();
        if was_full && self.config.overflow_mode == OverflowMode::Reject {
            return Err(ChartError::DataError(DataError::BufferFull));
        }
        self.stats.total_writes += 1;
        if was_full {
            self.stats.overflow_count += 1;
            self.trigger_event(RingBufferEvent::DataOverwritten);
        }

        // Handle buffer operations
        let mut evicted = None;

        if self.data.len() < N {
            // Buffer not full, just push
            self.data
                .push(value)
                .map_err(|_| ChartError::DataError(DataError::BufferFull))?;
        } else {
            // Buffer full, overwrite oldest
            let oldest = self.write_pos as usize;
            evicted = Some(core::mem::replace(&mut self.data[oldest], value));
            let next = oldest + 1;
            self.write_pos = if next == N { 0 } else { next as u32 };
        }

        // Update statistics
        if self.data.len() > self.stats.peak_usage {
            self.stats.peak_usage = self.data.len();
        }

        // Trigger events
        self.trigger_event(RingBufferEvent::DataAdded);
        if !was_full && self.is_full() {
            self.trigger_event(RingBufferEvent::BufferFull);
        }

        Ok(evicted)
    }

    /// Recompute the bounds if `removed`, which is no longer stored, lay on one
    /// of them; returns whether it did
    fn rescan_bounds_without(&mut self, removed: &T) -> bool {
        let Some(tracked) = &mut self.bounds else {
            return false;
        };
        let oldest = self.write_pos as usize;
        let Some(changed) = (tracked.rescan)(&mut tracked.cache, removed, &self.data, oldest)
        else {
            return false;
        };
        if changed {
            self.trigger_event(RingBufferEvent::BoundsChanged);
        }
        true
    }

    /// Push multiple values efficiently
    ///
    /// Treats the [`bounds`](Self::bounds) like [`push`](Self::push).
    ///
    /// Returns the number of values accepted, which is not the number stored at
    /// the end. In [`Overwrite`](OverflowMode::Overwrite) and
    /// [`Callback`](OverflowMode::Callback) mode the whole iterator is taken and
    /// the number can be larger than the capacity, because newer values evict
    /// older ones. In [`Reject`](OverflowMode::Reject) mode it stops at the
    /// first value that is refused and returns `Ok` with the count so far: no
    /// error is reported, that value is dropped, and nothing more is taken from
    /// the iterator. With a capacity of 0 every value is refused, so the result
    /// is `Ok(0)` in every mode.
    ///
    /// ```
    /// use embedded_charts::data::{OverflowMode, Point2D, RingBuffer, RingBufferConfig};
    ///
    /// let points = [1.0, 2.0, 3.0].map(|x| Point2D::new(x, x));
    ///
    /// let mut overwrite = RingBuffer::<Point2D, 2>::new();
    /// assert_eq!(overwrite.extend(points)?, 3);
    /// assert_eq!(overwrite.len(), 2);
    ///
    /// let config = RingBufferConfig::new().with_overflow_mode(OverflowMode::Reject);
    /// let mut reject = RingBuffer::<Point2D, 2>::with_config(config);
    /// assert_eq!(reject.extend(points)?, 2);
    /// assert_eq!(reject.len(), 2);
    /// # Ok::<(), embedded_charts::error::ChartError>(())
    /// ```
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
    /// methods such as [`iter`](Self::iter) return. If the value lay on one of
    /// the [`bounds`](Self::bounds), they are recomputed from the remaining
    /// values. Takes O(N) time.
    pub fn pop(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }

        self.stats.total_reads += 1;

        // Bring the oldest value to the front, so that slot order is time order
        // while the buffer is not full.
        if self.write_pos != 0 {
            self.data.rotate_left(self.write_pos as usize);
            self.write_pos = 0;
        }
        let value = self.data.remove(0);

        if self.is_empty() {
            let had_bounds = self.bounds.take().is_some();
            self.trigger_event(RingBufferEvent::BufferEmpty);
            if had_bounds {
                self.trigger_event(RingBufferEvent::BoundsChanged);
            }
        } else {
            self.rescan_bounds_without(&value);
        }

        Some(value)
    }

    /// Peek at the oldest value (time order) without removing it
    pub fn peek(&self) -> Option<&T> {
        self.data.get(self.write_pos as usize)
    }

    /// Peek at the newest value (time order) without removing it
    pub fn peek_newest(&self) -> Option<&T> {
        // The newest value is in the slot before the oldest one.
        match self.write_pos {
            0 => self.data.last(),
            pos => self.data.get(pos as usize - 1),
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
        let (newer, older) = self.data.split_at(self.write_pos as usize);
        let skip = self.data.len().saturating_sub(n);
        older.iter().chain(newer).skip(skip)
    }

    /// Clear all data from the buffer
    ///
    /// Sends [`BufferEmpty`](RingBufferEvent::BufferEmpty), also when the buffer
    /// is already empty, then
    /// [`BoundsChanged`](RingBufferEvent::BoundsChanged) if there were
    /// [`bounds`](Self::bounds) to drop.
    pub fn clear(&mut self) {
        self.data.clear();
        self.write_pos = 0;
        let had_bounds = self.bounds.take().is_some();

        self.trigger_event(RingBufferEvent::BufferEmpty);
        if had_bounds {
            self.trigger_event(RingBufferEvent::BoundsChanged);
        }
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
    ///
    /// If every point came in through [`push_point`](RingBuffer::push_point), these are
    /// exactly the bounds of the stored points: they shrink when a point on a
    /// bound is overwritten or popped. NaN coordinates are ignored; a bound is
    /// NaN only while no point has a number in that coordinate. A bound of zero
    /// is always `+0.0`, also if the points hold `-0.0`.
    ///
    /// Points added with [`push`](Self::push) or [`extend`](Self::extend) do
    /// not extend the bounds, so stored points can lie outside them. When a
    /// point on a bound is removed, the bounds are recomputed from every stored
    /// point, which then includes those. Use `push_point` only if the bounds
    /// must be exact.
    ///
    /// `None` when tracking is off, when the buffer is empty, or when no point
    /// came in through `push_point` since it was last empty.
    pub fn bounds(&self) -> Option<crate::data::bounds::DataBounds<f32, f32>> {
        self.bounds.as_ref().map(|tracked| {
            let kept = &tracked.cache.bounds;
            crate::data::bounds::DataBounds {
                min_x: positive_zero(kept.min_x),
                max_x: positive_zero(kept.max_x),
                min_y: positive_zero(kept.min_y),
                max_y: positive_zero(kept.max_y),
            }
        })
    }

    /// Get performance statistics
    pub fn stats(&self) -> &RingBufferStats {
        &self.stats
    }

    /// Reset performance statistics
    ///
    /// [`peak_usage`](RingBufferStats::peak_usage) stays 0 until the next
    /// successful push.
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
            Some(TrackedBounds { cache, .. }) => {
                let bounds = &mut cache.bounds;
                // Not `<` and `>`: those are false against a NaN bound, which
                // the first number replaces.
                let before = *bounds;
                bounds.include(point);
                // While `older` is 0, the next rescan builds `newer` afresh.
                if cache.older != 0 {
                    cache.newer.include(point);
                }

                if !bounds.matches(&before) {
                    self.trigger_event(RingBufferEvent::BoundsChanged);
                }
            }
            None => {
                self.bounds = Some(TrackedBounds {
                    cache: BoundsCache {
                        bounds: DataBounds::of(point),
                        newer: DataBounds::of(point),
                        older: 0,
                    },
                    rescan: BoundsCache::rescan_after_removal,
                });
                self.trigger_event(RingBufferEvent::BoundsChanged);
            }
        }
    }

    /// Push a Point2D with bounds tracking
    ///
    /// Extends [`bounds`](Self::bounds) to the point. If it overwrites a point
    /// that lay on a bound, the bounds are recomputed; with steadily increasing
    /// `x` that is every overwrite, because the oldest point has the smallest
    /// `x`. This looks at about `sqrt(2 * N)` points per overwrite on average;
    /// about one overwrite in `sqrt(2 * N)` looks at all of them. Overwrites by
    /// `push` and `extend` count here too, so a `push_point` among them can look
    /// at more points on average. A `push` or `extend` that refills the buffer
    /// after a [`pop`](Self::pop) makes the next recomputation look at every
    /// point, so taking turns with `pop`, `push` and `push_point` looks at all
    /// of them in each `push_point`. Turn `track_bounds` off if the bounds are
    /// not needed. See `bounds` for what happens to them when `push` or `extend`
    /// is used as well.
    pub fn push_point(&mut self, point: Point2D) -> ChartResult<()> {
        let evicted = self.store(point)?;
        // A rescan already includes the new point.
        let rescanned = evicted.is_some_and(|old| self.rescan_bounds_without(&old));
        if self.config.track_bounds && !rescanned {
            self.update_bounds_for_point(&point);
        }
        Ok(())
    }

    /// Calculate moving average over the newest n points (time order, see
    /// [`recent`](Self::recent))
    ///
    /// `x` and `y` are averaged separately. For finite values the result lies
    /// between the smallest and the largest value of the window, also where
    /// their sum does not fit in `f32`, and equal values give that value. An
    /// infinity in the window is the average, whatever the finite values are; a
    /// NaN or infinities of both signs give NaN.
    ///
    /// On ARM targets with the hard-float ABI and on 64-bit hosts the FPU does
    /// part of the work. That path relies on the default mode of the FPU: with
    /// flush-to-zero on, subnormal values would be read as 0.
    pub fn moving_average(&self, window_size: usize) -> Option<Point2D> {
        let window_size = window_size.min(self.len());
        if window_size == 0 {
            return None;
        }

        // The same points as `recent(window_size)`, oldest first, as two slices.
        let (wrapped, front) = self.data.split_at(self.write_pos as usize);
        let skip = self.len() - window_size;
        let older = &front[skip.min(front.len())..];
        let newer = &wrapped[skip.saturating_sub(front.len())..];
        let parts = [older, newer];
        Some(Point2D::new(
            window_mean::<HARDWARE_FLOAT>(parts, window_size, false),
            window_mean::<HARDWARE_FLOAT>(parts, window_size, true),
        ))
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
    /// The slope `(newest.y - oldest.y) / (newest.x - oldest.x)`. Any `x`
    /// difference other than zero counts, however small.
    ///
    /// `None` when
    /// - the buffer holds fewer than two points,
    /// - both points have the same `x`,
    /// - the `x` difference is not finite: either `x` is NaN or infinite, or
    ///   the difference overflows `f32`, as from `-f32::MAX` to `f32::MAX`, or
    /// - the slope is not finite: a `y` is NaN or infinite, or the quotient or
    ///   the `y` difference is too large for `f32`.
    pub fn rate_of_change(&self) -> Option<f32> {
        let oldest = self.peek()?;
        let newest = self.peek_newest()?;

        // With a single point both ends are the same, so `dx` is 0 or NaN.
        let dx = newest.x - oldest.x;
        if dx == 0.0 || !dx.is_finite() {
            return None;
        }
        Some((newest.y - oldest.y) / dx).filter(|rate| rate.is_finite())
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
        let slot = (self.buffer.write_pos as usize + self.index) % self.buffer.data.len();
        let item = self.buffer.data.get(slot);

        self.index += 1;
        item
    }
}

/// Whether `f32` arithmetic and division are instructions, as far as stable
/// Rust tells: ARM targets with the hard-float ABI and 64-bit hosts. It decides
/// only how [`window_mean`] calculates, not what it returns.
const HARDWARE_FLOAT: bool = cfg!(any(target_abi = "eabihf", target_pointer_width = "64"));

/// The mean of the `count` values of one coordinate (`y` or `x`), at least one.
///
/// The values are added as integers, in units of 1/128 of the last bit of the
/// largest one. That sum cannot overflow and is exact unless a value has bits
/// below the unit, which are cut off. Its mean is rounded to the nearest `f32`,
/// so it cannot leave the window. Without `FLOAT` there is no float code, which
/// is small and fast on chips without an FPU. With it an FPU cuts the values to
/// integers. Both give the same bits.
#[inline(never)]
fn window_mean<const FLOAT: bool>(parts: [&[Point2D]; 2], count: usize, y: bool) -> f32 {
    const FRACTION_BITS: u32 = f32::MANTISSA_DIGITS - 1;
    const IMPLICIT_BIT: u32 = 1 << FRACTION_BITS;
    let value_of = |point: &Point2D| if y { point.y } else { point.x };
    let exponent_of = |value: f32| value.to_bits() >> FRACTION_BITS & 0xFF;

    let mut largest = 1;
    let mut signs = u32::MAX;
    for part in parts {
        for point in part {
            let value = value_of(point);
            largest = largest.max(exponent_of(value));
            signs &= value.to_bits();
        }
    }
    if largest == 0xFF {
        // Finite values do not matter next to an infinity. A NaN or infinities
        // of both signs give NaN.
        let values = parts.into_iter().flatten().map(value_of);
        let mut decisive = values.filter(|value| !value.is_finite()).map(f32::to_bits);
        let first = decisive.next().unwrap_or_default();
        return if decisive.all(|bits| bits == first) {
            f32::from_bits(first)
        } else {
            f32::NAN
        };
    }

    // No unit below the smallest `f32`, of which all values are multiples.
    let extra_bits = (largest - 1).min(7);
    // One unit is `2^-shift`. Two factors, as `2^149` does not fit in an `f32`.
    let shift = (150 + extra_bits) as i32 - largest as i32;
    let power = |n: i32| f32::from_bits(((n + 127) as u32) << FRACTION_BITS);
    let (scale, scale_rest) = (power(shift.min(127)), power((shift - 127).max(0)));
    let mut sum = 0i64;
    for part in parts {
        for point in part {
            let value = value_of(point);
            let term = if FLOAT {
                // Exact, except for bits below the unit. Fits: at most 31 bits.
                (value * scale * scale_rest) as i32
            } else {
                let mut exponent = exponent_of(value);
                let mut fraction = value.to_bits() & (IMPLICIT_BIT - 1);
                if exponent == 0 {
                    exponent = 1; // zero or subnormal
                } else {
                    fraction |= IMPLICIT_BIT;
                }
                let size = (fraction << extra_bits)
                    .checked_shr(largest - exponent)
                    .unwrap_or(0) as i32;
                if value.is_sign_negative() {
                    -size
                } else {
                    size
                }
            };
            sum += i64::from(term);
        }
    }
    let sign = if sum < 0 { 1 << 31 } else { signs & 1 << 31 };
    if sum == 0 {
        return f32::from_bits(sign);
    }

    let mut rest = sum.unsigned_abs();
    let mut quotient = 0u32;
    // The exponent of `quotient` without its last bit, less one.
    let mut exponent = largest - extra_bits + 32;
    let divisor = (count as u64) << 32;
    if FLOAT && count <= 0xFFFF {
        // These chips also divide in hardware: 32 bits in two steps of 16. Both
        // numbers are shifted up first, so that `bits` has 31 or 32 bits.
        let up = rest.leading_zeros() - 1;
        let wide = (count as u32).leading_zeros() - 16;
        let short = (count as u32) << wide;
        rest <<= up;
        let high = (rest >> 32) as u32;
        let next = ((high % short) << 16) | (rest as u32 >> 16);
        let bits = ((high / short) << 16) | (next / short);
        // Keep what the loop below would find.
        let last = (largest - extra_bits + 16 + wide) as i32 - up as i32;
        let drop = (7 - bits.leading_zeros() as i32).max(-last) as u32;
        quotient = bits.checked_shr(drop).unwrap_or(0);
        exponent = last.wrapping_add_unsigned(drop) as u32;
        let lost = (next % short) | (rest as u32 & 0xFFFF);
        rest = u64::from(lost | u32::from(bits.trailing_zeros() < drop));
    }
    // Long division, one bit at a time, until there are the 24 bits of an `f32`
    // and one more, or the last bit is half the smallest `f32`.
    while quotient < 2 * IMPLICIT_BIT && exponent > 0 {
        exponent -= 1;
        rest <<= 1;
        quotient <<= 1;
        if rest >= divisor {
            rest -= divisor;
            quotient |= 1;
        }
    }
    // To the nearest, ties to even. A carry moves into the exponent.
    let fraction = quotient >> 1;
    let up = quotient & 1 & (fraction | u32::from(rest != 0));
    f32::from_bits(sign | ((exponent << FRACTION_BITS) + fraction + up))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The two ways to calculate a mean give the same bits on every target.
    #[test]
    fn window_mean_is_the_same_with_and_without_fpu() {
        let mut state = 1u32;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        for round in 0..60_000 {
            // All exponents, a few neighbouring ones, or the subnormal end.
            let (lowest, exponents) = match round % 4 {
                0 => (0, 255),
                1 => (next() % 246, 9),
                2 => (0, 3),
                _ => (next() % 255, 1),
            };
            let signs = [0, 1 << 31, 1 << 31][round % 3];
            let forced = [0, 1 << 31, 0][round % 3];
            let mut points = [Point2D::new(0.0, 0.0); 40];
            let points = &mut points[..next() as usize % 40 + 1];
            for point in points.iter_mut() {
                let mut value = || {
                    let exponent = lowest + next() % exponents;
                    let bits = next();
                    f32::from_bits((bits & signs) | forced | (exponent << 23) | (bits & 0x7F_FFFF))
                };
                *point = Point2D::new(value(), value());
            }
            let count = points.len();
            let parts = points.split_at(next() as usize % (count + 1));
            for y in [false, true] {
                let float = window_mean::<true>([parts.0, parts.1], count, y);
                let integer = window_mean::<false>([parts.0, parts.1], count, y);
                assert_eq!(float.to_bits(), integer.to_bits(), "{points:?}");
                assert!(float.is_finite());
            }
        }
    }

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

    /// An overwrite on a bound must not look at every point. The point changed
    /// behind the buffer's back is one that only a full scan would find.
    #[test]
    fn overwrites_in_a_time_series_do_not_scan_every_point() {
        let mut buffer = PointRingBuffer::<64>::new();
        for i in 0..65 {
            buffer.push_point(Point2D::new(i as f32, 0.0)).unwrap();
        }
        buffer.data[40].y = 99.0;
        buffer.push_point(Point2D::new(65.0, 0.0)).unwrap();
        let bounds = buffer.bounds().unwrap();
        assert_eq!((bounds.min_x, bounds.max_x), (2.0, 65.0));
        assert_eq!(bounds.max_y, 0.0);
    }

    /// `push_point` documents about `sqrt(2 * N)` visited points per overwrite
    /// of a time series. A point is visited if a change to it, made behind the
    /// buffer's back, shows in the bounds.
    #[test]
    fn overwrites_in_a_time_series_visit_few_points_on_average() {
        const N: usize = 64;
        const OVERWRITES: usize = 2 * N;
        let point = |i: usize| Point2D::new(i as f32, 0.0);
        let mut visits = 0;
        for overwrite in 0..OVERWRITES {
            for slot in 0..N {
                let mut buffer = PointRingBuffer::<N>::new();
                for i in 0..N + overwrite {
                    buffer.push_point(point(i)).unwrap();
                }
                if slot == buffer.write_pos as usize {
                    continue; // the point that is overwritten
                }
                buffer.data[slot].y = 99.0;
                buffer.push_point(point(N + overwrite)).unwrap();
                visits += usize::from(buffer.bounds().unwrap().max_y == 99.0);
            }
        }
        let limit = OVERWRITES as f32 * ((2 * N) as f32).sqrt();
        assert!(visits as f32 <= limit, "{visits} visits, limit {limit}");
    }
}
