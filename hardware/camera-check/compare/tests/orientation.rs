//! The command warns on stderr when a picture fits the mirrored, turned or
//! flipped reference better than the reference itself. The warning changes
//! neither stdout nor the exit status.
//!
//! The chart pictures are drawn here after the layout of the FRDM shield's
//! screens; the M5Stack's three charts are the stored `old-frame-0fa795b.png`.

use std::path::{Path, PathBuf};
use std::process::Command;

use camera_compare::compare::{compare, Params};
use camera_compare::homography::Pt;
use camera_compare::img::Image;
use camera_compare::orientation::warning;
use camera_compare::{check, parse_calibration, Verdict};

const SKY: [f32; 3] = [0.0, 0.749, 1.0];
const WHITE: [f32; 3] = [1.0; 3];

const MIRRORED: &str = "mirrored left to right";
const TURNED: &str = "turned by 180 degrees";
const FLIPPED: &str = "flipped top to bottom";

fn text(name: &str) -> String {
    format!(
        "the picture fits the reference {name} better than the reference itself; \
         the verdict cannot be trusted for this picture"
    )
}

fn fill(img: &mut Image, x: usize, y: usize, w: usize, h: usize, c: [f32; 3]) {
    for yy in y..y + h {
        for xx in x..x + w {
            img.set(xx, yy, c);
        }
    }
}

/// A black 320x240 frame with something like the label in the status strip.
fn strip() -> Image {
    let mut img = Image::new(320, 240);
    for k in 0..24 {
        fill(&mut img, 4 + 6 * k, 3, 4, 1 + k % 7, WHITE);
    }
    img
}

/// The shield's line chart as `camera-check/render` draws it: from x = 52 on,
/// the top and height of each 2 pixel wide column.
fn line() -> Image {
    const COLUMNS: [(usize, usize); 108] = [
        (168, 4),
        (162, 6),
        (156, 6),
        (150, 6),
        (144, 6),
        (138, 6),
        (132, 6),
        (128, 4),
        (122, 6),
        (118, 4),
        (114, 8),
        (122, 14),
        (136, 12),
        (148, 8),
        (148, 4),
        (142, 6),
        (138, 4),
        (132, 6),
        (126, 6),
        (120, 6),
        (116, 6),
        (122, 10),
        (132, 8),
        (140, 10),
        (150, 6),
        (146, 6),
        (140, 6),
        (134, 6),
        (130, 4),
        (124, 6),
        (120, 4),
        (116, 8),
        (124, 14),
        (138, 12),
        (150, 8),
        (146, 8),
        (140, 6),
        (134, 6),
        (130, 4),
        (126, 4),
        (122, 4),
        (116, 6),
        (108, 8),
        (102, 6),
        (98, 6),
        (104, 10),
        (114, 10),
        (124, 10),
        (134, 6),
        (130, 6),
        (124, 6),
        (118, 6),
        (114, 4),
        (108, 6),
        (104, 4),
        (100, 8),
        (108, 14),
        (122, 12),
        (134, 8),
        (134, 4),
        (128, 6),
        (124, 4),
        (118, 6),
        (112, 6),
        (106, 6),
        (102, 6),
        (108, 10),
        (118, 8),
        (126, 10),
        (136, 6),
        (132, 6),
        (126, 6),
        (120, 6),
        (112, 8),
        (106, 6),
        (102, 6),
        (108, 10),
        (118, 10),
        (128, 10),
        (138, 6),
        (132, 8),
        (126, 6),
        (120, 6),
        (116, 4),
        (112, 4),
        (108, 4),
        (102, 6),
        (94, 8),
        (88, 6),
        (84, 6),
        (90, 10),
        (100, 10),
        (110, 10),
        (120, 6),
        (116, 6),
        (110, 6),
        (104, 6),
        (100, 4),
        (94, 6),
        (90, 4),
        (86, 8),
        (94, 14),
        (108, 12),
        (120, 8),
        (120, 4),
        (114, 6),
        (110, 4),
        (106, 4),
    ];
    let mut img = strip();
    for (i, (top, height)) in COLUMNS.into_iter().enumerate() {
        fill(&mut img, 52 + 2 * i, top, 2, height, SKY);
    }
    img
}

fn bars() -> Image {
    let mut img = strip();
    for (i, h) in [44, 74, 30, 88, 58, 80].into_iter().enumerate() {
        fill(&mut img, 52 + 28 * i, 172 - h, 24, h, SKY);
    }
    img
}

/// Two wedges of a disc, a large one upper right and a small one lower left.
fn pie() -> Image {
    let mut img = strip();
    for y in 72..187 {
        for x in 103..220 {
            let (dx, dy) = (x as f32 - 160.0, y as f32 - 129.0);
            let a = dy.atan2(dx).to_degrees();
            if dx.hypot(dy) <= 57.0 && ((-107.0..35.0).contains(&a) || (90.0..163.0).contains(&a)) {
                img.set(x, y, SKY);
            }
        }
    }
    img
}

/// The shield's boot frame: a white border and four coloured corner squares.
fn boot() -> Image {
    let mut img = strip();
    fill(&mut img, 0, 0, 320, 2, WHITE);
    fill(&mut img, 0, 238, 320, 2, WHITE);
    fill(&mut img, 0, 0, 2, 240, WHITE);
    fill(&mut img, 318, 0, 2, 240, WHITE);
    fill(&mut img, 0, 0, 12, 12, [1.0, 0.0, 0.0]);
    fill(&mut img, 308, 0, 12, 12, [0.0, 1.0, 0.0]);
    fill(&mut img, 308, 228, 12, 12, [0.0, 0.0, 1.0]);
    fill(&mut img, 0, 228, 12, 12, [1.0, 1.0, 0.0]);
    img
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures")
}

fn load(name: &str) -> Image {
    Image::load(&fixtures().join(name)).unwrap()
}

fn charts() -> [(&'static str, Image); 4] {
    [
        ("line", line()),
        ("bar", bars()),
        ("pie", pie()),
        ("m5", load("old-frame-0fa795b.png")),
    ]
}

/// `img` mirrored, turned or flipped.
fn turn(img: &Image, how: &str) -> Image {
    let mut out = img.clone();
    for y in 0..240 {
        for x in 0..320 {
            let (sx, sy) = match how {
                MIRRORED => (319 - x, y),
                TURNED => (319 - x, 239 - y),
                FLIPPED => (x, 239 - y),
                _ => unreachable!(),
            };
            out.set(x, y, img.get(sx, sy));
        }
    }
    out
}

/// A 3x3 box blur, as a little defocus.
fn blur(img: &Image) -> Image {
    let mut out = img.clone();
    for y in 1..239 {
        for x in 1..319 {
            let mut sum = [0.0; 3];
            for (dx, dy) in (0..3).flat_map(|i| (0..3).map(move |j| (i, j))) {
                let p = img.get(x + dx - 1, y + dy - 1);
                for c in 0..3 {
                    sum[c] += p[c] / 9.0;
                }
            }
            out.set(x, y, sum);
        }
    }
    out
}

fn params(ignore: &[[usize; 4]]) -> Params {
    Params {
        ignore: ignore.to_vec(),
        ..Params::default()
    }
}

fn warn(picture: &Image, reference: &Image, ignore: &[[usize; 4]]) -> Option<String> {
    let p = params(ignore);
    warning(&compare(picture, reference, &p), reference, &p)
}

const STRIP: &[[usize; 4]] = &[[0, 0, 320, 16]];

#[test]
fn correct_pictures_do_not_warn() {
    for (name, r) in charts().into_iter().chain([("boot", boot())]) {
        for ignore in [STRIP, &[]] {
            assert_eq!(warn(&r, &r, ignore), None, "{name}");
            assert_eq!(warn(&blur(&r), &r, ignore), None, "{name} blurred");
        }
    }
}

#[test]
fn mirrored_turned_and_flipped_charts_warn() {
    for (name, r) in charts() {
        for how in [MIRRORED, TURNED, FLIPPED] {
            for picture in [turn(&r, how), blur(&turn(&r, how))] {
                assert_eq!(warn(&picture, &r, STRIP), Some(text(how)), "{name} {how}");
            }
        }
    }
}

#[test]
fn a_dark_picture_does_not_warn() {
    // Sensor noise, too faint to be stretched into a picture.
    let mut dark = Image::new(320, 240);
    for (i, p) in dark.pixels.iter_mut().enumerate() {
        *p = [(i * 7919 % 5) as f32 / 255.0; 3];
    }
    for (name, r) in charts() {
        assert_eq!(warn(&dark, &r, STRIP), None, "{name}");
        // Nothing lit outside the ignored area either.
        let mut only_ignored = dark.clone();
        fill(&mut only_ignored, 0, 0, 320, 16, WHITE);
        assert_eq!(warn(&only_ignored, &r, STRIP), None, "{name}");
    }
}

/// The mark is only in the ignored area, so it must not decide anything: not
/// where it is in the reference and not where mirroring takes it.
#[test]
fn ignored_areas_are_transformed_with_the_picture() {
    let mut r = Image::new(320, 240);
    fill(&mut r, 120, 80, 80, 80, SKY);
    fill(&mut r, 16, 96, 48, 48, WHITE);
    let mirrored = turn(&r, MIRRORED);
    assert_eq!(warn(&mirrored, &r, &[]), Some(text(MIRRORED)));
    assert_eq!(warn(&mirrored, &r, &[[0, 0, 80, 240]]), None);
}

/// Runs the program on `capture`, which is already straight: the given corners
/// are those of the whole picture. Returns status, stdout and stderr.
fn run(name: &str, capture: &Image, reference: &Image) -> (Option<i32>, String, String) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("orientation")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    capture.save(&dir.join("cap.png")).unwrap();
    reference.save(&dir.join("ref.png")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_camera-compare"))
        .current_dir(&dir)
        .args(["--capture", "cap.png", "--reference", "ref.png"])
        .args(["--corners", "0,0,320,0,320,240,0,240"])
        .args(["--ignore", "0,0,320,16"])
        .output()
        .unwrap();
    let string = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (out.status.code(), string(out.stdout), string(out.stderr))
}

fn camcheck(scores: &str) -> String {
    format!("CAMCHECK capture=cap.png reference=ref.png screen=given {scores}\n")
}

/// The case the warning is for: a mirrored shield line passes. Stdout and
/// status are literals taken from the program without the warning.
#[test]
fn a_mirrored_shield_line_passes_with_a_warning() {
    let r = line();
    let (code, out, err) = run("mirrored", &turn(&r, MIRRORED), &r);
    assert_eq!(
        out,
        camcheck("layout=0.764 colour=0.769 present=1/1 verdict=PASS")
    );
    assert_eq!(code, Some(0));
    assert_eq!(
        err,
        format!("camera-compare: warning: {}\n", text(MIRRORED))
    );
}

#[test]
fn the_command_is_silent_for_a_correct_picture() {
    let r = line();
    let (code, out, err) = run("correct", &r, &r);
    assert_eq!(
        out,
        camcheck("layout=1.000 colour=1.000 present=1/1 verdict=PASS")
    );
    assert_eq!((code, err.as_str()), (Some(0), ""));
}

#[test]
fn the_warning_leaves_a_failing_verdict_alone() {
    let r = bars();
    let (code, out, err) = run("bars", &turn(&r, TURNED), &r);
    assert_eq!(
        out,
        camcheck("layout=0.452 colour=0.504 present=1/1 verdict=FAIL")
    );
    assert_eq!(code, Some(1));
    assert_eq!(err, format!("camera-compare: warning: {}\n", text(TURNED)));
}

/// The warning for `still`, straightened by `corners`, against `reference`.
fn warn_still(still: &str, corners: [Pt; 4], reference: &Image) -> Option<String> {
    let p = params(STRIP);
    let v = check(&load(still), reference, Some(corners), &p).unwrap();
    let Verdict::Compared { outcome, .. } = v else {
        panic!("screen not given");
    };
    warning(&outcome, reference, &p)
}

fn calibration() -> [Pt; 4] {
    parse_calibration(&std::fs::read_to_string(fixtures().join("tailvision-02.toml")).unwrap())
        .unwrap()
}

/// The lit stills, each with the corners that fit it (see
/// `../fixtures/README.md`; the last are those of a fit on the M5Stack panel
/// in the shield still).
fn lit_stills() -> [(&'static str, [Pt; 4]); 3] {
    [
        ("tailvision-02-2026-12-13-dark.jpg", calibration()),
        (
            "tailvision-02-2026-12-13.jpg",
            [
                [448.0, 113.0],
                [524.8, 105.5],
                [530.8, 163.0],
                [454.5, 171.2],
            ],
        ),
        (
            "frdm-mcxa153-shield-2026-12-14.jpg",
            [
                [923.2, 412.5],
                [1068.0, 386.8],
                [1086.2, 491.8],
                [941.5, 518.5],
            ],
        ),
    ]
}

#[test]
fn a_lit_still_warns_only_when_mirrored_or_turned() {
    let r = load("old-frame-0fa795b.png");
    for (still, [tl, tr, br, bl]) in lit_stills() {
        assert_eq!(warn_still(still, [tl, tr, br, bl], &r), None, "{still}");
        for (how, corners) in [
            (MIRRORED, [tr, tl, bl, br]),
            (TURNED, [br, bl, tl, tr]),
            (FLIPPED, [bl, br, tr, tl]),
        ] {
            assert_eq!(
                warn_still(still, corners, &r),
                Some(text(how)),
                "{still} {how}"
            );
        }
    }
}

/// The panels of the 12-22 stills and the shield's glass on 12-14 were dark.
#[test]
fn the_dark_panels_of_the_stills_do_not_warn() {
    let mut rough: [Pt; 4] = [
        [992.0, 658.0],
        [1162.0, 748.0],
        [1005.0, 935.0],
        [850.0, 838.0],
    ];
    let mut panels = vec![
        ("tailvision-02-2026-12-22.jpg", calibration()),
        ("tailvision-02-2026-12-22-b.jpg", calibration()),
    ];
    // Which corner of the shield is its top left is not known.
    for _ in 0..4 {
        panels.push(("frdm-mcxa153-shield-2026-12-14.jpg", rough));
        rough.rotate_left(1);
    }
    for (still, corners) in panels {
        for (name, r) in charts().into_iter().chain([("boot", boot())]) {
            assert_eq!(warn_still(still, corners, &r), None, "{still} {name}");
        }
    }
}

#[test]
fn every_stored_still_is_covered() {
    let mut stills: Vec<String> = std::fs::read_dir(fixtures())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".jpg"))
        .collect();
    stills.sort();
    assert_eq!(
        stills,
        [
            "frdm-mcxa153-shield-2026-12-14.jpg",
            "tailvision-02-2026-12-13-dark.jpg",
            "tailvision-02-2026-12-13.jpg",
            "tailvision-02-2026-12-22-b.jpg",
            "tailvision-02-2026-12-22.jpg",
        ]
    );
}
