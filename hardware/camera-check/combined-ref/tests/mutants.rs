//! Written against surviving cargo-mutants mutations.

use std::path::Path;
use std::process::Command;

/// `--help` and `-h` print the usage on standard output, exit 0 and do
/// nothing else, also after a complete set of options.
#[test]
fn help_prints_the_usage_and_writes_nothing() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("help");
    let _ = std::fs::remove_dir_all(&dir);
    camera_ref::render_all(&dir).unwrap();
    let out = dir.join("combined.png");
    let (i, o) = (dir.to_str().unwrap(), out.to_str().unwrap());
    for args in [
        &["--help"][..],
        &["-h"],
        &["--in", i, "--out", o, "--help"],
        &["--in", i, "--out", o, "-h"],
    ] {
        let got = Command::new(env!("CARGO_BIN_EXE_combined-ref"))
            .args(args)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&got.stdout);
        let stderr = String::from_utf8_lossy(&got.stderr);
        assert_eq!(got.status.code(), Some(0), "{args:?}: {stderr}");
        assert!(
            stdout.starts_with("usage: combined-ref --in <dir> --out <file.png>"),
            "{args:?}: {stdout}"
        );
        assert!(stdout.contains("--order line,bar,pie"), "{stdout}");
        assert!(stderr.is_empty(), "{args:?}: {stderr}");
        assert!(!out.exists(), "{args:?} wrote {}", out.display());
    }
}
