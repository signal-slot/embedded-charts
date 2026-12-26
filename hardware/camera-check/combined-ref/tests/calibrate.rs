//! `camera-calibrate` recovers known corners from synthetic stills of the
//! composed picture. The fake camera follows
//! `../../calibrate/tests/synthetic.rs`: perspective, rotation, about 0.5
//! camera px per panel px, blur, black level, tint, noise, 8-bit values. It is
//! not a model of the real camera and room.

use std::path::Path;

use camera_calibrate::{corners_line, refine, restart_start, restart_warning, Target};
use camera_compare::homography::{rect_corners, Homography, Pt};
use camera_compare::img::{to_u8, Image};
use combined_ref::{compose, read_png, write_png, DEFAULT_ORDER};

/// Deterministic noise in -1..1.
fn noise(i: u64) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// Film `panel` with its outer corners at `quad` (TL TR BR BL in panel order).
fn film(panel: &Image, quad: &[Pt; 4], w: usize, h: usize) -> Image {
    let to_panel = Homography::from_points(quad, &rect_corners(320, 240)).unwrap();
    let mut sharp = Image::new(w, h);
    const SS: usize = 3;
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 3];
            for s in 0..SS * SS {
                let u = x as f64 + ((s % SS) as f64 + 0.5) / SS as f64;
                let v = y as f64 + ((s / SS) as f64 + 0.5) / SS as f64;
                let [px, py] = to_panel.apply([u, v]);
                let c = if (0.0..320.0).contains(&px) && (0.0..240.0).contains(&py) {
                    panel.sample(px, py)
                } else {
                    [0.04, 0.04, 0.05]
                };
                for k in 0..3 {
                    acc[k] += c[k];
                }
            }
            sharp.set(x, y, acc.map(|a| a / (SS * SS) as f32));
        }
    }
    let mut out = Image::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 3];
            for d in 0..9 {
                let xx = (x + d % 3).saturating_sub(1).min(w - 1);
                let yy = (y + d / 3).saturating_sub(1).min(h - 1);
                let p = sharp.get(xx, yy);
                for k in 0..3 {
                    acc[k] += p[k];
                }
            }
            out.set(x, y, acc.map(|a| a / 9.0));
        }
    }
    for (i, p) in out.pixels.iter_mut().enumerate() {
        let n = noise(i as u64) * 0.03;
        let tint = [0.9, 1.0, 0.8];
        for k in 0..3 {
            let v = 0.05 + 0.7 * p[k] * tint[k] + n;
            p[k] = f32::from(to_u8(v)) / 255.0;
        }
    }
    out
}

fn rotate(p: Pt, deg: f64) -> Pt {
    let c = [200.0, 150.0];
    let (s, co) = deg.to_radians().sin_cos();
    let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
    [c[0] + dx * co - dy * s, c[1] + dx * s + dy * co]
}

fn distance(a: Pt, b: Pt) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[test]
fn calibrate_recovers_the_corners_from_a_synthetic_still() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("calibrate");
    let _ = std::fs::remove_dir_all(&dir);
    camera_ref::render_all(&dir).unwrap();
    let pictures = DEFAULT_ORDER.map(|k| {
        let path = dir.join(format!("{}.png", k.as_str()));
        read_png(&path).unwrap()
    });
    let combined = dir.join("combined.png");
    write_png(
        &combined,
        &compose(DEFAULT_ORDER, |k| &pictures[k as usize]),
    )
    .unwrap();
    let reference = Image::load(&combined).unwrap();
    // The board's label is not the reference's (it has a time and another
    // checksum): film another text there and leave the strip out.
    let mut panel = reference.clone();
    for y in 3..13 {
        for x in (4..250).filter(|x| x % 6 < 4) {
            panel.set(x, y, [1.0; 3]);
        }
    }
    let target = Target::new(&reference, &[[0, 0, 320, 16]]).unwrap();

    let base: [Pt; 4] = [[120.0, 90.5], [281.0, 92.0], [279.5, 211.0], [121.5, 208.5]];
    let offsets: [Pt; 4] = [[4.0, -3.0], [-3.5, 4.5], [-5.0, -3.0], [3.0, 4.0]];
    let mut largest = 0.0f64;
    for deg in [-5.5, 3.0, 178.0] {
        let truth = base.map(|p| rotate(p, deg));
        let still = film(&panel, &truth, 400, 300);
        still.save(&dir.join(format!("still{deg}.png"))).unwrap();
        let luma = still.luma();
        let mut start = truth;
        for (p, o) in start.iter_mut().zip(offsets) {
            *p = [p[0] + o[0], p[1] + o[1]];
        }
        let r = refine(&luma, &target, &start).unwrap();
        let error = (0..4)
            .map(|i| distance(r.corners[i], truth[i]))
            .fold(0.0, f64::max);
        println!(
            "{deg} deg: correlation {:.4}, largest corner error {error:.3} camera px\n  start {}\n  got   {}\n  true  {}",
            r.end,
            corners_line(&start),
            corners_line(&r.corners),
            corners_line(&truth)
        );
        largest = largest.max(error);
        assert!(r.end > 0.9, "{deg} deg: end correlation {:.4}", r.end);
        // What the binary says on standard error after a `--corners` run.
        let second = refine(&luma, &target, &restart_start(&start, &r.corners)).unwrap();
        if let Some(warning) = restart_warning(&r.corners, &second.corners) {
            println!("  warning: {warning}");
        }
    }
    // The panel is 161 camera px wide, 0.503 camera px per panel px.
    println!(
        "largest corner error {largest:.3} camera px = {:.1} panel px",
        largest / 161.0 * 320.0
    );
    // 4 panel px: what the calibration study counts as a wrong fit. The
    // search can stop short of the true corners by more than a panel px.
    assert!(largest <= 2.0, "{largest:.3}");
}
