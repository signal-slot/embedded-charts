//! Bad input is refused with a message, a non-zero exit status and no output.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A directory with good `line.png`, `bar.png` and `pie.png`.
fn inputs(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    camera_ref::render_all(&dir).unwrap();
    dir
}

fn refused(args: &[&str], out: &Path, code: i32, message: &str) {
    let got = Command::new(env!("CARGO_BIN_EXE_combined-ref"))
        .args(args)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&got.stderr);
    assert_eq!(got.status.code(), Some(code), "{args:?}: {stderr}");
    assert!(stderr.contains(message), "{args:?}: {stderr}");
    assert!(!out.exists(), "{args:?} wrote {}", out.display());
}

fn write(path: &Path, w: u32, h: u32, color: png::ColorType) {
    let file = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(file, w, h);
    enc.set_color(color);
    enc.set_depth(png::BitDepth::Eight);
    let data = vec![0; (w * h) as usize * color.samples()];
    enc.write_header().unwrap().write_image_data(&data).unwrap();
}

#[test]
fn refuses_missing_and_unusable_pictures() {
    let dir = inputs("bad-files");
    let out = dir.join("combined.png");
    let args = [
        "--in",
        dir.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
    ];
    for name in ["line.png", "bar.png", "pie.png"] {
        let path = dir.join(name);
        let good = std::fs::read(&path).unwrap();
        let fail = |message: &str| {
            refused(&args, &out, 1, name);
            refused(&args, &out, 1, message);
        };
        std::fs::remove_file(&path).unwrap();
        fail("No such file");
        for (w, h) in [(319, 240), (320, 241), (240, 320)] {
            write(&path, w, h, png::ColorType::Rgb);
            fail(&format!("is {w}x{h}, expected 320x240"));
        }
        write(&path, 320, 240, png::ColorType::Rgba);
        fail("expected 8-bit RGB");
        std::fs::write(&path, &good[..good.len() / 2]).unwrap();
        fail(name);
        std::fs::write(&path, b"not a picture").unwrap();
        fail(name);
        std::fs::write(&path, good).unwrap();
    }
}

#[test]
fn refuses_bad_arguments() {
    let dir = inputs("bad-args");
    let out = dir.join("combined.png");
    let (i, o) = (dir.to_str().unwrap(), out.to_str().unwrap());
    let base = ["--in", i, "--out", o];
    let with = |extra: &[&'static str], message: &str| {
        let mut args = base.to_vec();
        args.extend_from_slice(extra);
        refused(&args, &out, 2, message);
    };
    with(&["--frobnicate"], "unknown option '--frobnicate'");
    with(&["extra"], "unknown option 'extra'");
    with(&["--in", "x"], "--in given twice");
    with(&["--order"], "--order needs a value");
    for order in [
        "",
        "line",
        "line,bar",
        "line,bar,bar",
        "line,bar,pie,line",
        "line,bar,donut",
    ] {
        with(&["--order", order], "once each");
    }
    refused(&["--out", o], &out, 2, "--in is missing");
    refused(&["--in", i], &out, 2, "--out is missing");
    refused(&["--in", "--out", o], &out, 2, "--in needs a value");
}
