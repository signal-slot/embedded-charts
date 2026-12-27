//! A zero limit of `RingBuffer::bounds` is `+0.0`, whichever zeros the buffer
//! holds and in whatever order they arrived.
//!
//! `f32::min` and `f32::max` leave the sign of a zero result unspecified, and
//! it differs between targets. Nothing here depends on the math backend.

use core::hint::black_box;
use embedded_charts::data::{Point2D, PointRingBuffer};

const VALUES: [f32; 5] = [-0.0, 0.0, -1.0, 1.0, f32::NAN];

/// The bits of min_x, max_x, min_y and max_y.
fn bits<const N: usize>(buffer: &PointRingBuffer<N>) -> [u32; 4] {
    let b = buffer.bounds().unwrap();
    [b.min_x, b.max_x, b.min_y, b.max_y].map(f32::to_bits)
}

/// What the bounds must be, from a look at every stored point. A coordinate
/// that no stored point has a number in is left out.
fn rescan<const N: usize>(buffer: &PointRingBuffer<N>) -> [Option<u32>; 4] {
    let limit = |y: bool, max: bool| {
        buffer
            .iter()
            .map(|p| if y { p.y } else { p.x })
            .filter(|v| !v.is_nan())
            .reduce(|a, b| if (b > a) == max { b } else { a })
            .map(|v| if v == 0.0 { 0.0f32 } else { v }.to_bits())
    };
    [
        limit(false, false),
        limit(false, true),
        limit(true, false),
        limit(true, true),
    ]
}

fn check<const N: usize>(buffer: &PointRingBuffer<N>, step: usize) {
    if buffer.is_empty() {
        assert!(buffer.bounds().is_none());
        return;
    }
    for (got, want) in bits(buffer).into_iter().zip(rescan(buffer)) {
        match want {
            Some(want) => assert_eq!(got, want, "step {step}"),
            None => assert!(f32::from_bits(got).is_nan(), "step {step}"),
        }
    }
}

#[test]
fn a_zero_limit_is_plus_zero() {
    for values in [[0.0, -0.0], [-0.0, 0.0], [-0.0, -0.0], [0.0, 0.0]] {
        let mut buffer: PointRingBuffer<2> = PointRingBuffer::new();
        for v in values {
            let v = black_box(v);
            buffer.push_point(Point2D::new(v, v)).unwrap();
            assert_eq!(bits(&buffer), [0; 4], "{values:?}");
        }
    }
}

#[test]
fn other_limits_keep_their_values() {
    let mut buffer: PointRingBuffer<4> = PointRingBuffer::new();
    for v in [f32::NAN, -0.0, -1.0] {
        buffer.push_point(Point2D::new(v, -v)).unwrap();
    }
    assert_eq!(bits(&buffer), [-1.0f32, 0.0, 0.0, 1.0].map(f32::to_bits));
}

/// Pushes into a full buffer and pops, so that limits are extended, rescanned
/// in full and kept from the newer points.
fn run<const N: usize>() {
    let mut buffer: PointRingBuffer<N> = PointRingBuffer::new();
    let mut state = 1u32;
    let mut next = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) as usize
    };
    for step in 0..20_000 {
        if next() % 8 == 0 {
            buffer.pop();
        } else {
            // Mostly zeros, so that they are often the limits.
            let mut value = || VALUES[(next() % 8).saturating_sub(3)];
            let point = Point2D::new(black_box(value()), black_box(value()));
            buffer.push_point(point).unwrap();
        }
        check(&buffer, step);
    }
}

#[test]
fn kept_limits_equal_a_full_rescan() {
    run::<1>();
    run::<2>();
    run::<3>();
    run::<8>();
    run::<17>();
}

/// `push` does not extend the bounds, but the rescan after a removal takes its
/// values in.
#[test]
fn a_rescan_that_takes_in_pushed_values() {
    let mut buffer: PointRingBuffer<3> = PointRingBuffer::new();
    buffer.push_point(Point2D::new(-1.0, -1.0)).unwrap();
    buffer.push(Point2D::new(-0.0, -0.0)).unwrap();
    buffer.push(Point2D::new(-0.0, -0.0)).unwrap();
    buffer.pop().unwrap();
    assert_eq!(bits(&buffer), [0; 4]);
}
