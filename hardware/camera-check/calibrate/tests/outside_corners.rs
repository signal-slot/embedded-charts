//! The warning for printed corners outside the picture, which camera-compare
//! refuses. It changes neither standard output nor the exit status. The fake
//! cameras are those of `fit_warnings.rs` (copied here, because each file is
//! its own test binary).

use std::path::{Path, PathBuf};
use std::process::Command;

use camera_calibrate::{outside_warning, parse_corners};
use camera_compare::homography::{check_corners, rect_corners, Homography, Pt};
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
fn film_chart(reference: &Image, quad: &[Pt; 4], w: usize, h: usize) -> Image {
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

/// frdm-shield's `draw_boot`, with blocks standing in for the strip text.
fn boot_reference() -> Image {
    let mut img = Image::new(320, 240);
    let white = [1.0; 3];
    fill_rect(&mut img, 0, 0, 320, 2, white);
    fill_rect(&mut img, 0, 238, 320, 2, white);
    fill_rect(&mut img, 0, 0, 2, 240, white);
    fill_rect(&mut img, 318, 0, 2, 240, white);
    fill_rect(&mut img, 0, 0, 12, 12, [1.0, 0.0, 0.0]);
    fill_rect(&mut img, 308, 0, 12, 12, [0.0, 1.0, 0.0]);
    fill_rect(&mut img, 308, 228, 12, 12, [0.0, 0.0, 1.0]);
    fill_rect(&mut img, 0, 228, 12, 12, [1.0, 1.0, 0.0]);
    // "frdm-mcxa153 shield ready": 25 characters of 6 px from x = 16.
    for i in 0..25 {
        if i != 12 && i != 19 {
            fill_rect(&mut img, 16 + i * 6, 4, 5, 8, white);
        }
    }
    img
}

#[derive(Clone, Copy)]
struct Camera {
    /// Multiplies the panel's light before clipping (> 1 overexposes).
    gain: f32,
    /// White-balance error per channel.
    tint: [f32; 3],
    /// Light leaking into the other channels (overexposed sensors bloom).
    crosstalk: f32,
    /// Per-channel noise amplitude.
    noise: f32,
}

const NORMAL: Camera = Camera {
    gain: 0.75,
    tint: [0.9, 1.0, 0.8],
    crosstalk: 0.05,
    noise: 0.03,
};

/// Film `reference` with its outer corners at `quad` (panel order) in a
/// `w` x `h` still, adding `extra` coloured objects outside the panel.
fn film_boot(
    reference: &Image,
    quad: &[Pt; 4],
    w: usize,
    h: usize,
    cam: Camera,
    extra: &[([usize; 4], [f32; 3])],
) -> Image {
    let to_panel = Homography::from_points(quad, &rect_corners(320, 240)).unwrap();
    let mut out = Image::new(w, h);
    const SS: usize = 4;
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 3];
            for j in 0..SS {
                for i in 0..SS {
                    let u = x as f64 + (i as f64 + 0.5) / SS as f64;
                    let v = y as f64 + (j as f64 + 0.5) / SS as f64;
                    let [px, py] = to_panel.apply([u, v]);
                    let c = if (0.0..320.0).contains(&px) && (0.0..240.0).contains(&py) {
                        // Nearest panel pixel: the panel's pixels are sharp.
                        reference.get(px as usize, py as usize)
                    } else if let Some((_, c)) = extra.iter().find(|([x0, y0, x1, y1], _)| {
                        (*x0..*x1).contains(&x) && (*y0..*y1).contains(&y)
                    }) {
                        *c
                    } else if x > w / 2 && y > h * 3 / 4 {
                        // A lighter, slightly warm desk patch.
                        [0.3, 0.25, 0.2]
                    } else {
                        [0.04, 0.04, 0.05]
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
    // Crosstalk, gain, tint, black level, noise, 8-bit quantisation.
    for (i, p) in out.pixels.iter_mut().enumerate() {
        let sum = p[0] + p[1] + p[2];
        let mut q = [0.0; 3];
        for k in 0..3 {
            let leak = cam.crosstalk * (sum - p[k]) / 2.0;
            let n = noise(i as u64 * 3 + k as u64) * cam.noise;
            let v = 0.05 + cam.gain * (p[k] + leak) * cam.tint[k] + n;
            q[k] = f32::from(to_u8(v)) / 255.0;
        }
        *p = q;
    }
    out
}

const REFUSE: &str = "camera-compare will refuse";

const W: usize = 400;
const H: usize = 320;

/// A screen about 3 px over the left edge of the picture. Its corner squares
/// are about 7 px wide, so they stay mostly visible.
const OVER_LEFT: [Pt; 4] = [[-3.0, 88.5], [190.0, 90.0], [187.5, 231.0], [-1.5, 229.0]];

/// The same screen about 3 px over the right and the bottom edges.
const OVER_RIGHT_BOTTOM: [Pt; 4] = [
    [209.0, 180.5],
    [402.0, 182.0],
    [399.5, 323.0],
    [210.5, 321.0],
];

/// The same screen wholly inside, about 2 px from the left edge.
const NEAR_LEFT: [Pt; 4] = [[2.0, 88.5], [195.0, 90.0], [192.5, 231.0], [3.5, 229.0]];

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("outside_corners")
        .join(name);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Runs the binary in `dir`, which must exit 0; returns the corners of the
/// last stdout line and standard error.
fn run(dir: &Path, args: &[&str]) -> ([Pt; 4], String) {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    println!("{stdout}{stderr}");
    assert_eq!(out.status.code(), Some(0), "{stdout}{stderr}");
    let last = stdout.lines().last().unwrap();
    let numbers = last
        .strip_prefix("corners = [")
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or_else(|| panic!("{stdout}"));
    (parse_corners(numbers).unwrap(), stderr)
}

/// The warning is there exactly when `camera-compare` would refuse the
/// printed corners, which must be what `outside` says.
fn check(printed: &[Pt; 4], stderr: &str, outside: bool) {
    let refused = check_corners(printed, W, H);
    assert_eq!(refused.is_err(), outside, "{printed:?} {refused:?}");
    let warnings: Vec<&str> = stderr.lines().filter(|l| l.contains(REFUSE)).collect();
    assert_eq!(warnings.len(), usize::from(outside), "{stderr}");
    if let Err(e) = refused {
        assert!(
            warnings[0].starts_with("camera-calibrate: warning: ")
                && warnings[0].contains(&e)
                && warnings[0].contains("whole screen must be inside the picture"),
            "{stderr}"
        );
    }
}

/// `--corners` from the true corners, pulled inside the picture because the
/// program refuses others.
fn refined_from_corners(name: &str, truth: &[Pt; 4]) -> ([Pt; 4], String) {
    let d = dir(name);
    let reference = reference();
    reference.save(&d.join("ref.png")).unwrap();
    film_chart(&reference, truth, W, H)
        .save(&d.join("still.png"))
        .unwrap();
    let from: Vec<String> = truth
        .iter()
        .flat_map(|[x, y]| [x.clamp(0.0, W as f64), y.clamp(0.0, H as f64)])
        .map(|v| v.to_string())
        .collect();
    run(
        &d,
        &[
            "--capture",
            "still.png",
            "--reference",
            "ref.png",
            "--corners",
            &from.join(","),
        ],
    )
}

/// `--boot-pattern` on the boot pattern filmed at `truth`.
fn boot(name: &str, truth: &[Pt; 4], extra: &[&str]) -> ([Pt; 4], String) {
    let d = dir(name);
    let reference = boot_reference();
    reference.save(&d.join("boot.png")).unwrap();
    film_boot(&reference, truth, W, H, NORMAL, &[])
        .save(&d.join("still.png"))
        .unwrap();
    let mut args = vec!["--boot-pattern", "--capture", "still.png"];
    args.extend(extra);
    run(&d, &args)
}

#[test]
fn refined_corners_outside_the_picture_warn() {
    for (name, truth) in [("left", OVER_LEFT), ("right_bottom", OVER_RIGHT_BOTTOM)] {
        let (printed, stderr) = refined_from_corners(name, &truth);
        check(&printed, &stderr, true);
    }
}

#[test]
fn boot_pattern_corners_outside_the_picture_warn() {
    for (name, truth) in [
        ("boot_left", OVER_LEFT),
        ("boot_right_bottom", OVER_RIGHT_BOTTOM),
    ] {
        let (printed, stderr) = boot(name, &truth, &[]);
        check(&printed, &stderr, true);
    }
}

#[test]
fn refined_boot_pattern_corners_outside_the_picture_warn() {
    let (printed, stderr) = boot("boot_refined", &OVER_LEFT, &["--reference", "boot.png"]);
    check(&printed, &stderr, true);
}

#[test]
fn corners_inside_the_picture_do_not_warn() {
    let (printed, stderr) = refined_from_corners("near", &NEAR_LEFT);
    check(&printed, &stderr, false);
    let (printed, stderr) = boot("boot_near", &NEAR_LEFT, &[]);
    check(&printed, &stderr, false);
    let (printed, stderr) = boot(
        "boot_near_refined",
        &NEAR_LEFT,
        &["--reference", "boot.png"],
    );
    check(&printed, &stderr, false);
}

#[test]
fn the_corners_are_judged_as_printed() {
    let quad = |x0: f64, x1: f64, y0: f64, y1: f64| [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    // All four round onto the edges.
    assert_eq!(
        outside_warning(&quad(-0.04, 400.04, -0.04, 320.04), W, H),
        None
    );
    for (c, shown) in [
        (quad(-0.06, 400.0, 0.0, 320.0), "(-0.1, 0)"),
        (quad(0.0, 400.06, 0.0, 320.0), "(400.1, 0)"),
        (quad(0.0, 400.0, -0.06, 320.0), "(0, -0.1)"),
        (quad(0.0, 400.0, 0.0, 320.06), "(400, 320.1)"),
    ] {
        let w = outside_warning(&c, W, H).unwrap_or_else(|| panic!("{c:?}"));
        assert!(w.contains(REFUSE) && w.contains(shown), "{w}");
    }
}
