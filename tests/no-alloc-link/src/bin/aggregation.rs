//! No-alloc link guard (issue #50): every aggregation strategy, group
//! statistics, and LTTB and uniform downsampling. Nothing is drawn, so this
//! binary needs no particular maths backend.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use core::hint::black_box;
use embedded_charts::data::{
    aggregation::{AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig},
    point::Point2D,
    series::{DataSeries, StaticDataSeries},
};
use embedded_charts::error::DataResult;

type Series = StaticDataSeries<Point2D, 64>;

/// Folds the length and every coordinate of `series` into `sum`.
fn fold(sum: u32, series: &Series) -> u32 {
    let mut sum = sum.rotate_left(5).wrapping_add(series.len() as u32);
    for p in series.iter() {
        sum = sum.rotate_left(5).wrapping_add(p.x.to_bits());
        sum = sum.rotate_left(5).wrapping_add(p.y.to_bits());
    }
    sum
}

/// Folds a by-value result; an error changes the value as well.
fn fold_result(sum: u32, result: DataResult<Series>) -> u32 {
    match result {
        Ok(series) => fold(sum, &series),
        Err(_) => !sum,
    }
}

/// Folds what an `_into` call left in `out`, and whether it failed.
fn fold_into(sum: u32, result: DataResult<()>, out: &Series) -> u32 {
    fold(if result.is_ok() { sum } else { !sum }, out)
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut data = Series::new();
    for i in 0..black_box(48u8) {
        let y = f32::from(black_box(i % 7) * 3 + 1);
        let _ = data.push(Point2D::new(f32::from(i), y));
    }
    let data = black_box(data);
    let mut out = Series::new();
    let mut sum = 0u32;

    for strategy in [
        AggregationStrategy::Mean,
        AggregationStrategy::Median,
        AggregationStrategy::MinMax,
        AggregationStrategy::First,
        AggregationStrategy::Last,
        AggregationStrategy::Max,
        AggregationStrategy::Min,
    ] {
        let config = AggregationConfig::new()
            .with_strategy(black_box(strategy))
            .with_target_points(black_box(8))
            .with_preserve_endpoints(black_box(true))
            .with_min_group_size(black_box(2));
        sum = fold_result(sum, data.aggregate(&config));
        let result = data.aggregate_into(&config, &mut out);
        sum = fold_into(sum, result, &out);
    }

    let config = DownsamplingConfig::new()
        .with_max_points(black_box(10))
        .with_preserve_endpoints(black_box(true))
        .with_min_reduction_ratio(black_box(1.5));
    sum = fold_result(sum, data.downsample_lttb(&config));
    let result = data.downsample_lttb_into(&config, &mut out);
    sum = fold_into(sum, result, &out);
    sum = fold_result(sum, data.downsample_uniform(&config));
    let result = data.downsample_uniform_into(&config, &mut out);
    sum = fold_into(sum, result, &out);

    // The rest of the module is inlined into `main` by LTO. This direct call,
    // next to the one behind `Mean`, leaves `calculate_group_stats` out of
    // line: the `data::aggregation` symbol that the coverage check can see.
    if let Ok(stats) = data.calculate_group_stats(black_box(data.as_slice())) {
        for value in [
            stats.min_x,
            stats.max_x,
            stats.min_y,
            stats.max_y,
            stats.mean_x,
            stats.mean_y,
            stats.first.y,
            stats.last.y,
        ] {
            sum = sum.rotate_left(5).wrapping_add(value.to_bits());
        }
        sum = sum.wrapping_add(stats.count as u32);
    }

    black_box(sum);
    loop {
        core::hint::spin_loop();
    }
}
