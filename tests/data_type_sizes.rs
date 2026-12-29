//! Pins `core::mem::size_of` for the public data, streaming and animation types.
//!
//! The literals below are sizes on a **64-bit** target (`usize` = 8 bytes,
//! `f32`/`i32` = 4 bytes). The test exists to make growth of these types, and
//! how they scale with const capacity, visible in review. If a size changes
//! intentionally, update the literal and its breakdown comment.
//!
//! Two kinds of check are used:
//!
//! - `assert_eq!` for types whose size does not depend on the pointer width.
//!   It is checked exactly on every target.
//! - `assert_size` for types that hold a `usize`, a function pointer or a
//!   `heapless` length. On a 64-bit target it checks the exact value. On any
//!   other pointer width these types are smaller, and it only checks that they
//!   are no larger than the 64-bit value. Growth that stays below that value is
//!   therefore only caught by a 64-bit run.
//!
//! No exact 32-bit sizes are pinned. A host 32-bit run uses i686, which aligns
//! `u64` to 4 bytes, while the 32-bit board targets align it to 8, so i686
//! sizes are not those of a board.
//!
//! The point types use `f32`/`i32` regardless of the math backend, so no
//! per-backend gating is needed. The streaming, sliding-window and animation
//! checks are gated on the `animations` feature.

use core::mem::size_of;
use embedded_charts::data::*;

/// Checks `size_of::<T>()` against its size on a 64-bit target: equal there,
/// no larger on any other pointer width.
#[track_caller]
fn assert_size<T>(on_64_bit: usize) {
    let size = size_of::<T>();
    let name = core::any::type_name::<T>();
    if cfg!(target_pointer_width = "64") {
        assert_eq!(size, on_64_bit, "size of {name}");
    } else {
        assert!(
            size <= on_64_bit,
            "size of {name} is {size}, above the 64-bit size {on_64_bit}"
        );
    }
}

#[test]
fn point_types() {
    assert_eq!(size_of::<Point2D>(), 8); // x: f32 + y: f32
    assert_eq!(size_of::<IntPoint>(), 8); // x: i32 + y: i32
    assert_eq!(size_of::<TimestampedPoint>(), 8); // timestamp: f32 + value: f32
}

#[test]
fn bounds_and_aggregation_configs() {
    assert_eq!(size_of::<DataBounds<f32, f32>>(), 16); // min_x, max_x, min_y, max_y: 4 x f32
    assert_eq!(size_of::<DataBounds<i32, i32>>(), 16); // 4 x i32
    assert_eq!(size_of::<AggregationStrategy>(), 1); // fieldless enum
    assert_size::<AggregationConfig>(24); // strategy + group/point-count fields, padded
    assert_size::<DownsamplingConfig>(16); // downsampling parameters, padded
    assert_size::<GroupStats<Point2D>>(48); // count + min/max/mean coordinates + first/last points
}

#[test]
fn ring_buffer_types() {
    assert_eq!(size_of::<RingBufferConfig>(), 4); // small flag/mode fields
    assert_eq!(size_of::<OverflowMode>(), 1); // fieldless enum
    assert_eq!(size_of::<RingBufferEvent>(), 1); // fieldless enum
    assert_size::<RingBufferStats>(32); // 3 x u64 counters + usize peak_usage

    // N x 8-byte Point2D plus 104 bytes: len, write_pos, config, cached bounds,
    // event handler and stats.
    assert_size::<RingBuffer<Point2D, 16>>(232); // 128 + 104
    assert_size::<RingBuffer<Point2D, 64>>(616); // 512 + 104
    assert_size::<RingBuffer<Point2D, 256>>(2152); // 2048 + 104
}

#[test]
fn series_types() {
    // heapless::Vec<T, N> (N x 8 bytes + usize len) plus label/bookkeeping.
    assert_size::<StaticDataSeries<Point2D, 16>>(184);
    assert_size::<StaticDataSeries<Point2D, 64>>(568);
    assert_size::<StaticDataSeries<Point2D, 256>>(2104);
    assert_size::<StaticDataSeries<IntPoint, 64>>(568); // same as Point2D (8-byte points)
    assert_size::<StaticDataSeriesIter<Point2D, 64>>(528); // by-value IntoIter owns the buffer

    // SERIES x StaticDataSeries<T, POINTS> plus a small header.
    assert_size::<MultiSeries<Point2D, 4, 16>>(744);
    assert_size::<MultiSeries<Point2D, 4, 64>>(2280);
    assert_size::<MultiSeries<Point2D, 8, 256>>(16840);
}

#[cfg(feature = "animations")]
#[test]
fn sliding_window_and_streaming_types() {
    // `SlidingWindowSeries` stores a `heapless::Vec<T, N>` plus a head index
    // (8 bytes per point, no `Option` tag: it was 12 bytes per point, plus a
    // count and a full flag). N x 8-byte points plus a fixed 64-byte header.
    assert_size::<SlidingWindowSeries<Point2D, 16>>(192);
    assert_size::<SlidingWindowSeries<Point2D, 64>>(576);
    assert_size::<SlidingWindowSeries<Point2D, 256>>(2112);

    assert_size::<StreamingConfig>(24);
    assert_size::<StreamingMetrics>(40);
    // `ManagedSlidingWindow` stores a `heapless::Vec<T, N>` (8 bytes per
    // point, no `Option` tag: it was 12 bytes per point), so these shrank by
    // 4 bytes per N. N x 8-byte points plus a fixed 144-byte header.
    assert_size::<UnifiedStreamingBuffer<16>>(272);
    assert_size::<UnifiedStreamingBuffer<64>>(656);
    assert_size::<UnifiedStreamingBuffer<256>>(2192);

    assert_size::<PipelineConfig>(16);
    assert_eq!(size_of::<SyncMode>(), 1);
    assert_eq!(size_of::<ErrorRecovery>(), 1);
    assert_eq!(size_of::<PipelineMetrics>(), 32);
    // Large (each embedded `StreamingDataSource` shrank 4 bytes per N with the
    // `ManagedSlidingWindow` storage change): grows 64 bytes per N (8 sources x
    // N x 8-byte points) plus fixed state.
    assert_size::<StreamingDataPipeline<Point2D, 16>>(3288);
    assert_size::<StreamingDataPipeline<Point2D, 64>>(6360);
    assert_size::<StreamingDataPipeline<Point2D, 256>>(18648);

    assert_eq!(size_of::<SourceConfig>(), 12);
    assert_eq!(size_of::<SourceState>(), 1);
    assert_size::<StreamingDataSource<16>>(296);
    assert_size::<StreamingDataSource<64>>(680);
    assert_size::<StreamingDataSource<256>>(2216);

    assert_eq!(size_of::<ManagerConfig>(), 8);
    assert_eq!(size_of::<MemoryStrategy>(), 1);
    assert_eq!(size_of::<MonitoringLevel>(), 1);
    assert_size::<ChartInstance>(32);
    assert_eq!(size_of::<ChartType>(), 1);
    assert_size::<ChartInstanceConfig>(16);
    assert_size::<ManagerMetrics>(32);
    assert_eq!(size_of::<SyncState>(), 12);
    // MAX_CHARTS x ChartInstance (32 bytes) plus a 64-byte header.
    assert_size::<StreamingChartManager<2>>(128);
    assert_size::<StreamingChartManager<4>>(192);
    assert_size::<StreamingChartManager<8>>(320);
}

#[cfg(feature = "animations")]
#[test]
fn animation_types() {
    use embedded_charts::animation::*;

    assert_eq!(size_of::<EasingFunction>(), 1); // fieldless enum
    assert_eq!(size_of::<TimeBasedProgress>(), 16);
    // from + to states plus the 1-byte easing, padded to the state alignment.
    assert_eq!(size_of::<ChartAnimator<f32>>(), 12); // 4 + 4 + 1 (+3)
    assert_eq!(size_of::<ChartAnimator<i32>>(), 12);
    assert_eq!(size_of::<ChartAnimator<Point2D>>(), 20); // 8 + 8 + 1 (+3)
    assert_eq!(size_of::<ChartAnimator<IntPoint>>(), 20);
    assert_size::<ChartAnimator<StaticDataSeries<Point2D, 256>>>(4216); // 2 x 2104 + 8

    // N x state storage plus a fixed header.
    assert_size::<MultiStateAnimator<f32, 4>>(56);
    assert_size::<MultiStateAnimator<f32, 16>>(160);
    assert_size::<MultiStateAnimator<Point2D, 4>>(72);
    assert_size::<MultiStateAnimator<Point2D, 16>>(224);
    // Holds a `ManagedSlidingWindow<T, 100>` (no `Option` per slot): was 864 / 1264.
    assert_size::<StreamingAnimator<f32>>(464);
    assert_size::<StreamingAnimator<Point2D>>(864);
}
