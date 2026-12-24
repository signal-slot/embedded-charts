//! Real camera data: the committed tailvision-02 stills in
//! `../fixtures/`, straightened with that day's calibration.
//!
//! On 2026-12-13 the panel showed the old static three-chart frame of commit
//! `0fa795b`, not a scenario of the current firmware, so the frame that
//! must PASS is `old-frame-0fa795b.png` (see ../fixtures/README.md).

use std::path::{Path, PathBuf};

use camera_compare::compare::Params;
use camera_compare::homography::Pt;
use camera_compare::img::Image;
use camera_compare::{check, Verdict, PANEL_HEIGHT, PANEL_WIDTH};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures")
}

fn load(name: &str) -> Image {
    Image::load(&fixtures().join(name)).unwrap()
}

/// The M5Stack corners (TL TR BR BL) that belong to the committed
/// 2026-12-13 still. Not read from `tailvision-02.toml`: its corners are
/// replaced whenever the camera or the board moves, the still is not.
const CORNERS_2026_12_13: [Pt; 4] = [
    [891.8, 222.0],
    [1045.0, 206.2],
    [1058.8, 321.5],
    [905.8, 339.0],
];

/// The board's status strip (top 16 rows) is left out, as on the board.
fn params() -> Params {
    Params {
        ignore: vec![[0, 0, 320, 16]],
        ..Params::default()
    }
}

fn run(capture: &Image, reference: &Image, corners: [Pt; 4]) -> Verdict {
    let v = check(capture, reference, Some(corners), &params()).unwrap();
    println!("{}", v.line("capture", "reference"));
    v
}

#[test]
fn calibrated_still_straightens_and_matches_the_frame_on_the_panel() {
    let capture = load("tailvision-02-2026-12-13-dark.jpg");
    assert_eq!((capture.width, capture.height), (2304, 1296));
    let corners = CORNERS_2026_12_13;
    let old = load("old-frame-0fa795b.png");

    let v = run(&capture, &old, corners);
    let line = v.line("capture", "reference");
    assert!(line.contains("screen=given"), "{line}");
    let Verdict::Compared {
        warped, outcome, ..
    } = &v
    else {
        panic!("screen not given: {line}");
    };
    assert_eq!((warped.width, warped.height), (PANEL_WIDTH, PANEL_HEIGHT));
    // The panel really shows this frame.
    assert!(v.pass(), "{line}");
    assert_eq!(outcome.present, outcome.regions);

    // A black panel (the boot frame below its strip) is not what it shows.
    let black = Image::new(PANEL_WIDTH, PANEL_HEIGHT);
    assert!(!run(&capture, &black, corners).pass());

    // Nor is the frame with its pie chart removed.
    let mut no_pie = old.clone();
    for y in 120..240 {
        for x in 160..320 {
            no_pie.set(x, y, [0.0; 3]);
        }
    }
    assert!(!run(&capture, &no_pie, corners).pass());
}

#[test]
fn daylight_fixture_matches_with_its_own_corners() {
    // tailvision-02.toml's `daylight_fixture_corners`, for the 1152x648
    // downscaled daylight still.
    let capture = load("tailvision-02-2026-12-13.jpg");
    let corners = [
        [448.0, 113.0],
        [524.8, 105.5],
        [530.8, 163.0],
        [454.5, 171.2],
    ];
    let v = run(&capture, &load("old-frame-0fa795b.png"), corners);
    assert!(v.pass(), "{}", v.line("capture", "reference"));
}
