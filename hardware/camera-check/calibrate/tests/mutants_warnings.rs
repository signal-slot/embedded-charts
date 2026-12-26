//! Tests from a mutation run over the warnings on standard error: what
//! `fit_warnings.rs` does not pin (the exact texts, both sides of every
//! limit, the failed second search, the weak fit after a boot pattern).

use std::path::Path;
use std::process::Command;

use camera_calibrate::{
    boot_move_warning, correlation_warning, restart_start, restart_warning, shape_warning,
};
use camera_compare::homography::Pt;
use camera_compare::img::Image;

const PANEL: [Pt; 4] = [[100.0, 50.0], [260.0, 50.0], [260.0, 170.0], [100.0, 170.0]];

/// `PANEL` with its first corner moved `dx` to the right.
fn shifted(dx: f64) -> [Pt; 4] {
    let mut q = PANEL;
    q[0][0] += dx;
    q
}

#[test]
fn restart_start_of_a_point_stays_finite() {
    let point = [[5.0, 5.0]; 4];
    assert_eq!(restart_start(&point, &point), point);
}

#[test]
fn restart_text_and_limit() {
    assert_eq!(restart_warning(&PANEL, &shifted(1.0)), None);
    assert!(restart_warning(&PANEL, &shifted(1.001)).is_some());
    assert_eq!(
        restart_warning(&PANEL, &shifted(3.0)).unwrap(),
        "a second start, offset the opposite way, ended up to 3.0 px away \
         (second corners=[103.0, 50.0, 260.0, 50.0, 260.0, 170.0, 100.0, 170.0]): \
         the reference may not hold every corner, or the start was too far off; \
         do not trust these corners without checking the warped picture"
    );
}

#[test]
fn boot_move_text_and_limit() {
    assert_eq!(boot_move_warning(&PANEL, &shifted(2.0)), None);
    assert!(boot_move_warning(&PANEL, &shifted(2.001)).is_some());
    assert_eq!(
        boot_move_warning(&PANEL, &shifted(3.0)).unwrap(),
        "refinement moved the boot corners by up to 3.0 px; the corners on the \
         `boot corners=` line are then normally the better ones"
    );
}

#[test]
fn shape_text_and_limits() {
    let rect = |w: f64, h: f64| [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    assert!(shape_warning(&rect(999.0, 1000.0)).is_some());
    assert!(shape_warning(&rect(1801.0, 1000.0)).is_some());
    // Top 146, bottom 100: just over the limit for opposite sides.
    let keystone = [[0.0, 0.0], [146.0, 0.0], [123.0, 100.0], [23.0, 100.0]];
    assert!(shape_warning(&keystone).is_some());
    assert_eq!(
        shape_warning(&rect(200.0, 100.0)).unwrap(),
        "the panel found does not look like a 4:3 screen seen from the front \
         (aspect ratio 2.00, opposite sides differ by a factor of 1.00); please \
         look at the warped picture (--save-warped), which is right if the view \
         is just steep"
    );
}

#[test]
fn correlation_text_and_limit() {
    assert!(correlation_warning(0.5999).is_some());
    assert_eq!(
        correlation_warning(0.25).unwrap(),
        "final correlation 0.2500 is below 0.6: the corners are probably wrong"
    );
}

/// Runs the binary on the two pictures; returns stdout and stderr's lines.
fn run(name: &str, still: &Image, reference: &Image, args: &[&str]) -> (String, Vec<String>) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("mutants_warnings")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    still.save(&dir.join("still.png")).unwrap();
    reference.save(&dir.join("ref.png")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .current_dir(&dir)
        .args(["--capture", "still.png", "--reference", "ref.png"])
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8(out.stdout).unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(0), "{stdout}{stderr}");
    (stdout, stderr.lines().map(String::from).collect())
}

fn fill(img: &mut Image, x: usize, y: usize, w: usize, h: usize, c: [f32; 3]) {
    for yy in y..y + h {
        for xx in x..x + w {
            img.set(xx, yy, c);
        }
    }
}

/// White bars: a reference that is not one colour.
fn bars() -> Image {
    let mut img = Image::new(320, 240);
    for i in 0..8 {
        fill(&mut img, 10 + i * 40, 20, 15, 200, [1.0; 3]);
    }
    img
}

/// On a black still nothing moves, so the second start is the first one
/// pushed 4 px from the middle. For this arrowhead that puts its top three
/// corners on one line. Its shape gets no warning with `--corners`.
#[test]
fn a_second_start_that_is_degenerate_warns() {
    // a = 25 * sqrt(15), so that a pushed corner drops by exactly 1 px.
    let a = 25.0 * 15f64.sqrt();
    let corners = format!("{},150,200,147,{},150,200,53", 200.0 - a, 200.0 + a);
    let black = Image::new(400, 300);
    let (stdout, warnings) = run("degenerate", &black, &bars(), &["--corners", &corners]);
    assert_eq!(stdout.lines().count(), 3, "{stdout}");
    assert_eq!(
        warnings,
        [
            "camera-calibrate: warning: no second search: corners are degenerate \
             (three of them on a line)",
            "camera-calibrate: warning: final correlation 0.0000 is below 0.6: the \
             corners are probably wrong",
        ]
    );
}

#[test]
fn a_weak_fit_after_a_boot_pattern_warns() {
    // The boot pattern's four squares, filling a 320x240 panel at (40, 40).
    let mut still = Image::new(400, 320);
    fill(&mut still, 40, 40, 12, 12, [1.0, 0.0, 0.0]);
    fill(&mut still, 348, 40, 12, 12, [0.0, 1.0, 0.0]);
    fill(&mut still, 348, 268, 12, 12, [0.0, 0.0, 1.0]);
    fill(&mut still, 40, 268, 12, 12, [1.0, 1.0, 0.0]);
    // The reference shows something else.
    let (stdout, warnings) = run("boot_weak", &still, &bars(), &["--boot-pattern"]);
    assert!(stdout.contains("boot corners="), "{stdout}");
    let last = warnings.last().expect("a warning");
    assert!(
        last.starts_with("camera-calibrate: warning: final correlation "),
        "{warnings:?}"
    );
}
