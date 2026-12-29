//! The inputs of the cost tables.

use embedded_charts::data::{
    AggregationConfig, AggregationStrategy, DataPoint, DownsamplingConfig, Point2D,
    StaticDataSeries,
};

use embedded_charts::error::DataResult;

use crate::Rng;

/// Rows of the aggregation table, each with 64, 256 and 1024 points.
pub const AGGREGATIONS: [&str; 6] = [
    "median to 16",
    "median, groups of 4",
    "lttb to 16",
    "lttb to a quarter",
    "lttb, second half NaN",
    "lttb, all y NaN",
];

/// Point `i` of `len` for a row.
pub fn aggregation_input(row: usize, i: usize, len: usize, rng: &mut Rng) -> (f32, f32) {
    let y = rng.below(1 << 20) as f32 / 1024.0;
    let missing = match row {
        4 => i >= len / 2,
        5 => true,
        _ => false,
    };
    (i as f32, if missing { f32::NAN } else { y })
}

/// The call of a row.
pub fn aggregate<T, const M: usize, const N: usize>(
    row: usize,
    series: &StaticDataSeries<T, M>,
    out: &mut StaticDataSeries<T, N>,
) -> DataResult<()>
where
    T: DataPoint<X = f32, Y = f32>,
{
    let quarter = series.as_slice().len() / 4;
    let target = if row == 0 || row == 2 { 16 } else { quarter };
    if row < 2 {
        let config = AggregationConfig::new()
            .with_strategy(AggregationStrategy::Median)
            .with_target_points(target)
            .with_preserve_endpoints(false);
        series.aggregate_into(&config, out)
    } else {
        series.downsample_lttb_into(&DownsamplingConfig::new().with_max_points(target), out)
    }
}

/// Rows of the streaming table.
pub const STREAMS: [&str; 9] = [
    "rising x, random y",
    "rising x, constant y",
    "rising x, y NaN every 200th",
    "rising x, one step back in 200",
    "rising x, rising y",
    "constant x, random y",
    "falling x, random y",
    "random x and y",
    "every point NaN",
];

/// Point `i` of a row.
pub fn stream_input(row: usize, i: u32, rng: &mut Rng) -> Point2D {
    let up = i as f32 + 1.0;
    let random = rng.below(1 << 20) as f32 / 1024.0 + 1.0;
    let other = rng.below(1 << 20) as f32 / 1024.0 + 1.0;
    let (x, y) = match row {
        1 => (up, 5.0),
        2 if i % 200 == 199 => (up, f32::NAN),
        3 if i % 200 == 199 => (up - 1.5, random),
        4 => (up, up),
        5 => (5.0, random),
        6 => (1.0e6 - up, random),
        7 => (other, random),
        8 => (f32::NAN, f32::NAN),
        _ => (up, random),
    };
    Point2D::new(x, y)
}

/// Public types that hold a streaming buffer or its config, with their sizes.
pub fn type_sizes() -> [(&'static str, usize); 5] {
    use embedded_charts::data::streaming::*;
    [
        ("StreamingConfig", size_of::<StreamingConfig>()),
        (
            "UnifiedStreamingBuffer<32>",
            size_of::<UnifiedStreamingBuffer<32>>(),
        ),
        (
            "StreamingDataSource<32>",
            size_of::<StreamingDataSource<32>>(),
        ),
        (
            "StreamingDataPipeline<Point2D, 32>",
            size_of::<StreamingDataPipeline<Point2D, 32>>(),
        ),
        (
            "StreamingChartManager<4>",
            size_of::<StreamingChartManager<4>>(),
        ),
    ]
}
