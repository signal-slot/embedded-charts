//! The command warns on stderr, in one line, when refined corners seem to
//! reach past the screen.
//!
//! The clutter picture is the one of `second_pass_corners_beside_clutter`: a
//! lit 2-pixel bar just above the panel pulls the top corners off by up to
//! 5 pixels, and the refinement succeeds.

use std::process::Command;

use camera_compare::img::Image;

const WARNING: &str = "camera-compare: warning: the corners may reach past the screen \
                       (something lit beside it?); do not save them as a calibration; \
                       --calibration or --corners gives a reliable result\n";

/// The corners detected on the clutter picture, as printed.
const BAR_CORNERS: &str = "corners = [60.0, 45.1, 220.0, 51.9, 220.0, 170.0, 60.0, 170.0]\n";

/// A lit 160x120 panel at (60, 50) on a dark 320x240 frame.
fn panel() -> Image {
    let mut img = Image::filled(320, 240, [0.05; 3]);
    for y in 50..170 {
        for x in 60..220 {
            img.set(x, y, [0.45; 3]);
        }
    }
    img
}

/// [`panel`] with a bright bar just above it.
fn panel_with_bar() -> Image {
    let mut img = panel();
    for y in 46..48 {
        for x in 80..125 {
            img.set(x, y, [0.45; 3]);
        }
    }
    img
}

/// Runs the program; returns status, stdout and stderr.
fn run(name: &str, capture: &Image, level: f32, extra: &[&str]) -> (Option<i32>, String, String) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("edge_warning")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    capture.save(&dir.join("cap.png")).unwrap();
    Image::filled(320, 240, [level; 3])
        .save(&dir.join("ref.png"))
        .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_camera-compare"))
        .current_dir(&dir)
        .args(["--capture", "cap.png", "--reference", "ref.png"])
        .args(extra)
        .output()
        .unwrap();
    let string = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (out.status.code(), string(out.stdout), string(out.stderr))
}

#[test]
fn a_lit_bar_beside_the_screen_is_warned_about() {
    let (_, out, err) = run("bar", &panel_with_bar(), 0.45, &[]);
    assert!(out.starts_with(BAR_CORNERS), "{out}");
    assert_eq!(err, WARNING);
}

#[test]
fn a_clean_screen_is_not_warned_about() {
    let (code, out, err) = run("clean", &panel(), 0.45, &[]);
    assert!(out.contains(" screen=found "), "{out}");
    assert_eq!(code, Some(0), "{out}{err}");
    assert_eq!(err, "");
}

#[test]
fn given_corners_are_never_warned_about() {
    // The corners that are warned about when they are detected.
    let corners = BAR_CORNERS
        .trim()
        .trim_start_matches("corners = [")
        .trim_end_matches(']')
        .replace(' ', "");
    let cal = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("edge_warning_cal.toml");
    std::fs::write(&cal, BAR_CORNERS).unwrap();
    let cal = cal.to_str().unwrap();
    for (name, extra) in [
        ("corners", ["--corners", &corners]),
        ("calibration", ["--calibration", cal]),
    ] {
        let (_, out, err) = run(name, &panel_with_bar(), 0.45, &extra);
        assert!(out.contains(" screen=given "), "{out}");
        assert_eq!(err, "", "{name}");
    }
}

/// Stdout and status are literals taken from the program without the warning.
#[test]
fn the_warning_changes_neither_stdout_nor_status() {
    let cases = [
        ("pass", 0.45, 0, "present=1/1 verdict=PASS"),
        ("fail", 0.0, 1, "present=0/0 verdict=FAIL"),
    ];
    for (name, level, status, end) in cases {
        let (code, out, err) = run(name, &panel_with_bar(), level, &[]);
        assert_eq!(err, WARNING, "{name}");
        assert_eq!(code, Some(status), "{out}");
        let line = format!(
            "CAMCHECK capture=cap.png reference=ref.png screen=found \
             layout=1.000 colour=1.000 {end}\n"
        );
        assert_eq!(out, format!("{BAR_CORNERS}{line}"));
    }
}
