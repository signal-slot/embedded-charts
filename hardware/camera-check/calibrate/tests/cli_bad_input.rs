//! `camera-calibrate` as a process, fed unusable input: every run here must
//! end with status 2 and a message that names the problem, without a panic.
//! Each bad picture goes through every mode that reads it: rough corners, the
//! boot pattern, and the boot pattern with a reference. The bad files are made
//! at run time below `CARGO_TARGET_TMPDIR`; the fixtures are only read.
//!
//! No run may print a `corners = [...]` line. None may print a `corners=[...]`
//! line either, except that an output file that cannot be written leaves the
//! `boot corners=[...]` and `start correlation=` lines printed before the save.
//!
//! Not run, because the tool exits 0 for it: an all-black capture, which has
//! nothing to correlate.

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

/// A lit square of each colour in the corners of the panel whose top-left
/// corner is at `(left, top)` in a black `width` x `height` picture.
fn boot_picture(dir: &Path, name: &str, width: usize, height: usize) -> PathBuf {
    let (left, top) = ((width - 320) / 2, (height - 240) / 2);
    let mut img = Image::new(width, height);
    for (x0, y0, colour) in [
        (0, 0, [1.0, 0.0, 0.0]),
        (308, 0, [0.0, 1.0, 0.0]),
        (308, 228, [0.0, 0.0, 1.0]),
        (0, 228, [1.0, 1.0, 0.0]),
    ] {
        for y in y0..y0 + 12 {
            for x in x0..x0 + 12 {
                img.set(left + x, top + y, colour);
            }
        }
    }
    let path = dir.join(name);
    img.save(&path).unwrap();
    path
}

/// Run the tool: status 2, a first line on stderr that contains every one of
/// `names`, and no panic. Returns stdout.
fn refused(args: &[&str], names: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr);
    let context = format!("{args:?}\nstdout: {stdout}\nstderr: {stderr}");
    assert_eq!(out.status.code(), Some(2), "{context}");
    let message = stderr.lines().next().unwrap_or("");
    for name in names {
        assert!(message.contains(name), "no `{name}` in message: {context}");
    }
    assert!(!stderr.contains("panicked"), "{context}");
    stdout
}

/// [`refused`], and no corners of any kind on stdout.
fn error(args: &[&str], names: &[&str]) {
    let stdout = refused(args, names);
    assert!(!stdout.contains("corners ="), "{args:?}: {stdout}");
    assert!(!stdout.contains("corners=["), "{args:?}: {stdout}");
}

/// `bad` as the capture, in all three modes.
fn refused_as_capture(dir: &Path, bad: &Path, reason: &str) {
    let boot = boot_picture(dir, "boot-reference.png", 320, 240);
    let (bad, reference) = (text(bad), reference());
    let names = [bad, reason];
    error(
        &[
            "--capture",
            bad,
            "--reference",
            text(&reference),
            "--corners",
            CORNERS,
        ],
        &names,
    );
    error(&["--boot-pattern", "--capture", bad], &names);
    error(
        &[
            "--boot-pattern",
            "--capture",
            bad,
            "--reference",
            text(&boot),
        ],
        &names,
    );
}

/// `bad` as the reference, in both modes that take one, with `extra`
/// arguments.
fn refused_as_reference(dir: &Path, bad: &Path, extra: &[&str], names: &[&str]) {
    let (capture, boot) = (capture(), boot_picture(dir, "boot-capture.png", 400, 320));
    let bad = text(bad);
    let mut args = vec![
        "--capture",
        text(&capture),
        "--reference",
        bad,
        "--corners",
        CORNERS,
    ];
    args.extend(extra);
    error(&args, names);
    let mut args = vec![
        "--boot-pattern",
        "--capture",
        text(&boot),
        "--reference",
        bad,
    ];
    args.extend(extra);
    error(&args, names);
}

fn unreadable_as_either_picture(dir: &Path, bad: &Path, reason: &str) {
    refused_as_capture(dir, bad, reason);
    refused_as_reference(dir, bad, &[], &[text(bad), reason]);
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
fn a_one_pixel_capture_has_no_boot_pattern() {
    let dir = scratch("one_pixel_capture");
    let one = picture(&dir, "one.png", 1, 1);
    let boot = boot_picture(&dir, "boot-reference.png", 320, 240);
    let names = ["found 0 of the 4 corner squares"];
    error(&["--boot-pattern", "--capture", text(&one)], &names);
    error(
        &[
            "--boot-pattern",
            "--capture",
            text(&one),
            "--reference",
            text(&boot),
        ],
        &names,
    );
}

/// The tool takes a reference of any size from 8x8 up.
#[test]
fn a_reference_that_is_too_small() {
    let dir = scratch("reference_size");
    for (width, height) in [(1, 1), (7, 240), (320, 7)] {
        let size = format!("{width}x{height}");
        let bad = picture(&dir, &format!("{size}.png"), width, height);
        refused_as_reference(&dir, &bad, &[], &[&format!("reference is only {size}")]);
    }
}

#[test]
fn a_reference_of_one_colour() {
    let dir = scratch("flat_reference");
    let flat = picture(&dir, "flat.png", 320, 240);
    refused_as_reference(&dir, &flat, &[], &["reference is flat"]);
}

#[test]
fn a_reference_ignored_as_a_whole() {
    let dir = scratch("ignored_reference");
    let boot = boot_picture(&dir, "reference.png", 320, 240);
    refused_as_reference(
        &dir,
        &boot,
        &["--ignore", "0,0,320,240"],
        &["--ignore leaves no reference pixel"],
    );
}

#[test]
fn an_output_path_in_a_directory_that_does_not_exist() {
    let dir = scratch("output");
    let out = dir.join("nowhere").join("out.png");
    let (capture, reference) = (capture(), reference());
    let still = boot_picture(&dir, "boot-capture.png", 400, 320);
    let boot = boot_picture(&dir, "boot-reference.png", 320, 240);
    let modes: [&[&str]; 3] = [
        &[
            "--capture",
            text(&capture),
            "--reference",
            text(&reference),
            "--corners",
            CORNERS,
        ],
        &["--boot-pattern", "--capture", text(&still)],
        &[
            "--boot-pattern",
            "--capture",
            text(&still),
            "--reference",
            text(&boot),
        ],
    ];
    for mode in modes {
        let args = [mode, &["--save-warped", text(&out)]].concat();
        let stdout = refused(&args, &[text(&out), "(os error "]);
        assert!(!stdout.contains("corners ="), "{args:?}: {stdout}");
        assert!(!out.exists());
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

/// Rough corners that cannot be a screen in the capture.
fn corners_refused(capture: &Path, corners: &str, reason: &str) {
    let reference = reference();
    error(
        &[
            "--capture",
            text(capture),
            "--reference",
            text(&reference),
            "--corners",
            corners,
        ],
        &[reason],
    );
}

#[test]
fn corners_outside_the_capture() {
    for corners in [
        "5000,5000,5320,5000,5320,5240,5000,5240",
        "-1,226,1052,210,1063,328,907,343",
        "896,226,1052,210,1063,1297,907,343",
    ] {
        corners_refused(&capture(), corners, "outside the 2304x1296 picture");
    }
    let dir = scratch("one_pixel_corners");
    let one = picture(&dir, "one.png", 1, 1);
    corners_refused(&one, CORNERS, "outside the 1x1 picture");
}

#[test]
fn crossed_corners() {
    corners_refused(
        &capture(),
        "896,226,1063,328,1052,210,907,343",
        "not convex",
    );
}
