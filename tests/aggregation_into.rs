//! The `*_into` aggregation methods must match the by-value methods exactly.

use embedded_charts::{
    data::{
        aggregation::{
            AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig,
        },
        DataSeries, Point2D, StaticDataSeries,
    },
    error::DataError,
};

type Series = StaticDataSeries<Point2D, 256>;
type Out = StaticDataSeries<Point2D, 64>;

fn build(n: usize) -> Series {
    let mut s = Series::new();
    for i in 0..n {
        let y = ((i * 37 % 101) as f32 - 50.0) * 0.5;
        s.push(Point2D::new(i as f32, y)).unwrap();
    }
    s
}

fn same(a: &Out, b: &Out) {
    assert_eq!(a.len(), b.len());
    for (p, q) in a.iter().zip(b.iter()) {
        assert_eq!(p.x.to_bits(), q.x.to_bits());
        assert_eq!(p.y.to_bits(), q.y.to_bits());
    }
}

const STRATEGIES: [AggregationStrategy; 7] = [
    AggregationStrategy::Mean,
    AggregationStrategy::Median,
    AggregationStrategy::MinMax,
    AggregationStrategy::First,
    AggregationStrategy::Last,
    AggregationStrategy::Max,
    AggregationStrategy::Min,
];

#[test]
fn aggregate_into_matches() {
    for n in [0usize, 1, 10, 64, 65, 200, 256] {
        let s = build(n);
        for st in STRATEGIES {
            for ep in [false, true] {
                let cfg = AggregationConfig::new()
                    .with_strategy(st)
                    .with_target_points(64)
                    .with_preserve_endpoints(ep);
                let a: DataResult = s.aggregate::<64>(&cfg);
                // Pre-fill out to prove it is cleared.
                let mut out = Out::new();
                out.push(Point2D::new(-1.0, -1.0)).unwrap();
                let r = s.aggregate_into(&cfg, &mut out);
                match (a, r) {
                    (Ok(a), Ok(())) => same(&a, &out),
                    (Err(x), Err(y)) => assert_eq!(x, y),
                    _ => panic!("result kinds differ"),
                }
            }
        }
    }
}

type DataResult = Result<Out, DataError>;

#[test]
fn downsample_into_matches() {
    for n in [0usize, 1, 2, 10, 64, 65, 200, 256] {
        let s = build(n);
        for ep in [false, true] {
            for max in [1usize, 2, 3, 32, 64] {
                for ratio in [1.0f32, 2.0] {
                    let cfg = DownsamplingConfig::new()
                        .with_max_points(max)
                        .with_preserve_endpoints(ep)
                        .with_min_reduction_ratio(ratio);
                    let mut o1 = Out::new();
                    o1.push(Point2D::new(-1.0, -1.0)).unwrap();
                    let a = s.downsample_lttb::<64>(&cfg);
                    let r = s.downsample_lttb_into(&cfg, &mut o1);
                    match (a, r) {
                        (Ok(a), Ok(())) => same(&a, &o1),
                        (Err(x), Err(y)) => assert_eq!(x, y),
                        _ => panic!("lttb kinds differ"),
                    }
                    let mut o2 = Out::new();
                    o2.push(Point2D::new(-1.0, -1.0)).unwrap();
                    let a = s.downsample_uniform::<64>(&cfg);
                    let r = s.downsample_uniform_into(&cfg, &mut o2);
                    match (a, r) {
                        (Ok(a), Ok(())) => same(&a, &o2),
                        (Err(x), Err(y)) => assert_eq!(x, y),
                        _ => panic!("uniform kinds differ"),
                    }
                }
            }
        }
    }
}

#[test]
fn len_at_most_target_copies() {
    let s = build(20);
    let cfg = AggregationConfig::new().with_target_points(20);
    let mut out = Out::new();
    s.aggregate_into(&cfg, &mut out).unwrap();
    assert_eq!(out.len(), 20);
    let d = DownsamplingConfig::new().with_max_points(20);
    s.downsample_lttb_into(&d, &mut out).unwrap();
    assert_eq!(out.len(), 20);
    s.downsample_uniform_into(&d, &mut out).unwrap();
    assert_eq!(out.len(), 20);
}

#[test]
fn empty_input_clears_out() {
    let s = Series::new();
    let mut out = Out::new();
    out.push(Point2D::new(1.0, 1.0)).unwrap();
    s.aggregate_into(&AggregationConfig::new(), &mut out)
        .unwrap();
    assert!(out.is_empty());
    out.push(Point2D::new(1.0, 1.0)).unwrap();
    s.downsample_lttb_into(&DownsamplingConfig::new(), &mut out)
        .unwrap();
    assert!(out.is_empty());
    out.push(Point2D::new(1.0, 1.0)).unwrap();
    s.downsample_uniform_into(&DownsamplingConfig::new(), &mut out)
        .unwrap();
    assert!(out.is_empty());
}

#[test]
fn buffer_full_matches() {
    type Small = StaticDataSeries<Point2D, 8>;
    let s = build(100);
    let a = AggregationConfig::new().with_target_points(50);
    let d = DownsamplingConfig::new().with_max_points(50);
    let mut out = Small::new();
    let e1 = s.aggregate::<8>(&a).unwrap_err();
    assert_eq!(s.aggregate_into(&a, &mut out).unwrap_err(), e1);
    let e2 = s.downsample_lttb::<8>(&d).unwrap_err();
    assert_eq!(s.downsample_lttb_into(&d, &mut out).unwrap_err(), e2);
    let e3 = s.downsample_uniform::<8>(&d).unwrap_err();
    assert_eq!(s.downsample_uniform_into(&d, &mut out).unwrap_err(), e3);
    // copy-everything path too
    let a = AggregationConfig::new().with_target_points(200);
    assert!(s.aggregate_into(&a, &mut out).is_err());
}
