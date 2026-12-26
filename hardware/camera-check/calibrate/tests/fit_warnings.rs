//! The warnings on standard error for corners that should not be trusted.
//! They change neither standard output nor the exit status. The pictures are
//! built as in `synthetic.rs` and `boot_pattern.rs` (their fake cameras are
//! copied here, because each file is its own test binary).

use std::path::{Path, PathBuf};
use std::process::Command;

use camera_calibrate::{
    boot_move_warning, corners_line, correlation_warning, refine, restart_start, restart_warning,
    shape_warning, Target,
};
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

/// Rotate `p` by `deg` about `c`.
fn rotate(p: Pt, c: Pt, deg: f64) -> Pt {
    let (s, co) = deg.to_radians().sin_cos();
    let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
    [c[0] + dx * co - dy * s, c[1] + dx * s + dy * co]
}

/// The panel at about 0.5 camera px per panel px, centred at (200, 150),
/// with a little perspective, rotated by `deg`.
fn chart_quad(deg: f64) -> [Pt; 4] {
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

// ---------------------------------------------------------------------------
// The decisions, without a picture.

const PANEL: [Pt; 4] = [[100.0, 50.0], [260.0, 50.0], [260.0, 170.0], [100.0, 170.0]];

/// `q` with corner `i` moved by `(dx, dy)`.
fn moved(mut q: [Pt; 4], i: usize, dx: f64, dy: f64) -> [Pt; 4] {
    q[i][0] += dx;
    q[i][1] += dy;
    q
}

#[test]
fn second_start_mirrors_the_movement_about_the_fitted_corner() {
    let from = moved(moved(PANEL, 0, -6.0, 0.0), 2, 3.0, -4.0);
    let second = restart_start(&from, &PANEL);
    // Corner 0 moved by (+6, 0) from its start, so it starts 6 px further on.
    assert_eq!(second[0], [106.0, 50.0]);
    // Corner 2 moved by (-3, +4), 5 px.
    assert_eq!(second[2], [257.0, 174.0]);
}

#[test]
fn second_start_is_offset_even_when_the_start_was_right() {
    let second = restart_start(&PANEL, &PANEL);
    for (i, (s, f)) in second.iter().zip(&PANEL).enumerate() {
        let d = (s[0] - f[0]).hypot(s[1] - f[1]);
        assert!((d - 4.0).abs() < 1e-9, "corner {i}: {d}");
        // Away from the middle of the panel.
        assert!((s[0] - 180.0).abs() > (f[0] - 180.0).abs(), "corner {i}");
        assert!((s[1] - 110.0).abs() > (f[1] - 110.0).abs(), "corner {i}");
    }
    // A movement below the minimum keeps its direction and is lengthened.
    let second = restart_start(&moved(PANEL, 1, 0.0, 1.0), &PANEL);
    assert_eq!(second[1], [260.0, 46.0]);
}

#[test]
fn restart_warns_above_one_pixel() {
    assert_eq!(restart_warning(&PANEL, &PANEL), None);
    assert_eq!(restart_warning(&PANEL, &moved(PANEL, 3, 1.0, 0.0)), None);
    let w = restart_warning(&PANEL, &moved(PANEL, 3, 0.8, 0.8)).unwrap();
    assert!(w.contains("second start") && w.contains("1.1 px"), "{w}");
}

#[test]
fn boot_move_warns_above_two_pixels() {
    assert_eq!(boot_move_warning(&PANEL, &moved(PANEL, 0, 0.0, 2.0)), None);
    let w = boot_move_warning(&PANEL, &moved(PANEL, 2, 2.1, 0.0)).unwrap();
    assert!(w.contains("2.1 px") && w.contains("boot corners="), "{w}");
}

#[test]
fn shape_warns_outside_the_limits() {
    let rect = |w: f64, h: f64| [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    for good in [rect(400.0, 300.0), rect(100.0, 100.0), rect(180.0, 100.0)] {
        assert_eq!(shape_warning(&good), None, "{good:?}");
    }
    // Top 145, bottom 100: just at the limit.
    let keystone = [[0.0, 0.0], [145.0, 0.0], [122.5, 100.0], [22.5, 100.0]];
    assert_eq!(shape_warning(&keystone), None);
    for bad in [
        rect(99.0, 100.0),
        rect(181.0, 100.0),
        // Upright in the still but portrait in panel order.
        rect(100.0, 133.0),
        // Top and bottom differ by 1.5.
        [[0.0, 0.0], [150.0, 0.0], [125.0, 100.0], [25.0, 100.0]],
        // Left and right differ by 1.5.
        [[0.0, 0.0], [160.0, 25.0], [160.0, 125.0], [0.0, 150.0]],
    ] {
        let w = shape_warning(&bad).unwrap_or_else(|| panic!("{bad:?}"));
        assert!(w.contains("warped picture"), "{w}");
    }
}

#[test]
fn correlation_warns_below_the_limit() {
    assert_eq!(correlation_warning(0.6), None);
    assert_eq!(correlation_warning(0.95), None);
    let w = correlation_warning(0.59).unwrap();
    assert!(w.contains("correlation 0.5900"), "{w}");
}

// ---------------------------------------------------------------------------
// The binary, on pictures.

const RESTART: &str = "second start";
const BOOT_MOVED: &str = "moved the boot corners";
const SHAPE: &str = "does not look like";
const WEAK: &str = "final correlation";

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("fit_warnings")
        .join(name);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Runs the binary in `dir`, which must exit 0; returns stdout and the
/// warning lines, which are all that stderr may hold.
fn run(dir: &Path, args: &[&str]) -> (String, Vec<String>) {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stdout}{stderr}");
    let warnings: Vec<String> = stderr.lines().map(String::from).collect();
    for w in &warnings {
        assert!(w.starts_with("camera-calibrate: warning: "), "{stderr}");
    }
    println!("{stdout}{stderr}");
    (stdout, warnings)
}

fn assert_warnings(warnings: &[String], expected: &[&str]) {
    assert_eq!(warnings.len(), expected.len(), "{warnings:?} {expected:?}");
    for (w, e) in warnings.iter().zip(expected) {
        assert!(w.contains(e), "{w:?} should contain {e:?}");
    }
}

fn corners_arg(q: &[Pt; 4]) -> String {
    let v: Vec<String> = q.iter().flatten().map(|v| v.to_string()).collect();
    v.join(",")
}

/// `--corners` on `still` against `reference`; also checks that stdout is
/// the three lines of the one search from `from`.
fn run_corners(name: &str, reference: &Image, still: &Image, from: &[Pt; 4]) -> Vec<String> {
    let d = dir(name);
    reference.save(&d.join("ref.png")).unwrap();
    still.save(&d.join("still.png")).unwrap();
    let (stdout, warnings) = run(
        &d,
        &[
            "--capture",
            "still.png",
            "--reference",
            "ref.png",
            "--corners",
            &corners_arg(from),
        ],
    );
    let target = Target::new(&Image::load(&d.join("ref.png")).unwrap(), &[]).unwrap();
    let still = Image::load(&d.join("still.png")).unwrap().luma();
    let r = refine(&still, &target, from).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 3, "{stdout}");
    assert_eq!(lines[2], corners_line(&r.corners), "{stdout}");
    warnings
}

#[test]
fn a_good_picture_gives_no_warning_with_corners() {
    let reference = reference();
    let truth = chart_quad(-5.5);
    let still = film_chart(&reference, &truth, 400, 300);
    for (name, from) in [("good_off", start(&truth)), ("good_exact", truth)] {
        assert_warnings(&run_corners(name, &reference, &still, &from), &[]);
    }
}

#[test]
fn a_black_picture_warns() {
    let still = Image::new(400, 300);
    let w = run_corners("black", &reference(), &still, &chart_quad(0.0));
    assert_warnings(&w, &[RESTART, WEAK]);
}

#[test]
fn start_corners_turned_by_180_degrees_warn() {
    let reference = reference();
    let truth = chart_quad(-5.5);
    let still = film_chart(&reference, &truth, 400, 300);
    let s = start(&truth);
    let turned = [s[2], s[3], s[0], s[1]];
    let w = run_corners("turned", &reference, &still, &turned);
    assert!(w.iter().any(|w| w.contains(WEAK)), "{w:?}");
}

#[test]
fn content_in_one_part_of_the_panel_warns_about_the_second_start() {
    // Bars in the bottom left only: nothing holds the other corners, even
    // when the start is right and the correlation high.
    let mut reference = Image::new(320, 240);
    for (i, h) in [40, 70, 25, 90].iter().enumerate() {
        fill_rect(
            &mut reference,
            10 + i as i32 * 25,
            230 - h,
            18,
            *h,
            [1.0; 3],
        );
    }
    let truth = chart_quad(-5.5);
    let still = film_chart(&reference, &truth, 400, 300);
    let w = run_corners("one_part", &reference, &still, &truth);
    assert_warnings(&w, &[RESTART]);
}

/// `--boot-pattern` on the boot pattern filmed at `truth`.
fn run_boot(name: &str, truth: &[Pt; 4], extra: &[&str]) -> (String, Vec<String>) {
    let d = dir(name);
    let reference = boot_reference();
    reference.save(&d.join("boot.png")).unwrap();
    film_boot(&reference, truth, 400, 320, NORMAL, &[])
        .save(&d.join("still.png"))
        .unwrap();
    let mut args = vec!["--boot-pattern", "--capture", "still.png"];
    args.extend(extra);
    run(&d, &args)
}

/// About 0.6 camera px per panel px with a little perspective.
const BOOT_QUAD: [Pt; 4] = [[104.0, 88.5], [297.0, 90.0], [294.5, 231.0], [105.5, 229.0]];

#[test]
fn a_good_boot_picture_gives_no_warning() {
    let (stdout, w) = run_boot("boot_located", &BOOT_QUAD, &[]);
    assert_eq!(stdout.lines().count(), 7, "{stdout}");
    assert_warnings(&w, &[]);
    let (stdout, w) = run_boot("boot_refined", &BOOT_QUAD, &["--reference", "boot.png"]);
    assert_eq!(stdout.lines().count(), 10, "{stdout}");
    assert_warnings(&w, &[]);
}

#[test]
fn a_spoiled_boot_refinement_warns() {
    // Ignoring the strip also ignores the two top squares and the top
    // border, so nothing holds the top corners.
    let (stdout, w) = run_boot(
        "boot_spoiled",
        &BOOT_QUAD,
        &["--reference", "boot.png", "--ignore", "0,0,320,16"],
    );
    assert_eq!(stdout.lines().count(), 10, "{stdout}");
    assert_warnings(&w, &[BOOT_MOVED]);
}

#[test]
fn a_boot_panel_of_the_wrong_shape_warns() {
    // Twice as wide as high.
    let wide = [[80.0, 100.0], [320.0, 100.0], [320.0, 220.0], [80.0, 220.0]];
    let (stdout, w) = run_boot("boot_wide", &wide, &[]);
    assert_eq!(stdout.lines().count(), 7, "{stdout}");
    assert_warnings(&w, &[SHAPE]);
}
