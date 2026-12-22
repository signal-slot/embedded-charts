//! Math and drawing kernels for ARM targets
//!
//! This module is compiled for `target_arch = "arm"` (and in host tests). It has
//! two types, and [`get_platform`](super::get_platform) picks one of them:
//! - [`CortexM4Platform`] when the target has `target_has_atomic = "32"`: for
//!   example Cortex-M3, M4, M7, M23 and M33, and also ARM targets that are not
//!   Cortex-M.
//! - [`CortexM0Platform`] otherwise, for example Cortex-M0/M0+ (`thumbv6m`).
//!
//! Both are plain Rust: no DSP or SIMD intrinsics and no `asm!`. On a
//! hard-float target (`eabihf`) the compiler may use FPU instructions for the
//! `f32` arithmetic.
//!
//! Lines and rectangles convert coordinates with `as i32`: fractions are cut off
//! towards zero, NaN becomes 0, and infinite or out-of-range values become
//! `i32::MIN` or `i32::MAX`. The kernels do not guard against integer overflow
//! with such extreme values.

use super::PlatformOptimized;
use crate::data::Point2D;

/// Kernels picked for ARM targets without 32-bit atomics, such as Cortex-M0/M0+
pub struct CortexM0Platform;

impl PlatformOptimized for CortexM0Platform {
    /// Approximate square root.
    ///
    /// Returns 0 for `x <= 0`, including negative infinity. Returns NaN for NaN
    /// and also for positive infinity. For normal positive input the relative
    /// error is below about 0.0018. Results for subnormal input are far off.
    fn fast_sqrt(x: f32) -> f32 {
        // Newton-Raphson in `f32` arithmetic
        if x <= 0.0 {
            return 0.0;
        }

        let mut val = x;
        let mut last;

        // Initial guess from the bit pattern (roughly halves the exponent)
        let i = val.to_bits();
        let guess = f32::from_bits((i >> 1) + (0x3f800000 >> 1));
        val = guess;

        // At most two Newton-Raphson steps; stops early when a step changes the
        // value by less than 0.0001
        for _ in 0..2 {
            last = val;
            val = (val + x / val) * 0.5;
            if (val - last).abs() < 0.0001 {
                break;
            }
        }

        val
    }

    /// Sine by Bhaskara I's approximation (7th century).
    ///
    /// The absolute error is below 0.002 for arguments within ±100 radians. It
    /// grows for large arguments, because the range reduction uses an `f32`
    /// value of 2π; around 1e9 the result is meaningless. Returns NaN for
    /// infinite or NaN input.
    fn fast_sin(x: f32) -> f32 {
        // Reduce to [0, 2π), then use sin(x) = -sin(2π - x) for the upper half
        let mut x = x % (2.0 * core::f32::consts::PI);
        if x < 0.0 {
            x += 2.0 * core::f32::consts::PI;
        }

        if x > core::f32::consts::PI {
            x = 2.0 * core::f32::consts::PI - x;
            return -Self::fast_sin(x);
        }

        let x_norm = x / core::f32::consts::PI;
        // 16 t (1 - t) / (5 - 4 t (1 - t)) with t = x / π
        let p = x_norm * (1.0 - x_norm);
        16.0 * p / (5.0 - 4.0 * p)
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
    /// Some lines differ by one pixel from `embedded-graphics`, for example
    /// (0, 0) to (2, 1). Spans above about 2^30 pixels overflow the error term.
    fn draw_line_optimized(start: Point2D, end: Point2D, mut plot: impl FnMut(i32, i32)) {
        // Integer arithmetic after the coordinate conversion
        let x0 = start.x as i32;
        let y0 = start.y as i32;
        let x1 = end.x as i32;
        let y1 = end.y as i32;

        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };

        let mut x = x0;
        let mut y = y0;
        let mut err = dx + dy;

        loop {
            plot(x, y);

            if x == x1 && y == y1 {
                break;
            }

            let e2 = err << 1;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Calls `plot` once for each pixel, row by row.
    ///
    /// Draws nothing if `width` or `height` is 0 or above `i32::MAX`. Coordinates
    /// that reach past `i32::MAX` overflow, and so does a `width` less than 4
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

        for y in 0..height {
            let y_coord = y0 + y;

            // Unrolled by 4; there is no alignment check
            let mut x = 0;
            while x + 4 <= width {
                plot(x0 + x, y_coord);
                plot(x0 + x + 1, y_coord);
                plot(x0 + x + 2, y_coord);
                plot(x0 + x + 3, y_coord);
                x += 4;
            }

            // Handle remaining pixels
            while x < width {
                plot(x0 + x, y_coord);
                x += 1;
            }
        }
    }
}

/// Kernels picked for ARM targets with 32-bit atomics (Cortex-M3 and up, among others)
///
/// Despite the name, nothing here is specific to Cortex-M4 or M7.
pub struct CortexM4Platform;

impl PlatformOptimized for CortexM4Platform {
    /// Same code as [`CortexM0Platform`], with the same limits.
    fn fast_sqrt(x: f32) -> f32 {
        // No explicit square-root instruction is used, also on cores with an FPU
        CortexM0Platform::fast_sqrt(x)
    }

    /// Sine by a polynomial of degree 7.
    ///
    /// The absolute error is below 0.0005 for arguments within ±100 radians,
    /// smaller than that of [`CortexM0Platform`]. It grows for large arguments,
    /// because the range reduction uses an `f32` value of 2π; around 1e9 the
    /// result is meaningless. Returns NaN for infinite or NaN input.
    fn fast_sin(x: f32) -> f32 {
        // Reduce to [0, π/2]
        let mut x = x % (2.0 * core::f32::consts::PI);
        if x < 0.0 {
            x += 2.0 * core::f32::consts::PI;
        }

        let sign = if x > core::f32::consts::PI {
            x -= core::f32::consts::PI;
            -1.0
        } else {
            1.0
        };

        if x > core::f32::consts::PI / 2.0 {
            x = core::f32::consts::PI - x;
        }

        let x2 = x * x;
        sign * x * (1.0 - x2 * (0.16666667 - x2 * (0.00833333 - x2 * 0.00019841)))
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
    /// Spans above `i32::MAX` pixels overflow.
    fn draw_line_optimized(start: Point2D, end: Point2D, mut plot: impl FnMut(i32, i32)) {
        // Plain integer loops, one for each major axis
        let x0 = start.x as i32;
        let y0 = start.y as i32;
        let x1 = end.x as i32;
        let y1 = end.y as i32;

        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();

        if dx > dy {
            // Mostly horizontal: step along x
            let sx = if x0 < x1 { 1 } else { -1 };
            let sy = if y0 < y1 { 1 } else { -1 };
            let mut err = dx >> 1;
            let mut y = y0;

            let mut x = x0;
            while x != x1 {
                plot(x, y);
                err -= dy;
                if err < 0 {
                    y += sy;
                    err += dx;
                }
                x += sx;
            }
            plot(x1, y1);
        } else {
            // Mostly vertical or diagonal: step along y
            let sx = if x0 < x1 { 1 } else { -1 };
            let sy = if y0 < y1 { 1 } else { -1 };
            let mut err = dy >> 1;
            let mut x = x0;

            let mut y = y0;
            while y != y1 {
                plot(x, y);
                err -= dx;
                if err < 0 {
                    x += sx;
                    err += dy;
                }
                y += sy;
            }
            plot(x1, y1);
        }
    }

    /// Calls `plot` once for each pixel, row by row.
    ///
    /// Draws nothing if `width` or `height` is 0 or above `i32::MAX`. Coordinates
    /// that reach past `i32::MAX` overflow, and so does a `width` less than 8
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

        for y in 0..height {
            let y_coord = y0 + y;

            // Unrolled by 8; the pixels are still plotted one after another
            let mut x = 0;
            while x + 8 <= width {
                plot(x0 + x, y_coord);
                plot(x0 + x + 1, y_coord);
                plot(x0 + x + 2, y_coord);
                plot(x0 + x + 3, y_coord);
                plot(x0 + x + 4, y_coord);
                plot(x0 + x + 5, y_coord);
                plot(x0 + x + 6, y_coord);
                plot(x0 + x + 7, y_coord);
                x += 8;
            }

            // Handle remaining pixels
            while x < width {
                plot(x0 + x, y_coord);
                x += 1;
            }
        }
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

    use embedded_graphics::{
        draw_target::DrawTarget,
        geometry::{OriginDimensions, Size},
        pixelcolor::BinaryColor,
        prelude::*,
        primitives::{Line, Primitive, PrimitiveStyle, Rectangle},
        Pixel,
    };

    const G: usize = 64;
    const OFF: i32 = 16;

    struct Grid([[bool; G]; G]);

    impl Grid {
        fn new() -> Self {
            Grid([[false; G]; G])
        }
        fn set(&mut self, x: i32, y: i32) {
            let (gx, gy) = (x + OFF, y + OFF);
            assert!((0..G as i32).contains(&gx) && (0..G as i32).contains(&gy));
            self.0[gy as usize][gx as usize] = true;
        }
    }

    impl OriginDimensions for Grid {
        fn size(&self) -> Size {
            Size::new(G as u32, G as u32)
        }
    }

    impl DrawTarget for Grid {
        type Color = BinaryColor;
        type Error = core::convert::Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), Self::Error> {
            for Pixel(p, _) in pixels {
                self.set(p.x, p.y);
            }
            Ok(())
        }
    }

    fn lines_equal<P: PlatformOptimized>(a: (i32, i32), b: (i32, i32)) {
        let mut ours = Grid::new();
        P::draw_line_optimized(
            Point2D::new(a.0 as f32, a.1 as f32),
            Point2D::new(b.0 as f32, b.1 as f32),
            |x, y| ours.set(x, y),
        );
        let mut eg = Grid::new();
        Line::new(
            embedded_graphics::geometry::Point::new(a.0, a.1),
            embedded_graphics::geometry::Point::new(b.0, b.1),
        )
        .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
        .draw(&mut eg)
        .unwrap();
        assert!(ours.0 == eg.0, "line {:?} -> {:?} differs", a, b);
    }

    fn rects_equal<P: PlatformOptimized>(tl: (i32, i32), w: u32, h: u32) {
        let mut ours = Grid::new();
        P::fill_rect_optimized(Point2D::new(tl.0 as f32, tl.1 as f32), w, h, |x, y| {
            ours.set(x, y)
        });
        let mut eg = Grid::new();
        Rectangle::new(
            embedded_graphics::geometry::Point::new(tl.0, tl.1),
            Size::new(w, h),
        )
        .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
        .draw(&mut eg)
        .unwrap();
        assert!(ours.0 == eg.0, "rect {:?} {}x{} differs", tl, w, h);
    }

    fn pixels_match<P: PlatformOptimized>() {
        let c = (10, 10);
        // horizontal, vertical, 8 octants (shallow and steep in every direction)
        let ends = [
            (30, 10),
            (-10, 10),
            (10, 30),
            (10, -10),
            (30, 14),
            (30, 26),
            (14, 30),
            (-6, 30),
            (-10, 26),
            (-10, -6),
            (-6, -10),
            (14, -10),
            (30, -6),
            (30, -2),
            (23, 10),
            (7, 8),
            (3, 3),
        ];
        for e in ends {
            lines_equal::<P>(c, e);
            lines_equal::<P>(e, c);
        }
        // single point, small and negative coordinates
        lines_equal::<P>((5, 5), (5, 5));
        lines_equal::<P>((-5, -3), (7, 9));
        lines_equal::<P>((-3, 2), (-12, -9));
        lines_equal::<P>((0, 0), (1, 1));
        lines_equal::<P>((0, 0), (13, 5));
        lines_equal::<P>((0, 0), (5, 13));
        lines_equal::<P>((0, 0), (7, 7));
        lines_equal::<P>((0, 0), (7, 3));

        for (tl, w, h) in [
            ((2, 3), 4, 5),
            ((0, 0), 1, 1),
            ((5, 5), 0, 7),
            ((5, 5), 7, 0),
            ((5, 5), 0, 0),
            ((-5, -4), 9, 6),
            ((-8, 3), 17, 3),
            ((0, 0), 3, 1),
            ((1, 1), 8, 2),
            ((1, 1), 9, 9),
            ((-3, -3), 40, 20),
        ] {
            rects_equal::<P>(tl, w, h);
        }
    }

    #[test]
    fn pixel_sets_match_embedded_graphics() {
        pixels_match::<CortexM0Platform>();
        pixels_match::<CortexM4Platform>();
    }

    #[test]
    fn sin_cos_reference_values() {
        use core::f32::consts::{FRAC_PI_2, FRAC_PI_6, PI};
        // Bhaskara I: max error ~0.0016; M4 polynomial: ~0.0002
        for (x, s) in [
            (0.0, 0.0),
            (FRAC_PI_6, 0.5),
            (FRAC_PI_2, 1.0),
            (-FRAC_PI_2, -1.0),
        ] {
            assert!(
                (CortexM0Platform::fast_sin(x) - s).abs() < 0.002,
                "m0 sin {x}"
            );
            assert!(
                (CortexM4Platform::fast_sin(x) - s).abs() < 0.0005,
                "m4 sin {x}"
            );
        }
        assert!((CortexM0Platform::fast_cos(0.0) - 1.0).abs() < 0.002);
        assert!((CortexM4Platform::fast_cos(0.0) - 1.0).abs() < 0.0005);
        assert!((CortexM0Platform::fast_cos(PI) + 1.0).abs() < 0.002);
        assert!((CortexM4Platform::fast_cos(PI) + 1.0).abs() < 0.0005);
    }

    #[cfg(feature = "std")]
    #[test]
    fn trig_and_sqrt_accuracy() {
        use core::f32::consts::PI;
        // M0 (Bhaskara I) <= 0.002 absolute, M4 (poly) <= 0.0005 absolute
        let n = 8000;
        for i in 0..=n {
            let x = -4.0 * PI + 8.0 * PI * i as f32 / n as f32;
            assert!(
                (CortexM0Platform::fast_sin(x) - x.sin()).abs() < 0.002,
                "m0 sin {x}"
            );
            assert!(
                (CortexM0Platform::fast_cos(x) - x.cos()).abs() < 0.002,
                "m0 cos {x}"
            );
            assert!(
                (CortexM4Platform::fast_sin(x) - x.sin()).abs() < 0.0005,
                "m4 sin {x}"
            );
            assert!(
                (CortexM4Platform::fast_cos(x) - x.cos()).abs() < 0.0005,
                "m4 cos {x}"
            );
        }
        // sqrt: relative error <= 1e-3 over 0.01..=10000
        for i in 1..=10000 {
            let x = i as f32 * 0.01;
            let r = x.sqrt();
            assert!(
                (CortexM0Platform::fast_sqrt(x) - r).abs() / r < 1e-3,
                "m0 sqrt {x}"
            );
            assert!(
                (CortexM4Platform::fast_sqrt(x) - r).abs() / r < 1e-3,
                "m4 sqrt {x}"
            );
        }
        assert_eq!(CortexM0Platform::fast_sqrt(0.0), 0.0);
        assert_eq!(CortexM4Platform::fast_sqrt(-1.0), 0.0);
    }

    #[test]
    fn platforms_work_on_host() {
        check::<CortexM0Platform>();
        check::<CortexM4Platform>();
    }
}
