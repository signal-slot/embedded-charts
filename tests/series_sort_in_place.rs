//! Pins for the scratch-free stable `sort_by_x` / `sort_by_y`.

use embedded_charts::data::{IntPoint, StaticDataSeries};

type S = StaticDataSeries<IntPoint, 256>;

fn rng(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed >> 8
}

fn build(v: &[(i32, i32)]) -> S {
    let mut s = S::new();
    for &(x, y) in v {
        s.push(IntPoint::new(x, y)).unwrap();
    }
    s
}

fn out(s: &S) -> Vec<(i32, i32)> {
    s.as_slice().iter().map(|p| (p.x, p.y)).collect()
}

fn random_vec(n: usize, range: u32, seed: u32) -> Vec<(i32, i32)> {
    let mut s = seed;
    (0..n)
        .map(|i| ((rng(&mut s) % range) as i32, i as i32))
        .collect()
}

#[test]
fn x_sort_matches_reference_stable_sort() {
    for &n in &[0usize, 1, 2, 3, 16, 17, 33, 100, 255, 256] {
        for &range in &[3u32, 20, 1000] {
            let v = random_vec(n, range, 12345 + n as u32);
            let mut s = build(&v);
            s.sort_by_x();
            let mut r = v.clone();
            r.sort_by_key(|p| p.0); // std stable sort
            assert_eq!(out(&s), r, "n={n} range={range}");
        }
    }
}

#[test]
fn y_sort_matches_reference_stable_sort() {
    for &n in &[0usize, 1, 16, 17, 256] {
        for &range in &[2u32, 7, 1000] {
            let v: Vec<(i32, i32)> = random_vec(n, range, 99 + n as u32)
                .into_iter()
                .map(|(a, b)| (b, a))
                .collect();
            let mut s = build(&v);
            s.sort_by_y();
            let mut r = v.clone();
            r.sort_by_key(|p| p.1);
            assert_eq!(out(&s), r, "n={n} range={range}");
        }
    }
}

#[test]
fn equal_x_keeps_insertion_order_of_y() {
    for &n in &[16usize, 17, 200] {
        // x in {0,1}, y strictly distinct and increasing in input order
        let v: Vec<(i32, i32)> = (0..n)
            .map(|i| ((i as i32 * 7) % 2, 1000 - i as i32))
            .collect();
        let mut s = build(&v);
        s.sort_by_x();
        let o = out(&s);
        for w in o.windows(2) {
            assert!(w[0].0 <= w[1].0);
            if w[0].0 == w[1].0 {
                assert!(w[0].1 > w[1].1, "stability violated: {w:?}");
            }
        }
    }
}

#[test]
fn equal_y_keeps_insertion_order_of_x() {
    for &n in &[16usize, 17, 200] {
        let v: Vec<(i32, i32)> = (0..n).map(|i| (i as i32, ((i as i32) * 5) % 3)).collect();
        let mut s = build(&v);
        s.sort_by_y();
        let o = out(&s);
        for w in o.windows(2) {
            assert!(w[0].1 <= w[1].1);
            if w[0].1 == w[1].1 {
                assert!(w[0].0 < w[1].0, "stability violated: {w:?}");
            }
        }
    }
}

#[test]
fn sorted_and_reversed_inputs() {
    for &n in &[0usize, 1, 16, 17, 256] {
        let asc: Vec<(i32, i32)> = (0..n as i32).map(|i| (i, -i)).collect();
        let mut s = build(&asc);
        s.sort_by_x();
        assert_eq!(out(&s), asc);

        let desc: Vec<(i32, i32)> = asc.iter().rev().copied().collect();
        let mut s = build(&desc);
        s.sort_by_x();
        assert_eq!(out(&s), asc);

        // y-sort of the same data: y is descending in `asc`
        let mut s = build(&asc);
        s.sort_by_y();
        assert_eq!(out(&s), desc);
    }
}
