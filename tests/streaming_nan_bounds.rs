//! `UnifiedStreamingBuffer::bounds()` must describe the points in the buffer
//! after every push, also when every one of them has a NaN coordinate: then
//! there are no bounds, not those of evicted points.
#![cfg(feature = "animations")]

use embedded_charts::data::bounds::DataBounds;
use embedded_charts::data::streaming::*;
use embedded_charts::data::Point2D;

const NAN: f32 = f32::NAN;

/// Bounds of the points without a NaN coordinate, computed here so that the
/// check does not depend on how `calculate_bounds` reports an empty window.
fn expected<const N: usize>(buf: &UnifiedStreamingBuffer<N>) -> Option<DataBounds<f32, f32>> {
    buf.data()
        .filter(|p| !p.x.is_nan() && !p.y.is_nan())
        .fold(None, |acc, p| {
            let mut b = acc.unwrap_or(DataBounds {
                min_x: p.x,
                max_x: p.x,
                min_y: p.y,
                max_y: p.y,
            });
            b.expand_to_include(&p);
            Some(b)
        })
}

fn run<const N: usize>(name: &str, seq: &[(f32, f32)]) {
    // The threshold is lifted so that a full window keeps accepting pushes.
    let config = StreamingConfig::new().with_memory_threshold(100.0);
    let mut buf = UnifiedStreamingBuffer::<N>::with_config(config);
    for (i, &(x, y)) in seq.iter().enumerate() {
        buf.push(Point2D::new(x, y)).unwrap();
        assert_eq!(
            buf.bounds(),
            expected(&buf),
            "capacity {N}, series {name:?}, after push {i}"
        );
    }
}

fn run_all(name: &str, seq: &[(f32, f32)]) {
    run::<1>(name, seq);
    run::<2>(name, seq);
    run::<3>(name, seq);
    run::<8>(name, seq);
}

#[test]
fn only_nan_points_left_gives_no_bounds() {
    let config = StreamingConfig::new().with_memory_threshold(100.0);
    let mut buf = UnifiedStreamingBuffer::<2>::with_config(config);
    buf.push(Point2D::new(1.0, 1.0)).unwrap();
    buf.push(Point2D::new(NAN, 0.0)).unwrap();
    buf.push(Point2D::new(NAN, 0.0)).unwrap();
    assert_eq!(buf.bounds(), None);
}

#[test]
fn bounds_match_the_points_after_every_push() {
    // Runs of NaN longer than every capacity, followed by valid points that
    // lie away from the earlier ones, with NaN in x, in y and in both.
    let mut long_runs = vec![(1.0, 1.0), (2.0, -3.0)];
    long_runs.extend([(NAN, 0.0); 10]);
    long_runs.extend([(50.0, 60.0), (-7.0, 8.0)]);
    long_runs.extend([(0.0, NAN); 10]);
    long_runs.push((5.0, 5.0));
    long_runs.extend([(NAN, NAN); 10]);
    long_runs.extend([(-1.0, -1.0); 3]);
    run_all("long NaN runs", &long_runs);

    let mut nan_first = vec![(NAN, NAN); 10];
    nan_first.extend([(3.0, 4.0), (NAN, 1.0), (1.0, NAN), (2.0, 9.0)]);
    run_all("NaN first", &nan_first);

    let alternating: Vec<_> = (0..40)
        .map(|i| match i % 2 {
            0 => (i as f32, -(i as f32)),
            _ => (NAN, i as f32),
        })
        .collect();
    run_all("alternating", &alternating);

    // Every order of valid and NaN points of length 10.
    for mask in 0..1u32 << 10 {
        let seq: Vec<_> = (0..10)
            .map(|i| match mask >> i & 1 {
                0 => ((i * 7 % 5) as f32, (i * 3 % 4) as f32),
                _ => (NAN, i as f32),
            })
            .collect();
        run_all("all masks", &seq);
    }
}
