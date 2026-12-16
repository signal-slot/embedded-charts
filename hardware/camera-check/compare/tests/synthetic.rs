//! Synthetic end-to-end tests: a 320x240 reference shaped like the
//! M5Stack Core Basic frame, filmed by a fake camera (perspective, blur,
//! black level, gain and tint, desaturation, noise, 8-bit quantisation).

use std::path::PathBuf;
use std::process::Command;

use camera_compare::compare::Params;
use camera_compare::homography::{rect_corners, Homography, Pt};
use camera_compare::img::{to_u8, Gray, Image};
use camera_compare::{check, parse_args, parse_calibration, parse_calibration_screen, Verdict};

const ORANGE: [f32; 3] = [1.0, 0.647, 0.0];
const SKY: [f32; 3] = [0.0, 0.749, 1.0];
const PIE: [[f32; 3]; 5] = [
    [1.0, 0.388, 0.278],   // tomato
    [1.0, 0.843, 0.0],     // gold
    [0.196, 0.804, 0.196], // lime green
    [0.0, 0.749, 1.0],     // deep sky blue
    [0.855, 0.439, 0.839], // orchid
];
const WHITE: [f32; 3] = [1.0; 3];

/// Panel corners in the fake capture: TL, TR, BR, BL.
const QUAD: [Pt; 4] = [
    [210.0, 170.0],
    [1060.0, 140.0],
    [1090.0, 790.0],
    [185.0, 805.0],
];

#[derive(Clone, Copy)]
struct Scene {
    text: bool,
    line: bool,
    bars: bool,
    pie: bool,
    bar_colour: [f32; 3],
}

const FULL: Scene = Scene {
    text: true,
    line: true,
    bars: true,
    pie: true,
    bar_colour: SKY,
};

fn fill_rect(img: &mut Image, x: i32, y: i32, w: i32, h: i32, c: [f32; 3]) {
    for yy in y.max(0)..(y + h).min(img.height as i32) {
        for xx in x.max(0)..(x + w).min(img.width as i32) {
            img.set(xx as usize, yy as usize, c);
        }
    }
}

fn reference(s: Scene) -> Image {
    let mut img = Image::new(320, 240);
    if s.text {
        // A row of fake 5x7 glyphs in the 16 px status strip.
        for (k, ch) in "line 1234 us fnv 9a3c0b17".chars().enumerate() {
            if ch != ' ' {
                let x = 4 + 6 * k as i32;
                fill_rect(&mut img, x, 3, 5, 1, WHITE);
                fill_rect(&mut img, x, 3, 1, 7, WHITE);
                fill_rect(
                    &mut img,
                    x + 4,
                    3 + (k as i32 % 3),
                    1,
                    7 - (k as i32 % 3),
                    WHITE,
                );
                fill_rect(&mut img, x, 9, 5, 1, WHITE);
            }
        }
    }
    if s.line {
        // Polyline band in the (8,16) 304x96 viewport, 2 px thick.
        let ys = [90.0, 40.0, 70.0, 30.0, 95.0, 55.0, 25.0, 60.0, 45.0];
        for seg in 0..ys.len() - 1 {
            let x0 = 8.0 + 300.0 * seg as f32 / (ys.len() - 1) as f32;
            let x1 = 8.0 + 300.0 * (seg + 1) as f32 / (ys.len() - 1) as f32;
            let (y0, y1) = (ys[seg] + 10.0, ys[seg + 1] + 10.0);
            let steps = 400;
            for t in 0..=steps {
                let f = t as f32 / steps as f32;
                let x = x0 + (x1 - x0) * f;
                let y = y0 + (y1 - y0) * f;
                fill_rect(&mut img, x as i32, y as i32, 2, 2, ORANGE);
            }
        }
    }
    if s.bars {
        // Six bars in the (8,124) 148x108 viewport.
        let heights = [60, 95, 40, 80, 100, 55];
        for (i, h) in heights.iter().enumerate() {
            fill_rect(&mut img, 12 + 24 * i as i32, 232 - h, 18, *h, s.bar_colour);
        }
    }
    if s.pie {
        // Five sectors around (238,178), radius 50.
        let fractions = [0.30, 0.25, 0.20, 0.15, 0.10];
        for y in 0..240 {
            for x in 0..320 {
                let (dx, dy) = (x as f32 + 0.5 - 238.0, y as f32 + 0.5 - 178.0);
                if dx * dx + dy * dy > 50.0 * 50.0 {
                    continue;
                }
                let a = (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
                let mut acc = 0.0;
                for (k, f) in fractions.iter().enumerate() {
                    acc += f;
                    if a < acc || k == 4 {
                        img.set(x, y, PIE[k]);
                        break;
                    }
                }
            }
        }
    }
    img
}

/// Deterministic pseudo-random numbers (xorshift64*).
struct Rng(u64);

impl Rng {
    fn uniform(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        ((self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32) / (1u64 << 24) as f32
    }

    /// Roughly Gaussian, zero mean, unit variance (sum of four uniforms).
    fn gauss(&mut self) -> f32 {
        let s: f32 = (0..4).map(|_| self.uniform()).sum();
        (s - 2.0) * 3.0f32.sqrt()
    }
}

/// Film `screen` (what the panel shows) with the fake camera.
fn film(screen: &Image, seed: u64) -> Image {
    let (w, h) = (1280usize, 960usize);
    let to_panel = Homography::from_points(&QUAD, &rect_corners(320, 240)).unwrap();
    let black_level = 0.12;
    let gain = [0.78, 0.85, 0.70]; // exposure and a warm white balance
    let mut img = Image::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 3];
            for (sx, sy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let [u, v] = to_panel.apply([x as f64 + sx, y as f64 + sy]);
                let c = if (0.0..320.0).contains(&u) && (0.0..240.0).contains(&v) {
                    let p = screen.get(u as usize, v as usize);
                    let l = camera_compare::img::luma(p);
                    // 15 % desaturation, then gain and the backlight's black.
                    let mut o = [0.0; 3];
                    for k in 0..3 {
                        o[k] = black_level + gain[k] * (0.85 * p[k] + 0.15 * l);
                    }
                    o
                } else {
                    let g = 0.04 + 0.02 * x as f32 / w as f32;
                    [g, g * 0.95, g * 0.9]
                };
                for k in 0..3 {
                    acc[k] += 0.25 * c[k];
                }
            }
            img.set(x, y, acc);
        }
    }
    // Blur (two box passes of radius 2, close to a Gaussian of sigma ~2).
    for k in 0..3 {
        let g = Gray {
            width: w,
            height: h,
            values: img.pixels.iter().map(|p| p[k]).collect(),
        }
        .box_blur(2)
        .box_blur(2);
        for (p, v) in img.pixels.iter_mut().zip(g.values) {
            p[k] = v;
        }
    }
    let mut rng = Rng(seed | 1);
    for p in &mut img.pixels {
        for v in p.iter_mut() {
            *v = f32::from(to_u8(*v + 0.02 * rng.gauss())) / 255.0;
        }
    }
    img
}

fn full_capture() -> &'static Image {
    use std::sync::OnceLock;
    static CAP: OnceLock<Image> = OnceLock::new();
    CAP.get_or_init(|| film(&reference(FULL), 0x5eed))
}

fn run_check(capture: &Image, reference: &Image, corners: Option<[Pt; 4]>) -> Verdict {
    check(capture, reference, corners, &Params::default()).unwrap()
}

fn line(v: &Verdict) -> String {
    v.line("cap.png", "ref.png")
}

#[test]
fn homography_round_trip_maps_corners_exactly() {
    let rect = rect_corners(320, 240);
    let fwd = Homography::from_points(&rect, &QUAD).unwrap();
    let back = Homography::from_points(&QUAD, &rect).unwrap();
    for i in 0..4 {
        let q = fwd.apply(rect[i]);
        assert!((q[0] - QUAD[i][0]).abs() < 1e-9 && (q[1] - QUAD[i][1]).abs() < 1e-9);
        let r = back.apply(QUAD[i]);
        assert!((r[0] - rect[i][0]).abs() < 1e-9 && (r[1] - rect[i][1]).abs() < 1e-9);
    }
    for p in [[13.0, 200.0], [160.0, 120.0], [301.5, 7.25]] {
        let r = back.apply(fwd.apply(p));
        assert!((r[0] - p[0]).abs() < 1e-9 && (r[1] - p[1]).abs() < 1e-9);
    }
    // Three collinear points have no homography.
    let bad = [[0.0, 0.0], [1.0, 1.0], [2.0, 2.0], [0.0, 5.0]];
    assert!(Homography::from_points(&rect, &bad).is_none());
}

#[test]
fn detects_corners_within_a_few_pixels() {
    let d = camera_compare::detect::detect(full_capture()).unwrap();
    for i in 0..4 {
        let e = ((d.corners[i][0] - QUAD[i][0]).powi(2) + (d.corners[i][1] - QUAD[i][1]).powi(2))
            .sqrt();
        println!("corner {i}: error {e:.2} px");
        assert!(
            e < 3.0,
            "corner {i}: {:?} vs {:?} (error {e:.2})",
            d.corners[i],
            QUAD[i]
        );
    }
}

#[test]
fn detected_screen_passes_against_right_reference() {
    let v = run_check(full_capture(), &reference(FULL), None);
    println!("{}", line(&v));
    assert!(line(&v).contains("screen=found"));
    assert!(v.pass(), "{}", line(&v));
    let Verdict::Compared { outcome, .. } = &v else {
        unreachable!()
    };
    assert!(
        outcome.layout > 0.9 && outcome.colour > 0.85,
        "{}",
        line(&v)
    );
    assert!(outcome.regions >= 3);
}

#[test]
fn given_corners_pass_against_right_reference() {
    let v = run_check(full_capture(), &reference(FULL), Some(QUAD));
    println!("{}", line(&v));
    assert!(line(&v).contains("screen=given"));
    assert!(v.pass(), "{}", line(&v));

    // A few pixels of misregistration (corners off by up to 4 px) still pass.
    let off = [[3.0, -2.0], [-4.0, 3.0], [2.0, 4.0], [-3.0, -4.0]];
    let mut c = QUAD;
    for i in 0..4 {
        c[i][0] += off[i][0];
        c[i][1] += off[i][1];
    }
    let v = run_check(full_capture(), &reference(FULL), Some(c));
    println!("{}", line(&v));
    assert!(v.pass(), "{}", line(&v));
}

#[test]
fn wrong_references_fail() {
    let cap = full_capture();
    let wrong = [
        (
            "no bars",
            Scene {
                bars: false,
                ..FULL
            },
        ),
        ("no pie", Scene { pie: false, ..FULL }),
        (
            "orange bars",
            Scene {
                bar_colour: ORANGE,
                ..FULL
            },
        ),
        (
            "all black",
            Scene {
                text: false,
                line: false,
                bars: false,
                pie: false,
                ..FULL
            },
        ),
    ];
    for (name, scene) in wrong {
        let v = run_check(cap, &reference(scene), None);
        println!("{name}: {}", line(&v));
        assert!(!v.pass(), "{name}: {}", line(&v));
        assert!(line(&v).ends_with("verdict=FAIL"));
    }
}

#[test]
fn missing_content_in_capture_fails() {
    // The panel is lit but shows only the line chart: bars and pie are not
    // present, so the full reference must fail on presence.
    let cap = film(
        &reference(Scene {
            bars: false,
            pie: false,
            ..FULL
        }),
        7,
    );
    let v = run_check(&cap, &reference(FULL), None);
    println!("{}", line(&v));
    assert!(!v.pass());
    let Verdict::Compared { outcome, .. } = &v else {
        panic!("{}", line(&v))
    };
    assert!(outcome.present < outcome.regions);

    // A black (but backlit) screen: found, nothing present.
    let dark = film(&Image::new(320, 240), 9);
    let v = run_check(&dark, &reference(FULL), None);
    println!("{}", line(&v));
    assert!(!v.pass());
    assert!(line(&v).contains("present=0/"), "{}", line(&v));
}

#[test]
fn unlit_capture_is_not_found() {
    let mut rng = Rng(42);
    let mut cap = Image::filled(1280, 960, [0.05; 3]);
    for p in &mut cap.pixels {
        let n = 0.01 * rng.gauss();
        *p = p.map(|v| v + n);
    }
    let v = run_check(&cap, &reference(FULL), None);
    assert!(matches!(v, Verdict::NotFound(_)));
    assert_eq!(
        line(&v),
        "CAMCHECK capture=cap.png reference=ref.png screen=not-found verdict=FAIL"
    );
}

#[test]
fn parses_arguments_and_calibration() {
    let args = |v: &[&str]| parse_args(v.iter().map(|s| s.to_string()));
    assert_eq!(args(&["--help"]), Ok(camera_compare::Command::Help));
    let camera_compare::Command::Run(a) = args(&[
        "--capture",
        "c.jpg",
        "--reference",
        "r.png",
        "--corners",
        "1,2,3.5,4,5,6,7,8",
        "--ignore",
        "0,0,320,16",
        "--layout-min",
        "0.7",
    ])
    .unwrap() else {
        panic!()
    };
    assert_eq!(
        a.screen,
        camera_compare::Screen::Corners([[1.0, 2.0], [3.5, 4.0], [5.0, 6.0], [7.0, 8.0]])
    );
    assert_eq!(a.params.ignore, vec![[0, 0, 320, 16]]);
    assert_eq!(a.params.layout_min, 0.7);
    assert!(args(&["--capture", "c", "--reference", "r", "--corners", "1,2,3"]).is_err());
    assert!(args(&["--capture", "c"]).is_err());
    assert!(args(&["--bogus"]).is_err());

    let text =
        "# tailvision-02\ncorners = [210.0, 170, 1060, 140, 1090, 790, 185, 805] # TL TR BR BL\n";
    assert_eq!(parse_calibration(text).unwrap(), QUAD);
    assert!(parse_calibration("corner = 1").is_err());
    assert_eq!(
        parse_calibration(&camera_compare::calibration_line(&QUAD)).unwrap(),
        QUAD
    );
}

const ROUGH: &str = "rough_corners = [1, 2, 3, 4, 5, 6, 7, 8]";
const OTHER: [Pt; 4] = [[1.0, 2.0], [3.0, 4.0], [5.0, 6.0], [7.0, 8.0]];

#[test]
fn parses_calibration_sections() {
    let sec = |t: &str, n: &str| parse_calibration_screen(t, Some(n));
    // Default plus a section.
    let both = "corners = [210, 170, 1060, 140, 1090, 790, 185, 805]\n\
                # shield\n[frdm-mcxa153]\nname = \"x\"\ncorners = [1, 2, 3, 4, 5, 6, 7, 8] # c\n";
    assert_eq!(parse_calibration(both).unwrap(), QUAD);
    assert_eq!(sec(both, "frdm-mcxa153").unwrap(), OTHER);
    // Section only: no default screen, and the error names the sections.
    let only = "[frdm-mcxa153]\ncorners = [1, 2, 3, 4, 5, 6, 7, 8]\n";
    assert_eq!(sec(only, "frdm-mcxa153").unwrap(), OTHER);
    let e = parse_calibration(only).unwrap_err();
    assert!(e.contains("frdm-mcxa153") && e.contains("--screen"), "{e}");
    // Corners after a header never leak into the default screen.
    let late = "[a]\ncorners = [1, 2, 3, 4, 5, 6, 7, 8]\n";
    assert!(parse_calibration(late).is_err());
    // Missing section.
    let e = sec(both, "nope").unwrap_err();
    assert!(e.contains("no section [nope]"), "{e}");
    assert!(sec("", "nope").is_err());
    // rough_corners only: not read, and the message says so.
    let rough = format!("[frdm-mcxa153]\n{ROUGH}\n");
    let e = sec(&rough, "frdm-mcxa153").unwrap_err();
    assert!(
        e.contains("no `corners") && e.contains("rough_corners"),
        "{e}"
    );
    assert!(parse_calibration(&format!("{ROUGH}\n")).is_err());
    // Comments and a commented-out corners line.
    let c =
        "# corners = [9, 9, 9, 9, 9, 9, 9, 9]\n[s] # shield\n  # x\ncorners=[1,2,3,4,5,6,7,8]\n";
    assert_eq!(sec(c, "s").unwrap(), OTHER);
    // Bad array.
    assert!(sec("[s]\ncorners = [1, 2, 3]\n", "s").is_err());
    // The committed calibration is unchanged: top-level corners, no sections.
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/tailvision-02.toml"),
    )
    .unwrap();
    let c = parse_calibration(&text).unwrap();
    assert_eq!(c[0], [891.8, 222.0]);
    assert_eq!(c[3], [905.8, 339.0]);
    assert!(sec(&text, "frdm-mcxa153").is_err());
}

#[test]
fn screen_option_needs_calibration() {
    let args = |v: &[&str]| parse_args(v.iter().map(|s| s.to_string()));
    let base = ["--capture", "c", "--reference", "r"];
    let with = |extra: &[&str]| args(&[&base[..], extra].concat());
    assert!(with(&["--screen", "s"])
        .unwrap_err()
        .contains("--calibration"));
    assert!(with(&["--screen", "s", "--corners", "1,2,3,4,5,6,7,8"]).is_err());
    let camera_compare::Command::Run(a) =
        with(&["--calibration", "f.toml", "--screen", "s"]).unwrap()
    else {
        panic!()
    };
    assert_eq!(
        a.screen,
        camera_compare::Screen::Calibration("f.toml".into(), Some("s".into()))
    );
}

/// A panel that appears rotated by 180 degrees in the frame: corners given
/// in panel order (panel TL is the bottom-right of the picture) straighten
/// it; the same corners in picture order do not.
#[test]
fn rotated_panel_works_with_corners_in_panel_order() {
    let rotated = Image {
        width: 320,
        height: 240,
        pixels: {
            let r = reference(FULL);
            (0..320 * 240)
                .map(|i| r.pixels[320 * 240 - 1 - i])
                .collect()
        },
    };
    let cap = film(&rotated, 0x5eed);
    let want = reference(FULL);
    let panel_order = [QUAD[2], QUAD[3], QUAD[0], QUAD[1]];
    let v = run_check(&cap, &want, Some(panel_order));
    assert!(v.pass(), "{}", line(&v));
    assert!(line(&v).contains("screen=given"));
    let v = run_check(&cap, &want, Some(QUAD));
    assert!(!v.pass(), "{}", line(&v));
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camera-compare-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn cli(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_camera-compare"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn cli_end_to_end() {
    let cap = scratch("capture.png");
    let good = scratch("good.png");
    let bad = scratch("bad.png");
    let cal = scratch("calibration.toml");
    let warped = scratch("warped.png");
    let diff = scratch("diff.png");
    full_capture().save(&cap).unwrap();
    reference(FULL).save(&good).unwrap();
    reference(Scene {
        bars: false,
        ..FULL
    })
    .save(&bad)
    .unwrap();
    let s = |p: &PathBuf| p.to_str().unwrap().to_string();

    // Detection: prints the corners, then a PASS line.
    let (code, out) = cli(&[
        "--capture",
        &s(&cap),
        "--reference",
        &s(&good),
        "--save-warped",
        &s(&warped),
        "--save-diff",
        &s(&diff),
    ]);
    assert_eq!(code, 0, "{out}");
    let mut lines = out.lines();
    let corners_line = lines.next().unwrap();
    assert!(corners_line.starts_with("corners = ["), "{out}");
    let verdict = lines.next().unwrap();
    assert!(verdict.starts_with("CAMCHECK capture="), "{out}");
    assert!(
        verdict.contains(" screen=found ") && verdict.ends_with(" verdict=PASS"),
        "{out}"
    );
    let w = Image::load(&warped).unwrap();
    assert_eq!((w.width, w.height), (320, 240));
    assert!(Image::load(&diff).is_ok());

    // The printed line works as a calibration file.
    std::fs::write(&cal, format!("{corners_line}\n")).unwrap();
    let (code, out) = cli(&[
        "--capture",
        &s(&cap),
        "--reference",
        &s(&good),
        "--calibration",
        &s(&cal),
    ]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("screen=given") && out.contains("verdict=PASS"),
        "{out}"
    );

    // A section of a two-screen file; the default screen's corners are wrong
    // on purpose, so a PASS proves the section was read.
    std::fs::write(
        &cal,
        format!(
            "corners = [1, 1, 2, 1, 2, 2, 1, 2]\n[other]\nrough_corners = [1, 2, 3, 4, 5, 6, 7, 8]\n\
             [frdm-mcxa153]\n{corners_line}\n"
        ),
    )
    .unwrap();
    let sc = |extra: &[&str]| {
        let mut a = vec!["--capture", &s(&cap), "--reference", &s(&good)]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        a.extend(["--calibration".into(), s(&cal)]);
        a.extend(extra.iter().map(|x| x.to_string()));
        let a: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
        cli(&a)
    };
    let (code, out) = sc(&["--screen", "frdm-mcxa153"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("screen=given") && out.contains("verdict=PASS"),
        "{out}"
    );
    assert_eq!(sc(&[]).0, 1); // default screen: wrong corners, FAIL
    assert_eq!(sc(&["--screen", "missing"]).0, 2);
    assert_eq!(sc(&["--screen", "other"]).0, 2); // rough_corners only
    assert_eq!(
        cli(&[
            "--capture",
            &s(&cap),
            "--reference",
            &s(&good),
            "--screen",
            "x"
        ])
        .0,
        2
    );

    // Given corners against the wrong reference: FAIL, exit 1.
    let (code, out) = cli(&[
        "--capture",
        &s(&cap),
        "--reference",
        &s(&bad),
        "--corners",
        "210,170,1060,140,1090,790,185,805",
    ]);
    assert_eq!(code, 1, "{out}");
    assert!(out.trim_end().ends_with("verdict=FAIL"), "{out}");

    // Errors: exit 2.
    assert_eq!(cli(&["--capture", &s(&cap)]).0, 2);
    assert_eq!(
        cli(&["--capture", "/nonexistent.png", "--reference", &s(&good)]).0,
        2
    );
    let (code, out) = cli(&["--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("USAGE"));
    let _ = std::fs::remove_dir_all(cap.parent().unwrap());
}
