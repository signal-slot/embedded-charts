//! The warning for boot-pattern squares of very different size. It changes
//! neither standard output nor the exit status. The fake camera is the one of
//! `boot_pattern.rs` (copied here, because each file is its own test binary).

use std::path::Path;
use std::process::Command;

use camera_calibrate::boot::{locate, Blob, Colour};
use camera_calibrate::{corners_line, refine, size_warning, Target};
use camera_compare::homography::{rect_corners, Homography, Pt};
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

const W: usize = 400;
const H: usize = 320;

/// About 0.6 camera px per panel px with a little perspective.
const QUAD: [Pt; 4] = [[104.0, 88.5], [297.0, 90.0], [294.5, 231.0], [105.5, 229.0]];

/// A red object outside the panel, against the left side of the red square.
const TOUCHING: ([usize; 4], [f32; 3]) = ([96, 88, 105, 96], [1.0, 0.0, 0.0]);

const SIZE: &str = "coloured object may touch a corner";

fn blobs(pixels: [usize; 4]) -> [Blob; 4] {
    std::array::from_fn(|i| Blob {
        colour: Colour::ALL[i],
        centre: [0.0; 2],
        pixels: pixels[i],
        peak: 1.0,
    })
}

#[test]
fn warns_above_a_ratio_of_two_only() {
    assert_eq!(size_warning(&blobs([50; 4])), None);
    assert_eq!(size_warning(&blobs([100, 50, 60, 70])), None);
    assert_eq!(size_warning(&blobs([50, 60, 70, 100])), None);
    assert!(size_warning(&blobs([101, 50, 60, 70])).is_some());
    assert!(size_warning(&blobs([60, 100, 40, 70])).is_some());
}

#[test]
fn names_both_squares_and_their_counts() {
    assert_eq!(
        size_warning(&blobs([60, 130, 41, 70])).unwrap(),
        "the green square has 130 pixels, more than twice the 41 of the blue \
         square: a coloured object may touch a corner; please look at the \
         warped picture (--save-warped) and take the still again if the \
         corners do not fit"
    );
}

/// Runs the binary on `still`; returns the exit status, stdout and stderr.
fn run(name: &str, still: &Image, extra: &[&str]) -> (Option<i32>, String, String) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("square_sizes")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    boot_reference().save(&dir.join("boot.png")).unwrap();
    still.save(&dir.join("still.png")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .current_dir(&dir)
        .args(["--boot-pattern", "--capture", "still.png"])
        .args(extra)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The lines that standard output must hold without `--reference`, built from
/// the library, which knows nothing of the warnings.
fn located_output(still: &Image) -> String {
    let l = locate(still, None).unwrap();
    let mut s = String::new();
    for b in &l.blobs {
        s += &format!(
            "square {} centre=({:.1}, {:.1}) pixels={} peak={:.2}\n",
            b.colour.name(),
            b.centre[0],
            b.centre[1],
            b.pixels,
            b.peak
        );
    }
    let o = &l.orientation;
    s += &format!(
        "orientation rotation={:.1} quarter={} mirrored={}\n",
        o.rotation,
        o.quarter,
        if o.mirrored { "yes" } else { "no" }
    );
    s += &format!("panel (0,0) is the {} corner\n", o.origin);
    s + &corners_line(&l.corners) + "\n"
}

#[test]
fn a_disturbed_square_warns_and_the_same_picture_undisturbed_does_not() {
    let clean = film_boot(&boot_reference(), &QUAD, W, H, NORMAL, &[]);
    let touched = film_boot(&boot_reference(), &QUAD, W, H, NORMAL, &[TOUCHING]);

    let (code, stdout, stderr) = run("clean", &clean, &[]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert_eq!(stderr, "");
    assert_eq!(stdout, located_output(&clean));

    let (code, stdout, stderr) = run("touched", &touched, &[]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert_eq!(stdout, located_output(&touched));
    let l = locate(&touched, None).unwrap();
    let want = format!(
        "camera-calibrate: warning: {}\n",
        size_warning(&l.blobs).unwrap()
    );
    assert_eq!(stderr, want);
    assert!(stderr.contains("the red square has"), "{stderr}");
    assert!(stderr.contains(SIZE), "{stderr}");
}

#[test]
fn the_refined_corners_are_unchanged_by_the_warning() {
    let touched = film_boot(&boot_reference(), &QUAD, W, H, NORMAL, &[TOUCHING]);
    let (code, stdout, stderr) = run("refined", &touched, &["--reference", "boot.png"]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    assert!(stderr.contains(SIZE), "{stderr}");
    // The same files as the binary read.
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("square_sizes/refined");
    let target = Target::new(&Image::load(&dir.join("boot.png")).unwrap(), &[]).unwrap();
    let still = Image::load(&dir.join("still.png")).unwrap();
    let start = locate(&still, None).unwrap().corners;
    let r = refine(&still.luma(), &target, &start).unwrap();
    assert_eq!(stdout.lines().count(), 10, "{stdout}");
    assert_eq!(
        stdout.lines().last().unwrap(),
        corners_line(&r.corners),
        "{stdout}"
    );
}

/// A pinhole camera two panel widths away from the panel, which is tipped by
/// `deg` about its horizontal middle line; 0.6 camera px per panel px at the
/// middle.
fn tipped(deg: f64) -> [Pt; 4] {
    let (s, c) = deg.to_radians().sin_cos();
    let d = 640.0;
    rect_corners(320, 240).map(|p| {
        let (x, y) = (p[0] - 160.0, p[1] - 120.0);
        let k = 0.6 * d / (d + y * s);
        [200.0 + k * x, 160.0 + k * y * c]
    })
}

#[test]
fn a_strong_tilt_warns_and_a_mild_one_does_not() {
    for (deg, warns) in [(0.0, false), (20.0, false), (45.0, true)] {
        let still = film_boot(&boot_reference(), &tipped(deg), W, H, NORMAL, &[]);
        let l = locate(&still, None).unwrap();
        assert_eq!(size_warning(&l.blobs).is_some(), warns, "{deg} deg");
    }
}
