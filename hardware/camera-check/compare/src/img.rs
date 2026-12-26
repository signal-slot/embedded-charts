//! A small float RGB image and the few operations the check needs.

use std::path::Path;

/// Linear-in-file RGB, each channel 0..1 (8-bit sRGB values / 255; no gamma
/// handling, the comparison is coarse).
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<[f32; 3]>,
}

impl Image {
    pub fn new(width: usize, height: usize) -> Self {
        Self::filled(width, height, [0.0; 3])
    }

    pub fn filled(width: usize, height: usize, colour: [f32; 3]) -> Self {
        Self {
            width,
            height,
            pixels: vec![colour; width * height],
        }
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let img = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        // The JPEG decoder fills in a missing tail without an error.
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if bytes.starts_with(&[0xFF, 0xD8]) && !bytes.ends_with(&[0xFF, 0xD9]) {
            return Err(format!(
                "{}: truncated JPEG (no end-of-image marker)",
                path.display()
            ));
        }
        let rgb = img.to_rgb8();
        let (w, h) = rgb.dimensions();
        let pixels = rgb
            .pixels()
            .map(|p| {
                [
                    f32::from(p[0]) / 255.0,
                    f32::from(p[1]) / 255.0,
                    f32::from(p[2]) / 255.0,
                ]
            })
            .collect();
        Ok(Self {
            width: w as usize,
            height: h as usize,
            pixels,
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut out = image::RgbImage::new(self.width as u32, self.height as u32);
        for (o, p) in out.pixels_mut().zip(&self.pixels) {
            *o = image::Rgb(p.map(to_u8));
        }
        out.save(path)
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    #[inline]
    pub fn get(&self, x: usize, y: usize) -> [f32; 3] {
        self.pixels[y * self.width + x]
    }

    #[inline]
    pub fn set(&mut self, x: usize, y: usize, c: [f32; 3]) {
        self.pixels[y * self.width + x] = c;
    }

    /// Bilinear sample at continuous coordinates where pixel (i, j) covers
    /// [i, i+1) x [j, j+1); its centre is (i + 0.5, j + 0.5). Outside the
    /// image the edge pixels are repeated.
    pub fn sample(&self, x: f64, y: f64) -> [f32; 3] {
        let fx = x - 0.5;
        let fy = y - 0.5;
        let x0 = fx.floor();
        let y0 = fy.floor();
        let tx = (fx - x0) as f32;
        let ty = (fy - y0) as f32;
        let cx = |v: f64| v.clamp(0.0, (self.width - 1) as f64) as usize;
        let cy = |v: f64| v.clamp(0.0, (self.height - 1) as f64) as usize;
        let (xa, xb) = (cx(x0), cx(x0 + 1.0));
        let (ya, yb) = (cy(y0), cy(y0 + 1.0));
        let p00 = self.get(xa, ya);
        let p10 = self.get(xb, ya);
        let p01 = self.get(xa, yb);
        let p11 = self.get(xb, yb);
        let mut out = [0.0; 3];
        for c in 0..3 {
            let top = p00[c] + (p10[c] - p00[c]) * tx;
            let bot = p01[c] + (p11[c] - p01[c]) * tx;
            out[c] = top + (bot - top) * ty;
        }
        out
    }

    /// Rec. 601 luma of every pixel.
    pub fn luma(&self) -> Gray {
        Gray {
            width: self.width,
            height: self.height,
            values: self.pixels.iter().map(|p| luma(*p)).collect(),
        }
    }

    /// Mean of each `cell` x `cell` block (partial blocks at the right and
    /// bottom edges are averaged over what exists).
    pub fn block_means(&self, cell: usize) -> Image {
        let w = self.width.div_ceil(cell);
        let h = self.height.div_ceil(cell);
        let mut out = Image::new(w, h);
        for by in 0..h {
            for bx in 0..w {
                let mut sum = [0.0f32; 3];
                let mut n = 0.0f32;
                for y in by * cell..((by + 1) * cell).min(self.height) {
                    for x in bx * cell..((bx + 1) * cell).min(self.width) {
                        let p = self.get(x, y);
                        for c in 0..3 {
                            sum[c] += p[c];
                        }
                        n += 1.0;
                    }
                }
                out.set(bx, by, sum.map(|s| s / n));
            }
        }
        out
    }
}

/// A single-channel float image.
#[derive(Clone, Debug)]
pub struct Gray {
    pub width: usize,
    pub height: usize,
    pub values: Vec<f32>,
}

impl Gray {
    #[inline]
    pub fn get(&self, x: usize, y: usize) -> f32 {
        self.values[y * self.width + x]
    }

    /// Bilinear sample, same convention as [`Image::sample`].
    pub fn sample(&self, x: f64, y: f64) -> f32 {
        let fx = x - 0.5;
        let fy = y - 0.5;
        let x0 = fx.floor();
        let y0 = fy.floor();
        let tx = (fx - x0) as f32;
        let ty = (fy - y0) as f32;
        let cx = |v: f64| v.clamp(0.0, (self.width - 1) as f64) as usize;
        let cy = |v: f64| v.clamp(0.0, (self.height - 1) as f64) as usize;
        let (xa, xb) = (cx(x0), cx(x0 + 1.0));
        let (ya, yb) = (cy(y0), cy(y0 + 1.0));
        let top = self.get(xa, ya) + (self.get(xb, ya) - self.get(xa, ya)) * tx;
        let bot = self.get(xa, yb) + (self.get(xb, yb) - self.get(xa, yb)) * tx;
        top + (bot - top) * ty
    }

    /// Mean of each `f` x `f` block (partial blocks dropped).
    pub fn downscale(&self, f: usize) -> Gray {
        let w = self.width / f;
        let h = self.height / f;
        let mut values = Vec::with_capacity(w * h);
        let n = (f * f) as f32;
        for by in 0..h {
            for bx in 0..w {
                let mut s = 0.0;
                for y in by * f..(by + 1) * f {
                    let row = &self.values[y * self.width + bx * f..y * self.width + (bx + 1) * f];
                    s += row.iter().sum::<f32>();
                }
                values.push(s / n);
            }
        }
        Gray {
            width: w,
            height: h,
            values,
        }
    }

    /// Separable box blur with radius `r` (window 2r+1), edges clamped.
    pub fn box_blur(&self, r: usize) -> Gray {
        let (w, h) = (self.width, self.height);
        let mut tmp = vec![0.0f32; w * h];
        let n = (2 * r + 1) as f32;
        for y in 0..h {
            for x in 0..w {
                let mut s = 0.0;
                for k in 0..=2 * r {
                    let xx = (x + k).saturating_sub(r).min(w - 1);
                    s += self.values[y * w + xx];
                }
                tmp[y * w + x] = s / n;
            }
        }
        let mut values = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut s = 0.0;
                for k in 0..=2 * r {
                    let yy = (y + k).saturating_sub(r).min(h - 1);
                    s += tmp[yy * w + x];
                }
                values[y * w + x] = s / n;
            }
        }
        Gray {
            width: w,
            height: h,
            values,
        }
    }
}

#[inline]
pub fn luma(p: [f32; 3]) -> f32 {
    0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]
}

#[inline]
pub fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The `q`-quantile (0..1) of `values` (nearest rank). Empty input gives 0.
pub fn percentile(values: &[f32], q: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut v: Vec<f32> = values.to_vec();
    let k = ((v.len() - 1) as f32 * q.clamp(0.0, 1.0)).round() as usize;
    let (_, nth, _) = v.select_nth_unstable_by(k, |a, b| a.total_cmp(b));
    *nth
}
