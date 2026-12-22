//! Data point types and traits for chart data.

use crate::error::{DataError, DataResult};

/// Trait for data points that can be used in charts
pub trait DataPoint: Copy + Clone + PartialEq {
    /// The type of the X coordinate
    type X: PartialOrd + Copy + Clone;
    /// The type of the Y coordinate  
    type Y: PartialOrd + Copy + Clone;

    /// Get the X coordinate of this data point
    fn x(&self) -> Self::X;

    /// Get the Y coordinate of this data point
    fn y(&self) -> Self::Y;

    /// Create a new data point from X and Y coordinates
    fn new(x: Self::X, y: Self::Y) -> Self;
}

/// A simple 2D data point with floating point coordinates
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2D {
    /// X coordinate
    pub x: f32,
    /// Y coordinate
    pub y: f32,
}

impl Point2D {
    /// Create a new 2D point
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Get the distance from this point to another point.
    ///
    /// The result depends on which math backend is active (selected by the
    /// precedence `floating-point > libm-math > fixed-point > cordic-math >
    /// integer-math`; see the crate documentation):
    ///
    /// - `floating-point` (the backend enabled by `std` and `no_std`): the
    ///   Euclidean distance, from micromath's approximate `sqrt` refined by two
    ///   Newton steps. The largest relative error measured, over every `f32`
    ///   ratio of the two deltas and 400,000 random point pairs, is below
    ///   0.0002% (`2e-6`).
    /// - `libm-math` (only when `floating-point` is not active): the Euclidean
    ///   distance from `libm::hypotf`. The largest relative error measured over
    ///   the same inputs is below 0.00002% (`2e-7`).
    /// - `fixed-point`, `cordic-math` and `integer-math` (and any build with
    ///   no math backend): no square root is computed at all. The result is
    ///   the Manhattan (taxicab) distance `|dx| + |dy|`, an *upper bound* on
    ///   the Euclidean distance. It is exact only when one of the deltas is
    ///   zero and overestimates by up to a factor of `sqrt(2)` (~41%) when
    ///   `|dx| == |dy|`.
    ///
    /// With `floating-point` or `libm-math`:
    ///
    /// - Equal points are at distance exactly `0.0`, infinite coordinates
    ///   included.
    /// - The result is never below `max(|dx|, |dy|)`, and large or tiny deltas
    ///   do not overflow or underflow on the way: it is infinity only if the
    ///   distance (or a delta) exceeds `f32::MAX`, give or take rounding.
    ///   Subnormal results have the coarser precision of subnormal `f32`.
    /// - Unequal points with an infinite delta are at distance infinity, even
    ///   if the other delta is NaN. Otherwise a NaN delta (from a NaN
    ///   coordinate, or `inf - inf`) gives NaN.
    ///
    /// The Manhattan variant follows plain `f32` arithmetic for NaN and
    /// infinite coordinates and does not panic.
    pub fn distance_to(&self, other: &Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        #[cfg(any(feature = "floating-point", feature = "libm-math"))]
        {
            // `inf - inf` is NaN, so equal points need their own answer.
            if self.x == other.x && self.y == other.y {
                return 0.0;
            }
        }
        #[cfg(feature = "floating-point")]
        {
            euclidean_norm(dx, dy)
        }
        #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
        {
            libm::hypotf(dx, dy)
        }
        #[cfg(not(any(feature = "floating-point", feature = "libm-math")))]
        {
            // Simple approximation for distance without sqrt
            let abs_dx = if dx < 0.0 { -dx } else { dx };
            let abs_dy = if dy < 0.0 { -dy } else { dy };
            abs_dx + abs_dy
        }
    }
}

/// `sqrt(dx^2 + dy^2)` without squaring the deltas themselves, with the same
/// special cases as `hypot`.
#[cfg(feature = "floating-point")]
fn euclidean_norm(dx: f32, dy: f32) -> f32 {
    let (dx, dy) = (dx.abs(), dy.abs());
    if dx == f32::INFINITY || dy == f32::INFINITY {
        return f32::INFINITY;
    }
    if dx.is_nan() || dy.is_nan() {
        return f32::NAN;
    }
    let (large, small) = if dx > dy { (dx, dy) } else { (dy, dx) };
    if large == 0.0 {
        return 0.0;
    }
    // Scaled by the larger delta, the square lies in [1, 2].
    let ratio = small / large;
    let square = 1.0 + ratio * ratio;
    // micromath is off by up to about 6% here; each Newton step roughly
    // squares that error.
    let mut root = micromath::F32Ext::sqrt(square);
    root = 0.5 * (root + square / root);
    root = 0.5 * (root + square / root);
    large * root.max(1.0)
}

impl DataPoint for Point2D {
    type X = f32;
    type Y = f32;

    fn x(&self) -> Self::X {
        self.x
    }

    fn y(&self) -> Self::Y {
        self.y
    }

    fn new(x: Self::X, y: Self::Y) -> Self {
        Self::new(x, y)
    }
}

impl From<(f32, f32)> for Point2D {
    fn from((x, y): (f32, f32)) -> Self {
        Self::new(x, y)
    }
}

impl From<Point2D> for (f32, f32) {
    fn from(point: Point2D) -> Self {
        (point.x, point.y)
    }
}

/// A data point with integer coordinates for memory-constrained environments
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntPoint {
    /// X coordinate
    pub x: i32,
    /// Y coordinate
    pub y: i32,
}

impl IntPoint {
    /// Create a new integer point
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Convert to floating point representation
    pub fn to_f32(self) -> Point2D {
        Point2D::new(self.x as f32, self.y as f32)
    }
}

impl DataPoint for IntPoint {
    type X = i32;
    type Y = i32;

    fn x(&self) -> Self::X {
        self.x
    }

    fn y(&self) -> Self::Y {
        self.y
    }

    fn new(x: Self::X, y: Self::Y) -> Self {
        Self::new(x, y)
    }
}

impl From<(i32, i32)> for IntPoint {
    fn from((x, y): (i32, i32)) -> Self {
        Self::new(x, y)
    }
}

impl From<IntPoint> for (i32, i32) {
    fn from(point: IntPoint) -> Self {
        (point.x, point.y)
    }
}

/// A data point with a timestamp for time-series data
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimestampedPoint {
    /// Time of this sample, relative to a recent start (for example seconds
    /// since boot or since the first sample).
    ///
    /// Do not store seconds since the Unix epoch: `f32` values near 1.7e9 are
    /// 128 s apart, so two times a minute apart compare equal.
    pub timestamp: f32,
    /// Value at this timestamp
    pub value: f32,
}

impl TimestampedPoint {
    /// Create a new timestamped point
    pub const fn new(timestamp: f32, value: f32) -> Self {
        Self { timestamp, value }
    }
}

impl DataPoint for TimestampedPoint {
    type X = f32;
    type Y = f32;

    fn x(&self) -> Self::X {
        self.timestamp
    }

    fn y(&self) -> Self::Y {
        self.value
    }

    fn new(x: Self::X, y: Self::Y) -> Self {
        Self::new(x, y)
    }
}

impl From<(f32, f32)> for TimestampedPoint {
    fn from((timestamp, value): (f32, f32)) -> Self {
        Self::new(timestamp, value)
    }
}

/// Trait for interpolating between data points (used in animations)
#[cfg(feature = "animations")]
pub trait Interpolatable: DataPoint {
    /// Interpolate between this point and another point
    ///
    /// # Arguments
    /// * `other` - The target point to interpolate towards
    /// * `t` - Interpolation factor (0.0 = self, 1.0 = other)
    ///
    /// The implementation for [`TimestampedPoint`] treats the timestamp and
    /// the value separately:
    ///
    /// - `t` = 0.0 returns `self` and `t` = 1.0 returns `other` exactly, also
    ///   when the other end is NaN or infinite.
    /// - For finite ends and `t` between 0.0 and 1.0 the result is finite and
    ///   lies between the two ends; equal ends give that same number.
    /// - `t` outside 0.0 to 1.0 is not clamped but extrapolates: from 0 to 10,
    ///   `t` = 2.0 gives 20 and `t` = -1.0 gives -10.
    /// - A NaN `t` gives NaN.
    fn interpolate(&self, other: &Self, t: f32) -> Self;
}

#[cfg(feature = "animations")]
impl Interpolatable for TimestampedPoint {
    fn interpolate(&self, other: &Self, t: f32) -> Self {
        let timestamp = lerp(self.timestamp, other.timestamp, t);
        let value = lerp(self.value, other.value, t);
        Self::new(timestamp, value)
    }
}

/// Linear interpolation from `a` (`t` = 0.0) to `b` (`t` = 1.0).
#[cfg(feature = "animations")]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    // The ends are returned as they are: the arithmetic below rounds, and turns
    // a NaN or infinite other end into NaN (infinity * 0).
    if t == 0.0 {
        return a;
    }
    if t == 1.0 {
        return b;
    }
    let difference = b - a;
    let result = if difference.is_finite() {
        a + difference * t
    } else {
        // `b - a` overflows for huge ends of opposite sign.
        a * (1.0 - t) + b * t
    };
    if t > 0.0 && t < 1.0 {
        // Rounding must not carry the result past an end.
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        if result < low {
            return low;
        }
        if result > high {
            return high;
        }
    }
    result
}

/// Validate that a data point has valid coordinates
///
/// A coordinate is invalid when it is not ordered against itself, that is, when
/// `partial_cmp` of the value with itself returns `None`. For `f32` and `f64`
/// this is exactly NaN. Integer coordinates are always ordered, so integer
/// points such as [`IntPoint`] are always valid. The check is the same under
/// every feature and math backend.
///
/// **Infinity is accepted.** The coordinate types are only known to be
/// [`PartialOrd`], and an infinite value is ordered like any other. To reject
/// infinity as well as NaN for `f32` points, check both coordinates with
/// [`f32::is_finite`]:
///
/// ```rust
/// use embedded_charts::data::point::{validate_point, DataPoint, Point2D};
///
/// fn is_usable<P: DataPoint<X = f32, Y = f32>>(point: &P) -> bool {
///     point.x().is_finite() && point.y().is_finite()
/// }
///
/// let point = Point2D::new(1.0, f32::INFINITY);
/// assert!(validate_point(&point).is_ok());
/// assert!(!is_usable(&point));
/// ```
///
/// # Errors
///
/// Returns [`DataError::InvalidDataPoint`]
/// when the x or the y coordinate is NaN.
///
/// # Examples
///
/// ```rust
/// use embedded_charts::data::point::{validate_point, Point2D};
/// use embedded_charts::error::DataError;
///
/// assert_eq!(validate_point(&Point2D::new(1.0, 2.0)), Ok(()));
/// assert_eq!(
///     validate_point(&Point2D::new(f32::NAN, 2.0)),
///     Err(DataError::InvalidDataPoint)
/// );
/// ```
pub fn validate_point<P: DataPoint>(point: &P) -> DataResult<()>
where
    P::X: PartialOrd,
    P::Y: PartialOrd,
{
    let (x, y) = (point.x(), point.y());
    if x.partial_cmp(&x).is_none() || y.partial_cmp(&y).is_none() {
        return Err(DataError::InvalidDataPoint);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point2d_creation() {
        let point = Point2D::new(1.0, 2.0);
        assert_eq!(point.x(), 1.0);
        assert_eq!(point.y(), 2.0);
    }

    #[test]
    fn test_point2d_from_tuple() {
        let point: Point2D = (3.0, 4.0).into();
        assert_eq!(point.x(), 3.0);
        assert_eq!(point.y(), 4.0);
    }

    #[cfg(any(feature = "floating-point", feature = "libm-math"))]
    #[test]
    fn test_distance_to_euclidean() {
        let d = Point2D::new(0.0, 0.0).distance_to(&Point2D::new(3.0, 4.0));
        // micromath's sqrt is an approximation; libm's is exact.
        #[cfg(feature = "floating-point")]
        let tolerance = 0.2;
        #[cfg(not(feature = "floating-point"))]
        let tolerance = 1e-4;
        assert!((d - 5.0).abs() < tolerance);
    }

    #[test]
    fn test_int_point_creation() {
        let point = IntPoint::new(10, 20);
        assert_eq!(point.x(), 10);
        assert_eq!(point.y(), 20);
    }

    #[test]
    fn test_timestamped_point() {
        let point = TimestampedPoint::new(100.0, 25.5);
        assert_eq!(point.x(), 100.0);
        assert_eq!(point.y(), 25.5);
    }

    #[cfg(feature = "animations")]
    #[test]
    fn test_interpolation() {
        use crate::animation::Interpolatable;

        let p1 = Point2D::new(0.0, 0.0);
        let p2 = Point2D::new(10.0, 20.0);

        let mid = p1.interpolate(p2, 0.5).unwrap();
        assert_eq!(mid.x(), 5.0);
        assert_eq!(mid.y(), 10.0);
    }
}
