//! Robustness tests for the ring buffer and the streaming types.

use embedded_charts::data::{Point2D, RingBuffer};

#[test]
fn zero_capacity_push_does_not_panic() {
    let mut rb = RingBuffer::<Point2D, 0>::new();
    assert!(rb.push(Point2D::new(1.0, 1.0)).is_err());
    assert_eq!(rb.len(), 0);
}
