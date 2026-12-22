//! `FloatBounds::nice_bounds` rounds both ends outwards to multiples of a nice
//! step (1, 2 or 5 times a power of ten, about 5 intervals).
//!
//! The result is plain `f32` arithmetic, so every test runs for every math
//! backend and without one.

use embedded_charts::data::bounds::{DataBounds, FloatBounds};

fn x_axis(min: f32, max: f32) -> FloatBounds {
    DataBounds {
        min_x: min,
        max_x: max,
        min_y: min,
        max_y: max,
    }
}

/// `nice_bounds` of `min..max`, checked to be the same on both axes.
fn nice(min: f32, max: f32) -> (f32, f32) {
    let n = x_axis(min, max).nice_bounds();
    assert_eq!(n.min_x.to_bits(), n.min_y.to_bits());
    assert_eq!(n.max_x.to_bits(), n.max_y.to_bits());
    (n.min_x, n.max_x)
}

/// Stated tolerance: an end is within 1/100 of a step of a multiple of the
/// step, or within 4 ulp of it where `f32` is coarser than that.
fn assert_nice(min: f32, max: f32, step: f32, want: (f32, f32)) {
    let (lo, hi) = nice(min, max);
    assert!(
        lo <= min && hi >= max,
        "{min}..{max} -> {lo}..{hi} lost data"
    );
    for (got, want) in [(lo, want.0), (hi, want.1)] {
        let tol = (step * 0.01).max(want.abs() * 4.0 * f32::EPSILON);
        assert!(
            (got - want).abs() <= tol,
            "{min}..{max} -> {lo}..{hi}, want end {want}",
        );
        let k = got / step;
        assert!(
            (k - k.round()).abs() <= 0.01_f32.max(k.abs() * 4.0 * f32::EPSILON),
            "{got} is not a multiple of {step}"
        );
    }
}

#[test]
fn ends_are_multiples_of_the_step() {
    assert_nice(13.0, 20.0, 1.0, (13.0, 20.0));
    assert_nice(13.2, 19.7, 1.0, (13.0, 20.0));
    assert_nice(0.0, 97.0, 20.0, (0.0, 100.0));
    assert_nice(-3.0, 7.0, 2.0, (-4.0, 8.0));
    assert_nice(0.013, 0.02, 0.001, (0.013, 0.02));
    assert_nice(0.0132, 0.0197, 0.001, (0.013, 0.02));
    assert_nice(1e6, 1.7e6, 1e5, (1e6, 1.7e6));
    assert_nice(1.02e6, 1.69e6, 1e5, (1e6, 1.7e6));
    assert_nice(1.3, 8.6, 1.0, (1.0, 9.0));
    assert_nice(2.3, 17.8, 5.0, (0.0, 20.0));
    assert_nice(-5.0, 5.0, 2.0, (-6.0, 6.0));
    assert_nice(-97.0, -13.0, 20.0, (-100.0, 0.0));
    assert_nice(1.2e-10, 1.9e-10, 1e-11, (1.2e-10, 1.9e-10));
    assert_nice(3e30, 9.5e30, 1e30, (3e30, 1e31));
}

#[test]
fn round_ranges_do_not_grow() {
    for max in [1.0, 2.0, 5.0, 10.0, 100.0, 1000.0, 1e6, 0.1, 0.001] {
        assert_eq!(nice(0.0, max), (0.0, max));
        assert_eq!(nice(-max, 0.0), (-max, 0.0));
    }
    for max in [1.0, 2.0, 10.0, 100.0] {
        assert_eq!(nice(-max, max), (-max, max));
    }
}

#[test]
fn float_error_on_a_step_does_not_add_a_step() {
    // 0.1 added up: a few ulp off the step, on either side.
    let sum = |n: usize| (0..n).fold(0.0_f32, |a, _| a + 0.1);
    for n in [3, 6, 7, 8, 10] {
        let max = sum(n);
        let (lo, hi) = nice(0.0, max);
        assert_eq!(lo, 0.0);
        assert!(hi >= max && hi - max < 1e-6, "0..{max} -> {lo}..{hi}");
    }
    let above = f32::from_bits(10.0_f32.to_bits() + 1);
    assert_eq!(nice(0.0, above), (0.0, above));
    let below = -f32::from_bits(1);
    assert_eq!(nice(below, 10.0), (below, 10.0));
}

#[test]
fn every_finite_range_keeps_its_data() {
    let mut values = vec![0.0_f32, f32::MIN_POSITIVE, f32::from_bits(1), f32::MAX];
    for exp in -44..=38 {
        for m in [1.0_f32, 1.0000001, 1.3, 2.5, 3.3, 7.7, 9.999999] {
            let v = m * 10.0_f32.powi(exp);
            if v.is_finite() {
                values.push(v);
            }
        }
    }
    values.extend(values.clone().iter().map(|v| -v));
    values.sort_by(f32::total_cmp);

    for (i, &min) in values.iter().enumerate() {
        // Near neighbours (narrow ranges far from zero) and far ones.
        let near = (1..8).map(|d| i + d);
        let far = (8..values.len()).step_by(37).map(|d| i + d);
        for &max in near.chain(far).filter_map(|j| values.get(j)) {
            let (lo, hi) = nice(min, max);
            assert!(lo.is_finite() && hi.is_finite(), "{min:e}..{max:e}");
            assert!(lo <= min && hi >= max, "{min:e}..{max:e} -> {lo:e}..{hi:e}");
            // Each end moves by less than one step (at most a third of the range),
            // plus `f32` rounding.
            if (max - min).is_finite() {
                let width = max as f64 - min as f64;
                let grown = hi as f64 - lo as f64;
                let ulp = (min.abs().max(max.abs()) as f64) * f32::EPSILON as f64;
                assert!(
                    grown <= width * 1.7 + 4.0 * ulp,
                    "{min:e}..{max:e} -> {lo:e}..{hi:e}"
                );
            }
        }
        // Narrowest possible range: one ulp.
        let max = f32::from_bits(min.to_bits().wrapping_add(1));
        if min > 0.0 && max.is_finite() {
            let (lo, hi) = nice(min, max);
            assert!(lo <= min && hi >= max, "{min:e}..{max:e} -> {lo:e}..{hi:e}");
        }
    }
}

fn assert_unchanged(min: f32, max: f32) {
    let (lo, hi) = nice(min, max);
    assert_eq!(
        (lo.to_bits(), hi.to_bits()),
        (min.to_bits(), max.to_bits()),
        "{min}..{max} -> {lo}..{hi}"
    );
}

#[test]
fn zero_size_and_inverted_axes_are_unchanged() {
    for v in [0.0, 7.0, -3.3, 1e30, f32::MAX, f32::MIN] {
        assert_unchanged(v, v);
    }
    assert_unchanged(9.7, 1.3);
}

#[test]
fn non_finite_axes_are_unchanged() {
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for v in odd {
        assert_unchanged(v, 7.3);
        assert_unchanged(-1.3, v);
        for w in odd {
            assert_unchanged(v, w);
        }
    }
}

#[test]
fn overflowing_axes_are_unchanged() {
    // The range itself overflows.
    assert_unchanged(f32::MIN, f32::MAX);
    assert_unchanged(-3e38, 3e38);
    // The range is finite but the rounded end is not.
    assert_unchanged(0.0, f32::MAX);
    assert_unchanged(f32::MIN, 0.0);
}

#[test]
fn each_axis_is_rounded_on_its_own() {
    let b = DataBounds {
        min_x: f32::NAN,
        max_x: 1.0,
        min_y: 0.0,
        max_y: 97.0,
    };
    let n = b.nice_bounds();
    assert!(n.min_x.is_nan());
    assert_eq!((n.max_x, n.min_y, n.max_y), (1.0, 0.0, 100.0));
}
