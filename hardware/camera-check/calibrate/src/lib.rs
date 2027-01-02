//! Refine a screen's four corners in a camera still.
//!
//! The panel's black edge usually can't be seen in a tailvision-02 still, so
//! the corners come from the content: with a known frame on the panel, start
//! from rough corners, straighten the still with them, and move each corner
//! (and the whole quad) in shrinking steps to maximise the correlation of the
//! straightened, lightly blurred luma with the reference. See README.md.
//!
//! Image loading, the homography and the colour warp come from
//! camera-compare's library; the luma warp and the search are here.

use std::path::PathBuf;

pub mod boot;

use camera_compare::homography::{self, rect_corners, Homography, Pt};
use camera_compare::img::{Gray, Image};

/// Box-blur radius (reference pixels) applied to both the straightened
/// capture and the reference before correlating: it widens the basin of the
/// search and hides the camera's softness and moiré.
pub const BLUR_RADIUS: usize = 1;

/// Corner step sizes in capture pixels, coarse to fine.
pub const STEPS: [f64; 5] = [4.0, 2.0, 1.0, 0.5, 0.25];

/// At most this many accepted moves per step size (a safety stop; the
/// search normally ends far earlier).
pub const MAX_MOVES_PER_STEP: usize = 200;

/// A move must raise the correlation by more than this to be taken.
pub const MIN_GAIN: f64 = 1e-7;

/// The second search of `--corners` starts at least this far (capture
/// pixels) from every fitted corner.
pub const RESTART_MIN_OFFSET: f64 = 4.0;

/// The two searches of `--corners` may differ by this much at a corner.
pub const RESTART_TOLERANCE: f64 = 1.0;

/// Refinement may move a `--boot-pattern` corner by this much.
pub const BOOT_MOVE_MAX: f64 = 2.0;

/// Width / height a located panel may have (the panel itself is 4:3).
pub const ASPECT: std::ops::RangeInclusive<f64> = 1.0..=1.8;

/// The larger of two opposite sides of a located panel may be this many
/// times the smaller.
pub const OPPOSITE_SIDES_MAX: f64 = 1.45;

/// A final correlation below this is a poor fit.
pub const CORRELATION_MIN: f64 = 0.6;

pub const USAGE: &str = "\
camera-calibrate: refine a screen's four corners in a camera still by
correlating the straightened view with a known reference frame.

USAGE:
    camera-calibrate --capture <still.(jpg|png)> --reference <ref.png>
                     --corners x0,y0,x1,y1,x2,y2,x3,y3
                     [--ignore x,y,w,h]... [--save-warped <out.png>]
    camera-calibrate --boot-pattern --capture <still.(jpg|png)>
                     [--region x0,y0,x1,y1] [--reference <boot.png>
                     [--ignore x,y,w,h]...] [--save-warped <out.png>]

The corners are rough top-left, top-right, bottom-right and bottom-left
outer corners of the visible panel area in capture pixels (panel order: TL
is the corner of the panel's pixel (0,0), wherever it is in the still).
The panel must show exactly the reference (normally 320x240).

With --boot-pattern the rough corners come from the FRDM shield's boot
calibration pattern (frdm-shield draw_boot: black panel, white border,
12x12 squares in the corners, TL red, TR green, BR blue, BL yellow): the
four squares are found by colour, and the homography of their centres
gives the panel's outer corners, its rotation and whether it is mirrored.
With --reference (a rendered boot pattern) the corners are then refined.

OPTIONS:
    --capture <file>       camera still (PNG or JPEG)
    --boot-pattern         find the corners from the boot pattern's squares
    --region <x0,y0,x1,y1> with --boot-pattern: search only this capture-
                           pixel box (end exclusive)
    --reference <file>     reference PNG of what the panel shows
    --corners <8 numbers>  rough panel corners, TL TR BR BL, as x,y pairs
    --ignore <x,y,w,h>     leave a reference-pixel rectangle out of the
                           correlation (repeatable)
    --save-warped <file>   write the capture straightened with the refined
                           corners, at the reference's size (320x240 for
                           --boot-pattern without --reference)
    -h, --help             print this help

OUTPUT:
    start correlation=<c> corners=[...]
    end correlation=<c> moves=<n> evaluations=<n>
    corners = [x0, y0, x1, y1, x2, y2, x3, y3]     (rounded to 0.1 px)

  with --boot-pattern, before those (start/end only with --reference):
    square <colour> centre=(x, y) pixels=<n> peak=<chroma>   (x4)
    orientation rotation=<deg> quarter=<0|90|180|270> mirrored=<yes|no>
    panel (0,0) is the <top-left|top-right|bottom-right|bottom-left> corner
    boot corners=[...]                              (only with --reference)
  The last line is always the `corners = [...]` line.

WARNINGS (standard error; the output and exit status stay the same):
    with --corners, if a second search from the opposite side ends more
    than 1 px away; with --boot-pattern, if refinement moves a corner more
    than 2 px, the panel's shape is unlikely or one square has more than
    twice the pixels of another; with --reference, if the final correlation
    is below 0.6.

EXIT STATUS: 0 done, 2 error (bad arguments, unreadable image, degenerate
corners, fewer than four boot squares found: the message names the missing
colours).
";

#[derive(Clone, Debug, PartialEq)]
pub struct Args {
    pub capture: PathBuf,
    /// Required unless `boot_pattern`.
    pub reference: Option<PathBuf>,
    /// Required unless `boot_pattern` (then not allowed).
    pub corners: Option<[Pt; 4]>,
    pub ignore: Vec<[usize; 4]>,
    pub save_warped: Option<PathBuf>,
    pub boot_pattern: bool,
    /// `[x0, y0, x1, y1]`, only with `boot_pattern`.
    pub region: Option<[usize; 4]>,
}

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

pub fn parse_corners(s: &str) -> Result<[Pt; 4], String> {
    let v: Vec<f64> = numbers(s, 8, "--corners")?;
    if v.iter().any(|x| !x.is_finite()) {
        return Err("--corners: numbers must be finite".into());
    }
    Ok([[v[0], v[1]], [v[2], v[3]], [v[4], v[5]], [v[6], v[7]]])
}

pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> Result<Command, String> {
    let mut it = args.into_iter();
    let mut capture = None;
    let mut reference = None;
    let mut corners = None;
    let mut ignore = Vec::new();
    let mut save_warped = None;
    let mut boot_pattern = false;
    let mut region = None;
    while let Some(a) = it.next() {
        if a == "-h" || a == "--help" {
            return Ok(Command::Help);
        }
        let mut value = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--capture" => capture = Some(PathBuf::from(value()?)),
            "--reference" => reference = Some(PathBuf::from(value()?)),
            "--corners" => corners = Some(parse_corners(&value()?)?),
            "--save-warped" => save_warped = Some(PathBuf::from(value()?)),
            "--boot-pattern" => boot_pattern = true,
            "--region" => {
                let v: Vec<usize> = numbers(&value()?, 4, "--region")?;
                if v[2] <= v[0] || v[3] <= v[1] {
                    return Err("--region: need x0 < x1 and y0 < y1".into());
                }
                region = Some([v[0], v[1], v[2], v[3]]);
            }
            "--ignore" => {
                let v: Vec<usize> = numbers(&value()?, 4, "--ignore")?;
                ignore.push([v[0], v[1], v[2], v[3]]);
            }
            _ => return Err(format!("unknown argument `{a}`")),
        }
    }
    let capture = capture.ok_or("--capture is required")?;
    if boot_pattern {
        if corners.is_some() {
            return Err("--corners and --boot-pattern exclude each other".into());
        }
        if reference.is_none() && !ignore.is_empty() {
            return Err("--ignore needs --reference".into());
        }
    } else {
        if region.is_some() {
            return Err("--region needs --boot-pattern".into());
        }
        if reference.is_none() {
            return Err("--reference is required".into());
        }
        if corners.is_none() {
            return Err("--corners is required".into());
        }
    }
    Ok(Command::Run(Box::new(Args {
        capture,
        reference,
        corners,
        ignore,
        save_warped,
        boot_pattern,
        region,
    })))
}

/// The calibration line for `corners`, rounded to 0.1 px.
pub fn corners_line(c: &[Pt; 4]) -> String {
    let v: Vec<String> = c
        .iter()
        .flat_map(|p| p.iter())
        .map(|x| {
            let s = format!("{x:.1}");
            // No "-0.0".
            if s == "-0.0" {
                "0.0".into()
            } else {
                s
            }
        })
        .collect();
    format!("corners = [{}]", v.join(", "))
}

/// Straighten the quad `corners` of `capture` to `width` x `height` luma
/// with bilinear sampling (n x n samples per output pixel when the quad is
/// larger than the output, as camera-compare's colour warp does).
pub fn warp_gray(capture: &Gray, corners: &[Pt; 4], width: usize, height: usize) -> Option<Gray> {
    let h = Homography::from_points(&rect_corners(width, height), corners)?;
    let side = |a: Pt, b: Pt| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let sx = (side(corners[0], corners[1]).max(side(corners[3], corners[2])) / width as f64).ceil();
    let sy =
        (side(corners[0], corners[3]).max(side(corners[1], corners[2])) / height as f64).ceil();
    let n = sx.max(sy).clamp(1.0, 4.0) as usize;
    let inv = 1.0 / (n * n) as f32;
    let mut values = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let mut acc = 0.0f32;
            for j in 0..n {
                for i in 0..n {
                    let u = x as f64 + (i as f64 + 0.5) / n as f64;
                    let v = y as f64 + (j as f64 + 0.5) / n as f64;
                    let [cx, cy] = h.apply([u, v]);
                    acc += capture.sample(cx, cy);
                }
            }
            values.push(acc * inv);
        }
    }
    Some(Gray {
        width,
        height,
        values,
    })
}

/// The reference, prepared once: blurred luma, centred over the pixels that
/// count.
pub struct Target {
    pub width: usize,
    pub height: usize,
    /// Pixels that count (not in an ignored rectangle).
    mask: Vec<bool>,
    /// Blurred reference luma minus its mean over the mask (0 elsewhere).
    centred: Vec<f64>,
    /// Sum of squares of `centred`.
    energy: f64,
}

impl Target {
    pub fn new(reference: &Image, ignore: &[[usize; 4]]) -> Result<Self, String> {
        let (width, height) = (reference.width, reference.height);
        if width < 8 || height < 8 {
            return Err(format!("reference is only {width}x{height}"));
        }
        let mut mask = vec![true; width * height];
        for &[x, y, w, h] in ignore {
            for yy in y.min(height)..y.saturating_add(h).min(height) {
                for xx in x.min(width)..x.saturating_add(w).min(width) {
                    mask[yy * width + xx] = false;
                }
            }
        }
        let blurred = reference.luma().box_blur(BLUR_RADIUS);
        let n = mask.iter().filter(|&&m| m).count();
        if n == 0 {
            return Err("--ignore leaves no reference pixel".into());
        }
        let mean = blurred
            .values
            .iter()
            .zip(&mask)
            .filter(|(_, &m)| m)
            .map(|(&v, _)| f64::from(v))
            .sum::<f64>()
            / n as f64;
        let centred: Vec<f64> = blurred
            .values
            .iter()
            .zip(&mask)
            .map(|(&v, &m)| if m { f64::from(v) - mean } else { 0.0 })
            .collect();
        let energy = centred.iter().map(|v| v * v).sum::<f64>();
        if energy <= 0.0 {
            return Err("reference is flat (one colour) where it counts".into());
        }
        Ok(Self {
            width,
            height,
            mask,
            centred,
            energy,
        })
    }

    /// Pearson correlation of the straightened, blurred capture luma with
    /// the blurred reference luma; `None` for degenerate corners. A flat
    /// view correlates 0.
    pub fn correlation(&self, capture: &Gray, corners: &[Pt; 4]) -> Option<f64> {
        let view = warp_gray(capture, corners, self.width, self.height)?.box_blur(BLUR_RADIUS);
        let mut n = 0usize;
        let mut sum = 0.0f64;
        for (&v, &m) in view.values.iter().zip(&self.mask) {
            if m {
                sum += f64::from(v);
                n += 1;
            }
        }
        let mean = sum / n as f64;
        let mut cross = 0.0f64;
        let mut var = 0.0f64;
        for ((&v, &m), &r) in view.values.iter().zip(&self.mask).zip(&self.centred) {
            if m {
                let d = f64::from(v) - mean;
                cross += d * r;
                var += d * d;
            }
        }
        if var <= 0.0 {
            return Some(0.0);
        }
        Some(cross / (var * self.energy).sqrt())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Refined {
    pub start: f64,
    pub end: f64,
    pub corners: [Pt; 4],
    /// Moves taken over all step sizes.
    pub moves: usize,
    /// Correlations computed.
    pub evaluations: usize,
}

/// The candidate quads one `step` away from `c`: each corner moved by
/// +-step in x and in y (16), then the whole quad (4). Fixed order, so the
/// search is deterministic.
fn neighbours(c: &[Pt; 4], step: f64) -> Vec<[Pt; 4]> {
    const DIRS: [[f64; 2]; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
    let mut out = Vec::with_capacity(20);
    for i in 0..4 {
        for d in DIRS {
            let mut q = *c;
            q[i][0] += d[0] * step;
            q[i][1] += d[1] * step;
            out.push(q);
        }
    }
    for d in DIRS {
        out.push(c.map(|p| [p[0] + d[0] * step, p[1] + d[1] * step]));
    }
    out
}

/// Hill-climb from `start` through [`STEPS`]: at each step size take the
/// best of the 20 neighbouring quads while it raises the correlation, then
/// halve the step. Deterministic (fixed order, ties keep the earlier one).
pub fn refine(capture: &Gray, target: &Target, start: &[Pt; 4]) -> Result<Refined, String> {
    let degenerate = || "corners are degenerate (three of them on a line)".to_string();
    let first = target.correlation(capture, start).ok_or_else(degenerate)?;
    let mut best = (*start, first);
    let mut moves = 0;
    let mut evaluations = 1;
    for step in STEPS {
        for _ in 0..MAX_MOVES_PER_STEP {
            let mut round = best;
            for q in neighbours(&best.0, step) {
                evaluations += 1;
                if let Some(c) = target.correlation(capture, &q) {
                    if c > round.1 + MIN_GAIN {
                        round = (q, c);
                    }
                }
            }
            if round.1 > best.1 {
                best = round;
                moves += 1;
            } else {
                break;
            }
        }
    }
    Ok(Refined {
        start: first,
        end: best.1,
        corners: best.0,
        moves,
        evaluations,
    })
}

fn distance(a: Pt, b: Pt) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The largest distance between the same corner of `a` and of `b`.
fn largest_shift(a: &[Pt; 4], b: &[Pt; 4]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(&a, &b)| distance(a, b))
        .fold(0.0, f64::max)
}

/// Start corners on the opposite side of `fitted` from `start`: every
/// corner's movement from its start is applied once more. A movement shorter
/// than [`RESTART_MIN_OFFSET`] is lengthened to it, and a corner that did not
/// move goes that far away from the middle of the quad, so that a start that
/// was already right is tested too.
pub fn restart_start(start: &[Pt; 4], fitted: &[Pt; 4]) -> [Pt; 4] {
    let middle = [0, 1].map(|k| fitted.iter().map(|p| p[k]).sum::<f64>() / 4.0);
    std::array::from_fn(|i| {
        let (s, f) = (start[i], fitted[i]);
        let mut v = [f[0] - s[0], f[1] - s[1]];
        if v == [0.0, 0.0] {
            v = [f[0] - middle[0], f[1] - middle[1]];
        }
        let len = v[0].hypot(v[1]);
        let moved = distance(s, f);
        let scale = if len > 0.0 {
            moved.max(RESTART_MIN_OFFSET) / len
        } else {
            0.0
        };
        [f[0] + v[0] * scale, f[1] + v[1] * scale]
    })
}

/// A warning if the searches from the two starts ended apart.
pub fn restart_warning(fitted: &[Pt; 4], second: &[Pt; 4]) -> Option<String> {
    let d = largest_shift(fitted, second);
    (d > RESTART_TOLERANCE).then(|| {
        format!(
            "a second start, offset the opposite way, ended up to {d:.1} px \
             away (second {}): the reference may not hold every corner, or \
             the start was too far off; do not trust these corners without \
             checking the warped picture",
            corners_line(second).replace("corners = ", "corners=")
        )
    })
}

/// A warning if the refinement moved the boot pattern's corners far.
pub fn boot_move_warning(boot: &[Pt; 4], refined: &[Pt; 4]) -> Option<String> {
    let d = largest_shift(boot, refined);
    (d > BOOT_MOVE_MAX).then(|| {
        format!(
            "refinement moved the boot corners by up to {d:.1} px; the \
             corners on the `boot corners=` line are then normally the \
             better ones"
        )
    })
}

/// A warning if the panel `c` (TL TR BR BL in panel order) is far from the
/// shape of a 4:3 panel seen from the front. A steep view does that too.
pub fn shape_warning(c: &[Pt; 4]) -> Option<String> {
    let [top, right, bottom, left] = std::array::from_fn(|i| distance(c[i], c[(i + 1) % 4]));
    let aspect = (top + bottom) / (left + right);
    let ratio = |a: f64, b: f64| a.max(b) / a.min(b);
    let opposite = ratio(top, bottom).max(ratio(left, right));
    (!ASPECT.contains(&aspect) || opposite > OPPOSITE_SIDES_MAX).then(|| {
        format!(
            "the panel found does not look like a 4:3 screen seen from the \
             front (aspect ratio {aspect:.2}, opposite sides differ by a \
             factor of {opposite:.2}); please look at the warped picture \
             (--save-warped), which is right if the view is just steep"
        )
    })
}

/// A warning if the largest of the boot pattern's squares has more than
/// twice the pixels of the smallest: a coloured object touching a square
/// grows its blob and moves its centre, and so the corners.
///
/// A tilted view makes an undisturbed panel's squares differ too. In
/// synthetic pinhole views (the camera of `tests/square_sizes.rs`, panel
/// about 140 to 290 px wide, tilt up to 70 degrees) the warning first
/// appeared at these tilts; the distance is in panel widths:
///
/// | distance | first warning, degrees |
/// |----------|------------------------|
/// | 1.5      | 14 to 30               |
/// | 2        | 19 to 41               |
/// | 3        | 30 to 60, or never     |
/// | 5        | 47 to 70, or never     |
/// | 9        | never                  |
///
/// Tipped about an axis along a panel side, that is where one side looks
/// about 1.2 to 1.3 times as long as the opposite one; tipped about a
/// diagonal, about 1.1 times (distance up to 3).
pub fn size_warning(blobs: &[boot::Blob; 4]) -> Option<String> {
    let [a, b, c, d] = blobs;
    let (mut small, mut large) = (a, a);
    for blob in [b, c, d] {
        if blob.pixels < small.pixels {
            small = blob;
        }
        if blob.pixels > large.pixels {
            large = blob;
        }
    }
    (large.pixels > 2 * small.pixels).then(|| {
        format!(
            "the {} square has {} pixels, more than twice the {} of the {} \
             square: a coloured object may touch a corner; please look at the \
             warped picture (--save-warped) and take the still again if the \
             corners do not fit",
            large.colour.name(),
            large.pixels,
            small.pixels,
            small.colour.name()
        )
    })
}

/// A warning if the refinement ended with a low correlation.
pub fn correlation_warning(end: f64) -> Option<String> {
    (end < CORRELATION_MIN).then(|| {
        format!(
            "final correlation {end:.4} is below {CORRELATION_MIN}: the \
             corners are probably wrong"
        )
    })
}

/// A warning if `camera-compare` would refuse `c` for a `width` x `height`
/// picture. It judges `c` as [`corners_line`] prints it, rounded to 0.1 px,
/// because that is what `camera-compare` is given.
pub fn outside_warning(c: &[Pt; 4], width: usize, height: usize) -> Option<String> {
    let refused = refusal(c, width, height)?;
    Some(format!(
        "camera-compare will refuse these corners: {refused}; the whole \
         screen must be inside the picture, so move the camera or the board \
         and take the still again"
    ))
}

/// Why `camera-compare` would refuse `c` as [`corners_line`] prints it.
fn refusal(c: &[Pt; 4], width: usize, height: usize) -> Option<String> {
    let line = corners_line(c);
    let printed = parse_corners(line.strip_prefix("corners = [")?.strip_suffix(']')?).ok()?;
    homography::check_corners(&printed, width, height).err()
}

/// [`outside_warning`] for the `refined` corners, which also says if
/// `camera-compare` would refuse the `boot` corners: a person may be told to
/// take those instead. It is one warning, also when both are refused.
fn boot_outside_warning(
    boot: &[Pt; 4],
    refined: &[Pt; 4],
    width: usize,
    height: usize,
) -> Option<String> {
    let last = outside_warning(refined, width, height);
    let Some(refused) = refusal(boot, width, height) else {
        return last;
    };
    Some(match last {
        Some(w) => format!(
            "{w}; the boot corners (the `boot corners=` line) are refused \
             too: {refused}"
        ),
        None => format!(
            "camera-compare will refuse the boot corners (the `boot \
             corners=` line): {refused}; do not use them, and if the screen \
             reaches past the edge of the picture, move the camera or the \
             board and take the still again"
        ),
    })
}

fn warn(warning: Option<String>) {
    if let Some(w) = warning {
        eprintln!("camera-calibrate: warning: {w}");
    }
}

/// Run the CLI: load, (locate,) refine, print, warn, optionally save the
/// warped view.
pub fn run(args: &Args) -> Result<(), String> {
    let capture = Image::load(&args.capture)?;
    // Loaded and checked before anything is printed.
    let target = match &args.reference {
        Some(p) => Some(Target::new(&Image::load(p)?, &args.ignore)?),
        None => None,
    };
    if let Some(c) = &args.corners {
        homography::check_corners(c, capture.width, capture.height)?;
    }
    let start = if args.boot_pattern {
        let l = boot::locate(&capture, args.region)?;
        for b in &l.blobs {
            println!(
                "square {} centre=({:.1}, {:.1}) pixels={} peak={:.2}",
                b.colour.name(),
                b.centre[0],
                b.centre[1],
                b.pixels,
                b.peak
            );
        }
        let o = &l.orientation;
        println!(
            "orientation rotation={:.1} quarter={} mirrored={}",
            o.rotation,
            o.quarter,
            if o.mirrored { "yes" } else { "no" }
        );
        println!("panel (0,0) is the {} corner", o.origin);
        warn(shape_warning(&l.corners));
        warn(size_warning(&l.blobs));
        l.corners
    } else {
        args.corners.ok_or("--corners is required")?
    };
    let Some(target) = target else {
        warn(outside_warning(&start, capture.width, capture.height));
        if let Some(p) = &args.save_warped {
            homography::warp(&capture, &start, boot::PANEL_WIDTH, boot::PANEL_HEIGHT)
                .ok_or("corners are degenerate")?
                .save(p)?;
        }
        println!("{}", corners_line(&start));
        return Ok(());
    };
    if args.boot_pattern {
        println!(
            "boot {}",
            corners_line(&start).replace("corners = ", "corners=")
        );
    }
    let luma = capture.luma();
    let r = refine(&luma, &target, &start)?;
    println!(
        "start correlation={:.4} {}",
        r.start,
        corners_line(&start).replace("corners = ", "corners=")
    );
    println!(
        "end correlation={:.4} moves={} evaluations={}",
        r.end, r.moves, r.evaluations
    );
    if args.boot_pattern {
        warn(boot_move_warning(&start, &r.corners));
    } else {
        match refine(&luma, &target, &restart_start(&start, &r.corners)) {
            Ok(second) => warn(restart_warning(&r.corners, &second.corners)),
            Err(e) => warn(Some(format!("no second search: {e}"))),
        }
    }
    warn(correlation_warning(r.end));
    let (w, h) = (capture.width, capture.height);
    warn(if args.boot_pattern {
        boot_outside_warning(&start, &r.corners, w, h)
    } else {
        outside_warning(&r.corners, w, h)
    });
    if let Some(p) = &args.save_warped {
        homography::warp(&capture, &r.corners, target.width, target.height)
            .ok_or("refined corners are degenerate")?
            .save(p)?;
    }
    println!("{}", corners_line(&r.corners));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_a_full_command_line() {
        let c = parse_args(args(
            "--capture a.jpg --reference r.png --corners 1,2,3,4,5,6,7,8.5 \
             --ignore 0,0,320,16 --ignore 1,2,3,4 --save-warped w.png",
        ))
        .unwrap();
        assert_eq!(
            c,
            Command::Run(Box::new(Args {
                capture: "a.jpg".into(),
                reference: Some("r.png".into()),
                corners: Some([[1.0, 2.0], [3.0, 4.0], [5.0, 6.0], [7.0, 8.5]]),
                ignore: vec![[0, 0, 320, 16], [1, 2, 3, 4]],
                save_warped: Some("w.png".into()),
                boot_pattern: false,
                region: None,
            }))
        );
    }

    #[test]
    fn parses_boot_pattern_command_lines() {
        let c = parse_args(args(
            "--boot-pattern --capture a.jpg --region 800,400,1200,800",
        ))
        .unwrap();
        assert_eq!(
            c,
            Command::Run(Box::new(Args {
                capture: "a.jpg".into(),
                reference: None,
                corners: None,
                ignore: vec![],
                save_warped: None,
                boot_pattern: true,
                region: Some([800, 400, 1200, 800]),
            }))
        );
        let c = parse_args(args(
            "--capture a.jpg --boot-pattern --reference boot.png --ignore 0,0,320,16",
        ))
        .unwrap();
        let Command::Run(a) = c else { panic!() };
        assert!(a.boot_pattern);
        assert_eq!(a.reference, Some("boot.png".into()));
        for bad in [
            "--boot-pattern",
            "--boot-pattern --capture a.jpg --corners 1,2,3,4,5,6,7,8",
            "--boot-pattern --capture a.jpg --region 1,2,3",
            "--boot-pattern --capture a.jpg --region 10,0,5,10",
            "--boot-pattern --capture a.jpg --ignore 0,0,1,1",
            "--capture a.jpg --reference r.png --corners 1,2,3,4,5,6,7,8 --region 0,0,9,9",
        ] {
            assert!(parse_args(args(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_bad_command_lines() {
        for bad in [
            "--reference r.png --corners 1,2,3,4,5,6,7,8",
            "--capture a.jpg --corners 1,2,3,4,5,6,7,8",
            "--capture a.jpg --reference r.png",
            "--capture a.jpg --reference r.png --corners 1,2,3",
            "--capture a.jpg --reference r.png --corners 1,2,3,4,5,6,7,x",
            "--capture a.jpg --reference r.png --corners 1,2,3,4,5,6,7,inf",
            "--capture a.jpg --reference r.png --corners 1,2,3,4,5,6,7,8 --ignore 1,2",
            "--capture a.jpg --reference r.png --corners 1,2,3,4,5,6,7,8 --frob",
            "--capture",
        ] {
            assert!(parse_args(args(bad)).is_err(), "{bad}");
        }
        assert_eq!(
            parse_args(args("--capture a.jpg --help")).unwrap(),
            Command::Help
        );
    }

    #[test]
    fn corners_line_rounds_to_a_tenth() {
        let c = [
            [891.84, 222.0],
            [1045.0, 206.25],
            [-0.04, 321.46],
            [9.99, 0.0],
        ];
        assert_eq!(
            corners_line(&c),
            "corners = [891.8, 222.0, 1045.0, 206.2, 0.0, 321.5, 10.0, 0.0]"
        );
    }

    #[test]
    fn ignore_masks_and_flat_reference_is_an_error() {
        let flat = Image::filled(32, 24, [0.5; 3]);
        assert!(Target::new(&flat, &[]).is_err());
        let mut img = flat.clone();
        img.set(3, 3, [1.0; 3]);
        assert!(Target::new(&img, &[]).is_ok());
        assert!(Target::new(&img, &[[0, 0, 10, 10]]).is_err());
        assert!(Target::new(&img, &[[0, 0, 1000, 1000]]).is_err());
    }
}
