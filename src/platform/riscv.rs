//! RISC-V specific optimizations
//!
//! Provides optimized implementations for RISC-V processors

use super::PlatformOptimized;
use crate::data::Point2D;

/// RISC-V platform optimizations
pub struct RiscVPlatform;

/// Square root for RV32I without an FPU (fast inverse square root + Newton).
#[cfg_attr(target_feature = "f", allow(dead_code))]
fn sqrt_no_fpu(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let threehalfs = 1.5f32;
    let x2 = x * 0.5f32;
    let mut i = x.to_bits();
    i = 0x5f375a86 - (i >> 1); // Magic constant tuned for better accuracy
    let mut y = f32::from_bits(i);

    // Two Newton-Raphson iterations
    y = y * (threehalfs - (x2 * y * y));
    y = y * (threehalfs - (x2 * y * y));

    x * y
}

impl PlatformOptimized for RiscVPlatform {
    fn fast_sqrt(x: f32) -> f32 {
        // RISC-V often has hardware FPU support
        #[cfg(target_feature = "f")]
        {
            // If F extension is available, use hardware sqrt
            x.sqrt()
        }

        #[cfg(not(target_feature = "f"))]
        {
            sqrt_no_fpu(x)
        }
    }

    fn fast_sin(x: f32) -> f32 {
        // RISC-V optimized sine using Padé approximation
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

        // Padé [3,2] approximation
        let x2 = x * x;
        // sin(x) ~= x * (60 - 7 x^2) / (60 + 3 x^2), |error| < 0.005 on [0, pi/2]
        let num = x * (60.0 - 7.0 * x2);
        let den = 60.0 + 3.0 * x2;
        sign * (num / den)
    }

    fn fast_cos(x: f32) -> f32 {
        // Use identity cos(x) = sin(x + π/2)
        Self::fast_sin(x + core::f32::consts::PI / 2.0)
    }

    fn draw_line_optimized(start: Point2D, end: Point2D, plot: impl FnMut(i32, i32)) {
        // RISC-V optimized Bresenham with branch prediction hints
        let x0 = start.x as i32;
        let y0 = start.y as i32;
        let x1 = end.x as i32;
        let y1 = end.y as i32;

        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();

        // Use conditional moves when available to reduce branches
        let steep = dy > dx;

        if steep {
            // Swap coordinates for steep lines
            Self::draw_line_steep(x0, y0, x1, y1, plot);
        } else {
            // Normal line drawing
            Self::draw_line_shallow(x0, y0, x1, y1, plot);
        }
    }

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

        // RISC-V benefits from predictable memory access patterns
        // Use tiling for better cache performance
        const TILE_SIZE: i32 = 16;

        let full_tiles_x = width / TILE_SIZE;
        let full_tiles_y = height / TILE_SIZE;
        let remainder_x = width % TILE_SIZE;
        let remainder_y = height % TILE_SIZE;

        // Process full tiles
        for tile_y in 0..full_tiles_y {
            for tile_x in 0..full_tiles_x {
                let base_x = x0 + tile_x * TILE_SIZE;
                let base_y = y0 + tile_y * TILE_SIZE;

                for dy in 0..TILE_SIZE {
                    for dx in 0..TILE_SIZE {
                        plot(base_x + dx, base_y + dy);
                    }
                }
            }
        }

        // Process right edge
        if remainder_x > 0 {
            for tile_y in 0..full_tiles_y {
                let base_x = x0 + full_tiles_x * TILE_SIZE;
                let base_y = y0 + tile_y * TILE_SIZE;

                for dy in 0..TILE_SIZE {
                    for dx in 0..remainder_x {
                        plot(base_x + dx, base_y + dy);
                    }
                }
            }
        }

        // Process bottom edge
        if remainder_y > 0 {
            for tile_x in 0..full_tiles_x {
                let base_x = x0 + tile_x * TILE_SIZE;
                let base_y = y0 + full_tiles_y * TILE_SIZE;

                for dy in 0..remainder_y {
                    for dx in 0..TILE_SIZE {
                        plot(base_x + dx, base_y + dy);
                    }
                }
            }
        }

        // Process bottom-right corner
        if remainder_x > 0 && remainder_y > 0 {
            let base_x = x0 + full_tiles_x * TILE_SIZE;
            let base_y = y0 + full_tiles_y * TILE_SIZE;

            for dy in 0..remainder_y {
                for dx in 0..remainder_x {
                    plot(base_x + dx, base_y + dy);
                }
            }
        }
    }
}

impl RiscVPlatform {
    /// Optimized line drawing for shallow lines (dx > dy)
    fn draw_line_shallow(x0: i32, y0: i32, x1: i32, y1: i32, mut plot: impl FnMut(i32, i32)) {
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };

        let mut err = dx >> 1;
        let mut x = x0;
        let mut y = y0;

        while x != x1 {
            plot(x, y);
            err -= dy;
            x += sx;

            // Branchless y increment
            let mask = err >> 31;
            y += sy & mask;
            err += dx & mask;
        }
        plot(x1, y1);
    }

    /// Optimized line drawing for steep lines (dy > dx)
    fn draw_line_steep(x0: i32, y0: i32, x1: i32, y1: i32, mut plot: impl FnMut(i32, i32)) {
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };

        let mut err = dy >> 1;
        let mut x = x0;
        let mut y = y0;

        while y != y1 {
            plot(x, y);
            err -= dx;
            y += sy;

            // Branchless x increment
            let mask = err >> 31;
            x += sx & mask;
            err += dy & mask;
        }
        plot(x1, y1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::PlatformOptimized;
    use embedded_graphics::{
        pixelcolor::BinaryColor,
        prelude::*,
        primitives::{Line, PrimitiveStyle, Rectangle},
    };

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
        check::<RiscVPlatform>();
    }

    // ---- pixel-set equality with embedded-graphics ----

    const G: usize = 128;
    const OFF: i32 = 48; // grid origin is (-OFF, -OFF)

    struct Grid([[bool; G]; G]);

    impl Grid {
        fn new() -> Self {
            Grid([[false; G]; G])
        }
        fn set(&mut self, x: i32, y: i32) {
            let (gx, gy) = (x + OFF, y + OFF);
            assert!(
                (0..G as i32).contains(&gx) && (0..G as i32).contains(&gy),
                "pixel ({x},{y}) outside test grid"
            );
            self.0[gy as usize][gx as usize] = true;
        }
        /// Like `set`, but panics when the pixel was already set.
        fn set_once(&mut self, x: i32, y: i32) {
            let (gx, gy) = (x + OFF, y + OFF);
            assert!(
                (0..G as i32).contains(&gx) && (0..G as i32).contains(&gy),
                "pixel ({x},{y}) outside test grid"
            );
            assert!(!self.0[gy as usize][gx as usize], "duplicate ({x},{y})");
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

    fn eg_rect(x: i32, y: i32, w: u32, h: u32) -> Grid {
        let mut g = Grid::new();
        Rectangle::new(Point::new(x, y), Size::new(w, h))
            .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
            .draw(&mut g)
            .unwrap();
        g
    }

    fn eg_line(a: (i32, i32), b: (i32, i32)) -> Grid {
        let mut g = Grid::new();
        Line::new(Point::new(a.0, a.1), Point::new(b.0, b.1))
            .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
            .draw(&mut g)
            .unwrap();
        g
    }

    fn check_rect(x: i32, y: i32, w: u32, h: u32) {
        let mut g = Grid::new();
        RiscVPlatform::fill_rect_optimized(Point2D::new(x as f32, y as f32), w, h, |px, py| {
            g.set_once(px, py)
        });
        assert!(g.0 == eg_rect(x, y, w, h).0, "rect ({x},{y}) {w}x{h}");
    }

    fn check_line(a: (i32, i32), b: (i32, i32)) {
        let mut g = Grid::new();
        RiscVPlatform::draw_line_optimized(
            Point2D::new(a.0 as f32, a.1 as f32),
            Point2D::new(b.0 as f32, b.1 as f32),
            |px, py| g.set(px, py),
        );
        assert!(g.0 == eg_line(a, b).0, "line {a:?} -> {b:?}");
    }

    #[test]
    fn fill_rect_matches_embedded_graphics() {
        let cases = [
            (0, 0, 0, 0),
            (3, 3, 0, 5),
            (3, 3, 5, 0),
            (0, 0, 1, 1),
            (5, 5, 4, 5),
            (-7, -9, 6, 3),
            (-3, -3, 10, 10),
            (0, 0, 15, 15),
            (0, 0, 16, 16),
            (0, 0, 17, 17),
            (1, 2, 33, 5),
            (1, 2, 5, 33),
            (-10, -10, 40, 37),
            (-1, 4, 31, 31),
        ];
        for (x, y, w, h) in cases {
            check_rect(x, y, w, h);
        }
    }

    #[test]
    fn draw_line_matches_embedded_graphics() {
        // Eight octants plus axes and a point, from the origin and off-origin.
        let dirs = [
            (30, 0),
            (30, 11),
            (30, 30),
            (11, 30),
            (0, 30),
            (-11, 30),
            (-30, 30),
            (-30, 11),
            (-30, 0),
            (-30, -11),
            (-30, -30),
            (-11, -30),
            (0, -30),
            (11, -30),
            (30, -30),
            (30, -11),
            (0, 0),
            (1, 0),
            (0, 1),
            (1, 1),
            (7, 3),
            (3, 7),
            (29, 13),
            (-29, 13),
        ];
        for (ox, oy) in [(0, 0), (-5, 3), (7, -2)] {
            for (dx, dy) in dirs {
                check_line((ox, oy), (ox + dx, oy + dy));
            }
        }
    }

    #[test]
    fn draw_line_reversed_matches_embedded_graphics() {
        for (a, b) in [((0, 0), (17, 5)), ((0, 0), (5, 17)), ((-3, 9), (14, -6))] {
            check_line(a, b);
            check_line(b, a);
        }
    }

    #[test]
    fn sqrt_non_f_branch_accuracy() {
        let mut x = 1.0e-3f32;
        while x <= 10000.0 {
            let y = sqrt_no_fpu(x);
            let r = x.sqrt();
            assert!(((y - r) / r).abs() < 1e-3, "sqrt({x}) = {y}, expected {r}");
            x *= 1.07;
        }
        for i in 1..=10000 {
            let x = i as f32;
            let r = x.sqrt();
            assert!(((sqrt_no_fpu(x) - r) / r).abs() < 1e-3, "sqrt({x})");
        }
        assert_eq!(sqrt_no_fpu(0.0), 0.0);
        assert_eq!(sqrt_no_fpu(-4.0), 0.0);
    }

    #[test]
    fn sqrt_accuracy() {
        assert_eq!(RiscVPlatform::fast_sqrt(0.0), 0.0);
        for i in 1..=10000 {
            let x = i as f32;
            let r = x.sqrt();
            let y = RiscVPlatform::fast_sqrt(x);
            assert!(((y - r) / r).abs() < 1e-3, "sqrt({x}) = {y}, expected {r}");
        }
    }

    #[cfg(feature = "std")]
    #[test]
    fn sin_cos_accuracy() {
        let tau = 2.0 * core::f32::consts::PI;
        let n = 20000;
        let mut worst: f32 = 0.0;
        for i in 0..=n {
            let x = -2.0 * tau + (4.0 * tau) * (i as f32) / (n as f32);
            let es = (RiscVPlatform::fast_sin(x) - (x as f64).sin() as f32).abs();
            let ec = (RiscVPlatform::fast_cos(x) - (x as f64).cos() as f32).abs();
            worst = worst.max(es).max(ec);
            assert!(es < 0.006, "sin({x}) error {es}");
            assert!(ec < 0.006, "cos({x}) error {ec}");
        }
        assert!(worst < 0.006);
    }
}
