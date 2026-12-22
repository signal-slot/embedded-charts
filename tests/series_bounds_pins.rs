//! Exact-behaviour pins for `data::series` and `data::bounds`.
//!
//! Guard for later stack-use cuts in those files. Complements (does not
//! repeat) `data_series_comprehensive.rs` and `data_bounds_comprehensive.rs`.

use embedded_charts::data::bounds::{
    calculate_bounds, calculate_multi_series_bounds, DataBounds, FloatBounds, IntBounds,
};
use embedded_charts::data::point::{IntPoint, Point2D};
use embedded_charts::data::series::{DataSeries, MultiSeries, StaticDataSeries};
use embedded_charts::error::DataError;

fn pts(n: usize) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for i in 0..n {
        s.push(Point2D::new(i as f32, (i * 2) as f32)).unwrap();
    }
    s
}

fn xy(s: &[Point2D]) -> Vec<(f32, f32)> {
    s.iter().map(|p| (p.x, p.y)).collect()
}

#[test]
fn static_series_sizes_0_1_2_16_256() {
    for &n in &[0usize, 1, 2, 16, 256] {
        let s = pts(n);
        assert_eq!(s.len(), n);
        assert_eq!(DataSeries::len(&s), n);
        assert_eq!(s.is_empty(), n == 0);
        assert_eq!(s.capacity(), 256);
        assert_eq!(s.remaining_capacity(), 256 - n);
        assert_eq!(s.is_full(), n == 256);
        assert_eq!(s.as_slice().len(), n);
        assert_eq!(s.data().len(), n);
        assert_eq!(s.iter().count(), n);
        assert_eq!(s.iter_ref().len(), n);
        assert_eq!(DataSeries::iter(&s).len(), n);
        assert_eq!(DataSeries::get(&s, n), None);
        if n > 0 {
            let last = DataSeries::get(&s, n - 1).unwrap();
            assert_eq!((last.x, last.y), ((n - 1) as f32, (2 * (n - 1)) as f32));
            let b = s.bounds().unwrap();
            assert_eq!(
                (b.min_x, b.max_x, b.min_y, b.max_y),
                (0.0, (n - 1) as f32, 0.0, (2 * (n - 1)) as f32)
            );
        } else {
            assert_eq!(s.bounds().unwrap_err(), DataError::InsufficientData);
        }
    }
}

#[test]
fn static_series_iterators_agree_and_size_hints() {
    let s = pts(16);
    let a: Vec<_> = s.iter().collect();
    let b: Vec<_> = DataSeries::iter(&s).collect();
    let c: Vec<_> = s.iter_ref().copied().collect();
    assert_eq!(a, b);
    assert_eq!(a, c);
    assert_eq!(xy(&a)[15], (15.0, 30.0));
    let mut it = DataSeries::iter(&s);
    assert_eq!(it.size_hint(), (16, Some(16)));
    it.next();
    it.next();
    assert_eq!(it.size_hint(), (14, Some(14)));
    let mut r = s.iter_ref();
    assert_eq!(r.size_hint(), (16, Some(16)));
    r.next();
    assert_eq!(r.size_hint(), (15, Some(15)));
    // exhaustion is fused in practice
    let mut it = DataSeries::iter(&s);
    for _ in 0..16 {
        assert!(it.next().is_some());
    }
    assert!(it.next().is_none());
    assert!(it.next().is_none());
    assert_eq!(it.size_hint(), (0, Some(0)));
}

#[test]
fn static_series_overflow_and_extend() {
    let mut s = StaticDataSeries::<Point2D, 4>::new();
    for i in 0..4 {
        s.push(Point2D::new(i as f32, 0.0)).unwrap();
    }
    assert!(s.is_full());
    assert_eq!(s.push(Point2D::new(9.0, 9.0)), Err(DataError::BufferFull));
    assert_eq!(s.len(), 4);
    assert_eq!(s.as_slice()[3].x, 3.0);

    // extend stops at the first failing point, keeping the earlier ones
    let mut e = StaticDataSeries::<Point2D, 3>::new();
    let r = e.extend((0..10).map(|i| Point2D::new(i as f32, 1.0)));
    assert_eq!(r, Err(DataError::BufferFull));
    assert_eq!(xy(e.as_slice()), vec![(0.0, 1.0), (1.0, 1.0), (2.0, 1.0)]);

    let r = StaticDataSeries::<Point2D, 2>::from_tuples(&[(1.0, 2.0), (3.0, 4.0), (5.0, 6.0)]);
    assert_eq!(r.unwrap_err(), DataError::BufferFull);
    let ok = StaticDataSeries::<Point2D, 2>::from_tuples(&[(1.0, 2.0), (3.0, 4.0)]).unwrap();
    assert_eq!(xy(ok.as_slice()), vec![(1.0, 2.0), (3.0, 4.0)]);
    let empty = StaticDataSeries::<Point2D, 2>::from_tuples(&[]).unwrap();
    assert!(empty.is_empty());
    assert_eq!(empty.label(), None);

    s.clear();
    assert_eq!(
        (s.len(), s.remaining_capacity(), s.is_full()),
        (0, 4, false)
    );
}

#[test]
fn static_series_labels() {
    let mut s = StaticDataSeries::<Point2D, 2>::new();
    assert_eq!(s.label(), None);
    s.set_label("abc");
    assert_eq!(s.label(), Some("abc"));
    // exactly 32 bytes fits, 33 is truncated to 32
    let l32 = "0123456789abcdef0123456789abcdef";
    s.set_label(l32);
    assert_eq!(s.label(), Some(l32));
    s.set_label("fedcba9876543210fedcba9876543210X");
    assert_eq!(s.label(), Some("fedcba9876543210fedcba9876543210"));
    s.set_label("");
    assert_eq!(s.label(), Some(""));
    assert_eq!(
        StaticDataSeries::<Point2D, 2>::with_label("w").label(),
        Some("w")
    );
    // too-long label at construction is truncated
    let long = StaticDataSeries::<Point2D, 2>::with_label(&"z".repeat(33));
    assert_eq!(long.label(), Some("z".repeat(32).as_str()));
    // clear keeps the label
    let mut c = StaticDataSeries::<Point2D, 2>::with_label("keep");
    c.clear();
    assert_eq!(c.label(), Some("keep"));
}

fn lcg(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed >> 8
}

#[test]
fn sort_by_x_and_y_across_insertion_merge_threshold() {
    // <=16 uses insertion sort, >16 uses merge sort; results must match std.
    for &n in &[0usize, 1, 2, 3, 16, 17, 33, 256] {
        let mut seed = 12345u32 ^ n as u32;
        let mut s = StaticDataSeries::<IntPoint, 256>::new();
        let mut reference = Vec::new();
        for i in 0..n {
            let x = (lcg(&mut seed) % 50) as i32 - 25;
            let y = (lcg(&mut seed) % 50) as i32 - 25;
            s.push(IntPoint::new(x, y)).unwrap();
            reference.push((x, y, i));
        }
        let mut bx = s.clone();
        bx.sort_by_x();
        let xs: Vec<i32> = bx.as_slice().iter().map(|p| p.x).collect();
        let mut want: Vec<i32> = reference.iter().map(|r| r.0).collect();
        want.sort();
        assert_eq!(xs, want, "sort_by_x n={n}");
        // multiset of points is preserved
        let mut a: Vec<_> = bx.as_slice().iter().map(|p| (p.x, p.y)).collect();
        let mut b: Vec<_> = reference.iter().map(|r| (r.0, r.1)).collect();
        a.sort();
        b.sort();
        assert_eq!(a, b);

        let mut by = s.clone();
        by.sort_by_y();
        let ys: Vec<i32> = by.as_slice().iter().map(|p| p.y).collect();
        let mut want: Vec<i32> = reference.iter().map(|r| r.1).collect();
        want.sort();
        assert_eq!(ys, want, "sort_by_y n={n}");
    }
}

#[test]
fn sort_is_stable_on_equal_keys() {
    for &n in &[10usize, 40] {
        let mut s = StaticDataSeries::<IntPoint, 64>::new();
        for i in 0..n {
            // few distinct x values; y records original order
            s.push(IntPoint::new((i % 3) as i32, i as i32)).unwrap();
        }
        s.sort_by_x();
        for w in s.as_slice().windows(2) {
            assert!(
                w[0].x < w[1].x || (w[0].x == w[1].x && w[0].y < w[1].y),
                "n={n}"
            );
        }
        let mut t = StaticDataSeries::<IntPoint, 64>::new();
        for i in 0..n {
            t.push(IntPoint::new(i as i32, (i % 4) as i32)).unwrap();
        }
        t.sort_by_y();
        for w in t.as_slice().windows(2) {
            assert!(
                w[0].y < w[1].y || (w[0].y == w[1].y && w[0].x < w[1].x),
                "n={n}"
            );
        }
    }
}

#[test]
fn sort_exact_small_example() {
    let mut s = StaticDataSeries::<IntPoint, 8>::new();
    for &(x, y) in &[(3, 1), (1, 9), (2, 5), (1, 2), (0, 7)] {
        s.push(IntPoint::new(x, y)).unwrap();
    }
    s.sort_by_x();
    let v: Vec<_> = s.as_slice().iter().map(|p| (p.x, p.y)).collect();
    assert_eq!(v, vec![(0, 7), (1, 9), (1, 2), (2, 5), (3, 1)]);
    s.sort_by_y();
    let v: Vec<_> = s.as_slice().iter().map(|p| (p.x, p.y)).collect();
    assert_eq!(v, vec![(3, 1), (1, 2), (2, 5), (0, 7), (1, 9)]);
}

#[test]
fn multi_series_exact() {
    let mut m = MultiSeries::<Point2D, 2, 4>::new();
    assert!(m.is_empty());
    assert_eq!(m.series_count(), 0);
    assert_eq!(
        m.combined_bounds().unwrap_err(),
        DataError::InsufficientData
    );
    assert!(m.get_series(0).is_none());

    let a = StaticDataSeries::<Point2D, 4>::from_tuples(&[(0.0, 1.0), (2.0, 3.0)]).unwrap();
    let b = StaticDataSeries::<Point2D, 4>::from_tuples(&[(-1.0, 0.5), (1.0, 10.0)]).unwrap();
    assert_eq!(m.add_series(a).unwrap(), 0);
    assert_eq!(m.add_series(b).unwrap(), 1);
    assert_eq!(
        m.add_series(StaticDataSeries::new()),
        Err(DataError::BufferFull)
    );
    assert_eq!(m.series_count(), 2);
    assert!(!m.is_empty());
    let cb = m.combined_bounds().unwrap();
    assert_eq!(
        (cb.min_x, cb.max_x, cb.min_y, cb.max_y),
        (-1.0, 2.0, 0.5, 10.0)
    );
    assert_eq!(m.iter_series().count(), 2);
    assert_eq!(m.get_series(1).unwrap().len(), 2);
    m.get_series_mut(0)
        .unwrap()
        .push(Point2D::new(50.0, -4.0))
        .unwrap();
    let cb = m.combined_bounds().unwrap();
    assert_eq!(
        (cb.min_x, cb.max_x, cb.min_y, cb.max_y),
        (-1.0, 50.0, -4.0, 10.0)
    );
    assert!(m.get_series(2).is_none());

    // an empty member series makes combined_bounds fail
    m.get_series_mut(1).unwrap().clear();
    assert_eq!(
        m.combined_bounds().unwrap_err(),
        DataError::InsufficientData
    );
    m.clear();
    assert!(m.is_empty());
}

#[cfg(feature = "animations")]
mod sliding {
    use super::*;
    use embedded_charts::data::series::SlidingWindowSeries;

    fn chron(w: &SlidingWindowSeries<Point2D, 4>) -> Vec<f32> {
        w.iter_chronological().map(|p| p.x).collect()
    }

    #[test]
    fn slides_past_capacity() {
        let mut w = SlidingWindowSeries::<Point2D, 4>::new();
        assert_eq!((w.current_len(), w.capacity(), w.is_full()), (0, 4, false));
        assert_eq!(DataSeries::len(&w), 0);
        assert!(DataSeries::is_empty(&w));
        assert_eq!(chron(&w), Vec::<f32>::new());
        assert!(DataSeries::get(&w, 0).is_none());
        for i in 0..3 {
            w.push(Point2D::new(i as f32, 0.0));
        }
        assert_eq!((w.current_len(), w.is_full()), (3, false));
        assert_eq!(chron(&w), vec![0.0, 1.0, 2.0]);
        w.push(Point2D::new(3.0, 0.0));
        assert!(w.is_full());
        assert_eq!(chron(&w), vec![0.0, 1.0, 2.0, 3.0]);
        w.push(Point2D::new(4.0, 0.0));
        assert_eq!((w.current_len(), w.is_full()), (4, true));
        assert_eq!(chron(&w), vec![1.0, 2.0, 3.0, 4.0]);
        for i in 5..=10 {
            w.push(Point2D::new(i as f32, 0.0));
        }
        assert_eq!(chron(&w), vec![7.0, 8.0, 9.0, 10.0]);
        for k in 0..4 {
            assert_eq!(DataSeries::get(&w, k).unwrap().x, 7.0 + k as f32);
        }
        assert!(DataSeries::get(&w, 4).is_none());
        let t: Vec<f32> = DataSeries::iter(&w).map(|p| p.x).collect();
        assert_eq!(t, vec![7.0, 8.0, 9.0, 10.0]);
        let i: Vec<f32> = w.iter().map(|p| p.x).collect();
        assert_eq!(i, t);
        w.clear();
        assert_eq!((w.current_len(), w.is_full()), (0, false));
        w.push(Point2D::new(1.0, 1.0));
        assert_eq!(chron(&w), vec![1.0]);
    }

    #[test]
    fn sizes_and_labels() {
        for &n in &[0usize, 1, 2, 16, 256] {
            let mut w = SlidingWindowSeries::<Point2D, 16>::new();
            for i in 0..n {
                w.push(Point2D::new(i as f32, 0.0));
            }
            let len = n.min(16);
            assert_eq!(w.current_len(), len);
            assert_eq!(w.is_full(), n >= 16);
            let got: Vec<f32> = w.iter().map(|p| p.x).collect();
            let want: Vec<f32> = (n - len..n).map(|i| i as f32).collect();
            assert_eq!(got, want);
        }
        let mut w = SlidingWindowSeries::<Point2D, 1>::new();
        w.push(Point2D::new(1.0, 0.0));
        w.push(Point2D::new(2.0, 0.0));
        assert_eq!(w.iter().map(|p| p.x).collect::<Vec<_>>(), vec![2.0]);
        let mut l = SlidingWindowSeries::<Point2D, 2>::with_label("win");
        assert_eq!(l.label(), Some("win"));
        l.set_label(&"q".repeat(33));
        assert_eq!(l.label(), Some("q".repeat(32).as_str()));
        l.clear();
        assert_eq!(l.label(), Some("q".repeat(32).as_str()));
        assert_eq!(SlidingWindowSeries::<Point2D, 2>::default().label(), None);
    }
}

// ---------------------------------------------------------------- bounds

#[test]
fn bounds_new_width_height_contains() {
    let b = DataBounds::new(-2.0f32, 6.0, 1.0, 4.5).unwrap();
    assert_eq!((b.width(), b.height()), (8.0, 3.5));
    assert!(b.contains(&Point2D::new(-2.0, 1.0)));
    assert!(b.contains(&Point2D::new(6.0, 4.5)));
    assert!(!b.contains(&Point2D::new(6.01, 2.0)));
    assert!(!b.contains(&Point2D::new(0.0, 0.99)));
    assert!(!b.contains(&Point2D::new(f32::NAN, 2.0)));
    assert_eq!(
        DataBounds::new(1, 0, 0, 0).unwrap_err(),
        DataError::InvalidDataPoint
    );
    let ib: IntBounds = DataBounds::new(-5, 5, 0, 0).unwrap();
    assert_eq!((ib.width(), ib.height()), (10, 0));
}

#[test]
fn calculate_bounds_sizes() {
    let e = calculate_bounds(core::iter::empty::<Point2D>());
    assert_eq!(e.unwrap_err(), DataError::InsufficientData);
    let one = calculate_bounds(core::iter::once(Point2D::new(3.0, -4.0))).unwrap();
    assert_eq!(
        (one.min_x, one.max_x, one.min_y, one.max_y),
        (3.0, 3.0, -4.0, -4.0)
    );
    let two =
        calculate_bounds([Point2D::new(3.0, -4.0), Point2D::new(-1.0, 8.0)].into_iter()).unwrap();
    assert_eq!(
        (two.min_x, two.max_x, two.min_y, two.max_y),
        (-1.0, 3.0, -4.0, 8.0)
    );
    for &n in &[16usize, 256] {
        // zig-zag y so extremes are interior
        let v: Vec<Point2D> = (0..n)
            .map(|i| {
                Point2D::new(
                    i as f32 - 8.0,
                    if i % 2 == 0 { -(i as f32) } else { i as f32 },
                )
            })
            .collect();
        let b = calculate_bounds(v.iter().copied()).unwrap();
        let last_odd = if (n - 1) % 2 == 1 { n - 1 } else { n - 2 } as f32;
        let last_even = if (n - 1) % 2 == 0 { n - 1 } else { n - 2 } as f32;
        assert_eq!(b.min_x, -8.0);
        assert_eq!(b.max_x, n as f32 - 9.0);
        assert_eq!(b.min_y, -last_even);
        assert_eq!(b.max_y, last_odd);
    }
}

#[test]
fn multi_series_bounds_function() {
    let none: Vec<Vec<Point2D>> = vec![];
    assert_eq!(
        calculate_multi_series_bounds(none.into_iter().map(|v| v.into_iter())).unwrap_err(),
        DataError::InsufficientData
    );
    let s = vec![
        vec![Point2D::new(0.0, 0.0), Point2D::new(1.0, 1.0)],
        vec![Point2D::new(-3.0, 2.0)],
        vec![Point2D::new(5.0, -7.0)],
    ];
    let b = calculate_multi_series_bounds(s.into_iter().map(|v| v.into_iter())).unwrap();
    assert_eq!((b.min_x, b.max_x, b.min_y, b.max_y), (-3.0, 5.0, -7.0, 2.0));
    // an empty series anywhere is an error, even after the first
    let s = vec![vec![Point2D::new(0.0, 0.0)], vec![]];
    assert_eq!(
        calculate_multi_series_bounds(s.into_iter().map(|v| v.into_iter())).unwrap_err(),
        DataError::InsufficientData
    );
}

#[test]
fn expand_and_merge_exact() {
    let mut b = DataBounds::new(0.0f32, 1.0, 0.0, 1.0).unwrap();
    b.expand_to_include(&Point2D::new(0.5, 0.5));
    assert_eq!(b, DataBounds::new(0.0, 1.0, 0.0, 1.0).unwrap());
    b.expand_to_include(&Point2D::new(-2.0, 3.0));
    assert_eq!(b, DataBounds::new(-2.0, 1.0, 0.0, 3.0).unwrap());
    let o = DataBounds::new(0.5f32, 4.0, -1.0, 2.0).unwrap();
    let m = b.merge(&o);
    assert_eq!(m, DataBounds::new(-2.0, 4.0, -1.0, 3.0).unwrap());
    assert_eq!(m, o.merge(&b));
    assert_eq!(b.merge(&b), b);
}

#[test]
fn with_padding_exact() {
    let b: FloatBounds = DataBounds::new(0.0, 10.0, -4.0, 4.0).unwrap();
    assert_eq!(b.with_padding(0.0), b);
    assert_eq!(
        b.with_padding(10.0),
        DataBounds::new(-1.0, 11.0, -4.8, 4.8).unwrap()
    );
    assert_eq!(
        b.with_padding(50.0),
        DataBounds::new(-5.0, 15.0, -8.0, 8.0).unwrap()
    );
    // negative padding shrinks; may produce inverted bounds (no validation)
    let s = b.with_padding(-50.0);
    assert_eq!((s.min_x, s.max_x, s.min_y, s.max_y), (5.0, 5.0, 0.0, 0.0));
    // degenerate range stays put
    let d: FloatBounds = DataBounds::new(3.0, 3.0, 3.0, 3.0).unwrap();
    assert_eq!(d.with_padding(100.0), d);
}

#[test]
fn nice_bounds_equal_min_max_and_zero() {
    let z: FloatBounds = DataBounds::new(0.0, 0.0, 0.0, 0.0).unwrap();
    assert_eq!(z.nice_bounds(), z);
    // zero range is preserved around its centre
    let e: FloatBounds = DataBounds::new(7.0, 7.0, -3.0, -3.0).unwrap();
    assert_eq!(e.nice_bounds(), e);
}

// Without any math backend feature nice_bounds uses a degenerate fallback.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[test]
fn nice_bounds_exact_round_ranges() {
    // A range that is already 1/2/5/10 * 10^k keeps its width, centred.
    let b: FloatBounds = DataBounds::new(0.0, 10.0, 0.0, 100.0).unwrap();
    assert_eq!(b.nice_bounds(), b);
    let b: FloatBounds = DataBounds::new(0.0, 2.0, 0.0, 5.0).unwrap();
    assert_eq!(
        b.nice_bounds(),
        DataBounds::new(0.0, 2.0, 0.0, 5.0).unwrap()
    );
    // Non-round ranges grow to the next 1/2/5/10 step, centred.
    let b: FloatBounds = DataBounds::new(0.0, 3.0, 0.0, 6.0).unwrap();
    assert_eq!(
        b.nice_bounds(),
        DataBounds::new(-1.0, 4.0, -2.0, 8.0).unwrap()
    );
    let b: FloatBounds = DataBounds::new(-100.0, -10.0, -50.0, -5.0).unwrap();
    let n = b.nice_bounds();
    assert_eq!((n.width(), n.height()), (100.0, 50.0));
    assert_eq!(
        ((n.min_x + n.max_x) / 2.0, (n.min_y + n.max_y) / 2.0),
        (-55.0, -27.5)
    );
    // crossing zero
    let b: FloatBounds = DataBounds::new(-5.0, 5.0, -10.0, 10.0).unwrap();
    assert_eq!(b.nice_bounds(), b);
}

#[cfg(feature = "floating-point")]
#[test]
fn nice_bounds_awkward_ranges_float_backend() {
    // The integer/fixed/CORDIC backends cannot represent these magnitudes, so
    // exact values are pinned only for the float backend.
    let w = |b: FloatBounds| (b.width(), b.height());
    let b: FloatBounds = DataBounds::new(0.0, 1e6, 0.0, 1e9).unwrap();
    let n = b.nice_bounds();
    assert_eq!(w(n), (1e6, 1e9));
    let b: FloatBounds = DataBounds::new(1e-10, 2e-10, 1e-10, 2e-10).unwrap();
    let n = b.nice_bounds();
    assert!(n.width() > 0.9e-10 && n.width() < 1.1e-10, "{:?}", n);
    let b: FloatBounds = DataBounds::new(0.0001, 0.0003, 0.0, 0.0001).unwrap();
    let n = b.nice_bounds();
    assert!(n.width() > 1.9e-4 && n.width() < 2.1e-4, "{:?}", n);
    let b: FloatBounds = DataBounds::new(1.2, 8.7, 2.3, 17.8).unwrap();
    let n = b.nice_bounds();
    assert_eq!(w(n), (10.0, 20.0));
    // the power-of-ten divisor is computed approximately, so allow float noise
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    assert!(near(n.min_x, -0.05) && near(n.max_x, 9.95), "{:?}", n);
    assert!(near(n.min_y, 0.05) && near(n.max_y, 20.05), "{:?}", n);
}
