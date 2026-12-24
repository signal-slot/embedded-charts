//! Exact answers of the image primitives on tiny hand-made images. Written
//! against surviving cargo-mutants mutations: every score and corner is built
//! from these functions, so an index or a rounding slip here moves a verdict.

use camera_compare::img::{luma, percentile, to_u8, Gray, Image};

/// 3x2, a different value in every pixel and channel, all exact in f32.
fn small() -> Image {
    let mut img = Image::new(3, 2);
    for y in 0..2 {
        for x in 0..3 {
            let v = (x * x + 5 * y * (x + 1)) as f32;
            img.set(x, y, [v, 2.0 * v + 1.0, 32.0 - v]);
        }
    }
    img
}

fn channel(img: &Image, c: usize) -> Gray {
    Gray {
        width: img.width,
        height: img.height,
        values: img.pixels.iter().map(|p| p[c]).collect(),
    }
}

/// Channel 0 of [`small`] is 0 1 4 / 5 11 19.
#[test]
fn bilinear_samples_have_known_values() {
    let img = small();
    let gray = channel(&img, 0);
    for (x, y, want) in [
        // Pixel centres.
        (0.5, 0.5, 0.0),
        (1.5, 0.5, 1.0),
        (2.5, 0.5, 4.0),
        (0.5, 1.5, 5.0),
        (1.5, 1.5, 11.0),
        (2.5, 1.5, 19.0),
        // Along x, along y and both.
        (0.75, 0.5, 0.25),
        (2.25, 0.5, 3.25),
        (1.5, 0.75, 3.5),
        // Rows at x = 2.25: 3.25 and 17; a quarter of the way down.
        (2.25, 0.75, 6.6875),
        // Outside: the edge pixels repeat, on every side.
        (-7.0, 0.5, 0.0),
        (0.1, 1.5, 5.0),
        (2.9, 0.5, 4.0),
        (30.0, 1.5, 19.0),
        (1.5, -3.0, 1.0),
        (1.5, 1.9, 11.0),
        (1.5, 40.0, 11.0),
        (99.0, 99.0, 19.0),
    ] {
        assert_eq!(gray.sample(x, y), want, "gray at ({x}, {y})");
        let p = img.sample(x, y);
        assert_eq!(p, [want, 2.0 * want + 1.0, 32.0 - want], "at ({x}, {y})");
    }
}

#[test]
fn downscale_averages_whole_blocks_and_drops_the_rest() {
    let g = Gray {
        width: 5,
        height: 5,
        values: (0..25).map(|i| (i * i) as f32).collect(),
    };
    let d = g.downscale(2);
    assert_eq!((d.width, d.height), (2, 2));
    // Block (bx, by) holds i, i+1, i+5, i+6 with i = 2 bx + 10 by.
    let want = |i: i32| (i * i + (i + 1).pow(2) + (i + 5).pow(2) + (i + 6).pow(2)) as f32 / 4.0;
    assert_eq!(d.values, vec![want(0), want(2), want(10), want(12)]);
    let same = g.downscale(1);
    assert_eq!((same.width, same.height), (5, 5));
    assert_eq!(same.values, g.values);
}

#[test]
fn box_blur_is_the_clamped_window_mean() {
    // Not square, no symmetry: x and y cannot be swapped unnoticed.
    let (w, h) = (5usize, 4usize);
    let g = Gray {
        width: w,
        height: h,
        values: (0..w * h).map(|i| ((i * 7) % 13) as f32).collect(),
    };
    for r in 0..=2i64 {
        let b = g.box_blur(r as usize);
        assert_eq!((b.width, b.height), (w, h));
        for y in 0..h {
            for x in 0..w {
                let mut s = 0.0f32;
                for dy in -r..=r {
                    for dx in -r..=r {
                        let xx = (x as i64 + dx).clamp(0, w as i64 - 1) as usize;
                        let yy = (y as i64 + dy).clamp(0, h as i64 - 1) as usize;
                        s += g.values[yy * w + xx];
                    }
                }
                let want = s / ((2 * r + 1) * (2 * r + 1)) as f32;
                let got = b.get(x, y);
                assert!((got - want).abs() < 1e-5, "r={r} ({x},{y}): {got} {want}");
            }
        }
    }
}

#[test]
fn block_means_average_partial_blocks_over_what_exists() {
    let mut img = Image::new(5, 3);
    for y in 0..3 {
        for x in 0..5 {
            let v = (x + 10 * y) as f32;
            img.set(x, y, [v, 2.0 * v, 100.0 - v]);
        }
    }
    let m = img.block_means(2);
    assert_eq!((m.width, m.height), (3, 2));
    // Means of x + 10 y: full blocks, the one-wide column, the one-high row.
    for (i, v) in [5.5, 7.5, 9.0, 20.5, 22.5, 24.0].into_iter().enumerate() {
        assert_eq!(m.pixels[i], [v, 2.0 * v, 100.0 - v], "block {i}");
    }
}

#[test]
fn percentile_is_the_nearest_rank() {
    let v = [50.0, 10.0, 40.0, 0.0, 30.0, 20.0];
    for (q, want) in [
        (0.0, 0.0),
        (0.09, 0.0),  // rank 0.45
        (0.11, 10.0), // rank 0.55
        (0.5, 30.0),  // rank 2.5 rounds up
        (0.8, 40.0),
        (1.0, 50.0),
        (-1.0, 0.0),
        (2.0, 50.0),
    ] {
        assert_eq!(percentile(&v, q), want, "q {q}");
    }
    assert_eq!(percentile(&[7.0], 0.5), 7.0);
    assert_eq!(percentile(&[], 0.5), 0.0);
}

#[test]
fn luma_uses_the_rec_601_weights() {
    for (p, want) in [
        ([1.0, 0.0, 0.0], 0.299),
        ([0.0, 1.0, 0.0], 0.587),
        ([0.0, 0.0, 1.0], 0.114),
        ([0.5, 0.25, 0.75], 0.38175),
    ] {
        assert!((luma(p) - want).abs() < 1e-6, "{p:?}: {}", luma(p));
    }
    let l = small().luma();
    assert_eq!((l.width, l.height), (3, 2));
    assert_eq!(l.values[4], luma([11.0, 23.0, 21.0]));
}

#[test]
fn eight_bit_values_survive_a_round_trip_through_a_file() {
    assert_eq!(
        [-0.5, 0.0, 0.5, 1.0, 1.5, 0.0019, 0.0021].map(to_u8),
        [0, 0, 128, 255, 255, 0, 1]
    );
    let mut img = Image::new(16, 16);
    for i in 0..256usize {
        let c = [i, 255 - i, i ^ 0x55].map(|v| v as f32 / 255.0);
        img.set(i % 16, i / 16, c);
    }
    let path = std::env::temp_dir().join(format!("camcmp-mut-img-{}.png", std::process::id()));
    img.save(&path).unwrap();
    let back = Image::load(&path);
    let _ = std::fs::remove_file(&path);
    assert_eq!(back.unwrap(), img);
}
