//! Platform-specific optimizations for embedded systems
//!
//! This module provides optimized implementations for different embedded platforms:
//! - ARM Cortex-M series: `CortexM0Platform` on v6-M, `CortexM4Platform` on v7-M/v7E-M/v8-M
//!   (see [`get_platform`] for the selection rule)
//! - RISC-V 32-bit (RISC-V 64-bit gets [`GenericPlatform`])
//! - ESP32 family

use crate::data::Point2D;

// Platform detection and configuration
// The platform modules are also compiled under `cfg(test)` on the host so that
// `cargo clippy --all-targets` and `cargo test` check them (lints, unexpected
// cfgs, the crate-wide `deny` on raw-pointer code); only `get_platform` selects them by architecture.
#[cfg(any(target_arch = "arm", test))]
pub mod arm;

#[cfg(any(target_arch = "riscv32", test))]
pub mod riscv;

#[cfg(any(target_arch = "xtensa", test))]
pub mod esp32;

#[cfg(test)]
mod kernel_tests;

/// Trait for platform-specific optimized operations
///
/// This trait provides optimized implementations of common mathematical
/// and drawing operations for different embedded platforms.
pub trait PlatformOptimized {
    /// Fast square root implementation
    fn fast_sqrt(x: f32) -> f32;

    /// Fast sine approximation
    fn fast_sin(x: f32) -> f32;

    /// Fast cosine approximation
    fn fast_cos(x: f32) -> f32;

    /// Optimized line drawing
    fn draw_line_optimized(start: Point2D, end: Point2D, plot: impl FnMut(i32, i32));

    /// Optimized rectangle filling
    fn fill_rect_optimized(top_left: Point2D, width: u32, height: u32, plot: impl FnMut(i32, i32));
}

// ARM selection rule.
//
// Stable rustc does not set `target_feature = "dsp"` for the bare-metal thumb targets (a compiler
// that exposes unstable target features sets it on thumbv7em), so it cannot be used to tell the
// cores apart. What stable rustc does set is `target_has_atomic = "32"`: present on thumbv7m,
// thumbv7em and thumbv8m.{base,main} (they have LDREX/STREX), absent on thumbv6m (Cortex-M0/M0+).
// `CortexM4Platform` is plain Rust (no DSP intrinsics, no `asm!`, no hand-written FPU instruction;
// on eabihf targets the compiler uses FPU arithmetic for it), so it is valid on every v7-M/v8-M
// core, including thumbv8m.base, and is picked whenever the atomic cfg is present. v6-M keeps the
// cheaper `CortexM0Platform`.
#[cfg(all(target_arch = "arm", target_has_atomic = "32"))]
type SelectedPlatform = arm::CortexM4Platform;
#[cfg(all(target_arch = "arm", not(target_has_atomic = "32")))]
type SelectedPlatform = arm::CortexM0Platform;
#[cfg(target_arch = "riscv32")]
type SelectedPlatform = riscv::RiscVPlatform;
#[cfg(target_arch = "xtensa")]
type SelectedPlatform = esp32::ESP32Platform;
#[cfg(not(any(target_arch = "arm", target_arch = "riscv32", target_arch = "xtensa")))]
type SelectedPlatform = GenericPlatform;

/// Name of the platform type that [`get_platform`] returns (for checks on the host and in builds).
#[doc(hidden)]
pub const SELECTED_PLATFORM_NAME: &str = {
    #[cfg(all(target_arch = "arm", target_has_atomic = "32"))]
    {
        "CortexM4Platform"
    }
    #[cfg(all(target_arch = "arm", not(target_has_atomic = "32")))]
    {
        "CortexM0Platform"
    }
    #[cfg(target_arch = "riscv32")]
    {
        "RiscVPlatform"
    }
    #[cfg(target_arch = "xtensa")]
    {
        "ESP32Platform"
    }
    #[cfg(not(any(target_arch = "arm", target_arch = "riscv32", target_arch = "xtensa")))]
    {
        "GenericPlatform"
    }
};

#[allow(dead_code)] // only reached through the const guard below
const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

// Build-time guard: a wrong ARM pick fails the build. The expectation uses `cfg!`, which is
// written independently of the `#[cfg]` selection above.
const _: () = {
    if cfg!(target_arch = "arm") {
        let want = if cfg!(target_has_atomic = "32") {
            "CortexM4Platform"
        } else {
            "CortexM0Platform"
        };
        assert!(str_eq(SELECTED_PLATFORM_NAME, want));
    }
};

/// Get the platform-specific implementation
///
/// On ARM, `CortexM4Platform` is returned for v7-M/v7E-M/v8-M (detected by
/// `target_has_atomic = "32"`) and `CortexM0Platform` for v6-M. RISC-V 32 and Xtensa get their
/// own platforms; everything else gets `GenericPlatform`.
pub fn get_platform() -> impl PlatformOptimized {
    SelectedPlatform {}
}

/// Generic fallback implementation for platforms without specific optimizations
pub struct GenericPlatform;

impl PlatformOptimized for GenericPlatform {
    /// Approximate square root (one Newton step on the fast inverse square root).
    ///
    /// Outside the positive finite numbers `GenericPlatform` returns:
    /// - `0.0` for `x <= 0.0`, including `-0.0` and negative infinity
    /// - infinity for infinity
    /// - NaN for NaN
    fn fast_sqrt(x: f32) -> f32 {
        if x <= 0.0 {
            return 0.0;
        }
        if !x.is_finite() {
            return x; // +inf or NaN
        }

        // Fast inverse square root approximation
        let i = x.to_bits();
        let i = 0x5f3759df - (i >> 1);
        let y = f32::from_bits(i);
        let y = y * (1.5 - 0.5 * x * y * y);
        x * y
    }

    fn fast_sin(x: f32) -> f32 {
        // Normalize to [0, 2π]
        let mut x = x % (2.0 * core::f32::consts::PI);
        if x < 0.0 {
            x += 2.0 * core::f32::consts::PI;
        }

        // Reduce to [0, π]
        let sign = if x > core::f32::consts::PI {
            x -= core::f32::consts::PI;
            -1.0
        } else {
            1.0
        };

        // Reduce to [0, π/2]
        if x > core::f32::consts::PI / 2.0 {
            x = core::f32::consts::PI - x;
        }

        // Use a more accurate polynomial approximation
        let x2 = x * x;
        sign * x * (1.0 - x2 * (0.16666667 - x2 * (0.00833333 - x2 * 0.0001984)))
    }

    fn fast_cos(x: f32) -> f32 {
        // cos(x) = sin(x + π/2)
        Self::fast_sin(x + core::f32::consts::PI / 2.0)
    }

    fn draw_line_optimized(start: Point2D, end: Point2D, mut plot: impl FnMut(i32, i32)) {
        // Bresenham's line algorithm
        let mut x0 = start.x as i32;
        let mut y0 = start.y as i32;
        let x1 = end.x as i32;
        let y1 = end.y as i32;

        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;

        loop {
            plot(x0, y0);

            if x0 == x1 && y0 == y1 {
                break;
            }

            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x0 += sx;
            }
            if e2 < dx {
                err += dx;
                y0 += sy;
            }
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

        for y in 0..height as i32 {
            for x in 0..width as i32 {
                plot(x0 + x, y0 + y);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{
        pixelcolor::BinaryColor,
        prelude::*,
        primitives::{Line, PrimitiveStyle, Rectangle},
    };

    #[test]
    fn selected_platform_matches_target() {
        let name = core::any::type_name::<SelectedPlatform>();
        assert!(name.ends_with(SELECTED_PLATFORM_NAME), "{name}");
        #[cfg(not(any(target_arch = "arm", target_arch = "riscv32", target_arch = "xtensa")))]
        assert_eq!(SELECTED_PLATFORM_NAME, "GenericPlatform");
        let _ = get_platform();
    }

    /// `str_eq` backs the build-time guard on the ARM platform selection, which
    /// does not run on the host: an `str_eq` that accepts unequal names would
    /// switch the guard off without any build failing.
    #[test]
    fn str_eq_compares_names() {
        assert!(str_eq("", ""));
        assert!(str_eq("CortexM0Platform", "CortexM0Platform"));
        // same length, different content
        assert!(!str_eq("CortexM0Platform", "CortexM4Platform"));
        // difference in the first and in the last byte
        assert!(!str_eq("ab", "xb"));
        assert!(!str_eq("ab", "ax"));
        // different length
        assert!(!str_eq("ab", "abc"));
        assert!(!str_eq("abc", "ab"));
    }

    // Grid with an origin offset so that negative coordinates are covered.
    const N: usize = 64;
    const OFF: i32 = 24;

    struct Grid([[bool; N]; N]);

    impl Grid {
        fn new() -> Self {
            Grid([[false; N]; N])
        }
        fn set(&mut self, x: i32, y: i32) {
            let (gx, gy) = (x + OFF, y + OFF);
            assert!(
                (0..N as i32).contains(&gx) && (0..N as i32).contains(&gy),
                "pixel ({x},{y}) outside the test grid"
            );
            self.0[gy as usize][gx as usize] = true;
        }
    }

    impl OriginDimensions for Grid {
        fn size(&self) -> Size {
            Size::new(N as u32, N as u32)
        }
    }

    impl DrawTarget for Grid {
        type Color = BinaryColor;
        type Error = core::convert::Infallible;
        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<BinaryColor>>,
        {
            for Pixel(p, _) in pixels {
                self.set(p.x, p.y);
            }
            Ok(())
        }
    }

    fn pt(x: i32, y: i32) -> Point2D {
        Point2D::new(x as f32, y as f32)
    }

    fn check_rect(x: i32, y: i32, w: u32, h: u32) {
        let mut got = Grid::new();
        GenericPlatform::fill_rect_optimized(pt(x, y), w, h, |px, py| got.set(px, py));
        let mut want = Grid::new();
        Rectangle::new(Point::new(x, y), Size::new(w, h))
            .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
            .draw(&mut want)
            .unwrap();
        assert!(got.0 == want.0, "rect ({x},{y}) {w}x{h}");
    }

    fn check_line(a: (i32, i32), b: (i32, i32)) {
        let mut got = Grid::new();
        GenericPlatform::draw_line_optimized(pt(a.0, a.1), pt(b.0, b.1), |px, py| got.set(px, py));
        let mut want = Grid::new();
        Line::new(Point::new(a.0, a.1), Point::new(b.0, b.1))
            .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
            .draw(&mut want)
            .unwrap();
        assert!(got.0 == want.0, "line {a:?} -> {b:?}");
    }

    #[test]
    fn fill_rect_matches_embedded_graphics() {
        for &(x, y, w, h) in &[
            (0, 0, 1, 1),
            (3, 4, 10, 7),
            (-5, -6, 8, 9),
            (-3, 2, 1, 20),
            (2, -3, 20, 1),
            (5, 5, 0, 5),
            (5, 5, 5, 0),
            (5, 5, 0, 0),
        ] {
            check_rect(x, y, w, h);
        }
    }

    #[test]
    fn draw_line_matches_embedded_graphics() {
        let c = (0, 0);
        // 8 octants plus the 4 axes
        for &(dx, dy) in &[
            (20, 5),
            (5, 20),
            (-5, 20),
            (-20, 5),
            (-20, -5),
            (-5, -20),
            (5, -20),
            (20, -5),
            (20, 20),
            (-20, 20),
            (-20, -20),
            (20, -20),
            (20, 0),
            (-20, 0),
            (0, 20),
            (0, -20),
            (17, 7),
            (-13, 11),
            (7, -3),
        ] {
            check_line(c, (dx, dy));
            check_line((dx, dy), c);
        }
        // points and offsets with negative coordinates
        check_line((3, 3), (3, 3));
        check_line((-4, -4), (-4, -4));
        check_line((-8, -3), (6, 9));
        check_line((6, -9), (-8, 3));
    }

    #[cfg(feature = "std")]
    mod accuracy {
        use super::*;

        const TAU: f64 = core::f64::consts::TAU;

        #[test]
        fn sin_cos_within_bounds() {
            let n = 20_000;
            for i in 0..=n {
                let x = -4.0 * TAU + 8.0 * TAU * (i as f64) / (n as f64);
                let xf = x as f32;
                // reference uses the rounded f32 argument so only the kernel error is measured
                let r = xf as f64;
                let es = (GenericPlatform::fast_sin(xf) as f64 - r.sin()).abs();
                let ec = (GenericPlatform::fast_cos(xf) as f64 - r.cos()).abs();
                assert!(es < 1e-3, "sin({xf}) error {es}");
                assert!(ec < 1e-3, "cos({xf}) error {ec}");
            }
        }

        #[test]
        fn sqrt_within_bounds() {
            assert_eq!(GenericPlatform::fast_sqrt(0.0), 0.0);
            let mut x = 1e-4f32;
            while x < 1e6 {
                let want = (x as f64).sqrt();
                let got = GenericPlatform::fast_sqrt(x) as f64;
                assert!(
                    ((got - want) / want).abs() < 5e-3,
                    "sqrt({x}) = {got}, want {want}"
                );
                x *= 1.01;
            }
        }
    }
}
