//! `downsample_into` / `downsample_iter` equal `downsample`.
#![cfg(feature = "std")]
//!
//! Covers: equality with `downsample` for factors 1, 2 and 3, a factor larger
//! than the buffer length, the order after the ring wraps, and the factor-0
//! behaviour ("no downsampling", unchanged from `downsample`).

use embedded_charts::data::{Point2D, RingBuffer};
use std::vec::Vec;

fn filled(n: usize) -> RingBuffer<Point2D, 8> {
    let mut b = RingBuffer::<Point2D, 8>::new();
    for i in 0..n {
        b.push(Point2D::new(i as f32, (i * 10) as f32)).unwrap();
    }
    b
}

fn check(b: &RingBuffer<Point2D, 8>, factor: usize) {
    let want: Vec<Point2D> = b.downsample(factor).iter().copied().collect();
    let mut out = heapless::Vec::<Point2D, 8>::new();
    // stale content must be cleared
    let _ = out.push(Point2D::new(-1.0, -1.0));
    b.downsample_into(factor, &mut out);
    assert_eq!(out.iter().copied().collect::<Vec<_>>(), want);
    assert_eq!(b.downsample_iter(factor).collect::<Vec<_>>(), want);
}

#[test]
fn factors_match() {
    let b = filled(7);
    for f in [1, 2, 3] {
        check(&b, f);
    }
    assert_eq!(b.downsample(2).len(), 4);
}

#[test]
fn factor_larger_than_len() {
    let b = filled(5);
    check(&b, 100);
    assert_eq!(b.downsample(100).len(), 1);
}

#[test]
fn order_after_wrap() {
    // 11 pushes into 8 slots: storage order differs from chronological
    let b = filled(11);
    for f in [1, 2, 3] {
        check(&b, f);
    }
    let first = b.downsample(1)[0];
    assert_eq!(first, *b.iter().next().unwrap());
}

#[test]
fn empty_and_factor_zero() {
    let b = filled(0);
    assert!(b.downsample(0).is_empty());
    let mut out = heapless::Vec::<Point2D, 8>::new();
    b.downsample_into(0, &mut out);
    assert!(out.is_empty());
}

#[test]
fn factor_zero_keeps_all_points_when_non_empty() {
    // Main's factor-0 semantics ("no downsampling") hold for the new forms too.
    let b = filled(3);
    assert_eq!(b.downsample(0).len(), 3);
    let mut out = heapless::Vec::<Point2D, 8>::new();
    b.downsample_into(0, &mut out);
    assert_eq!(
        out.iter().copied().collect::<Vec<_>>(),
        b.downsample(0).iter().copied().collect::<Vec<_>>()
    );
    assert_eq!(b.downsample_iter(0).count(), 3);
}
