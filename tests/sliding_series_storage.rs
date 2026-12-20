//! Behaviour of `SlidingWindowSeries` storage (push order, wrap-around,
//! `get`, both iterators, clear, zero capacity). Guards the storage change
//! from `[Option<T>; N]` to a `heapless::Vec<T, N>` plus a head index.
#![cfg(feature = "animations")]

use embedded_charts::data::series::SlidingWindowSeries;
use embedded_charts::data::{DataSeries, Point2D};

fn p(v: f32) -> Point2D {
    Point2D::new(v, -v)
}

fn xs<const N: usize>(w: &SlidingWindowSeries<Point2D, N>) -> std::vec::Vec<f32> {
    let chrono: std::vec::Vec<f32> = w.iter_chronological().map(|q| q.x).collect();
    // The inherent iter, the trait iter and get() all agree with it.
    let inherent: std::vec::Vec<f32> = w.iter().map(|q| q.x).collect();
    let via_trait: std::vec::Vec<f32> = DataSeries::iter(w).map(|q| q.x).collect();
    let via_get: std::vec::Vec<f32> = (0..DataSeries::len(w))
        .map(|i| DataSeries::get(w, i).unwrap().x)
        .collect();
    assert_eq!(inherent, chrono);
    assert_eq!(via_trait, chrono);
    assert_eq!(via_get, chrono);
    assert_eq!(DataSeries::get(w, DataSeries::len(w)), None);
    assert_eq!(chrono.len(), w.current_len());
    chrono
}

#[test]
fn push_order_before_full() {
    let mut w = SlidingWindowSeries::<Point2D, 4>::new();
    assert_eq!(xs(&w), std::vec::Vec::<f32>::new());
    for v in [1.0, 2.0, 3.0] {
        w.push(p(v));
    }
    assert!(!w.is_full());
    assert_eq!(xs(&w), std::vec![1.0, 2.0, 3.0]);
    assert_eq!(w.get(1), Some(p(2.0)));
}

#[test]
fn wrap_around_keeps_newest_in_order() {
    let mut w = SlidingWindowSeries::<Point2D, 4>::new();
    for v in 1..=4 {
        w.push(p(v as f32));
    }
    assert!(w.is_full());
    assert_eq!(xs(&w), std::vec![1.0, 2.0, 3.0, 4.0]);
    w.push(p(5.0));
    assert_eq!(xs(&w), std::vec![2.0, 3.0, 4.0, 5.0]);
    for v in 6..=11 {
        w.push(p(v as f32));
        assert!(w.is_full());
        assert_eq!(w.current_len(), 4);
    }
    assert_eq!(xs(&w), std::vec![8.0, 9.0, 10.0, 11.0]);
    assert_eq!(w.get(0), Some(p(8.0)));
    assert_eq!(w.get(3), Some(p(11.0)));
    assert_eq!(w.get(4), None);
}

#[test]
fn every_head_position_after_wrap() {
    // Cover each head offset, including the exact multiples of N.
    for pushes in 0..=13usize {
        let mut w = SlidingWindowSeries::<Point2D, 5>::new();
        for v in 0..pushes {
            w.push(p(v as f32));
        }
        let first = pushes.saturating_sub(5);
        let expected: std::vec::Vec<f32> = (first..pushes).map(|v| v as f32).collect();
        assert_eq!(xs(&w), expected, "after {pushes} pushes");
        assert_eq!(w.is_full(), pushes >= 5);
    }
}

#[test]
fn clear_then_refill_hides_old_points() {
    let mut w = SlidingWindowSeries::<Point2D, 3>::new();
    for v in 1..=5 {
        w.push(p(v as f32));
    }
    w.clear();
    assert!(!w.is_full());
    assert_eq!(w.current_len(), 0);
    assert_eq!(xs(&w), std::vec::Vec::<f32>::new());
    assert_eq!(w.get(0), None);
    w.push(p(10.0));
    assert_eq!(xs(&w), std::vec![10.0]);
    assert_eq!(w.get(1), None);
    w.push(p(20.0));
    w.push(p(30.0));
    w.push(p(40.0));
    assert_eq!(xs(&w), std::vec![20.0, 30.0, 40.0]);
}

#[test]
fn capacity_one_and_zero() {
    let mut one = SlidingWindowSeries::<Point2D, 1>::new();
    one.push(p(1.0));
    one.push(p(2.0));
    assert!(one.is_full());
    assert_eq!(xs(&one), std::vec![2.0]);

    let mut zero = SlidingWindowSeries::<Point2D, 0>::new();
    zero.push(p(1.0));
    assert!(!zero.is_full());
    assert_eq!(zero.capacity(), 0);
    assert_eq!(xs(&zero), std::vec::Vec::<f32>::new());
}

#[test]
fn clone_is_independent() {
    let mut w = SlidingWindowSeries::<Point2D, 3>::with_label("w");
    for v in 1..=4 {
        w.push(p(v as f32));
    }
    let c = w.clone();
    w.push(p(5.0));
    assert_eq!(xs(&c), std::vec![2.0, 3.0, 4.0]);
    assert_eq!(xs(&w), std::vec![3.0, 4.0, 5.0]);
    assert_eq!(c.label(), Some("w"));
}

#[test]
fn no_option_tag_per_slot() {
    // 8-byte points stored without an Option tag: N x 8 plus a fixed header.
    let small = core::mem::size_of::<SlidingWindowSeries<Point2D, 16>>();
    let large = core::mem::size_of::<SlidingWindowSeries<Point2D, 256>>();
    assert_eq!(large - small, 240 * core::mem::size_of::<Point2D>());
}
