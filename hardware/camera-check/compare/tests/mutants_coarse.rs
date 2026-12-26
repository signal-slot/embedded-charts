//! Tests from a mutation run over `Detection::refined` and the coarse-corner
//! warning; `coarse_warning.rs` holds the warning's own tests.
//!
//! The two corner lines pin the second refinement pass (its search radius) as
//! it is today; the clutter one is not a claim that those corners are good.

use std::process::Command;

use camera_compare::calibration_line;
use camera_compare::detect::detect;
use camera_compare::img::Image;

fn fill(img: &mut Image, x: std::ops::Range<usize>, y: std::ops::Range<usize>, v: f32) {
    for yy in y {
        for xx in x.clone() {
            img.set(xx, yy, [v; 3]);
        }
    }
}

fn refined_line(img: &Image) -> String {
    let d = detect(img).unwrap();
    assert!(d.refined);
    calibration_line(&d.corners)
}

/// Kills `radius = ff - 3.0`: a panel that gets darker to the right.
#[test]
fn second_pass_corners_of_a_shaded_panel() {
    let mut img = Image::new(320, 240);
    for y in 0..240 {
        for x in 0..320 {
            let u = x as f64 + 0.5;
            let lit = (60.0..220.0).contains(&u) && (50..170).contains(&y);
            let level = 0.6 * (1.0 - 0.6 * (u - 60.0).clamp(0.0, 160.0) / 160.0);
            img.set(x, y, [if lit { level as f32 } else { 0.05 }; 3]);
        }
    }
    assert_eq!(
        refined_line(&img),
        "corners = [59.2, 49.1, 219.4, 50.2, 219.4, 169.8, 59.2, 170.9]"
    );
}

/// Kills `radius = ff * 3.0`: a bright bar just above the panel.
#[test]
fn second_pass_corners_beside_clutter() {
    let mut img = Image::filled(320, 240, [0.05; 3]);
    fill(&mut img, 60..220, 50..170, 0.45);
    fill(&mut img, 80..125, 46..48, 0.45);
    assert_eq!(
        refined_line(&img),
        "corners = [60.0, 45.1, 220.0, 51.9, 220.0, 170.0, 60.0, 170.0]"
    );
}

/// Runs the program; returns status, stdout and stderr.
fn run(name: &str, capture: &Image, reference: &Image) -> (Option<i32>, String, String) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("mutants_coarse")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    capture.save(&dir.join("cap.png")).unwrap();
    reference.save(&dir.join("ref.png")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_camera-compare"))
        .current_dir(&dir)
        .args(["--capture", "cap.png", "--reference", "ref.png"])
        .output()
        .unwrap();
    let string = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (out.status.code(), string(out.stdout), string(out.stderr))
}

#[test]
fn the_warning_leaves_a_pass_at_status_0() {
    let mut capture = Image::filled(320, 240, [0.05; 3]);
    for y in 50..170usize {
        for x in 60..220usize {
            if (x - 60).min(219 - x) + (y - 50).min(169 - y) >= 7 {
                capture.set(x, y, [0.45; 3]);
            }
        }
    }
    let reference = Image::filled(320, 240, [0.45; 3]);
    let (code, out, err) = run("pass", &capture, &reference);
    assert!(err.contains("the corners are coarse"), "{out}{err}");
    assert!(out.contains("verdict=PASS"), "{out}{err}");
    assert_eq!(code, Some(0));
}

#[test]
fn a_screen_that_is_not_found_is_not_called_coarse() {
    let black = Image::new(320, 240);
    let (code, _, err) = run("not_found", &black, &black);
    assert_eq!(code, Some(1));
    assert!(err.starts_with("screen not found: "), "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
}
