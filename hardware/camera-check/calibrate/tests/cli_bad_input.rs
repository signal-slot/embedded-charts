//! `camera-calibrate` as a process, fed unusable input: every run must end
//! with status 2 and a message that names the problem, and must not print a
//! corners line or a panic. The bad files are made at run time below
//! `CARGO_TARGET_TMPDIR`; the fixtures are only read.

use std::path::{Path, PathBuf};
use std::process::Command;

use camera_compare::img::Image;

/// Good rough corners for the dark-room still, TL TR BR BL.
const CORNERS: &str = "896,226,1052,210,1063,328,907,343";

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

/// Run the tool: status 2, a first line on stderr that contains every one of
/// `names`, no corners on stdout and no panic.
fn error(args: &[&str], names: &[&str]) {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let context = format!("{args:?}\nstdout: {stdout}\nstderr: {stderr}");
    assert_eq!(out.status.code(), Some(2), "{context}");
    let message = stderr.lines().next().unwrap_or("");
    for name in names {
        assert!(message.contains(name), "no `{name}` in message: {context}");
    }
    assert!(!stdout.contains("corners ="), "{context}");
    assert!(!stdout.contains("corners=["), "{context}");
    assert!(!stderr.contains("panicked"), "{context}");
}

/// `bad` as the capture, with rough corners and with the boot pattern, and as
/// the reference of both.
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
    error(&["--boot-pattern", "--capture", bad], &names);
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
fn a_one_pixel_capture_has_no_boot_pattern() {
    let dir = scratch("one_pixel_capture");
    let one = picture(&dir, "one.png", 1, 1);
    error(
        &["--boot-pattern", "--capture", text(&one)],
        &["found 0 of the 4 corner squares"],
    );
}

/// The tool takes a reference of any size from 8x8 up.
#[test]
fn a_reference_that_is_too_small() {
    let dir = scratch("reference_size");
    let capture = capture();
    for (width, height) in [(1, 1), (7, 240), (320, 7)] {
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
            &[&format!("reference is only {size}")],
        );
    }
}

/// All four corners equal, and four on one line.
#[test]
fn degenerate_corners() {
    let (capture, reference) = (capture(), reference());
    for corners in ["5,5,5,5,5,5,5,5", "0,0,10,0,20,0,30,0"] {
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
