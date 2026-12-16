//! Synthetic stills with known corners: a 320x240 reference is filmed by a
//! fake camera (perspective, a few degrees of rotation or 180 degrees,
//! about 0.5 camera px per panel px, blur, black level, gain, noise, 8-bit
//! quantisation), and the search starts 3-5 px off every corner.

use std::process::Command;

use camera_calibrate::{corners_line, refine, Target};
use camera_compare::homography::{rect_corners, Homography, Pt};
use camera_compare::img::{to_u8, Image};

fn fill_rect(img: &mut Image, x: i32, y: i32, w: i32, h: i32, c: [f32; 3]) {
    for yy in y.max(0)..(y + h).min(img.height as i32) {
        for xx in x.max(0)..(x + w).min(img.width as i32) {
            img.set(xx as usize, yy as usize, c);
        }
    }
}

/// A frame shaped like a chart screen: label blocks, a zig-zag line, bars
/// and a pie-like disc on black.
fn reference() -> Image {
    let mut img = Image::new(320, 240);
    // Label "text": short blocks along the top.
    for (i, w) in [14, 9, 20, 6, 12, 17, 8, 11].iter().enumerate() {
        fill_rect(&mut img, 8 + i as i32 * 26, 6, *w, 7, [1.0; 3]);
    }
    // Zig-zag line, 3 px thick.
    let pts: Vec<(f32, f32)> = (0..12)
        .map(|i| {
            (
                10.0 + i as f32 * 27.0,
                if i % 2 == 0 { 100.0 } else { 30.0 } - i as f32 * 3.0,
            )
        })
        .collect();
    for w in pts.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        for k in 0..=200 {
            let t = k as f32 / 200.0;
            let (x, y) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
            fill_rect(&mut img, x as i32 - 1, y as i32 - 1, 3, 3, [1.0, 0.65, 0.0]);
        }
    }
    // Bars of different heights.
    for (i, h) in [40, 70, 25, 90, 55, 80].iter().enumerate() {
        fill_rect(
            &mut img,
            10 + i as i32 * 25,
            230 - h,
            18,
            *h,
            [0.0, 0.75, 1.0],
        );
    }
    // A disc with two slices of different brightness.
    for y in 0..240 {
        for x in 160..320 {
            let (dx, dy) = (x as f32 - 238.0, y as f32 - 178.0);
            if dx * dx + dy * dy <= 50.0 * 50.0 {
                let c = if dx > 0.0 && dy < 0.0 {
                    [1.0, 0.85, 0.0]
                } else if dy >= 0.0 {
                    [1.0, 0.39, 0.28]
                } else {
                    [0.2, 0.8, 0.2]
                };
                img.set(x, y, c);
            }
        }
    }
    img
}

/// Deterministic noise in -1..1.
fn noise(i: u64) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// Film `reference` with its outer corners at `quad` (TL TR BR BL in panel
/// order) in a `w` x `h` still.
fn film(reference: &Image, quad: &[Pt; 4], w: usize, h: usize) -> Image {
    let to_panel = Homography::from_points(quad, &rect_corners(320, 240)).unwrap();
    let mut out = Image::new(w, h);
    const SS: usize = 3;
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 3];
            for j in 0..SS {
                for i in 0..SS {
                    let u = x as f64 + (i as f64 + 0.5) / SS as f64;
                    let v = y as f64 + (j as f64 + 0.5) / SS as f64;
                    let [px, py] = to_panel.apply([u, v]);
                    let c = if (0.0..320.0).contains(&px) && (0.0..240.0).contains(&py) {
                        reference.sample(px, py)
                    } else {
                        // The bezel and the desk: dark grey with a lighter
                        // patch, so the outside is not just the panel's black.
                        if x > w / 2 && y > h * 3 / 4 {
                            [0.25, 0.22, 0.2]
                        } else {
                            [0.04, 0.04, 0.05]
                        }
                    };
                    for k in 0..3 {
                        acc[k] += c[k];
                    }
                }
            }
            out.set(x, y, acc.map(|a| a / (SS * SS) as f32));
        }
    }
    // Camera softness: a 3x3 box blur.
    let soft = out.clone();
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 3];
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let xx = (x as i32 + dx).clamp(0, w as i32 - 1) as usize;
                    let yy = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                    let p = soft.get(xx, yy);
                    for k in 0..3 {
                        acc[k] += p[k];
                    }
                }
            }
            out.set(x, y, acc.map(|a| a / 9.0));
        }
    }
    // Black level, gain, tint, noise, 8-bit quantisation.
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

/// Rotate `p` by `deg` about `c`.
fn rotate(p: Pt, c: Pt, deg: f64) -> Pt {
    let (s, co) = deg.to_radians().sin_cos();
    let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
    [c[0] + dx * co - dy * s, c[1] + dx * s + dy * co]
}

/// The panel at about 0.5 camera px per panel px, centred at (200, 150),
/// with a little perspective, rotated by `deg`.
fn quad(deg: f64) -> [Pt; 4] {
    let c = [200.0, 150.0];
    let base: [Pt; 4] = [[120.0, 90.5], [281.0, 92.0], [279.5, 211.0], [121.5, 208.5]];
    base.map(|p| rotate(p, c, deg))
}

/// 3-5 px off every corner, in different directions.
const OFFSETS: [Pt; 4] = [[4.0, -3.0], [-3.5, 4.5], [-5.0, -3.0], [3.0, 4.0]];

fn start(q: &[Pt; 4]) -> [Pt; 4] {
    let mut s = *q;
    for (p, o) in s.iter_mut().zip(OFFSETS) {
        p[0] += o[0];
        p[1] += o[1];
    }
    s
}

fn check(deg: f64) {
    let reference = reference();
    let truth = quad(deg);
    let still = film(&reference, &truth, 400, 300);
    let target = Target::new(&reference, &[]).unwrap();
    let r = refine(&still.luma(), &target, &start(&truth)).unwrap();
    println!(
        "{deg} deg: start {:.4} end {:.4} moves {} evaluations {}\n  got  {}\n  true {}",
        r.start,
        r.end,
        r.moves,
        r.evaluations,
        corners_line(&r.corners),
        corners_line(&truth)
    );
    assert!(r.end > r.start + 0.1, "{:.4} -> {:.4}", r.start, r.end);
    assert!(r.end > 0.9, "end correlation {:.4}", r.end);
    for (i, (g, t)) in r.corners.iter().zip(&truth).enumerate() {
        let d = ((g[0] - t[0]).powi(2) + (g[1] - t[1]).powi(2)).sqrt();
        assert!(
            d <= 0.5,
            "{deg} deg: corner {i} {g:?} is {d:.2} px from {t:?}"
        );
    }
}

#[test]
fn finds_corners_of_a_panel_rotated_a_few_degrees() {
    check(-5.5);
}

#[test]
fn finds_corners_of_a_panel_rotated_the_other_way() {
    check(3.0);
}

#[test]
fn finds_corners_of_a_panel_upside_down_in_the_frame() {
    // Rotated 180 degrees (plus a little): the panel's TL corner is at the
    // bottom right of the still.
    check(178.0);
}

#[test]
fn search_is_deterministic() {
    let reference = reference();
    let truth = quad(-5.5);
    let still = film(&reference, &truth, 400, 300).luma();
    let target = Target::new(&reference, &[]).unwrap();
    let a = refine(&still, &target, &start(&truth)).unwrap();
    let b = refine(&still, &target, &start(&truth)).unwrap();
    assert_eq!(a, b);
}

#[test]
fn ignored_rectangle_is_left_out() {
    // A reference whose top strip differs from what the panel shows:
    // ignoring the strip gives the same answer as a matching strip.
    let reference = reference();
    let truth = quad(2.0);
    let still = film(&reference, &truth, 400, 300).luma();
    let mut other = reference.clone();
    fill_rect(&mut other, 0, 0, 320, 16, [0.0; 3]);
    fill_rect(&mut other, 100, 2, 120, 10, [1.0; 3]);
    let target = Target::new(&other, &[[0, 0, 320, 16]]).unwrap();
    let r = refine(&still, &target, &start(&truth)).unwrap();
    for (g, t) in r.corners.iter().zip(&truth) {
        let d = ((g[0] - t[0]).powi(2) + (g[1] - t[1]).powi(2)).sqrt();
        assert!(d <= 0.75, "corner {g:?} is {d:.2} px from {t:?}");
    }
}

#[test]
fn degenerate_corners_are_an_error() {
    let reference = reference();
    let target = Target::new(&reference, &[]).unwrap();
    let still = Image::filled(50, 50, [0.5; 3]).luma();
    let line = [[0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [5.0, 10.0]];
    assert!(refine(&still, &target, &line).is_err());
}

/// The binary: output lines, --save-warped, exit codes.
#[test]
fn cli_prints_corners_and_exits_with_the_documented_status() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("cli");
    std::fs::create_dir_all(&dir).unwrap();
    let reference = reference();
    let truth = quad(-5.5);
    let still = film(&reference, &truth, 400, 300);
    let (rp, cp, wp) = (
        dir.join("ref.png"),
        dir.join("still.png"),
        dir.join("warped.png"),
    );
    reference.save(&rp).unwrap();
    still.save(&cp).unwrap();
    let s = start(&truth);
    let corners: Vec<String> = s.iter().flatten().map(|v| v.to_string()).collect();
    let bin = env!("CARGO_BIN_EXE_camera-calibrate");
    let out = Command::new(bin)
        .arg("--capture")
        .arg(&cp)
        .arg("--reference")
        .arg(&rp)
        .args(["--corners", &corners.join(",")])
        .arg("--save-warped")
        .arg(&wp)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3, "{stdout}");
    assert!(lines[0].starts_with("start correlation="), "{stdout}");
    assert!(lines[1].starts_with("end correlation="), "{stdout}");
    assert!(lines[2].starts_with("corners = ["), "{stdout}");
    let warped = Image::load(&wp).unwrap();
    assert_eq!((warped.width, warped.height), (320, 240));

    let missing = Command::new(bin)
        .args(["--capture", "/nonexistent.jpg", "--reference"])
        .arg(&rp)
        .args(["--corners", "0,0,10,0,10,10,0,10"])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
    let usage = Command::new(bin).arg("--bogus").output().unwrap();
    assert_eq!(usage.status.code(), Some(2));
    let help = Command::new(bin).arg("--help").output().unwrap();
    assert_eq!(help.status.code(), Some(0));
}
