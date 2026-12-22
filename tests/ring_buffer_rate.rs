//! `PointRingBuffer::rate_of_change`: close, equal, infinite and NaN `x` values.

use embedded_charts::data::ring_buffer::{PointRingBuffer, RingBuffer};
use embedded_charts::data::Point2D;

fn rate<const N: usize>(points: &[(f32, f32)]) -> Option<f32> {
    let mut ring: PointRingBuffer<N> = RingBuffer::new();
    for &(x, y) in points {
        ring.push_point(Point2D::new(x, y)).unwrap();
    }
    ring.rate_of_change()
}

#[test]
fn empty_buffer_has_no_rate() {
    assert_eq!(rate::<4>(&[]), None);
}

#[test]
fn single_point_has_no_rate() {
    for x in [
        0.0,
        1.0,
        f32::MAX,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ] {
        assert_eq!(rate::<4>(&[(x, 0.0)]), None, "x = {x}");
        assert_eq!(rate::<1>(&[(x, 0.0)]), None, "capacity 1, x = {x}");
    }
    // Capacity 1 after an overwrite still holds one point.
    assert_eq!(rate::<1>(&[(0.0, 0.0), (1.0, 1.0)]), None);
}

#[test]
fn equal_x_has_no_rate() {
    for x in [0.0, 2.0, 1e-9, 1e20, f32::MAX] {
        assert_eq!(rate::<2>(&[(x, 0.0), (x, 5.0)]), None, "x = {x}");
    }
    assert_eq!(rate::<2>(&[(0.0, 0.0), (-0.0, 5.0)]), None);
}

#[test]
fn close_x_values_have_a_rate() {
    assert_eq!(rate::<2>(&[(0.0, 0.0), (1e-8, 1.0)]), Some(1.0 / 1e-8));
    assert_eq!(
        rate::<2>(&[(1e-9, 1.0), (2e-9, 3.0)]),
        Some(2.0 / (2e-9 - 1e-9))
    );
    // Newest x below the oldest one.
    assert_eq!(rate::<2>(&[(1e-8, 0.0), (0.0, 1.0)]), Some(-1.0 / 1e-8));
}

#[test]
fn large_x_values_one_step_apart_have_a_rate() {
    let x = 1e20_f32;
    let next = f32::from_bits(x.to_bits() + 1);
    assert_eq!(rate::<2>(&[(x, 0.0), (next, 1.0)]), Some(1.0 / (next - x)));
}

#[test]
fn wrapped_buffer_uses_the_stored_ends() {
    // Holds (2e-9, 4), (3e-9, 9), (4e-9, 16).
    let points = [
        (0.0, 0.0),
        (1e-9, 1.0),
        (2e-9, 4.0),
        (3e-9, 9.0),
        (4e-9, 16.0),
    ];
    assert_eq!(rate::<3>(&points), Some(12.0 / (4e-9 - 2e-9)));
    // The dropped point has the same x as the newest one.
    assert_eq!(rate::<2>(&[(5.0, 0.0), (3.0, 1.0), (5.0, 7.0)]), Some(3.0));
}

#[test]
fn infinite_x_has_no_rate() {
    let inf = f32::INFINITY;
    for (old, new) in [
        (inf, inf),
        (-inf, -inf),
        (-inf, inf),
        (inf, -inf),
        (0.0, inf),
        (inf, 0.0),
    ] {
        assert_eq!(rate::<2>(&[(old, 0.0), (new, 1.0)]), None, "{old} {new}");
    }
}

#[test]
fn x_difference_beyond_f32_has_no_rate() {
    assert_eq!(rate::<2>(&[(-f32::MAX, 0.0), (f32::MAX, 1.0)]), None);
}

#[test]
fn nan_x_has_no_rate() {
    for points in [
        [(f32::NAN, 0.0), (1.0, 1.0)],
        [(1.0, 0.0), (f32::NAN, 1.0)],
        [(f32::NAN, 0.0), (f32::NAN, 1.0)],
    ] {
        assert_eq!(rate::<2>(&points), None, "{points:?}");
    }
}

#[test]
fn slope_too_steep_for_f32_has_no_rate() {
    let tiny = f32::from_bits(1);
    assert_eq!(rate::<2>(&[(0.0, 0.0), (tiny, 1.0)]), None);
    assert_eq!(rate::<2>(&[(0.0, 0.0), (tiny, -1.0)]), None);
}
