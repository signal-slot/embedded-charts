//! Pins `core::mem::size_of` for the public data, streaming and animation types.
//!
//! The literals below are **host-specific**: they were measured on a 64-bit
//! host (`usize` = 8 bytes, `f32`/`i32` = 4 bytes). On a 32-bit MCU the
//! `usize`-bearing types are smaller. The test exists to make growth of these
//! types, and how they scale with const capacity, visible in review. If a size
//! changes intentionally, update the literal and its breakdown comment.
//!
//! The point types use `f32`/`i32` regardless of the math backend, so no
//! per-backend gating is needed. Streaming, sliding-window and animation types
//! are gated on the `animations` feature, which they require.

use core::mem::size_of;
use embedded_charts::data::*;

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
    assert_eq!(size_of::<AggregationConfig>(), 24); // strategy + group/point-count fields, padded
    assert_eq!(size_of::<DownsamplingConfig>(), 16); // downsampling parameters, padded
    assert_eq!(size_of::<GroupStats<Point2D>>(), 48); // count + sums/min/max/first/last points
}

#[test]
fn ring_buffer_types() {
    assert_eq!(size_of::<RingBufferConfig>(), 4); // small flag/mode fields
    assert_eq!(size_of::<OverflowMode>(), 1); // fieldless enum
    assert_eq!(size_of::<RingBufferEvent>(), 1); // fieldless enum
    assert_eq!(size_of::<RingBufferStats>(), 32); // 4 x usize counters
                                                  // N x 8-byte Point2D plus fixed bookkeeping (head/tail/len/config/stats).
    assert_eq!(size_of::<RingBuffer<Point2D, 16>>(), 208); // 128 + 80
    assert_eq!(size_of::<RingBuffer<Point2D, 64>>(), 592); // 512 + 80
    assert_eq!(size_of::<RingBuffer<Point2D, 256>>(), 2128); // 2048 + 80
}

#[test]
fn series_types() {
    // heapless::Vec<T, N> (N x 8 bytes + usize len) plus label/bookkeeping.
    assert_eq!(size_of::<StaticDataSeries<Point2D, 16>>(), 184);
    assert_eq!(size_of::<StaticDataSeries<Point2D, 64>>(), 568);
    assert_eq!(size_of::<StaticDataSeries<Point2D, 256>>(), 2104);
    assert_eq!(size_of::<StaticDataSeries<IntPoint, 64>>(), 568); // same as Point2D (8-byte points)
    assert_eq!(size_of::<StaticDataSeriesIter<Point2D, 64>>(), 528); // by-value IntoIter owns the buffer
                                                                     // SERIES x StaticDataSeries<T, POINTS> plus a small header.
    assert_eq!(size_of::<MultiSeries<Point2D, 4, 16>>(), 744);
    assert_eq!(size_of::<MultiSeries<Point2D, 4, 64>>(), 2280);
    assert_eq!(size_of::<MultiSeries<Point2D, 8, 256>>(), 16840);
}

#[cfg(feature = "animations")]
#[test]
fn sliding_window_and_streaming_types() {
    // `SlidingWindowSeries` stores a `heapless::Vec<T, N>` plus a head index
    // (8 bytes per point, no `Option` tag: it was 12 bytes per point, plus a
    // count and a full flag). N x 8-byte points plus a fixed 64-byte header.
    assert_eq!(size_of::<SlidingWindowSeries<Point2D, 16>>(), 192);
    assert_eq!(size_of::<SlidingWindowSeries<Point2D, 64>>(), 576);
    assert_eq!(size_of::<SlidingWindowSeries<Point2D, 256>>(), 2112);

    assert_eq!(size_of::<StreamingConfig>(), 24);
    assert_eq!(size_of::<StreamingMetrics>(), 40);
    // `ManagedSlidingWindow` stores a `heapless::Vec<T, N>` (8 bytes per
    // point, no `Option` tag: it was 12 bytes per point), so these shrank by
    // 4 bytes per N. N x 8-byte points plus a fixed ~80-byte header.
    assert_eq!(size_of::<UnifiedStreamingBuffer<16>>(), 272);
    assert_eq!(size_of::<UnifiedStreamingBuffer<64>>(), 656);
    assert_eq!(size_of::<UnifiedStreamingBuffer<256>>(), 2192);

    assert_eq!(size_of::<PipelineConfig>(), 16);
    assert_eq!(size_of::<SyncMode>(), 1);
    assert_eq!(size_of::<ErrorRecovery>(), 1);
    assert_eq!(size_of::<PipelineMetrics>(), 32);
    // Large (each embedded `StreamingDataSource` shrank 4 bytes per N with the
    // `ManagedSlidingWindow` storage change): grows ~72 bytes per N (several N-sized buffers) plus fixed state.
    assert_eq!(size_of::<StreamingDataPipeline<Point2D, 16>>(), 3288);
    assert_eq!(size_of::<StreamingDataPipeline<Point2D, 64>>(), 6360);
    assert_eq!(size_of::<StreamingDataPipeline<Point2D, 256>>(), 18648);

    assert_eq!(size_of::<SourceConfig>(), 12);
    assert_eq!(size_of::<SourceState>(), 1);
    assert_eq!(size_of::<StreamingDataSource<16>>(), 296);
    assert_eq!(size_of::<StreamingDataSource<64>>(), 680);
    assert_eq!(size_of::<StreamingDataSource<256>>(), 2216);

    assert_eq!(size_of::<ManagerConfig>(), 8);
    assert_eq!(size_of::<MemoryStrategy>(), 1);
    assert_eq!(size_of::<MonitoringLevel>(), 1);
    assert_eq!(size_of::<ChartInstance>(), 32);
    assert_eq!(size_of::<ChartType>(), 1);
    assert_eq!(size_of::<ChartInstanceConfig>(), 16);
    assert_eq!(size_of::<ManagerMetrics>(), 32);
    assert_eq!(size_of::<SyncState>(), 12);
    // MAX_CHARTS x ChartInstance (32 bytes) plus a 64-byte header.
    assert_eq!(size_of::<StreamingChartManager<2>>(), 128);
    assert_eq!(size_of::<StreamingChartManager<4>>(), 192);
    assert_eq!(size_of::<StreamingChartManager<8>>(), 320);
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
    assert_eq!(
        size_of::<ChartAnimator<StaticDataSeries<Point2D, 256>>>(),
        4216
    ); // 2 x 2104 + 8
       // N x state storage plus a fixed header.
    assert_eq!(size_of::<MultiStateAnimator<f32, 4>>(), 56);
    assert_eq!(size_of::<MultiStateAnimator<f32, 16>>(), 160);
    assert_eq!(size_of::<MultiStateAnimator<Point2D, 4>>(), 72);
    assert_eq!(size_of::<MultiStateAnimator<Point2D, 16>>(), 224);
    // Holds a `ManagedSlidingWindow<T, 100>` (no `Option` per slot): was 864 / 1264.
    assert_eq!(size_of::<StreamingAnimator<f32>>(), 464);
    assert_eq!(size_of::<StreamingAnimator<Point2D>>(), 864);
}
