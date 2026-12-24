//! `camera-compare` as a process, fed unusable input: every run must end with
//! a non-zero status and a message that names the problem, and must not print
//! a PASS verdict, a corners line or a panic. The bad files are made at run
//! time below `CARGO_TARGET_TMPDIR`; the fixtures are only read.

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

/// Run the tool and check the status, that the first line on stderr contains
/// every one of `names`, and that nothing on stdout or stderr reads as a
/// success or a crash. Returns stdout.
fn refused(args: &[&str], status: i32, names: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-compare"))
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let context = format!("{args:?}\nstdout: {stdout}\nstderr: {stderr}");
    assert_eq!(out.status.code(), Some(status), "{context}");
    let message = stderr.lines().next().unwrap_or("");
    for name in names {
        assert!(message.contains(name), "no `{name}` in message: {context}");
    }
    assert!(!stdout.contains("verdict=PASS"), "{context}");
    assert!(!stdout.contains("corners ="), "{context}");
    assert!(!stderr.contains("panicked"), "{context}");
    stdout
}

/// Exit status 2: an error, so no verdict line at all.
fn error(args: &[&str], names: &[&str]) {
    let stdout = refused(args, 2, names);
    assert!(!stdout.contains("CAMCHECK"), "{args:?}: {stdout}");
}

/// `bad` as the capture, with corners and with detection, and as the
/// reference.
fn unreadable_as_either_picture(bad: &Path, reason: &str) {
    let (bad, capture, reference) = (text(bad), capture(), reference());
    let (capture, reference) = (text(&capture), text(&reference));
    let names = [bad, reason];
    error(
        &[
            "--capture",
            bad,
            "--reference",
            reference,
            "--corners",
            CORNERS,
        ],
        &names,
    );
    error(&["--capture", bad, "--reference", reference], &names);
    error(
        &[
            "--capture",
            capture,
            "--reference",
            bad,
            "--corners",
            CORNERS,
        ],
        &names,
    );
}

#[test]
fn a_picture_that_does_not_exist() {
    let dir = scratch("missing");
    unreadable_as_either_picture(&dir.join("nowhere.png"), "(os error ");
}

#[test]
fn an_empty_picture() {
    let dir = scratch("empty");
    unreadable_as_either_picture(&file(&dir, "empty.png", b""), "unexpected end of file");
    unreadable_as_either_picture(&file(&dir, "empty.jpg", b""), "Not enough bytes");
}

#[test]
fn a_truncated_png() {
    let dir = scratch("truncated_png");
    let whole = std::fs::read(reference()).unwrap().len();
    // Half the file, and all but the closing IEND chunk.
    for (name, len) in [("half.png", whole / 2), ("no-end.png", whole - 12)] {
        let bad = truncated(&dir, name, &reference(), len);
        unreadable_as_either_picture(&bad, "unexpected end of file");
    }
}

#[test]
fn a_jpeg_cut_off_in_its_header() {
    let dir = scratch("truncated_jpeg");
    let bad = truncated(&dir, "header.jpg", &capture(), 200);
    unreadable_as_either_picture(&bad, "Not enough bytes");
}

#[test]
fn text_with_an_image_extension() {
    let dir = scratch("text");
    let png = file(&dir, "text.png", b"not an image\n");
    unreadable_as_either_picture(&png, "Invalid PNG signature");
    let jpg = file(&dir, "text.jpg", b"not an image\n");
    unreadable_as_either_picture(&jpg, "Illegal start bytes");
}

#[test]
fn a_one_pixel_capture_has_no_screen_to_detect() {
    let dir = scratch("one_pixel_capture");
    let one = picture(&dir, "one.png", 1, 1);
    let stdout = refused(
        &["--capture", text(&one), "--reference", text(&reference())],
        1,
        &["screen not found", "capture too small"],
    );
    assert!(
        stdout.trim_end().ends_with("screen=not-found verdict=FAIL"),
        "{stdout}"
    );
}

#[test]
fn a_reference_of_another_size() {
    let dir = scratch("reference_size");
    let capture = capture();
    for (width, height) in [(1, 1), (160, 120), (319, 240), (320, 241), (640, 480)] {
        let size = format!("{width}x{height}");
        let bad = picture(&dir, &format!("{size}.png"), width, height);
        error(
            &[
                "--capture",
                text(&capture),
                "--reference",
                text(&bad),
                "--corners",
                CORNERS,
            ],
            &[&format!("reference is {size}, expected 320x240")],
        );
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

/// With given corners only: after detection the corners line is printed
/// before the file is written.
#[test]
fn an_output_path_in_a_directory_that_does_not_exist() {
    let dir = scratch("output");
    let (capture, reference) = (capture(), reference());
    for option in ["--save-warped", "--save-diff"] {
        let out = dir.join("nowhere").join("out.png");
        error(
            &[
                "--capture",
                text(&capture),
                "--reference",
                text(&reference),
                "--corners",
                CORNERS,
                option,
                text(&out),
            ],
            &[text(&out), "(os error "],
        );
        assert!(!out.exists());
    }
}
