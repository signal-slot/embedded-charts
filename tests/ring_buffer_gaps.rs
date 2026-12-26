//! Gaps found by a mutation survey of `src/data/ring_buffer.rs`: the cached
//! bounds with NaN points, and what `extend` takes from its iterator.
//!
//! Only `f32` points are involved, so this runs unchanged under every math
//! backend.

use embedded_charts::data::{OverflowMode, Point2D, PointRingBuffer, RingBufferConfig};

fn ring<const N: usize>(mode: OverflowMode) -> PointRingBuffer<N> {
    PointRingBuffer::with_config(RingBufferConfig::new().with_overflow_mode(mode))
}

fn point(i: u16) -> Point2D {
    Point2D::new(f32::from(i), f32::from(i))
}

/// `bounds()` is recomputed only when a point on a bound is removed. A NaN
/// coordinate does not lie on a numeric bound, so removing such a point, whose
/// other coordinate is inside the bounds, must not pull in a plainly pushed one.
#[test]
fn removing_a_nan_point_off_the_bounds_does_not_rescan() {
    for nan_point in [Point2D::new(f32::NAN, 1.0), Point2D::new(1.0, f32::NAN)] {
        for evict in [false, true] {
            let mut ring = PointRingBuffer::<4>::new();
            ring.push_point(nan_point).unwrap();
            ring.push_point(Point2D::new(0.0, 0.0)).unwrap();
            ring.push_point(Point2D::new(2.0, 2.0)).unwrap();
            // Does not extend the bounds; only a rescan would see it.
            ring.push(Point2D::new(50.0, 50.0)).unwrap();

            if evict {
                ring.push(Point2D::new(1.0, 1.0)).unwrap();
            } else {
                assert!(ring.pop().is_some());
            }

            let b = ring.bounds().unwrap();
            assert_eq!(
                (b.min_x, b.max_x, b.min_y, b.max_y),
                (0.0, 2.0, 0.0, 2.0),
                "removed {nan_point:?}, evict {evict}"
            );
        }
    }
}

#[test]
fn extend_in_reject_mode_stops_at_the_first_refused_value() {
    let mut buffer = ring::<3>(OverflowMode::Reject);
    let mut values = (0..6).map(point);

    assert_eq!(buffer.extend(values.by_ref()), Ok(3));
    // Three were stored and the fourth was refused.
    assert_eq!(values.collect::<Vec<_>>(), [point(4), point(5)]);
    assert!(buffer.iter_chronological().copied().eq((0..3).map(point)));
}

/// The iterator is long but finite, so that taking too much fails instead of
/// running for ever.
#[test]
fn extend_in_reject_mode_does_not_drain_a_long_iterator() {
    let mut buffer = ring::<3>(OverflowMode::Reject);
    let mut taken = 0;
    let values = (0..1000).map(point).inspect(|_| taken += 1);

    assert_eq!(buffer.extend(values), Ok(3));
    assert_eq!(taken, 4);
}

#[test]
fn extend_in_overwrite_and_callback_modes_takes_every_value() {
    for mode in [OverflowMode::Overwrite, OverflowMode::Callback] {
        let mut buffer = ring::<3>(mode);
        let mut values = (0..6).map(point);

        assert_eq!(buffer.extend(values.by_ref()), Ok(6), "{mode:?}");
        assert_eq!(values.next(), None, "{mode:?}");
        assert!(
            buffer.iter_chronological().copied().eq((3..6).map(point)),
            "{mode:?}"
        );
    }
}

/// A buffer without slots refuses every value. Only `Reject` mode stops there.
#[test]
fn extend_of_a_zero_capacity_buffer() {
    for (mode, left) in [
        (OverflowMode::Overwrite, 0),
        (OverflowMode::Callback, 0),
        (OverflowMode::Reject, 3),
    ] {
        let mut buffer = ring::<0>(mode);
        let mut values = (0..4).map(point);

        assert_eq!(buffer.extend(values.by_ref()), Ok(0), "{mode:?}");
        assert_eq!(values.count(), left, "{mode:?}");
        assert!(buffer.is_empty(), "{mode:?}");
    }
}
