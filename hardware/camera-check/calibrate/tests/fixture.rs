//! Real camera data: reproduce the M5Stack calibration in
//! `../fixtures/tailvision-02.toml` from the rough corners of
//! `../fixtures/README.md`. The fixture files are only read.

use std::path::{Path, PathBuf};

use camera_calibrate::{refine, Target};
use camera_compare::homography::Pt;
use camera_compare::img::Image;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures")
}

fn load(name: &str) -> Image {
    Image::load(&fixtures().join(name)).unwrap()
}

/// The M5Stack's `corners = [...]` line of the calibration file: the
/// top-level key, or the one under a `[...m5stack...]` section if the file
/// is split into per-screen sections. Other screens' sections are skipped.
fn calibrated_corners() -> [Pt; 4] {
    let text = std::fs::read_to_string(fixtures().join("tailvision-02.toml")).unwrap();
    let mut m5stack = true;
    for line in text.lines() {
        let line = line.split('#').next().unwrap().trim();
        if line.starts_with('[') && !line.contains('=') {
            m5stack = line.contains("m5stack");
            continue;
        }
        if !m5stack {
            continue;
        }
        let Some(rest) = line.strip_prefix("corners") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        let inner = rest.trim().trim_start_matches('[').trim_end_matches(']');
        let v: Vec<f64> = inner
            .split(',')
            .map(|t| t.trim().parse().unwrap())
            .collect();
        assert_eq!(v.len(), 8, "{line}");
        return [[v[0], v[1]], [v[2], v[3]], [v[4], v[5]], [v[6], v[7]]];
    }
    panic!("no corners line in tailvision-02.toml");
}

/// Rough full-resolution corners from fixtures/README.md.
const ROUGH: [Pt; 4] = [
    [896.0, 226.0],
    [1052.0, 210.0],
    [1063.0, 328.0],
    [907.0, 343.0],
];

#[test]
fn reproduces_the_m5stack_calibration_from_rough_corners() {
    let capture = load("tailvision-02-2026-12-13-dark.jpg");
    assert_eq!((capture.width, capture.height), (2304, 1296));
    let target = Target::new(&load("old-frame-0fa795b.png"), &[]).unwrap();
    let r = refine(&capture.luma(), &target, &ROUGH).unwrap();
    let want = calibrated_corners();
    println!(
        "start {:.4} end {:.4} moves {} evaluations {}",
        r.start, r.end, r.moves, r.evaluations
    );
    println!("got  {:?}\nwant {:?}", r.corners, want);
    assert!(r.end > 0.8, "end correlation {:.4}", r.end);
    assert!(r.end > r.start, "{:.4} -> {:.4}", r.start, r.end);
    for (g, w) in r.corners.iter().zip(&want) {
        let d = ((g[0] - w[0]).powi(2) + (g[1] - w[1]).powi(2)).sqrt();
        assert!(d <= 1.5, "corner {g:?} is {d:.2} px from calibrated {w:?}");
    }
}
