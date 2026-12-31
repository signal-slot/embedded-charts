//! A whole percentage of memory utilization is computed exactly, so it never
//! counts as above itself.
//!
//! `MemoryStats` is public as `data::streaming::MemoryStats`, and that module
//! is gated on the `animations` feature (see `src/data/mod.rs`).

#![cfg(feature = "animations")]

use embedded_charts::data::streaming::{MemoryStats, StreamingConfig, UnifiedStreamingBuffer};
use embedded_charts::data::Point2D;
use embedded_charts::error::{ChartError, DataError};

#[test]
fn three_of_five_is_not_above_sixty_percent() {
    let mut s = MemoryStats::new(5);
    s.update_usage(3);
    assert_eq!(s.utilization_percent(), 60.0);
    assert!(!s.is_above_threshold(60.0));
}

#[test]
fn whole_percentages_are_exact() {
    for total in 1..=1024usize {
        let mut s = MemoryStats::new(total);
        for used in (0..=total).filter(|used| used * 100 % total == 0) {
            let percent = (used * 100 / total) as f32;
            s.update_usage(used);
            assert_eq!(s.utilization_percent(), percent, "{used} of {total}");
            assert!(!s.is_above_threshold(percent), "{used} of {total}");
        }
    }
}

#[test]
fn buffer_accepts_a_push_at_exactly_the_threshold() {
    let config = StreamingConfig::new().with_memory_threshold(60.0);
    let mut buffer = UnifiedStreamingBuffer::<5>::with_config(config);
    // The fourth push is made at exactly 60 %, which is not above 60 %.
    for i in 0..4 {
        assert_eq!(buffer.push(Point2D::new(i as f32, 0.0)), Ok(()), "push {i}");
    }
    assert_eq!(
        buffer.push(Point2D::new(4.0, 0.0)),
        Err(ChartError::DataError(DataError::BufferFull))
    );
    assert_eq!(buffer.len(), 4);
}

/// The smallest total whose full buffer the plain formula reads as above 100 %.
/// Scaling by the 8 bytes of a point does not change the rounding.
const LARGE: usize = 671_091;

fn percent(used: usize, total: usize) -> f32 {
    let mut s = MemoryStats::new(total);
    s.update_usage(used);
    s.utilization_percent()
}

#[test]
fn full_is_exactly_100_percent_at_large_sizes() {
    for slots in (1..2_000).chain(LARGE - 2_000..LARGE + 2_000) {
        assert_eq!(percent(slots * 8, slots * 8), 100.0, "{slots} slots");
    }
    // One free slot must not round to more than 100 %.
    for slots in LARGE - 2_000..LARGE + 2_000 {
        assert!(
            percent((slots - 1) * 8, slots * 8) <= 100.0,
            "{slots} slots"
        );
    }
    // More than the total is still reported as more than 100 %.
    assert_eq!(percent(1_500, 1_000), 150.0);
}

#[test]
fn a_large_full_default_buffer_overwrites_its_oldest_point() {
    let run = || {
        let mut buffer = UnifiedStreamingBuffer::<LARGE>::new();
        for i in 0..=LARGE {
            assert_eq!(buffer.push(Point2D::new(i as f32, 0.0)), Ok(()), "push {i}");
        }
        assert_eq!(buffer.len(), LARGE);
        assert_eq!(buffer.data().next(), Some(Point2D::new(1.0, 0.0)));
    };
    // The buffer takes 5.4 MB, more than the stack of a test thread.
    std::thread::Builder::new()
        .stack_size(64 << 20)
        .spawn(run)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_total_of_zero_reads_zero_percent() {
    // 0 of 0 is not 100 %, although `used` equals the total.
    for used in [0, 1, LARGE, usize::MAX] {
        assert_eq!(percent(used, 0), 0.0, "{used} of 0");
    }
}

/// `f32` cannot tell these two sizes apart, and the plain formula reads
/// 100.00001 for them.
#[test]
fn one_free_byte_is_not_above_100_percent() {
    let total = 32 * LARGE;
    assert_eq!(percent(total - 1, total), 100.0);
}
