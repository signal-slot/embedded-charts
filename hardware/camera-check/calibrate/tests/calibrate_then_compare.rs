//! The two tools of a board session, end to end: `camera-calibrate` finds the
//! screen's corners in a photo, and `camera-compare` judges later captures
//! with them.
//!
//! Only text passes from one to the other: the last line the calibrate binary
//! prints goes into a calibration file, which camera-compare's public parser
//! reads. Both ways of calibrating are run: against a reference frame (from
//! rough corners) and from the boot pattern of `src/boot.rs` (the squares
//! alone, and refined against a rendered boot pattern).
//!
//! The photos are synthetic: a 320x240 frame warped by a known perspective
//! into a larger dark picture, with blur, black level, tint, exposure, noise
//! from a fixed seed and 8-bit quantisation.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use camera_compare::compare::{Outcome, Params};
use camera_compare::homography::{rect_corners, Homography, Pt};
use camera_compare::img::{to_u8, Image};
use camera_compare::{check, parse_args, parse_calibration_screen, run, Verdict};

const SKY: [f32; 3] = [0.0, 0.749, 1.0];
const ORANGE: [f32; 3] = [1.0, 0.647, 0.0];
const TOMATO: [f32; 3] = [1.0, 0.388, 0.278];
const GOLD: [f32; 3] = [1.0, 0.843, 0.0];
const LIME: [f32; 3] = [0.196, 0.804, 0.196];
const ORCHID: [f32; 3] = [0.855, 0.439, 0.839];
const WHITE: [f32; 3] = [1.0; 3];

const PHOTO_W: usize = 480;
const PHOTO_H: usize = 360;

/// The panel's true outer corners in the photo (panel order TL TR BR BL):
/// about 0.64 photo px per panel px, tilted, in perspective.
const QUAD: [Pt; 4] = [
    [138.0, 101.0],
    [343.0, 108.0],
    [337.0, 262.0],
    [134.0, 253.0],
];

/// How far off the rough corners given to the calibration are.
const ROUGH_OFFSETS: [Pt; 4] = [[4.1, -3.3], [-3.6, 4.2], [-4.3, -3.1], [3.2, 3.9]];

/// Corner tolerances in photo pixels: refined against the frame the panel
/// shows, and located from the boot pattern's squares (with or without the
/// refinement against the rendered pattern).
const REFERENCE_TOLERANCE: f64 = 0.75;
const BOOT_TOLERANCE: f64 = 1.5;

fn fill_rect(img: &mut Image, x: usize, y: usize, w: usize, h: usize, c: [f32; 3]) {
    for yy in y..(y + h).min(img.height) {
        for xx in x..(x + w).min(img.width) {
            img.set(xx, yy, c);
        }
    }
}

const BAR_HEIGHTS: [usize; 6] = [40, 70, 100, 130, 170, 200];

/// Six separate bars, at least three empty 8 px cells apart, so that each one
/// is its own region for camera-compare. `missing` leaves one out.
fn bars(missing: Option<usize>) -> Image {
    let mut img = Image::new(320, 240);
    for (i, &h) in BAR_HEIGHTS.iter().enumerate() {
        if missing != Some(i) {
            fill_rect(&mut img, 16 + 48 * i, 224 - h, 24, h, SKY);
        }
    }
    img
}

/// A thick polyline over the whole width.
fn line_chart() -> Image {
    let mut img = Image::new(320, 240);
    let pts: [(f32, f32); 7] = [
        (10.0, 200.0),
        (60.0, 110.0),
        (110.0, 170.0),
        (160.0, 60.0),
        (210.0, 130.0),
        (260.0, 30.0),
        (305.0, 80.0),
    ];
    for w in pts.windows(2) {
        let ((x0, y0), (x1, y1)) = (w[0], w[1]);
        for k in 0..=300 {
            let t = k as f32 / 300.0;
            let (x, y) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
            fill_rect(&mut img, x as usize - 3, y as usize - 3, 6, 6, ORANGE);
        }
    }
    img
}

/// A centred pie of four slices with 40, 30, 20 and 10 % of the disc.
/// `missing` leaves one slice black.
fn pie(missing: Option<usize>) -> Image {
    let slices = [(0.4, TOMATO), (0.7, GOLD), (0.9, LIME), (1.0, ORCHID)];
    let mut img = Image::new(320, 240);
    for y in 0..240 {
        for x in 0..320 {
            let (dx, dy) = (x as f32 + 0.5 - 160.0, y as f32 + 0.5 - 120.0);
            if dx * dx + dy * dy > 100.0 * 100.0 {
                continue;
            }
            let a = (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
            let k = slices.iter().position(|s| a < s.0).unwrap_or(3);
            if missing != Some(k) {
                img.set(x, y, slices[k].1);
            }
        }
    }
    img
}

/// The frame shown while calibrating against a reference: content of all
/// kinds out to the edges, and none of the judged charts.
fn calibration_frame() -> Image {
    let mut img = Image::new(320, 240);
    for (i, w) in [14, 9, 20, 6, 12, 17, 8, 11, 15, 7, 13, 10]
        .into_iter()
        .enumerate()
    {
        fill_rect(&mut img, 4 + 26 * i, 4, w, 8, WHITE);
    }
    for (i, h) in [50, 90, 35, 110, 70, 95].into_iter().enumerate() {
        fill_rect(&mut img, 6 + 26 * i, 236 - h, 18, h, SKY);
    }
    for k in 0..=600_usize {
        let x = 6 + k / 2;
        let y = 40 + (k % 120).abs_diff(60);
        fill_rect(&mut img, x, y, 4, 4, ORANGE);
    }
    for y in 130..236 {
        for x in 180..314 {
            let (dx, dy) = (x as f32 - 250.0, y as f32 - 183.0);
            if dx * dx + dy * dy <= 52.0 * 52.0 {
                let c = if dy >= 0.0 {
                    TOMATO
                } else if dx > 0.0 {
                    GOLD
                } else {
                    LIME
                };
                img.set(x, y, c);
            }
        }
    }
    img
}

/// frdm-shield's `draw_boot`, with blocks standing in for the strip text.
fn boot_frame() -> Image {
    let mut img = Image::new(320, 240);
    fill_rect(&mut img, 0, 0, 320, 2, WHITE);
    fill_rect(&mut img, 0, 238, 320, 2, WHITE);
    fill_rect(&mut img, 0, 0, 2, 240, WHITE);
    fill_rect(&mut img, 318, 0, 2, 240, WHITE);
    fill_rect(&mut img, 0, 0, 12, 12, [1.0, 0.0, 0.0]);
    fill_rect(&mut img, 308, 0, 12, 12, [0.0, 1.0, 0.0]);
    fill_rect(&mut img, 308, 228, 12, 12, [0.0, 0.0, 1.0]);
    fill_rect(&mut img, 0, 228, 12, 12, [1.0, 1.0, 0.0]);
    for i in (0..25).filter(|&i| i != 12 && i != 19) {
        fill_rect(&mut img, 16 + 6 * i, 4, 5, 8, WHITE);
    }
    img
}

/// The picture with its columns (`x`) and/or rows (`y`) in reverse order.
fn flipped(img: &Image, x: bool, y: bool) -> Image {
    let mut out = Image::new(img.width, img.height);
    for yy in 0..img.height {
        for xx in 0..img.width {
            let sx = if x { img.width - 1 - xx } else { xx };
            let sy = if y { img.height - 1 - yy } else { yy };
            out.set(xx, yy, img.get(sx, sy));
        }
    }
    out
}

/// Deterministic noise in -1..1.
fn noise(i: u64) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// Photograph `screen` with the panel's outer corners at `quad`.
/// `exposure` scales the panel's light; `seed` picks the noise.
fn film(screen: &Image, quad: &[Pt; 4], exposure: f32, seed: u64) -> Image {
    const SS: usize = 3;
    let to_panel = Homography::from_points(quad, &rect_corners(320, 240)).unwrap();
    let mut sharp = Image::new(PHOTO_W, PHOTO_H);
    for y in 0..PHOTO_H {
        for x in 0..PHOTO_W {
            let mut acc = [0.0f32; 3];
            for j in 0..SS {
                for i in 0..SS {
                    let u = x as f64 + (i as f64 + 0.5) / SS as f64;
                    let v = y as f64 + (j as f64 + 0.5) / SS as f64;
                    let [px, py] = to_panel.apply([u, v]);
                    let c = if (0.0..320.0).contains(&px) && (0.0..240.0).contains(&py) {
                        // The lit panel; its black is backlit.
                        let p = screen.get(px as usize, py as usize);
                        [
                            0.08 + exposure * 0.9 * p[0],
                            0.08 + exposure * p[1],
                            0.08 + exposure * 0.8 * p[2],
                        ]
                    } else {
                        [0.03, 0.03, 0.035]
                    };
                    for k in 0..3 {
                        acc[k] += c[k];
                    }
                }
            }
            sharp.set(x, y, acc.map(|a| a / (SS * SS) as f32));
        }
    }
    // Camera softness (a 3x3 box blur), then noise and 8-bit quantisation.
    let mut out = Image::new(PHOTO_W, PHOTO_H);
    for y in 0..PHOTO_H {
        for x in 0..PHOTO_W {
            let mut acc = [0.0f32; 3];
            for yy in [y.saturating_sub(1), y, (y + 1).min(PHOTO_H - 1)] {
                for xx in [x.saturating_sub(1), x, (x + 1).min(PHOTO_W - 1)] {
                    let p = sharp.get(xx, yy);
                    for k in 0..3 {
                        acc[k] += p[k];
                    }
                }
            }
            let i = (y * PHOTO_W + x) as u64;
            let mut q = [0.0; 3];
            for k in 0..3 {
                let n = 0.025 * noise(seed.wrapping_add(i * 3 + k as u64));
                q[k] = f32::from(to_u8(acc[k] / 9.0 + n)) / 255.0;
            }
            out.set(x, y, q);
        }
    }
    out
}

/// A capture of a later run: less exposure than the calibration stills and
/// other noise.
fn capture(screen: &Image, quad: &[Pt; 4]) -> Image {
    film(screen, quad, 0.6, 0x5eed_0002)
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("calibrate_then_compare")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn text(p: &Path) -> String {
    p.to_str().unwrap().to_string()
}

/// Run the calibrate binary and return the last line it prints.
fn calibrate(args: &[String]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    stdout.lines().last().expect("no output").to_string()
}

/// One calibration: what the tool printed, as a calibration file, and the
/// corners camera-compare reads back from it.
struct Calibration {
    name: &'static str,
    file: PathBuf,
    corners: [Pt; 4],
    tolerance: f64,
}

/// The panel the calibration is for, as in fixtures/README.md: the printed
/// line is pasted under the screen's section.
const SCREEN: &str = "frdm-mcxa153";

fn calibration(name: &'static str, dir: &Path, args: &[String], tolerance: f64) -> Calibration {
    let line = calibrate(args);
    let toml = format!("# {name}\n[{SCREEN}]\n{line}\n");
    let file = dir.join(format!("{name}.toml"));
    std::fs::write(&file, &toml).unwrap();
    let corners = parse_calibration_screen(&toml, Some(SCREEN))
        .unwrap_or_else(|e| panic!("{name}: camera-compare cannot read `{line}`: {e}"));
    Calibration {
        name,
        file,
        corners,
        tolerance,
    }
}

/// The boot pattern calibrations of a panel at `quad`: squares only, and
/// refined against the rendered pattern.
fn boot_calibrations(dir: &Path, quad: &[Pt; 4]) -> [Calibration; 2] {
    let (still, boot) = (dir.join("boot_still.png"), dir.join("boot.png"));
    film(&boot_frame(), quad, 0.75, 0x5eed_0001)
        .save(&still)
        .unwrap();
    boot_frame().save(&boot).unwrap();
    let locate = ["--boot-pattern", "--capture", &text(&still)].map(String::from);
    let mut refine = locate.to_vec();
    refine.extend(["--reference".into(), text(&boot)]);
    [
        calibration("boot_squares", dir, &locate, BOOT_TOLERANCE),
        calibration("boot_refined", dir, &refine, BOOT_TOLERANCE),
    ]
}

/// All three calibrations of the panel at [`QUAD`], made once.
fn calibrations() -> &'static [Calibration] {
    static CALIBRATIONS: OnceLock<Vec<Calibration>> = OnceLock::new();
    CALIBRATIONS.get_or_init(|| {
        let dir = scratch("upright");
        let (still, frame) = (dir.join("frame_still.png"), dir.join("frame.png"));
        film(&calibration_frame(), &QUAD, 0.75, 0x5eed_0000)
            .save(&still)
            .unwrap();
        calibration_frame().save(&frame).unwrap();
        let rough: Vec<String> = QUAD
            .iter()
            .zip(ROUGH_OFFSETS)
            .map(|(p, o)| format!("{},{}", p[0] + o[0], p[1] + o[1]))
            .collect();
        let args = [
            "--capture",
            &text(&still),
            "--reference",
            &text(&frame),
            "--corners",
            &rough.join(","),
        ]
        .map(String::from);
        let mut all = vec![calibration("reference", &dir, &args, REFERENCE_TOLERANCE)];
        all.extend(boot_calibrations(&dir, &QUAD));
        all
    })
}

fn assert_corners(c: &Calibration, truth: &[Pt; 4]) {
    for (i, (got, want)) in c.corners.iter().zip(truth).enumerate() {
        let d = (got[0] - want[0]).hypot(got[1] - want[1]);
        println!("{}: corner {i} is {d:.2} px off", c.name);
        assert!(
            d <= c.tolerance,
            "{}: corner {i} {got:?} is {d:.2} px from {want:?} (tolerance {})",
            c.name,
            c.tolerance
        );
    }
}

/// Compare `photo` with `reference` using the calibrated corners and the
/// documented default thresholds.
fn judge(c: &Calibration, photo: &Image, reference: &Image, what: &str) -> Outcome {
    let v = check(photo, reference, Some(c.corners), &Params::default()).unwrap();
    println!("{}: {}", c.name, v.line(what, "reference"));
    let Verdict::Compared { outcome, .. } = v else {
        panic!("{}: {what}: no comparison", c.name);
    };
    *outcome
}

fn charts() -> [(&'static str, Image); 3] {
    [
        ("bars", bars(None)),
        ("line", line_chart()),
        ("pie", pie(None)),
    ]
}

#[test]
fn calibrated_corners_are_close_to_the_truth() {
    for c in calibrations() {
        assert_corners(c, &QUAD);
    }
}

#[test]
fn right_chart_passes_and_a_different_chart_fails() {
    let charts = charts();
    for (shown, screen) in &charts {
        let photo = capture(screen, &QUAD);
        for c in calibrations() {
            for (expected, reference) in &charts {
                let what = format!("{shown}-shown-{expected}-expected");
                let o = judge(c, &photo, reference, &what);
                assert_eq!(o.pass, shown == expected, "{}: {what}", c.name);
            }
        }
    }
}

#[test]
fn black_screen_fails() {
    let photo = capture(&Image::new(320, 240), &QUAD);
    for c in calibrations() {
        for (name, reference) in &charts() {
            let o = judge(c, &photo, reference, &format!("black-{name}-expected"));
            assert!(!o.pass, "{}: {name}", c.name);
            assert_eq!(o.present, 0, "{}: {name}", c.name);
        }
    }
}

#[test]
fn mirrored_or_upside_down_picture_fails() {
    for (name, reference) in &charts() {
        for (how, x, y) in [
            ("mirrored", true, false),
            ("flipped-vertically", false, true),
            ("upside-down", true, true),
        ] {
            let photo = capture(&flipped(reference, x, y), &QUAD);
            for c in calibrations() {
                let what = format!("{name}-{how}");
                let o = judge(c, &photo, reference, &what);
                assert!(!o.pass, "{}: {what}", c.name);
            }
        }
    }
}

#[test]
fn one_missing_bar_fails() {
    let reference = bars(None);
    for i in 0..BAR_HEIGHTS.len() {
        let photo = capture(&bars(Some(i)), &QUAD);
        for c in calibrations() {
            let what = format!("bar-{i}-missing");
            let o = judge(c, &photo, &reference, &what);
            assert!(!o.pass, "{}: {what}", c.name);
            // Each bar is a region of its own: exactly the missing one is
            // reported absent.
            assert_eq!(
                (o.present, o.regions),
                (BAR_HEIGHTS.len() - 1, BAR_HEIGHTS.len()),
                "{}: {what}",
                c.name
            );
        }
    }
}

/// The pie is one region, so only the layout and colour scores can see a
/// missing slice. The 40 % slice is large enough for both default minimums;
/// a smaller one (the 20 % slice, for one) can pass this coarse check.
#[test]
fn missing_large_slice_fails() {
    let reference = pie(None);
    let photo = capture(&pie(Some(0)), &QUAD);
    let p = Params::default();
    for c in calibrations() {
        let o = judge(c, &photo, &reference, "40-percent-slice-missing");
        assert!(!o.pass, "{}", c.name);
        assert!(
            o.layout < p.layout_min || o.colour < p.colour_min,
            "{}: layout {} colour {}",
            c.name,
            o.layout,
            o.colour
        );
    }
}

/// The boot pattern also gives the orientation: with the panel lying on its
/// side or upside down in the photo, the printed corners stay in panel order
/// through the calibration file.
#[test]
fn boot_calibration_of_a_turned_screen_judges_in_panel_order() {
    for (dir, degrees) in [("quarter_turn", 90.0f64), ("half_turn", 180.0)] {
        let (s, co) = degrees.to_radians().sin_cos();
        let centre = [PHOTO_W as f64 / 2.0, PHOTO_H as f64 / 2.0];
        let quad = QUAD.map(|p| {
            let (dx, dy) = (p[0] - centre[0], p[1] - centre[1]);
            [centre[0] + dx * co - dy * s, centre[1] + dx * s + dy * co]
        });
        let right = capture(&bars(None), &quad);
        let upside_down = capture(&flipped(&bars(None), true, true), &quad);
        for c in &boot_calibrations(&scratch(dir), &quad) {
            assert_corners(c, &quad);
            assert!(judge(c, &right, &bars(None), dir).pass, "{dir} {}", c.name);
            let o = judge(c, &upside_down, &bars(None), dir);
            assert!(!o.pass, "{dir} {}", c.name);
        }
    }
}

/// camera-compare's own command line, run in process on the calibration files:
/// exit status 0 for the right chart and 1 for a wrong one.
#[test]
fn compare_command_line_reads_the_calibration_file() {
    let dir = scratch("cli");
    let (photo, right, wrong) = (
        dir.join("photo.png"),
        dir.join("bars.png"),
        dir.join("pie.png"),
    );
    capture(&bars(None), &QUAD).save(&photo).unwrap();
    bars(None).save(&right).unwrap();
    pie(None).save(&wrong).unwrap();
    for c in calibrations() {
        for (reference, status) in [(&right, 0), (&wrong, 1)] {
            let args = [
                "--capture",
                &text(&photo),
                "--reference",
                &text(reference),
                "--calibration",
                &text(&c.file),
                "--screen",
                SCREEN,
            ]
            .map(String::from);
            let camera_compare::Command::Run(args) = parse_args(args).unwrap() else {
                panic!("not a run command");
            };
            assert_eq!(run(&args), Ok(status), "{}", c.name);
        }
    }
}
