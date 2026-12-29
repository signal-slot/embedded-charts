//! What the two size images do.

use core::hint::black_box;

use embedded_charts::data::{Point2D, PointRingBuffer};

fn point() -> Point2D {
    black_box(Point2D::new(1.0, 2.0))
}

/// A chart that streams points and reads the bounds.
pub fn stream(ring: &mut PointRingBuffer<32>) {
    black_box(ring.push_point(point()).is_ok());
    black_box(ring.bounds());
}

/// Every operation that changes the stored points.
pub fn all(ring: &mut PointRingBuffer<32>) {
    stream(ring);
    black_box(ring.push(point()).is_ok());
    black_box(ring.extend([point(), point()]).is_ok());
    black_box(ring.pop());
    ring.clear();
}
