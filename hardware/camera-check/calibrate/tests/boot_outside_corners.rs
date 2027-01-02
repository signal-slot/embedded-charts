//! The warning for `boot corners=` that camera-compare refuses, with
//! `--boot-pattern --reference`: a person may be told to take that line. The
//! fake camera is that of `outside_corners.rs` (copied here, because each
//! file is its own test binary).

use std::path::Path;
use std::process::Command;

use camera_calibrate::parse_corners;
use camera_compare::homography::{check_corners, rect_corners, Homography, Pt};
use camera_compare::img::{to_u8, Image};

fn fill_rect(img: &mut Image, x: i32, y: i32, w: i32, h: i32, c: [f32; 3]) {
    for yy in y.max(0)..(y + h).min(img.height as i32) {
        for xx in x.max(0)..(x + w).min(img.width as i32) {
            img.set(xx as usize, yy as usize, c);
        }
    }
}

/// Deterministic noise in -1..1.
fn noise(i: u64) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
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
const BOOT_LINE: &str = "`boot corners=` line";

const W: usize = 400;
const H: usize = 320;

/// The screen of `outside_corners.rs`, moved so that its left edge is `left`
/// px from the left edge of the picture.
fn screen(left: f64) -> [Pt; 4] {
    [[0.0, 88.5], [193.0, 90.0], [190.5, 231.0], [1.5, 229.0]].map(|[x, y]| [x + left, y])
}

/// Both top squares are hidden from the refinement, so that it moves the top
/// corners several px away from the boot corners.
const IGNORE_STRIP: [&str; 2] = ["--ignore", "0,0,320,16"];

struct Run {
    /// The corners of the `boot corners=` line.
    boot: [Pt; 4],
    /// The corners of the last line.
    refined: [Pt; 4],
    /// The lines of standard error that say camera-compare will refuse.
    refusals: Vec<String>,
}

/// `--boot-pattern --reference` on the boot pattern filmed at `truth`.
fn run(name: &str, truth: &[Pt; 4], extra: &[&str]) -> Run {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("boot_outside_corners")
        .join(name);
    std::fs::create_dir_all(&d).unwrap();
    let reference = boot_reference();
    reference.save(&d.join("boot.png")).unwrap();
    film_boot(&reference, truth, W, H, NORMAL, &[])
        .save(&d.join("still.png"))
        .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .current_dir(&d)
        .args([
            "--boot-pattern",
            "--capture",
            "still.png",
            "--reference",
            "boot.png",
        ])
        .args(extra)
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    println!("{stdout}{stderr}");
    assert_eq!(out.status.code(), Some(0), "{stdout}{stderr}");
    let corners = |line: &str, prefix: &str| {
        let numbers = line.strip_prefix(prefix).unwrap().strip_suffix(']');
        parse_corners(numbers.unwrap()).unwrap()
    };
    let boot = stdout.lines().find(|l| l.starts_with("boot corners="));
    Run {
        boot: corners(boot.unwrap(), "boot corners=["),
        refined: corners(stdout.lines().last().unwrap(), "corners = ["),
        refusals: stderr
            .lines()
            .filter(|l| l.contains(REFUSE))
            .map(String::from)
            .collect(),
    }
}

#[test]
fn only_the_boot_corners_outside_warn_about_the_boot_corners() {
    let r = run("boot_only", &screen(-0.25), &IGNORE_STRIP);
    let reason = check_corners(&r.boot, W, H).unwrap_err();
    assert_eq!(check_corners(&r.refined, W, H), Ok(()), "{:?}", r.refined);
    assert_eq!(r.refusals.len(), 1, "{:?}", r.refusals);
    let w = &r.refusals[0];
    assert!(
        w.starts_with("camera-calibrate: warning: ")
            && w.contains("the boot corners")
            && w.contains(BOOT_LINE)
            && w.contains(&reason),
        "{w}"
    );
}

#[test]
fn both_sets_outside_give_one_warning_that_names_both() {
    let r = run("both", &screen(-2.0), &IGNORE_STRIP);
    let boot = check_corners(&r.boot, W, H).unwrap_err();
    let refined = check_corners(&r.refined, W, H).unwrap_err();
    assert_ne!(boot, refined);
    assert_eq!(r.refusals.len(), 1, "{:?}", r.refusals);
    let w = &r.refusals[0];
    assert!(
        w.contains(&refined) && w.contains(&boot) && w.contains(BOOT_LINE),
        "{w}"
    );
    assert_eq!(w.matches("whole screen must be inside").count(), 1, "{w}");
}

#[test]
fn both_sets_inside_give_no_warning() {
    let r = run("inside", &screen(2.0), &IGNORE_STRIP);
    assert_eq!(check_corners(&r.boot, W, H), Ok(()));
    assert_eq!(check_corners(&r.refined, W, H), Ok(()));
    assert!(r.refusals.is_empty(), "{:?}", r.refusals);
}
