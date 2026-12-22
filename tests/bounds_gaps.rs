//! Gaps in the tests of `FloatBounds::nice_bounds` and `with_padding`, found
//! by mutation testing.
//!
//! Everything here is plain `f32` arithmetic, so it runs for every math backend
//! and without one.

use embedded_charts::data::bounds::{DataBounds, FloatBounds};

fn literal(min: f32, max: f32) -> FloatBounds {
    DataBounds {
        min_x: min,
        max_x: max,
        min_y: min,
        max_y: max,
    }
}

/// `nice_bounds` of `min..max`, checked to be the same on both axes.
fn nice(min: f32, max: f32) -> (f32, f32) {
    let n = literal(min, max).nice_bounds();
    assert_eq!((n.min_x, n.max_x), (n.min_y, n.max_y));
    (n.min_x, n.max_x)
}

fn close(got: (f32, f32), want: (f32, f32)) {
    let tol = (want.1 - want.0).abs() * 1e-5;
    assert!(
        (got.0 - want.0).abs() <= tol && (got.1 - want.1).abs() <= tol,
        "{got:?} != {want:?}"
    );
}

#[test]
fn step_below_one_uses_2_and_5() {
    close(nice(0.013, 0.213), (0.0, 0.25));
    close(nice(-0.213, -0.013), (-0.25, 0.0));
}

#[test]
fn mantissa_of_exactly_3_takes_step_5() {
    assert_eq!(nice(0.5, 15.5), (0.0, 20.0));
}

#[test]
fn mantissa_of_exactly_7_takes_step_10() {
    assert_eq!(nice(6.0, 41.0), (0.0, 50.0));
}

#[test]
fn end_half_a_hundredth_off_a_step_is_not_snapped() {
    assert_eq!(nice(0.0, 100.05), (0.0, 120.0));
    assert_eq!(nice(-100.05, 0.0), (-120.0, 0.0));
}

#[test]
fn tolerance_grows_with_the_step_count() {
    let max = 1005.00025_f32;
    assert!(max > 1005.0);
    assert_eq!(nice(1000.0, max), (1000.0, max));
}

#[test]
fn far_offset_range_on_steps_stays() {
    assert_eq!(nice(-16384.2, -16383.699), (-16384.2, -16383.699));
}

#[test]
fn reversed_literal_is_padded_to_its_centre() {
    let p = literal(10.0, 2.0).with_padding(10.0);
    assert_eq!((p.min_x, p.max_x, p.min_y, p.max_y), (6.0, 6.0, 6.0, 6.0));
}

#[test]
fn small_float_error_near_zero_steps_is_snapped() {
    let max = 5.000005_f32;
    assert!(max > 5.0);
    assert_eq!(nice(0.0, max), (0.0, max));
}

#[test]
fn tolerance_is_capped_at_a_hundredth_of_a_step() {
    // As an `f32` this is exactly 100005.03125.
    assert_eq!(nice(100000.0, 100_005.03), (100000.0, 100006.0));
}
