//! Checks the results of `src/data/aggregation.rs` against hand-worked examples
//! and against independent reference models written in this file.

use embedded_charts::data::{
    aggregation::{DataAggregation, DownsamplingConfig},
    DataSeries, Point2D, StaticDataSeries,
};

type Series = StaticDataSeries<Point2D, 256>;

fn series(points: &[(f32, f32)]) -> Series {
    let mut s = Series::new();
    for &(x, y) in points {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

/// Points at x = 0, 1, 2, ... with the given y values.
fn from_ys(ys: &[f32]) -> Series {
    let points: Vec<_> = ys.iter().enumerate().map(|(i, &y)| (i as f32, y)).collect();
    series(&points)
}

fn pts(s: &Series) -> Vec<(f32, f32)> {
    s.iter().map(|p| (p.x, p.y)).collect()
}

fn xs(s: &Series) -> Vec<f32> {
    s.iter().map(|p| p.x).collect()
}

/// `min_reduction_ratio` 1.0: always reduce when there are too many points.
fn down(max_points: usize, preserve_endpoints: bool) -> DownsamplingConfig {
    DownsamplingConfig::new()
        .with_max_points(max_points)
        .with_preserve_endpoints(preserve_endpoints)
        .with_min_reduction_ratio(1.0)
}

fn lttb(s: &Series, max_points: usize) -> Series {
    s.downsample_lttb(&down(max_points, true)).unwrap()
}

/// Deterministic pseudo-random numbers (xorshift32).
struct Rng(u32);

impl Rng {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

// --- LTTB: triangle area ----------------------------------------------------

/// Small integer series: every coordinate and every sum is exact in `f32`.
fn generated_series() -> Vec<Vec<(i64, i64)>> {
    let mut rng = Rng(0x1234_5678);
    let mut all = Vec::new();
    for n in 4..=24 {
        for case in 0..40 {
            let mut x = 0;
            let mut points = Vec::new();
            for _ in 0..n {
                points.push((x, i64::from(rng.below(41)) - 20));
                // Half of the series are evenly spaced, half are not.
                x += if case % 2 == 0 {
                    1
                } else {
                    1 + i64::from(rng.below(4))
                };
            }
            all.push(points);
        }
    }
    all
}

fn shifted(points: &[(i64, i64)], dx: i64, dy: i64) -> Series {
    let moved: Vec<_> = points
        .iter()
        .map(|&(x, y)| ((x + dx) as f32, (y + dy) as f32))
        .collect();
    series(&moved)
}

/// Reference bucket limits: bucket `i` covers `1 + i * size .. 1 + (i + 1) * size`,
/// widened to whole points, where `size` is the same `f32` the library documents
/// as (points - 2) / (max_points - 2).
fn reference_buckets(n: usize, max_points: usize) -> Vec<(usize, usize)> {
    let size = (n - 2) as f32 / (max_points - 2) as f32;
    let mut edges = vec![1.0f32];
    for i in 0..max_points - 1 {
        edges.push(edges[i] + size);
    }
    edges
        .windows(2)
        .map(|e| (e[0].floor() as usize, (e[1].ceil() as usize).min(n)))
        .collect()
}

/// Twice the triangle area times the size of the next bucket, by the shoelace
/// formula in exact integers. `next` is the sum of the next bucket's points.
fn exact_area(a: (i64, i64), b: (i64, i64), next: (i64, i64), count: i64) -> i64 {
    let (ax, ay) = (a.0 * count, a.1 * count);
    let (bx, by) = (b.0 * count, b.1 * count);
    let (cx, cy) = next;
    let doubled = (ax * by - bx * ay) + (bx * cy - cx * by) + (cx * ay - ax * cy);
    assert_eq!(doubled % count, 0);
    (doubled / count).abs()
}

/// Checks one LTTB output against the reference. Returns how many picks were
/// decided without a near tie.
fn check_against_reference(points: &[(i64, i64)], max_points: usize) -> usize {
    let n = points.len();
    let out = xs(&lttb(&shifted(points, 0, 0), max_points));
    let context = format!("{points:?} to {max_points}: {out:?}");
    assert_eq!(out.len(), max_points, "{context}");
    assert_eq!(out[0], points[0].0 as f32, "{context}");
    assert_eq!(out[max_points - 1], points[n - 1].0 as f32, "{context}");

    let buckets = reference_buckets(n, max_points);
    let mut previous = points[0];
    let mut clear = 0;
    for i in 0..max_points - 2 {
        let (start, end) = (buckets[i].0, buckets[i].1.min(n - 1));
        let next: &[(i64, i64)] = match buckets.get(i + 1) {
            Some(&(s, e)) if s < e => &points[s..e],
            _ => &points[n - 1..],
        };
        let sum = next.iter().fold((0, 0), |s, p| (s.0 + p.0, s.1 + p.1));
        let area = |p: (i64, i64)| exact_area(previous, p, sum, next.len() as i64);

        let picked = points[start..end]
            .iter()
            .copied()
            .find(|p| p.0 as f32 == out[i + 1])
            .unwrap_or_else(|| panic!("pick {} is outside its bucket: {context}", i + 1));
        let best = points[start..end].iter().map(|&p| area(p)).max().unwrap();
        // The mean of 3 or 6 points is rounded in f32, so candidates whose exact
        // areas agree to 5 digits may be taken in either order.
        let near = |p: (i64, i64)| area(p) as f64 >= best as f64 * (1.0 - 1e-5);
        assert!(
            near(picked),
            "pick {} has area {}, best is {best}: {context}",
            i + 1,
            area(picked)
        );
        if points[start..end].iter().filter(|&&p| near(p)).count() == 1 {
            clear += 1;
        }
        previous = picked;
    }
    clear
}

#[test]
fn lttb_picks_the_largest_triangle() {
    let s = series(&[
        (100.0, 4.0),
        (101.0, 4.0),
        (102.0, 8.0),
        (103.0, 0.0),
        (104.0, 10.0),
    ]);
    assert_eq!(
        pts(&lttb(&s, 3)),
        vec![(100.0, 4.0), (103.0, 0.0), (104.0, 10.0)]
    );
}

#[test]
fn lttb_matches_an_exact_reference() {
    let mut clear = 0;
    let mut cases = 0;
    for points in generated_series() {
        for max_points in 3..points.len() {
            clear += check_against_reference(&points, max_points);
            cases += 1;
        }
    }
    assert!(cases > 8_000 && clear > 50_000, "{cases} cases, {clear}");
}

#[test]
fn lttb_never_repeats_a_point() {
    // Neighbouring buckets can share a point, and on straight stretches every
    // triangle has the area 0.
    let mut all = generated_series();
    all.extend((4..=24).map(|n| (0..n).map(|i| (i, 2 * i)).collect()));
    all.extend((4..=24).map(|n| (0..n).map(|i| (i, i % 2)).collect()));
    all.extend((4..=24).map(|n| (0..n).map(|i| (i, i64::from(i == 2))).collect()));
    for points in all {
        for max_points in 3..points.len() {
            let out = xs(&lttb(&shifted(&points, 0, 0), max_points));
            assert_eq!(out.len(), max_points, "{points:?}");
            let rises = out.windows(2).all(|w| w[0] < w[1]);
            assert!(rises, "{points:?} to {max_points}: {out:?}");
        }
    }
}

#[test]
fn lttb_choice_does_not_depend_on_the_origin() {
    // The largest shift still leaves every coordinate exact in f32 (below 2^24).
    for (dx, dy) in [
        (500, 0),
        (-500, 0),
        (1_000_000, 0),
        (16_000_000, 0),
        (0, 500),
        (0, 16_000_000),
    ] {
        let mut changed = 0;
        let mut cases = 0;
        for points in generated_series() {
            for max_points in 3..points.len() {
                let base = xs(&lttb(&shifted(&points, 0, 0), max_points));
                let moved = xs(&lttb(&shifted(&points, dx, dy), max_points));
                let back: Vec<f32> = moved.iter().map(|x| x - dx as f32).collect();
                changed += usize::from(back != base);
                cases += 1;
            }
        }
        assert_eq!(changed, 0, "of {cases} cases, shifted by ({dx}, {dy})");
    }
}

// --- LTTB: behaviour that no other test pins --------------------------------

#[test]
fn lttb_reduces_at_exactly_the_default_ratio() {
    // 6 / 4 equals the default min_reduction_ratio of 1.5.
    let s = from_ys(&[0.0, 3.0, 1.0, 4.0, 1.0, 5.0]);
    let config = DownsamplingConfig::new().with_max_points(4);
    let out: Series = s.downsample_lttb(&config).unwrap();
    assert_eq!(out.len(), 4);
}

#[test]
fn lttb_output_x_rises_with_a_late_peak() {
    let s = from_ys(&[0.0, 0.0, 0.0, 0.0, 0.0, 100.0]);
    let out = xs(&lttb(&s, 5));
    assert_eq!(out.len(), 5);
    assert!(out.windows(2).all(|w| w[0] < w[1]), "{out:?}");
}

#[test]
fn lttb_picks_tiny_and_huge_peaks() {
    for peak in [0.1, 1e-12] {
        for at in 1..4 {
            let mut ys = [0.0; 5];
            ys[at] = peak;
            assert_eq!(xs(&lttb(&from_ys(&ys), 3)), [0.0, at as f32, 4.0]);
        }
    }
    let s = from_ys(&[0.0, 5e37, 8e37, 0.0, 0.0]);
    assert_eq!(xs(&lttb(&s, 3)), [0.0, 2.0, 4.0]);
    let s = from_ys(&[0.0, 0.0, 8e37, 5e37, 0.0]);
    assert_eq!(xs(&lttb(&s, 3)), [0.0, 2.0, 4.0]);
}

// --- Limits and endpoints ---------------------------------------------------

fn uniform(s: &Series, max_points: usize, preserve_endpoints: bool) -> Series {
    s.downsample_uniform(&down(max_points, preserve_endpoints))
        .unwrap()
}

fn ramp(n: usize) -> Series {
    from_ys(&(0..n).map(|i| i as f32).collect::<Vec<_>>())
}

#[test]
fn uniform_keeps_both_endpoints() {
    let s = ramp(10);
    assert_eq!(xs(&uniform(&s, 5, true)), [0.0, 2.0, 5.0, 7.0, 9.0]);
    // The option is on by default.
    let default = DownsamplingConfig::new().with_max_points(5);
    let out: Series = s.downsample_uniform(&default).unwrap();
    assert_eq!(xs(&out), [0.0, 2.0, 5.0, 7.0, 9.0]);
    assert_eq!(xs(&uniform(&s, 2, true)), [0.0, 9.0]);
    assert_eq!(xs(&uniform(&s, 1, true)), [0.0]);
    assert!(uniform(&s, 0, true).is_empty());
}

#[test]
fn uniform_with_endpoints_is_evenly_spaced_for_every_size() {
    for n in 1..=256usize {
        let s = ramp(n);
        for max_points in 2..=n + 1 {
            let out = xs(&uniform(&s, max_points, true));
            let context = format!("{n} to {max_points}: {out:?}");
            assert_eq!(out.len(), max_points.min(n), "{context}");
            assert_eq!(out[0], 0.0, "{context}");
            assert_eq!(out[out.len() - 1], (n - 1) as f32, "{context}");
            assert!(out.windows(2).all(|w| w[0] < w[1]), "{context}");
            // Every point is the nearest one to its ideal position.
            let step = (n - 1) as f64 / (out.len() - 1).max(1) as f64;
            for (i, &x) in out.iter().enumerate() {
                let off = (f64::from(x) - i as f64 * step).abs();
                assert!(off <= 0.5 + 1e-9, "point {i}: {context}");
            }
        }
    }
}

#[test]
fn uniform_without_endpoints_takes_every_nth_point() {
    let s = ramp(10);
    assert_eq!(xs(&uniform(&s, 5, false)), [0.0, 2.0, 4.0, 6.0, 8.0]);
    assert_eq!(xs(&uniform(&s, 1, false)), [0.0]);
    assert!(uniform(&s, 0, false).is_empty());
    // Step 16 / 7, rounded to the nearest point.
    let expected = [0.0, 2.0, 5.0, 7.0, 9.0, 11.0, 14.0];
    assert_eq!(xs(&uniform(&ramp(16), 7, false)), expected);
}

#[test]
fn lttb_limits() {
    let s = ramp(10);
    for preserve_endpoints in [true, false] {
        let run = |max_points| -> Vec<f32> {
            let out: Series = s
                .downsample_lttb(&down(max_points, preserve_endpoints))
                .unwrap();
            xs(&out)
        };
        assert!(run(0).is_empty());
        assert_eq!(run(1), [0.0]);
        assert_eq!(run(2), [0.0, 9.0]);
        // The first point is always kept, the last one only with the option on.
        let out = run(5);
        assert_eq!(out[0], 0.0);
        assert_eq!(out.contains(&9.0), preserve_endpoints);
        assert_eq!(out.len(), if preserve_endpoints { 5 } else { 4 });
    }
    // A zero limit wins over any reduction ratio.
    for ratio in [0.0, f32::INFINITY, f32::NAN] {
        let config = down(0, true).with_min_reduction_ratio(ratio);
        let out: Series = s.downsample_lttb(&config).unwrap();
        assert!(out.is_empty(), "ratio {ratio}");
    }
}

// --- Group statistics -------------------------------------------------------

#[test]
fn group_stats_min_x_of_unsorted_points() {
    let s = series(&[(5.0, 0.0), (1.0, 0.0), (3.0, 0.0)]);
    let stats = s.calculate_group_stats(s.as_slice()).unwrap();
    assert_eq!((stats.min_x, stats.max_x), (1.0, 5.0));
}
