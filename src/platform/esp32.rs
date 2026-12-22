//! Math and drawing kernels for Xtensa ESP32 chips
//!
//! This module is compiled for `target_arch = "xtensa"` (ESP32, ESP32-S2,
//! ESP32-S3) and in host tests. The ESP32-C3 is a RISC-V chip and does not use
//! it.
//!
//! The kernels are plain Rust. They do not call ROM routines and use no DMA,
//! PSRAM, second core or `asm!`.
//!
//! Lines and rectangles convert coordinates with `as i32`: fractions are cut off
//! towards zero, NaN becomes 0, and infinite or out-of-range values become
//! `i32::MIN` or `i32::MAX`. The kernels do not guard against integer overflow
//! with such extreme values.

use super::PlatformOptimized;
use crate::data::Point2D;

/// Kernels picked by [`get_platform`](super::get_platform) on Xtensa
pub struct ESP32Platform;

impl PlatformOptimized for ESP32Platform {
    /// Approximate square root.
    ///
    /// Returns 0 for `x <= 0`, including negative infinity. Returns NaN for NaN
    /// and also for positive infinity. For normal positive input the relative
    /// error is below 2e-7. Results for subnormal input are far off.
    fn fast_sqrt(x: f32) -> f32 {
        // Newton-Raphson in `f32` arithmetic, the same code on every chip
        if x <= 0.0 {
            return 0.0;
        }

        // Bit-trick initial estimate (halve the exponent), then Newton steps.
        // For normal x the estimate is within 5% of the root, so 3 steps reach
        // about f32 precision. (Starting from y = x would converge slowly for
        // large x.) No explicit square-root instruction is used.
        let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fbd_1df5);
        for _ in 0..3 {
            y = 0.5 * (y + x / y);
        }
        y
    }

    /// Sine by a Taylor polynomial of degree 9.
    ///
    /// The absolute error is below 1e-5 for arguments within ±10 radians. It
    /// grows for large arguments, because the range reduction uses an `f32`
    /// value of 2π; around 1e9 the result is meaningless. Near a peak the result
    /// can exceed 1 by a few millionths. Returns NaN for infinite or NaN input.
    fn fast_sin(x: f32) -> f32 {
        let mut x = x % (2.0 * core::f32::consts::PI);
        if x < 0.0 {
            x += 2.0 * core::f32::consts::PI;
        }

        // Reduce to [0, π/2]
        let (sign, x) = if x > core::f32::consts::PI {
            (-1.0, x - core::f32::consts::PI)
        } else {
            (1.0, x)
        };

        let x = if x > core::f32::consts::PI / 2.0 {
            core::f32::consts::PI - x
        } else {
            x
        };

        // Taylor series up to x^9
        let x2 = x * x;
        let x3 = x2 * x;
        let x5 = x3 * x2;
        let x7 = x5 * x2;
        let x9 = x7 * x2;

        sign * (x - x3 / 6.0 + x5 / 120.0 - x7 / 5040.0 + x9 / 362_880.0)
    }

    /// Computed as `fast_sin(x + π/2)`.
    ///
    /// The limits of `fast_sin` apply. For very large `x` the added π/2 is lost
    /// in `f32` rounding.
    fn fast_cos(x: f32) -> f32 {
        Self::fast_sin(x + core::f32::consts::PI / 2.0)
    }

    /// Bresenham line, both end points included.
    ///
    /// Spans above about 2^30 pixels overflow.
    fn draw_line_optimized(start: Point2D, end: Point2D, plot: impl FnMut(i32, i32)) {
        let x0 = start.x as i32;
        let y0 = start.y as i32;
        let x1 = end.x as i32;
        let y1 = end.y as i32;

        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();

        // Lines longer than 32 pixels take a separately named path that runs the
        // same Bresenham code
        if dx > 32 || dy > 32 {
            Self::draw_line_dma_optimized(x0, y0, x1, y1, plot);
        } else {
            Self::draw_line_bresenham(x0, y0, x1, y1, plot);
        }
    }

    /// Calls `plot` once for each pixel, row by row.
    ///
    /// Draws nothing if `width` or `height` is 0 or above `i32::MAX`. Coordinates
    /// that reach past `i32::MAX` overflow, and so does a `width` less than 32
    /// below `i32::MAX`.
    fn fill_rect_optimized(
        top_left: Point2D,
        width: u32,
        height: u32,
        mut plot: impl FnMut(i32, i32),
    ) {
        let x0 = top_left.x as i32;
        let y0 = top_left.y as i32;
        let width = width as i32;
        let height = height as i32;

        // The row is walked in chunks of 32 pixels. No DMA is used and the
        // chunks are not aligned to memory.
        const CHUNK_WIDTH: i32 = 32;

        for y in 0..height {
            let y_coord = y0 + y;
            let mut x = 0;

            // Whole chunks
            while x + CHUNK_WIDTH <= width {
                // Unused value; nothing is prefetched
                let _prefetch = y + 1 < height;

                // Process chunk
                for dx in 0..CHUNK_WIDTH {
                    plot(x0 + x + dx, y_coord);
                }
                x += CHUNK_WIDTH;
            }

            // Process remaining pixels
            while x < width {
                plot(x0 + x, y_coord);
                x += 1;
            }
        }
    }
}

impl ESP32Platform {
    /// Standard Bresenham's algorithm, used for lines of every length
    fn draw_line_bresenham(x0: i32, y0: i32, x1: i32, y1: i32, mut plot: impl FnMut(i32, i32)) {
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;

        let mut x = x0;
        let mut y = y0;

        loop {
            plot(x, y);

            if x == x1 && y == y1 {
                break;
            }

            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x += sx;
            }
            if e2 < dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Path for lines longer than 32 pixels. No DMA: it calls `draw_line_bresenham`.
    fn draw_line_dma_optimized(x0: i32, y0: i32, x1: i32, y1: i32, plot: impl FnMut(i32, i32)) {
        // The former fixed-point DDA truncated towards -inf (misplacing
        // pixels for negative slopes), used different tie-breaking than
        // embedded-graphics and plotted the end point twice. Integer
        // Bresenham is exact and visits each pixel once.
        Self::draw_line_bresenham(x0, y0, x1, y1, plot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::PlatformOptimized;

    fn line_points<P: PlatformOptimized>(a: (f32, f32), b: (f32, f32)) -> usize {
        let mut n = 0;
        let mut last = (i32::MIN, i32::MIN);
        P::draw_line_optimized(Point2D::new(a.0, a.1), Point2D::new(b.0, b.1), |x, y| {
            n += 1;
            last = (x, y);
        });
        assert_eq!(last, (b.0 as i32, b.1 as i32));
        n
    }

    fn check<P: PlatformOptimized>() {
        assert!((P::fast_sqrt(16.0) - 4.0).abs() < 0.2);
        assert!(P::fast_sin(0.0).abs() < 0.01);
        assert!(P::fast_sin(1.0).is_finite() && P::fast_cos(1.0).is_finite());
        assert!(line_points::<P>((0.0, 0.0), (10.0, 3.0)) >= 11);
        assert!(line_points::<P>((0.0, 0.0), (3.0, 10.0)) >= 11);
        assert!(line_points::<P>((5.0, 5.0), (0.0, 0.0)) >= 6);
        let mut n = 0;
        P::fill_rect_optimized(Point2D::new(2.0, 3.0), 4, 5, |_, _| n += 1);
        assert_eq!(n, 20);
    }

    #[test]
    fn platforms_work_on_host() {
        check::<ESP32Platform>();
    }

    const N: usize = 256;
    const OFF: i32 = 100;
    type Grid = [[bool; N]; N];
    type Seg = ((i32, i32), (i32, i32));

    fn set(g: &mut Grid, x: i32, y: i32) {
        let (gx, gy) = (x + OFF, y + OFF);
        assert!(
            (0..N as i32).contains(&gx) && (0..N as i32).contains(&gy),
            "pixel ({x},{y}) outside grid"
        );
        g[gy as usize][gx as usize] = true;
    }

    fn eg_line(a: (i32, i32), b: (i32, i32)) -> Grid {
        use embedded_graphics::prelude::{Point, PointsIter};
        use embedded_graphics::primitives::Line;
        let mut g = [[false; N]; N];
        for p in Line::new(Point::new(a.0, a.1), Point::new(b.0, b.1)).points() {
            set(&mut g, p.x, p.y);
        }
        g
    }

    fn check_line(a: (i32, i32), b: (i32, i32)) {
        let mut g = [[false; N]; N];
        ESP32Platform::draw_line_optimized(
            Point2D::new(a.0 as f32, a.1 as f32),
            Point2D::new(b.0 as f32, b.1 as f32),
            |x, y| set(&mut g, x, y),
        );
        let e = eg_line(a, b);
        assert!(g == e, "line {a:?}->{b:?} differs from embedded-graphics");
    }

    #[test]
    fn lines_match_embedded_graphics() {
        let cases: &[Seg] = &[
            // 8 octants, short (up to 32 pixels per axis)
            ((0, 0), (10, 3)),
            ((0, 0), (3, 10)),
            ((0, 0), (-3, 10)),
            ((0, 0), (-10, 3)),
            ((0, 0), (-10, -3)),
            ((0, 0), (-3, -10)),
            ((0, 0), (3, -10)),
            ((0, 0), (10, -3)),
            // 8 octants, long (`draw_line_dma_optimized`, same algorithm)
            ((0, 0), (90, 37)),
            ((0, 0), (37, 90)),
            ((0, 0), (-37, 90)),
            ((0, 0), (-90, 37)),
            ((0, 0), (-90, -37)),
            ((0, 0), (-37, -90)),
            ((0, 0), (37, -90)),
            ((0, 0), (90, -37)),
            // diagonals, odd slopes
            ((0, 0), (60, 60)),
            ((0, 0), (-60, 60)),
            ((5, 5), (100, 6)),
            ((5, 5), (6, 100)),
            ((-30, -20), (50, 41)),
            ((50, 41), (-30, -20)),
            ((3, 90), (80, 2)),
            ((0, 0), (33, 1)),
            ((0, 0), (1, 33)),
            ((0, 0), (97, 50)),
            ((0, 0), (97, 51)),
            // horizontal / vertical
            ((0, 5), (20, 5)),
            ((20, 5), (0, 5)),
            ((7, -3), (7, 15)),
            ((7, 15), (7, -3)),
            ((0, 5), (80, 5)),
            ((7, -30), (7, 70)),
            // points
            ((4, 4), (4, 4)),
            ((-4, -4), (-4, -4)),
            // negative coordinates
            ((-10, -10), (-2, -5)),
            ((-40, -30), (-2, -5)),
            ((-45, -45), (40, 20)),
        ];
        for &(a, b) in cases {
            check_line(a, b);
        }
    }

    #[test]
    fn lines_match_embedded_graphics_sweep() {
        for ex in (-45..=45).step_by(7) {
            for ey in (-45..=45).step_by(5) {
                check_line((0, 0), (ex, ey));
                check_line((ex, ey), (3, -2));
            }
        }
    }

    fn check_rect(x: i32, y: i32, w: u32, h: u32) {
        use embedded_graphics::prelude::{Point, PointsIter, Size};
        use embedded_graphics::primitives::Rectangle;
        let mut g = [[false; N]; N];
        let mut count = 0usize;
        ESP32Platform::fill_rect_optimized(Point2D::new(x as f32, y as f32), w, h, |px, py| {
            assert!(!g[(py + OFF) as usize][(px + OFF) as usize], "duplicate");
            set(&mut g, px, py);
            count += 1;
        });
        let mut e = [[false; N]; N];
        for p in Rectangle::new(Point::new(x, y), Size::new(w, h)).points() {
            set(&mut e, p.x, p.y);
        }
        assert!(g == e, "rect {x},{y} {w}x{h} differs");
        assert_eq!(count, (w * h) as usize);
    }

    #[test]
    fn rects_match_embedded_graphics() {
        let cases: &[(i32, i32, u32, u32)] = &[
            (0, 0, 1, 1),
            (0, 0, 0, 0),
            (3, 3, 0, 5),
            (3, 3, 5, 0),
            (2, 3, 4, 5),
            (-10, -7, 6, 9),
            (-20, -20, 33, 3),
            (0, 0, 31, 2),
            (0, 0, 32, 2),
            (0, 0, 64, 3),
            (-5, 4, 70, 5),
            (10, -15, 1, 40),
            (-30, -30, 100, 20),
        ];
        for &(x, y, w, h) in cases {
            check_rect(x, y, w, h);
        }
    }

    #[cfg(feature = "std")]
    #[test]
    fn math_accuracy() {
        use core::f32::consts::PI;
        let mut max_sin = 0.0f32;
        let mut max_cos = 0.0f32;
        let n = 20000;
        for i in 0..=n {
            let x = -4.0 * PI + 8.0 * PI * (i as f32) / (n as f32);
            max_sin = max_sin.max((ESP32Platform::fast_sin(x) - (x as f64).sin() as f32).abs());
            max_cos = max_cos.max((ESP32Platform::fast_cos(x) - (x as f64).cos() as f32).abs());
        }
        assert!(max_sin < 1e-4, "sin err {max_sin}");
        assert!(max_cos < 1e-4, "cos err {max_cos}");

        let mut max_rel = 0.0f64;
        let mut x = 0.01f32;
        while x <= 10000.0 {
            let r = ESP32Platform::fast_sqrt(x) as f64;
            let e = (x as f64).sqrt();
            max_rel = max_rel.max(((r - e) / e).abs());
            x *= 1.003;
        }
        for i in 0..=10000 {
            let x = i as f32;
            if x > 0.0 {
                let e = (x as f64).sqrt();
                max_rel = max_rel.max(((ESP32Platform::fast_sqrt(x) as f64 - e) / e).abs());
            }
        }
        assert!(max_rel < 1e-4, "sqrt rel err {max_rel}");
        assert_eq!(ESP32Platform::fast_sqrt(0.0), 0.0);
        assert_eq!(ESP32Platform::fast_sqrt(-1.0), 0.0);
    }
}
