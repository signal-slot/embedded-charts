//! The luma warp, the correlation and the corner search on small images
//! whose answer is known: warps along the axes are compared with direct
//! sampling, the correlation with a plain Pearson formula, and the search
//! with a capture that contains the reference pixel for pixel, so the true
//! corners are exact (no tolerance) and correlate 1.

use camera_calibrate::{refine, warp_gray, Target};
use camera_compare::homography::Pt;
use camera_compare::img::{Gray, Image};

/// Deterministic value in 0..1 for pixel (x, y).
fn noise(x: usize, y: usize) -> f32 {
    let mut v = (x as u64 * 7919 + y as u64 * 104_729 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    v ^= v >> 31;
    v = v.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    v ^= v >> 29;
    (v >> 40) as f32 / (1u64 << 24) as f32
}

/// Grey noise image.
fn noisy(w: usize, h: usize, seed: usize) -> Image {
    let mut img = Image::new(w, h);
    for y in 0..h {
        for x in 0..w {
            img.set(x, y, [noise(x + seed, y); 3]);
        }
    }
    img
}

/// Corners of the box at (x, y) of w x h.
fn quad(x: f64, y: f64, w: f64, h: f64) -> [Pt; 4] {
    [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

#[test]
fn warp_averages_as_many_samples_as_the_longer_scale_needs() {
    let cap = noisy(90, 80, 0).luma();
    let (w, h) = (10usize, 8usize);
    // (x scale, y scale, samples per side): ceil of the larger, 1 to 4.
    for (sx, sy, n) in [
        (1.0, 1.0, 1),
        (3.0, 1.0, 3),
        (1.0, 3.0, 3),
        (0.5, 0.5, 1),
        (2.5, 1.5, 3),
        (6.0, 6.0, 4),
    ] {
        let (x0, y0) = (13.0, 17.0);
        let got = warp_gray(&cap, &quad(x0, y0, sx * w as f64, sy * h as f64), w, h).unwrap();
        assert_eq!((got.width, got.height), (w, h));
        for y in 0..h {
            for x in 0..w {
                let mut sum = 0.0;
                for j in 0..n {
                    for i in 0..n {
                        let at = |k: i32| (f64::from(k) + 0.5) / f64::from(n);
                        sum +=
                            cap.sample(x0 + sx * (x as f64 + at(i)), y0 + sy * (y as f64 + at(j)));
                    }
                }
                let want = sum / (n * n) as f32;
                let g = got.get(x, y);
                assert!(
                    (g - want).abs() < 1e-4,
                    "scale {sx}x{sy} at ({x}, {y}): got {g}, want {want}"
                );
            }
        }
    }
}

#[test]
fn warp_measures_sides_that_run_down_the_still() {
    // The same quad turned by 90 degrees: the panel's width now runs along
    // the still's y axis, and the view must be the turned one, with the same
    // number of samples per pixel.
    let cap = noisy(90, 80, 0).luma();
    let (w, h) = (8usize, 8usize);
    let q = quad(20.0, 20.0, 24.0, 24.0);
    let turned = [q[1], q[2], q[3], q[0]];
    let a = warp_gray(&cap, &q, w, h).unwrap();
    let b = warp_gray(&cap, &turned, w, h).unwrap();
    for y in 0..h {
        for x in 0..w {
            let (g, want) = (b.get(x, y), a.get(w - 1 - y, x));
            assert!((g - want).abs() < 1e-4, "({x}, {y}): {g} vs {want}");
        }
    }
}

/// Radius-1 box blur with clamped edges.
fn blur(g: &Gray, x: usize, y: usize) -> f64 {
    let mut s = 0.0;
    for dy in 0..3 {
        for dx in 0..3 {
            let xx = (x + dx).saturating_sub(1).min(g.width - 1);
            let yy = (y + dy).saturating_sub(1).min(g.height - 1);
            s += f64::from(g.get(xx, yy));
        }
    }
    s / 9.0
}

#[test]
fn correlation_is_pearsons_over_the_pixels_that_count() {
    let reference = noisy(20, 12, 0);
    // Half the reference, half something else, brighter: r well inside 0..1.
    let mut capture = noisy(40, 30, 500);
    for y in 0..12 {
        for x in 0..20 {
            let v = 0.3 + 0.35 * reference.get(x, y)[0] + 0.3 * capture.get(x + 9, y + 7)[0];
            capture.set(x + 9, y + 7, [v; 3]);
        }
    }
    let corners = quad(9.0, 7.0, 20.0, 12.0);
    let mut view = Image::new(20, 12);
    for y in 0..12 {
        for x in 0..20 {
            view.set(x, y, capture.get(x + 9, y + 7));
        }
    }
    let (r, v) = (reference.luma(), view.luma());
    // No, one, overlapping and partly outside rectangles.
    let cases: [&[[usize; 4]]; 4] = [
        &[],
        &[[3, 2, 5, 4]],
        &[[0, 0, 20, 3], [2, 1, 4, 6]],
        &[[15, 9, 100, 100], [50, 0, 5, 5]],
    ];
    for ignore in cases {
        let mut pairs = Vec::new();
        for y in 0..12 {
            for x in 0..20 {
                let inside =
                    |&[a, b, w, h]: &[usize; 4]| (a..a + w).contains(&x) && (b..b + h).contains(&y);
                if !ignore.iter().any(inside) {
                    pairs.push((blur(&r, x, y), blur(&v, x, y)));
                }
            }
        }
        let n = pairs.len() as f64;
        let mr = pairs.iter().map(|p| p.0).sum::<f64>() / n;
        let mv = pairs.iter().map(|p| p.1).sum::<f64>() / n;
        let sum = |f: &dyn Fn(f64, f64) -> f64| -> f64 {
            pairs.iter().map(|p| f(p.0 - mr, p.1 - mv)).sum()
        };
        let want = sum(&|a, b| a * b) / (sum(&|a, _| a * a) * sum(&|_, b| b * b)).sqrt();
        assert!(want > 0.2 && want < 0.95, "{ignore:?}: weak case {want}");
        let got = Target::new(&reference, ignore)
            .unwrap()
            .correlation(&capture.luma(), &corners)
            .unwrap();
        assert!(
            (got - want).abs() < 1e-5,
            "{ignore:?}: got {got}, want {want}"
        );
    }
}

#[test]
fn a_flat_view_correlates_zero_and_does_not_move() {
    let target = Target::new(&noisy(20, 12, 0), &[]).unwrap();
    let flat = Image::filled(60, 50, [0.5; 3]).luma();
    let start = quad(20.0, 20.0, 20.0, 12.0);
    assert_eq!(target.correlation(&flat, &start), Some(0.0));
    let r = refine(&flat, &target, &start).unwrap();
    assert_eq!((r.start, r.end, r.moves), (0.0, 0.0, 0));
    assert_eq!(r.corners, start);
    // The start, then one round of 20 per step size.
    assert_eq!(r.evaluations, 101);
}

#[test]
fn references_are_at_least_eight_by_eight() {
    for (w, h, ok) in [(8, 8, true), (7, 8, false), (8, 7, false)] {
        let r = Target::new(&noisy(w, h, 0), &[]);
        assert_eq!(r.is_ok(), ok, "{w}x{h}");
        if let Err(e) = r {
            assert_eq!(e, format!("reference is only {w}x{h}"));
        }
    }
}

/// A capture holding `reference` unchanged at (x, y), noise around it.
fn paste(reference: &Image, x: usize, y: usize, w: usize, h: usize) -> Image {
    let mut img = noisy(w, h, 900);
    for yy in 0..reference.height {
        for xx in 0..reference.width {
            img.set(x + xx, y + yy, reference.get(xx, yy));
        }
    }
    img
}

#[test]
fn one_coarse_move_undoes_each_of_the_twenty_offsets() {
    let reference = noisy(40, 30, 0);
    let capture = paste(&reference, 20, 15, 80, 60).luma();
    let truth = quad(20.0, 15.0, 40.0, 30.0);
    let target = Target::new(&reference, &[]).unwrap();
    let check = |start: [Pt; 4], moves: usize| {
        let r = refine(&capture, &target, &start).unwrap();
        assert_eq!(r.corners, truth, "from {start:?}: {r:?}");
        assert_eq!(r.moves, moves, "from {start:?}: {r:?}");
        // The start, then 20 per move and per step size's last round.
        assert_eq!(r.evaluations, 1 + 20 * (moves + 5), "from {start:?}");
        assert!((r.end - 1.0).abs() < 1e-6, "from {start:?}: {r:?}");
        assert_eq!(Some(r.start), target.correlation(&capture, &start));
    };
    check(truth, 0);
    for d in [[4.0, 0.0], [-4.0, 0.0], [0.0, 4.0], [0.0, -4.0]] {
        for i in 0..4 {
            let mut start = truth;
            start[i][0] += d[0];
            start[i][1] += d[1];
            check(start, 1);
        }
        check(truth.map(|p| [p[0] + d[0], p[1] + d[1]]), 1);
    }
}

#[test]
fn equal_gains_take_the_earlier_corner() {
    // Vertical stripes look the same upside down, so moving the top-left or
    // the bottom-left corner gains the same. Both start 1/8 px to the
    // right: one quarter-px step on either helps, a second does not.
    let mut capture = Image::new(80, 60);
    for y in 0..60 {
        for x in 0..80 {
            let v = 0.5 + 0.4 * (x as f32 * 0.7).sin();
            capture.set(x, y, [v; 3]);
        }
    }
    let mut reference = Image::new(40, 30);
    for y in 0..30 {
        for x in 0..40 {
            reference.set(x, y, capture.get(x + 20, y));
        }
    }
    let target = Target::new(&reference, &[]).unwrap();
    let mut start = quad(20.0, 15.0, 40.0, 30.0);
    start[0][0] += 0.125;
    start[3][0] += 0.125;
    let r = refine(&capture.luma(), &target, &start).unwrap();
    let mut want = start;
    want[0][0] -= 0.25;
    assert_eq!((r.corners, r.moves), (want, 1), "{r:?}");
}

#[test]
fn equal_shifts_take_right_before_left_and_down_before_up() {
    // The reference is its own mirror image; the capture shows it twice, 4
    // px to either side of the start, so both 4-px shifts of the whole quad
    // gain the same.
    let start = quad(20.0, 20.0, 31.0, 31.0);
    let pattern = |a: usize, b: usize| noise(a.abs_diff(15), b);
    for down in [false, true] {
        let mut reference = Image::new(31, 31);
        let mut capture = Image::new(71, 71);
        let at = |a: usize, b: usize| if down { (b, a) } else { (a, b) };
        for a in 0..31 {
            for b in 0..31 {
                let (x, y) = at(a, b);
                reference.set(x, y, [pattern(a, b); 3]);
                for shift in [16, 24] {
                    let (x, y) = at(a + shift, b + 20);
                    let v = capture.get(x, y)[0] + 0.5 * pattern(a, b);
                    capture.set(x, y, [v; 3]);
                }
            }
        }
        let target = Target::new(&reference, &[]).unwrap();
        let r = refine(&capture.luma(), &target, &start).unwrap();
        for (g, s) in r.corners.iter().zip(&start) {
            let want = if down {
                [s[0], s[1] + 4.0]
            } else {
                [s[0] + 4.0, s[1]]
            };
            assert!(
                (g[0] - want[0]).hypot(g[1] - want[1]) <= 1.0,
                "down {down}: {r:?}"
            );
        }
    }
}
