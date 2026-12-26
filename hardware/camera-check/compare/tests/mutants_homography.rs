//! The homography and the warp with known answers: written against surviving
//! cargo-mutants mutations. A slip here straightens the wrong picture.

use camera_compare::homography::{rect_corners, warp, Homography, Pt};
use camera_compare::img::Image;

fn close(a: Pt, b: Pt, eps: f64) -> bool {
    (a[0] - b[0]).abs() < eps && (a[1] - b[1]).abs() < eps
}

#[test]
fn from_points_recovers_a_known_projective_map() {
    let h = Homography([1.5, 0.25, 40.0, -0.125, 2.0, 7.0, 0.001, -0.0005]);
    // By hand: w = 0.1 - 0.02 + 1 = 1.08.
    let p = h.apply([100.0, 40.0]);
    assert!(close(p, [200.0 / 1.08, 74.5 / 1.08], 1e-12), "{p:?}");
    // The answer must not depend on where in the list a point stands: the
    // elimination needs its row swaps for some of these orders.
    let base = [[3.0, 5.0], [310.0, 12.0], [290.0, 230.0], [20.0, 215.0]];
    for order in [[0, 1, 2, 3], [2, 0, 3, 1], [3, 2, 1, 0], [1, 3, 0, 2]] {
        let from = order.map(|i: usize| base[i]);
        let got = Homography::from_points(&from, &from.map(|p| h.apply(p))).unwrap();
        for (g, w) in got.0.iter().zip(h.0) {
            assert!((g - w).abs() < 1e-9 * w.abs().max(1.0), "{got:?}");
        }
    }
}

#[test]
fn three_points_on_a_line_are_refused_wherever_they_stand() {
    let rect = rect_corners(320, 240);
    // A slanted line away from the origin, plus one point off it.
    let line = [[110.0, 220.0], [130.0, 260.0], [170.0, 340.0]];
    for odd in 0..4 {
        let mut q = [[400.0, 90.0]; 4];
        for (slot, p) in (0..4).filter(|&i| i != odd).zip(line) {
            q[slot] = p;
        }
        assert!(Homography::from_points(&rect, &q).is_none(), "to, {odd}");
        assert!(Homography::from_points(&q, &rect).is_none(), "from, {odd}");
        assert!(warp(&Image::new(8, 8), &q, 4, 4).is_none());
        // One of the three clearly off the line: a proper quad again.
        let slot = (odd + 1) % 4;
        q[slot][0] += 35.0;
        assert!(Homography::from_points(&rect, &q).is_some(), "near, {odd}");
    }
    // The limit is relative to the size of the quad, so the same thin but
    // real shape is accepted at every scale and a flat one refused.
    for s in [1e-3, 1.0, 1e3] {
        let thin = [[0.0, 0.0], [s, 0.0], [s, 1e-6 * s], [0.0, 1e-6 * s]];
        assert!(Homography::from_points(&thin, &rect).is_some(), "thin {s}");
        let flat = [[0.0, 0.0], [s, 0.0], [s, 1e-10 * s], [0.0, 1e-10 * s]];
        assert!(Homography::from_points(&flat, &rect).is_none(), "flat {s}");
    }
    // Size means the distances between the points, along x plus along y: not
    // where the quad lies, and not less on a diagonal.
    for (x, y) in [(1e5, 0.0), (0.0, 1e5)] {
        let q = rect_corners(1, 1).map(|p| [p[0] + x, p[1] + y]);
        assert!(Homography::from_points(&q, &rect).is_some(), "at {x},{y}");
    }
    let e = 1e-9;
    let diagonal = [[0.0, 0.0], [1.0, 1.0], [1.0 - e, 1.0 + e], [-e, e]];
    assert!(Homography::from_points(&diagonal, &rect).is_none());
}

#[test]
fn rect_corners_go_clockwise_from_the_top_left() {
    assert_eq!(
        rect_corners(320, 240),
        [[0.0, 0.0], [320.0, 0.0], [320.0, 240.0], [0.0, 240.0]]
    );
}

/// The mean over an n x n grid of samples per output pixel, written out.
fn supersampled(cap: &Image, q: &[Pt; 4], w: usize, h: usize, n: usize) -> Image {
    let m = Homography::from_points(&rect_corners(w, h), q).unwrap();
    let mut out = Image::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f64; 3];
            for k in 0..n * n {
                let u = x as f64 + (0.5 + (k % n) as f64) / n as f64;
                let v = y as f64 + (0.5 + (k / n) as f64) / n as f64;
                let [cx, cy] = m.apply([u, v]);
                let p = cap.sample(cx, cy);
                for c in 0..3 {
                    acc[c] += f64::from(p[c]) / (n * n) as f64;
                }
            }
            out.set(x, y, acc.map(|a| a as f32));
        }
    }
    out
}

/// Largest difference of any channel of any pixel.
fn worst(a: &Image, b: &Image) -> f32 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    a.pixels
        .iter()
        .zip(&b.pixels)
        .flat_map(|(p, q)| (0..3).map(move |c| (p[c] - q[c]).abs()))
        .fold(0.0, f32::max)
}

#[test]
fn warp_oversamples_by_the_longest_side_of_the_quad() {
    // A busy capture, so every sampling grid gives a different picture.
    let mut cap = Image::new(80, 80);
    for (i, p) in cap.pixels.iter_mut().enumerate() {
        let v = (i * 2_654_435_761) >> 7;
        *p = [v & 255, (v >> 8) & 255, (v >> 16) & 255].map(|b| b as f32 / 255.0);
    }
    let (w, h) = (10usize, 8usize);
    // One long side each, so each of the four lengths decides the grid once:
    // top, bottom (10 output pixels wide), left, right (8 high).
    for (name, q, n) in [
        ("same size", [[5., 5.], [15., 5.], [15., 13.], [5., 13.]], 1),
        ("top", [[5., 5.], [34., 9.], [15., 13.], [6., 13.]], 3),
        ("bottom", [[7., 5.], [16., 5.], [34., 9.], [5., 12.]], 3),
        ("left", [[5., 5.], [14., 5.], [14., 10.], [6., 28.]], 3),
        ("right", [[5., 5.], [14., 5.], [15., 28.], [6., 11.]], 3),
        (
            "a bit larger",
            [[5., 5.], [17., 5.], [17., 13.], [5., 13.]],
            2,
        ),
        (
            "capped at 4",
            [[2., 3.], [78., 3.], [78., 77.], [2., 77.]],
            4,
        ),
        (
            "smaller",
            [[5.3, 5.2], [8.9, 5.7], [9.4, 9.1], [5.1, 8.6]],
            1,
        ),
    ] {
        let got = warp(&cap, &q, w, h).unwrap();
        for grid in 1..=5 {
            let d = worst(&got, &supersampled(&cap, &q, w, h, grid));
            if grid == n {
                assert!(d < 1e-5, "{name}: differs by {d} from grid {n}");
            } else {
                assert!(d > 1e-2, "{name}: cannot tell grid {grid} from {n}");
            }
        }
    }
}
