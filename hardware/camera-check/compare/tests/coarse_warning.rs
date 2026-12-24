//! The command warns on stderr, in one line, when it uses coarse corners.
//!
//! A panel whose corners are cut off by a diagonal makes the coarse corners
//! sit where the cuts start. A cut of 7 pixels is out of the refinement's
//! reach at this size, so the refinement is dropped; without cuts it succeeds.

use std::path::{Path, PathBuf};
use std::process::Command;

use camera_compare::img::Image;

const WARNING: &str = "camera-compare: warning: the corners are coarse (their refinement failed); \
                       do not save them as a calibration; \
                       --calibration or --corners gives a reliable result\n";

/// A 160x120 panel at (60, 50) on a dark 320x240 frame, each corner cut off.
fn capture(cut: usize) -> Image {
    let mut img = Image::new(320, 240);
    for y in 0..240 {
        for x in 0..320 {
            let lit = (60..220).contains(&x)
                && (50..170).contains(&y)
                && (x - 60).min(219 - x) + (y - 50).min(169 - y) >= cut;
            img.set(x, y, [if lit { 0.45 } else { 0.05 }; 3]);
        }
    }
    img
}

/// A directory of input files, removed at the end of the test.
struct Files(PathBuf);

impl Files {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcmp-coarse-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Files(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn text(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// Runs the program on a picture with `cut` corners: status, stdout, stderr.
fn run(f: &Files, cut: usize, extra: &[&str]) -> (Option<i32>, String, String) {
    let (cap, reference) = (f.path("cap.png"), f.path("ref.png"));
    capture(cut).save(&cap).unwrap();
    Image::new(320, 240).save(&reference).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_camera-compare"))
        .args(["--capture", text(&cap), "--reference", text(&reference)])
        .args(extra)
        .output()
        .unwrap();
    let string = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (out.status.code(), string(out.stdout), string(out.stderr))
}

#[test]
fn coarse_corners_are_warned_about_on_stderr_only() {
    let f = Files::new("coarse");
    let (code, out, err) = run(&f, 7, &[]);
    assert_eq!(err, WARNING);
    // Status and stdout are those of a detecting run without the warning:
    // the coarse corners and the verdict.
    assert_eq!(code, Some(1));
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert_eq!(
        lines[0],
        "corners = [67.0, 50.0, 213.0, 50.0, 220.0, 163.0, 60.0, 163.0]"
    );
    assert!(lines[1].starts_with("CAMCHECK "), "{out}");
    assert!(lines[1].contains(" screen=found "), "{out}");
}

#[test]
fn coarse_corners_from_a_search_only_calibration_are_warned_about() {
    let f = Files::new("search");
    let cal = f.path("cal.toml");
    std::fs::write(&cal, "search = [0, 0, 320, 240]\n").unwrap();
    let (_, out, err) = run(&f, 7, &["--calibration", text(&cal)]);
    assert!(out.contains(" screen=found "), "{out}");
    assert_eq!(err, WARNING);
}

#[test]
fn refined_corners_are_not_warned_about() {
    let f = Files::new("refined");
    let (_, out, err) = run(&f, 0, &[]);
    assert!(out.contains(" screen=found "), "{out}");
    assert_eq!(err, "");
}

#[test]
fn given_corners_are_not_warned_about() {
    let f = Files::new("given");
    let corners = "67,50,213,50,220,163,60,163";
    let cal = f.path("cal.toml");
    std::fs::write(&cal, format!("corners = [{corners}]\n")).unwrap();
    for extra in [["--corners", corners], ["--calibration", text(&cal)]] {
        let (_, out, err) = run(&f, 7, &extra);
        assert!(out.contains(" screen=given "), "{out}");
        assert_eq!(err, "", "{extra:?}");
    }
}
