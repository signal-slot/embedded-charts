//! A warning for a picture that is probably the wrong way round.
//!
//! The scores of [`crate::compare`] allow one cell of slack, so a picture that
//! nearly overlaps its mirror image (the FRDM shield's line chart) can pass
//! mirrored or turned. Here the straightened picture is correlated, cell mean
//! by cell mean and without slack, with the reference and with the reference
//! mirrored left to right, turned by 180 degrees and flipped top to bottom.
//! When one of those fits clearly better, a warning says so. No score, verdict
//! or exit status changes.
//!
//! A picture without the warning is not shown to be the right way round. In
//! particular the shield's boot frame cannot be judged this way: its white
//! border looks the same from all four sides and outweighs the coloured
//! corner squares.
//!
//! The `--ignore` areas are transformed like the picture: each comparison
//! leaves out the cells touched by an ignored area or by its mirrored (turned,
//! flipped) copy, and scores both orientations on the same cells.

use crate::compare::{Outcome, Params};
use crate::img::{luma, Image};

/// How much better than the reference itself another orientation must
/// correlate, so that a symmetric picture does not warn by chance.
const MARGIN: f32 = 0.05;

/// The smallest correlation that counts as fitting at all. The grey glass of
/// a dark panel is stretched into something lit and then correlates with one
/// orientation or another by chance (up to 0.44 on the stored shield still).
const FLOOR: f32 = 0.5;

/// Where pixel (x, y) of a `w` x `h` picture comes from.
type Turn = fn(usize, usize, usize, usize) -> (usize, usize);

const TURNS: [(&str, Turn); 3] = [
    ("mirrored left to right", |x, y, w, _| (w - 1 - x, y)),
    ("turned by 180 degrees", |x, y, w, h| (w - 1 - x, h - 1 - y)),
    ("flipped top to bottom", |x, y, _, h| (x, h - 1 - y)),
];

fn turned(img: &Image, turn: Turn) -> Image {
    let mut out = Image::new(img.width, img.height);
    for y in 0..img.height {
        for x in 0..img.width {
            let (sx, sy) = turn(x, y, img.width, img.height);
            out.set(x, y, img.get(sx, sy));
        }
    }
    out
}

/// White inside the ignored rectangles, black elsewhere.
fn ignore_mask(width: usize, height: usize, ignore: &[[usize; 4]]) -> Image {
    let mut mask = Image::new(width, height);
    for &[x, y, w, h] in ignore {
        for yy in y.min(height)..y.saturating_add(h).min(height) {
            for xx in x.min(width)..x.saturating_add(w).min(width) {
                mask.set(xx, yy, [1.0; 3]);
            }
        }
    }
    mask
}

/// Pearson correlation of the brightness of the cells not in `skip`; 0 when
/// either side is uniform.
fn correlation(a: &Image, b: &Image, skip: &[bool]) -> f32 {
    let pairs: Vec<(f64, f64)> = a
        .pixels
        .iter()
        .zip(&b.pixels)
        .zip(skip)
        .filter(|(_, &skip)| !skip)
        .map(|((&a, &b), _)| (f64::from(luma(a)), f64::from(luma(b))))
        .collect();
    let n = pairs.len() as f64;
    let mean_a = pairs.iter().map(|p| p.0).sum::<f64>() / n;
    let mean_b = pairs.iter().map(|p| p.1).sum::<f64>() / n;
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (a, b) in pairs {
        ab += (a - mean_a) * (b - mean_b);
        aa += (a - mean_a) * (a - mean_a);
        bb += (b - mean_b) * (b - mean_b);
    }
    if aa * bb > 1e-12 {
        (ab / (aa * bb).sqrt()) as f32
    } else {
        0.0
    }
}

/// The warning text for `outcome`, if its picture fits a mirrored, turned or
/// flipped `reference` better than `reference`. None when nothing outside the
/// ignored areas is lit.
pub fn warning(outcome: &Outcome, reference: &Image, p: &Params) -> Option<String> {
    let picture = outcome.normalized.block_means(p.cell);
    let lit = picture
        .pixels
        .iter()
        .zip(&outcome.ignored)
        .any(|(c, &ignored)| !ignored && c.iter().any(|&v| v > p.lit_threshold));
    if !lit {
        return None;
    }
    let own = reference.block_means(p.cell);
    let mask = ignore_mask(reference.width, reference.height, &p.ignore);
    let mut best: Option<(&str, f32)> = None;
    for (name, turn) in TURNS {
        let skip: Vec<bool> = turned(&mask, turn)
            .block_means(p.cell)
            .pixels
            .iter()
            .zip(&outcome.ignored)
            .map(|(m, &ignored)| ignored || m[0] > 0.0)
            .collect();
        let other = turned(reference, turn).block_means(p.cell);
        let fit = correlation(&picture, &other, &skip);
        let lead = fit - correlation(&picture, &own, &skip);
        if fit >= FLOOR && lead > MARGIN && best.is_none_or(|(_, b)| lead > b) {
            best = Some((name, lead));
        }
    }
    best.map(|(name, _)| {
        format!(
            "the picture fits the reference {name} better than the reference itself; \
             the verdict cannot be trusted for this picture"
        )
    })
}
