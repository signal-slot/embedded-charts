//! A linear axis has at least two ticks, also when the first choice of the tick
//! step is so wide that only one multiple of it lies on the axis.

#![cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]

use embedded_charts::axes::{traits::AxisValue, LinearTickGenerator, TickGenerator};

/// Value and label of every tick.
fn ticks<T: AxisValue>(count: usize, min: T, max: T) -> Vec<(T, String)> {
    LinearTickGenerator::new(count)
        .generate_ticks(min, max, 32)
        .iter()
        .map(|tick| (tick.value, tick.label.as_deref().unwrap_or("").to_owned()))
        .collect()
}

fn values<T: AxisValue>(count: usize, min: T, max: T) -> Vec<T> {
    ticks(count, min, max).into_iter().map(|t| t.0).collect()
}

#[test]
fn a_step_wider_than_the_axis_gives_way_to_a_finer_one() {
    assert_eq!(values(5, -45.0f32, 45.0), [-40.0, -20.0, 0.0, 20.0, 40.0]);
    assert_eq!(values(5, 15.5f32, 24.5), [16.0, 18.0, 20.0, 22.0, 24.0]);
    assert_eq!(values(5, -4.5f32, 4.5), [-4.0, -2.0, 0.0, 2.0, 4.0]);
    assert_eq!(values(5, -45, 45), [-40, -20, 0, 20, 40]);
    // 100 lies outside the axis and 50 fits once
    assert_eq!(values(2, 10.0f32, 70.0), [20.0, 40.0, 60.0]);

    for (min, max) in [(-45.0f32, 45.0), (15.5, 24.5), (-4.5, 4.5)] {
        let ticks = ticks(5, min, max);
        assert!(ticks.len() >= 2, "{min}..{max}: {ticks:?}");
        assert!(
            ticks.windows(2).all(|pair| pair[0].1 != pair[1].1),
            "{min}..{max}: {ticks:?}"
        );
    }
}

/// `f32` has only every eighth whole number here, so the values are not exact.
#[test]
fn a_large_i32_axis_has_two_ticks() {
    let (min, max) = (72_198_104, 72_198_204);
    let ticks = ticks(3, min, max);
    assert!(ticks.len() >= 2, "{ticks:?}");
    assert!(ticks.iter().all(|t| (min..=max).contains(&t.0)));
    assert!(ticks.windows(2).all(|pair| pair[0].1 != pair[1].1));
}

/// Passes without the finer step too: these axes must not change.
#[test]
fn axes_with_two_or_more_ticks_keep_them() {
    assert_eq!(values(5, -50.0f32, 50.0), [-50.0, 0.0, 50.0]);
    assert_eq!(values(5, -60.0f32, 60.0), [-50.0, 0.0, 50.0]);
    assert_eq!(values(5, 0.0f32, 90.0), [0.0, 50.0]);
    assert_eq!(values(5, -40.0f32, 40.0), [-40.0, -20.0, 0.0, 20.0, 40.0]);
    assert_eq!(values(5, 0.0f32, 100.0), [0.0, 50.0, 100.0]);
    assert_eq!(values(5, 0.0f32, 1.0), [0.0, 0.5, 1.0]);
    assert_eq!(values(5, 0.0f32, 0.39), [0.0, 0.1, 0.2, 0.3]);
    assert_eq!(values(5, 0, 10), [0, 5, 10]);
    assert_eq!(values(5, -45_000, 55_000), [0, 50_000]);
}

/// Passes without the finer step too: there is no second tick to find, and an
/// `i32` step below 1 must not put ticks at both ends of a reversed axis.
#[test]
fn axes_without_a_width_stay() {
    assert_eq!(values(5, 45.0f32, 45.0), [45.0]);
    assert_eq!(values(5, 45, 45), [45]);
    assert!(values(5, 10.0f32, 0.0).is_empty());
    assert!(values(5, 10, 0).is_empty());
}
