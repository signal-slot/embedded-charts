//! Real camera data: reproduce the M5Stack calibration of 2026-12-13 on
//! that day's still from the rough corners of `../fixtures/README.md`. The
//! fixture files are only read.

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

/// Rough full-resolution corners from fixtures/README.md.
const ROUGH: [Pt; 4] = [
    [896.0, 226.0],
    [1052.0, 210.0],
    [1063.0, 328.0],
    [907.0, 343.0],
];

/// The M5Stack corners (TL TR BR BL) that belong to the committed
/// 2026-12-13 still. Not read from `tailvision-02.toml`: its corners are
/// replaced whenever the camera or the board moves, the still is not.
const CORNERS_2026_12_13: [Pt; 4] = [
    [891.8, 222.0],
    [1045.0, 206.2],
    [1058.8, 321.5],
    [905.8, 339.0],
];

#[test]
fn reproduces_the_m5stack_calibration_from_rough_corners() {
    let capture = load("tailvision-02-2026-12-13-dark.jpg");
    assert_eq!((capture.width, capture.height), (2304, 1296));
    let target = Target::new(&load("old-frame-0fa795b.png"), &[]).unwrap();
    let r = refine(&capture.luma(), &target, &ROUGH).unwrap();
    let want = CORNERS_2026_12_13;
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
