//! Small lit screens: `--min-area`, `--search` and the calibration `search`.
//! Synthetic 1152x648 frames (the tailvision-02 size) with a dark surround.

use std::process::Command;

use camera_compare::detect::{detect, detect_with, DetectOptions};
use camera_compare::img::Image;
use camera_compare::{parse_args, parse_calibration_search, Command as Cmd};

const W: usize = 1152;
const H: usize = 648;

/// A panel: backlit black with a bright block, so it is clearly lit.
fn panel(img: &mut Image, x: usize, y: usize, w: usize, h: usize) {
    for yy in y..y + h {
        for xx in x..x + w {
            img.set(xx, yy, [0.14, 0.14, 0.15]);
        }
    }
    for yy in y + h / 4..y + h / 2 {
        for xx in x + w / 4..x + w / 2 {
            img.set(xx, yy, [0.9, 0.6, 0.1]);
        }
    }
}

fn frame(panels: &[(usize, usize, usize, usize)]) -> Image {
    let mut img = Image::filled(W, H, [0.03, 0.03, 0.03]);
    for &(x, y, w, h) in panels {
        panel(&mut img, x, y, w, h);
    }
    img
}

// 0.6 % of 1152x648 = 4478 px: 77x58. 1.5 % = 11197 px: 122x92.
const SMALL: (usize, usize, usize, usize) = (400, 300, 77, 58);
// 1.7 %: lit and bigger than the screen, under the default minimum.
const DISTRACTOR: (usize, usize, usize, usize) = (800, 100, 130, 98);
const MEDIUM: (usize, usize, usize, usize) = (400, 300, 122, 92);

fn near(d: &camera_compare::detect::Detection, p: (usize, usize, usize, usize)) {
    let want = [
        [p.0 as f64, p.1 as f64],
        [(p.0 + p.2) as f64, p.1 as f64],
        [(p.0 + p.2) as f64, (p.1 + p.3) as f64],
        [p.0 as f64, (p.1 + p.3) as f64],
    ];
    for i in 0..4 {
        let e = (d.corners[i][0] - want[i][0]).hypot(d.corners[i][1] - want[i][1]);
        assert!(e < 3.0, "corner {i}: {:?} vs {:?}", d.corners[i], want[i]);
    }
}

#[test]
fn small_screens_need_a_lower_min_area() {
    for (p, min_area) in [(SMALL, 0.004), (MEDIUM, 0.01)] {
        let cap = frame(&[p]);
        let e = detect(&cap).unwrap_err();
        assert!(e.contains("too small"), "{e}");
        let o = DetectOptions {
            min_area,
            search: None,
        };
        near(&detect_with(&cap, &o).unwrap(), p);
        // And a threshold above the screen's size still rejects it.
        let o = DetectOptions {
            min_area: 0.02,
            ..o
        };
        assert!(detect_with(&cap, &o).is_err());
    }
}

#[test]
fn search_limits_detection_to_a_rectangle() {
    // The distractor is bigger than the screen and lit as well.
    let distractor = DISTRACTOR;
    let cap = frame(&[SMALL, distractor]);
    let low = DetectOptions {
        min_area: 0.004,
        search: None,
    };
    // Without a search rectangle the larger distractor is found.
    near(&detect_with(&cap, &low).unwrap(), distractor);
    // With one around the small screen it is ignored, corners stay in
    // capture coordinates.
    let o = DetectOptions {
        search: Some([340.0, 240.0, 540.0, 420.0]),
        ..low
    };
    near(&detect_with(&cap, &o).unwrap(), SMALL);
    // A rectangle that only holds the distractor finds the distractor.
    let o = DetectOptions {
        search: Some([700.0, 40.0, 1000.0, 260.0]),
        ..low
    };
    near(&detect_with(&cap, &o).unwrap(), distractor);
    // Nothing lit in the rectangle, or a bad one.
    let o = DetectOptions {
        search: Some([0.0, 0.0, 200.0, 150.0]),
        ..low
    };
    assert!(detect_with(&cap, &o).is_err());
    let o = DetectOptions {
        search: Some([2000.0, 2000.0, 2100.0, 2100.0]),
        ..low
    };
    assert!(detect_with(&cap, &o).unwrap_err().contains("outside"));
}

#[test]
fn min_area_counts_the_whole_frame_not_the_rectangle() {
    // The screen fills most of a tight rectangle but is 0.6 % of the frame.
    let cap = frame(&[SMALL]);
    let o = DetectOptions {
        min_area: 0.02,
        search: Some([380.0, 280.0, 500.0, 380.0]),
    };
    assert!(detect_with(&cap, &o).is_err());
}

fn args(v: &[&str]) -> Result<Cmd, String> {
    parse_args(v.iter().map(|s| s.to_string()))
}

#[test]
fn command_line_options() {
    let base = ["--capture", "c", "--reference", "r"];
    let with = |extra: &[&str]| args(&[&base[..], extra].concat());
    let Cmd::Run(a) = with(&[]).unwrap() else {
        panic!()
    };
    assert_eq!(a.detect, DetectOptions::default());
    assert_eq!(a.detect.min_area, 0.02);
    let Cmd::Run(a) = with(&["--min-area", "0.004", "--search", "340,240,540,420"]).unwrap() else {
        panic!()
    };
    assert_eq!(a.detect.min_area, 0.004);
    assert_eq!(a.detect.search, Some([340.0, 240.0, 540.0, 420.0]));
    for bad in [
        &["--min-area", "0"][..],
        &["--min-area", "1.5"],
        &["--min-area", "x"],
        &["--search", "1,2,3"],
        &["--search", "10,10,5,20"],
        &["--search", "-1,0,5,5"],
    ] {
        assert!(with(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn calibration_search_is_read_per_section() {
    let t = "search = [1, 2, 3, 4]\ncorners = [1,2,3,4,5,6,7,8]\n\
             [frdm-mcxa153]\nsearch = [10, 20, 300, 400] # shield\n\
             rough_corners = [1,2,3,4,5,6,7,8]\n[m5]\ncorners = [1,2,3,4,5,6,7,8]\n";
    assert_eq!(
        parse_calibration_search(t, None).unwrap(),
        Some([1.0, 2.0, 3.0, 4.0])
    );
    assert_eq!(
        parse_calibration_search(t, Some("frdm-mcxa153")).unwrap(),
        Some([10.0, 20.0, 300.0, 400.0])
    );
    assert_eq!(parse_calibration_search(t, Some("m5")).unwrap(), None);
    assert!(parse_calibration_search("search = [1, 2, 3]", None).is_err());
    assert!(parse_calibration_search("search = 1,2,3,4", None).is_err());
    assert!(parse_calibration_search("search = [5, 2, 3, 4]", None).is_err());
}

fn run(dir: &std::path::Path, extra: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-compare"))
        .args(["--capture"])
        .arg(dir.join("cap.png"))
        .arg("--reference")
        .arg(dir.join("ref.png"))
        .args(extra)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn cli_finds_a_small_screen_with_a_calibration_search() {
    let dir = std::env::temp_dir().join(format!("camcmp-small-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // The screen shows a uniform lit reference so the comparison is trivial.
    let cap = frame(&[SMALL, DISTRACTOR]);
    cap.save(&dir.join("cap.png")).unwrap();
    // A reference with the same bright quarter block as `panel`.
    let mut reference = Image::filled(320, 240, [0.14, 0.14, 0.15]);
    for y in 60..120 {
        for x in 80..160 {
            reference.set(x, y, [0.9, 0.6, 0.1]);
        }
    }
    reference.save(&dir.join("ref.png")).unwrap();
    std::fs::write(
        dir.join("cal.toml"),
        "[frdm-mcxa153]\nsearch = [340, 240, 540, 420]\n",
    )
    .unwrap();
    let cal = dir.join("cal.toml");
    let cal = cal.to_str().unwrap();

    // Defaults: not found, exit 1, line unchanged.
    let (code, out, _) = run(&dir, &[]);
    assert_eq!(code, 1);
    assert!(out.contains("screen=not-found verdict=FAIL"), "{out}");
    // Lower threshold alone finds the bigger distractor, not the screen.
    let (_, out, _) = run(&dir, &["--min-area", "0.004"]);
    assert!(out.contains("corners = [800"), "{out}");
    // With --search the screen.
    let (_, out, _) = run(
        &dir,
        &["--min-area", "0.004", "--search", "340,240,540,420"],
    );
    assert!(out.contains("corners = [400"), "{out}");
    assert!(out.contains("screen=found"), "{out}");
    // Calibration section with only `search`: detection inside it.
    let (_, out, err) = run(
        &dir,
        &[
            "--min-area",
            "0.004",
            "--calibration",
            cal,
            "--screen",
            "frdm-mcxa153",
        ],
    );
    assert!(
        out.contains("corners = [400") && out.contains("screen=found"),
        "{out}{err}"
    );
    // A section with neither corners nor search is still an error.
    let (code, _, err) = run(&dir, &["--calibration", cal, "--screen", "nope"]);
    assert_eq!(code, 2, "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}
