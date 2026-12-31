//! Data bounds calculation and management for chart scaling.

use crate::data::point::DataPoint;
use crate::error::{DataError, DataResult};
// Without `std` the trait provides `floor`, `ceil` and `round`; with `std` the
// inherent `f32` methods are already available.
#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use crate::math::f32ops::F32Ops;

/// Represents the bounds of a dataset in 2D space
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DataBounds<X, Y>
where
    X: PartialOrd + Copy,
    Y: PartialOrd + Copy,
{
    /// Minimum X value
    pub min_x: X,
    /// Maximum X value
    pub max_x: X,
    /// Minimum Y value
    pub min_y: Y,
    /// Maximum Y value
    pub max_y: Y,
}

impl<X, Y> DataBounds<X, Y>
where
    X: PartialOrd + Copy,
    Y: PartialOrd + Copy,
{
    /// Create new data bounds
    ///
    /// Returns [`DataError::InvalidDataPoint`] if a minimum is greater than its
    /// maximum or any limit is NaN. The fields are public, so bounds built
    /// with a struct literal are not checked.
    pub fn new(min_x: X, max_x: X, min_y: Y, max_y: Y) -> DataResult<Self> {
        // Only NaN differs from itself.
        #[allow(clippy::eq_op)]
        let nan = min_x != min_x || max_x != max_x || min_y != min_y || max_y != max_y;
        if nan || min_x > max_x || min_y > max_y {
            return Err(DataError::InvalidDataPoint);
        }

        Ok(Self {
            min_x,
            max_x,
            min_y,
            max_y,
        })
    }

    /// Get the width of the X range
    ///
    /// This is `max_x - min_x` in the type `X` itself, so the difference has to
    /// fit in `X`. For a signed integer that is not so for every pair of limits:
    /// with `i32`, a range wider than `i32::MAX` (such as `i32::MIN..i32::MAX`)
    /// panics when overflow checks are on (the default in debug builds) and
    /// wraps to a wrong value otherwise. For such ranges use
    /// `max_x.abs_diff(min_x)`, which returns a `u32`.
    pub fn width(&self) -> X
    where
        X: core::ops::Sub<Output = X>,
    {
        self.max_x - self.min_x
    }

    /// Get the height of the Y range
    ///
    /// This is `max_y - min_y` in the type `Y`, with the same limit as
    /// [`width`](Self::width): use `max_y.abs_diff(min_y)` for an integer range
    /// that may be wider than the type's maximum.
    pub fn height(&self) -> Y
    where
        Y: core::ops::Sub<Output = Y>,
    {
        self.max_y - self.min_y
    }

    /// Check if a point is within these bounds
    pub fn contains<P>(&self, point: &P) -> bool
    where
        P: DataPoint<X = X, Y = Y>,
    {
        point.x() >= self.min_x
            && point.x() <= self.max_x
            && point.y() >= self.min_y
            && point.y() <= self.max_y
    }

    /// Expand bounds to include a new point
    ///
    /// A point with a NaN coordinate is skipped as a whole, as
    /// [`calculate_bounds`] does: its other coordinate does not count either.
    pub fn expand_to_include<P>(&mut self, point: &P)
    where
        P: DataPoint<X = X, Y = Y>,
    {
        // Only NaN differs from itself.
        #[allow(clippy::eq_op)]
        if point.x() != point.x() || point.y() != point.y() {
            return;
        }
        self.expand_unchecked(point);
    }

    /// [`expand_to_include`](Self::expand_to_include) without its NaN check,
    /// for a caller that has already made it.
    #[inline]
    pub(crate) fn expand_unchecked<P>(&mut self, point: &P)
    where
        P: DataPoint<X = X, Y = Y>,
    {
        if point.x() < self.min_x {
            self.min_x = point.x();
        }
        if point.x() > self.max_x {
            self.max_x = point.x();
        }
        if point.y() < self.min_y {
            self.min_y = point.y();
        }
        if point.y() > self.max_y {
            self.max_y = point.y();
        }
    }

    /// Merge with another bounds, creating a bounds that contains both
    ///
    /// A NaN limit, which only a struct literal can create, is ignored: the
    /// result takes the other side's limit, whichever side is `self`. It is NaN
    /// only if that limit is NaN on both sides.
    // Only NaN differs from itself.
    #[allow(clippy::eq_op)]
    pub fn merge(&self, other: &Self) -> Self {
        Self {
            min_x: if self.min_x < other.min_x || other.min_x != other.min_x {
                self.min_x
            } else {
                other.min_x
            },
            max_x: if self.max_x > other.max_x || other.max_x != other.max_x {
                self.max_x
            } else {
                other.max_x
            },
            min_y: if self.min_y < other.min_y || other.min_y != other.min_y {
                self.min_y
            } else {
                other.min_y
            },
            max_y: if self.max_y > other.max_y || other.max_y != other.max_y {
                self.max_y
            } else {
                other.max_y
            },
        }
    }
}

/// Specialized bounds for floating point data
pub type FloatBounds = DataBounds<f32, f32>;

/// Specialized bounds for integer data
pub type IntBounds = DataBounds<i32, i32>;

impl FloatBounds {
    /// Create bounds with some padding around the data
    ///
    /// Each end moves by `padding_percent` of the size of its axis, outwards
    /// for a positive value and inwards for a negative one. Negative padding
    /// shrinks an axis to its centre at most: on an axis with finite limits, -50
    /// and anything below it give `min == max`. The result is never reversed.
    ///
    /// A NaN padding returns the bounds unchanged. So does an axis whose padded
    /// ends would be NaN, which can happen with infinite limits or padding.
    pub fn with_padding(&self, padding_percent: f32) -> Self {
        let (min_x, max_x) = pad_axis(self.min_x, self.max_x, padding_percent);
        let (min_y, max_y) = pad_axis(self.min_y, self.max_y, padding_percent);

        Self {
            min_x,
            max_x,
            min_y,
            max_y,
        }
    }

    /// Create bounds that are nice for display (rounded to nice numbers)
    ///
    /// Each axis is handled on its own. A step of 1, 2 or 5 times a power of
    /// ten is chosen for about 5 intervals over the range, then the minimum is
    /// rounded down and the maximum up to multiples of that step. The result
    /// always contains the input range, and ends that are already on a step do
    /// not move: `0..97` becomes `0..100`, `-3..7` becomes `-4..8` and `0..10`
    /// stays as it is.
    ///
    /// An end within a small `f32` error of a step (at most 1/100 of a step) is
    /// treated as on it, so the result may differ from the multiple by that
    /// error rather than move a whole step further.
    ///
    /// An axis is returned unchanged if it cannot be rounded: its size is zero
    /// or negative, an end is NaN or infinite, the range or a rounded end
    /// overflows `f32` (as for `f32::MIN..f32::MAX`), or the range is so small
    /// (below about `1e-37`) that the step is not representable.
    ///
    /// The arithmetic is plain `f32` and does not use the math backend.
    pub fn nice_bounds(&self) -> Self {
        let (min_x, max_x) = nice_axis(self.min_x, self.max_x);
        let (min_y, max_y) = nice_axis(self.min_y, self.max_y);

        Self {
            min_x,
            max_x,
            min_y,
            max_y,
        }
    }
}

/// Round one axis outwards to multiples of a nice step, see
/// [`FloatBounds::nice_bounds`].
fn nice_axis(min: f32, max: f32) -> (f32, f32) {
    let unchanged = (min, max);
    let raw = (max - min) / 5.0;
    // False for NaN too.
    if !(raw > 0.0 && raw.is_finite()) {
        return unchanged;
    }

    // The step is `mult * scale`, or `mult / scale` when `raw < 1`. Dividing by
    // an exact power of ten is more accurate than multiplying by `0.1`.
    let small = raw < 1.0;
    let mut scale = 1.0f32;
    if small {
        while raw * scale < 1.0 {
            scale *= 10.0;
        }
    } else {
        while raw >= scale * 10.0 {
            scale *= 10.0;
        }
    }
    if !scale.is_finite() {
        return unchanged;
    }
    let mantissa = if small { raw * scale } else { raw / scale };
    let mult = if mantissa < 1.5 {
        1.0
    } else if mantissa < 3.0 {
        2.0
    } else if mantissa < 7.0 {
        5.0
    } else {
        10.0
    };

    let in_steps = |v: f32| {
        if small {
            v * scale / mult
        } else {
            v / scale / mult
        }
    };
    let from_steps = |k: f32| {
        if small {
            k * mult / scale
        } else {
            k * mult * scale
        }
    };
    // The nearest whole step, if `k` is off it only by float error.
    let on_step = |k: f32| {
        let nearest = k.round();
        let tolerance = (k.abs() * 4.0 * f32::EPSILON).clamp(1e-5, 1e-2);
        ((k - nearest).abs() <= tolerance).then_some(nearest)
    };

    let k_min = in_steps(min);
    let k_max = in_steps(max);
    // `min`/`max` keep the data inside after snapping and product rounding.
    let lo = from_steps(on_step(k_min).unwrap_or_else(|| k_min.floor())).min(min);
    let hi = from_steps(on_step(k_max).unwrap_or_else(|| k_max.ceil())).max(max);
    if lo.is_finite() && hi.is_finite() {
        (lo, hi)
    } else {
        unchanged
    }
}

/// Pad one axis, see [`FloatBounds::with_padding`].
fn pad_axis(min: f32, max: f32, percent: f32) -> (f32, f32) {
    if percent.is_nan() {
        return (min, max);
    }
    let centre = min * 0.5 + max * 0.5;
    // Both ends meet in the centre at -50. Subtracting and adding the padding
    // can miss it by rounding, so finite ends are set to the centre directly.
    // An axis of zero size is left to the code below, which keeps it as it is.
    if percent <= -50.0 && min != max && min.is_finite() && max.is_finite() {
        return (centre, centre);
    }
    let percent = percent.max(-50.0);
    let width = max - min;
    let padding = if width.is_finite() {
        let product = width * percent;
        if product.is_finite() {
            product / 100.0
        } else {
            // Only the intermediate overflows; the padding itself may fit.
            width * (percent / 100.0)
        }
    } else {
        // The size overflows `f32`; scale the ends before subtracting.
        max * (percent / 100.0) - min * (percent / 100.0)
    };
    let (lo, hi) = (min - padding, max + padding);
    if lo.is_nan() || hi.is_nan() {
        (min, max)
    } else if lo > hi {
        // Rounding, or bounds that were already reversed.
        (centre, centre)
    } else {
        (lo, hi)
    }
}

/// Calculate bounds for a collection of data points
pub fn calculate_bounds<P, I>(points: I) -> DataResult<DataBounds<P::X, P::Y>>
where
    P: DataPoint,
    P::X: PartialOrd + Copy,
    P::Y: PartialOrd + Copy,
    I: Iterator<Item = P>,
{
    // Points with a NaN coordinate are skipped: NaN compares false against
    // everything, so it would otherwise poison min/max for the whole series.
    let mut bounds: Option<DataBounds<P::X, P::Y>> = None;
    for point in points {
        #[allow(clippy::eq_op)]
        if point.x() != point.x() || point.y() != point.y() {
            continue;
        }
        match bounds.as_mut() {
            Some(b) => b.expand_to_include(&point),
            None => {
                bounds = Some(DataBounds {
                    min_x: point.x(),
                    max_x: point.x(),
                    min_y: point.y(),
                    max_y: point.y(),
                })
            }
        }
    }
    let bounds = bounds.ok_or(DataError::InsufficientData)?;

    Ok(bounds)
}

/// Calculate bounds for multiple data series
///
/// Series without a usable point (empty, or only points with a NaN coordinate)
/// are skipped. Returns [`DataError::InsufficientData`] only if no series has
/// one.
pub fn calculate_multi_series_bounds<P, I, S>(series: S) -> DataResult<DataBounds<P::X, P::Y>>
where
    P: DataPoint,
    P::X: PartialOrd + Copy,
    P::Y: PartialOrd + Copy,
    I: Iterator<Item = P>,
    S: Iterator<Item = I>,
{
    series
        // The only error is a series without a usable point.
        .filter_map(|points| calculate_bounds(points).ok())
        .reduce(|combined, bounds| combined.merge(&bounds))
        .ok_or(DataError::InsufficientData)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::point::Point2D;

    #[test]
    fn test_bounds_creation() {
        let bounds = DataBounds::new(0.0, 10.0, 0.0, 20.0).unwrap();
        assert_eq!(bounds.min_x, 0.0);
        assert_eq!(bounds.max_x, 10.0);
        assert_eq!(bounds.min_y, 0.0);
        assert_eq!(bounds.max_y, 20.0);
    }

    #[test]
    fn test_invalid_bounds() {
        let result = DataBounds::new(10.0, 0.0, 0.0, 20.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_bounds_contains() {
        let bounds = DataBounds::new(0.0, 10.0, 0.0, 20.0).unwrap();
        let point = Point2D::new(5.0, 10.0);
        assert!(bounds.contains(&point));

        let outside_point = Point2D::new(15.0, 10.0);
        assert!(!bounds.contains(&outside_point));
    }

    #[test]
    fn test_bounds_expansion() {
        let mut bounds = DataBounds::new(0.0, 10.0, 0.0, 20.0).unwrap();
        let point = Point2D::new(15.0, 25.0);
        bounds.expand_to_include(&point);

        assert_eq!(bounds.max_x, 15.0);
        assert_eq!(bounds.max_y, 25.0);
    }

    #[test]
    fn test_calculate_bounds() {
        let mut points = heapless::Vec::<Point2D, 8>::new();
        points.push(Point2D::new(1.0, 2.0)).unwrap();
        points.push(Point2D::new(5.0, 8.0)).unwrap();
        points.push(Point2D::new(3.0, 4.0)).unwrap();

        let bounds = calculate_bounds(points.into_iter()).unwrap();
        assert_eq!(bounds.min_x, 1.0);
        assert_eq!(bounds.max_x, 5.0);
        assert_eq!(bounds.min_y, 2.0);
        assert_eq!(bounds.max_y, 8.0);
    }

    #[test]
    fn test_bounds_merge() {
        let bounds1 = DataBounds::new(0.0, 5.0, 0.0, 10.0).unwrap();
        let bounds2 = DataBounds::new(3.0, 8.0, 5.0, 15.0).unwrap();

        let merged = bounds1.merge(&bounds2);
        assert_eq!(merged.min_x, 0.0);
        assert_eq!(merged.max_x, 8.0);
        assert_eq!(merged.min_y, 0.0);
        assert_eq!(merged.max_y, 15.0);
    }
}
