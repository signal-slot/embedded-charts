//! `data::aggregation`: every strategy, group statistics, LTTB and uniform
//! downsampling.

use crate::input::{Input, Series, MAX_LEN};
use crate::sum::Sum;
use embedded_charts::data::{
    AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig, Point2D,
    StaticDataSeries,
};
use embedded_charts::error::ChartResult;

/// Smaller than the longest series, so that some results do not fit.
type Small = StaticDataSeries<Point2D, 12>;

fn aggregate(input: &mut Input, sum: &mut Sum, strategy: AggregationStrategy) -> ChartResult<()> {
    let series = input.series();
    let group = input.pick(&[1, 1, 2, 5, 9, u32::MAX as usize]);
    let config = AggregationConfig::new()
        .with_strategy(strategy)
        .with_target_points(input.index(series.as_slice().len() + 3))
        .with_preserve_endpoints(input.chance(2))
        .with_min_group_size(group);
    let mut small = Small::new();
    let fits = series.aggregate_into(&config, &mut small);
    sum.result("small", fits, |_, ()| {});
    sum.points("small", small.iter());
    let all: Series = series.aggregate(&config)?;
    sum.points("all", all.iter());
    Ok(())
}

pub fn mean(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    aggregate(input, sum, AggregationStrategy::Mean)
}

pub fn median(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    aggregate(input, sum, AggregationStrategy::Median)
}

pub fn min_max(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    aggregate(input, sum, AggregationStrategy::MinMax)
}

pub fn first(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    aggregate(input, sum, AggregationStrategy::First)
}

pub fn last(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    aggregate(input, sum, AggregationStrategy::Last)
}

pub fn max(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    aggregate(input, sum, AggregationStrategy::Max)
}

pub fn min(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    aggregate(input, sum, AggregationStrategy::Min)
}

pub fn group_stats(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    let series = input.series();
    let points = series.as_slice();
    let start = input.index(points.len() + 1);
    let end = start + input.index(points.len() - start + 1);
    let stats = series.calculate_group_stats(&points[start..end])?;
    sum.len("count", stats.count);
    for (label, x) in [
        ("min_x", stats.min_x),
        ("max_x", stats.max_x),
        ("min_y", stats.min_y),
        ("max_y", stats.max_y),
        ("mean_x", stats.mean_x),
        ("mean_y", stats.mean_y),
    ] {
        sum.f32(label, x);
    }
    sum.point("first", stats.first);
    sum.point("last", stats.last);
    Ok(())
}

fn downsampling(input: &mut Input, len: usize) -> DownsamplingConfig {
    DownsamplingConfig::new()
        // Mostly well below the length, or nothing would be left out.
        .with_max_points(input.index(len / 2 + 4))
        .with_preserve_endpoints(!input.chance(3))
        .with_min_reduction_ratio(input.pick(&[0.0, 1.0, 1.5, 3.0]))
}

pub fn lttb(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    let series = input.series();
    let config = downsampling(input, series.as_slice().len());
    let mut small = Small::new();
    let fits = series.downsample_lttb_into(&config, &mut small);
    sum.result("small", fits, |_, ()| {});
    sum.points("small", small.iter());
    let all: StaticDataSeries<Point2D, MAX_LEN> = series.downsample_lttb(&config)?;
    sum.points("all", all.iter());
    Ok(())
}

pub fn uniform(input: &mut Input, sum: &mut Sum) -> ChartResult<()> {
    let series = input.series();
    let config = downsampling(input, series.as_slice().len());
    let mut small = Small::new();
    let fits = series.downsample_uniform_into(&config, &mut small);
    sum.result("small", fits, |_, ()| {});
    sum.points("small", small.iter());
    let all: StaticDataSeries<Point2D, MAX_LEN> = series.downsample_uniform(&config)?;
    sum.points("all", all.iter());
    Ok(())
}
