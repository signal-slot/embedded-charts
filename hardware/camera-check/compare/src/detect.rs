//! Find the lit panel in a capture.
//!
//! The panel's black is backlit, so the whole visible area is brighter than
//! the (darker) surroundings. The capture is downscaled, thresholded against
//! the level of the image border, cleaned up, and the largest connected
//! component is taken as the panel. Its extreme points (min/max of x+y and
//! x-y) give a coarse quad, which is then refined at full resolution by
//! fitting a straight line to each edge and intersecting the lines.

use crate::homography::Pt;
use crate::img::{percentile, Gray, Image};

/// Long side of the downscaled image the segmentation runs on, in pixels.
pub const DETECT_LONG_SIDE: usize = 320;
/// The threshold is `border median + max(K * border noise, MIN_STEP)`.
pub const THRESHOLD_K_SIGMA: f32 = 6.0;
/// Minimum luma step (0..1) between surroundings and the lit panel.
pub const MIN_STEP: f32 = 0.02;
/// The panel must cover at least this fraction of the capture.
pub const MIN_AREA_FRACTION: f64 = 0.02;
/// Accepted width/height ratio of the quad (4:3 = 1.33 nominal).
pub const ASPECT_MIN: f64 = 1.0;
pub const ASPECT_MAX: f64 = 1.8;
/// The component must fill at least this fraction of its quad.
pub const MIN_FILL: f64 = 0.85;
/// Largest brightness change just inside an edge, as a share of the step from
/// surroundings to panel black, before the corners are called doubtful. Only
/// the warning uses it.
pub const EDGE_STEP_MAX: f64 = 0.12;

#[derive(Clone, Debug)]
pub struct Detection {
    /// TL, TR, BR, BL outer corners in capture pixels.
    pub corners: [Pt; 4],
    /// False when the refinement was dropped and `corners` are the coarse
    /// ones.
    pub refined: bool,
    /// True when the refined quad seems to reach past the panel on a side,
    /// e.g. to something lit beside it. The corners are not changed.
    pub doubtful: bool,
    /// Luma of the surroundings and of the panel's black (0..1).
    pub background: f32,
    pub panel_black: f32,
}

/// Options of the detector; the default is the behaviour without options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetectOptions {
    /// Smallest lit area, as a fraction of the whole capture.
    pub min_area: f64,
    /// Only look inside this capture rectangle `[x0, y0, x1, y1]` (pixels,
    /// clamped to the capture). The surroundings level is measured on its
    /// border, so keep some dark margin around the screen.
    pub search: Option<[f64; 4]>,
}

impl Default for DetectOptions {
    fn default() -> Self {
        Self {
            min_area: MIN_AREA_FRACTION,
            search: None,
        }
    }
}

pub fn detect(capture: &Image) -> Result<Detection, String> {
    detect_with(capture, &DetectOptions::default())
}

/// The part of `capture` inside `rect` and the offset of its origin.
fn crop(capture: &Image, rect: [f64; 4]) -> Result<(Image, usize, usize), String> {
    let [x0, y0, x1, y1] = rect;
    if !rect.iter().all(|v| v.is_finite()) || x1 <= x0 || y1 <= y0 {
        return Err("search rectangle must have x1 > x0 and y1 > y0".into());
    }
    let cx0 = (x0.floor().max(0.0) as usize).min(capture.width);
    let cy0 = (y0.floor().max(0.0) as usize).min(capture.height);
    let cx1 = (x1.ceil().max(0.0) as usize).min(capture.width);
    let cy1 = (y1.ceil().max(0.0) as usize).min(capture.height);
    if cx1 <= cx0 || cy1 <= cy0 {
        return Err("search rectangle is outside the capture".into());
    }
    let (w, h) = (cx1 - cx0, cy1 - cy0);
    let mut out = Image::new(w, h);
    for y in 0..h {
        let row = (cy0 + y) * capture.width + cx0;
        out.pixels[y * w..(y + 1) * w].copy_from_slice(&capture.pixels[row..row + w]);
    }
    Ok((out, cx0, cy0))
}

pub fn detect_with(capture: &Image, opts: &DetectOptions) -> Result<Detection, String> {
    let Some(rect) = opts.search else {
        return detect_in(capture, opts.min_area, capture.width * capture.height);
    };
    let (sub, ox, oy) = crop(capture, rect)?;
    let mut d = detect_in(&sub, opts.min_area, capture.width * capture.height)?;
    for c in &mut d.corners {
        c[0] += ox as f64;
        c[1] += oy as f64;
    }
    Ok(d)
}

fn detect_in(capture: &Image, min_area: f64, frame_px: usize) -> Result<Detection, String> {
    let luma = capture.luma();
    let f = (capture.width.max(capture.height) / DETECT_LONG_SIDE).max(1);
    let small = luma.downscale(f);
    let (w, h) = (small.width, small.height);
    if w < 16 || h < 16 {
        return Err("capture too small".into());
    }

    // Surroundings level and noise from a ring along the image border.
    let b = (w.min(h) / 20).max(2);
    let mut ring = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if x < b || y < b || x >= w - b || y >= h - b {
                ring.push(small.get(x, y));
            }
        }
    }
    let bg = percentile(&ring, 0.5);
    let dev: Vec<f32> = ring.iter().map(|v| (v - bg).abs()).collect();
    let sigma = 1.4826 * percentile(&dev, 0.5);
    let thr = bg + (THRESHOLD_K_SIGMA * sigma).max(MIN_STEP);

    let mut mask: Vec<bool> = small.values.iter().map(|&v| v > thr).collect();
    mask = erode(&dilate(&mask, w, h), w, h);
    let comp = largest_component(&mask, w, h).ok_or("nothing lit")?;
    let comp = fill_holes(&comp, w, h);
    let area_px = comp.iter().filter(|&&c| c).count();
    let area = area_px as f64 * (f * f) as f64;
    if area < min_area * frame_px as f64 {
        return Err(format!("lit area too small ({area:.0} px)"));
    }

    // Extreme points -> coarse corners (outer corner of the extreme pixel).
    let mut best = [(f64::MAX, 0usize, 0usize); 4];
    let mut worst = [(f64::MIN, 0usize, 0usize); 4];
    for y in 0..h {
        for x in 0..w {
            if !comp[y * w + x] {
                continue;
            }
            let (xf, yf) = (x as f64, y as f64);
            let s = xf + yf;
            let d = xf - yf;
            if s < best[0].0 {
                best[0] = (s, x, y);
            }
            if s > worst[0].0 {
                worst[0] = (s, x, y);
            }
            if d > worst[1].0 {
                worst[1] = (d, x, y);
            }
            if d < best[1].0 {
                best[1] = (d, x, y);
            }
        }
    }
    let ff = f as f64;
    let px = |(_, x, y): (f64, usize, usize), dx: f64, dy: f64| -> Pt {
        [(x as f64 + dx) * ff, (y as f64 + dy) * ff]
    };
    let coarse = [
        px(best[0], 0.0, 0.0),
        px(worst[1], 1.0, 0.0),
        px(worst[0], 1.0, 1.0),
        px(best[1], 0.0, 1.0),
    ];
    let quad_area = polygon_area(&coarse);
    if quad_area <= 0.0 || !is_convex(&coarse) {
        return Err("lit area is not a quad".into());
    }
    let fill = area / quad_area;
    if fill < MIN_FILL {
        return Err(format!("lit area is not a quad (fill {fill:.2})"));
    }
    check_aspect(&coarse)?;

    // Panel black level: a low percentile of the lit component.
    let inside: Vec<f32> = small
        .values
        .iter()
        .zip(&comp)
        .filter_map(|(&v, &c)| c.then_some(v))
        .collect();
    let panel_black = percentile(&inside, 0.2);
    if panel_black - bg < MIN_STEP {
        return Err("panel not brighter than surroundings".into());
    }

    let mid = 0.5 * (bg + panel_black);
    let smooth = luma.box_blur(1);
    let mut corners = coarse;
    let mut refined = false;
    let mut radius = 2.0 * ff + 4.0;
    for _ in 0..2 {
        match refine(&smooth, &corners, mid, radius) {
            Some(r) if check_aspect(&r).is_ok() && max_shift(&r, &coarse) <= 3.0 * ff + 6.0 => {
                corners = r;
                refined = true;
            }
            _ => break,
        }
        radius = ff + 3.0;
    }
    let step = edge_step(&smooth, &corners, 2.0 * ff + 4.0);
    Ok(Detection {
        corners,
        refined,
        doubtful: refined && step > EDGE_STEP_MAX * f64::from(panel_black - bg),
        background: bg,
        panel_black,
    })
}

fn check_aspect(q: &[Pt; 4]) -> Result<(), String> {
    let top = dist(q[0], q[1]);
    let bottom = dist(q[3], q[2]);
    let left = dist(q[0], q[3]);
    let right = dist(q[1], q[2]);
    let aspect = (top + bottom) / (left + right);
    if !(ASPECT_MIN..=ASPECT_MAX).contains(&aspect) {
        return Err(format!("aspect {aspect:.2} is far from 4:3"));
    }
    Ok(())
}

fn max_shift(a: &[Pt; 4], b: &[Pt; 4]) -> f64 {
    (0..4).map(|i| dist(a[i], b[i])).fold(0.0, f64::max)
}

fn dist(a: Pt, b: Pt) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn polygon_area(q: &[Pt; 4]) -> f64 {
    let mut s = 0.0;
    for i in 0..4 {
        let a = q[i];
        let b = q[(i + 1) % 4];
        s += a[0] * b[1] - b[0] * a[1];
    }
    0.5 * s
}

fn is_convex(q: &[Pt; 4]) -> bool {
    (0..4).all(|i| {
        let a = q[i];
        let b = q[(i + 1) % 4];
        let c = q[(i + 2) % 4];
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) > 0.0
    })
}

/// Move each edge onto the luma step: along the edge, scan from outside
/// inwards for the first crossing of `mid`, fit a line to the crossings and
/// intersect neighbouring lines.
fn refine(luma: &Gray, q: &[Pt; 4], mid: f32, radius: f64) -> Option<[Pt; 4]> {
    let mut lines = [([0.0; 2], [0.0; 2]); 4];
    for (side, line) in lines.iter_mut().enumerate() {
        let a = q[side];
        let b = q[(side + 1) % 4];
        let len = dist(a, b);
        let d = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        // Corners go clockwise on screen (y down), so outward is (dy, -dx).
        let n = [d[1], -d[0]];
        let mut pts = Vec::new();
        const SAMPLES: usize = 64;
        for k in 0..SAMPLES {
            let t = 0.1 + 0.8 * k as f64 / (SAMPLES - 1) as f64;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let at = |s: f64| luma.sample(p[0] + s * n[0], p[1] + s * n[1]);
            let mut s = radius;
            let mut prev = at(s);
            if prev >= mid {
                continue;
            }
            while s > -radius {
                let s2 = s - 0.25;
                let v = at(s2);
                if v >= mid {
                    let t = f64::from((mid - prev) / (v - prev));
                    let e = s - 0.25 * t;
                    pts.push([p[0] + e * n[0], p[1] + e * n[1]]);
                    break;
                }
                prev = v;
                s = s2;
            }
        }
        if pts.len() < SAMPLES / 4 {
            return None;
        }
        let mut fit = fit_line(&pts)?;
        let inliers: Vec<Pt> = pts
            .iter()
            .copied()
            .filter(|p| line_distance(&fit, *p) < 1.5)
            .collect();
        if inliers.len() >= SAMPLES / 4 {
            fit = fit_line(&inliers)?;
        }
        *line = fit;
    }
    let mut out = [[0.0; 2]; 4];
    for (i, corner) in out.iter_mut().enumerate() {
        // Corner i joins side i-1 (ending at it) and side i (starting at it).
        *corner = intersect(&lines[(i + 3) % 4], &lines[i])?;
    }
    is_convex(&out).then_some(out)
}

/// The largest luma difference, over the four edges, between a strip just
/// inside the edge and one deeper in the panel. The panel's black runs right
/// up to its edge, so a difference means that the quad takes in something
/// else. The 20th percentile along the strip ignores chart content.
fn edge_step(luma: &Gray, q: &[Pt; 4], radius: f64) -> f64 {
    let far = (radius + 4.0).max(0.12 * dist(q[0], q[1]).min(dist(q[1], q[2])));
    let mut worst = 0f64;
    for side in 0..4 {
        let a = q[side];
        let b = q[(side + 1) % 4];
        let len = dist(a, b);
        // Inward normal: corners go clockwise on screen (y down).
        let n = [(a[1] - b[1]) / len, (b[0] - a[0]) / len];
        let level = |depth: f64| {
            let strip: Vec<f32> = (0..64)
                .map(|k| {
                    let t = 0.05 + 0.9 * f64::from(k) / 63.0;
                    let x = a[0] + (b[0] - a[0]) * t + depth * n[0];
                    let y = a[1] + (b[1] - a[1]) * t + depth * n[1];
                    luma.sample(x, y)
                })
                .collect();
            percentile(&strip, 0.2)
        };
        let deep = level(far);
        let mut depth = 2.5;
        while depth < far - 1.0 {
            worst = worst.max(f64::from((level(depth) - deep).abs()));
            depth += 1.5;
        }
    }
    worst
}

/// Total least squares line through `pts`: (centroid, unit direction).
fn fit_line(pts: &[Pt]) -> Option<(Pt, Pt)> {
    let n = pts.len() as f64;
    let cx = pts.iter().map(|p| p[0]).sum::<f64>() / n;
    let cy = pts.iter().map(|p| p[1]).sum::<f64>() / n;
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for p in pts {
        let (dx, dy) = (p[0] - cx, p[1] - cy);
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    let angle = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    let dir = [angle.cos(), angle.sin()];
    (sxx + syy > 0.0).then_some(([cx, cy], dir))
}

fn line_distance((c, d): &(Pt, Pt), p: Pt) -> f64 {
    ((p[0] - c[0]) * d[1] - (p[1] - c[1]) * d[0]).abs()
}

fn intersect((c1, d1): &(Pt, Pt), (c2, d2): &(Pt, Pt)) -> Option<Pt> {
    let den = d1[0] * d2[1] - d1[1] * d2[0];
    if den.abs() < 1e-6 {
        return None;
    }
    let t = ((c2[0] - c1[0]) * d2[1] - (c2[1] - c1[1]) * d2[0]) / den;
    Some([c1[0] + t * d1[0], c1[1] + t * d1[1]])
}

fn dilate(m: &[bool], w: usize, h: usize) -> Vec<bool> {
    morph(m, w, h, true)
}

fn erode(m: &[bool], w: usize, h: usize) -> Vec<bool> {
    morph(m, w, h, false)
}

/// 3x3 dilation (`any`) or erosion (all); outside the image counts as unset
/// for dilation and as set for erosion, so the border does not eat the mask.
fn morph(m: &[bool], w: usize, h: usize, any: bool) -> Vec<bool> {
    let mut out = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut hit = !any;
            for dy in -1i64..=1 {
                for dx in -1i64..=1 {
                    let (xx, yy) = (x as i64 + dx, y as i64 + dy);
                    let v = if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 {
                        !any
                    } else {
                        m[yy as usize * w + xx as usize]
                    };
                    if any {
                        hit |= v;
                    } else {
                        hit &= v;
                    }
                }
            }
            out[y * w + x] = hit;
        }
    }
    out
}

/// Label 4-connected components of `m`; returns a mask of each component.
pub fn components(m: &[bool], w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    for start in 0..w * h {
        if !m[start] || seen[start] {
            continue;
        }
        let mut members = Vec::new();
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            members.push(i);
            let (x, y) = (i % w, i / w);
            let mut push = |j: usize| {
                if m[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                push(i - 1);
            }
            if x + 1 < w {
                push(i + 1);
            }
            if y > 0 {
                push(i - w);
            }
            if y + 1 < h {
                push(i + w);
            }
        }
        out.push(members);
    }
    out
}

fn largest_component(m: &[bool], w: usize, h: usize) -> Option<Vec<bool>> {
    let biggest = components(m, w, h).into_iter().max_by_key(|c| c.len())?;
    let mut out = vec![false; w * h];
    for i in biggest {
        out[i] = true;
    }
    Some(out)
}

/// Set every pixel not reachable from the border through unset pixels.
fn fill_holes(m: &[bool], w: usize, h: usize) -> Vec<bool> {
    let outside: Vec<bool> = m.iter().map(|&v| !v).collect();
    let mut reach = vec![false; w * h];
    for comp in components(&outside, w, h) {
        let touches = comp
            .iter()
            .any(|&i| i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1);
        if touches {
            for i in comp {
                reach[i] = true;
            }
        }
    }
    reach.iter().map(|&r| !r).collect()
}
