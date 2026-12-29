//! Fixed-capacity sliding window and its memory statistics.
//!
//! Internal module (docs/API_REVIEW.md, section 15). [`MemoryStats`] is public
//! as `data::streaming::MemoryStats`.
//!
//! # Stability
//!
//! [`MemoryStats`] is `#[non_exhaustive]`: code outside the crate cannot build
//! it with a struct literal.
//!
//! ```compile_fail,E0639
//! use embedded_charts::data::streaming::MemoryStats;
//!
//! let _ = MemoryStats {
//!     total_allocated: 1,
//!     used: 0,
//!     available: 1,
//!     peak_usage: 0,
//! };
//! ```
//!
//! Use the constructor instead:
//!
//! ```
//! use embedded_charts::data::streaming::MemoryStats;
//!
//! let stats = MemoryStats::new(1024);
//! assert_eq!(stats.total_allocated, 1024);
//! ```

use heapless::Vec;

/// Memory usage statistics for monitoring
///
/// The values are not measured. They are the numbers given to
/// [`new`](Self::new) and [`update_usage`](Self::update_usage). The statistics
/// of a streaming buffer are in bytes and count its point slots only (items
/// times the size of one item), not the whole buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct MemoryStats {
    /// The total given to [`new`](Self::new); nothing is allocated. For a
    /// streaming buffer: the bytes of all its point slots.
    pub total_allocated: usize,
    /// The value last given to [`update_usage`](Self::update_usage). For a
    /// streaming buffer: the bytes of the points stored now. The empty slots
    /// stay reserved.
    pub used: usize,
    /// `total_allocated - used`, or 0 if `used` is larger
    pub available: usize,
    /// Largest `used` value since the statistics were created
    pub peak_usage: usize,
}

impl MemoryStats {
    /// Create new memory statistics
    pub const fn new(total: usize) -> Self {
        Self {
            total_allocated: total,
            used: 0,
            available: total,
            peak_usage: 0,
        }
    }

    /// Update memory usage
    pub fn update_usage(&mut self, used: usize) {
        self.used = used;
        self.available = self.total_allocated.saturating_sub(used);
        if used > self.peak_usage {
            self.peak_usage = used;
        }
    }

    /// Get memory utilization as a percentage
    ///
    /// 0.0 if `total_allocated` is 0, whatever `used` is. Otherwise exactly
    /// 100.0 if `used` equals `total_allocated`, and above 100.0 only if
    /// `used` is larger.
    pub fn utilization_percent(&self) -> f32 {
        if self.total_allocated == 0 {
            return 0.0;
        }
        // Rounding takes some full or nearly full sizes from about 5 MB to
        // 100.00001 or 99.99999.
        if self.used == self.total_allocated {
            return 100.0;
        }
        let percent = (self.used as f32 * 100.0) / self.total_allocated as f32;
        if self.used < self.total_allocated {
            percent.min(100.0)
        } else {
            percent
        }
    }

    /// Check if memory usage is above a threshold
    pub fn is_above_threshold(&self, threshold_percent: f32) -> bool {
        self.utilization_percent() > threshold_percent
    }
}

/// Sliding window buffer for real-time data, with memory statistics
#[derive(Debug, Clone)]
pub struct ManagedSlidingWindow<T: Copy, const N: usize> {
    /// Occupied slots only; `len()` is the item count. Once full, `head`
    /// is the next slot to overwrite (and the oldest item).
    buffer: Vec<T, N>,
    head: usize,
    full: bool,
    memory_stats: MemoryStats,
}

impl<T: Copy, const N: usize> ManagedSlidingWindow<T, N> {
    /// Create a new managed sliding window
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            head: 0,
            full: false,
            memory_stats: MemoryStats::new(N * core::mem::size_of::<T>()),
        }
    }

    /// Reset the window in place to the state of a fresh [`new`](Self::new)
    /// window: no items, and memory statistics as new (`peak_usage` is reset
    /// too, unlike [`clear`](Self::clear)).
    ///
    /// Same result as `*self = Self::new()`, but no full-capacity temporary
    /// window is built on the stack and moved in.
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.head = 0;
        self.full = false;
        self.memory_stats = MemoryStats::new(N * core::mem::size_of::<T>());
    }

    /// Push a new item into the window
    ///
    /// A window of capacity 0 holds nothing: the item is dropped.
    pub fn push(&mut self, item: T) {
        if N == 0 {
            return;
        }
        if self.full {
            // Overwriting old data, memory usage stays the same
            self.buffer[self.head] = item;
            self.head = (self.head + 1) % N;
        } else {
            // N > 0 here, so not full implies buffer.len() < N and this cannot
            // fail.
            let _ = self.buffer.push(item);
            self.head = (self.head + 1) % N;
            if self.buffer.len() == N {
                self.full = true;
            }
            self.update_memory_stats();
        }
    }

    /// Get the current number of items
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Check if the window is empty
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Check if the window is full (the next push overwrites the oldest item)
    pub fn is_full(&self) -> bool {
        self.full
    }

    /// Get memory statistics
    pub fn memory_stats(&self) -> &MemoryStats {
        &self.memory_stats
    }

    /// Clear all data
    pub fn clear(&mut self) {
        self.buffer.clear();
        self.head = 0;
        self.full = false;
        self.update_memory_stats();
    }

    /// Get an iterator over the current items
    pub fn iter(&self) -> impl Iterator<Item = T> + '_ {
        let start_idx = if self.full { self.head } else { 0 };
        let len = self.buffer.len();

        (0..len).map(move |i| self.buffer[(start_idx + i) % N])
    }

    /// Update memory statistics
    fn update_memory_stats(&mut self) {
        let used = self.buffer.len() * core::mem::size_of::<T>();
        self.memory_stats.update_usage(used);
    }
}

impl<T: Copy, const N: usize> Default for ManagedSlidingWindow<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

// The storage, window and stats tests moved here from `tests/` when the module
// became private. `full` is the private flag behind the wrap-around.
#[cfg(test)]
mod tests {
    use super::{ManagedSlidingWindow, MemoryStats};
    use std::vec::Vec;

    fn items<const N: usize>(w: &ManagedSlidingWindow<u32, N>) -> std::vec::Vec<u32> {
        w.iter().collect()
    }

    #[test]
    fn push_order_before_full() {
        let mut w = ManagedSlidingWindow::<u32, 4>::new();
        assert!(w.is_empty());
        assert_eq!(items(&w), std::vec::Vec::<u32>::new());
        w.push(1);
        w.push(2);
        w.push(3);
        assert_eq!(w.len(), 3);
        assert!(!w.full);
        assert_eq!(items(&w), std::vec![1, 2, 3]);
    }

    #[test]
    fn wrap_around_keeps_newest_in_order() {
        let mut w = ManagedSlidingWindow::<u32, 4>::new();
        for i in 1..=4 {
            w.push(i);
        }
        assert!(w.full);
        assert_eq!(items(&w), std::vec![1, 2, 3, 4]);
        w.push(5);
        assert_eq!(w.len(), 4);
        assert_eq!(items(&w), std::vec![2, 3, 4, 5]);
        for i in 6..=11 {
            w.push(i);
        }
        assert_eq!(w.len(), 4);
        assert_eq!(items(&w), std::vec![8, 9, 10, 11]);
        assert!(w.full);
    }

    #[test]
    fn memory_stats_used_peak_total() {
        let mut w = ManagedSlidingWindow::<u32, 4>::new();
        assert_eq!(w.memory_stats().total_allocated, 16);
        assert_eq!(w.memory_stats().used, 0);
        w.push(1);
        w.push(2);
        assert_eq!(w.memory_stats().used, 8);
        for i in 3..=10 {
            w.push(i);
        }
        assert_eq!(w.memory_stats().used, 16);
        assert_eq!(w.memory_stats().peak_usage, 16);
        assert_eq!(w.memory_stats().total_allocated, 16);
        w.clear();
        assert_eq!(w.memory_stats().used, 0);
        assert_eq!(w.memory_stats().peak_usage, 16);
    }

    #[test]
    fn clear_then_push() {
        let mut w = ManagedSlidingWindow::<u32, 3>::new();
        for i in 1..=5 {
            w.push(i);
        }
        w.clear();
        assert!(w.is_empty());
        assert!(!w.full);
        assert_eq!(w.len(), 0);
        assert_eq!(items(&w), std::vec::Vec::<u32>::new());
        w.push(10);
        w.push(20);
        assert_eq!(items(&w), std::vec![10, 20]);
        assert_eq!(w.len(), 2);
        w.push(30);
        w.push(40);
        assert_eq!(items(&w), std::vec![20, 30, 40]);
    }

    #[test]
    fn old_items_not_visible_after_clear() {
        let mut w = ManagedSlidingWindow::<u32, 4>::new();
        for i in 1..=4 {
            w.push(i);
        }
        w.clear();
        // Iteration must never expose stale slots, also while refilling.
        assert_eq!(w.iter().count(), 0);
        w.push(99);
        assert_eq!(items(&w), std::vec![99]);
        assert_eq!(w.iter().nth(1), None);
    }

    #[test]
    fn memory_stats_exact_fields() {
        let mut s = MemoryStats::new(100);
        assert_eq!(
            (s.total_allocated, s.used, s.available, s.peak_usage),
            (100, 0, 100, 0)
        );
        s.update_usage(40);
        assert_eq!((s.used, s.available, s.peak_usage), (40, 60, 40));
        s.update_usage(10);
        assert_eq!((s.used, s.available, s.peak_usage), (10, 90, 40));
        // Over-use saturates available at zero and raises the peak.
        s.update_usage(150);
        assert_eq!((s.used, s.available, s.peak_usage), (150, 0, 150));
        assert_eq!(s.utilization_percent(), 150.0);
        // Zero total: utilization is 0 and never above a threshold >= 0.
        let z = MemoryStats::new(0);
        assert_eq!(z.utilization_percent(), 0.0);
        assert!(!z.is_above_threshold(0.0));
        // Threshold comparison is strict.
        let mut h = MemoryStats::new(200);
        h.update_usage(100);
        assert_eq!(h.utilization_percent(), 50.0);
        assert!(!h.is_above_threshold(50.0));
        assert!(h.is_above_threshold(49.9));
        assert_eq!(h, h);
    }

    #[test]
    fn sliding_window_fill_wrap_order_and_stats() {
        let sz = core::mem::size_of::<u32>();
        let mut w = ManagedSlidingWindow::<u32, 3>::new();
        assert!(w.is_empty() && !w.full);
        assert_eq!(*w.memory_stats(), MemoryStats::new(3 * sz));
        w.push(1);
        w.push(2);
        assert_eq!(w.len(), 2);
        assert!(!w.full);
        assert_eq!(w.iter().collect::<Vec<_>>(), [1, 2]);
        assert_eq!(w.memory_stats().used, 2 * sz);
        w.push(3);
        assert!(w.full);
        assert_eq!(w.iter().collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(w.memory_stats().used, 3 * sz);
        // Wrap-around: oldest overwritten, order stays oldest -> newest.
        w.push(4);
        assert_eq!(w.iter().collect::<Vec<_>>(), [2, 3, 4]);
        w.push(5);
        w.push(6);
        w.push(7);
        assert_eq!(w.iter().collect::<Vec<_>>(), [5, 6, 7]);
        assert_eq!(w.len(), 3);
        let st = *w.memory_stats();
        assert_eq!((st.used, st.available, st.peak_usage), (3 * sz, 0, 3 * sz));
    }

    #[test]
    fn sliding_window_clear_resets_but_keeps_peak() {
        let sz = core::mem::size_of::<u16>();
        let mut w = ManagedSlidingWindow::<u16, 4>::new();
        for i in 0..6 {
            w.push(i);
        }
        assert_eq!(w.iter().collect::<Vec<_>>(), [2, 3, 4, 5]);
        w.clear();
        assert!(w.is_empty() && !w.full);
        assert_eq!(w.len(), 0);
        assert_eq!(w.iter().count(), 0);
        let st = *w.memory_stats();
        assert_eq!((st.total_allocated, st.used), (4 * sz, 0));
        assert_eq!((st.available, st.peak_usage), (4 * sz, 4 * sz));
        // Refill from scratch: order restarts from slot 0.
        w.push(10);
        w.push(11);
        assert_eq!(w.iter().collect::<Vec<_>>(), [10, 11]);
        for v in 12..16 {
            w.push(v);
        }
        assert_eq!(w.iter().collect::<Vec<_>>(), [12, 13, 14, 15]);
        // Clear on a partial window.
        let mut p = ManagedSlidingWindow::<u16, 4>::default();
        p.push(1);
        p.clear();
        assert_eq!(p.memory_stats().used, 0);
        assert_eq!(p.memory_stats().peak_usage, sz);
    }

    #[test]
    fn sliding_window_single_slot() {
        let mut w = ManagedSlidingWindow::<i8, 1>::new();
        w.push(1);
        assert!(w.full);
        w.push(2);
        assert_eq!(w.iter().collect::<Vec<_>>(), [2]);
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn memory_stats_edge_cases() {
        // Test with zero total allocation
        let stats = MemoryStats::new(0);
        assert_eq!(stats.total_allocated, 0);
        assert_eq!(stats.utilization_percent(), 0.0);
        assert!(!stats.is_above_threshold(50.0));

        // Test update_usage with various values
        let mut stats = MemoryStats::new(1000);

        // Initial state
        assert_eq!(stats.peak_usage, 0);

        // First update
        stats.update_usage(500);
        assert_eq!(stats.used, 500);
        assert_eq!(stats.available, 500);
        assert_eq!(stats.peak_usage, 500);

        // Update with lower value - peak should remain
        stats.update_usage(300);
        assert_eq!(stats.used, 300);
        assert_eq!(stats.available, 700);
        assert_eq!(stats.peak_usage, 500);

        // Update with higher value - peak should update
        stats.update_usage(800);
        assert_eq!(stats.used, 800);
        assert_eq!(stats.available, 200);
        assert_eq!(stats.peak_usage, 800);

        // Test saturating subtraction (usage > total)
        stats.update_usage(1200);
        assert_eq!(stats.used, 1200);
        assert_eq!(stats.available, 0); // Should saturate at 0
        assert_eq!(stats.peak_usage, 1200);
    }

    #[test]
    fn memory_stats_threshold_checks() {
        let mut stats = MemoryStats::new(1000);

        stats.update_usage(0);
        assert!(!stats.is_above_threshold(0.0));

        stats.update_usage(250);
        assert!(!stats.is_above_threshold(25.0));
        assert!(stats.is_above_threshold(24.9));

        stats.update_usage(750);
        assert!(!stats.is_above_threshold(75.0));
        assert!(stats.is_above_threshold(74.9));

        stats.update_usage(1000);
        assert!(!stats.is_above_threshold(100.0));
        assert!(stats.is_above_threshold(99.9));
    }

    #[test]
    fn managed_sliding_window_comprehensive() {
        let mut window: ManagedSlidingWindow<u32, 5> = ManagedSlidingWindow::new();

        // Test initial state
        assert_eq!(window.len(), 0);
        assert!(window.is_empty());
        assert!(!window.full);

        // Test pushing items
        window.push(10);
        assert_eq!(window.len(), 1);
        assert!(!window.is_empty());
        assert!(!window.full);

        window.push(20);
        window.push(30);
        window.push(40);
        assert_eq!(window.len(), 4);
        assert!(!window.full);

        // Fill the window
        window.push(50);
        assert_eq!(window.len(), 5);
        assert!(window.full);

        // Test overwriting when full
        let stats_before = window.memory_stats().used;
        window.push(60);
        assert_eq!(window.len(), 5);
        assert!(window.full);
        // Memory usage should remain the same when overwriting
        assert_eq!(window.memory_stats().used, stats_before);

        // Verify the correct items are in the window
        let items: heapless::Vec<u32, 5> = window.iter().collect();
        assert_eq!(items.as_slice(), &[20, 30, 40, 50, 60]);

        // Test clear
        window.clear();
        assert_eq!(window.len(), 0);
        assert!(window.is_empty());
        assert!(!window.full);
        assert_eq!(window.memory_stats().used, 0);
    }

    #[test]
    fn managed_sliding_window_iterator_edge_cases() {
        let mut window: ManagedSlidingWindow<i32, 4> = ManagedSlidingWindow::new();

        // Test iterator on empty window
        let empty_items: heapless::Vec<i32, 4> = window.iter().collect();
        assert_eq!(empty_items.len(), 0);

        // Test iterator with partial fill
        window.push(1);
        window.push(2);
        let partial_items: heapless::Vec<i32, 4> = window.iter().collect();
        assert_eq!(partial_items.as_slice(), &[1, 2]);

        // Test iterator after wrapping
        window.push(3);
        window.push(4);
        window.push(5); // This wraps around
        window.push(6); // This too
        let wrapped_items: heapless::Vec<i32, 4> = window.iter().collect();
        assert_eq!(wrapped_items.as_slice(), &[3, 4, 5, 6]);
    }

    #[test]
    fn managed_sliding_window_memory_tracking() {
        let mut window: ManagedSlidingWindow<u64, 10> = ManagedSlidingWindow::new();

        let item_size = core::mem::size_of::<u64>();
        let total_capacity = 10 * item_size;

        assert_eq!(window.memory_stats().total_allocated, total_capacity);
        assert_eq!(window.memory_stats().used, 0);

        // Add items and check memory usage
        for i in 0..5 {
            window.push(i);
            assert_eq!(window.memory_stats().used, (i + 1) as usize * item_size);
        }

        // Fill completely
        for i in 5..10 {
            window.push(i);
        }
        assert_eq!(window.memory_stats().used, 10 * item_size);

        // Overwrite shouldn't increase memory usage
        window.push(100);
        assert_eq!(window.memory_stats().used, 10 * item_size);
    }

    #[test]
    fn managed_sliding_window_default() {
        let window: ManagedSlidingWindow<f32, 8> = ManagedSlidingWindow::default();
        assert_eq!(window.len(), 0);
        assert!(window.is_empty());
        assert!(!window.full);
    }

    #[test]
    fn memory_stats_utilization_calculations() {
        let mut stats = MemoryStats::new(1000);

        // Test various utilization levels
        stats.update_usage(0);
        assert_eq!(stats.utilization_percent(), 0.0);

        stats.update_usage(250);
        assert!((stats.utilization_percent() - 25.0).abs() < 0.001);

        stats.update_usage(500);
        assert!((stats.utilization_percent() - 50.0).abs() < 0.001);

        stats.update_usage(750);
        assert!((stats.utilization_percent() - 75.0).abs() < 0.001);

        stats.update_usage(1000);
        assert!((stats.utilization_percent() - 100.0).abs() < 0.001);

        // Test over-utilization
        stats.update_usage(1500);
        assert!((stats.utilization_percent() - 150.0).abs() < 0.001);
    }

    fn same_window<const N: usize>(
        a: &ManagedSlidingWindow<i32, N>,
        b: &ManagedSlidingWindow<i32, N>,
    ) {
        assert!(a.iter().eq(b.iter()));
        assert_eq!(a.len(), b.len());
        assert_eq!(a.is_empty(), b.is_empty());
        assert_eq!(a.full, b.full);
        assert_eq!(a.memory_stats(), b.memory_stats());
    }

    fn window_case<const N: usize>(dirty: usize, after: usize) {
        let mut reset = ManagedSlidingWindow::<i32, N>::new();
        for i in 0..dirty {
            reset.push(1000 + i as i32);
        }
        reset.reset();
        let mut fresh = ManagedSlidingWindow::<i32, N>::new();
        same_window(&reset, &fresh);
        for i in 0..after {
            reset.push(i as i32 * 3 - 7);
            fresh.push(i as i32 * 3 - 7);
            same_window(&reset, &fresh);
        }
    }

    #[test]
    fn is_full_only_at_capacity_until_clear_or_reset() {
        fn run<const N: usize>() {
            let mut w = ManagedSlidingWindow::<u32, N>::new();
            for round in 0..2 {
                for i in 0..2 * N {
                    assert_eq!(w.is_full(), i >= N, "N={N}, round {round}, push {i}");
                    w.push(i as u32);
                }
                assert!(w.is_full());
                if round == 0 {
                    w.clear();
                } else {
                    w.reset();
                }
                assert!(!w.is_full());
            }
        }
        run::<1>();
        run::<2>();
        run::<5>();
    }

    #[test]
    fn window_reset_equals_new() {
        for dirty in [0, 1, 3, 4, 5, 9] {
            for after in [0, 1, 2, 4, 5, 11] {
                window_case::<4>(dirty, after);
                window_case::<1>(dirty, after);
            }
        }
        window_case::<256>(384, 300);
    }

    #[test]
    fn window_reset_also_resets_peak_unlike_clear() {
        let mut w = ManagedSlidingWindow::<i32, 4>::new();
        for i in 0..4 {
            w.push(i);
        }
        let mut cleared = w.clone();
        cleared.clear();
        w.reset();
        assert_eq!(
            w.memory_stats(),
            ManagedSlidingWindow::<i32, 4>::new().memory_stats()
        );
        assert_eq!(w.memory_stats().peak_usage, 0);
        // `clear` keeps the peak: the two paths differ only there.
        assert_eq!(cleared.memory_stats().peak_usage, 16);
        assert!(w.iter().eq(cleared.iter()));
    }

    #[test]
    fn window_reset_zero_capacity() {
        let mut w = ManagedSlidingWindow::<i32, 0>::new();
        w.reset();
        same_window(&w, &ManagedSlidingWindow::<i32, 0>::new());
    }
}
