//! The binary's output, pinned. The M5Stack output (no `--screen`, or
//! `--screen m5stack-core-basic`) must stay byte-identical: the stdout text and
//! every PNG file's bytes. The pie pins were updated when the chart's centre
//! pixel got a slice colour.
use std::path::{Path, PathBuf};
use std::process::Command;

fn out_dir(tag: &str) -> PathBuf {
    let base = std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")));
    base.join(format!("camera-ref-cli-{}-{}", tag, std::process::id()))
}

fn fnv(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5u32, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// Runs the binary in `dir`'s parent with `--out <dir name>` so the printed
/// paths do not depend on the machine.
fn run(dir: &Path, extra: &[&str]) -> (i32, String, String) {
    let _ = std::fs::remove_dir_all(dir);
    let parent = dir.parent().unwrap();
    std::fs::create_dir_all(parent).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_camera-ref"))
        .current_dir(parent)
        .args(extra)
        .arg("--out")
        .arg(dir.file_name().unwrap())
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8(o.stdout).unwrap(),
        String::from_utf8(o.stderr).unwrap(),
    )
}

/// `(file name, fnv of the file's bytes)`, sorted by name.
fn files(dir: &Path) -> Vec<(String, u32)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            let b = std::fs::read(e.path()).unwrap();
            (e.file_name().into_string().unwrap(), fnv(&b))
        })
        .collect();
    v.sort();
    v
}

/// What `camera-ref --out m5` prints. All but `line`, `bar` and `pie` are as
/// before `--screen` was added; `line` and `bar` changed when they began to be
/// drawn by chart-bench (see `tests/render.rs`), `pie` with its centre pixel.
fn m5_stdout(d: &str) -> String {
    [
        ("boot", "00000000"),
        ("line", "8915f7c0"),
        ("bar", "5ac5d1c5"),
        ("pie", "69785164"),
        ("k_sqrt", "e9b91b4a"),
        ("k_sin", "4aed209c"),
        ("k_cos", "ce4a18ae"),
        ("k_line", "5ee293b4"),
        ("k_rect", "f0f84697"),
    ]
    .iter()
    .map(|(n, h)| format!("REF scn={n} fnv={h} file={d}/{n}.png\n"))
    .collect()
}

/// PNG bytes written by `camera-ref --out m5`. `line.png`, `bar.png` and
/// `pie.png` are newer than the rest: line and bar are chart-bench's charts now,
/// with 16 px bars and line data that no longer wraps in `u8` from point 37,
/// and the pie's centre pixel has a slice colour.
const M5_FILES: [(&str, u32); 9] = [
    ("bar.png", 0xb595_b553),
    ("boot.png", 0x47b8_e6f0),
    ("k_cos.png", 0x3d1e_ccd1),
    ("k_line.png", 0xd338_6c57),
    ("k_rect.png", 0x58cf_1a7e),
    ("k_sin.png", 0x66d6_67cd),
    ("k_sqrt.png", 0xdcb2_7a25),
    ("line.png", 0x45a7_2bf7),
    ("pie.png", 0xdfa5_97c5),
];

fn check_m5(tag: &str, extra: &[&str]) {
    let dir = out_dir(tag);
    let (code, out, err) = run(&dir, extra);
    assert_eq!(code, 0, "{err}");
    let d = dir.file_name().unwrap().to_str().unwrap();
    assert_eq!(out, m5_stdout(d));
    assert_eq!(err, "");
    let got = files(&dir);
    let want: Vec<_> = M5_FILES.iter().map(|(n, h)| (n.to_string(), *h)).collect();
    assert_eq!(got, want, "{got:#x?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn m5stack_output_is_unchanged() {
    check_m5("default", &[]);
}

#[test]
fn m5stack_screen_name_gives_the_default_output() {
    check_m5("m5", &["--screen", "m5stack-core-basic"]);
}

#[test]
fn unknown_screen_is_a_usage_error() {
    let dir = out_dir("bad");
    let (code, out, err) = run(&dir, &["--screen", "nope"]);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert!(err.starts_with("usage:"), "{err}");
    assert!(!dir.exists());
}

#[test]
fn frdm_screen_prints_four_ref_lines() {
    let dir = out_dir("frdm");
    let (code, out, err) = run(&dir, &["--screen", "frdm-mcxa153"]);
    assert_eq!(code, 0, "{err}");
    let d = dir.file_name().unwrap().to_str().unwrap();
    assert_eq!(
        out,
        format!(
            "REF scn=boot fnv=ecc8a122 file={d}/boot.png\n\
             REF scn=line fnv=874a2b61 fb=0072c9ca lit=371 file={d}/line.png\n\
             REF scn=bar fnv=9668ce09 fb=e7dd3be0 lit=2244 file={d}/bar.png\n\
             REF scn=pie fnv=5aa5e979 fb=0a974213 lit=1522 file={d}/pie.png\n"
        )
    );
    let names: Vec<_> = files(&dir).into_iter().map(|f| f.0).collect();
    assert_eq!(names, ["bar.png", "boot.png", "line.png", "pie.png"]);
    let _ = std::fs::remove_dir_all(&dir);
}
