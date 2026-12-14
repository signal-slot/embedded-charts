//! Find the FRDM shield's boot calibration pattern in a still.
//!
//! The pattern (`hardware/frdm-shield`, `draw_boot`) is a black 320x240
//! panel with a 2-px white border and filled 12x12 squares in the panel
//! corners: top-left red, top-right green, bottom-right blue, bottom-left
//! yellow (Rgb565 primaries). The squares' centres are panel (6, 6),
//! (314, 6), (314, 234) and (6, 234).
//!
//! Every pixel is classified by hue (with saturation and chroma floors, so
//! the white border, white text, the black panel and the dark desk drop
//! out). For each colour the strongest 8-connected blob is kept and its
//! centre measured with a soft half-maximum chroma weight, which puts the
//! edge where the chroma is half the blob's peak whether the square fades
//! into black (blur) or into white (blur against the border, overexposure).
//! The homography that takes the four panel centres to the four blob
//! centres then gives the panel's outer corners, and the order of the
//! colours around the quad gives the rotation and whether the view is
//! mirrored.

use camera_compare::homography::{rect_corners, Homography, Pt};
use camera_compare::img::Image;

/// Panel size of the shield.
pub const PANEL_WIDTH: usize = 320;
pub const PANEL_HEIGHT: usize = 240;

/// Side of the corner squares in panel pixels (frdm-shield's `SIDE`).
pub const SQUARE_SIDE: f64 = 12.0;

/// A pixel counts towards a colour only with at least this saturation
/// ((max - min) / max).
pub const SATURATION_MIN: f32 = 0.35;

/// ... and at least this chroma (max - min, on a 0..1 scale) to seed a blob.
pub const CHROMA_MIN: f32 = 0.10;

/// Blobs with fewer seed pixels than this are noise.
pub const PIXELS_MIN: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Red,
    Green,
    Blue,
    Yellow,
}

impl Colour {
    /// In panel corner order: TL, TR, BR, BL.
    pub const ALL: [Colour; 4] = [Colour::Red, Colour::Green, Colour::Blue, Colour::Yellow];

    pub fn name(self) -> &'static str {
        match self {
            Colour::Red => "red",
            Colour::Green => "green",
            Colour::Blue => "blue",
            Colour::Yellow => "yellow",
        }
    }

    /// Centre of this colour's square in panel pixels.
    pub fn panel_centre(self) -> Pt {
        let h = SQUARE_SIDE / 2.0;
        let (w, ht) = (PANEL_WIDTH as f64, PANEL_HEIGHT as f64);
        match self {
            Colour::Red => [h, h],
            Colour::Green => [w - h, h],
            Colour::Blue => [w - h, ht - h],
            Colour::Yellow => [h, ht - h],
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Hue in degrees (0..360), saturation and chroma of an RGB pixel.
pub fn hsc(p: [f32; 3]) -> (f32, f32, f32) {
    let [r, g, b] = p.map(|v| v.clamp(0.0, 1.0));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let c = max - min;
    if c <= 0.0 || max <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let h = if max == r {
        60.0 * ((g - b) / c)
    } else if max == g {
        60.0 * ((b - r) / c + 2.0)
    } else {
        60.0 * ((r - g) / c + 4.0)
    };
    (h.rem_euclid(360.0), c / max, c)
}

/// The colour a hue belongs to. The bins are wide so a white-balance shift
/// (red towards orange, yellow towards orange or lime, blue towards cyan)
/// keeps the class; magenta (290..320) belongs to no square.
pub fn hue_class(h: f32) -> Option<Colour> {
    match h {
        h if !(40.0..320.0).contains(&h) => Some(Colour::Red),
        h if h < 90.0 => Some(Colour::Yellow),
        h if h < 170.0 => Some(Colour::Green),
        h if h < 290.0 => Some(Colour::Blue),
        _ => None,
    }
}

/// One coloured square found in the still.
#[derive(Clone, Debug, PartialEq)]
pub struct Blob {
    pub colour: Colour,
    /// Centre in capture pixels (pixel (i, j) covers [i, i+1) x [j, j+1)).
    pub centre: Pt,
    /// Seed pixels in the blob.
    pub pixels: usize,
    /// The blob's peak chroma (90th percentile), 0..1.
    pub peak: f32,
}

/// How the panel lies in the still.
#[derive(Clone, Debug, PartialEq)]
pub struct Orientation {
    /// Direction of the panel's +x axis in the still, degrees clockwise
    /// from the still's +x axis (image y points down), 0..360.
    pub rotation: f64,
    /// `rotation` rounded to the nearest multiple of 90 (0, 90, 180, 270).
    pub quarter: u32,
    /// True when the panel appears mirrored (its +y axis is 90 degrees
    /// counter-clockwise from its +x axis instead of clockwise).
    pub mirrored: bool,
    /// Which corner of the still's quad is panel (0, 0): "top-left",
    /// "top-right", "bottom-right" or "bottom-left".
    pub origin: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Located {
    /// In panel corner order: red (TL), green (TR), blue (BR), yellow (BL).
    pub blobs: [Blob; 4],
    /// Panel outer corners TL, TR, BR, BL in capture pixels.
    pub corners: [Pt; 4],
    pub orientation: Orientation,
}

/// Seed pixels must reach this fraction of the colour's strongest chroma
/// in the region, so a warm desk (weakly red) or white text under a white-
/// balance error (weakly blue) does not seed blobs next to the squares.
pub const SEED_FRACTION: f32 = 0.4;

/// ... and this fraction of the strongest chroma of any colour, so a colour
/// that is not there (only noise or a tinted desk) finds no blob.
pub const ABSENT_FRACTION: f32 = 0.25;

/// Candidate blobs kept per colour (the strongest ones).
pub const CANDIDATES: usize = 4;

/// A square's measured area may differ from the area the homography
/// predicts for it by at most this factor.
pub const AREA_RATIO_MAX: f64 = 4.0;

/// Per pixel of the search region: the colour class and chroma.
struct Classified {
    x0: usize,
    y0: usize,
    w: usize,
    h: usize,
    class: Vec<Option<(Colour, f32)>>,
}

impl Classified {
    fn new(img: &Image, [x0, y0, x1, y1]: [usize; 4]) -> Self {
        let (w, h) = (x1 - x0, y1 - y0);
        let mut class = Vec::with_capacity(w * h);
        for y in y0..y1 {
            for x in x0..x1 {
                let (hue, s, c) = hsc(img.get(x, y));
                class.push(if s >= SATURATION_MIN {
                    hue_class(hue).map(|k| (k, c))
                } else {
                    None
                });
            }
        }
        Self {
            x0,
            y0,
            w,
            h,
            class,
        }
    }

    fn chroma(&self, i: usize, k: Colour) -> Option<f32> {
        match self.class[i] {
            Some((kk, c)) if kk == k => Some(c),
            _ => None,
        }
    }

    /// 8-connected blobs of colour `k` seeded at chroma >= `floor`,
    /// strongest (sum of chroma) first, at most [`CANDIDATES`].
    fn blobs(&self, k: Colour, floor: f32) -> Vec<Vec<usize>> {
        let (w, h) = (self.w, self.h);
        let seed = |i: usize| self.chroma(i, k).is_some_and(|c| c >= floor);
        let mut seen = vec![false; w * h];
        let mut stack = Vec::new();
        let mut out: Vec<(f32, Vec<usize>)> = Vec::new();
        for start in 0..w * h {
            if seen[start] || !seed(start) {
                continue;
            }
            let mut members = Vec::new();
            let mut score = 0.0f32;
            seen[start] = true;
            stack.push(start);
            while let Some(i) = stack.pop() {
                members.push(i);
                score += self.chroma(i, k).unwrap_or(0.0);
                let (px, py) = ((i % w) as i64, (i / w) as i64);
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (nx, ny) = (px + dx, py + dy);
                        if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                            continue;
                        }
                        let n = ny as usize * w + nx as usize;
                        if !seen[n] && seed(n) {
                            seen[n] = true;
                            stack.push(n);
                        }
                    }
                }
            }
            if members.len() >= PIXELS_MIN {
                out.push((score, members));
            }
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0));
        out.truncate(CANDIDATES);
        out.into_iter().map(|(_, m)| m).collect()
    }

    /// Centre, soft area, seed count and peak of the blob `members`.
    fn measure(&self, k: Colour, members: &[usize]) -> (Blob, f64) {
        let w = self.w;
        let mut cs: Vec<f32> = members
            .iter()
            .map(|&i| self.chroma(i, k).unwrap_or(0.0))
            .collect();
        cs.sort_by(f32::total_cmp);
        let peak = cs[(cs.len() - 1) * 9 / 10];
        // Measure over the blob's bounding box grown by 2 px, so the faint
        // edge pixels below the seed floor still count with their weight.
        let (mut bx0, mut by0, mut bx1, mut by1) = (self.w, self.h, 0, 0);
        for &i in members {
            let (px, py) = (i % w, i / w);
            bx0 = bx0.min(px);
            by0 = by0.min(py);
            bx1 = bx1.max(px);
            by1 = by1.max(py);
        }
        let (bx0, by0) = (bx0.saturating_sub(2), by0.saturating_sub(2));
        let (bx1, by1) = ((bx1 + 3).min(self.w), (by1 + 3).min(self.h));
        let (mut sw, mut sx, mut sy) = (0.0f64, 0.0f64, 0.0f64);
        for py in by0..by1 {
            for px in bx0..bx1 {
                let Some(c) = self.chroma(py * w + px, k) else {
                    continue;
                };
                // Soft half-maximum: 0 below 30 % of the peak, 1 above 70 %.
                let wt = f64::from(((c / peak - 0.3) / 0.4).clamp(0.0, 1.0));
                sw += wt;
                sx += wt * (self.x0 + px) as f64;
                sy += wt * (self.y0 + py) as f64;
            }
        }
        (
            Blob {
                colour: k,
                centre: [sx / sw + 0.5, sy / sw + 0.5],
                pixels: members.len(),
                peak,
            },
            sw,
        )
    }
}

/// `[x0, y0, x1, y1]` clamped to the image; `None` when empty.
fn clamp_region(img: &Image, region: Option<[usize; 4]>) -> Option<[usize; 4]> {
    let [x0, y0, x1, y1] = region.unwrap_or([0, 0, img.width, img.height]);
    let (x1, y1) = (x1.min(img.width), y1.min(img.height));
    (x0 < x1 && y0 < y1).then_some([x0, y0, x1, y1])
}

fn cross(o: Pt, a: Pt, b: Pt) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// Area scale (capture px^2 per panel px^2) of `hom` at panel point `p`.
fn area_scale(hom: &Homography, p: Pt) -> f64 {
    let d = 0.5;
    let a = hom.apply([p[0] - d, p[1]]);
    let b = hom.apply([p[0] + d, p[1]]);
    let c = hom.apply([p[0], p[1] - d]);
    let e = hom.apply([p[0], p[1] + d]);
    let (ux, uy) = ((b[0] - a[0]) / (2.0 * d), (b[1] - a[1]) / (2.0 * d));
    let (vx, vy) = ((e[0] - c[0]) / (2.0 * d), (e[1] - c[1]) / (2.0 * d));
    (ux * vy - uy * vx).abs()
}

/// How well four measured squares fit the pattern: `None` unless their
/// centres form a convex quad (either turning direction) and each square's
/// area is within [`AREA_RATIO_MAX`] of what the homography of the centres
/// predicts; otherwise the sum of |ln(area / predicted)| (lower is better).
fn fit(blobs: &[(Blob, f64); 4]) -> Option<(f64, Homography)> {
    let centres: [Pt; 4] = std::array::from_fn(|i| blobs[i].0.centre);
    let turns: [f64; 4] =
        std::array::from_fn(|i| cross(centres[i], centres[(i + 1) % 4], centres[(i + 2) % 4]));
    if !(turns.iter().all(|&t| t > 0.0) || turns.iter().all(|&t| t < 0.0)) {
        return None;
    }
    let panel = Colour::ALL.map(Colour::panel_centre);
    let hom = Homography::from_points(&panel, &centres)?;
    let mut cost = 0.0;
    for (i, (_, area)) in blobs.iter().enumerate() {
        let predicted = area_scale(&hom, panel[i]) * SQUARE_SIDE * SQUARE_SIDE;
        let r = area / predicted;
        if !(r.is_finite() && (1.0 / AREA_RATIO_MAX..=AREA_RATIO_MAX).contains(&r)) {
            return None;
        }
        cost += r.ln().abs();
    }
    Some((cost, hom))
}

/// Find the four coloured squares in `img`, inside `region` (`[x0, y0, x1,
/// y1]`, capture pixels, end exclusive) if given, and the homography from
/// panel to capture pixels through their centres. Errors name the missing
/// colours.
pub fn find_squares(
    img: &Image,
    region: Option<[usize; 4]>,
) -> Result<([Blob; 4], Homography), String> {
    let r @ [x0, y0, x1, y1] = clamp_region(img, region)
        .ok_or_else(|| "--region is empty or outside the capture".to_string())?;
    let cl = Classified::new(img, r);
    let strongest = Colour::ALL.map(|k| {
        (0..cl.class.len())
            .filter_map(|i| cl.chroma(i, k))
            .fold(0.0f32, f32::max)
    });
    let overall = strongest.iter().copied().fold(0.0f32, f32::max);
    let candidates: [Vec<(Blob, f64)>; 4] = Colour::ALL.map(|k| {
        let floor = CHROMA_MIN
            .max(SEED_FRACTION * strongest[k.index()])
            .max(ABSENT_FRACTION * overall);
        cl.blobs(k, floor)
            .iter()
            .map(|m| cl.measure(k, m))
            .collect()
    });

    let names = |found: bool| -> Vec<&str> {
        Colour::ALL
            .iter()
            .filter(|k| candidates[k.index()].is_empty() != found)
            .map(|k| k.name())
            .collect()
    };
    let missing = names(false);
    if !missing.is_empty() {
        let found = names(true);
        return Err(format!(
            "boot pattern: found {} of the 4 corner squares; missing {} \
             (found: {}; searched x {x0}..{x1}, y {y0}..{y1}). Is the boot \
             pattern on the panel, the exposure fixed and the region right?",
            found.len(),
            missing.join(", "),
            if found.is_empty() {
                "none".to_string()
            } else {
                found.join(", ")
            }
        ));
    }

    // The best-fitting combination of candidates (at most 4^4).
    let mut best: Option<(f64, [usize; 4], Homography)> = None;
    let [n0, n1, n2, n3] = candidates.each_ref().map(Vec::len);
    for a in 0..n0 {
        for b in 0..n1 {
            for c in 0..n2 {
                for d in 0..n3 {
                    let pick = [a, b, c, d];
                    let blobs = std::array::from_fn(|i| candidates[i][pick[i]].clone());
                    if let Some((cost, hom)) = fit(&blobs) {
                        if best.as_ref().is_none_or(|(bc, _, _)| cost < *bc) {
                            best = Some((cost, pick, hom));
                        }
                    }
                }
            }
        }
    }
    let Some((_, pick, hom)) = best else {
        let list: Vec<String> = Colour::ALL
            .iter()
            .map(|k| {
                let (b, _) = &candidates[k.index()][0];
                format!(
                    "{} ({:.1}, {:.1}) {} px",
                    k.name(),
                    b.centre[0],
                    b.centre[1],
                    b.pixels
                )
            })
            .collect();
        return Err(format!(
            "boot pattern: no combination of the coloured blobs found forms the \
             pattern (a convex quadrilateral red, green, blue, yellow with \
             squares of matching size); strongest: {}. Another coloured object \
             was probably picked; narrow the search down with --region",
            list.join(", ")
        ));
    };
    Ok((
        std::array::from_fn(|i| candidates[i][pick[i]].0.clone()),
        hom,
    ))
}

/// The orientation of a panel whose outer corners (panel order TL, TR, BR,
/// BL) are `c` in the still.
pub fn orientation(c: &[Pt; 4]) -> Orientation {
    let ax = [
        (c[1][0] - c[0][0]) + (c[2][0] - c[3][0]),
        (c[1][1] - c[0][1]) + (c[2][1] - c[3][1]),
    ];
    let ay = [
        (c[3][0] - c[0][0]) + (c[2][0] - c[1][0]),
        (c[3][1] - c[0][1]) + (c[2][1] - c[1][1]),
    ];
    let rotation = ax[1].atan2(ax[0]).to_degrees().rem_euclid(360.0);
    let quarter = ((rotation / 90.0).round() as u32 % 4) * 90;
    let mirrored = ax[0] * ay[1] - ax[1] * ay[0] < 0.0;
    let mid = [
        c.iter().map(|p| p[0]).sum::<f64>() / 4.0,
        c.iter().map(|p| p[1]).sum::<f64>() / 4.0,
    ];
    let origin = match (c[0][0] < mid[0], c[0][1] < mid[1]) {
        (true, true) => "top-left",
        (false, true) => "top-right",
        (false, false) => "bottom-right",
        (true, false) => "bottom-left",
    };
    Orientation {
        rotation,
        quarter,
        mirrored,
        origin,
    }
}

/// Find the boot pattern and the panel's outer corners.
pub fn locate(img: &Image, region: Option<[usize; 4]>) -> Result<Located, String> {
    let (blobs, hom) = find_squares(img, region)?;
    let corners = rect_corners(PANEL_WIDTH, PANEL_HEIGHT).map(|p| hom.apply(p));
    let orientation = orientation(&corners);
    Ok(Located {
        blobs,
        corners,
        orientation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hues_of_the_primaries_and_shifted_ones() {
        let class = |p: [f32; 3]| {
            let (h, s, _) = hsc(p);
            assert!(s >= SATURATION_MIN, "{p:?}");
            hue_class(h)
        };
        assert_eq!(class([1.0, 0.0, 0.0]), Some(Colour::Red));
        assert_eq!(class([1.0, 0.45, 0.2]), Some(Colour::Red)); // orange-ish
        assert_eq!(class([1.0, 0.2, 0.3]), Some(Colour::Red)); // pinkish
        assert_eq!(class([1.0, 1.0, 0.0]), Some(Colour::Yellow));
        assert_eq!(class([1.0, 0.8, 0.1]), Some(Colour::Yellow));
        assert_eq!(class([0.75, 1.0, 0.0]), Some(Colour::Yellow));
        assert_eq!(class([0.0, 1.0, 0.0]), Some(Colour::Green));
        assert_eq!(class([0.0, 0.0, 1.0]), Some(Colour::Blue));
        assert_eq!(class([0.2, 0.6, 1.0]), Some(Colour::Blue));
        assert_eq!(class([1.0, 0.0, 1.0]), None);
        // White, grey and black are not saturated.
        assert!(hsc([1.0, 1.0, 1.0]).1 < SATURATION_MIN);
        assert!(hsc([0.5, 0.48, 0.45]).1 < SATURATION_MIN);
        assert_eq!(hsc([0.0; 3]), (0.0, 0.0, 0.0));
    }

    #[test]
    fn orientation_of_simple_quads() {
        let r = rect_corners(320, 240);
        let o = orientation(&r);
        assert_eq!((o.quarter, o.mirrored, o.origin), (0, false, "top-left"));
        // Rotated 90 degrees clockwise: TL is at the still's top right.
        let rot: [Pt; 4] = [[240.0, 0.0], [240.0, 320.0], [0.0, 320.0], [0.0, 0.0]];
        let o = orientation(&rot);
        assert_eq!((o.quarter, o.mirrored, o.origin), (90, false, "top-right"));
        assert!((o.rotation - 90.0).abs() < 1e-9);
        // Mirrored left-right.
        let m: [Pt; 4] = [r[1], r[0], r[3], r[2]];
        let o = orientation(&m);
        assert_eq!((o.quarter, o.mirrored, o.origin), (180, true, "top-right"));
    }

    #[test]
    fn panel_centres_match_frdm_shield() {
        assert_eq!(Colour::Red.panel_centre(), [6.0, 6.0]);
        assert_eq!(Colour::Green.panel_centre(), [314.0, 6.0]);
        assert_eq!(Colour::Blue.panel_centre(), [314.0, 234.0]);
        assert_eq!(Colour::Yellow.panel_centre(), [6.0, 234.0]);
    }
}
