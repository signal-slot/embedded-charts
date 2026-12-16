//! `--boot-pattern`: the FRDM shield's boot calibration pattern (black
//! 320x240 panel, 2-px white border, 12x12 corner squares TL red, TR green,
//! BR blue, BL yellow, white strip text from x = 16) filmed by a fake camera
//! at about 0.6 camera px per panel px: rotated about 0, 90, 180 and 270
//! degrees plus a few degrees of tilt, mirrored, with perspective, blur,
//! black level, white-balance tint, per-channel noise and 8-bit
//! quantisation. The located corners must be within 1.5 px of the truth
//! and the orientation right.

use std::process::Command;

use camera_calibrate::boot::{locate, Colour};
use camera_calibrate::corners_line;
use camera_compare::homography::{rect_corners, Homography, Pt};
use camera_compare::img::{to_u8, Image};

fn fill_rect(img: &mut Image, x: i32, y: i32, w: i32, h: i32, c: [f32; 3]) {
    for yy in y.max(0)..(y + h).min(img.height as i32) {
        for xx in x.max(0)..(x + w).min(img.width as i32) {
            img.set(xx as usize, yy as usize, c);
        }
    }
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

/// Deterministic noise in -1..1.
fn noise(i: u64) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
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
fn film(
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

fn rotate(p: Pt, c: Pt, deg: f64) -> Pt {
    let (s, co) = deg.to_radians().sin_cos();
    let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
    [c[0] + dx * co - dy * s, c[1] + dx * s + dy * co]
}

const W: usize = 400;
const H: usize = 320;

/// The panel at about 0.6 camera px per panel px (about 192x144), with a
/// little perspective, centred at (200, 160), rotated `deg` clockwise in
/// the still and, if `mirrored`, flipped left-right first.
fn quad(deg: f64, mirrored: bool) -> [Pt; 4] {
    let c = [200.0, 160.0];
    let mut base: [Pt; 4] = [[104.0, 88.5], [297.0, 90.0], [294.5, 231.0], [105.5, 229.0]];
    if mirrored {
        base = [base[1], base[0], base[3], base[2]];
    }
    base.map(|p| rotate(p, c, deg))
}

fn dist(a: Pt, b: Pt) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// The quarter turn and still corner of panel (0,0) expected for `deg`
/// (tilts are small, so `deg` rounds to the quarter).
fn expected(deg: f64, mirrored: bool) -> (u32, &'static str) {
    let q = ((deg / 90.0).round() as i64).rem_euclid(4) as u32;
    // Unmirrored: TL is at top-left, top-right, bottom-right, bottom-left
    // after 0, 90, 180, 270 degrees clockwise. Mirrored: TL starts at the
    // top right and the panel's +x axis starts pointing left (180).
    let corners = ["top-left", "top-right", "bottom-right", "bottom-left"];
    if mirrored {
        (((q + 2) % 4) * 90, corners[((q + 1) % 4) as usize])
    } else {
        (q * 90, corners[q as usize])
    }
}

fn check_with(deg: f64, mirrored: bool, cam: Camera) {
    let truth = quad(deg, mirrored);
    let still = film(&boot_reference(), &truth, W, H, cam, &[]);
    let l = locate(&still, None).unwrap_or_else(|e| panic!("{deg} deg: {e}"));
    println!(
        "{deg} deg mirrored={mirrored}: rotation {:.2} quarter {} mirrored {} origin {}\n  got  {}\n  true {}",
        l.orientation.rotation,
        l.orientation.quarter,
        l.orientation.mirrored,
        l.orientation.origin,
        corners_line(&l.corners),
        corners_line(&truth)
    );
    for (i, (g, t)) in l.corners.iter().zip(&truth).enumerate() {
        let d = dist(*g, *t);
        assert!(
            d <= 1.5,
            "{deg} deg: corner {i} {g:?} is {d:.2} px from {t:?}"
        );
    }
    let (quarter, origin) = expected(deg, mirrored);
    assert_eq!(l.orientation.mirrored, mirrored, "{deg} deg");
    assert_eq!(l.orientation.quarter, quarter, "{deg} deg");
    assert_eq!(l.orientation.origin, origin, "{deg} deg");
    let tilt = (l.orientation.rotation - f64::from(quarter) + 180.0).rem_euclid(360.0) - 180.0;
    assert!(
        tilt.abs() < 10.0,
        "{deg} deg: rotation {}",
        l.orientation.rotation
    );
    for (b, k) in l.blobs.iter().zip(Colour::ALL) {
        assert_eq!(b.colour, k);
    }
}

fn check(deg: f64, mirrored: bool) {
    check_with(deg, mirrored, NORMAL);
}

#[test]
fn upright_with_a_small_tilt() {
    check(2.5, false);
}

#[test]
fn rotated_about_90_degrees() {
    check(87.0, false);
}

#[test]
fn rotated_about_180_degrees() {
    check(183.5, false);
}

#[test]
fn rotated_about_270_degrees() {
    check(-91.5, false);
}

#[test]
fn mirrored_upright() {
    check(-3.0, true);
}

#[test]
fn mirrored_and_rotated_about_90_degrees() {
    check(92.0, true);
}

#[test]
fn mirrored_and_rotated_about_180_degrees() {
    check(177.0, true);
}

#[test]
fn sweep_of_rotations() {
    // Every 20 degrees (plus 7), both handednesses: corners and mirroring.
    let reference = boot_reference();
    for i in 0..18 {
        let deg = -180.0 + 7.0 + 20.0 * f64::from(i);
        for mirrored in [false, true] {
            let truth = quad(deg, mirrored);
            let still = film(&reference, &truth, W, H, NORMAL, &[]);
            let l = locate(&still, None).unwrap_or_else(|e| panic!("{deg} deg: {e}"));
            assert_eq!(l.orientation.mirrored, mirrored, "{deg} deg");
            for (g, t) in l.corners.iter().zip(&truth) {
                let d = dist(*g, *t);
                assert!(
                    d <= 1.5,
                    "{deg} deg mirrored={mirrored}: {g:?} is {d:.2} px from {t:?}"
                );
            }
        }
    }
}

#[test]
fn overexposed_with_blooming() {
    // Gain well past clipping and light leaking between channels: the white
    // border and text clip, yellow nearly washes out.
    check_with(
        4.0,
        false,
        Camera {
            gain: 1.3,
            tint: [0.9, 1.0, 0.8],
            crosstalk: 0.2,
            noise: 0.03,
        },
    );
}

#[test]
fn warm_white_balance() {
    check_with(
        268.0,
        false,
        Camera {
            gain: 0.8,
            tint: [1.15, 1.0, 0.65],
            crosstalk: 0.05,
            noise: 0.04,
        },
    );
}

#[test]
fn cool_white_balance_and_dim() {
    check_with(
        -2.0,
        true,
        Camera {
            gain: 0.45,
            tint: [0.7, 1.0, 1.2],
            crosstalk: 0.05,
            noise: 0.03,
        },
    );
}

#[test]
fn coloured_objects_outside_the_panel() {
    // A big red object (a sticker) left of the panel is the strongest red
    // blob, but its size does not fit the pattern, so the square wins.
    let truth = quad(1.0, false);
    let extra = [([10, 140, 40, 175], [1.0, 0.05, 0.05])];
    let still = film(&boot_reference(), &truth, W, H, NORMAL, &extra);
    for region in [None, Some([80, 60, 330, 260])] {
        let l = locate(&still, region).unwrap();
        for (g, t) in l.corners.iter().zip(&truth) {
            assert!(dist(*g, *t) <= 1.5, "{region:?}: {g:?} vs {t:?}");
        }
    }
    // A square-sized red object where the pattern cannot be completed
    // around it is not picked either.
    let extra = [([20, 150, 27, 157], [1.0, 0.05, 0.05])];
    let still = film(&boot_reference(), &truth, W, H, NORMAL, &extra);
    let l = locate(&still, None).unwrap();
    for (g, t) in l.corners.iter().zip(&truth) {
        assert!(dist(*g, *t) <= 1.5, "{g:?} vs {t:?}");
    }
    // Only the red sticker is in the region: the pattern cannot be formed
    // and the error points at --region.
    let mut no_red = boot_reference();
    fill_rect(&mut no_red, 0, 0, 12, 12, [0.0; 3]);
    let extra = [([10, 140, 40, 175], [1.0, 0.05, 0.05])];
    let still = film(&no_red, &truth, W, H, NORMAL, &extra);
    let err = locate(&still, None).unwrap_err();
    assert!(err.contains("--region"), "{err}");
    let err = locate(&still, Some([80, 60, 330, 260])).unwrap_err();
    assert!(err.contains("missing red"), "{err}");
    // A small coloured speck is outvoted by the square without a region.
    let speck = [([20, 150, 23, 153], [0.0, 1.0, 0.0])];
    let still = film(&boot_reference(), &truth, W, H, NORMAL, &speck);
    let l = locate(&still, None).unwrap();
    for (g, t) in l.corners.iter().zip(&truth) {
        assert!(dist(*g, *t) <= 1.5, "{g:?} vs {t:?}");
    }
}

#[test]
fn missing_squares_are_named() {
    // Blank panel: only the border and text.
    let mut blank = boot_reference();
    fill_rect(&mut blank, 308, 0, 12, 12, [1.0; 3]);
    fill_rect(&mut blank, 0, 228, 12, 12, [0.0; 3]);
    let still = film(&blank, &quad(0.0, false), W, H, NORMAL, &[]);
    let err = locate(&still, None).unwrap_err();
    assert!(err.contains("found 2 of the 4"), "{err}");
    assert!(err.contains("missing green, yellow"), "{err}");
    assert!(err.contains("found: red, blue"), "{err}");
    // A region with no panel in it.
    let err = locate(&still, Some([0, 0, 50, 50])).unwrap_err();
    assert!(err.contains("missing red, green, blue, yellow"), "{err}");
    let err = locate(&still, Some([W + 10, 0, W + 20, 10])).unwrap_err();
    assert!(err.contains("--region"), "{err}");
}

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn parse_corners_line(line: &str) -> [Pt; 4] {
    let inner = line.trim_start_matches("corners = [").trim_end_matches(']');
    let v: Vec<f64> = inner.split(", ").map(|t| t.parse().unwrap()).collect();
    [[v[0], v[1]], [v[2], v[3]], [v[4], v[5]], [v[6], v[7]]]
}

/// The binary: output lines with and without --reference, exit codes.
#[test]
fn cli_boot_pattern() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("boot");
    std::fs::create_dir_all(&dir).unwrap();
    let reference = boot_reference();
    let truth = quad(88.0, false);
    let still = film(&reference, &truth, W, H, NORMAL, &[]);
    let (rp, cp, wp) = (
        dir.join("boot.png"),
        dir.join("still.png"),
        dir.join("warped.png"),
    );
    reference.save(&rp).unwrap();
    still.save(&cp).unwrap();
    let (cps, rps, wps) = (
        cp.to_str().unwrap(),
        rp.to_str().unwrap(),
        wp.to_str().unwrap(),
    );

    // Locate only.
    let (code, stdout, stderr) = run(&["--boot-pattern", "--capture", cps, "--save-warped", wps]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 7, "{stdout}");
    for (l, k) in lines.iter().zip(["red", "green", "blue", "yellow"]) {
        assert!(l.starts_with(&format!("square {k} centre=(")), "{stdout}");
    }
    assert!(
        lines[4].starts_with("orientation rotation=")
            && lines[4].ends_with("quarter=90 mirrored=no"),
        "{stdout}"
    );
    assert_eq!(lines[5], "panel (0,0) is the top-right corner", "{stdout}");
    for (g, t) in parse_corners_line(lines[6]).iter().zip(&truth) {
        assert!(dist(*g, *t) <= 1.5, "{stdout}");
    }
    let warped = Image::load(&wp).unwrap();
    assert_eq!((warped.width, warped.height), (320, 240));

    // Locate, then refine against the boot reference.
    let (code, stdout, stderr) = run(&[
        "--boot-pattern",
        "--capture",
        cps,
        "--region",
        "50,20,350,300",
        "--reference",
        rps,
    ]);
    assert_eq!(code, Some(0), "{stdout}{stderr}");
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 10, "{stdout}");
    assert!(lines[6].starts_with("boot corners=["), "{stdout}");
    assert!(lines[7].starts_with("start correlation="), "{stdout}");
    assert!(lines[8].starts_with("end correlation="), "{stdout}");
    for (g, t) in parse_corners_line(lines[9]).iter().zip(&truth) {
        assert!(dist(*g, *t) <= 1.5, "{stdout}");
    }

    // Missing squares: exit 2 and the colours named.
    let (code, _, stderr) = run(&["--boot-pattern", "--capture", cps, "--region", "0,0,40,40"]);
    assert_eq!(code, Some(2));
    assert!(
        stderr.contains("missing red, green, blue, yellow"),
        "{stderr}"
    );
    let (code, _, _) = run(&[
        "--boot-pattern",
        "--capture",
        cps,
        "--corners",
        "1,2,3,4,5,6,7,8",
    ]);
    assert_eq!(code, Some(2));
}
