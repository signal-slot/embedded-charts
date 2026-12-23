//! Curve interpolation algorithms for smooth data visualization.
//!
//! This module provides various interpolation algorithms optimized for embedded systems:
//! - Cubic spline (local cubic Hermite) interpolation for smooth curves
//! - Catmull-Rom spline for balanced smoothness and control
//! - Bezier curve interpolation that never overshoots the data
//! - Linear interpolation as a fallback
//!
//! All algorithms are designed to work with the no_std environment and use
//! static allocation for memory efficiency.

use crate::data::Point2D;
use crate::error::{ChartError, ChartResult};
use heapless::Vec;

/// Maximum number of interpolated points that can be generated
///
/// The limit of [`CurveInterpolator::interpolate`]. A curve has
/// `segments * max(subdivisions, 1) + 1` points, where an open curve through
/// `n` points has `n - 1` segments and a closed one has `n`. With the default
/// 8 subdivisions, 64 points fit in an open curve. A longer curve is not cut:
/// the result is [`ChartError::MemoryFull`].
///
/// [`InterpolationIter`] stores no points and has no limit. `CurveChart` draws
/// from a series of 256 points, so its limit is 256, not this one.
pub const MAX_INTERPOLATED_POINTS: usize = 512;

/// Type of curve interpolation to use
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InterpolationType {
    /// Linear interpolation - straight lines between points
    Linear,
    /// Cubic spline interpolation - smooth curves through all points
    ///
    /// A local cubic Hermite spline, not a global natural spline: `y` is a
    /// function of `x`, and the slope at a point comes from its two neighbours
    /// only (the three-point estimate for uneven spacing). The first and last
    /// point have the slope of their segment. Straight data stays straight. A
    /// neighbour at the same `x` does not count for the slope, so repeated `x`
    /// values give a vertical step.
    ///
    /// The curve may overshoot the data at a peak, but not without limit. Where
    /// one of the two segments at a point is shorter in `x` than an eighth of
    /// the other, the slope at the point may differ from the slope of the longer
    /// segment by at most `8 * step / long`: `long` is the length of the longer
    /// segment in `x`, `step` the larger step in `y` of the two. Below a
    /// sixteenth this limit shrinks in proportion to the shorter length: the
    /// nearer two `x` values are, the less their steep connection counts, down
    /// to nothing for equal ones. Other spacings are not limited, and the limit
    /// has no effect where it begins, so the curve does not jump when a point
    /// moves. Therefore
    ///
    /// - each segment leaves the `y` range of its two points by at most 2.25
    ///   times the largest step in `y` among itself and its two neighbours,
    /// - scaling x or y of the data scales the curve in the same way.
    CubicSpline,
    /// Catmull-Rom spline - smooth curves with local control
    CatmullRom,
    /// Bezier curve - smooth curves through all points that never overshoot
    ///
    /// One cubic Bezier segment between each pair of points. Its inner control
    /// points lie on the tangents at both ends, a third of the tangent away;
    /// [`InterpolationConfig::tension`] blends from the straight line (`0.0`)
    /// to these tangents (`1.0`).
    ///
    /// The tangent at a point is computed for x and y separately: half the
    /// distance between its neighbours, but at most twice the step to either of
    /// them, and 0 where the coordinate turns back or stands still. The ends of
    /// an open curve use the step of their segment. Therefore
    ///
    /// - scaling x or y of the data scales the curve in the same way,
    /// - each segment stays in the box spanned by its two points, and x never
    ///   runs backwards when the points are sorted by x,
    /// - data on a straight line stays on it.
    Bezier,
}

/// Configuration for curve interpolation
///
/// This struct is `#[non_exhaustive]`: build it with [`InterpolationConfig::new`]
/// or [`Default`] and the `with_*` methods.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct InterpolationConfig {
    /// Type of interpolation to use
    pub interpolation_type: InterpolationType,
    /// Number of points to generate between each pair of data points
    pub subdivisions: u32,
    /// Tension parameter for splines (0.0 = loose, 1.0 = tight)
    ///
    /// Values outside `0.0..=1.0` are limited to it; NaN counts as `0.0`.
    ///
    /// - [`InterpolationType::CatmullRom`]: scales the tangents by
    ///   `1 - tension`. `0.5` is the standard Catmull-Rom curve, `1.0`
    ///   connects the points with straight lines.
    /// - [`InterpolationType::Bezier`]: how far each segment bends away from
    ///   the straight line; here `0.0` gives straight lines and `1.0` the
    ///   roundest curve.
    /// - [`InterpolationType::Linear`] and [`InterpolationType::CubicSpline`]
    ///   do not use it.
    pub tension: f32,
    /// Whether to create a closed curve (connect last point to first)
    ///
    /// Adds a segment from the last point back to the first, so the curve ends
    /// exactly at its first point; a last point equal to the first is not
    /// connected twice. The neighbours of [`InterpolationType::CatmullRom`]
    /// wrap around, so the join is smooth.
    ///
    /// In a closed curve `y` is not a function of `x`, so a closed
    /// [`InterpolationType::CubicSpline`] has tangents in x and y in every
    /// segment: it is the closed Catmull-Rom curve with uniform tangents. For
    /// evenly spaced `x`, segments away from the ends keep the open shape.
    pub closed: bool,
}

impl InterpolationConfig {
    /// Create a configuration for `interpolation_type` with default
    /// subdivisions (8), tension (0.5) and an open curve
    pub const fn new(interpolation_type: InterpolationType) -> Self {
        Self {
            interpolation_type,
            subdivisions: 8,
            tension: 0.5,
            closed: false,
        }
    }

    /// Set the interpolation type
    #[must_use]
    pub const fn with_interpolation_type(mut self, interpolation_type: InterpolationType) -> Self {
        self.interpolation_type = interpolation_type;
        self
    }

    /// Set the number of points generated between each pair of data points
    #[must_use]
    pub const fn with_subdivisions(mut self, subdivisions: u32) -> Self {
        self.subdivisions = subdivisions;
        self
    }

    /// Set the spline tension (0.0 = loose, 1.0 = tight); see
    /// [`InterpolationConfig::tension`] for the types that use it
    #[must_use]
    pub const fn with_tension(mut self, tension: f32) -> Self {
        self.tension = tension;
        self
    }

    /// Set whether the curve is closed (last point connects to the first)
    #[must_use]
    pub const fn with_closed(mut self, closed: bool) -> Self {
        self.closed = closed;
        self
    }

    /// Tension limited to `0.0..=1.0`; NaN counts as `0.0`.
    fn clamped_tension(&self) -> f32 {
        clamp_unit(self.tension)
    }
}

/// `value` limited to `0.0..=1.0`; NaN counts as `0.0`.
fn clamp_unit(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

impl Default for InterpolationConfig {
    fn default() -> Self {
        Self {
            interpolation_type: InterpolationType::CubicSpline,
            subdivisions: 8,
            tension: 0.5,
            closed: false,
        }
    }
}

/// Curve interpolator that generates smooth curves from discrete data points
pub struct CurveInterpolator;

impl CurveInterpolator {
    /// Interpolate a series of 2D points to create a smooth curve
    ///
    /// # Arguments
    /// * `points` - Input data points to interpolate
    /// * `config` - Interpolation configuration
    ///
    /// # Returns
    /// A vector of interpolated points that form a smooth curve
    ///
    /// # Errors
    /// * [`ChartError::InsufficientData`] for fewer than two points
    /// * [`ChartError::MemoryFull`] if the curve has more than
    ///   [`MAX_INTERPOLATED_POINTS`] points; no part of it is returned
    pub fn interpolate(
        points: &[Point2D],
        config: &InterpolationConfig,
    ) -> ChartResult<Vec<Point2D, MAX_INTERPOLATED_POINTS>> {
        let mut result = Vec::new();
        for point in InterpolationIter::for_any_type(points, config)? {
            result.push(point).map_err(|_| ChartError::MemoryFull)?;
        }
        Ok(result)
    }

    /// Smooth a single point using neighboring points
    ///
    /// Moves `points[index]` towards the midpoint of its two neighbours by
    /// `smoothing_factor`, clamped to `0.0..=1.0`. The first and last point,
    /// and every point of a slice shorter than three, are returned unchanged.
    ///
    /// A factor of 0 (also a negative one or NaN, which count as 0) returns the
    /// point unchanged, whatever its neighbours are. With a larger factor a NaN
    /// or infinite neighbour carries over into the result.
    pub fn smooth_point(
        points: &[Point2D],
        index: usize,
        smoothing_factor: f32,
    ) -> ChartResult<Point2D> {
        if index >= points.len() {
            return Err(ChartError::InvalidRange);
        }

        let n = points.len();
        if n < 3 || index == 0 || index == n - 1 {
            return Ok(points[index]);
        }

        let prev = points[index - 1];
        let curr = points[index];
        let next = points[index + 1];

        // Apply smoothing using weighted average
        let factor = clamp_unit(smoothing_factor);
        let smoothed_x = curr.x * (1.0 - factor) + (prev.x + next.x) * 0.5 * factor;
        let smoothed_y = curr.y * (1.0 - factor) + (prev.y + next.y) * 0.5 * factor;

        // With factor 0 a NaN or infinite neighbour would still give NaN above.
        if factor == 0.0 {
            return Ok(curr);
        }

        Ok(Point2D::new(smoothed_x, smoothed_y))
    }

    /// Apply smoothing to an entire series of points
    ///
    /// Each iteration applies [`Self::smooth_point`] to every point of the
    /// previous result.
    ///
    /// A factor of 0 (also a negative one) returns the points unchanged. With a
    /// larger factor a NaN or infinite neighbour carries over into the result,
    /// and each further iteration can carry it to more points.
    pub fn smooth_series(
        points: &[Point2D],
        smoothing_factor: f32,
        iterations: u32,
    ) -> ChartResult<Vec<Point2D, 256>> {
        let mut working_points = Vec::new();
        for point in points {
            working_points
                .push(*point)
                .map_err(|_| ChartError::MemoryFull)?;
        }

        for _ in 0..iterations {
            let mut smoothed = Vec::new();
            for i in 0..working_points.len() {
                let smoothed_point = Self::smooth_point(&working_points, i, smoothing_factor)?;
                smoothed
                    .push(smoothed_point)
                    .map_err(|_| ChartError::MemoryFull)?;
            }
            working_points = smoothed;
        }

        Ok(working_points)
    }
}

/// Streaming interpolation over a borrowed slice of points.
///
/// Yields exactly the points that [`CurveInterpolator::interpolate`] collects
/// into a `Vec<Point2D, MAX_INTERPOLATED_POINTS>` (bit-identical values, same
/// order), one at a time, without the 4 KiB result buffer. The iterator keeps
/// a slice reference and a few counters; the sliding window of at most four
/// input points is read from the slice on demand, so its state does not grow
/// with the number of input or output points. There is no limit on the number
/// of points it yields, so [`MAX_INTERPOLATED_POINTS`] does not apply.
///
/// Supported methods: [`InterpolationType::Linear`],
/// [`InterpolationType::CatmullRom`] and [`InterpolationType::Bezier`].
/// [`InterpolationType::CubicSpline`] is rejected by
/// [`InterpolationIter::new`]; use [`CurveInterpolator::interpolate`] for it.
#[derive(Debug, Clone)]
pub struct InterpolationIter<'a> {
    points: &'a [Point2D],
    method: InterpolationType,
    subdivisions: u32,
    tension: f32,
    /// Whether a segment leads from the last point back to the first
    closed: bool,
    /// Index of the current segment (`points[seg]` to the point after it)
    seg: usize,
    /// Step inside the segment: 0 = start point, 1.. = subdivision `j`
    j: u32,
    /// Whether the final point was already yielded
    finished: bool,
}

impl<'a> InterpolationIter<'a> {
    /// Create an iterator for `points` using `config`.
    ///
    /// Errors: [`ChartError::InsufficientData`] for fewer than two points
    /// (as [`CurveInterpolator::interpolate`]) and
    /// [`ChartError::InvalidConfiguration`] for `CubicSpline`.
    pub fn new(points: &'a [Point2D], config: &InterpolationConfig) -> ChartResult<Self> {
        if points.len() < 2 {
            return Err(ChartError::InsufficientData);
        }
        if config.interpolation_type == InterpolationType::CubicSpline {
            return Err(ChartError::InvalidConfiguration);
        }
        Self::for_any_type(points, config)
    }

    /// [`Self::new`] for every interpolation type, `CubicSpline` included.
    ///
    /// The single source of interpolated points: [`CurveInterpolator`] and the
    /// curve chart collect them from here.
    pub(crate) fn for_any_type(
        points: &'a [Point2D],
        config: &InterpolationConfig,
    ) -> ChartResult<Self> {
        if points.len() < 2 {
            return Err(ChartError::InsufficientData);
        }
        let closed = config.closed;
        // A closed curve that already repeats its first point is a ring
        // without that repetition.
        let points = match points {
            [first, inner @ .., last] if closed && !inner.is_empty() && first == last => {
                &points[..points.len() - 1]
            }
            _ => points,
        };
        let tension = config.clamped_tension();
        let (method, tension) = match config.interpolation_type {
            // Fewer than three points fall back to linear.
            _ if points.len() < 3 => (InterpolationType::Linear, tension),
            // The closed spline needs tangents in x and y.
            InterpolationType::CubicSpline if closed => (InterpolationType::CatmullRom, 0.5),
            m => (m, tension),
        };
        Ok(Self {
            points,
            method,
            subdivisions: config.subdivisions,
            tension,
            closed,
            seg: 0,
            j: 0,
            finished: false,
        })
    }

    /// Catmull-Rom iterator with the given number of subdivisions per segment.
    pub fn catmull_rom(points: &'a [Point2D], subdivisions: u32) -> ChartResult<Self> {
        Self::new(
            points,
            &InterpolationConfig {
                interpolation_type: InterpolationType::CatmullRom,
                subdivisions,
                ..InterpolationConfig::default()
            },
        )
    }

    /// Linear iterator with the given number of subdivisions per segment.
    pub fn linear(points: &'a [Point2D], subdivisions: u32) -> ChartResult<Self> {
        Self::new(
            points,
            &InterpolationConfig {
                interpolation_type: InterpolationType::Linear,
                subdivisions,
                ..InterpolationConfig::default()
            },
        )
    }

    /// The point `ahead` places after the start of the current segment. Beyond
    /// the last point a closed curve starts again, an open one stays there.
    fn point_after(&self, ahead: usize) -> Point2D {
        let n = self.points.len();
        let i = self.seg + ahead;
        match i.checked_sub(n) {
            None => self.points[i],
            Some(wrapped) if self.closed => self.points[wrapped],
            Some(_) => self.points[n - 1],
        }
    }

    fn interior(&self, t: f32) -> Point2D {
        let i = self.seg;
        match self.method {
            InterpolationType::CubicSpline => {
                let p0 = self.points[i];
                let p1 = self.points[i + 1];
                let h = p1.x - p0.x;
                // Steps in y near the largest f32 can overflow here; the
                // tangent is 0 then.
                let tangent = |i| {
                    let m = h * spline_slope(self.points, i);
                    if m.is_finite() {
                        m
                    } else {
                        0.0
                    }
                };
                let m0 = tangent(i);
                let m1 = tangent(i + 1);
                let t2 = t * t;
                let t3 = t2 * t;
                // Cubic Hermite basis functions
                let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
                let h10 = t3 - 2.0 * t2 + t;
                let h01 = -2.0 * t3 + 3.0 * t2;
                let h11 = t3 - t2;
                Point2D::new(p0.x + t * h, h00 * p0.y + h10 * m0 + h01 * p1.y + h11 * m1)
            }
            InterpolationType::CatmullRom => {
                let p1 = self.points[i];
                let mut p0 = match i.checked_sub(1) {
                    Some(before) => self.points[before],
                    None if self.closed => self.points[self.points.len() - 1],
                    None => p1,
                };
                let p2 = self.point_after(1);
                let mut p3 = self.point_after(2);
                // The basis functions below have the tangents (p2 - p0) / 2
                // and (p3 - p1) / 2. For another tension, move the outer
                // points so that they become (1 - tension) times the distance.
                if self.tension != 0.5 {
                    let k = 2.0 * self.tension - 1.0;
                    p0 = Point2D::new(p0.x + k * (p2.x - p0.x), p0.y + k * (p2.y - p0.y));
                    p3 = Point2D::new(p3.x + k * (p1.x - p3.x), p3.y + k * (p1.y - p3.y));
                }
                let t2 = t * t;
                let t3 = t2 * t;
                let x = 0.5
                    * ((2.0 * p1.x)
                        + (-p0.x + p2.x) * t
                        + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                        + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
                let y = 0.5
                    * ((2.0 * p1.y)
                        + (-p0.y + p2.y) * t
                        + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                        + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
                Point2D::new(x, y)
            }
            InterpolationType::Bezier => {
                let p1 = self.points[i];
                let p2 = self.point_after(1);
                // An open curve has no neighbour before its first and after
                // its last point.
                let p0 = match i.checked_sub(1) {
                    Some(before) => Some(self.points[before]),
                    None if self.closed => self.points.last().copied(),
                    None => None,
                };
                let p3 = if self.closed || i + 2 < self.points.len() {
                    Some(self.point_after(2))
                } else {
                    None
                };
                let axis = |p0: Option<f32>, p1, p2, p3: Option<f32>| {
                    bezier_coordinate([p0, p3], p1, p2, self.tension, t)
                };
                Point2D::new(
                    axis(p0.map(|p| p.x), p1.x, p2.x, p3.map(|p| p.x)),
                    axis(p0.map(|p| p.y), p1.y, p2.y, p3.map(|p| p.y)),
                )
            }
            InterpolationType::Linear => {
                let p0 = self.points[i];
                let p1 = self.point_after(1);
                Point2D::new(p0.x + t * (p1.x - p0.x), p0.y + t * (p1.y - p0.y))
            }
        }
    }
}

/// Neighbouring segments of the cubic spline whose lengths in x differ by more
/// than this factor have a limited slope between them, and the limit in units of
/// `step / long`; see [`spline_slope`].
const SPLINE_SLOPE_LIMIT: f32 = 8.0;

/// The factor between the lengths from which on the limit shrinks to 0.
const SPLINE_FADE_RATIO: f32 = 16.0;

/// Slope `dy/dx` of the cubic spline at `points[i]`, from its neighbours.
///
/// Inside, the three-point estimate for uneven spacing: the mean of the slopes
/// to both neighbours, each weighted with the distance to the other one. At
/// the ends, the slope to the only neighbour. A neighbour at the same x, or so
/// close that its slope is not finite, does not count; without any the slope
/// is 0.
///
/// The steep slope of a short segment would throw the curve far out of the data
/// in a long one beside it. The slope is therefore kept near that of the longer
/// segment, by the rule documented at [`InterpolationType::CubicSpline`]. The
/// three-point estimate differs from the longer segment's slope by at most
/// `step / short`, which is the limit `8 * step / long` when `short` is an eighth
/// of `long`: no jump there. The tangent over the longer segment is at most
/// `9 * step`, and the Hermite basis turns two tangents of at most `m` into a
/// bend of at most `m / 4`.
fn spline_slope(points: &[Point2D], i: usize) -> f32 {
    // Distance in x, step in y and slope between two points.
    let secant = |a: Point2D, b: Point2D| {
        let h = b.x - a.x;
        let slope = (b.y - a.y) / h;
        slope
            .is_finite()
            .then_some((h.abs(), (b.y - a.y).abs(), slope))
    };
    let before = if i > 0 {
        secant(points[i - 1], points[i])
    } else {
        None
    };
    let after = points.get(i + 1).and_then(|&next| secant(points[i], next));
    match (before, after) {
        (Some((h0, step0, s0)), Some((h1, step1, s1))) => {
            let slope = s0 + (s1 - s0) * (h0 / (h0 + h1));
            let (short, long, long_slope) = if h0 < h1 { (h0, h1, s1) } else { (h1, h0, s0) };
            let ratio = short / long;
            if ratio * SPLINE_SLOPE_LIMIT < 1.0 {
                let fade = (ratio * SPLINE_FADE_RATIO).min(1.0);
                let limit = SPLINE_SLOPE_LIMIT * fade * (step0.max(step1) / long);
                slope.clamp(long_slope - limit, long_slope + limit)
            } else {
                slope
            }
        }
        (Some((_, _, slope)), None) | (None, Some((_, _, slope))) => slope,
        (None, None) => 0.0,
    }
}

/// One coordinate of the Bezier segment from `p1` to `p2` at `t`;
/// `neighbours` are the points before `p1` and after `p2`, if there are any.
///
/// The rule is documented at [`InterpolationType::Bezier`].
fn bezier_coordinate(neighbours: [Option<f32>; 2], p1: f32, p2: f32, tension: f32, t: f32) -> f32 {
    let step = p2 - p1;
    let [m1, m2] = [
        neighbours[0].map_or(step, |p0| bezier_tangent(p1 - p0, step)),
        neighbours[1].map_or(step, |p3| bezier_tangent(step, p3 - p2)),
    ];
    // The cubic Bezier curve with the control points p1 + a / 3 and p2 - b / 3,
    // where a and b lead from `step` to the tangents by `tension`, written as
    // the straight line plus the bend.
    let s = 1.0 - t;
    let bend = s * t * (s * (m1 - step) - t * (m2 - step));
    let value = p1 + (t * step + tension * bend);
    // Rounding must not leave the segment either. A NaN stays one.
    let (low, high) = if p1 <= p2 { (p1, p2) } else { (p2, p1) };
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// Tangent between two steps of one coordinate: their mean, limited to twice
/// the smaller one, or 0 if they do not go the same way. Tangents of at most
/// three times the step keep a cubic segment monotone.
fn bezier_tangent(before: f32, after: f32) -> f32 {
    let mean = 0.5 * (before + after);
    if before > 0.0 && after > 0.0 {
        mean.min(2.0 * before).min(2.0 * after)
    } else if before < 0.0 && after < 0.0 {
        mean.max(2.0 * before).max(2.0 * after)
    } else {
        0.0
    }
}

impl Iterator for InterpolationIter<'_> {
    type Item = Point2D;

    fn next(&mut self) -> Option<Point2D> {
        let n = self.points.len();
        let (segments, end) = if self.closed { (n, 0) } else { (n - 1, n - 1) };
        loop {
            if self.seg >= segments {
                if self.finished {
                    return None;
                }
                self.finished = true;
                return Some(self.points[end]);
            }
            if self.j == 0 {
                self.j = 1;
                return Some(self.points[self.seg]);
            }
            if self.j < self.subdivisions {
                let t = self.j as f32 / self.subdivisions as f32;
                self.j += 1;
                return Some(self.interior(t));
            }
            self.seg += 1;
            self.j = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linear_interpolation() {
        let mut points = heapless::Vec::<Point2D, 16>::new();
        points.push(Point2D::new(0.0, 0.0)).unwrap();
        points.push(Point2D::new(1.0, 1.0)).unwrap();
        let config = InterpolationConfig {
            interpolation_type: InterpolationType::Linear,
            subdivisions: 4,
            ..Default::default()
        };

        let result = CurveInterpolator::interpolate(&points, &config).unwrap();
        assert!(result.len() > 2);
        assert_eq!(result[0], points[0]);
        assert_eq!(result[result.len() - 1], points[1]);
    }

    #[test]
    fn test_catmull_rom_interpolation() {
        let mut points = heapless::Vec::<Point2D, 16>::new();
        points.push(Point2D::new(0.0, 0.0)).unwrap();
        points.push(Point2D::new(1.0, 1.0)).unwrap();
        points.push(Point2D::new(2.0, 0.0)).unwrap();
        let config = InterpolationConfig {
            interpolation_type: InterpolationType::CatmullRom,
            subdivisions: 8,
            ..Default::default()
        };

        let result = CurveInterpolator::interpolate(&points, &config).unwrap();
        assert!(result.len() > points.len());
    }

    #[test]
    fn test_point_smoothing() {
        let mut points = heapless::Vec::<Point2D, 16>::new();
        points.push(Point2D::new(0.0, 0.0)).unwrap();
        points.push(Point2D::new(1.0, 10.0)).unwrap(); // Spike
        points.push(Point2D::new(2.0, 0.0)).unwrap();

        let smoothed = CurveInterpolator::smooth_point(&points, 1, 0.5).unwrap();
        assert!(smoothed.y < 10.0); // Should be smoothed down
        assert!(smoothed.y > 0.0); // But still positive
    }

    #[test]
    fn test_series_smoothing() {
        let mut points = heapless::Vec::<Point2D, 16>::new();
        points.push(Point2D::new(0.0, 0.0)).unwrap();
        points.push(Point2D::new(1.0, 10.0)).unwrap();
        points.push(Point2D::new(2.0, 0.0)).unwrap();
        points.push(Point2D::new(3.0, 10.0)).unwrap();
        points.push(Point2D::new(4.0, 0.0)).unwrap();

        let smoothed = CurveInterpolator::smooth_series(&points, 0.3, 2).unwrap();
        assert_eq!(smoothed.len(), points.len());

        // Check that spikes are reduced
        assert!(smoothed[1].y < points[1].y);
        assert!(smoothed[3].y < points[3].y);
    }

    fn series(n: usize) -> heapless::Vec<Point2D, 16> {
        let mut v = heapless::Vec::new();
        for i in 0..n {
            let x = i as f32 * 1.7 + 0.3;
            let y = ((i * 7 % 5) as f32 - 2.0) * 3.1 + i as f32 * 0.25;
            v.push(Point2D::new(x, y)).unwrap();
        }
        v
    }

    #[test]
    fn iter_matches_vec_functions() {
        let kinds = [
            InterpolationType::Linear,
            InterpolationType::CatmullRom,
            InterpolationType::Bezier,
        ];
        for kind in kinds {
            for (n, closed) in (2..=12).flat_map(|n| [(n, false), (n, true)]) {
                for subdivisions in [0u32, 1, 2, 3, 8, 16] {
                    let pts = series(n);
                    let config = InterpolationConfig {
                        interpolation_type: kind,
                        subdivisions,
                        tension: 0.7,
                        closed,
                    };
                    let expected = CurveInterpolator::interpolate(&pts, &config);
                    let it = InterpolationIter::new(&pts, &config).unwrap();
                    match expected {
                        Ok(v) => {
                            let mut count = 0;
                            for (a, b) in v.iter().zip(it.clone()) {
                                assert_eq!(a.x.to_bits(), b.x.to_bits());
                                assert_eq!(a.y.to_bits(), b.y.to_bits());
                                count += 1;
                            }
                            assert_eq!(count, v.len());
                            assert_eq!(it.count(), v.len());
                        }
                        Err(_) => {
                            // Vec result overflowed; the iterator has no limit.
                            assert!(it.count() > MAX_INTERPOLATED_POINTS);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn iter_rejects_bad_input() {
        let pts = series(5);
        let cubic = InterpolationConfig::default();
        assert!(InterpolationIter::new(&pts, &cubic).is_err());
        assert!(InterpolationIter::catmull_rom(&pts[..1], 4).is_err());
        assert_eq!(
            InterpolationIter::linear(&pts, 4).unwrap().count(),
            4 * 4 + 1
        );
    }

    #[test]
    fn iter_state_is_small() {
        assert!(core::mem::size_of::<InterpolationIter<'static>>() <= 48);
    }
}
