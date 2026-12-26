//! `camera-compare` as a process, fed unusable input: every run here must end
//! with a non-zero status, without a PASS verdict or a panic. Each bad picture
//! goes through every way of finding the screen: given corners, detection, a
//! calibration file with corners and one with only a search rectangle. The bad
//! files are made at run time below `CARGO_TARGET_TMPDIR`; the fixtures are
//! only read.
//!
//! Exit status 2 comes with a message that names the problem and no corners
//! line.
//!
//! Not run, because the tool can print PASS for it: a reference of one lit
//! colour.

use std::path::{Path, PathBuf};
use std::process::Command;

use camera_compare::img::Image;

/// Good corners for the dark-room still, TL TR BR BL.
const CORNERS: &str = "891.8,222.0,1045.0,206.2,1058.8,321.5,905.8,339.0";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures")
        .join(name)
}

fn capture() -> PathBuf {
    fixture("tailvision-02-2026-12-13-dark.jpg")
}

fn reference() -> PathBuf {
    fixture("old-frame-0fa795b.png")
}

/// A directory of its own for each test, so parallel tests share no file.
fn scratch(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli_bad_input")
        .join(test);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn picture(dir: &Path, name: &str, width: usize, height: usize) -> PathBuf {
    let path = dir.join(name);
    Image::filled(width, height, [0.5; 3]).save(&path).unwrap();
    path
}

/// The first `len` bytes of a fixture.
fn truncated(dir: &Path, name: &str, source: &Path, len: usize) -> PathBuf {
    let bytes = std::fs::read(source).unwrap();
    assert!(len < bytes.len());
    file(dir, name, &bytes[..len])
}

fn text(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// Run the tool and check the status, that the message on stderr contains
/// every one of `names`, and that there is no PASS and no panic. Returns
/// stdout.
fn refused(args: &[&str], status: i32, names: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-compare"))
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let context = format!("{args:?}\nstdout: {stdout}\nstderr: {stderr}");
    assert_eq!(out.status.code(), Some(status), "{context}");
    // A note on the section (--screen) or a warning can come first.
    let message = stderr
        .lines()
        .find(|l| {
            !l.starts_with("camera-compare: screen section [")
                && !l.starts_with("camera-compare: warning:")
        })
        .unwrap_or("");
    for name in names {
        assert!(message.contains(name), "no `{name}` in message: {context}");
    }
    assert!(!stdout.contains("verdict=PASS"), "{context}");
    assert!(!stderr.contains("panicked"), "{context}");
    stdout
}

/// Exit status 2: an error, so no verdict line and no corners line.
fn error(args: &[&str], names: &[&str]) {
    let stdout = refused(args, 2, names);
    assert!(!stdout.contains("CAMCHECK"), "{args:?}: {stdout}");
    assert!(!stdout.contains("corners ="), "{args:?}: {stdout}");
}

/// The arguments for each way of finding the screen.
fn modes(dir: &Path) -> [Vec<String>; 4] {
    let corners = format!("corners = [{CORNERS}]\n");
    let corners = file(dir, "corners.toml", corners.as_bytes());
    let search = file(dir, "search.toml", b"search = [0, 0, 1920, 1080]\n");
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect();
    [
        args(&["--corners", CORNERS]),
        args(&[]),
        args(&["--calibration", text(&corners)]),
        args(&["--calibration", text(&search)]),
    ]
}

fn command<'a>(capture: &'a Path, reference: &'a Path, mode: &'a [String]) -> Vec<&'a str> {
    let mut args = vec!["--capture", text(capture), "--reference", text(reference)];
    args.extend(mode.iter().map(String::as_str));
    args
}

fn unreadable_as_either_picture(dir: &Path, bad: &Path, reason: &str) {
    let names = [text(bad), reason];
    for mode in modes(dir) {
        error(&command(bad, &reference(), &mode), &names);
        error(&command(&capture(), bad, &mode), &names);
    }
}

#[test]
fn a_picture_that_does_not_exist() {
    let dir = scratch("missing");
    unreadable_as_either_picture(&dir, &dir.join("nowhere.png"), "(os error ");
}

#[test]
fn an_empty_picture() {
    let dir = scratch("empty");
    unreadable_as_either_picture(
        &dir,
        &file(&dir, "empty.png", b""),
        "unexpected end of file",
    );
    unreadable_as_either_picture(&dir, &file(&dir, "empty.jpg", b""), "Not enough bytes");
}

#[test]
fn a_truncated_png() {
    let dir = scratch("truncated_png");
    let whole = std::fs::read(reference()).unwrap().len();
    // Half the file, and all but the closing IEND chunk.
    for (name, len) in [("half.png", whole / 2), ("no-end.png", whole - 12)] {
        let bad = truncated(&dir, name, &reference(), len);
        unreadable_as_either_picture(&dir, &bad, "unexpected end of file");
    }
}

#[test]
fn a_jpeg_cut_off_in_its_header() {
    let dir = scratch("truncated_jpeg");
    let bad = truncated(&dir, "header.jpg", &capture(), 200);
    unreadable_as_either_picture(&dir, &bad, "Not enough bytes");
}

/// The decoder fills in the missing part of such a file without an error.
#[test]
fn a_jpeg_cut_off_after_its_header() {
    let dir = scratch("cut_off_jpeg");
    let whole = std::fs::read(capture()).unwrap().len();
    for (name, len) in [
        ("50.jpg", whole / 2),
        ("75.jpg", whole * 3 / 4),
        ("90.jpg", whole * 9 / 10),
        ("99.jpg", whole * 99 / 100),
        ("no-end.jpg", whole - 2),
    ] {
        let bad = truncated(&dir, name, &capture(), len);
        unreadable_as_either_picture(&dir, &bad, "truncated JPEG (no end-of-image marker)");
    }
}

#[test]
fn text_with_an_image_extension() {
    let dir = scratch("text");
    let png = file(&dir, "text.png", b"not an image\n");
    unreadable_as_either_picture(&dir, &png, "Invalid PNG signature");
    let jpg = file(&dir, "text.jpg", b"not an image\n");
    unreadable_as_either_picture(&dir, &jpg, "Illegal start bytes");
}

#[test]
fn a_one_pixel_capture() {
    let dir = scratch("one_pixel_capture");
    let one = picture(&dir, "one.png", 1, 1);
    let [corners, detect, calibration, search] = modes(&dir);
    let not_found = |mode: &[String], why: &str| {
        let reference = reference();
        let args = command(&one, &reference, mode);
        let stdout = refused(&args, 1, &["screen not found", why]);
        assert!(
            stdout.trim_end().ends_with("screen=not-found verdict=FAIL"),
            "{stdout}"
        );
    };
    not_found(&detect, "capture too small");
    not_found(&search, "capture too small");
    for mode in [corners, calibration] {
        error(
            &command(&one, &reference(), &mode),
            &["outside the 1x1 picture"],
        );
    }
}

/// Given corners that cannot be a screen, on the command line and in a
/// calibration file.
fn corners_refused(test: &str, corners: &str, reason: &str) {
    let dir = scratch(test);
    let (capture, reference) = (capture(), reference());
    let line = format!("corners = [{corners}]\n");
    let calibration = file(&dir, "corners.toml", line.as_bytes());
    for [option, value] in [
        ["--corners", corners],
        ["--calibration", text(&calibration)],
    ] {
        let mode = [option.to_string(), value.to_string()];
        error(&command(&capture, &reference, &mode), &[reason]);
    }
}

#[test]
fn corners_outside_the_capture() {
    for (test, corners) in [
        ("far_outside", "5000,5000,5320,5000,5320,5240,5000,5240"),
        ("left_of_it", "-1,222,1045,206.2,1058.8,321.5,905.8,339"),
        ("below_it", "891.8,222,1045,206.2,1058.8,1297,905.8,339"),
    ] {
        corners_refused(test, corners, "outside the 2304x1296 picture");
    }
}

#[test]
fn crossed_corners() {
    corners_refused(
        "crossed",
        "891.8,222,1058.8,321.5,1045,206.2,905.8,339",
        "not convex",
    );
}

/// A mirrored view goes round the other way and is documented.
#[test]
fn mirrored_corners_still_get_a_verdict() {
    let (capture, reference) = (capture(), reference());
    let mirrored = "1045,206.2,891.8,222,905.8,339,1058.8,321.5";
    let out = Command::new(env!("CARGO_BIN_EXE_camera-compare"))
        .args(["--capture", text(&capture), "--reference", text(&reference)])
        .args(["--corners", mirrored])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(matches!(out.status.code(), Some(0 | 1)), "{stdout}");
    assert!(stdout.contains("CAMCHECK "), "{stdout}");
}

#[test]
fn a_reference_of_another_size() {
    let dir = scratch("reference_size");
    for (width, height) in [(1, 1), (160, 120), (319, 240), (320, 241), (640, 480)] {
        let size = format!("{width}x{height}");
        let bad = picture(&dir, &format!("{size}.png"), width, height);
        let reason = format!("reference is {size}, expected 320x240");
        for mode in modes(&dir) {
            error(&command(&capture(), &bad, &mode), &[&reason]);
        }
    }
}

/// All four corners equal, and four on one line.
const DEGENERATE: [&str; 2] = ["5,5,5,5,5,5,5,5", "0,0,10,0,20,0,30,0"];

#[test]
fn degenerate_corners() {
    let (capture, reference) = (capture(), reference());
    for corners in DEGENERATE {
        error(
            &[
                "--capture",
                text(&capture),
                "--reference",
                text(&reference),
                "--corners",
                corners,
            ],
            &["corners are degenerate"],
        );
    }
}

#[test]
fn degenerate_corners_in_a_calibration_file() {
    let dir = scratch("degenerate_calibration");
    let (capture, reference) = (capture(), reference());
    for corners in DEGENERATE {
        let line = format!("corners = [{corners}]\n");
        let calibration = file(&dir, "corners.toml", line.as_bytes());
        error(
            &[
                "--capture",
                text(&capture),
                "--reference",
                text(&reference),
                "--calibration",
                text(&calibration),
            ],
            &["corners are degenerate"],
        );
    }
}

#[test]
fn an_unusable_calibration_file() {
    let dir = scratch("calibration");
    let (capture, reference) = (capture(), reference());
    let cases = [
        (dir.join("nowhere.toml"), "(os error "),
        (file(&dir, "empty.toml", b""), "no `corners = [...]` line"),
        (
            file(&dir, "text.toml", b"not a calibration\n"),
            "no `corners = [...]` line",
        ),
    ];
    for (calibration, reason) in &cases {
        error(
            &[
                "--capture",
                text(&capture),
                "--reference",
                text(&reference),
                "--calibration",
                text(calibration),
            ],
            &[text(calibration), reason],
        );
    }
}

/// A calibration file whose section cannot give a screen.
#[test]
fn an_unusable_calibration_section() {
    let dir = scratch("calibration_section");
    let (capture, reference) = (capture(), reference());
    let calibration = file(
        &dir,
        "sections.toml",
        b"[rough]\nrough_corners = [0, 0, 9, 0, 9, 9, 0, 9]\n\
          [bad-search]\nsearch = [9, 9, 0, 0]\n",
    );
    let cases: [(&[&str], &str); 4] = [
        (&[], "no top-level `corners = [...]` line"),
        (&["--screen", "nowhere"], "no section [nowhere]"),
        (&["--screen", "rough"], "has no `corners = [...]` line"),
        (&["--screen", "bad-search"], "need 0 <= x0 < x1"),
    ];
    for (screen, reason) in cases {
        let mut args = vec![
            "--capture",
            text(&capture),
            "--reference",
            text(&reference),
            "--calibration",
            text(&calibration),
        ];
        args.extend(screen);
        error(&args, &[text(&calibration), reason]);
    }
}

#[test]
fn an_output_path_in_a_directory_that_does_not_exist() {
    let dir = scratch("output");
    let out = dir.join("nowhere").join("out.png");
    let reference = reference();
    // The reference on a dark desk, which detection finds.
    let panel = Image::load(&reference).unwrap();
    let mut still = Image::new(640, 480);
    for y in 0..panel.height {
        for x in 0..panel.width {
            still.set(160 + x, 120 + y, panel.get(x, y));
        }
    }
    let synthetic = dir.join("still.png");
    still.save(&synthetic).unwrap();
    let [corners, detect, calibration, _] = modes(&dir);
    let capture = capture();
    for (capture, mode) in [
        (&capture, corners),
        (&synthetic, detect),
        (&capture, calibration),
    ] {
        for option in ["--save-warped", "--save-diff"] {
            let mut args = command(capture, &reference, &mode);
            args.extend([option, text(&out)]);
            error(&args, &[text(&out), "(os error "]);
            assert!(!out.exists());
        }
    }
}
