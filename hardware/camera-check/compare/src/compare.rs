//! Coarse comparison of a straightened capture with a reference frame.
//!
//! Nothing here is pixel-exact. Both images are reduced to a grid of cells
//! (8x8 pixels by default, so 40x30 for 320x240) after the capture's
//! per-channel black level and gain were matched to the reference. Three
//! scores come out of the grid:
//!
//! * layout: do lit cells sit where the reference has them, and nowhere
//!   else (with one cell of slack for misregistration and blur)? The smaller
//!   of recall and precision of the lit-cell masks.
//! * colour: for the lit cells of the reference, is the chromaticity of the
//!   capture close (orange line, blue bars, the pie colours)?
//! * presence: for each lit region of the reference (a connected group of lit
//!   cells, e.g. the line, the bars, the pie, the text), is there comparable
//!   light in the capture?

use crate::detect::components;
use crate::img::{percentile, Image};

/// Every threshold of the comparison. `Default` gives the documented values;
/// the CLI can override each one.
#[derive(Clone, Debug, PartialEq)]
pub struct Params {
    /// Cell size in reference pixels.
    pub cell: usize,
    /// A cell is lit when its brightest channel mean exceeds this (0..1).
    pub lit_threshold: f32,
    /// Minimum layout score for PASS.
    pub layout_min: f32,
    /// Chromaticity distance (half L1 of r,g,b / (r+g+b), 0..1) under which a
    /// cell's colour counts as matching.
    pub colour_tolerance: f32,
    /// Minimum colour score for PASS.
    pub colour_min: f32,
    /// A region is present when the capture's light in it is at least this
    /// fraction of the reference's.
    pub present_ratio: f32,
    /// Regions with fewer lit cells than this are ignored.
    pub min_region_cells: usize,
    /// Rectangles (x, y, w, h in reference pixels) left out of every score,
    /// e.g. the status strip whose text changes from run to run.
    pub ignore: Vec<[usize; 4]>,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            cell: CELL,
            lit_threshold: LIT_THRESHOLD,
            layout_min: LAYOUT_MIN,
            colour_tolerance: COLOUR_TOLERANCE,
            colour_min: COLOUR_MIN,
            present_ratio: PRESENT_RATIO,
            min_region_cells: MIN_REGION_CELLS,
            ignore: Vec::new(),
        }
    }
}

pub const CELL: usize = 8;
pub const LIT_THRESHOLD: f32 = 0.10;
pub const LAYOUT_MIN: f32 = 0.80;
pub const COLOUR_TOLERANCE: f32 = 0.12;
pub const COLOUR_MIN: f32 = 0.75;
pub const PRESENT_RATIO: f32 = 0.40;
pub const MIN_REGION_CELLS: usize = 3;

/// Gain normalisation: percentiles matched per channel.
pub const NORM_LO_Q: f32 = 0.10;
pub const NORM_HI_Q: f32 = 0.99;
/// Below this percentile spread (0..1) a channel is treated as flat and its
/// gain is not stretched (so a black screen stays black).
pub const NORM_MIN_RANGE: f32 = 0.04;
pub const NORM_MAX_GAIN: f32 = 8.0;

#[derive(Clone, Debug)]
pub struct Outcome {
    pub layout: f32,
    pub colour: f32,
    pub present: usize,
    pub regions: usize,
    pub pass: bool,
    /// The capture after black level and gain matching.
    pub normalized: Image,
    /// Per cell: `Some(true)` lit in the reference but missing in the
    /// capture, `Some(false)` lit in the capture but not in the reference.
    pub mismatch: Vec<Option<bool>>,
    pub ignored: Vec<bool>,
    pub grid: (usize, usize),
}

/// Match black level and gain of `warped` to `reference` channel by channel.
pub fn normalize(warped: &Image, reference: &Image) -> Image {
    let chan = |img: &Image, c: usize| -> Vec<f32> { img.pixels.iter().map(|p| p[c]).collect() };
    let range = |v: &[f32]| (percentile(v, NORM_LO_Q), percentile(v, NORM_HI_Q));
    let wl: Vec<f32> = warped.pixels.iter().map(|p| crate::img::luma(*p)).collect();
    let rl: Vec<f32> = reference
        .pixels
        .iter()
        .map(|p| crate::img::luma(*p))
        .collect();
    let gain = |(wlo, whi): (f32, f32), (rlo, rhi): (f32, f32)| -> Option<f32> {
        (whi - wlo >= NORM_MIN_RANGE && rhi - rlo >= NORM_MIN_RANGE)
            .then(|| ((rhi - rlo) / (whi - wlo)).clamp(1.0 / NORM_MAX_GAIN, NORM_MAX_GAIN))
    };
    let luma_gain = gain(range(&wl), range(&rl));
    let mut map = [(0.0f32, 1.0f32, 0.0f32); 3];
    for (c, m) in map.iter_mut().enumerate() {
        let w = range(&chan(warped, c));
        let r = range(&chan(reference, c));
        let g = gain(w, r).or(luma_gain).unwrap_or(1.0);
        *m = (w.0, g, r.0);
    }
    Image {
        width: warped.width,
        height: warped.height,
        pixels: warped
            .pixels
            .iter()
            .map(|p| {
                let mut o = [0.0; 3];
                for c in 0..3 {
                    let (wlo, g, rlo) = map[c];
                    o[c] = ((p[c] - wlo) * g + rlo).clamp(0.0, 1.0);
                }
                o
            })
            .collect(),
    }
}

fn brightness(p: [f32; 3]) -> f32 {
    p[0].max(p[1]).max(p[2])
}

fn chromaticity(p: [f32; 3]) -> [f32; 3] {
    let s = p[0] + p[1] + p[2];
    if s <= 1e-6 {
        return [1.0 / 3.0; 3];
    }
    p.map(|v| v / s)
}

fn chroma_distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let (ca, cb) = (chromaticity(a), chromaticity(b));
    0.5 * ((ca[0] - cb[0]).abs() + (ca[1] - cb[1]).abs() + (ca[2] - cb[2]).abs())
}

pub fn compare(warped: &Image, reference: &Image, p: &Params) -> Outcome {
    assert_eq!(
        (warped.width, warped.height),
        (reference.width, reference.height)
    );
    let normalized = normalize(warped, reference);
    let cap = normalized.block_means(p.cell);
    let refc = reference.block_means(p.cell);
    let (gw, gh) = (refc.width, refc.height);

    let ignored: Vec<bool> = (0..gw * gh)
        .map(|i| {
            let (cx, cy) = ((i % gw) * p.cell, (i / gw) * p.cell);
            p.ignore
                .iter()
                .any(|&[x, y, w, h]| cx < x + w && x < cx + p.cell && cy < y + h && y < cy + p.cell)
        })
        .collect();
    let lit_r: Vec<bool> = refc
        .pixels
        .iter()
        .map(|&c| brightness(c) > p.lit_threshold)
        .collect();
    let lit_c: Vec<bool> = cap
        .pixels
        .iter()
        .map(|&c| brightness(c) > p.lit_threshold)
        .collect();
    let neighbours = |i: usize| {
        let (x, y) = ((i % gw) as i64, (i / gw) as i64);
        (-1i64..=1)
            .flat_map(move |dy| (-1i64..=1).map(move |dx| (x + dx, y + dy)))
            .filter(move |&(xx, yy)| xx >= 0 && yy >= 0 && xx < gw as i64 && yy < gh as i64)
            .map(move |(xx, yy)| yy as usize * gw + xx as usize)
    };

    // Layout: lit cells of each side matched by a lit cell of the other within
    // one cell. Recall (reference cells found in the capture) and precision
    // (capture cells explained by the reference); the score is the smaller.
    let mut mismatch = vec![None; gw * gh];
    let (mut found_r, mut n_r, mut found_c, mut n_c) = (0usize, 0usize, 0usize, 0usize);
    for i in 0..gw * gh {
        if ignored[i] {
            continue;
        }
        if lit_r[i] {
            n_r += 1;
            if neighbours(i).any(|j| lit_c[j]) {
                found_r += 1;
            } else {
                mismatch[i] = Some(true);
            }
        }
        if lit_c[i] {
            n_c += 1;
            if neighbours(i).any(|j| lit_r[j]) {
                found_c += 1;
            } else {
                mismatch[i] = Some(false);
            }
        }
    }
    let ratio = |k: usize, n: usize| if n == 0 { 1.0 } else { k as f32 / n as f32 };
    let layout = ratio(found_r, n_r).min(ratio(found_c, n_c));

    // Colour: brightness-weighted share of the reference's lit cells whose
    // colour is found within one cell in the capture.
    let (mut good, mut weight) = (0.0f32, 0.0f32);
    for i in 0..gw * gh {
        if ignored[i] || !lit_r[i] {
            continue;
        }
        let r = refc.pixels[i];
        let wgt = brightness(r);
        weight += wgt;
        let best = neighbours(i)
            .filter(|&j| lit_c[j])
            .map(|j| chroma_distance(cap.pixels[j], r))
            .fold(f32::MAX, f32::min);
        if best <= p.colour_tolerance {
            good += wgt;
        }
    }
    let colour = if weight == 0.0 { 1.0 } else { good / weight };

    // Presence: regions = connected groups of the reference's lit cells
    // (grown by one cell so a thin polyline stays one region).
    let grown: Vec<bool> = (0..gw * gh)
        .map(|i| !ignored[i] && neighbours(i).any(|j| lit_r[j] && !ignored[j]))
        .collect();
    let (mut present, mut regions) = (0, 0);
    for region in components(&grown, gw, gh) {
        let lit_cells = region.iter().filter(|&&i| lit_r[i]).count();
        if lit_cells < p.min_region_cells {
            continue;
        }
        regions += 1;
        let e_ref: f32 = region.iter().map(|&i| brightness(refc.pixels[i])).sum();
        let e_cap: f32 = region.iter().map(|&i| brightness(cap.pixels[i])).sum();
        if e_cap >= p.present_ratio * e_ref {
            present += 1;
        }
    }

    let pass =
        layout >= p.layout_min && colour >= p.colour_min && regions > 0 && present == regions;
    Outcome {
        layout,
        colour,
        present,
        regions,
        pass,
        normalized,
        mismatch,
        ignored,
        grid: (gw, gh),
    }
}

/// A picture of the differences: the per-pixel absolute difference of the
/// normalised capture and the reference, with cells lit only in the
/// reference tinted red, cells lit only in the capture tinted blue and
/// ignored cells greyed.
pub fn diff_image(o: &Outcome, reference: &Image, cell: usize) -> Image {
    let mut out = Image::new(reference.width, reference.height);
    let gw = o.grid.0;
    for y in 0..reference.height {
        for x in 0..reference.width {
            let a = o.normalized.get(x, y);
            let b = reference.get(x, y);
            let mut d = [
                (a[0] - b[0]).abs(),
                (a[1] - b[1]).abs(),
                (a[2] - b[2]).abs(),
            ];
            let i = (y / cell) * gw + x / cell;
            if o.ignored[i] {
                d = [0.25; 3];
            }
            match o.mismatch[i] {
                Some(true) => d[0] = (d[0] + 0.6).min(1.0),
                Some(false) => d[2] = (d[2] + 0.6).min(1.0),
                None => {}
            }
            out.set(x, y, d);
        }
    }
    out
}
