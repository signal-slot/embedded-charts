//! Guards `Point2D::distance_to` under every math backend.
//!
//! What `distance_to` returns depends on the backend that wins the precedence
//! chain (floating-point > libm-math > fixed-point > cordic-math > integer-math):
//!
//! - `floating-point`: Euclidean distance through micromath's `sqrt`, which is a
//!   bit-level approximation and measurably off: 2.5% at 3-4-5 (5.125), 2.2% at
//!   5-12-13 (13.28125) and 6.1% on the unit diagonal (sqrt(2) reads 1.5), with
//!   sqrt(0) returning 8.1e-20 rather than 0. The tolerance is therefore
//!   relative and 7%, yet still far from the 40% by which the Manhattan
//!   distance misses the 3-4-5 triangle.
//! - `libm-math`: Euclidean distance through `libm::sqrtf`, which is exact to
//!   `f32` rounding. Returning the Manhattan distance here is the regression
//!   this file exists to catch.
//! - `fixed-point`, `cordic-math`, `integer-math` (and no backend at all): no
//!   square root is taken; the result is the documented "simple approximation
//!   without sqrt", the Manhattan distance. It is exact on axis-aligned
//!   segments and otherwise lies between the Euclidean distance and sqrt(2)
//!   times it.
//!
//! Each expectation is expressed with `cfg` so the file compiles and passes
//! under every single backend and under `--all-features`. Public API only; no
//! allocation.

use embedded_charts::data::Point2D;

/// Expectations of the backends whose `distance_to` takes a real square root.
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
mod expect {
    /// Relative tolerance of the square root in use.
    #[cfg(feature = "floating-point")]
    const RELATIVE_TOLERANCE: f32 = 0.07; // micromath's approximate sqrt
    #[cfg(not(feature = "floating-point"))]
    const RELATIVE_TOLERANCE: f32 = 1e-6; // libm's correctly rounded sqrtf

    /// How far from 0 the distance of a point to itself may be: micromath's
    /// `sqrt(0)` is 8.1e-20, not 0.
    #[cfg(feature = "floating-point")]
    pub const ZERO_TOLERANCE: f32 = 1e-6;
    #[cfg(not(feature = "floating-point"))]
    pub const ZERO_TOLERANCE: f32 = 0.0;

    /// Assert `actual` is the Euclidean distance `euclidean`, within the
    /// tolerance of the square root in use.
    pub fn assert_distance(actual: f32, euclidean: f32) {
        let tolerance = euclidean * RELATIVE_TOLERANCE;
        let error = (actual - euclidean).abs();
        assert!(
            error <= tolerance,
            "distance {actual} is not the Euclidean distance {euclidean} \
             (tolerance {tolerance})"
        );
    }
}

/// Expectations of the backends that document an approximation without a square
/// root, i.e. the Manhattan distance.
#[cfg(not(any(feature = "floating-point", feature = "libm-math")))]
mod expect {
    /// Slack for the `f32` arithmetic around the bounds.
    const EPSILON: f32 = 1e-4;

    /// How far from 0 the distance of a point to itself may be.
    pub const ZERO_TOLERANCE: f32 = 0.0;

    /// Assert `actual` is within the range a sqrt-free approximation can reach:
    /// between the Euclidean distance and sqrt(2) times it. The Manhattan
    /// distance is the upper end of that range, so it is not rejected here --
    /// this backend does not promise a square root.
    pub fn assert_distance(actual: f32, euclidean: f32) {
        let upper = euclidean * core::f32::consts::SQRT_2;
        assert!(
            actual >= euclidean - EPSILON && actual <= upper + EPSILON,
            "distance {actual} is outside [{euclidean}, {upper}], \
             the range of the sqrt-free approximation"
        );
    }
}

fn distance(from: (f32, f32), to: (f32, f32)) -> f32 {
    Point2D::new(from.0, from.1).distance_to(&Point2D::new(to.0, to.1))
}

#[test]
fn three_four_five_triangle() {
    expect::assert_distance(distance((0.0, 0.0), (3.0, 4.0)), 5.0);
}

#[test]
fn off_origin_segment_with_negative_deltas() {
    // dx = -5, dy = 12: a segment that neither starts at the origin nor points
    // into the first quadrant.
    expect::assert_distance(distance((3.0, -2.0), (-2.0, 10.0)), 13.0);
}

#[test]
fn diagonal_segment() {
    // The unit diagonal is where the Manhattan distance is furthest from the
    // Euclidean one (2 against sqrt(2)).
    expect::assert_distance(distance((1.0, 1.0), (2.0, 2.0)), core::f32::consts::SQRT_2);
}

#[test]
fn distance_is_symmetric() {
    let a = Point2D::new(-1.5, 2.0);
    let b = Point2D::new(4.5, -6.0);
    assert_eq!(a.distance_to(&b), b.distance_to(&a));
    expect::assert_distance(a.distance_to(&b), 10.0);
}

#[test]
fn axis_aligned_segments() {
    // Axis-aligned segments have the same Euclidean and Manhattan length, so
    // every backend agrees on them up to its square root's tolerance.
    expect::assert_distance(distance((2.0, 7.0), (10.0, 7.0)), 8.0);
    expect::assert_distance(distance((2.0, 7.0), (2.0, -1.0)), 8.0);
}

#[test]
fn zero_distance() {
    let p = Point2D::new(3.0, 4.0);
    for d in [p.distance_to(&p), distance((0.0, 0.0), (0.0, 0.0))] {
        assert!(
            (0.0..=expect::ZERO_TOLERANCE).contains(&d),
            "distance of a point to itself is {d}, not 0"
        );
    }
}

/// The regression this file guards: with a real square root available, the
/// result must not be the Manhattan distance (7 for the 3-4-5 triangle).
#[cfg(any(feature = "floating-point", feature = "libm-math"))]
#[test]
fn not_the_manhattan_distance() {
    let d = distance((0.0, 0.0), (3.0, 4.0));
    assert!(d < 6.0, "distance {d} looks like the Manhattan distance 7");
}

/// libm's square root is correctly rounded, so it is exact on perfect squares.
#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
#[test]
fn libm_is_exact_on_perfect_squares() {
    assert_eq!(distance((0.0, 0.0), (3.0, 4.0)), 5.0);
    assert_eq!(distance((3.0, -2.0), (-2.0, 10.0)), 13.0);
}
