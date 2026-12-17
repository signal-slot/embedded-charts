//! Bit-exact baseline for Catmull-Rom interpolated points, one expected value
//! set per math backend.
//!
//! Each case calls `CurveInterpolator::interpolate` with
//! `InterpolationType::CatmullRom`, tension 0.5, `closed: false`, and pins the
//! point count plus an FNV-1a hash over the `f32::to_bits` of every x and y in
//! order. Expected values are chosen by cfg with the backend precedence
//! `floating-point > libm-math > fixed-point > cordic-math > integer-math`.
//! To regenerate a backend's values, run the test with that backend; the
//! failure message prints the observed table.

// Needs the chart feature and at least one math backend: every `EXPECTED`
// table below is gated on one backend by precedence, so with no backend
// active there is no table to compare against and the file would not compile.
#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use embedded_charts::{
    data::point::Point2D,
    error::ChartError,
    math::interpolation::{
        CurveInterpolator, InterpolationConfig, InterpolationType, MAX_INTERPOLATED_POINTS,
    },
};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv_u32(hash: &mut u64, v: u32) {
    for b in v.to_le_bytes() {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn config(subdivisions: u32) -> InterpolationConfig {
    InterpolationConfig {
        interpolation_type: InterpolationType::CatmullRom,
        subdivisions,
        tension: 0.5,
        closed: false,
    }
}

/// Input series by id (heap-free, fixed arrays).
fn series(id: usize, out: &mut [Point2D; 32]) -> usize {
    let n = match id {
        0 => 3,
        1 => 4,
        2 => 7,
        3 => 32,
        4 => 6, // equal x values
        _ => 6, // negative and large values
    };
    for (i, slot) in out.iter_mut().enumerate().take(n) {
        let f = i as f32;
        *slot = match id {
            0 => Point2D::new(f, [1.0, 5.0, 2.0][i]),
            1 => Point2D::new(f * 2.0, [0.0, 3.0, -1.0, 4.0][i]),
            2 => Point2D::new(f * 1.5, [2.0, 7.0, 1.0, 8.0, 2.0, 8.0, 1.0][i]),
            3 => Point2D::new(f, ((i * 7) % 23) as f32 + f * 0.5),
            4 => Point2D::new(3.0, [0.0, 2.0, 1.0, 5.0, 4.0, 3.0][i]),
            _ => Point2D::new(
                [-1000.0, -50.5, 0.25, 70.0, 12345.0, 250000.0][i],
                [-1.0e5, 3.0e4, -7.5, 1.0e6, -2.5e5, 0.125][i],
            ),
        };
    }
    n
}

const NAMES: [&str; 6] = ["n3", "n4", "n7", "line32", "equal_x", "neg_large"];
const SUBDIVS: [u32; 3] = [2, 8, 16];
const CASES: usize = NAMES.len() * SUBDIVS.len();

fn observe() -> [(usize, u64); CASES] {
    let mut out = [(0usize, 0u64); CASES];
    let mut buf = [Point2D::new(0.0, 0.0); 32];
    for (s, _) in NAMES.iter().enumerate() {
        let n = series(s, &mut buf);
        for (d, &sub) in SUBDIVS.iter().enumerate() {
            let pts = CurveInterpolator::interpolate(&buf[..n], &config(sub))
                .expect("interpolation fits");
            let mut h = FNV_OFFSET;
            for p in pts.iter() {
                fnv_u32(&mut h, p.x.to_bits());
                fnv_u32(&mut h, p.y.to_bits());
            }
            out[s * SUBDIVS.len() + d] = (pts.len(), h);
        }
    }
    out
}

/// Interpolation is plain f32 arithmetic, so all backends currently agree;
/// the table is kept per backend so a backend-specific rewrite can diverge.
/// Expected (point count, hash) per case, ordered series-major then subdivision.
#[cfg(feature = "floating-point")]
const EXPECTED: [(usize, u64); CASES] = [
    (5, 0x2b620337ccc6b0a6),
    (17, 0xf7a6e0eb43f4a61a),
    (33, 0x0baddefd14883e78),
    (7, 0x71095c2b2d1bc1dc),
    (25, 0x3214501054f15984),
    (49, 0xfb9889e8040b703d),
    (13, 0x51d3e8607a14a450),
    (49, 0xbab4785106db4250),
    (97, 0x7f86c5a40beb6f9c),
    (63, 0xc1cbc9682b8e7a2f),
    (249, 0x0f8b922f9e51bcd9),
    (497, 0xdc0f500bcd7c6515),
    (11, 0x10162b7076935336),
    (41, 0xf0d38b3b5fb9aecb),
    (81, 0x1611a53080bd303c),
    (11, 0x900ab1223f0e794d),
    (41, 0x374719ddda7dee02),
    (81, 0x08ed471909b67841),
];
#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
const EXPECTED: [(usize, u64); CASES] = [
    (5, 0x2b620337ccc6b0a6),
    (17, 0xf7a6e0eb43f4a61a),
    (33, 0x0baddefd14883e78),
    (7, 0x71095c2b2d1bc1dc),
    (25, 0x3214501054f15984),
    (49, 0xfb9889e8040b703d),
    (13, 0x51d3e8607a14a450),
    (49, 0xbab4785106db4250),
    (97, 0x7f86c5a40beb6f9c),
    (63, 0xc1cbc9682b8e7a2f),
    (249, 0x0f8b922f9e51bcd9),
    (497, 0xdc0f500bcd7c6515),
    (11, 0x10162b7076935336),
    (41, 0xf0d38b3b5fb9aecb),
    (81, 0x1611a53080bd303c),
    (11, 0x900ab1223f0e794d),
    (41, 0x374719ddda7dee02),
    (81, 0x08ed471909b67841),
];
#[cfg(all(
    not(any(feature = "floating-point", feature = "libm-math")),
    feature = "fixed-point"
))]
const EXPECTED: [(usize, u64); CASES] = [
    (5, 0x2b620337ccc6b0a6),
    (17, 0xf7a6e0eb43f4a61a),
    (33, 0x0baddefd14883e78),
    (7, 0x71095c2b2d1bc1dc),
    (25, 0x3214501054f15984),
    (49, 0xfb9889e8040b703d),
    (13, 0x51d3e8607a14a450),
    (49, 0xbab4785106db4250),
    (97, 0x7f86c5a40beb6f9c),
    (63, 0xc1cbc9682b8e7a2f),
    (249, 0x0f8b922f9e51bcd9),
    (497, 0xdc0f500bcd7c6515),
    (11, 0x10162b7076935336),
    (41, 0xf0d38b3b5fb9aecb),
    (81, 0x1611a53080bd303c),
    (11, 0x900ab1223f0e794d),
    (41, 0x374719ddda7dee02),
    (81, 0x08ed471909b67841),
];
#[cfg(all(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    )),
    feature = "cordic-math"
))]
const EXPECTED: [(usize, u64); CASES] = [
    (5, 0x2b620337ccc6b0a6),
    (17, 0xf7a6e0eb43f4a61a),
    (33, 0x0baddefd14883e78),
    (7, 0x71095c2b2d1bc1dc),
    (25, 0x3214501054f15984),
    (49, 0xfb9889e8040b703d),
    (13, 0x51d3e8607a14a450),
    (49, 0xbab4785106db4250),
    (97, 0x7f86c5a40beb6f9c),
    (63, 0xc1cbc9682b8e7a2f),
    (249, 0x0f8b922f9e51bcd9),
    (497, 0xdc0f500bcd7c6515),
    (11, 0x10162b7076935336),
    (41, 0xf0d38b3b5fb9aecb),
    (81, 0x1611a53080bd303c),
    (11, 0x900ab1223f0e794d),
    (41, 0x374719ddda7dee02),
    (81, 0x08ed471909b67841),
];
#[cfg(all(
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    )),
    feature = "integer-math"
))]
const EXPECTED: [(usize, u64); CASES] = [
    (5, 0x2b620337ccc6b0a6),
    (17, 0xf7a6e0eb43f4a61a),
    (33, 0x0baddefd14883e78),
    (7, 0x71095c2b2d1bc1dc),
    (25, 0x3214501054f15984),
    (49, 0xfb9889e8040b703d),
    (13, 0x51d3e8607a14a450),
    (49, 0xbab4785106db4250),
    (97, 0x7f86c5a40beb6f9c),
    (63, 0xc1cbc9682b8e7a2f),
    (249, 0x0f8b922f9e51bcd9),
    (497, 0xdc0f500bcd7c6515),
    (11, 0x10162b7076935336),
    (41, 0xf0d38b3b5fb9aecb),
    (81, 0x1611a53080bd303c),
    (11, 0x900ab1223f0e794d),
    (41, 0x374719ddda7dee02),
    (81, 0x08ed471909b67841),
];

#[test]
fn catmull_rom_points_match_baseline() {
    let got = observe();
    if got != EXPECTED {
        use std::fmt::Write;
        let mut msg = String::new();
        for (s, name) in NAMES.iter().enumerate() {
            for (d, sub) in SUBDIVS.iter().enumerate() {
                let (n, h) = got[s * SUBDIVS.len() + d];
                let _ = writeln!(msg, "    ({n}, 0x{h:016x}), // {name} sub={sub}");
            }
        }
        panic!("observed table:\n{msg}");
    }
}

#[test]
fn catmull_rom_overflow_is_memory_full() {
    // 32 points, 32 subdivisions: 31 * 32 + 1 = 993 > MAX_INTERPOLATED_POINTS (512).
    const _: () = assert!(31 * 32 + 1 > MAX_INTERPOLATED_POINTS);
    let mut buf = [Point2D::new(0.0, 0.0); 32];
    let n = series(3, &mut buf);
    assert_eq!(
        CurveInterpolator::interpolate(&buf[..n], &config(32)).err(),
        Some(ChartError::MemoryFull)
    );
}
