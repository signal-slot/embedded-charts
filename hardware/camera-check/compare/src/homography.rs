//! 4-point perspective transform (homography) and the warp to 320x240.

use crate::img::Image;

/// A point in pixel coordinates (x right, y down).
pub type Pt = [f64; 2];

/// Maps `(x, y)` to `((h0 x + h1 y + h2) / w, (h3 x + h4 y + h5) / w)` with
/// `w = h6 x + h7 y + 1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Homography(pub [f64; 8]);

impl Homography {
    /// The homography that maps `from[i]` onto `to[i]` for i in 0..4, or `None`
    /// when the points are degenerate (three of them collinear).
    pub fn from_points(from: &[Pt; 4], to: &[Pt; 4]) -> Option<Self> {
        if degenerate(from) || degenerate(to) {
            return None;
        }
        let mut a = [[0.0f64; 9]; 8];
        for i in 0..4 {
            let [u, v] = from[i];
            let [x, y] = to[i];
            a[2 * i] = [u, v, 1.0, 0.0, 0.0, 0.0, -u * x, -v * x, x];
            a[2 * i + 1] = [0.0, 0.0, 0.0, u, v, 1.0, -u * y, -v * y, y];
        }
        solve8(&mut a).map(Homography)
    }

    pub fn apply(&self, p: Pt) -> Pt {
        let h = &self.0;
        let [x, y] = p;
        let w = h[6] * x + h[7] * y + 1.0;
        [
            (h[0] * x + h[1] * y + h[2]) / w,
            (h[3] * x + h[4] * y + h[5]) / w,
        ]
    }
}

/// True when three of the four points are (nearly) on one line.
fn degenerate(p: &[Pt; 4]) -> bool {
    let scale = (0..4)
        .flat_map(|i| (0..4).map(move |j| (i, j)))
        .map(|(i, j)| (p[i][0] - p[j][0]).abs() + (p[i][1] - p[j][1]).abs())
        .fold(0.0, f64::max);
    (0..4).any(|skip| {
        let t: Vec<Pt> = (0..4).filter(|&i| i != skip).map(|i| p[i]).collect();
        let cross =
            (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]);
        cross.abs() <= 1e-9 * scale * scale
    })
}

/// Refuse corners that cannot be a screen in a `width` x `height` picture:
/// outside it, three of them on a line, or not convex (crossed or dented).
/// Either direction round is allowed: a mirrored view goes the other way.
pub fn check_corners(corners: &[Pt; 4], width: usize, height: usize) -> Result<(), String> {
    let (w, h) = (width as f64, height as f64);
    if let Some([x, y]) = corners
        .iter()
        .find(|[x, y]| !(0.0..=w).contains(x) || !(0.0..=h).contains(y))
    {
        return Err(format!(
            "corner ({x}, {y}) is outside the {width}x{height} picture"
        ));
    }
    if degenerate(corners) {
        return Err("corners are degenerate (three of them on a line)".into());
    }
    let turns: [bool; 4] = std::array::from_fn(|i| {
        let [a, b, c] = [0, 1, 2].map(|k| corners[(i + k) % 4]);
        (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]) > 0.0
    });
    if turns.iter().any(|&t| t != turns[0]) {
        return Err("corners are not convex (give them as TL, TR, BR, BL of the panel)".into());
    }
    Ok(())
}

/// Gauss-Jordan elimination with partial pivoting on an 8x9 augmented matrix.
fn solve8(a: &mut [[f64; 9]; 8]) -> Option<[f64; 8]> {
    for col in 0..8 {
        let pivot = (col..8).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        let p = a[col][col];
        for v in &mut a[col][col..] {
            *v /= p;
        }
        for row in 0..8 {
            if row != col {
                let f = a[row][col];
                if f != 0.0 {
                    for k in col..9 {
                        a[row][k] -= f * a[col][k];
                    }
                }
            }
        }
    }
    let mut x = [0.0; 8];
    for (i, xi) in x.iter_mut().enumerate() {
        *xi = a[i][8];
        if !xi.is_finite() {
            return None;
        }
    }
    Some(x)
}

/// The outer corners of a `width` x `height` image in the corner order used
/// everywhere here: top-left, top-right, bottom-right, bottom-left.
pub fn rect_corners(width: usize, height: usize) -> [Pt; 4] {
    let (w, h) = (width as f64, height as f64);
    [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
}

/// Straighten the quad `corners` (TL, TR, BR, BL; outer corners of the panel
/// in capture pixels) of `capture` to a `width` x `height` image with
/// bilinear sampling. When the quad is much larger than the output, each
/// output pixel averages a small grid of samples so moiré is reduced.
pub fn warp(capture: &Image, corners: &[Pt; 4], width: usize, height: usize) -> Option<Image> {
    let h = Homography::from_points(&rect_corners(width, height), corners)?;
    // Supersampling factor from the quad's size relative to the output.
    let side = |a: Pt, b: Pt| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let sx = (side(corners[0], corners[1]).max(side(corners[3], corners[2])) / width as f64).ceil();
    let sy =
        (side(corners[0], corners[3]).max(side(corners[1], corners[2])) / height as f64).ceil();
    let n = sx.max(sy).clamp(1.0, 4.0) as usize;
    let mut out = Image::new(width, height);
    let inv = 1.0 / (n * n) as f32;
    for y in 0..height {
        for x in 0..width {
            let mut acc = [0.0f32; 3];
            for j in 0..n {
                for i in 0..n {
                    let u = x as f64 + (i as f64 + 0.5) / n as f64;
                    let v = y as f64 + (j as f64 + 0.5) / n as f64;
                    let [cx, cy] = h.apply([u, v]);
                    let p = capture.sample(cx, cy);
                    for c in 0..3 {
                        acc[c] += p[c];
                    }
                }
            }
            out.set(x, y, acc.map(|a| a * inv));
        }
    }
    Some(out)
}
