//! Behaviour of the managed sliding window and `MemoryStats` (`src/memory.rs`),
//! seen through the public API.
//!
//! The window itself is private. It is reached through
//! `UnifiedStreamingBuffer<N>` (any `N`, with memory statistics) and through
//! `animation::StreamingAnimator` (`N = 100`, no memory threshold in front of
//! the window). The buffer tests set `memory_threshold` explicitly, so they do
//! not depend on its default.
//!
//! The module exists only with the `animations` feature.

#![cfg(feature = "animations")]

use std::collections::VecDeque;
use std::mem::size_of;

use embedded_charts::animation::StreamingAnimator;
use embedded_charts::data::streaming::{MemoryStats, StreamingConfig, UnifiedStreamingBuffer};
use embedded_charts::data::Point2D;
use embedded_charts::error::{ChartError, DataError};

const ITEM: usize = size_of::<Point2D>();
const BUFFER_FULL: ChartError = ChartError::DataError(DataError::BufferFull);

fn pt(i: usize) -> Point2D {
    Point2D::new(i as f32, -(i as f32))
}

fn config(memory_threshold: f32) -> StreamingConfig {
    StreamingConfig::new().with_memory_threshold(memory_threshold)
}

/// A buffer whose threshold never refuses a push.
fn wrapping<const N: usize>() -> UnifiedStreamingBuffer<N> {
    UnifiedStreamingBuffer::with_config(config(100.0))
}

fn fields(s: &MemoryStats) -> (usize, usize, usize, usize) {
    (s.total_allocated, s.used, s.available, s.peak_usage)
}

// ---------------------------------------------------- window: order and size

/// What the window must hold: the last `N` items, oldest first.
struct Model<const N: usize> {
    items: VecDeque<Point2D>,
    /// Largest item count since construction or reset (`clear` keeps it).
    peak: usize,
    next: usize,
}

impl<const N: usize> Model<N> {
    fn new() -> Self {
        Self {
            items: VecDeque::new(),
            peak: 0,
            next: 0,
        }
    }

    fn push(&mut self, buffer: &mut UnifiedStreamingBuffer<N>) {
        let point = pt(self.next);
        self.next += 1;
        assert_eq!(buffer.push(point), Ok(()));
        if self.items.len() == N {
            self.items.pop_front();
        }
        self.items.push_back(point);
        self.peak = self.peak.max(self.items.len());
        self.check(buffer);
    }

    fn check(&self, buffer: &UnifiedStreamingBuffer<N>) {
        let len = self.items.len();
        assert_eq!(buffer.len(), len, "N={N}, push {}", self.next);
        assert_eq!(buffer.is_empty(), len == 0);
        assert!(
            buffer.data().eq(self.items.iter().copied()),
            "order, N={N}, push {}",
            self.next
        );
        assert_eq!(
            fields(buffer.memory_stats()),
            (N * ITEM, len * ITEM, (N - len) * ITEM, self.peak * ITEM),
            "stats, N={N}, push {}",
            self.next
        );
    }
}

fn several_wraps<const N: usize>() {
    let mut buffer = wrapping::<N>();
    let mut model = Model::<N>::new();
    model.check(&buffer);
    for _ in 0..4 * N + 1 {
        model.push(&mut buffer);
    }
}

#[test]
fn buffer_order_size_and_stats_over_several_wraps() {
    several_wraps::<1>();
    several_wraps::<2>();
    several_wraps::<3>();
    several_wraps::<5>();
    several_wraps::<64>();
}

/// Clears after `before` pushes, then pushes through more wraps. `before`
/// covers every write position of a partial, a full and a wrapped window.
fn clear_after<const N: usize>(before: usize) {
    let mut buffer = wrapping::<N>();
    let mut model = Model::<N>::new();
    for _ in 0..before {
        model.push(&mut buffer);
    }
    // Twice in a row is the same as once.
    for _ in 0..2 {
        buffer.clear();
        model.items.clear();
        model.check(&buffer);
    }
    for _ in 0..3 * N + 1 {
        model.push(&mut buffer);
    }
}

#[test]
fn buffer_clear_in_any_state_then_push() {
    for before in 0..=11 {
        clear_after::<1>(before);
        clear_after::<4>(before);
        clear_after::<5>(before);
    }
}

fn reset_after<const N: usize>(before: usize) {
    let mut buffer = wrapping::<N>();
    let mut model = Model::<N>::new();
    for _ in 0..before {
        model.push(&mut buffer);
    }
    buffer.reset_with_config(config(100.0));
    let mut model = Model::<N>::new();
    // Includes `peak_usage == 0`, unlike after `clear`.
    model.check(&buffer);
    for _ in 0..3 * N + 1 {
        model.push(&mut buffer);
    }
}

#[test]
fn buffer_reset_in_any_state_then_push() {
    for before in 0..=11 {
        reset_after::<1>(before);
        reset_after::<4>(before);
        reset_after::<5>(before);
    }
}

#[test]
fn peak_is_the_largest_count_across_clears() {
    let mut buffer = wrapping::<8>();
    let mut model = Model::<8>::new();
    // A rising, a lower and then a higher fill level, then a lower one.
    for (count, peak) in [(3, 3), (2, 3), (6, 6), (1, 6), (20, 8), (0, 8)] {
        buffer.clear();
        model.items.clear();
        for _ in 0..count {
            model.push(&mut buffer);
        }
        assert_eq!(buffer.memory_stats().peak_usage, peak * ITEM);
    }
}

#[test]
fn zero_capacity_buffer_stays_empty() {
    let mut buffer = wrapping::<0>();
    for _ in 0..2 {
        assert_eq!(buffer.push(pt(0)), Err(BUFFER_FULL));
        assert_eq!(buffer.len(), 0);
        assert!(buffer.is_empty());
        assert_eq!(buffer.data().count(), 0);
        assert_eq!(fields(buffer.memory_stats()), (0, 0, 0, 0));
        buffer.clear();
        assert_eq!(fields(buffer.memory_stats()), (0, 0, 0, 0));
        buffer.reset_with_config(config(100.0));
    }
}

// ------------------------------------- window behind the streaming animator

#[test]
fn animator_window_order_and_size_at_the_borders() {
    let mut animator = StreamingAnimator::<u32>::new();
    assert!(animator.is_empty());
    for i in 0..350u32 {
        animator.push_data(i);
        let len = (i as usize + 1).min(100);
        assert_eq!(animator.len(), len, "push {i}");
        assert!(!animator.is_empty());
        assert!(
            animator.current_data().eq(i + 1 - len as u32..=i),
            "order after push {i}"
        );
    }
}

#[test]
fn animator_clear_when_wrapped_then_push() {
    // Below, at and above one and two windows.
    for before in [1u32, 99, 100, 101, 137, 199, 200, 201, 250] {
        let mut animator = StreamingAnimator::<u32>::new();
        for i in 0..before {
            animator.push_data(i);
        }
        animator.clear();
        assert_eq!(animator.len(), 0);
        assert!(animator.is_empty());
        assert_eq!(animator.current_data().next(), None);
        for i in 0..230u32 {
            animator.push_data(1000 + i);
            let len = (i + 1).min(100);
            assert_eq!(animator.len(), len as usize);
            assert!(
                animator.current_data().eq(1001 + i - len..=1000 + i),
                "before={before}, push {i}"
            );
        }
    }
}

// ------------------------------------------------- threshold at the buffer

#[test]
fn push_at_exactly_the_threshold_is_accepted() {
    // 4 of 5 is exactly 80 %, which is not above 80.
    let mut buffer: UnifiedStreamingBuffer<5> = UnifiedStreamingBuffer::with_config(config(80.0));
    for i in 0..5 {
        assert_eq!(buffer.push(pt(i)), Ok(()), "push {i}");
    }
    assert_eq!(buffer.memory_stats().utilization_percent(), 100.0);
    assert_eq!(buffer.push(pt(5)), Err(BUFFER_FULL));
}

#[test]
fn refused_push_leaves_window_and_stats_alone() {
    let mut buffer: UnifiedStreamingBuffer<8> = UnifiedStreamingBuffer::with_config(config(50.0));
    for i in 0..5 {
        assert_eq!(buffer.push(pt(i)), Ok(()));
    }
    let before = *buffer.memory_stats();
    assert_eq!(buffer.push(pt(5)), Err(BUFFER_FULL));
    assert_eq!(*buffer.memory_stats(), before);
    assert!(buffer.data().eq((0..5).map(pt)));
}

#[test]
fn nan_threshold_never_refuses() {
    let mut buffer: UnifiedStreamingBuffer<3> =
        UnifiedStreamingBuffer::with_config(config(f32::NAN));
    for i in 0..10 {
        assert_eq!(buffer.push(pt(i)), Ok(()));
    }
    assert!(buffer.data().eq((7..10).map(pt)));
}

// ------------------------------------------------------------- MemoryStats

#[test]
fn stats_new_is_const() {
    const STATS: MemoryStats = MemoryStats::new(64);
    assert_eq!(fields(&STATS), (64, 0, 64, 0));
}

#[test]
fn stats_at_the_limits_of_usize() {
    let mut s = MemoryStats::new(usize::MAX);
    s.update_usage(usize::MAX);
    assert_eq!(fields(&s), (usize::MAX, usize::MAX, 0, usize::MAX));
    assert_eq!(s.utilization_percent(), 100.0);
    s.update_usage(0);
    assert_eq!(fields(&s), (usize::MAX, 0, usize::MAX, usize::MAX));
}

#[test]
fn stats_with_total_zero_and_usage() {
    let mut s = MemoryStats::new(0);
    for used in [1, usize::MAX] {
        s.update_usage(used);
        assert_eq!(fields(&s), (0, used, 0, used));
        assert_eq!(s.utilization_percent(), 0.0);
        assert!(!s.is_above_threshold(0.0));
        // The percentage is 0, so a negative threshold is still exceeded.
        assert!(s.is_above_threshold(-1.0));
    }
    // The fields are public: a total set to 0 later is handled the same way.
    let mut s = MemoryStats::new(100);
    s.update_usage(50);
    s.total_allocated = 0;
    assert_eq!(s.utilization_percent(), 0.0);
}

#[test]
fn stats_threshold_is_strict() {
    for (used, total) in [(1, 3), (4, 5), (2, 7), (205, 256), (1, 1)] {
        let mut s = MemoryStats::new(total);
        s.update_usage(used);
        let percent = s.utilization_percent();
        let below = f32::from_bits(percent.to_bits() - 1);
        let above = f32::from_bits(percent.to_bits() + 1);
        assert!(!s.is_above_threshold(percent), "{used}/{total}");
        assert!(s.is_above_threshold(below), "{used}/{total}");
        assert!(!s.is_above_threshold(above), "{used}/{total}");
    }
}

#[test]
fn stats_threshold_nan_and_infinities() {
    for used in [0, 5, 10, 20] {
        let mut s = MemoryStats::new(10);
        s.update_usage(used);
        assert!(!s.is_above_threshold(f32::NAN), "used={used}");
        assert!(!s.is_above_threshold(f32::INFINITY), "used={used}");
        assert!(s.is_above_threshold(f32::NEG_INFINITY), "used={used}");
    }
}
