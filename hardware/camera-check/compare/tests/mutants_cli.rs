//! Arguments, the calibration file, the CAMCHECK line and the exit statuses,
//! value by value. Written against surviving cargo-mutants mutations.

use std::path::{Path, PathBuf};
use std::process::Command as Process;

use camera_compare::compare::Params;
use camera_compare::detect::DetectOptions;
use camera_compare::homography::Pt;
use camera_compare::img::Image;
use camera_compare::{
    calibration_line, check, check_with, parse_args, parse_calibration, parse_calibration_screen,
    parse_calibration_search, parse_corners, parse_search, run, Args, Command, Screen, Verdict,
    USAGE,
};

const CORNERS: [Pt; 4] = [[1.0, 2.0], [3.0, 4.0], [5.0, 6.0], [7.0, 8.0]];

fn args(extra: &[&str]) -> Result<Args, String> {
    let base = ["--capture", "c", "--reference", "r"];
    let all = base.iter().chain(extra).map(|s| s.to_string());
    match parse_args(all)? {
        Command::Run(a) => Ok(*a),
        Command::Help => panic!("help"),
    }
}

#[test]
fn every_option_sets_its_own_field() {
    let plain = Args {
        capture: "c".into(),
        reference: "r".into(),
        screen: Screen::Detect,
        save_warped: None,
        save_diff: None,
        params: Params::default(),
        detect: DetectOptions::default(),
    };
    assert_eq!(args(&[]).unwrap(), plain);
    type Change = fn(&mut Args);
    let cases: [(&str, &str, Change); 14] = [
        ("--corners", "1,2,3,4,5,6,7,8", |a| {
            a.screen = Screen::Corners(CORNERS)
        }),
        ("--calibration", "f", |a| {
            a.screen = Screen::Calibration("f".into(), None)
        }),
        ("--save-warped", "w", |a| a.save_warped = Some("w".into())),
        ("--save-diff", "d", |a| a.save_diff = Some("d".into())),
        ("--min-area", "0.5", |a| a.detect.min_area = 0.5),
        ("--search", "0,0,3,4", |a| {
            a.detect.search = Some([0.0, 0.0, 3.0, 4.0])
        }),
        ("--ignore", "1,2,3,4", |a| {
            a.params.ignore = vec![[1, 2, 3, 4]]
        }),
        ("--cell", "4", |a| a.params.cell = 4),
        ("--lit-threshold", "0.25", |a| a.params.lit_threshold = 0.25),
        ("--layout-min", "0.5", |a| a.params.layout_min = 0.5),
        ("--colour-tolerance", "0.5", |a| {
            a.params.colour_tolerance = 0.5
        }),
        ("--colour-min", "0.5", |a| a.params.colour_min = 0.5),
        ("--present-ratio", "0.5", |a| a.params.present_ratio = 0.5),
        ("--min-region-cells", "7", |a| a.params.min_region_cells = 7),
    ];
    for (name, value, change) in cases {
        let mut want = plain.clone();
        change(&mut want);
        assert_eq!(args(&[name, value]).unwrap(), want, "{name}");
        let e = args(&[name]).unwrap_err();
        assert_eq!(e, format!("{name} needs a value"));
    }
    // --ignore adds up.
    let a = args(&["--ignore", "1,2,3,4", "--ignore", "5,6,7,8"]).unwrap();
    assert_eq!(a.params.ignore, [[1, 2, 3, 4], [5, 6, 7, 8]]);
}

#[test]
fn bad_arguments_are_refused() {
    for (extra, want) in [
        (&["--cell", "0"][..], "--cell must be at least 1"),
        (&["--cell", "x"], "--cell: bad number `x`"),
        (&["--layout-min", "x"], "--layout-min: bad number `x`"),
        (&["--ignore", "1,2,3"], "expected 4 numbers, got 3"),
        (&["--ignore", "1,2,3,4,5"], "expected 4 numbers, got 5"),
        (&["--ignore", "1,2,3,-4"], "expected 4 comma-separated"),
        (&["--nope"], "unknown argument `--nope`"),
        (
            &["--corners", "1,2,3,4,5,6,7,8", "--calibration", "f"],
            "not both",
        ),
        (&["--screen", "s"], "--screen needs --calibration"),
    ] {
        let e = args(extra).unwrap_err();
        assert!(e.contains(want), "{extra:?}: {e}");
    }
    let only = |a: &[&str]| parse_args(a.iter().map(|s| s.to_string())).unwrap_err();
    assert_eq!(only(&["--reference", "r"]), "--capture is required");
    assert_eq!(only(&["--capture", "c"]), "--reference is required");
    for help in ["-h", "--help"] {
        let a = [help, "--nope"].map(String::from);
        assert_eq!(parse_args(a), Ok(Command::Help), "{help}");
    }
}

#[test]
fn min_area_is_more_than_zero_and_at_most_one() {
    for ok in ["1", "0.000001"] {
        assert_eq!(
            args(&["--min-area", ok]).unwrap().detect.min_area,
            ok.parse::<f64>().unwrap()
        );
    }
    for bad in ["0", "-0.5", "1.0001", "nan", "inf"] {
        let e = args(&["--min-area", bad]).unwrap_err();
        assert_eq!(e, "--min-area must be in (0, 1]", "{bad}");
    }
}

#[test]
fn search_rectangles_start_at_zero_and_have_an_area() {
    assert_eq!(parse_search("0,0,1,1", "s").unwrap(), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(
        parse_search(" 1.5, 2, 30 ,4.25", "s").unwrap(),
        [1.5, 2.0, 30.0, 4.25]
    );
    for bad in [
        "-1,0,5,5",
        "0,-1,5,5",
        "5,0,5,5",
        "6,0,5,5",
        "0,5,5,5",
        "0,6,5,5",
        "0,0,inf,5",
        "0,0,5,inf",
        "nan,0,5,5",
        "0,nan,5,5",
        "0,0,nan,5",
        "0,0,5,nan",
    ] {
        let e = parse_search(bad, "what").unwrap_err();
        assert!(e.starts_with("what: need 0 <= x0 < x1"), "{bad}: {e}");
    }
}

#[test]
fn corners_are_eight_finite_numbers() {
    // Corners may lie outside the picture, so negative ones are fine.
    let c = parse_corners("-1,2, 3.5,4,5,6,7,-8").unwrap();
    assert_eq!(c, [[-1.0, 2.0], [3.5, 4.0], [5.0, 6.0], [7.0, -8.0]]);
    for bad in ["1,2,3,4,5,6,7,inf", "nan,2,3,4,5,6,7,8"] {
        let e = parse_corners(bad).unwrap_err();
        assert_eq!(e, "--corners: numbers must be finite");
    }
    for bad in ["1,2,3,4,5,6,7", "1,2,3,4,5,6,7,8,9", "", "1,2,3,4,5,6,7,"] {
        assert!(parse_corners(bad).is_err(), "{bad}");
    }
    assert_eq!(
        calibration_line(&[[1.0, 2.04], [3.06, 4.0], [5.0, 6.0], [7.0, -8.0]]),
        "corners = [1.0, 2.0, 3.1, 4.0, 5.0, 6.0, 7.0, -8.0]"
    );
}

#[test]
fn quoted_section_names_are_read_like_plain_ones() {
    for header in ["[a b]", "[ a b ]", "[\"a b\"]", "['a b']", "[ \" a b \" ]"] {
        let t = format!("{header}\ncorners = [1,2,3,4,5,6,7,8]\nsearch = [1,2,3,4]\n");
        assert_eq!(
            parse_calibration_screen(&t, Some("a b")).unwrap(),
            CORNERS,
            "{header}"
        );
        assert_eq!(
            parse_calibration_search(&t, Some("a b")).unwrap(),
            Some([1.0, 2.0, 3.0, 4.0]),
            "{header}"
        );
        assert_eq!(parse_calibration_search(&t, None).unwrap(), None);
    }
}

#[test]
fn calibration_errors_say_what_the_file_has() {
    let line = "corners = [1,2,3,4,5,6,7,8]\n";
    // No sections at all: nothing to select with --screen.
    assert_eq!(
        parse_calibration("x = 1\n").unwrap_err(),
        "calibration: no `corners = [...]` line"
    );
    assert_eq!(
        parse_calibration_screen(line, Some("a")).unwrap_err(),
        "calibration: no section [a] (found: none)"
    );
    // Each section once, in the file's order.
    let t = format!("[a]\n[b]\n[a]\n{line}");
    assert_eq!(
        parse_calibration(&t).unwrap_err(),
        "calibration: no top-level `corners = [...]` line (sections: a, b); \
         select one with --screen <name>"
    );
    assert_eq!(
        parse_calibration_screen(&t, Some("c")).unwrap_err(),
        "calibration: no section [c] (found: a, b)"
    );
    assert!(parse_calibration_screen(&t, Some("b"))
        .unwrap_err()
        .starts_with("calibration: section [b] has no `corners = [...]` line"));
    assert_eq!(parse_calibration_screen(&t, Some("a")).unwrap(), CORNERS);
    // The first line of a screen wins; errors name the file, not the option.
    let t = "corners = [1,2,3,4,5,6,7,8]\ncorners = [0,0,0,0,0,0,0,0]\n";
    assert_eq!(parse_calibration(t).unwrap(), CORNERS);
    assert_eq!(
        parse_calibration("corners = [1, 2]").unwrap_err(),
        "calibration corners: expected 8 numbers, got 2"
    );
}

/// A 320x240 reference with a red block, or a black one.
fn reference(lit: bool) -> Image {
    let mut img = Image::new(320, 240);
    if lit {
        for y in 80..160 {
            for x in 80..200 {
                img.set(x, y, [1.0, 0.0, 0.0]);
            }
        }
    }
    img
}

const WHOLE: [Pt; 4] = [[0.0, 0.0], [320.0, 0.0], [320.0, 240.0], [0.0, 240.0]];

#[test]
fn verdict_lines_and_pass_follow_the_outcome() {
    let r = reference(true);
    let v = check(&r, &r, Some(WHOLE), &Params::default()).unwrap();
    assert!(v.pass());
    assert_eq!(
        v.line("c.png", "r.png"),
        "CAMCHECK capture=c.png reference=r.png screen=given layout=1.000 \
         colour=1.000 present=1/1 verdict=PASS"
    );
    let Verdict::Compared {
        corners,
        detected,
        mut outcome,
        warped,
    } = v
    else {
        panic!("not compared");
    };
    assert_eq!((corners, detected), (WHOLE, false));
    assert_eq!(warped, r);
    outcome.layout = 0.1236;
    outcome.colour = 0.5;
    outcome.present = 2;
    outcome.regions = 5;
    outcome.pass = false;
    let v = Verdict::Compared {
        corners,
        detected: true,
        outcome,
        warped,
    };
    assert!(!v.pass());
    assert_eq!(
        v.line("c", "r"),
        "CAMCHECK capture=c reference=r screen=found layout=0.124 \
         colour=0.500 present=2/5 verdict=FAIL"
    );
    assert!(!Verdict::NotFound("why".into()).pass());
}

#[test]
fn check_refuses_a_wrong_reference_size_and_flat_corners() {
    let cap = reference(true);
    let p = Params::default();
    for (w, h) in [(320, 241), (321, 240), (240, 320)] {
        let e = check(&cap, &Image::new(w, h), Some(WHOLE), &p).unwrap_err();
        assert_eq!(e, format!("reference is {w}x{h}, expected 320x240"));
    }
    let flat = [[0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [0.0, 9.0]];
    let e = check(&cap, &cap, Some(flat), &p).unwrap_err();
    assert!(e.contains("degenerate"), "{e}");
    // Given corners win over the detector and its options.
    let o = DetectOptions {
        min_area: 1.0,
        search: Some([5.0, 5.0, 1.0, 1.0]),
    };
    let v = check_with(&cap, &cap, Some(WHOLE), &p, &o).unwrap();
    assert!(v.pass());
    let v = check_with(&cap, &cap, None, &p, &o).unwrap();
    assert!(matches!(v, Verdict::NotFound(_)));
}

/// A directory of input files, removed at the end of the test.
struct Files(PathBuf);

impl Files {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcmp-mut-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Files(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn image(&self, name: &str, img: &Image) -> PathBuf {
        img.save(&self.path(name)).unwrap();
        self.path(name)
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A dark 640x480 picture with the lit panel, showing [`reference`], at
/// (160, 120) in its own size.
fn capture() -> Image {
    let mut img = Image::new(640, 480);
    let r = reference(true);
    for y in 0..240 {
        for x in 0..320 {
            let c = r.get(x, y).map(|v| 0.15 + 0.8 * v);
            img.set(x + 160, y + 120, c);
        }
    }
    img
}

const PANEL: &str = "160,120,480,120,480,360,160,360";

#[test]
fn run_returns_the_exit_status_of_the_verdict() {
    let f = Files::new("run");
    let mut a = args(&["--corners", PANEL]).unwrap();
    a.capture = f.image("cap.png", &capture());
    a.reference = f.image("lit.png", &reference(true));
    assert_eq!(run(&a), Ok(0));
    let lit = std::mem::replace(&mut a.reference, f.image("black.png", &reference(false)));
    assert_eq!(run(&a), Ok(1));
    a.reference = lit;

    // The pictures it is asked to save.
    a.save_warped = Some(f.path("warped.png"));
    a.save_diff = Some(f.path("diff.png"));
    assert_eq!(run(&a), Ok(0));
    let w = Image::load(&f.path("warped.png")).unwrap();
    assert_eq!((w.width, w.height), (320, 240));
    let level = |v: f32| (v * 255.0).round() / 255.0;
    assert_eq!(w.get(100, 100), [level(0.95), level(0.15), level(0.15)]);
    assert_eq!(w.get(20, 20), [level(0.15); 3]);
    let d = Image::load(&f.path("diff.png")).unwrap();
    assert!(d.pixels.iter().flatten().all(|&v| v < 0.05));

    // Files that are missing, for each of the inputs.
    a.save_warped = Some(f.path("no/dir.png"));
    assert!(run(&a).unwrap_err().contains("no/dir.png"));
    a.save_warped = None;
    a.screen = Screen::Calibration(f.path("none.toml"), None);
    assert!(run(&a).unwrap_err().contains("none.toml"));
    a.capture = f.path("none.png");
    assert!(run(&a).unwrap_err().contains("none.png"));
}

#[test]
fn a_calibration_without_corners_detects_only_when_it_has_a_search_line() {
    let f = Files::new("search");
    let cal = f.path("cal.toml");
    let mut a = args(&[]).unwrap();
    a.capture = f.image("cap.png", &capture());
    a.reference = f.image("ref.png", &reference(true));
    let mut go = |text: &str, screen: Option<&str>, search: Option<[f64; 4]>| {
        std::fs::write(&cal, text).unwrap();
        a.screen = Screen::Calibration(cal.clone(), screen.map(String::from));
        a.detect.search = search;
        run(&a)
    };
    let around = "search = [100, 60, 540, 420]\n";
    let away = "search = [0, 0, 100, 100]\n";
    // Top level, without and with sections in the file; then a section.
    assert_eq!(go(around, None, None), Ok(0));
    assert_eq!(go(away, None, None), Ok(1));
    assert_eq!(go(&format!("{around}[s]\nx = 1\n"), None, None), Ok(0));
    assert_eq!(go(&format!("[s]\n{around}"), Some("s"), None), Ok(0));
    assert_eq!(go(&format!("[s]\n{away}"), Some("s"), None), Ok(1));
    // --search wins over the file.
    let given = Some([100.0, 60.0, 540.0, 420.0]);
    assert_eq!(go(away, None, given), Ok(0));
    // No `search` line of its own: an error, even with --search.
    for given in [None, given] {
        let e = go("x = 1\n", None, given).unwrap_err();
        assert!(e.contains("no `corners"), "{e}");
        let e = go(&format!("[s]\n{around}"), None, given).unwrap_err();
        assert!(e.contains("no top-level `corners"), "{e}");
        let e = go("[s]\nx = 1\n", Some("s"), given).unwrap_err();
        assert!(e.contains("has no `corners"), "{e}");
    }
    // A broken corners line is an error, never a reason to detect.
    let e = go(&format!("{around}corners = [1, 2]\n"), None, None).unwrap_err();
    assert!(
        e.contains("cal.toml: calibration corners: expected 8"),
        "{e}"
    );
    let e = go("search = [1, 2]\n", None, None).unwrap_err();
    assert!(
        e.contains("cal.toml: calibration search: expected 4"),
        "{e}"
    );
}

fn binary(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Process::new(env!("CARGO_BIN_EXE_camera-compare"))
        .args(args)
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

fn text(p: &Path) -> &str {
    p.to_str().unwrap()
}

#[test]
fn the_program_prints_the_verdict_last_and_exits_with_it() {
    let f = Files::new("binary");
    let cap = f.image("cap.png", &capture());
    let lit = f.image("lit.png", &reference(true));
    let black = f.image("black.png", &reference(false));
    let dark = f.image("dark.png", &Image::new(640, 480));
    let head = |c: &Path, r: &Path| format!("CAMCHECK capture={} reference={}", text(c), text(r));

    let given = |r: &Path| {
        let a = ["--capture", text(&cap), "--reference", text(r)];
        binary(&[&a[..], &["--corners", PANEL]].concat())
    };
    let (code, out, _) = given(&lit);
    assert_eq!(code, Some(0));
    assert_eq!(
        out,
        head(&cap, &lit) + " screen=given layout=1.000 colour=1.000 present=1/1 verdict=PASS\n"
    );
    let (code, out, _) = given(&black);
    assert_eq!(code, Some(1));
    assert!(out.starts_with(&head(&cap, &black)), "{out}");
    assert!(out.ends_with(" present=0/0 verdict=FAIL\n"), "{out}");

    let (code, out, err) = binary(&["--capture", text(&dark), "--reference", text(&lit)]);
    assert_eq!(code, Some(1));
    assert_eq!(out, head(&dark, &lit) + " screen=not-found verdict=FAIL\n");
    assert_eq!(err, "screen not found: nothing lit\n");

    // Errors: status 2, the reason on stderr and no verdict.
    for (a, why) in [
        (
            &["--capture", "none.png", "--reference", "x"][..],
            "none.png",
        ),
        (&["--bogus"], "unknown argument `--bogus`"),
    ] {
        let (code, out, err) = binary(a);
        assert_eq!((code, out.as_str()), (Some(2), ""));
        assert!(err.contains(why), "{err}");
    }
    assert_eq!(binary(&["-h"]), (Some(0), USAGE.into(), String::new()));
}
