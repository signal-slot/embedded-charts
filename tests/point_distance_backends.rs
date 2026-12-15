//! Guards `Point2D::distance_to` under every math backend.
//!
//! `distance_to` takes a square root only when a floating-point backend is
//! active (precedence: floating-point > libm-math > fixed-point > cordic-math >
//! integer-math):
//!
//! - `libm-math` (when it wins): `libm::sqrtf`, exact to f32 rounding, so the
//!   tolerance is tight. This catches a regression to the Manhattan distance.
//! - `floating-point` (micromath): micromath's `sqrt` is a fast approximation
//!   (about 2.5% off at 3-4-5), so the tolerance is relative and looser.
//! - `fixed-point`, `cordic-math`, `integer-math` or no backend: the documented
//!   fallback is an approximation without a square root (`|dx| + |dy|`). Only
//!   the bounds Euclidean <= result <= Manhattan are asserted, so the file
//!   passes now and still passes if a real square root is added later.
//!
//! Public API only; no allocation.

use embedded_charts::data::Point2D;

fn abs(v: f32) -> f32 {
    if v < 0.0 {
        -v
    } else {
        v
    }
}

/// Check `a.distance_to(b)` (and the reverse) against the exact Euclidean
/// distance, with the tolerance of the active backend.
fn check(a: Point2D, b: Point2D, euclid: f32) {
    let manhattan = abs(a.x - b.x) + abs(a.y - b.y);
    for (p, q) in [(a, b), (b, a)] {
        let d = p.distance_to(&q);
        assert!(d.is_finite(), "{p:?} -> {q:?}: not finite ({d})");
        #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
        assert!(
            abs(d - euclid) <= 1e-5 * euclid.max(1.0),
            "libm-math: {p:?} -> {q:?} = {d}, expected {euclid} (manhattan {manhattan})"
        );
        #[cfg(feature = "floating-point")]
        assert!(
            abs(d - euclid) <= 0.05 * euclid.max(1.0),
            "floating-point: {p:?} -> {q:?} = {d}, expected {euclid} within 5% (manhattan {manhattan})"
        );
        #[cfg(not(any(feature = "floating-point", feature = "libm-math")))]
        assert!(
            d >= euclid - 1e-4 && d <= manhattan + 1e-4,
            "no-sqrt backend: {p:?} -> {q:?} = {d}, expected within [{euclid}, {manhattan}]"
        );
    }
}

#[test]
fn three_four_five() {
    check(Point2D::new(0.0, 0.0), Point2D::new(3.0, 4.0), 5.0);
}

#[test]
fn non_axis_aligned_offset_points() {
    // dx = 8, dy = 15 -> 17; neither point at the origin, mixed signs.
    check(Point2D::new(-2.0, 1.0), Point2D::new(6.0, 16.0), 17.0);
    // Fractional coordinates: dx = 1.5, dy = 2 -> 2.5.
    check(Point2D::new(0.5, -1.5), Point2D::new(2.0, 0.5), 2.5);
}

#[test]
fn zero_distance() {
    for p in [
        Point2D::new(0.0, 0.0),
        Point2D::new(3.0, 4.0),
        Point2D::new(-7.25, 12.5),
    ] {
        let d = p.distance_to(&p);
        assert!(abs(d) <= 1e-6, "{p:?} -> itself = {d}, expected 0");
    }
}

/// Under libm-math the result must be the Euclidean distance, never the
/// Manhattan distance (7 for 3-4-5) that the no-sqrt fallback returns.
#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
#[test]
fn libm_math_is_not_manhattan() {
    let d = Point2D::new(0.0, 0.0).distance_to(&Point2D::new(3.0, 4.0));
    assert!(
        abs(d - 7.0) > 1.0,
        "libm-math returned Manhattan distance {d}"
    );
    assert!(abs(d - 5.0) <= 1e-5, "libm-math: expected 5, got {d}");
}
