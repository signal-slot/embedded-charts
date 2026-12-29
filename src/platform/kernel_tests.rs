//! What the platform kernels compute for ordinary input, on every platform.
//!
//! References are `f64` maths for the scalar kernels and `embedded-graphics`
//! for lines and rectangles. Inputs with known defects (spans above about 2^30,
//! infinite coordinates, angles beyond 1e4, square roots of infinity) are left
//! out on purpose.

use super::{
    arm::{CortexM0Platform, CortexM4Platform},
    esp32::ESP32Platform,
    riscv::RiscVPlatform,
    GenericPlatform, PlatformOptimized,
};
use crate::data::Point2D;
use embedded_graphics::{
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};
use std::vec::Vec;

// ---------------------------------------------------------------- square root

/// Largest relative error of `sqrt` against `f64` over every `step`th positive
/// bit pattern from `lo` to `hi`, both ends included.
fn sqrt_error(sqrt: fn(f32) -> f32, lo: f32, hi: f32, step: usize) -> f64 {
    let (lo, hi) = (lo.to_bits(), hi.to_bits());
    (lo..=hi)
        .step_by(step)
        .chain([hi])
        .map(|bits| {
            let x = f32::from_bits(bits);
            let want = f64::from(x).sqrt();
            let error = ((f64::from(sqrt(x)) - want) / want).abs();
            // `f64::max` below would skip a NaN
            assert!(!error.is_nan(), "sqrt({x:e}) is NaN");
            error
        })
        .fold(0.0, f64::max)
}

/// `firmware` bounds the range 0.25 to 1500 that the board firmwares use,
/// `normal` every positive normal number up to `f32::MAX`.
#[track_caller]
fn check_sqrt<P: PlatformOptimized>(firmware: f64, normal: f64) {
    let error = sqrt_error(P::fast_sqrt, 0.25, 1500.0, 101);
    assert!(error < firmware, "0.25..=1500: {error:e}");
    let error = sqrt_error(P::fast_sqrt, f32::MIN_POSITIVE, f32::MAX, 2039);
    assert!(error < normal, "normal range: {error:e}");
}

#[test]
fn sqrt_cortex_m0() {
    // Measured: 1.565e-6 (0.25..=1500), 1.735e-3 (all normals). The larger
    // figure is from tiny input, where the absolute early exit stops after one
    // Newton step.
    check_sqrt::<CortexM0Platform>(1.65e-6, 1.79e-3);
}

#[test]
fn sqrt_cortex_m4() {
    // Measured: 1.565e-6 (0.25..=1500), 1.735e-3 (all normals).
    check_sqrt::<CortexM4Platform>(1.65e-6, 1.79e-3);
}

#[test]
fn sqrt_esp32() {
    // Measured: 8.94e-8 (0.25..=1500), 8.94e-8 (all normals).
    check_sqrt::<ESP32Platform>(9.4e-8, 9.4e-8);
}

#[test]
fn sqrt_riscv() {
    // Measured: 4.762e-6 (0.25..=1500), 4.762e-6 (all normals).
    check_sqrt::<RiscVPlatform>(5.0e-6, 5.0e-6);
}

#[test]
fn sqrt_generic() {
    // Measured: 1.752e-3 (0.25..=1500), 1.752e-3 (all normals).
    check_sqrt::<GenericPlatform>(1.8e-3, 1.8e-3);
}

// ---------------------------------------------------------------- sine, cosine

/// Checks the absolute error of both kernels against `f64` for -10 to 10, in
/// steps of 1e-5. The reference takes the rounded `f32` argument, so only the
/// kernel's error counts.
#[track_caller]
fn check_sin_cos<P: PlatformOptimized>(sin_limit: f64, cos_limit: f64) {
    const HALF: i32 = 1_000_000;
    let (mut sin_error, mut cos_error) = (0.0f64, 0.0f64);
    for i in -HALF..=HALF {
        let x = (f64::from(i) * 10.0 / f64::from(HALF)) as f32;
        let es = (f64::from(P::fast_sin(x)) - f64::from(x).sin()).abs();
        let ec = (f64::from(P::fast_cos(x)) - f64::from(x).cos()).abs();
        assert!(!es.is_nan() && !ec.is_nan(), "NaN at {x}");
        sin_error = sin_error.max(es);
        cos_error = cos_error.max(ec);
    }
    assert!(sin_error < sin_limit, "sin: {sin_error:e}");
    assert!(cos_error < cos_limit, "cos: {cos_error:e}");
}

#[test]
fn sin_cos_cortex_m0() {
    // Measured: sin 1.632e-3, cos 1.632e-3.
    check_sin_cos::<CortexM0Platform>(1.68e-3, 1.68e-3);
}

#[test]
fn sin_cos_cortex_m4() {
    // Measured: sin 1.569e-4, cos 1.569e-4.
    check_sin_cos::<CortexM4Platform>(1.62e-4, 1.62e-4);
}

#[test]
fn sin_cos_esp32() {
    // Measured: sin 3.71e-6, cos 3.71e-6.
    check_sin_cos::<ESP32Platform>(3.9e-6, 3.9e-6);
}

#[test]
fn sin_cos_riscv() {
    // Measured: sin 4.227e-3, cos 4.227e-3.
    check_sin_cos::<RiscVPlatform>(4.3e-3, 4.3e-3);
}

#[test]
fn sin_cos_generic() {
    // Measured: sin 1.568e-4, cos 1.568e-4.
    check_sin_cos::<GenericPlatform>(1.62e-4, 1.62e-4);
}

// ---------------------------------------------------------------- pixels

type Pixels = Vec<(i32, i32)>;

/// Records what `embedded-graphics` draws, in draw order.
struct Recorder(Pixels);

impl OriginDimensions for Recorder {
    fn size(&self) -> Size {
        // the default `fill_solid` does not clip to this
        Size::new(1024, 1024)
    }
}

impl DrawTarget for Recorder {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.0.extend(pixels.into_iter().map(|p| (p.0.x, p.0.y)));
        Ok(())
    }
}

type LineKernel = fn(Point2D, Point2D, &mut Pixels);
type RectKernel = fn(Point2D, u32, u32, &mut Pixels);

fn line<P: PlatformOptimized>(a: Point2D, b: Point2D, out: &mut Pixels) {
    P::draw_line_optimized(a, b, |x, y| out.push((x, y)));
}

fn rect<P: PlatformOptimized>(top_left: Point2D, width: u32, height: u32, out: &mut Pixels) {
    P::fill_rect_optimized(top_left, width, height, |x, y| out.push((x, y)));
}

/// How a kernel's pixels must relate to those of `embedded-graphics`.
#[derive(Clone, Copy)]
enum Match {
    /// Same pixels in the same order (the `M5Stack` checksum depends on it).
    Order,
    /// Same pixels, in any order.
    Set,
    /// Lines only: as many pixels, one per step of the longer axis, each at
    /// most 1 px off along the shorter axis.
    WithinOnePixel,
}

fn point((x, y): (i32, i32)) -> Point2D {
    Point2D::new(x as f32, y as f32)
}

/// Sorted copy of `pixels`, after checking that none occurs twice.
fn sorted_unique(pixels: &[(i32, i32)], what: impl core::fmt::Debug) -> Pixels {
    let mut sorted = pixels.to_vec();
    sorted.sort_unstable();
    assert!(
        sorted.windows(2).all(|w| w[0] != w[1]),
        "{what:?}: pixel drawn twice"
    );
    sorted
}

/// Compares `kernel` with `embedded-graphics`' one-pixel line for every offset
/// of -80 to 80 on both axes, from several origins, in both directions.
fn check_lines(kernel: LineKernel, rule: Match) {
    const ORIGINS: [(i32, i32); 4] = [(0, 0), (-41, -23), (37, -61), (299, 219)];
    let mut got = Pixels::new();
    let mut want = Recorder(Pixels::new());
    for origin in ORIGINS {
        for dx in -80..=80 {
            for dy in -80..=80 {
                let end = (origin.0 + dx, origin.1 + dy);
                for (a, b) in [(origin, end), (end, origin)] {
                    got.clear();
                    kernel(point(a), point(b), &mut got);
                    want.0.clear();
                    Line::new(Point::new(a.0, a.1), Point::new(b.0, b.1))
                        .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
                        .draw(&mut want)
                        .unwrap();
                    check_line(&mut got, &mut want.0, a, b, rule);
                }
            }
        }
    }
}

fn check_line(got: &mut Pixels, want: &mut Pixels, a: (i32, i32), b: (i32, i32), rule: Match) {
    // Equal pixel sequences need no sorting; one line never repeats a pixel in
    // the reference.
    if got == want {
        return;
    }
    assert!(!matches!(rule, Match::Order), "{a:?}->{b:?}: order differs");
    let mut got = sorted_unique(got, (a, b));
    want.sort_unstable();
    if matches!(rule, Match::Set) {
        assert!(got == *want, "{a:?}->{b:?}: pixels differ");
        return;
    }
    assert_eq!(got.len(), want.len(), "{a:?}->{b:?}: pixel count");
    assert!(
        got.contains(&a) && got.contains(&b),
        "{a:?}->{b:?}: end point missing"
    );
    // (position along the longer axis, position along the shorter one)
    if (b.1 - a.1).abs() > (b.0 - a.0).abs() {
        for p in got.iter_mut().chain(want.iter_mut()) {
            *p = (p.1, p.0);
        }
        got.sort_unstable();
        want.sort_unstable();
    }
    for (g, w) in got.iter().zip(want.iter()) {
        assert!(
            g.0 == w.0 && (g.1 - w.1).abs() <= 1,
            "{a:?}->{b:?}: more than 1 px off ({g:?}, {w:?} as major, minor)"
        );
    }
}

#[test]
fn line_cortex_m0() {
    // M0 does not reproduce embedded-graphics pixel for pixel: it differs by at
    // most 1 px, with the same pixel count. Exactly that is pinned here.
    check_lines(line::<CortexM0Platform>, Match::WithinOnePixel);
}

#[test]
fn line_cortex_m4() {
    check_lines(line::<CortexM4Platform>, Match::Set);
}

#[test]
fn line_esp32() {
    check_lines(line::<ESP32Platform>, Match::Order);
}

#[test]
fn line_riscv() {
    check_lines(line::<RiscVPlatform>, Match::Set);
}

#[test]
fn line_generic() {
    check_lines(line::<GenericPlatform>, Match::Order);
}

/// Compares `kernel` with `embedded-graphics`' filled rectangle. The sizes run
/// from zero past every unroll, tile and chunk width (4, 8, 16, 32).
fn check_rects(kernel: RectKernel, rule: Match) {
    const CORNERS: [(i32, i32); 5] = [(0, 0), (-41, -23), (-7, 5), (3, -90), (250, 190)];
    const WIDTHS: [u32; 16] = [0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 32, 33, 70];
    const HEIGHTS: [u32; 10] = [0, 1, 2, 3, 15, 16, 17, 31, 33, 40];
    let mut got = Pixels::new();
    let mut want = Recorder(Pixels::new());
    for corner in CORNERS {
        for width in WIDTHS {
            for height in HEIGHTS {
                let what = (corner, width, height);
                got.clear();
                kernel(point(corner), width, height, &mut got);
                want.0.clear();
                Rectangle::new(Point::new(corner.0, corner.1), Size::new(width, height))
                    .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
                    .draw(&mut want)
                    .unwrap();
                assert_eq!(want.0.len(), (width * height) as usize, "{what:?}");
                if got == want.0 {
                    continue;
                }
                assert!(matches!(rule, Match::Set), "{what:?}: order differs");
                want.0.sort_unstable();
                assert!(sorted_unique(&got, what) == want.0, "{what:?}: differs");
            }
        }
    }
}

#[test]
fn rect_cortex_m0() {
    check_rects(rect::<CortexM0Platform>, Match::Set);
}

#[test]
fn rect_cortex_m4() {
    check_rects(rect::<CortexM4Platform>, Match::Set);
}

#[test]
fn rect_esp32() {
    check_rects(rect::<ESP32Platform>, Match::Order);
}

#[test]
fn rect_riscv() {
    check_rects(rect::<RiscVPlatform>, Match::Set);
}

#[test]
fn rect_generic() {
    check_rects(rect::<GenericPlatform>, Match::Order);
}

// ---------------------------------------------------------------- boundaries

/// `fast_sin` mirrors angles above pi by calling itself. The comparison has to
/// be strict: pi itself maps to pi, so `>=` would recurse without end.
#[test]
fn sin_at_pi_cortex_m0() {
    use core::f32::consts::{FRAC_PI_2, PI};
    // 2e-3 is the accuracy that `arm::tests` states for this kernel
    for x in [PI, -PI] {
        assert!(CortexM0Platform::fast_sin(x).abs() < 0.002, "sin({x})");
    }
    assert!(CortexM0Platform::fast_cos(FRAC_PI_2).abs() < 0.002);
}
