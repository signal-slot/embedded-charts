//! Coverage-based anti-aliased polyline rendering.
//!
//! Embedded-graphics draw targets are write-only, so classic read-blend
//! anti-aliasing is not possible in general. This module instead blends
//! the mark color against a background color the caller names — exact
//! wherever the line crosses that background (the overwhelmingly common
//! case for chart lines), and a close approximation where it crosses
//! grid lines or other series.
//!
//! Coverage is computed per pixel from the exact distance to the line
//! segment, which anti-aliases any line width and gives round joints and
//! caps for free. A pixel shared by two consecutive segments is written
//! exactly once, by the segment that covers it most.

use crate::math::{Math, NumericConversion};
use embedded_graphics::pixelcolor::Rgb888;
use embedded_graphics::prelude::*;
use embedded_graphics::Pixel;

/// Blending configuration for anti-aliased rendering.
///
/// Carries the background color to blend against, plus the color-space
/// conversions captured where the concrete color type is known — so the
/// rendering code stays generic over [`PixelColor`] without extra bounds
/// on the chart implementations.
#[derive(Debug, Clone, Copy)]
pub struct AntiAlias<C: PixelColor> {
    /// The color the line is drawn over.
    pub background: C,
    to_rgb: fn(C) -> Rgb888,
    from_rgb: fn(Rgb888) -> C,
}

impl<C: PixelColor> AntiAlias<C> {
    /// Anti-alias against the given background color.
    pub fn over(background: C) -> Self
    where
        C: Into<Rgb888>,
        Rgb888: Into<C>,
    {
        Self {
            background,
            to_rgb: |c| c.into(),
            from_rgb: |c| c.into(),
        }
    }
}

fn sqrt(x: f32) -> f32 {
    // The fixed/micromath backends approximate sqrt to a few percent,
    // which is visible as thickness ripple along an anti-aliased line;
    // one Newton-Raphson step brings the error below 1e-4.
    let estimate = f32::from_number(Math::sqrt(x.to_number()));
    if estimate <= f32::EPSILON {
        return 0.0;
    }
    0.5 * (estimate + x / estimate)
}

/// Distance from point `p` to the segment `a`-`b`.
fn distance_to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq <= f32::EPSILON {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len_sq).clamp(0.0, 1.0)
    };
    let (ex, ey) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    sqrt(ex * ex + ey * ey)
}

fn coverage(p: (f32, f32), a: (f32, f32), b: (f32, f32), half_width: f32) -> f32 {
    // A unit-slope ramp is the box-filter response: the summed coverage
    // across the line is the same for every sub-pixel position, so a
    // shallow line keeps a constant apparent thickness as it drifts
    // through pixel rows. A steeper ramp trades that for "sharper"
    // edges and visibly pulses the width of near-horizontal lines.
    (half_width + 0.5 - distance_to_segment(p, a, b)).clamp(0.0, 1.0)
}

fn blend(bg: Rgb888, fg: Rgb888, t: f32) -> Rgb888 {
    let mix = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * t + 0.5) as u8 };
    Rgb888::new(
        mix(bg.r(), fg.r()),
        mix(bg.g(), fg.g()),
        mix(bg.b(), fg.b()),
    )
}

/// Draw an anti-aliased polyline through `points` (screen coordinates,
/// where integer values are pixel centers).
pub fn draw_aa_polyline<C, D>(
    points: &[(f32, f32)],
    width: f32,
    color: C,
    aa: &AntiAlias<C>,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    if points.len() < 2 {
        return Ok(());
    }
    let half = (width.max(1.0)) * 0.5;
    let pad = half + 1.0;
    let bg = (aa.to_rgb)(aa.background);
    let fg = (aa.to_rgb)(color);
    let bounds = target.bounding_box();
    let clip_x0 = bounds.top_left.x;
    let clip_y0 = bounds.top_left.y;
    let clip_x1 = clip_x0 + bounds.size.width as i32 - 1;
    let clip_y1 = clip_y0 + bounds.size.height as i32 - 1;

    for i in 0..points.len() - 1 {
        let a = points[i];
        let b = points[i + 1];
        let x0 = ((a.0.min(b.0) - pad) as i32).max(clip_x0);
        let x1 = ((a.0.max(b.0) + pad) as i32 + 1).min(clip_x1);
        let y0 = ((a.1.min(b.1) - pad) as i32).max(clip_y0);
        let y1 = ((a.1.max(b.1) + pad) as i32 + 1).min(clip_y1);

        for py in y0..=y1 {
            for px in x0..=x1 {
                let p = (px as f32, py as f32);
                let cov = coverage(p, a, b, half);
                if cov <= 0.0 {
                    continue;
                }
                // A pixel in reach of two consecutive segments is drawn
                // once, by the segment covering it most (ties go to the
                // later segment, consistently on both sides).
                if i > 0 && coverage(p, points[i - 1], a, half) > cov {
                    continue;
                }
                if i + 2 < points.len() && coverage(p, b, points[i + 2], half) >= cov {
                    continue;
                }
                let c = if cov >= 1.0 {
                    color
                } else {
                    (aa.from_rgb)(blend(bg, fg, cov))
                };
                target.draw_iter(core::iter::once(Pixel(Point::new(px, py), c)))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_basics() {
        // The default math backend (micromath) approximates sqrt to within
        // a few percent; AA coverage only needs sub-pixel accuracy.
        let d1 = distance_to_segment((0.0, 1.0), (0.0, 0.0), (10.0, 0.0));
        assert!((d1 - 1.0).abs() < 0.05, "{d1}");
        let d2 = distance_to_segment((-3.0, 4.0), (0.0, 0.0), (10.0, 0.0));
        assert!((d2 - 5.0).abs() < 0.25, "{d2}");
    }

    #[test]
    fn coverage_is_clamped() {
        let a = (0.0, 0.0);
        let b = (10.0, 0.0);
        assert_eq!(coverage((5.0, 0.0), a, b, 1.0), 1.0);
        assert_eq!(coverage((5.0, 10.0), a, b, 1.0), 0.0);
        let edge = coverage((5.0, 1.2), a, b, 1.0);
        assert!(edge > 0.0 && edge < 1.0);
    }

    #[test]
    fn blend_endpoints() {
        let bg = Rgb888::new(0, 0, 0);
        let fg = Rgb888::new(200, 100, 50);
        assert_eq!(blend(bg, fg, 0.0), bg);
        assert_eq!(blend(bg, fg, 1.0), fg);
    }
}
