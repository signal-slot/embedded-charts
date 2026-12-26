//! The binary's whole output, exit status and `--save-warped` image on
//! stills that hold the reference pixel for pixel, so every printed number
//! is known; and the texts of refused command lines.

use std::path::{Path, PathBuf};
use std::process::Command;

use camera_calibrate::{parse_args, parse_corners, USAGE};
use camera_compare::img::Image;

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("mutants_cli")
        .join(name);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Exit status, stdout, stderr of the binary run in `dir`.
fn run(dir: &Path, args: &str) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-calibrate"))
        .current_dir(dir)
        .args(args.split_whitespace())
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// `img` in the middle of black, its (0, 0) at (x, y).
fn paste(img: &Image, x: usize, y: usize, w: usize, h: usize) -> Image {
    let mut out = Image::new(w, h);
    for yy in 0..img.height {
        for xx in 0..img.width {
            out.set(x + xx, y + yy, img.get(xx, yy));
        }
    }
    out
}

/// 40x30, one 8-bit colour per 5x5 block.
fn blocks() -> Image {
    let mut img = Image::new(40, 30);
    for y in 0..30 {
        for x in 0..40 {
            let k = (x / 5 + 8 * (y / 5)) * 89;
            img.set(x, y, [k, k * 3, k * 7].map(|v| (v % 256) as f32 / 255.0));
        }
    }
    img
}

/// The boot pattern's four squares on a black 320x240 panel.
fn boot() -> Image {
    let mut img = Image::new(320, 240);
    for (x0, y0, c) in [
        (0, 0, [1.0, 0.0, 0.0]),
        (308, 0, [0.0, 1.0, 0.0]),
        (308, 228, [0.0, 0.0, 1.0]),
        (0, 228, [1.0, 1.0, 0.0]),
    ] {
        for y in y0..y0 + 12 {
            for x in x0..x0 + 12 {
                img.set(x, y, c);
            }
        }
    }
    img
}

#[test]
fn refines_and_prints_exact_corners() {
    let d = dir("refine");
    let reference = blocks();
    reference.save(&d.join("ref.png")).unwrap();
    paste(&reference, 20, 15, 80, 60)
        .save(&d.join("still.png"))
        .unwrap();
    let base = "--capture still.png --reference ref.png --save-warped warped.png --corners";

    let (code, out, err) = run(&d, &format!("{base} 20,15,60,15,60,45,20,45"));
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert_eq!(
        out,
        "start correlation=1.0000 corners=[20.0, 15.0, 60.0, 15.0, 60.0, 45.0, 20.0, 45.0]\n\
         end correlation=1.0000 moves=0 evaluations=101\n\
         corners = [20.0, 15.0, 60.0, 15.0, 60.0, 45.0, 20.0, 45.0]\n"
    );

    // The whole quad 4 px too far right: one move, and the saved view is
    // the refined one (the reference itself), not the rough one.
    let (code, out, _) = run(&d, &format!("{base} 24,15,64,15,64,45,24,45"));
    assert_eq!(code, Some(0));
    let lines: Vec<&str> = out.lines().collect();
    assert!(
        lines[0].ends_with(" corners=[24.0, 15.0, 64.0, 15.0, 64.0, 45.0, 24.0, 45.0]"),
        "{out}"
    );
    assert_eq!(
        lines[1..],
        [
            "end correlation=1.0000 moves=1 evaluations=121",
            "corners = [20.0, 15.0, 60.0, 15.0, 60.0, 45.0, 20.0, 45.0]"
        ]
    );
    assert_eq!(Image::load(&d.join("warped.png")).unwrap(), reference);
}

#[test]
fn locates_the_boot_pattern_and_prints_every_line() {
    let d = dir("boot");
    let reference = boot();
    reference.save(&d.join("boot.png")).unwrap();
    // The panel upside down: its (0, 0) is the still's (350, 260).
    let mut turned = reference.clone();
    turned.pixels.reverse();
    paste(&turned, 30, 20, 400, 300)
        .save(&d.join("still.png"))
        .unwrap();
    let located = "\
square red centre=(344.0, 254.0) pixels=144 peak=1.00
square green centre=(36.0, 254.0) pixels=144 peak=1.00
square blue centre=(36.0, 26.0) pixels=144 peak=1.00
square yellow centre=(344.0, 26.0) pixels=144 peak=1.00
orientation rotation=180.0 quarter=180 mirrored=no
panel (0,0) is the bottom-right corner
";
    let corners = "[350.0, 260.0, 30.0, 260.0, 30.0, 20.0, 350.0, 20.0]";
    let base = "--boot-pattern --capture still.png --save-warped warped.png";

    let (code, out, err) = run(&d, base);
    assert_eq!((code, err.as_str()), (Some(0), ""));
    assert_eq!(out, format!("{located}corners = {corners}\n"));
    // Turned back to the panel's own orientation. The located corners are
    // off by rounding only, but that is enough for the warp to take 2x2
    // samples, which softens the squares' edges: look 2 px away from them.
    let warped = Image::load(&d.join("warped.png")).unwrap();
    assert_eq!((warped.width, warped.height), (320, 240));
    for (x0, y0) in [(0, 0), (308, 0), (308, 228), (0, 228), (154, 114)] {
        for (x, y) in [(2, 2), (9, 2), (2, 9), (9, 9)] {
            let (x, y) = (x0 + x, y0 + y);
            assert_eq!(warped.get(x, y), reference.get(x, y), "({x}, {y})");
        }
    }
    for (x, y) in [(14, 6), (6, 14), (305, 6), (6, 225)] {
        assert_eq!(warped.get(x, y), [0.0; 3], "({x}, {y})");
    }

    let (code, out, err) = run(&d, &format!("{base} --reference boot.png"));
    assert_eq!((code, err.as_str()), (Some(0), ""));
    // Refining starts from the unrounded corners, so its numbers depend on
    // rounding here; its corners must stay within 0.5 px of the truth.
    let rest = out
        .strip_prefix(&format!("{located}boot corners={corners}\n"))
        .expect(&out);
    let lines: Vec<&str> = rest.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(
        lines[0].starts_with("start correlation=0.99")
            || lines[0].starts_with("start correlation=1.0000"),
        "{out}"
    );
    assert!(lines[0].ends_with(&format!(" corners={corners}")), "{out}");
    assert!(
        lines[1].starts_with("end correlation=1.0000 moves="),
        "{out}"
    );
    let numbers = |s: &str| parse_corners(s.trim_matches(|c| c == '[' || c == ']')).unwrap();
    let got = numbers(lines[2].strip_prefix("corners = ").expect(&out));
    for (g, w) in got.iter().zip(numbers(corners)) {
        assert!((g[0] - w[0]).hypot(g[1] - w[1]) <= 0.5, "{out}");
    }

    // Mirrored left-right.
    let mut mirrored = Image::new(320, 240);
    for y in 0..240 {
        for x in 0..320 {
            mirrored.set(319 - x, y, reference.get(x, y));
        }
    }
    paste(&mirrored, 30, 20, 400, 300)
        .save(&d.join("mirrored.png"))
        .unwrap();
    let (code, out, _) = run(&d, "--boot-pattern --capture mirrored.png");
    assert_eq!(code, Some(0));
    assert!(
        out.contains("orientation rotation=180.0 quarter=180 mirrored=yes\n"),
        "{out}"
    );
}

#[test]
fn refused_inputs_exit_2_with_the_reason_and_no_corners() {
    let d = dir("refused");
    let reference = blocks();
    reference.save(&d.join("ref.png")).unwrap();
    paste(&reference, 20, 15, 80, 60)
        .save(&d.join("still.png"))
        .unwrap();
    Image::filled(40, 30, [0.0; 3])
        .save(&d.join("flat.png"))
        .unwrap();
    let c = "--corners 20,15,60,15,60,45,20,45";
    for (args, reason) in [
        (
            "--capture still.png --reference ref.png --corners 0,0,10,0,20,0,5,10".to_string(),
            "corners are degenerate (three of them on a line)",
        ),
        (
            format!("--capture still.png --reference flat.png {c}"),
            "reference is flat (one colour) where it counts",
        ),
        (
            format!("--capture still.png --reference ref.png --ignore 0,0,40,30 {c}"),
            "--ignore leaves no reference pixel",
        ),
        (
            "--boot-pattern --capture still.png --region 80,0,90,60".to_string(),
            "--region is empty or outside the capture",
        ),
    ] {
        let (code, out, err) = run(&d, &args);
        assert_eq!(code, Some(2), "{args}");
        assert_eq!(out, "", "{args}");
        assert_eq!(err, format!("camera-calibrate: {reason}\n"), "{args}");
    }
    let (code, out, err) = run(&d, "--capture");
    assert_eq!((code, out.as_str()), (Some(2), ""));
    assert_eq!(
        err,
        format!("camera-calibrate: --capture needs a value\n\n{USAGE}\n")
    );
    for help in ["-h", "--help"] {
        let (code, out, err) = run(&d, help);
        assert_eq!((code, out.as_str(), err.as_str()), (Some(0), USAGE, ""));
    }
}

#[test]
fn refused_command_lines_say_why() {
    let run = "--capture a.jpg --reference r.png --corners 1,2,3,4,5,6,7,8";
    for (args, reason) in [
        (
            format!("{run} --ignore 1,2,3"),
            "--ignore: expected 4 numbers, got 3",
        ),
        (
            format!("{run} --ignore 1,2,3,-4"),
            "--ignore: expected 4 comma-separated numbers, got `1,2,3,-4`",
        ),
        (
            format!("{run} --region 0,0,9,9"),
            "--region needs --boot-pattern",
        ),
        (
            "--capture a.jpg --corners 1,2,3,4,5,6,7,8".into(),
            "--reference is required",
        ),
        (
            "--capture a.jpg --reference r.png".into(),
            "--corners is required",
        ),
        (
            "--reference r.png --corners 1,2,3,4,5,6,7,8".into(),
            "--capture is required",
        ),
        (
            "--boot-pattern --capture a.jpg --corners 1,2,3,4,5,6,7,8".into(),
            "--corners and --boot-pattern exclude each other",
        ),
        (
            "--boot-pattern --capture a.jpg --ignore 0,0,1,1".into(),
            "--ignore needs --reference",
        ),
        // Empty in x, empty in y: both ends are checked.
        (
            "--boot-pattern --capture a.jpg --region 5,0,5,9".into(),
            "--region: need x0 < x1 and y0 < y1",
        ),
        (
            "--boot-pattern --capture a.jpg --region 0,5,9,5".into(),
            "--region: need x0 < x1 and y0 < y1",
        ),
        ("--frob".into(), "unknown argument `--frob`"),
    ] {
        let e = parse_args(args.split_whitespace().map(String::from)).unwrap_err();
        assert_eq!(e, reason, "{args}");
    }
    assert_eq!(
        parse_corners("1,2,3,4,5,6,7,NaN").unwrap_err(),
        "--corners: numbers must be finite"
    );
    assert_eq!(
        parse_corners("1, 2,3,4,5,6,7,8.5").unwrap(),
        [[1.0, 2.0], [3.0, 4.0], [5.0, 6.0], [7.0, 8.5]]
    );
}
