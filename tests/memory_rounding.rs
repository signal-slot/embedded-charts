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
