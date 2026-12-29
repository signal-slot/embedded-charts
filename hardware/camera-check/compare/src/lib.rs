//! Coarse camera check for the M5Stack Core Basic's 320x240 panel.
//!
//! Find the lit screen in a photo (or take its corners from the command line
//! or a calibration file), straighten it to 320x240 with a homography and
//! compare it coarsely with a reference PNG. See README.md.

pub mod compare;
pub mod detect;
pub mod homography;
pub mod img;
pub mod orientation;

use std::path::{Path, PathBuf};

use compare::Params;
use homography::Pt;
use img::Image;

/// Size every reference must have: the ILI9342C panel.
pub const PANEL_WIDTH: usize = 320;
pub const PANEL_HEIGHT: usize = 240;

pub const USAGE: &str = "\
camera-compare: coarse check of a camera photo of the M5Stack Core Basic's
320x240 panel against a reference PNG.

USAGE:
    camera-compare --capture <photo.(jpg|png)> --reference <ref.png>
                   [--corners x0,y0,x1,y1,x2,y2,x3,y3 |
                    --calibration <file.toml> [--screen <name>]]
                   [--save-warped <out.png>] [--save-diff <out.png>]
                   [--min-area <fraction>] [--search x0,y0,x1,y1]
                   [--ignore x,y,w,h]... [threshold options]

The corners are the top-left, top-right, bottom-right and bottom-left outer
corners of the visible panel area in capture pixels. Without --corners or
--calibration the lit screen is detected and its corners are printed as a
`corners = [...]` line that can be pasted into a calibration file.

OPTIONS:
    --capture <file>         camera photo (PNG or JPEG)
    --reference <file>       320x240 reference PNG
    --corners <8 numbers>    panel corners, TL TR BR BL, as x,y pairs
    --calibration <file>     file with a `corners = [x0, y0, ..., y3]` line
    --screen <name>          with --calibration: read the `corners` of the
                             `[name]` section instead of the top-level ones
                             (e.g. frdm-mcxa153); `rough_corners` is never
                             read. Corners are in panel order (TL TR BR BL
                             of the panel), also for a rotated screen.
    --min-area <fraction>    detection: smallest lit screen, share of the
                             whole capture (default 0.02; a small screen in
                             a wide frame needs e.g. 0.004)
    --search x0,y0,x1,y1     detection: only look for the lit screen inside
                             this capture rectangle (pixels); a `search =
                             [x0, y0, x1, y1]` line of the --screen section
                             does the same, --search wins. Keep a dark
                             margin around the screen inside it. Ignored
                             when corners are given.
    --save-warped <file>     write the straightened 320x240 capture
    --save-diff <file>       write a difference picture (red: missing,
                             blue: extra, grey: ignored)
    --ignore <x,y,w,h>       leave a reference-pixel rectangle out of the
                             scores (repeatable; e.g. 0,0,320,16 for the
                             status strip)
    --cell <n>               cell size in pixels            (default 8)
    --lit-threshold <v>      lit cell brightness, 0..1      (default 0.15)
    --layout-min <v>         layout score for PASS          (default 0.70)
    --colour-tolerance <v>   chromaticity distance, 0..1    (default 0.12)
    --colour-min <v>         colour score for PASS          (default 0.75)
    --present-ratio <v>      region light ratio for present (default 0.40)
    --min-region-cells <n>   smallest region that counts    (default 3)
    -h, --help               print this help

OUTPUT (last line):
    CAMCHECK capture=<file> reference=<file> screen=<found|given> layout=<0..1>
             colour=<0..1> present=<k>/<n> verdict=<PASS|FAIL>
    or, when no screen is found:
    CAMCHECK capture=<file> reference=<file> screen=not-found verdict=FAIL

EXIT STATUS: 0 PASS, 1 FAIL (including screen not found), 2 error.
";

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Corners([Pt; 4]),
    /// A calibration file and, with `--screen`, the section to read.
    Calibration(PathBuf, Option<String>),
    Detect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Args {
    pub capture: PathBuf,
    pub reference: PathBuf,
    pub screen: Screen,
    pub save_warped: Option<PathBuf>,
    pub save_diff: Option<PathBuf>,
    pub params: Params,
    pub detect: detect::DetectOptions,
}

/// What the command line asked for.
#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Run(Box<Args>),
}

fn numbers<T: std::str::FromStr>(s: &str, n: usize, what: &str) -> Result<Vec<T>, String> {
    let v: Vec<T> = s
        .split(',')
        .map(|t| t.trim().parse::<T>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("{what}: expected {n} comma-separated numbers, got `{s}`"))?;
    if v.len() != n {
        return Err(format!("{what}: expected {n} numbers, got {}", v.len()));
    }
    Ok(v)
}

fn corners_from(v: &[f64]) -> [Pt; 4] {
    [[v[0], v[1]], [v[2], v[3]], [v[4], v[5]], [v[6], v[7]]]
}

/// `x0,y0,x1,y1`: a capture rectangle, x1 > x0 and y1 > y0, not negative.
pub fn parse_search(s: &str, what: &str) -> Result<[f64; 4], String> {
    let v: Vec<f64> = numbers(s, 4, what)?;
    if v.iter().any(|x| !x.is_finite() || *x < 0.0) || v[2] <= v[0] || v[3] <= v[1] {
        return Err(format!(
            "{what}: need 0 <= x0 < x1 and 0 <= y0 < y1, got `{s}`"
        ));
    }
    Ok([v[0], v[1], v[2], v[3]])
}

/// The `search = [x0, y0, x1, y1]` line of a calibration file's section
/// (`screen` = None: before any header), if it has one.
pub fn parse_calibration_search(
    text: &str,
    screen: Option<&str>,
) -> Result<Option<[f64; 4]>, String> {
    let mut current: Option<String> = None;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some(h) = line.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            current = Some(
                h.trim()
                    .trim_matches(|c| c == '"' || c == '\'')
                    .trim()
                    .to_string(),
            );
            continue;
        }
        let Some(rest) = line.strip_prefix("search") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        if current.as_deref() != screen {
            continue;
        }
        let inner = rest
            .trim()
            .strip_prefix('[')
            .and_then(|r| r.strip_suffix(']'))
            .ok_or("calibration: `search` must be a one-line array [x0, y0, x1, y1]")?;
        return parse_search(inner, "calibration search").map(Some);
    }
    Ok(None)
}

pub fn parse_corners(s: &str) -> Result<[Pt; 4], String> {
    let v: Vec<f64> = numbers(s, 8, "--corners")?;
    if v.iter().any(|x| !x.is_finite()) {
        return Err("--corners: numbers must be finite".into());
    }
    Ok(corners_from(&v))
}

/// Read the `corners = [x0, y0, x1, y1, x2, y2, x3, y3]` line of a
/// calibration file (TOML syntax; other keys and `#` comments are ignored):
/// the default screen's, i.e. the one before any `[section]` header.
pub fn parse_calibration(text: &str) -> Result<[Pt; 4], String> {
    parse_calibration_screen(text, None)
}

/// The corners of one screen of a calibration file. Lines before the first
/// `[section]` header belong to the default screen (`screen` = None); a
/// `[name]` header starts screen `name`. Only `corners` is read;
/// `rough_corners` and every other key are ignored.
pub fn parse_calibration_screen(text: &str, screen: Option<&str>) -> Result<[Pt; 4], String> {
    let mut current: Option<String> = None;
    let mut sections: Vec<String> = Vec::new();
    let mut found: Option<&str> = None;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some(h) = line.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            let name = h.trim().trim_matches(|c| c == '"' || c == '\'').trim();
            current = Some(name.to_string());
            if !sections.iter().any(|s| s == name) {
                sections.push(name.to_string());
            }
            continue;
        }
        let Some(rest) = line.strip_prefix("corners") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        if current.as_deref() != screen {
            continue;
        }
        let inner = rest
            .trim()
            .strip_prefix('[')
            .and_then(|r| r.strip_suffix(']'))
            .ok_or("calibration: `corners` must be a one-line array [x0, y0, ..., y3]")?;
        found = Some(inner);
        break;
    }
    if let Some(inner) = found {
        return parse_corners(inner).map_err(|e| e.replace("--corners", "calibration corners"));
    }
    match screen {
        None if sections.is_empty() => Err("calibration: no `corners = [...]` line".into()),
        None => Err(format!(
            "calibration: no top-level `corners = [...]` line (sections: {}); \
             select one with --screen <name>",
            sections.join(", ")
        )),
        Some(name) if sections.iter().any(|s| s == name) => Err(format!(
            "calibration: section [{name}] has no `corners = [...]` line \
             (`rough_corners` is not read: it is not a calibration)"
        )),
        Some(name) => Err(format!(
            "calibration: no section [{name}] (found: {})",
            if sections.is_empty() {
                "none".to_string()
            } else {
                sections.join(", ")
            }
        )),
    }
}

/// The calibration line for `corners`, rounded to 0.1 px.
pub fn calibration_line(c: &[Pt; 4]) -> String {
    let v: Vec<String> = c
        .iter()
        .flat_map(|p| p.iter())
        .map(|x| format!("{:.1}", x))
        .collect();
    format!("corners = [{}]", v.join(", "))
}

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Command, String> {
    let mut it = args.into_iter();
    let mut capture = None;
    let mut reference = None;
    let mut corners = None;
    let mut calibration = None;
    let mut screen_name = None;
    let mut save_warped = None;
    let mut save_diff = None;
    let mut params = Params::default();
    let mut detect = detect::DetectOptions::default();
    while let Some(a) = it.next() {
        if a == "-h" || a == "--help" {
            return Ok(Command::Help);
        }
        let mut value = || it.next().ok_or_else(|| format!("{a} needs a value"));
        fn num<T: std::str::FromStr>(a: &str, v: String) -> Result<T, String> {
            v.parse().map_err(|_| format!("{a}: bad number `{v}`"))
        }
        match a.as_str() {
            "--capture" => capture = Some(PathBuf::from(value()?)),
            "--reference" => reference = Some(PathBuf::from(value()?)),
            "--corners" => corners = Some(parse_corners(&value()?)?),
            "--calibration" => calibration = Some(PathBuf::from(value()?)),
            "--screen" => screen_name = Some(value()?),
            "--save-warped" => save_warped = Some(PathBuf::from(value()?)),
            "--save-diff" => save_diff = Some(PathBuf::from(value()?)),
            "--min-area" => {
                let v: f64 = num(&a, value()?)?;
                if !(v > 0.0 && v <= 1.0) {
                    return Err("--min-area must be in (0, 1]".into());
                }
                detect.min_area = v;
            }
            "--search" => detect.search = Some(parse_search(&value()?, "--search")?),
            "--ignore" => {
                let v: Vec<usize> = numbers(&value()?, 4, "--ignore")?;
                params.ignore.push([v[0], v[1], v[2], v[3]]);
            }
            "--cell" => params.cell = num(&a, value()?)?,
            "--lit-threshold" => params.lit_threshold = num(&a, value()?)?,
            "--layout-min" => params.layout_min = num(&a, value()?)?,
            "--colour-tolerance" => params.colour_tolerance = num(&a, value()?)?,
            "--colour-min" => params.colour_min = num(&a, value()?)?,
            "--present-ratio" => params.present_ratio = num(&a, value()?)?,
            "--min-region-cells" => params.min_region_cells = num(&a, value()?)?,
            _ => return Err(format!("unknown argument `{a}`")),
        }
    }
    if params.cell == 0 {
        return Err("--cell must be at least 1".into());
    }
    if screen_name.is_some() && calibration.is_none() {
        return Err("--screen needs --calibration <file>".into());
    }
    let screen = match (corners, calibration) {
        (Some(_), Some(_)) => return Err("give --corners or --calibration, not both".into()),
        (Some(c), None) => Screen::Corners(c),
        (None, Some(f)) => Screen::Calibration(f, screen_name),
        (None, None) => Screen::Detect,
    };
    Ok(Command::Run(Box::new(Args {
        capture: capture.ok_or("--capture is required")?,
        reference: reference.ok_or("--reference is required")?,
        screen,
        save_warped,
        save_diff,
        params,
        detect,
    })))
}

/// The result of one check, independent of files.
#[derive(Clone, Debug)]
pub enum Verdict {
    NotFound(String),
    Compared {
        corners: [Pt; 4],
        detected: bool,
        outcome: Box<compare::Outcome>,
        warped: Image,
    },
}

impl Verdict {
    pub fn pass(&self) -> bool {
        matches!(self, Verdict::Compared { outcome, .. } if outcome.pass)
    }

    /// The `CAMCHECK ...` line.
    pub fn line(&self, capture: &str, reference: &str) -> String {
        match self {
            Verdict::NotFound(_) => {
                format!("CAMCHECK capture={capture} reference={reference} screen=not-found verdict=FAIL")
            }
            Verdict::Compared {
                detected, outcome, ..
            } => format!(
                "CAMCHECK capture={capture} reference={reference} screen={} layout={:.3} colour={:.3} present={}/{} verdict={}",
                if *detected { "found" } else { "given" },
                outcome.layout,
                outcome.colour,
                outcome.present,
                outcome.regions,
                if outcome.pass { "PASS" } else { "FAIL" }
            ),
        }
    }
}

/// Find (or take) the screen, straighten it and compare it with `reference`.
pub fn check(
    capture: &Image,
    reference: &Image,
    corners: Option<[Pt; 4]>,
    params: &Params,
) -> Result<Verdict, String> {
    check_with(
        capture,
        reference,
        corners,
        params,
        &detect::DetectOptions::default(),
    )
}

/// [`check`] with detector options (used when `corners` is None).
pub fn check_with(
    capture: &Image,
    reference: &Image,
    corners: Option<[Pt; 4]>,
    params: &Params,
    detect_opts: &detect::DetectOptions,
) -> Result<Verdict, String> {
    check_reporting(capture, reference, corners, params, detect_opts).map(|(v, _)| v)
}

/// [`check_with`], also saying what is wrong with detected corners, if anything.
fn check_reporting(
    capture: &Image,
    reference: &Image,
    corners: Option<[Pt; 4]>,
    params: &Params,
    detect_opts: &detect::DetectOptions,
) -> Result<(Verdict, Option<&'static str>), String> {
    if (reference.width, reference.height) != (PANEL_WIDTH, PANEL_HEIGHT) {
        return Err(format!(
            "reference is {}x{}, expected {PANEL_WIDTH}x{PANEL_HEIGHT}",
            reference.width, reference.height
        ));
    }
    let (corners, detected, warning) = match corners {
        Some(c) => (c, false, None),
        None => match detect::detect_with(capture, detect_opts) {
            Ok(d) => {
                let warning = if !d.refined {
                    Some("the corners are coarse (their refinement failed)")
                } else if d.doubtful {
                    Some("the corners may reach past the screen (something lit beside it?)")
                } else {
                    None
                };
                (d.corners, true, warning)
            }
            Err(why) => return Ok((Verdict::NotFound(why), None)),
        },
    };
    let warped = homography::warp(capture, &corners, PANEL_WIDTH, PANEL_HEIGHT)
        .ok_or("corners are degenerate (three of them on a line)")?;
    let outcome = compare::compare(&warped, reference, params);
    let verdict = Verdict::Compared {
        corners,
        detected,
        outcome: Box::new(outcome),
        warped,
    };
    Ok((verdict, warning))
}

/// Run the CLI; returns the exit status.
pub fn run(args: &Args) -> Result<i32, String> {
    let capture = Image::load(&args.capture)?;
    let reference = Image::load(&args.reference)?;
    let mut detect_opts = args.detect;
    let corners = match &args.screen {
        Screen::Corners(c) => Some(*c),
        Screen::Calibration(f, name) => {
            let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
            if let Some(n) = name {
                // Not on the CAMCHECK line: other docs rely on its format.
                eprintln!("camera-compare: screen section [{n}] of {}", f.display());
            }
            let ctx = |e: String| format!("{}: {e}", f.display());
            let search = parse_calibration_search(&text, name.as_deref()).map_err(ctx)?;
            if detect_opts.search.is_none() {
                detect_opts.search = search;
            }
            match parse_calibration_screen(&text, name.as_deref()) {
                Ok(c) => Some(c),
                // A section with only `search` asks for detection inside it.
                Err(e) if search.is_some() && e.contains("no `corners") => None,
                Err(e) if search.is_some() && e.contains("no top-level `corners") => None,
                Err(e) => return Err(ctx(e)),
            }
        }
        Screen::Detect => None,
    };
    if let Some(c) = &corners {
        homography::check_corners(c, capture.width, capture.height)?;
    }
    let (verdict, warning) =
        check_reporting(&capture, &reference, corners, &args.params, &detect_opts)?;
    if let Some(why) = warning {
        eprintln!(
            "camera-compare: warning: {why}; \
             do not save them as a calibration; \
             --calibration or --corners gives a reliable result"
        );
    }
    match &verdict {
        Verdict::NotFound(why) => eprintln!("screen not found: {why}"),
        Verdict::Compared {
            corners,
            detected,
            outcome,
            warped,
        } => {
            if let Some(why) = orientation::warning(outcome, &reference, &args.params) {
                eprintln!("camera-compare: warning: {why}");
            }
            if let Some(p) = &args.save_warped {
                warped.save(p)?;
            }
            if let Some(p) = &args.save_diff {
                compare::diff_image(outcome, &reference, args.params.cell).save(p)?;
            }
            // Only after the saves: a run that fails prints no corners.
            if *detected {
                println!("{}", calibration_line(corners));
            }
        }
    }
    println!(
        "{}",
        verdict.line(&display(&args.capture), &display(&args.reference))
    );
    Ok(if verdict.pass() { 0 } else { 1 })
}

fn display(p: &Path) -> String {
    p.display().to_string()
}
