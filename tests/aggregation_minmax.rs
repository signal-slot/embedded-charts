//! `AggregationStrategy::MinMax` is documented to return the same result as
//! `Max`: the minimum of a group is not kept. These tests pin that, so a change
//! of behaviour cannot leave the documentation behind.

use embedded_charts::data::{
    aggregation::{AggregationConfig, AggregationStrategy, DataAggregation},
    DataPoint, Point2D, StaticDataSeries,
};

type Series = StaticDataSeries<Point2D, 32>;

fn series(ys: &[f32]) -> Series {
    let mut s = Series::new();
    for (i, &y) in ys.iter().enumerate() {
        s.push(Point2D::new(i as f32, y)).unwrap();
    }
    s
}

/// The output as coordinate bits, so that NaN compares equal to itself.
fn aggregate(s: &Series, config: &AggregationConfig) -> Vec<(u32, u32)> {
    let out: Series = s.aggregate(config).unwrap();
    out.iter()
        .map(|p| (p.x().to_bits(), p.y().to_bits()))
        .collect()
}

#[test]
fn minmax_equals_max() {
    const NAN: f32 = f32::NAN;
    const INF: f32 = f32::INFINITY;
    let inputs: [&[f32]; 6] = [
        &[10.0, 25.0, 5.0, 20.0],
        &[3.0, -8.0, 12.0, 0.0, -1.0, 7.0, 7.0, -20.0, 4.0],
        &[7.0, 7.0, 7.0, 7.0, 7.0],
        &[NAN, 5.0, 1.0, NAN, NAN, NAN, 2.0],
        &[-INF, 2.0, INF, -3.0, 0.0],
        &[1.0],
    ];
    for ys in inputs {
        let s = series(ys);
        for target in 0..=ys.len() + 1 {
            for preserve_endpoints in [true, false] {
                for min_group_size in [1, 3] {
                    let config = AggregationConfig::new()
                        .with_target_points(target)
                        .with_preserve_endpoints(preserve_endpoints)
                        .with_min_group_size(min_group_size);
                    let minmax = config.clone().with_strategy(AggregationStrategy::MinMax);
                    let max = config.with_strategy(AggregationStrategy::Max);
                    assert_eq!(
                        aggregate(&s, &minmax),
                        aggregate(&s, &max),
                        "{ys:?}, target {target}, endpoints {preserve_endpoints}, \
                         min group {min_group_size}"
                    );
                }
            }
        }
    }
}

#[test]
fn minmax_drops_the_minimum() {
    let s = series(&[10.0, 25.0, 5.0, 20.0]);
    let config = AggregationConfig::new()
        .with_strategy(AggregationStrategy::MinMax)
        .with_target_points(1)
        .with_preserve_endpoints(false);
    let out: Series = s.aggregate(&config).unwrap();
    assert_eq!(out.as_slice(), [Point2D::new(1.0, 25.0)]);
}
