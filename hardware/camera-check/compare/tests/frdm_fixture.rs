//! The FRDM-MCXA153 shield still, `../fixtures/frdm-mcxa153-shield-*.jpg`.
//!
//! The shield was dark (nothing drawn) when it was filmed, so there is NO
//! calibration yet: `[frdm-mcxa153]` of `tailvision-02.toml` holds only
//! `rough_corners` (camera order, good to about +-20 px). This test pins what
//! is known: the rough corners straighten into a 320x240 view of the dark
//! glass area, that view cannot match a chart reference, and compare's
//! `--screen frdm-mcxa153` refuses the file because it has no `corners`.
//!
//! WHEN A PERSON ADDS CALIBRATED `corners` to `[frdm-mcxa153]` (after
//! flashing the board and capturing known content), this test MUST change:
//! the "no corners" assertion at the end will fail, and the dark-panel
//! statistics no longer describe the calibrated area. Replace them with a
//! real PASS test against the known content.

use std::path::{Path, PathBuf};

use camera_compare::compare::Params;
use camera_compare::homography::Pt;
use camera_compare::img::{luma, Image};
use camera_compare::{
    check, parse_args, parse_calibration_screen, run, Command, Verdict, PANEL_HEIGHT, PANEL_WIDTH,
};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures")
}

const STILL: &str = "frdm-mcxa153-shield-2026-12-14.jpg";

/// `rough_corners` of `[frdm-mcxa153]`, parsed here on purpose: the library
/// reads only `corners`.
fn rough_corners() -> [Pt; 4] {
    let text = std::fs::read_to_string(fixtures().join("tailvision-02.toml")).unwrap();
    let mut in_section = false;
    for line in text.lines() {
        let line = line.split('#').next().unwrap().trim();
        if let Some(h) = line.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            in_section = h.trim() == "frdm-mcxa153";
            continue;
        }
        let Some(rest) = line.strip_prefix("rough_corners") else {
            continue;
        };
        if !in_section {
            continue;
        }
        let inner = rest
            .trim_start()
            .strip_prefix('=')
            .unwrap()
            .trim()
            .strip_prefix('[')
            .unwrap()
            .strip_suffix(']')
            .unwrap();
        let v: Vec<f64> = inner
            .split(',')
            .map(|t| t.trim().parse().unwrap())
            .collect();
        assert_eq!(v.len(), 8);
        return [[v[0], v[1]], [v[2], v[3]], [v[4], v[5]], [v[6], v[7]]];
    }
    panic!("no rough_corners in [frdm-mcxa153]");
}

fn params() -> Params {
    Params::default()
}

fn run_check(reference: &Image) -> Verdict {
    let capture = Image::load(&fixtures().join(STILL)).unwrap();
    assert_eq!((capture.width, capture.height), (2304, 1296));
    let v = check(&capture, reference, Some(rough_corners()), &params()).unwrap();
    println!("{}", v.line("shield", "reference"));
    v
}

fn stats(img: &Image) -> (f32, f32) {
    let l: Vec<f32> = img.pixels.iter().map(|p| luma(*p)).collect();
    let n = l.len() as f32;
    let mean = l.iter().sum::<f32>() / n;
    let sd = (l.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n).sqrt();
    (mean, sd)
}

fn warped_of(v: &Verdict) -> &Image {
    match v {
        Verdict::Compared { warped, .. } => warped,
        Verdict::NotFound(w) => panic!("screen not found: {w}"),
    }
}

/// A chart-like reference: dark background, bright bars and a light block.
fn chart_reference() -> Image {
    let mut r = Image::filled(PANEL_WIDTH, PANEL_HEIGHT, [0.0, 0.0, 0.0]);
    for (i, h) in [60, 100, 140, 90, 120, 160].iter().enumerate() {
        for y in (200 - h)..200 {
            for x in (20 + i * 45)..(50 + i * 45) {
                r.set(x, y, [0.0, 0.75, 1.0]);
            }
        }
    }
    for y in 20..60 {
        for x in 20..300 {
            r.set(x, y, [1.0, 0.65, 0.0]);
        }
    }
    r
}

#[test]
fn rough_corners_straighten_into_a_320x240_view() {
    let v = run_check(&Image::new(PANEL_WIDTH, PANEL_HEIGHT));
    let w = warped_of(&v);
    assert_eq!((w.width, w.height), (PANEL_WIDTH, PANEL_HEIGHT));
    assert!(v.line("a", "b").contains("screen=given"));
}

#[test]
fn panel_area_statistics() {
    let v = run_check(&Image::new(PANEL_WIDTH, PANEL_HEIGHT));
    let (mean, sd) = stats(warped_of(&v));
    println!("warped mean luma {mean:.4} sd {sd:.4}");
    // Measured 0.182 / 0.080 on 2026-12-14 (margin about 40 %). The area is
    // uniform-ish (low spread) but NOT black: the fixture README calls the
    // glass "dark", CAMERA.md "lit, blank, light grey"; the mean luma of
    // about 0.18 is in between, and the spread may include bezel or edge
    // pixels of the +-20 px rough corners.
    assert!((0.10..0.26).contains(&mean), "mean luma {mean}");
    assert!((0.03..0.13).contains(&sd), "luma spread {sd}");
}

#[test]
fn a_blank_panel_cannot_pass_a_chart_reference() {
    let chart = run_check(&chart_reference());
    assert!(!chart.pass(), "{}", chart.line("shield", "chart"));
    // The old M5Stack three-chart frame is a chart reference too.
    let old = Image::load(&fixtures().join("old-frame-0fa795b.png")).unwrap();
    let v = run_check(&old);
    assert!(!v.pass(), "{}", v.line("shield", "old-frame"));
    // An all-black reference has no regions to find, so it cannot PASS
    // either: the verdict is FAIL with 0/0 regions present.
    let v = run_check(&Image::new(PANEL_WIDTH, PANEL_HEIGHT));
    assert!(!v.pass());
    let Verdict::Compared { outcome, .. } = &v else {
        panic!("screen not given");
    };
    assert_eq!((outcome.present, outcome.regions), (0, 0));
}

#[test]
fn calibration_screen_has_no_corners_yet() {
    let text = std::fs::read_to_string(fixtures().join("tailvision-02.toml")).unwrap();
    let e = parse_calibration_screen(&text, Some("frdm-mcxa153")).unwrap_err();
    assert!(e.contains("has no `corners"), "{e}");
    assert!(e.contains("rough_corners` is not read"), "{e}");

    // Through the CLI path (cwd of cargo test is the crate directory).
    let args = [
        "--capture",
        &format!("../fixtures/{STILL}"),
        "--reference",
        "../fixtures/old-frame-0fa795b.png",
        "--calibration",
        "../fixtures/tailvision-02.toml",
        "--screen",
        "frdm-mcxa153",
    ]
    .map(String::from);
    let Command::Run(a) = parse_args(args).unwrap() else {
        panic!("not a run");
    };
    let e = run(&a).unwrap_err();
    assert!(e.contains("section [frdm-mcxa153] has no `corners"), "{e}");
    assert!(e.contains("rough_corners` is not read"), "{e}");

    // The default screen's calibration is untouched.
    assert!(parse_calibration_screen(&text, None).is_ok());
}
