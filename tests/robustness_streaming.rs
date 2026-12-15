//! Robustness tests for the ring buffer and the streaming types.

use embedded_charts::data::{Point2D, RingBuffer};

#[test]
fn zero_capacity_push_does_not_panic() {
    let mut rb = RingBuffer::<Point2D, 0>::new();
    assert!(rb.push(Point2D::new(1.0, 1.0)).is_err());
    assert_eq!(rb.len(), 0);
}

#[test]
fn downsample_factor_zero_does_not_panic() {
    let mut rb = RingBuffer::<Point2D, 4>::new();
    rb.push(Point2D::new(1.0, 1.0)).unwrap();
    rb.push(Point2D::new(2.0, 2.0)).unwrap();
    assert_eq!(rb.downsample(0).len(), 2);
}

#[cfg(feature = "animations")]
mod streaming {
    use super::*;
    use embedded_charts::data::streaming::UnifiedStreamingBuffer;

    #[test]
    fn zero_capacity_unified_buffer_does_not_panic() {
        let mut b = UnifiedStreamingBuffer::<0>::new();
        assert!(b.push(Point2D::new(1.0, 1.0)).is_err());
        assert!(b.is_empty());
    }
}
