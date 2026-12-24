//! Aggregation, downsampling and bounds with every series.

use crate::{inputs, sum::Sum, Runner};
use core::fmt::{self, Write};
use embedded_charts::{
    data::{
        aggregation::{
            AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig,
        },
        bounds::{calculate_bounds, calculate_multi_series_bounds, DataBounds},
        point::IntPoint,
        Point2D, StaticDataSeries,
    },
    error::{ChartResult, DataResult},
};

const STRATEGIES: [(&str, AggregationStrategy); 7] = [
    ("mean", AggregationStrategy::Mean),
    ("median", AggregationStrategy::Median),
    ("minmax", AggregationStrategy::MinMax),
    ("first", AggregationStrategy::First),
    ("last", AggregationStrategy::Last),
    ("max", AggregationStrategy::Max),
    ("min", AggregationStrategy::Min),
];

/// Point counts to reduce a series to. The last is the largest that a 32-bit
/// processor can pass.
const TARGETS: [usize; 8] = [0, 1, 2, 3, 5, 7, 20, u32::MAX as usize];

/// A series repeated until there is something to aggregate.
const REPEAT: usize = 5;
type Series = StaticDataSeries<Point2D, { inputs::POINTS * REPEAT }>;

pub fn run<W: Write>(r: &mut Runner<W>) -> fmt::Result {
    for (name, points) in inputs::series() {
        let mut data = Series::new();
        // As large as the longest series repeated: there is always room.
        let _ = data.extend((0..REPEAT).flat_map(|_| points.iter().copied()));
        for (strategy, s) in STRATEGIES {
            r.case(format_args!("aggregate/{strategy}/{name}"), |_, sum| {
                for (target, ends) in targets() {
                    let config = AggregationConfig::new()
                        .with_strategy(s)
                        .with_target_points(target)
                        .with_preserve_endpoints(ends);
                    add_series(sum, data.aggregate(&config))?;
                }
                Ok(())
            })?;
        }
        r.case(format_args!("aggregate/lttb/{name}"), |_, sum| {
            for (target, ends) in targets() {
                add_series(sum, data.downsample_lttb(&downsampling(target, ends)))?;
            }
            Ok(())
        })?;
        r.case(format_args!("aggregate/uniform/{name}"), |_, sum| {
            for (target, ends) in targets() {
                add_series(sum, data.downsample_uniform(&downsampling(target, ends)))?;
            }
            Ok(())
        })?;
        r.case(format_args!("aggregate/stats/{name}"), |_, sum| {
            let s = data.calculate_group_stats(&points)?;
            sum.len(s.count);
            for v in [s.min_x, s.max_x, s.min_y, s.max_y, s.mean_x, s.mean_y] {
                sum.num(v);
            }
            add_points(sum, &[s.first, s.last]);
            Ok(())
        })?;
        r.case(format_args!("bounds/{name}"), |_, sum| {
            add_bounds(sum, &data.bounds()?);
            add_bounds(sum, &data.bounds()?.with_padding(10.0));
            add_bounds(sum, &calculate_bounds(points.iter().copied())?);
            let both = [points.iter().copied(), points.iter().copied()];
            add_bounds(sum, &calculate_multi_series_bounds(both.into_iter())?);
            Ok(())
        })?;
    }
    for (name, ratio) in inputs::NUMBERS {
        r.case(format_args!("aggregate/lttb/ratio={name}"), |_, sum| {
            let mut data = Series::new();
            data.extend((0..40).map(|i| Point2D::new(i as f32, (i % 7) as f32)))?;
            let config = downsampling(9, true).with_min_reduction_ratio(ratio);
            add_series(sum, data.downsample_lttb(&config))
        })?;
    }
    for a in inputs::INTEGERS {
        for b in inputs::INTEGERS {
            r.case(format_args!("bounds/i32={a},{b}"), |_, sum| {
                let mut data = StaticDataSeries::<IntPoint, 3>::new();
                data.extend([(a, b), (b, a), (a, a)].map(IntPoint::from))?;
                let bounds = data.bounds()?;
                for v in [bounds.min_x, bounds.max_x, bounds.min_y, bounds.max_y] {
                    sum.int(v);
                }
                data.sort_by_x();
                for p in data.iter() {
                    sum.int(p.x);
                    sum.int(p.y);
                    let p = p.to_f32();
                    add_points(sum, &[p]);
                }
                Ok(())
            })?;
        }
    }
    Ok(())
}

/// Every point count, with the ends kept and not.
fn targets() -> impl Iterator<Item = (usize, bool)> {
    TARGETS.into_iter().flat_map(|t| [(t, true), (t, false)])
}

fn downsampling(target: usize, ends: bool) -> DownsamplingConfig {
    DownsamplingConfig::new()
        .with_max_points(target)
        .with_preserve_endpoints(ends)
}

fn add_points(sum: &mut Sum, points: &[Point2D]) {
    for p in points {
        sum.num(p.x);
        sum.num(p.y);
    }
}

/// Adds a result. An error is part of the checksum, so that the case goes on.
fn add_series(sum: &mut Sum, data: DataResult<Series>) -> ChartResult<()> {
    match data {
        Ok(data) => {
            sum.len(data.as_slice().len());
            add_points(sum, data.as_slice());
        }
        Err(e) => sum.error(&e),
    }
    Ok(())
}

pub fn add_bounds(sum: &mut Sum, b: &DataBounds<f32, f32>) {
    for v in [b.min_x, b.max_x, b.min_y, b.max_y] {
        sum.num(v);
    }
}
