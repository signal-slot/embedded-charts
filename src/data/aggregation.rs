//! Data aggregation and downsampling for efficient chart rendering.
//!
//! This module provides efficient algorithms for reducing the number of data points
//! while preserving important characteristics of the data. This is crucial for:
//! - Large datasets that exceed display resolution
//! - Real-time streaming data that needs performance optimization
//! - Memory-constrained embedded environments
//! - Maintaining visual fidelity while reducing computational load
//!
//! # Aggregation Strategies
//!
//! Different strategies for combining multiple data points into a single representative point:
//!
//! ## Keeping Peaks and Troughs
//! No single strategy keeps both extremes of a group.
//! [`AggregationStrategy::MinMax`], despite its name, currently returns the same
//! point as [`AggregationStrategy::Max`], so the low values are lost. To keep
//! both, aggregate once with [`AggregationStrategy::Min`] and once with
//! [`AggregationStrategy::Max`]:
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::data::aggregation::*;
//!
//! let data = data_points![(0.0, 10.0), (1.0, 25.0), (2.0, 5.0), (3.0, 20.0)];
//! // Two groups of two points each
//! let config = AggregationConfig::new()
//!     .with_target_points(2)
//!     .with_preserve_endpoints(false);
//!
//! let min_config = config.clone().with_strategy(AggregationStrategy::Min);
//! let lows: StaticDataSeries<_, 8> = data.aggregate(&min_config)?;
//! let max_config = config.with_strategy(AggregationStrategy::Max);
//! let highs: StaticDataSeries<_, 8> = data.aggregate(&max_config)?;
//!
//! assert_eq!(lows.as_slice(), [Point2D::new(0.0, 10.0), Point2D::new(2.0, 5.0)]);
//! assert_eq!(highs.as_slice(), [Point2D::new(1.0, 25.0), Point2D::new(3.0, 20.0)]);
//! # Ok::<(), embedded_charts::error::DataError>(())
//! ```
//!
//! ## Statistical Aggregation
//! Uses statistical measures to represent groups of data points:
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::data::aggregation::*;
//!
//! let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 30.0), (3.0, 40.0)];
//! let config = AggregationConfig::new()
//!     .with_strategy(AggregationStrategy::Mean)
//!     .with_target_points(2);
//! let mean_aggregated: StaticDataSeries<_, 8> = data.aggregate(&config)?;
//! # Ok::<(), embedded_charts::error::DataError>(())
//! ```
//!
//! # Downsampling Algorithms
//!
//! ## Largest Triangle Three Buckets (LTTB)
//! Advanced algorithm that preserves visual characteristics:
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::data::aggregation::*;
//!
//! let data = data_points![(0.0, 10.0), (1.0, 25.0), (2.0, 5.0), (3.0, 20.0)];
//! let config = DownsamplingConfig::new()
//!     .with_max_points(50);
//! let downsampled: StaticDataSeries<_, 8> = data.downsample_lttb(&config)?;
//! # Ok::<(), embedded_charts::error::DataError>(())
//! ```
//!
//! ## Uniform Downsampling
//! Simple algorithm that takes evenly spaced points, by default including the
//! first and the last one:
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::data::aggregation::*;
//!
//! let data = data_points![(0.0, 10.0), (1.0, 25.0), (2.0, 5.0), (3.0, 20.0)];
//! let config = DownsamplingConfig::new()
//!     .with_max_points(2);
//! let downsampled: StaticDataSeries<_, 8> = data.downsample_uniform(&config)?;
//! # Ok::<(), embedded_charts::error::DataError>(())
//! ```
//!
//! # NaN and Infinite Values
//!
//! - `Max`, `Min` and `MinMax`, and the `min_*`/`max_*` fields of [`GroupStats`],
//!   ignore NaN. A group whose y values are all NaN gives its first point.
//! - `Mean`, and the `mean_*` fields of [`GroupStats`], are NaN for a group that
//!   contains a NaN in that coordinate.
//! - LTTB does not pick a point with a NaN or infinite coordinate while its
//!   bucket has a finite one that is not in the output yet, and leaves such
//!   points out of the average that it compares with. The first and the last point are kept as they are.
//! - `Median` does not ignore NaN: see [`AggregationStrategy::Median`].
//!
//! # Memory Efficiency
//!
//! All aggregation operates with bounded memory usage:
//! - Static allocation for intermediate calculations
//! - Configurable output capacity
//! - No heap allocation in no_std environments
//!
//! # Stability
//!
//! [`AggregationConfig`] and [`AggregationStrategy`] are `#[non_exhaustive]`, so
//! downstream crates cannot build the config with a struct literal or match the
//! enum without a wildcard arm. Use the constructors and add a `_ =>` arm:
//!
//! ```compile_fail,E0639
//! use embedded_charts::data::aggregation::{AggregationConfig, AggregationStrategy};
//!
//! let _config = AggregationConfig {
//!     strategy: AggregationStrategy::Mean,
//!     target_points: 10,
//!     preserve_endpoints: true,
//!     min_group_size: 2,
//! };
//! ```
//!
//! ```
//! use embedded_charts::data::aggregation::{AggregationConfig, AggregationStrategy};
//!
//! let config = AggregationConfig::new()
//!     .with_strategy(AggregationStrategy::Mean)
//!     .with_target_points(10);
//! assert_eq!(config.target_points, 10);
//! ```
//!
//! ```compile_fail,E0004
//! use embedded_charts::data::aggregation::AggregationStrategy;
//!
//! fn name(s: AggregationStrategy) -> &'static str {
//!     match s {
//!         AggregationStrategy::Mean => "mean",
//!         AggregationStrategy::Median => "median",
//!         AggregationStrategy::MinMax => "minmax",
//!         AggregationStrategy::First => "first",
//!         AggregationStrategy::Last => "last",
//!         AggregationStrategy::Max => "max",
//!         AggregationStrategy::Min => "min",
//!     }
//! }
//! ```
//!
//! ```
//! use embedded_charts::data::aggregation::AggregationStrategy;
//!
//! fn name(s: AggregationStrategy) -> &'static str {
//!     match s {
//!         AggregationStrategy::Mean => "mean",
//!         _ => "other",
//!     }
//! }
//! assert_eq!(name(AggregationStrategy::Mean), "mean");
//! ```

use crate::data::{DataPoint, DataSeries, StaticDataSeries};
use crate::error::{DataError, DataResult};

// Needed on bare metal; unused when some dependency links `std`, which makes the
// inherent `f32` methods visible (e.g. `--tests` with dev-dependencies).
#[cfg(not(feature = "std"))]
#[allow(unused_imports)]
use crate::math::f32ops::F32Ops;

/// Strategy for aggregating multiple data points into a single representative point
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AggregationStrategy {
    /// Take the mean (average) of X and Y coordinates; a NaN in one of them makes
    /// that coordinate of the result NaN
    Mean,
    /// Take the median of X and Y coordinates, each on its own
    ///
    /// The values are compared as `f32`, in the order of [`f32::total_cmp`].
    /// NaN is not ignored: it sorts above all numbers, or below them if its
    /// sign bit is set, and the median is NaN if the middle value, or one of
    /// the two middle values, is NaN.
    ///
    /// A coordinate type that holds more than an `f32`, such as a wrapper
    /// around `i32`, loses that precision here: values that round to the same
    /// `f32` count as equal. A group of odd size returns the first of the values
    /// equal to the middle one, which may not be the exact median; a group of
    /// even size calculates the midpoint in `f32`.
    Median,
    /// Currently the same as [`Self::Max`]: take the point with maximum Y value.
    /// Despite the name, the minimum is not kept. To keep both extremes,
    /// aggregate once with [`Self::Min`] and once with [`Self::Max`] (see the
    /// [module docs](self#keeping-peaks-and-troughs)).
    MinMax,
    /// Take the first point in each group
    First,
    /// Take the last point in each group
    Last,
    /// Take the point with maximum Y value, ignoring NaN (the last one of equal
    /// values; the first point if all are NaN)
    Max,
    /// Take the point with minimum Y value, ignoring NaN (the first one of equal
    /// values; the first point if all are NaN)
    Min,
}

/// Configuration for data aggregation operations
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct AggregationConfig {
    /// Strategy to use for combining data points
    pub strategy: AggregationStrategy,
    /// Target number of points after aggregation; 0 counts as 1
    ///
    /// With [`Self::preserve_endpoints`] on (the default) the output can hold up
    /// to two points more than this.
    pub target_points: usize,
    /// Whether to preserve first and last points exactly
    ///
    /// The two are added to the groups made from the points between them, so
    /// the output can hold more than [`Self::target_points`]: 10 points with a
    /// target of 5 give 6. A capacity of `target_points + 2` is always enough
    /// (3 for a target of 0).
    pub preserve_endpoints: bool,
    /// Minimum number of source points required for aggregation
    pub min_group_size: usize,
}

impl AggregationConfig {
    /// Creates a configuration with default values (same as [`Default::default`]).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `strategy`.
    #[must_use]
    pub fn with_strategy(mut self, strategy: AggregationStrategy) -> Self {
        self.strategy = strategy;
        self
    }

    /// Sets `target_points`. The output can hold more points than this, see
    /// [`Self::preserve_endpoints`](field@Self::preserve_endpoints).
    #[must_use]
    pub fn with_target_points(mut self, target_points: usize) -> Self {
        self.target_points = target_points;
        self
    }

    /// Sets `preserve_endpoints`.
    #[must_use]
    pub fn with_preserve_endpoints(mut self, preserve_endpoints: bool) -> Self {
        self.preserve_endpoints = preserve_endpoints;
        self
    }

    /// Sets `min_group_size`.
    #[must_use]
    pub fn with_min_group_size(mut self, min_group_size: usize) -> Self {
        self.min_group_size = min_group_size;
        self
    }
}

impl Default for AggregationConfig {
    fn default() -> Self {
        Self {
            strategy: AggregationStrategy::Mean,
            target_points: 100,
            preserve_endpoints: true,
            min_group_size: 1,
        }
    }
}

/// Configuration for downsampling operations
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DownsamplingConfig {
    /// Maximum number of points in the output; 0 gives an empty output
    pub max_points: usize,
    /// Whether to preserve first and last points exactly
    ///
    /// With `max_points` 1 only the first point is kept. When this is off,
    /// uniform downsampling takes every Nth point from the first one on and
    /// usually stops short of the last. LTTB always keeps the first point, and
    /// then leaves out the last one, so it returns one point fewer (with
    /// `max_points` 2 it returns the first and the last point either way).
    pub preserve_endpoints: bool,
    /// Threshold below which no downsampling is performed
    pub min_reduction_ratio: f32,
}

impl DownsamplingConfig {
    /// Creates a configuration with default values (same as [`Default::default`]).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `max_points`.
    #[must_use]
    pub fn with_max_points(mut self, max_points: usize) -> Self {
        self.max_points = max_points;
        self
    }

    /// Sets `preserve_endpoints`.
    #[must_use]
    pub fn with_preserve_endpoints(mut self, preserve_endpoints: bool) -> Self {
        self.preserve_endpoints = preserve_endpoints;
        self
    }

    /// Sets `min_reduction_ratio`.
    #[must_use]
    pub fn with_min_reduction_ratio(mut self, min_reduction_ratio: f32) -> Self {
        self.min_reduction_ratio = min_reduction_ratio;
        self
    }
}

impl Default for DownsamplingConfig {
    fn default() -> Self {
        Self {
            max_points: 1000,
            preserve_endpoints: true,
            min_reduction_ratio: 1.5, // Only downsample if reducing by at least 50%
        }
    }
}

/// Statistics calculated for a group of data points during aggregation
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct GroupStats<T: DataPoint> {
    /// Number of points in the group
    pub count: usize,
    /// Minimum X value, ignoring NaN; NaN if all values are NaN
    pub min_x: T::X,
    /// Maximum X value, ignoring NaN; NaN if all values are NaN
    pub max_x: T::X,
    /// Minimum Y value, ignoring NaN; NaN if all values are NaN
    pub min_y: T::Y,
    /// Maximum Y value, ignoring NaN; NaN if all values are NaN
    pub max_y: T::Y,
    /// Mean X value; NaN if any value is NaN
    pub mean_x: T::X,
    /// Mean Y value; NaN if any value is NaN
    pub mean_y: T::Y,
    /// First point in the group
    pub first: T,
    /// Last point in the group
    pub last: T,
}

/// Trait providing aggregation and downsampling capabilities for data series
pub trait DataAggregation: DataSeries {
    /// Aggregate data points using the specified strategy
    ///
    /// # Arguments
    /// * `config` - Configuration for the aggregation operation
    ///
    /// # Returns
    /// A new data series with aggregated points
    ///
    /// # Errors
    /// [`DataError::BufferFull`] if the output does not fit in `N` points. With
    /// [`AggregationConfig::preserve_endpoints`] on (the default) it can need
    /// up to two more than [`AggregationConfig::target_points`] (3 for a target
    /// of 0):
    ///
    /// ```
    /// use embedded_charts::prelude::*;
    /// use embedded_charts::data::aggregation::*;
    /// use embedded_charts::error::DataError;
    ///
    /// let mut data: StaticDataSeries<Point2D, 16> = StaticDataSeries::new();
    /// for i in 0..15 {
    ///     data.push(Point2D::new(i as f32, i as f32))?;
    /// }
    /// let config = AggregationConfig::new().with_target_points(5);
    ///
    /// // The first point, five groups and the last point
    /// let out: StaticDataSeries<_, 7> = data.aggregate(&config)?;
    /// assert_eq!(out.len(), 7);
    ///
    /// let too_small = data.aggregate::<6>(&config);
    /// assert_eq!(too_small.err(), Some(DataError::BufferFull));
    /// # Ok::<(), DataError>(())
    /// ```
    fn aggregate<const N: usize>(
        &self,
        config: &AggregationConfig,
    ) -> DataResult<StaticDataSeries<Self::Item, N>>;

    /// Downsample data using Largest Triangle Three Buckets algorithm
    ///
    /// This algorithm preserves the visual characteristics of the data better than
    /// simple uniform sampling by considering the area of triangles formed by
    /// adjacent points.
    ///
    /// # Arguments
    /// * `config` - Configuration for the downsampling operation
    ///
    /// # Returns
    /// A new data series with downsampled points
    fn downsample_lttb<const N: usize>(
        &self,
        config: &DownsamplingConfig,
    ) -> DataResult<StaticDataSeries<Self::Item, N>>;

    /// Downsample data using uniform sampling (evenly spaced points)
    ///
    /// With [`DownsamplingConfig::preserve_endpoints`] (the default) the output
    /// holds the first and the last point and evenly spaced points between
    /// them; without it, every Nth point starting at the first.
    ///
    /// # Arguments
    /// * `config` - Configuration for the downsampling operation
    ///
    /// # Returns
    /// A new data series with uniformly sampled points
    fn downsample_uniform<const N: usize>(
        &self,
        config: &DownsamplingConfig,
    ) -> DataResult<StaticDataSeries<Self::Item, N>>;

    /// Calculate statistics for a group of data points
    ///
    /// # Arguments
    /// * `points` - Slice of data points to analyze
    ///
    /// # Returns
    /// Statistics for the group of points
    fn calculate_group_stats(&self, points: &[Self::Item]) -> DataResult<GroupStats<Self::Item>>
    where
        Self::Item: Clone;
}

/// Implementation of aggregation for StaticDataSeries
impl<T, const M: usize> DataAggregation for StaticDataSeries<T, M>
where
    T: DataPoint + Clone + Copy,
    T::X: PartialOrd
        + Copy
        + core::ops::Add<Output = T::X>
        + core::ops::Div<f32, Output = T::X>
        + Into<f32>
        + From<f32>,
    T::Y: PartialOrd
        + Copy
        + core::ops::Add<Output = T::Y>
        + core::ops::Div<f32, Output = T::Y>
        + Into<f32>
        + From<f32>,
{
    fn aggregate<const N: usize>(
        &self,
        config: &AggregationConfig,
    ) -> DataResult<StaticDataSeries<T, N>> {
        let mut result = StaticDataSeries::new();
        self.aggregate_into(config, &mut result)?;
        Ok(result)
    }

    fn downsample_lttb<const N: usize>(
        &self,
        config: &DownsamplingConfig,
    ) -> DataResult<StaticDataSeries<T, N>> {
        let mut result = StaticDataSeries::new();
        self.downsample_lttb_into(config, &mut result)?;
        Ok(result)
    }

    fn downsample_uniform<const N: usize>(
        &self,
        config: &DownsamplingConfig,
    ) -> DataResult<StaticDataSeries<T, N>> {
        let mut result = StaticDataSeries::new();
        self.downsample_uniform_into(config, &mut result)?;
        Ok(result)
    }

    fn calculate_group_stats(&self, points: &[T]) -> DataResult<GroupStats<T>> {
        if points.is_empty() {
            return Err(DataError::InsufficientData);
        }

        let first = points[0];
        let last = points[points.len() - 1];

        let mut min_x = first.x();
        let mut max_x = first.x();
        let mut min_y = first.y();
        let mut max_y = first.y();

        let mut sum_x: f32 = first.x().into();
        let mut sum_y: f32 = first.y().into();

        for point in points.iter().skip(1) {
            let x = point.x();
            let y = point.y();

            if x < min_x || is_nan(min_x) {
                min_x = x;
            }
            if x > max_x || is_nan(max_x) {
                max_x = x;
            }
            if y < min_y || is_nan(min_y) {
                min_y = y;
            }
            if y > max_y || is_nan(max_y) {
                max_y = y;
            }

            sum_x += x.into();
            sum_y += y.into();
        }

        let count_f = points.len() as f32;
        let mut mean_x = sum_x / count_f;
        let mut mean_y = sum_y / count_f;
        if !sum_x.is_finite() {
            mean_x = mean_after_overflow(points, |p| p.x().into()).unwrap_or(mean_x);
        }
        if !sum_y.is_finite() {
            mean_y = mean_after_overflow(points, |p| p.y().into()).unwrap_or(mean_y);
        }

        Ok(GroupStats {
            count: points.len(),
            min_x,
            max_x,
            min_y,
            max_y,
            mean_x: T::X::from(mean_x),
            mean_y: T::Y::from(mean_y),
            first,
            last,
        })
    }
}

impl<T, const M: usize> StaticDataSeries<T, M>
where
    T: DataPoint + Clone + Copy,
    T::X: PartialOrd
        + Copy
        + core::ops::Add<Output = T::X>
        + core::ops::Div<f32, Output = T::X>
        + Into<f32>
        + From<f32>,
    T::Y: PartialOrd
        + Copy
        + core::ops::Add<Output = T::Y>
        + core::ops::Div<f32, Output = T::Y>
        + Into<f32>
        + From<f32>,
{
    /// Aggregate into a caller-owned series; `out` is cleared first.
    ///
    /// Same result as [`DataAggregation::aggregate`] without a by-value return.
    /// On error `out` holds the points written so far. For the capacity `N` that
    /// `out` needs, see [`AggregationConfig::preserve_endpoints`].
    pub fn aggregate_into<const N: usize>(
        &self,
        config: &AggregationConfig,
        out: &mut StaticDataSeries<T, N>,
    ) -> DataResult<()> {
        out.clear();
        if self.is_empty() {
            return Ok(());
        }

        if self.len() <= config.target_points {
            // No aggregation needed
            return self.copy_into(out);
        }

        let points = self.as_slice();

        // Calculate group size
        #[allow(clippy::manual_div_ceil)] // div_ceil requires Rust 1.73+
        let group_size =
            (self.len() + config.target_points.max(1) - 1) / config.target_points.max(1);
        let group_size = group_size.max(config.min_group_size);

        let mut i = 0;

        // Groups cover points[i..groups_end]
        let mut groups_end = points.len();

        // Handle first and last point specially if preserving endpoints
        if config.preserve_endpoints {
            out.push(points[0])?;
            i = 1;
            groups_end = (points.len() - 1).max(1);
        }

        // Process groups
        while i < groups_end {
            let end = i.saturating_add(group_size).min(groups_end);

            if i < end {
                let group = &points[i..end];
                if !group.is_empty() {
                    let aggregated_point = self.aggregate_group(group, config.strategy)?;
                    out.push(aggregated_point)?;
                }
            }

            i = end;
        }

        // The last point is in no group; a single point is already in `out`
        if config.preserve_endpoints && points.len() > 1 {
            out.push(points[points.len() - 1])?;
        }

        Ok(())
    }

    /// LTTB downsampling into a caller-owned series; `out` is cleared first.
    pub fn downsample_lttb_into<const N: usize>(
        &self,
        config: &DownsamplingConfig,
        out: &mut StaticDataSeries<T, N>,
    ) -> DataResult<()> {
        out.clear();
        if self.is_empty() {
            return Ok(());
        }

        let data_len = self.len();

        // Check if downsampling is needed
        if data_len <= config.max_points {
            return self.copy_into(out);
        }

        if config.max_points == 0 {
            return Ok(());
        }

        // Check reduction ratio
        let reduction_ratio = data_len as f32 / config.max_points as f32;
        if reduction_ratio < config.min_reduction_ratio {
            return self.copy_into(out);
        }

        let points = self.as_slice();

        // Always include first point
        out.push(points[0])?;

        if config.max_points <= 2 {
            // Include last point if we have room
            if config.max_points == 2 && points.len() > 1 {
                out.push(points[points.len() - 1])?;
            }
            return Ok(());
        }

        // Calculate bucket size for intermediate points
        let bucket_size = (data_len - 2) as f32 / (config.max_points - 2) as f32;
        let mut bucket_start = 1.0;
        let mut selected_idx = 0;

        // Process each bucket
        for _i in 1..(config.max_points - 1) {
            let bucket_end = bucket_start + bucket_size;
            // Neighbouring buckets can share a point; do not select it twice
            let start_idx = (bucket_start.floor() as usize).max(selected_idx + 1);
            #[cfg(feature = "std")]
            let end_idx = (bucket_end.ceil() as usize).min(data_len - 1);
            #[cfg(not(feature = "std"))]
            let end_idx = (bucket_end.ceil() as usize).min(data_len - 1);

            if start_idx >= end_idx {
                continue;
            }

            // Calculate average point of next bucket for triangle area calculation
            let next_bucket_start = bucket_end;
            let next_bucket_end = next_bucket_start + bucket_size;
            #[cfg(feature = "std")]
            let next_start_idx = next_bucket_start.floor() as usize;
            #[cfg(not(feature = "std"))]
            let next_start_idx = next_bucket_start.floor() as usize;
            #[cfg(feature = "std")]
            let next_end_idx = (next_bucket_end.ceil() as usize).min(data_len);
            #[cfg(not(feature = "std"))]
            let next_end_idx = (next_bucket_end.ceil() as usize).min(data_len);

            let next_bucket = if next_start_idx < next_end_idx && next_end_idx <= data_len {
                &points[next_start_idx..next_end_idx]
            } else {
                &points[data_len - 1..] // Use last point if no next bucket
            };

            // Without a finite candidate the first point of the bucket is kept
            let candidates = start_idx..end_idx;
            let first_idx = candidates
                .clone()
                .find(|&j| is_finite(&points[j]))
                .unwrap_or(start_idx);
            selected_idx = first_idx;

            // The triangles have the previous selected point as one corner and
            // the average of the next bucket as another. Points that are not
            // finite cannot be a corner:
            // - previous point: take the last finite one selected before it
            // - next bucket: take the first finite point after this bucket
            // - only one corner left, or none: compare how far the candidates
            //   lie above or below it (or the first candidate), which is the
            //   triangle with a horizontal side
            const HORIZONTAL: (f32, f32) = (1.0, 0.0);
            let previous = out.as_slice().iter().rev().find(|p| is_finite(*p));
            let mut later = points[end_idx..].iter().filter(|p| is_finite(*p));
            // `side_points`: the points whose average is the third corner
            let (corner, side_points): (T, &[T]) = match previous {
                Some(previous) if next_bucket.iter().any(is_finite) => (*previous, next_bucket),
                Some(previous) => (*previous, later.next().map_or(&[], core::slice::from_ref)),
                None => (later.next().copied().unwrap_or(points[first_idx]), &[]),
            };
            let side = Self::average_offset(&corner, side_points).unwrap_or(HORIZONTAL);

            // Find point in current bucket that forms largest triangle
            let mut max_area = -1.0;
            let mut overflowed = false;
            for j in candidates {
                if !is_finite(&points[j]) {
                    continue;
                }
                let area = Self::calculate_triangle_area(Self::offset(&corner, &points[j]), side);
                if !area.is_finite() {
                    // Something overflowed on the way
                    overflowed = true;
                    break;
                }
                if area > max_area {
                    max_area = area;
                    selected_idx = j;
                }
            }

            // The areas of this bucket cannot be compared if one overflowed,
            // or if all are tiny because products lost bits below the normal
            // range (not because the points are on a line): start again
            // without those limits
            if overflowed
                || max_area < MIN_RELIABLE_AREA
                    && Self::area_underflowed(&corner, &points[first_idx..end_idx], side)
            {
                selected_idx =
                    first_idx + largest_triangle(&corner, side_points, &points[first_idx..end_idx]);
            }

            out.push(points[selected_idx])?;
            bucket_start = bucket_end;
        }

        // Always include last point if preserving endpoints
        if config.preserve_endpoints && points.len() > 1 {
            out.push(points[points.len() - 1])?;
        }

        Ok(())
    }

    /// Uniform downsampling into a caller-owned series; `out` is cleared first.
    pub fn downsample_uniform_into<const N: usize>(
        &self,
        config: &DownsamplingConfig,
        out: &mut StaticDataSeries<T, N>,
    ) -> DataResult<()> {
        out.clear();
        if self.is_empty() {
            return Ok(());
        }

        let data_len = self.len();

        if data_len <= config.max_points {
            return self.copy_into(out);
        }

        let points = self.as_slice();

        if config.preserve_endpoints && config.max_points > 1 {
            // Point i is round(i * (len - 1) / (max_points - 1)). Stepping by
            // the quotient and carrying the remainder keeps this exact and
            // free of overflow; it ends on the last point.
            let intervals = config.max_points - 1;
            let step = (data_len - 1) / intervals;
            let remainder = (data_len - 1) % intervals;
            let mut idx = 0;
            let mut carry = intervals / 2;
            out.push(points[0])?;
            for _ in 0..intervals {
                idx += step;
                carry += remainder;
                if carry >= intervals {
                    carry -= intervals;
                    idx += 1;
                }
                out.push(points[idx])?;
            }
            return Ok(());
        }

        // Calculate step size
        let step = data_len as f32 / config.max_points as f32;
        let mut current: f32 = 0.0;

        for _ in 0..config.max_points {
            #[cfg(feature = "std")]
            let idx = (current.round() as usize).min(data_len - 1);
            #[cfg(not(feature = "std"))]
            let idx = (current.round() as usize).min(data_len - 1);
            out.push(points[idx])?;
            current += step;
        }

        Ok(())
    }

    /// Copy every point into `out` (used when no reduction is needed).
    fn copy_into<const N: usize>(&self, out: &mut StaticDataSeries<T, N>) -> DataResult<()> {
        for point in self.iter() {
            out.push(point)?;
        }
        Ok(())
    }

    /// Aggregate a group of points using the specified strategy
    fn aggregate_group(&self, points: &[T], strategy: AggregationStrategy) -> DataResult<T> {
        if points.is_empty() {
            return Err(DataError::InsufficientData);
        }

        match strategy {
            AggregationStrategy::Mean => {
                let stats = self.calculate_group_stats(points)?;
                Ok(T::new(stats.mean_x, stats.mean_y))
            }
            AggregationStrategy::Median => {
                Ok(T::new(median(points, |p| p.x()), median(points, |p| p.y())))
            }
            AggregationStrategy::MinMax => {
                // Same as `Max`: the highest point; the minimum is not kept
                Ok(extreme_y(points, |y, best| y >= best))
            }
            AggregationStrategy::First => Ok(points[0]),
            AggregationStrategy::Last => Ok(points[points.len() - 1]),
            AggregationStrategy::Max => Ok(extreme_y(points, |y, best| y >= best)),
            AggregationStrategy::Min => Ok(extreme_y(points, |y, best| y < best)),
        }
    }

    /// `point - origin` as `(dx, dy)`.
    fn offset(origin: &T, point: &T) -> (f32, f32) {
        let (ox, oy): (f32, f32) = (origin.x().into(), origin.y().into());
        let (x, y): (f32, f32) = (point.x().into(), point.y().into());
        (x - ox, y - oy)
    }

    /// Average of the finite points in `points`, as an offset from `origin`, for
    /// LTTB; `None` if there are none.
    ///
    /// Averaging the offsets instead of the coordinates keeps the sum small, so
    /// it stays accurate for points far from zero.
    fn average_offset(origin: &T, points: &[T]) -> Option<(f32, f32)> {
        let (mut sum_x, mut sum_y) = (0.0f32, 0.0f32);
        let mut count = 0usize;
        for point in points.iter().filter(|p| is_finite(*p)) {
            let (dx, dy) = Self::offset(origin, point);
            sum_x += dx;
            sum_y += dy;
            count += 1;
        }
        let n = count as f32;
        (count > 0).then_some((sum_x / n, sum_y / n))
    }

    /// Area of the triangle `a`, `b`, `c` for LTTB, with `b` and `c` given as
    /// offsets from `a`: half the cross product of the two sides.
    ///
    /// Working from offsets makes the result independent of where the triangle
    /// lies, up to the resolution of the coordinates themselves.
    fn calculate_triangle_area(b: (f32, f32), c: (f32, f32)) -> f32 {
        (b.0 * c.1 - c.0 * b.1).abs() * 0.5
    }

    /// Whether [`Self::calculate_triangle_area`] may have lost bits below the
    /// normal range for a point of `candidates`: one of its products is
    /// tiny although neither factor is zero.
    fn area_underflowed(corner: &T, candidates: &[T], side: (f32, f32)) -> bool {
        let lost = |p: f32, q: f32| p != 0.0 && q != 0.0 && (p * q).abs() < MIN_RELIABLE_AREA;
        // A point that is not finite needs no test: at worst it takes the
        // bucket to `largest_triangle`, which leaves it out
        candidates.iter().any(|point| {
            let (dx, dy) = Self::offset(corner, point);
            lost(dx, side.1) || lost(side.0, dy)
        })
    }
}

/// Whether a coordinate is NaN.
fn is_nan(value: impl Into<f32>) -> bool {
    value.into().is_nan()
}

/// Whether both coordinates are neither NaN nor infinite.
fn is_finite<T>(point: &T) -> bool
where
    T: DataPoint,
    T::X: Into<f32>,
    T::Y: Into<f32>,
{
    let (x, y): (f32, f32) = (point.x().into(), point.y().into());
    x.is_finite() && y.is_finite()
}

/// `(lo + hi) / 2`, also when the sum of two finite values overflows.
fn midpoint(lo: f32, hi: f32) -> f32 {
    let sum = lo + hi;
    if sum.is_finite() || !lo.is_finite() || !hi.is_finite() {
        sum / 2.0
    } else {
        // Exact: halving loses nothing in values this large
        lo / 2.0 + hi / 2.0
    }
}

/// 2^`exponent`, for exponents of normal numbers (-126 to 127).
fn pow2(exponent: i32) -> f32 {
    f32::from_bits(((exponent + 127) as u32) << 23)
}

/// How many powers of two to scale `count` finite values down by, so that
/// neither their sum nor the sum of their differences from another finite value
/// can overflow, rounding included.
fn headroom(count: usize) -> i32 {
    (usize::BITS - count.leading_zeros()) as i32 + 2
}

/// Mean of `key` over `points` for a group whose plain sum is not finite; `None`
/// if the plain result stands because the mean is NaN.
#[cold]
#[inline(never)]
fn mean_after_overflow<P>(points: &[P], key: fn(&P) -> f32) -> Option<f32> {
    let shift = headroom(points.len());
    let scale = pow2(-shift);
    let (mut min, mut max) = (f32::INFINITY, f32::NEG_INFINITY);
    let mut sum = 0.0;
    for value in points.iter().map(key) {
        if !value.is_finite() {
            // Only the values that are not finite count: the finite ones can
            // overflow to the opposite infinity and turn an infinite mean into NaN
            let sum: f32 = points.iter().map(key).filter(|v| !v.is_finite()).sum();
            return (!sum.is_nan()).then_some(sum);
        }
        min = min.min(value);
        max = max.max(value);
        sum += value * scale;
    }
    // Rounding can take the mean of values next to f32::MAX past all of them
    Some((sum / points.len() as f32 * pow2(shift)).max(min).min(max))
}

/// A number that is not negative, as `mantissa` * 2^`exponent` with a mantissa
/// from 1 to below 2, or [`Wide::ZERO`]: `f32` precision without its limits.
///
/// The derived order is that of the values, as the exponent comes first.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Wide {
    exponent: i32,
    mantissa: f32,
}

impl Wide {
    /// Its exponent is below that of any product of other values.
    const ZERO: Self = Self {
        exponent: -10_000,
        mantissa: 0.0,
    };

    /// |`value`| * 2^`exponent`, for a finite `value`.
    fn new(value: f32, exponent: i32) -> Self {
        let value = value.abs();
        if value == 0.0 {
            Self::ZERO
        } else if value < f32::MIN_POSITIVE {
            // Subnormal: make it normal first
            Self::new(value * pow2(24), exponent - 24)
        } else {
            let bits = value.to_bits();
            Self {
                exponent: exponent + (bits >> 23) as i32 - 127,
                mantissa: f32::from_bits(bits & 0x007f_ffff | 0x3f80_0000),
            }
        }
    }
}

/// A signed coordinate difference `value` * 2^`exponent`, with a finite `value`.
type WideOffset = (f32, i32);

/// `to - from` of two finite coordinates.
fn wide_offset(from: f32, to: f32) -> WideOffset {
    let offset = to - from;
    if offset.is_finite() {
        (offset, 0)
    } else {
        (to / 2.0 - from / 2.0, 1)
    }
}

/// Average offset of the finite points in `points` from `from`, in the
/// coordinate `key`. There must be such a point.
fn wide_average_offset<T>(from: f32, points: &[T], key: fn(&T) -> f32) -> WideOffset
where
    T: DataPoint,
    T::X: Into<f32>,
    T::Y: Into<f32>,
{
    let shift = headroom(points.len());
    let scale = pow2(-shift);
    let (mut sum, mut scaled_sum) = (0.0f32, 0.0f32);
    let mut count = 0usize;
    for value in points.iter().filter(|p| is_finite(*p)).map(key) {
        sum += value - from;
        scaled_sum += value * scale - from * scale;
        count += 1;
    }
    let n = count as f32;
    if sum.is_finite() {
        (sum / n, 0)
    } else {
        (scaled_sum / n, shift)
    }
}

/// |`b.0 * c.1 - c.0 * b.1`|, twice the area of a triangle with these sides.
fn wide_cross_product(b: (WideOffset, WideOffset), c: (WideOffset, WideOffset)) -> Wide {
    let product = |p: WideOffset, q: WideOffset| {
        let (wide_p, wide_q) = (Wide::new(p.0, p.1), Wide::new(q.0, q.1));
        let product = Wide::new(
            wide_p.mantissa * wide_q.mantissa,
            wide_p.exponent + wide_q.exponent,
        );
        (product, (p.0 < 0.0) != (q.0 < 0.0))
    };
    let (left, left_negative) = product(b.0, c.1);
    let (right, right_negative) = product(c.0, b.1);
    // Relative to the larger one, a product that is more than 2^126 times
    // smaller is lost in rounding anyway
    let exponent = left.exponent.max(right.exponent);
    let left = left.mantissa * pow2((left.exponent - exponent).max(-126));
    let right = right.mantissa * pow2((right.exponent - exponent).max(-126));
    if left_negative == right_negative {
        Wide::new(left - right, exponent)
    } else {
        Wide::new(left + right, exponent)
    }
}

/// Index of the point in `candidates` that forms the largest triangle with
/// `corner` and the average of `side_points`, or with a horizontal side if there
/// are none; the first one of equal areas. LTTB uses it when an `f32` overflows
/// or underflows.
///
/// The steps are those of the plain calculation with the same rounding, but
/// with an unlimited exponent. So points near the `f32` limit are selected as
/// the same points scaled down are, and small areas do not vanish either.
///
/// `corner` and the first candidate must be finite.
#[cold]
#[inline(never)]
fn largest_triangle<T>(corner: &T, side_points: &[T], candidates: &[T]) -> usize
where
    T: DataPoint,
    T::X: Into<f32>,
    T::Y: Into<f32>,
{
    let (x, y): (f32, f32) = (corner.x().into(), corner.y().into());
    let side = if side_points.is_empty() {
        ((1.0, 0), (0.0, 0))
    } else {
        (
            wide_average_offset(x, side_points, |p| p.x().into()),
            wide_average_offset(y, side_points, |p| p.y().into()),
        )
    };
    let mut largest = Wide::ZERO;
    let mut selected = 0;
    for (i, point) in candidates.iter().enumerate() {
        if !is_finite(point) {
            continue;
        }
        let offset = (
            wide_offset(x, point.x().into()),
            wide_offset(y, point.y().into()),
        );
        let area = wide_cross_product(offset, side);
        if area > largest {
            largest = area;
            selected = i;
        }
    }
    selected
}

/// The point whose y `beats` that of every earlier choice, ignoring NaN; the
/// first point if every y is NaN. `points` must not be empty.
///
/// `beats` decides which of several equal values wins: `>=` keeps the last one,
/// `<` the first one. It must be false when either value is NaN.
fn extreme_y<T>(points: &[T], beats: impl Fn(T::Y, T::Y) -> bool) -> T
where
    T: DataPoint + Copy,
    T::Y: Copy + Into<f32>,
{
    let mut best = points[0];
    for &point in &points[1..] {
        if beats(point.y(), best.y()) || is_nan(best.y()) && !is_nan(point.y()) {
            best = point;
        }
    }
    best
}

/// 2^-100. From here up, what a product loses below the normal range (at most
/// 2^-149) is far below the rounding of the area.
const MIN_RELIABLE_AREA: f32 = f32::from_bits(27 << 23);

/// Largest group whose median is selected in a copy of its keys on the stack
/// (4 bytes each); larger groups are searched in place.
const MEDIAN_BUFFER: usize = 56;

/// The median of the coordinate `get` over `points`, by the `f32` `total_cmp`
/// order: the middle one of an odd number of points (the first point's that has
/// that value), the midpoint of the middle two of an even number.
///
/// `points` must not be empty.
fn median<P, V>(points: &[P], get: fn(&P) -> V) -> V
where
    V: Copy + Into<f32> + From<f32>,
{
    if points.len() <= MEDIAN_BUFFER {
        median_in_buffer(points, get)
    } else {
        median_by_counting(points, get)
    }
}

/// [`median`] of at most [`MEDIAN_BUFFER`] points, in linear time on average.
///
/// Not inlined, so that only the median has the buffer on its stack.
#[inline(never)]
fn median_in_buffer<P, V>(points: &[P], get: fn(&P) -> V) -> V
where
    V: Copy + Into<f32> + From<f32>,
{
    let mut buffer = [0; MEDIAN_BUFFER];
    let keys = &mut buffer[..points.len()];
    for (key, point) in keys.iter_mut().zip(points) {
        *key = order_key(get(point).into());
    }
    let mid = keys.len() / 2;
    select(keys, mid);
    let upper = keys[mid];
    if keys.len() & 1 == 0 {
        // `select` leaves nothing larger than `upper` before it
        let lower = keys[..mid].iter().fold(i32::MIN, |max, &key| max.max(key));
        V::from(midpoint(from_order_key(lower), from_order_key(upper)))
    } else {
        // The point's own coordinate, which may hold more than its `f32`
        let mut values = points.iter().map(get);
        values
            .find(|&value| order_key(value.into()) == upper)
            .unwrap_or_else(|| get(&points[0]))
    }
}

/// An integer that orders as `f32::total_cmp` orders `value`.
fn order_key(value: f32) -> i32 {
    flip_negative(value.to_bits() as i32)
}

/// The value that [`order_key`] made `key` from, bit for bit.
fn from_order_key(key: i32) -> f32 {
    f32::from_bits(flip_negative(key) as u32)
}

/// Reverses the order of the negative numbers; its own inverse.
fn flip_negative(bits: i32) -> i32 {
    bits ^ ((bits >> 31) as u32 >> 1) as i32
}

/// Reorders `keys` so that `keys[k]` is what sorting would put there, with
/// nothing larger before it and nothing smaller after it (Wirth's selection).
/// `k` must be below `keys.len()`.
fn select(keys: &mut [i32], k: usize) {
    let (mut left, mut right) = (0, keys.len() - 1);
    while left < right {
        let pivot = keys[k];
        let (mut i, mut j) = (left, right);
        while i <= j {
            while keys[i] < pivot {
                i += 1;
            }
            while pivot < keys[j] {
                j -= 1;
            }
            if i <= j {
                keys.swap(i, j);
                i += 1;
                if j == 0 {
                    break;
                }
                j -= 1;
            }
        }
        if j < k {
            left = i;
        }
        if k < i {
            right = j;
        }
    }
}

/// [`median`] without a buffer, for a group of any size.
fn median_by_counting<P, V>(points: &[P], get: fn(&P) -> V) -> V
where
    V: Copy + Into<f32> + From<f32>,
{
    let kth = |k| get(&points[kth_smallest(points, k, |p| get(p).into())]);
    let mid = points.len() / 2;
    if points.len() & 1 == 0 {
        V::from(midpoint(kth(mid - 1).into(), kth(mid).into()))
    } else {
        kth(mid)
    }
}

/// Index of the `k`-th smallest (0-based) element of `points` under the `f32`
/// `total_cmp` order of `key`, i.e. the element a full sort would put at `k`.
///
/// Picks the candidate `c` with `count(< c) <= k < count(<= c)`; O(n^2)
/// comparisons, O(1) stack, no buffer. `k` must be below `points.len()`.
fn kth_smallest<P>(points: &[P], k: usize, key: impl Fn(&P) -> f32) -> usize {
    for (i, p) in points.iter().enumerate() {
        let c = key(p);
        let mut less = 0usize;
        let mut equal = 0usize;
        for q in points {
            match key(q).total_cmp(&c) {
                core::cmp::Ordering::Less => less += 1,
                core::cmp::Ordering::Equal => equal += 1,
                core::cmp::Ordering::Greater => {}
            }
        }
        if less <= k && k < less + equal {
            return i;
        }
    }
    // unreachable for k < len: some candidate always satisfies the condition
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::{Point2D, StaticDataSeries};

    /// Median selection of an ordinary group reads every coordinate a fixed
    /// number of times, not once per pair of points.
    #[test]
    fn median_of_an_ordinary_group_takes_linear_work() {
        use core::cell::Cell;

        fn read(point: &(f32, &Cell<usize>)) -> f32 {
            point.1.set(point.1.get() + 1);
            point.0
        }

        // Group sizes of 250 points reduced to 25 and to 5, and the limit
        for n in [9, 10, 49, 50, MEDIAN_BUFFER - 1, MEDIAN_BUFFER] {
            // ascending, descending, scrambled, all equal
            for (step, modulus) in [(1, 1009), (1008, 1009), (389, 1009), (0, 1009)] {
                let reads = Cell::new(0);
                let mut points = [(0.0, &reads); MEDIAN_BUFFER];
                for (i, point) in points.iter_mut().enumerate() {
                    point.0 = (i * step % modulus) as f32;
                }
                median(&points[..n], read);
                assert!(
                    reads.get() <= 2 * n + 1,
                    "{} reads for {n} points",
                    reads.get()
                );
            }
        }
    }

    #[test]
    fn test_aggregation_config_default() {
        let config = AggregationConfig::default();
        assert_eq!(config.strategy, AggregationStrategy::Mean);
        assert_eq!(config.target_points, 100);
        assert!(config.preserve_endpoints);
        assert_eq!(config.min_group_size, 1);
    }

    #[test]
    fn test_downsampling_config_default() {
        let config = DownsamplingConfig::default();
        assert_eq!(config.max_points, 1000);
        assert!(config.preserve_endpoints);
        assert_eq!(config.min_reduction_ratio, 1.5);
    }

    #[test]
    fn test_group_stats_calculation() {
        let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        series.push(Point2D::new(0.0, 10.0)).unwrap();
        series.push(Point2D::new(1.0, 20.0)).unwrap();
        series.push(Point2D::new(2.0, 5.0)).unwrap();

        let stats = series.calculate_group_stats(series.as_slice()).unwrap();

        assert_eq!(stats.count, 3);
        assert_eq!(stats.min_x, 0.0);
        assert_eq!(stats.max_x, 2.0);
        assert_eq!(stats.min_y, 5.0);
        assert_eq!(stats.max_y, 20.0);
        assert_eq!(stats.first.x(), 0.0);
        assert_eq!(stats.last.x(), 2.0);
    }

    #[test]
    fn test_mean_aggregation() {
        let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        series.push(Point2D::new(0.0, 10.0)).unwrap();
        series.push(Point2D::new(1.0, 20.0)).unwrap();
        series.push(Point2D::new(2.0, 30.0)).unwrap();
        series.push(Point2D::new(3.0, 40.0)).unwrap();

        let config = AggregationConfig::new()
            .with_strategy(AggregationStrategy::Mean)
            .with_target_points(2)
            .with_preserve_endpoints(false)
            .with_min_group_size(1);

        let aggregated: StaticDataSeries<Point2D, 256> = series.aggregate(&config).unwrap();
        assert_eq!(aggregated.len(), 2);

        // First group: (0,10) and (1,20) -> mean should be (0.5, 15)
        let first = aggregated.get(0).unwrap();
        assert_eq!(first.x(), 0.5);
        assert_eq!(first.y(), 15.0);

        // Second group: (2,30) and (3,40) -> mean should be (2.5, 35)
        let second = aggregated.get(1).unwrap();
        assert_eq!(second.x(), 2.5);
        assert_eq!(second.y(), 35.0);
    }

    #[test]
    fn test_uniform_downsampling() {
        let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        for i in 0..10 {
            series
                .push(Point2D::new(i as f32, (i * 10) as f32))
                .unwrap();
        }

        let config = DownsamplingConfig::new()
            .with_max_points(5)
            .with_preserve_endpoints(true)
            .with_min_reduction_ratio(1.0);

        let downsampled: StaticDataSeries<Point2D, 256> =
            series.downsample_uniform(&config).unwrap();
        assert_eq!(downsampled.len(), 5);
    }

    #[test]
    fn test_no_aggregation_when_not_needed() {
        let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        series.push(Point2D::new(0.0, 10.0)).unwrap();
        series.push(Point2D::new(1.0, 20.0)).unwrap();

        let config = AggregationConfig::new().with_target_points(5); // More than we have

        let aggregated: StaticDataSeries<Point2D, 256> = series.aggregate(&config).unwrap();
        assert_eq!(aggregated.len(), 2); // Should be unchanged
        assert_eq!(aggregated.get(0).unwrap().x(), 0.0);
        assert_eq!(aggregated.get(1).unwrap().x(), 1.0);
    }
}
