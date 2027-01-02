//! Scatter chart implementation.
//!
//! This module provides scatter chart functionality for plotting discrete data points
//! with various shapes, sizes, and colors. Supports bubble charts with size mapping
//! and collision detection for large datasets.

use crate::axes::traits::Axis;
use crate::chart::traits::AxisChart;
use crate::chart::traits::{shortened_title, Chart, ChartBuilder, ChartConfig, Margins};
use crate::data::bounds::calculate_bounds;
use crate::data::{DataBounds, DataPoint, DataSeries};
use crate::error::{ChartError, ChartResult};
use crate::math::{Math, NumericConversion};
use embedded_graphics::{
    draw_target::DrawTarget,
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle, Rectangle},
};
use heapless::Vec;

/// Scatter chart implementation for plotting discrete data points
///
/// # Plot area
///
/// Points, grid and axes are placed in the viewport minus the margins of the
/// config passed to [`Chart::draw`]. The margins stored in the chart
/// ([`ScatterChartBuilder::margins`], [`ScatterChart::set_config`]) only take
/// effect when that stored config is the one passed to `draw`. If the margins
/// leave a plot area of zero width or height, only the background is drawn.
///
/// Nothing is drawn outside the viewport: markers, borders, connection lines,
/// axes, labels and grid lines that reach past it are cut off there.
///
/// # Points without a place in the plot area
///
/// A marker is left out if its x or y is NaN or infinite, or outside the range
/// of the axis set for that coordinate
/// ([`ScatterChartBuilder::with_x_axis`], [`ScatterChartBuilder::with_y_axis`]).
/// A value exactly on a limit is drawn. A left-out point takes no part in
/// collision detection.
///
/// A coordinate without an axis is scaled to the data: to all points whose x
/// and y are both finite, including any that are outside the range of the
/// other axis.
///
/// An axis whose minimum is greater than its maximum is reversed: its minimum
/// stays at the left (or bottom), so markers and connection lines are mirrored.
/// On an axis of zero width everything is in the middle.
/// The ticks and labels that a reversed [`crate::axes::LinearAxis`] draws itself
/// are not mirrored.
///
/// Connection lines break at a point with a NaN or infinite coordinate. A
/// segment to a point outside the axis ranges keeps its slope and ends at the
/// edge of the plot area; a segment between two such points is drawn where it
/// crosses the plot area.
#[derive(Debug)]
pub struct ScatterChart<C: PixelColor> {
    style: ScatterChartStyle<C>,
    config: ChartConfig<C>,
    grid: Option<crate::grid::GridSystem<C>>,
    x_axis: Option<crate::axes::LinearAxis<f32, C>>,
    y_axis: Option<crate::axes::LinearAxis<f32, C>>,
}

/// Largest marker size (diameter in pixels) that is drawn.
const MAX_MARKER_SIZE: u32 = 512;

/// Smallest size drawn from [`STAR_VERTICES`]; smaller stars use a fallback.
const MIN_STAR_SIZE: u32 = 5;

/// Units of the star geometry per half pixel, and per half marker size.
const STAR_UNIT: i32 = 1024;

/// Height of the star's centre below the top of its box, in [`STAR_UNIT`]s per
/// half marker size. Below the middle, because the feet do not reach down as
/// far as the tip reaches up.
const STAR_CENTER_Y: i32 = 1132;

/// Right half of the star's outline from the tip down to the crotch, relative
/// to the star's centre, in [`STAR_UNIT`]s per half marker size.
///
/// Outer and inner vertices alternate every 36 degrees. The inner radius is
/// 0.45 of the outer one: the 0.38 of a pentagram makes the arms and legs too
/// thin at marker sizes. `x` and `y` are scaled so that the star fills its box.
/// The first and last vertex are on the axis; mirroring the four others gives
/// the ten vertices of the star.
const STAR_VERTICES: [(i32, i32); 6] = [
    (0, -STAR_CENTER_Y),
    (285, -412),
    (STAR_UNIT, -350),
    (461, 157),
    (633, 916),
    (0, 509),
];

/// How much smaller, in 1/16 px, the star gets per pixel of inset. Every edge
/// is 0.202 x size away from the centre, so an inset of 1 px is the same star
/// at 1 / 0.202 px less size.
const STAR_INSET_SCALE: i32 = 79;

/// The fill of a star shows from this many times the border width.
const STAR_FILL_FACTOR: u32 = 5;

/// Style configuration for scatter charts
#[derive(Debug, Clone)]
pub struct ScatterChartStyle<C: PixelColor> {
    /// Default point style
    pub point_style: PointStyle<C>,
    /// Whether to enable size mapping for bubble charts
    pub size_mapping: Option<SizeMapping>,
    /// Whether to enable color mapping
    pub color_mapping: Option<ColorMapping<C>>,
    /// Collision detection settings
    pub collision_detection: CollisionSettings,
    /// Whether to show connecting lines between points, in data order and
    /// under the markers. Lines appear only if
    /// [`ScatterChartStyle::connection_style`] is set as well.
    pub show_connections: bool,
    /// Connection line style. Has no effect while
    /// [`ScatterChartStyle::show_connections`] is `false`;
    /// [`ScatterChartBuilder::with_connections`] sets both.
    pub connection_style: Option<ConnectionStyle<C>>,
    /// Anti-aliased circular markers (requires the `anti-aliasing` feature).
    ///
    /// When set, [`PointShape::Circle`] markers and their borders are drawn
    /// with per-pixel coverage blended against the configured background
    /// color. Other shapes and connection lines are unchanged. See
    /// [`crate::render::aa::AntiAlias`].
    #[cfg(feature = "anti-aliasing")]
    pub anti_alias: Option<crate::render::aa::AntiAlias<C>>,
}

/// Style configuration for individual points
#[derive(Debug, Clone, Copy)]
pub struct PointStyle<C: PixelColor> {
    /// Shape of the point
    pub shape: PointShape,
    /// Size of the point in pixels. Markers are drawn at most 512 pixels
    /// large; collision detection uses the size as given.
    pub size: u32,
    /// Color of the point
    pub color: C,
    /// Border style for the point.
    ///
    /// On [`PointShape::Circle`] and [`PointShape::Square`] it outlines the
    /// shape, and on [`PointShape::Star`] it follows the outline as described
    /// there. On [`PointShape::Diamond`], [`PointShape::Triangle`],
    /// [`PointShape::Cross`] and [`PointShape::X`] it does **not** follow the
    /// shape: it is a circle outline of the marker's size around the marker's
    /// centre (the corners of a triangle and the ends of an X reach outside
    /// it).
    pub border: Option<BorderStyle<C>>,
    /// Fill opacity (0.0 = transparent, 1.0 = opaque).
    ///
    /// **Not implemented:** this value is never read; every marker is drawn
    /// opaque.
    pub opacity: f32,
}

/// Border style for points
#[derive(Debug, Clone, Copy)]
pub struct BorderStyle<C: PixelColor> {
    /// Border color
    pub color: C,
    /// Border width in pixels, at most 512
    pub width: u32,
}

/// Connection line style
#[derive(Debug, Clone, Copy)]
pub struct ConnectionStyle<C: PixelColor> {
    /// Line color
    pub color: C,
    /// Line width in pixels, at most 512. A width of 0 draws no line.
    ///
    /// **Very wide lines are drawn thinner:** embedded-graphics would overflow
    /// on them. A segment of `length` pixels is at most `23170 / length - 1`
    /// pixels wide: 230 for 100 pixels, 71 for 320 pixels. A segment longer
    /// than 8192 pixels is not drawn at all.
    pub width: u32,
    /// Line pattern
    pub pattern: LinePattern,
}

/// Line pattern for connections
///
/// Dash and dot lengths are measured along the line, in pixels, and depend on
/// [`ConnectionStyle::width`] `w`; widths below 2 count as 2. The pattern runs
/// on from one segment to the next, so short segments do not each start with a
/// dash. It starts anew after a point with a NaN or infinite coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinePattern {
    /// Solid line
    Solid,
    /// Dashes of `3 * w` with gaps of `2 * w`: 6 and 4 pixels for widths up
    /// to 2
    Dashed,
    /// Dots of `w` with gaps of `w`: 2 and 2 pixels for widths up to 2
    Dotted,
}

/// Available point shapes for scatter plots
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointShape {
    /// Circular point
    Circle,
    /// Square point
    Square,
    /// Diamond point
    Diamond,
    /// Triangle point (pointing up)
    Triangle,
    /// Cross/plus point
    Cross,
    /// X-shaped point
    X,
    /// Five-pointed star, one tip pointing up
    ///
    /// The star fills the marker's `size` x `size` box (the one
    /// [`PointShape::Circle`] and [`PointShape::Square`] use) and is
    /// left-right symmetric in it. It is never anti-aliased.
    ///
    /// **Tiny sizes:** the outline needs at least 5 pixels. Sizes 3 and 4 draw
    /// a simplified star instead: a tip, one full-width row for the arms and
    /// two feet in the bottom corners. Sizes 1 and 2 have no room for a shape
    /// and draw a filled square; size 0 draws nothing.
    ///
    /// **Border:** it follows the star's outline and is drawn inside the box,
    /// so the marker does not grow. The arms are thin, so a border uses up the
    /// fill quickly: the fill colour shows only when `size` is at least 5 times
    /// the border width (from size 5 for a width of 1, from size 10 for a width
    /// of 2). Below that the whole star is drawn in the border colour. A border
    /// of width 0 changes nothing.
    Star,
}

/// Size mapping configuration for bubble charts
#[derive(Debug, Clone, Copy)]
pub struct SizeMapping {
    /// Minimum point size
    pub min_size: u32,
    /// Maximum point size
    pub max_size: u32,
    /// Size scaling function
    pub scaling: SizeScaling,
}

/// Size scaling functions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeScaling {
    /// Linear scaling
    Linear,
    /// Square root scaling (better for area representation)
    SquareRoot,
    /// Logarithmic scaling
    Logarithmic,
}

/// Color mapping configuration
#[derive(Debug, Clone)]
pub struct ColorMapping<C: PixelColor> {
    /// Color palette for mapping
    pub colors: Vec<C, 16>,
    /// Mapping strategy
    pub strategy: ColorMappingStrategy,
}

/// Color mapping strategies
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMappingStrategy {
    /// Map based on Y value
    ValueBased,
    /// Map based on data point index
    IndexBased,
    /// Map based on distance from the origin (0, 0): the first color at the
    /// origin, the last one for the farthest point of the data. All points
    /// whose x and y are finite count, also those outside an axis range.
    DistanceBased,
}

/// Collision detection settings
#[derive(Debug, Clone, Copy)]
pub struct CollisionSettings {
    /// Whether collision detection is enabled
    pub enabled: bool,
    /// Minimum distance between points to avoid overlap.
    ///
    /// [`CollisionStrategy::Offset`] also moves a colliding point by this many
    /// pixels on each axis, keeping its centre in the plot area.
    pub min_distance: u32,
    /// Strategy for handling collisions
    pub strategy: CollisionStrategy,
}

/// Collision handling strategies
///
/// Points are taken in data order. A point collides with one already accepted
/// if their centres are closer than half the sum of their sizes plus
/// [`CollisionSettings::min_distance`]. Nothing happens unless
/// [`CollisionSettings::enabled`] is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionStrategy {
    /// Hide overlapping points
    Hide,
    /// Move an overlapping point once, by
    /// [`CollisionSettings::min_distance`] pixels to the right and the same
    /// downwards.
    ///
    /// The centre of the moved point stays inside the plot area. Each axis is
    /// treated on its own: if moving right (or down) would leave the area, the
    /// point moves that far left (or up) instead, and if neither direction
    /// fits it is put on the right (or bottom) edge. In an empty plot area it
    /// does not move along the empty axis. The marker may still reach past the
    /// edge by its radius, as unmoved markers do. Overlap is not checked again:
    /// the moved point may still overlap others.
    Offset,
    /// **Merging is not implemented:** behaves exactly like
    /// [`CollisionStrategy::Hide`].
    Merge,
    /// Show all points (no collision handling)
    None,
}

/// Builder for scatter charts
#[derive(Debug)]
pub struct ScatterChartBuilder<C: PixelColor> {
    style: ScatterChartStyle<C>,
    config: ChartConfig<C>,
    grid: Option<crate::grid::GridSystem<C>>,
    x_axis: Option<crate::axes::LinearAxis<f32, C>>,
    y_axis: Option<crate::axes::LinearAxis<f32, C>>,
}

impl<C: PixelColor> ScatterChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new scatter chart with default styling
    pub fn new() -> Self {
        Self {
            style: ScatterChartStyle::default(),
            config: ChartConfig::default(),
            grid: None,
            x_axis: None,
            y_axis: None,
        }
    }

    /// Create a builder for configuring the scatter chart
    pub fn builder() -> ScatterChartBuilder<C> {
        ScatterChartBuilder::new()
    }

    /// Set the scatter chart style
    pub fn set_style(&mut self, style: ScatterChartStyle<C>) {
        self.style = style;
    }

    /// Get the current scatter chart style
    pub fn style(&self) -> &ScatterChartStyle<C> {
        &self.style
    }

    /// Set the chart configuration
    pub fn set_config(&mut self, config: ChartConfig<C>) {
        self.config = config;
    }

    /// Get the chart configuration
    pub fn config(&self) -> &ChartConfig<C> {
        &self.config
    }

    /// Set the grid system
    pub fn set_grid(&mut self, grid: Option<crate::grid::GridSystem<C>>) {
        self.grid = grid;
    }

    /// Get the grid system
    pub fn grid(&self) -> Option<&crate::grid::GridSystem<C>> {
        self.grid.as_ref()
    }

    /// Range of the X axis and of the Y axis, smaller end first, where an
    /// axis is set
    fn axis_ranges(&self) -> [Option<(f32, f32)>; 2] {
        let sorted = |min: f32, max: f32| if min > max { (max, min) } else { (min, max) };
        [
            self.x_axis.as_ref().map(|a| sorted(a.min(), a.max())),
            self.y_axis.as_ref().map(|a| sorted(a.min(), a.max())),
        ]
    }

    /// Whether finite data coordinates are inside the axis ranges
    fn in_axis_ranges(&self, (x, y): (f32, f32)) -> bool {
        let inside = |v: f32, range: Option<(f32, f32)>| {
            // Written so that a NaN axis limit excludes nothing.
            range.is_none_or(|(lo, hi)| !(v < lo || v > hi))
        };
        let [x_range, y_range] = self.axis_ranges();
        inside(x, x_range) && inside(y, y_range)
    }

    /// The part of the segment from `a` to `b` that is inside the axis ranges,
    /// in data coordinates and in the same direction.
    fn clip_segment(&self, a: (f32, f32), b: (f32, f32)) -> Option<[(f32, f32); 2]> {
        // Measure from the end nearer to the plot (one inside it, else the one
        // with the smaller values): from a far-away end, rounding would swallow
        // the difference.
        let magnitude = |p: (f32, f32)| p.0.abs().max(p.1.abs());
        let swapped =
            !self.in_axis_ranges(a) && (self.in_axis_ranges(b) || magnitude(b) < magnitude(a));
        let (from, to) = if swapped { (b, a) } else { (a, b) };

        // `f64`, so that the difference of two finite `f32` cannot overflow.
        let start = [from.0 as f64, from.1 as f64];
        let delta = [to.0 as f64 - start[0], to.1 as f64 - start[1]];
        let ranges = self.axis_ranges();
        let (mut enter, mut leave) = (0.0f64, 1.0f64);
        for axis in 0..2 {
            let Some((lo, hi)) = ranges[axis] else {
                continue;
            };
            let (lo, hi) = (lo as f64, hi as f64);
            if delta[axis] == 0.0 {
                if start[axis] < lo || start[axis] > hi {
                    return None;
                }
                continue;
            }
            let t_lo = (lo - start[axis]) / delta[axis];
            let t_hi = (hi - start[axis]) / delta[axis];
            let (near, far) = if delta[axis] > 0.0 {
                (t_lo, t_hi)
            } else {
                (t_hi, t_lo)
            };
            enter = enter.max(near);
            leave = leave.min(far);
        }
        if enter > leave {
            return None;
        }

        let at = |t: f64| {
            let coordinate = |axis: usize| {
                let v = (start[axis] + t * delta[axis]) as f32;
                // Rounding must not leave the range.
                ranges[axis].map_or(v, |(lo, hi)| v.max(lo).min(hi))
            };
            (coordinate(0), coordinate(1))
        };
        let [first, last] = [at(enter), at(leave)];
        Some(if swapped {
            [last, first]
        } else {
            [first, last]
        })
    }

    /// Transform data coordinates to screen coordinates
    fn transform_point<X, Y>(
        &self,
        (data_x, data_y): (f32, f32),
        data_bounds: &DataBounds<X, Y>,
        draw_area: Rectangle,
    ) -> Point
    where
        X: Into<f32> + Copy + PartialOrd,
        Y: Into<f32> + Copy + PartialOrd,
    {
        // Use axis ranges if available, otherwise fall back to data bounds
        let (min_x, max_x) = if let Some(ref x_axis) = self.x_axis {
            (x_axis.min(), x_axis.max())
        } else {
            (data_bounds.min_x.into(), data_bounds.max_x.into())
        };

        let (min_y, max_y) = if let Some(ref y_axis) = self.y_axis {
            (y_axis.min(), y_axis.max())
        } else {
            (data_bounds.min_y.into(), data_bounds.max_y.into())
        };

        // Position between the ends of the range, 0 to 1. On a reversed axis
        // (min > max) both differences are negative, which mirrors it. A range
        // of zero width (or with a NaN limit) has only the middle.
        let normalize = |value: f32, min: f32, max: f32| {
            let width = max - min;
            if width == 0.0 || width.is_nan() {
                0.5
            } else {
                (value - min) / width
            }
        };
        let norm_x = normalize(data_x, min_x, max_x);
        let norm_y = normalize(data_y, min_y, max_y);

        // Transform to screen coordinates (Y is flipped), computed in `i64` so
        // a drawing area at the edge of the `i32` range cannot overflow, and
        // clamped to the drawing area.
        let left = draw_area.top_left.x as i64;
        let top = draw_area.top_left.y as i64;
        let width = draw_area.size.width as i64;
        let height = draw_area.size.height as i64;
        let screen_x = if width > 0 {
            let x = left + ((norm_x * (width as f32 - 1.0)) as i64).clamp(0, width);
            x.clamp(left, left + width - 1) as i32
        } else {
            draw_area.top_left.x
        };

        let screen_y = if height > 0 {
            let y = top + height - 1 - ((norm_y * (height as f32 - 1.0)) as i64).clamp(0, height);
            y.clamp(top, top + height - 1) as i32
        } else {
            draw_area.top_left.y
        };

        Point::new(screen_x, screen_y)
    }

    /// Calculate point size based on size mapping
    fn calculate_point_size<P>(&self, point: &P, data_bounds: &DataBounds<P::X, P::Y>) -> u32
    where
        P: DataPoint,
        P::Y: Into<f32> + Copy,
    {
        if let Some(size_mapping) = &self.style.size_mapping {
            let data_y: f32 = point.y().into();
            let min_y: f32 = data_bounds.min_y.into();
            let max_y: f32 = data_bounds.max_y.into();

            let norm_value = ratio_in_range(data_y, min_y, max_y);
            // Keep non-finite or out-of-range ratios out of the number backend
            // (fixed-point overflows on them).
            let norm_value = if norm_value.is_nan() {
                0.5
            } else {
                norm_value.clamp(0.0, 1.0)
            };

            let scaled_value = match size_mapping.scaling {
                SizeScaling::Linear => norm_value,
                SizeScaling::SquareRoot => {
                    let norm_num = norm_value.to_number();
                    f32::from_number(Math::sqrt(norm_num))
                }
                SizeScaling::Logarithmic => {
                    if norm_value > 0.0 {
                        let norm_num = norm_value.to_number();
                        let one_num = 1.0f32.to_number();
                        let numerator = Math::ln(one_num + norm_num);
                        let denominator = Math::ln(one_num + one_num);
                        // Converted first: an `integer-math` quotient loses the
                        // x1000 scale.
                        f32::from_number(numerator) / f32::from_number(denominator)
                    } else {
                        0.0
                    }
                }
            };

            // A reversed range (min > max) is read as the same range swapped.
            let (lo, hi) = if size_mapping.min_size <= size_mapping.max_size {
                (size_mapping.min_size, size_mapping.max_size)
            } else {
                (size_mapping.max_size, size_mapping.min_size)
            };
            let scaled_value = scaled_value.clamp(0.0, 1.0);
            lo.saturating_add((scaled_value * (hi - lo) as f32) as u32)
                .min(hi)
        } else {
            self.style.point_style.size
        }
    }

    /// The square of the largest distance of a finite point from the origin,
    /// which gets the last colour of [`ColorMappingStrategy::DistanceBased`].
    /// 0 for the other strategies, which do not need it.
    fn farthest_squared<P>(&self, data: &[P]) -> f64
    where
        P: DataPoint,
        P::X: Into<f32> + Copy,
        P::Y: Into<f32> + Copy,
    {
        let mapping = self.style.color_mapping.as_ref();
        if !mapping.is_some_and(|m| m.strategy == ColorMappingStrategy::DistanceBased) {
            return 0.0;
        }
        data.iter()
            .map(data_position)
            .filter(|&at| is_finite(at))
            .map(distance_squared)
            .fold(0.0, f64::max)
    }

    /// Calculate point color based on color mapping
    ///
    /// `farthest_squared` is the result of [`Self::farthest_squared`].
    fn calculate_point_color<P>(
        &self,
        point: &P,
        index: usize,
        data_bounds: &DataBounds<P::X, P::Y>,
        farthest_squared: f64,
    ) -> C
    where
        P: DataPoint,
        P::X: Into<f32> + Copy,
        P::Y: Into<f32> + Copy,
    {
        // An empty palette has nothing to map to: use the point colour.
        if let Some(color_mapping) = self
            .style
            .color_mapping
            .as_ref()
            .filter(|m| !m.colors.is_empty())
        {
            let color_index = match color_mapping.strategy {
                ColorMappingStrategy::ValueBased => {
                    let data_y: f32 = point.y().into();
                    let min_y: f32 = data_bounds.min_y.into();
                    let max_y: f32 = data_bounds.max_y.into();

                    // A NaN or out-of-range ratio still gives a palette index:
                    // the cast saturates and `min` caps it.
                    let norm_value = ratio_in_range(data_y, min_y, max_y);

                    ((norm_value * (color_mapping.colors.len() - 1) as f32) as usize)
                        .min(color_mapping.colors.len() - 1)
                }
                ColorMappingStrategy::IndexBased => index % color_mapping.colors.len(),
                ColorMappingStrategy::DistanceBased => {
                    // Colour `i` of `last` starts at `i / last` of the farthest
                    // distance. Comparing squares needs no square root, which
                    // is only approximate in some math backends.
                    let last = color_mapping.colors.len() - 1;
                    let squared = distance_squared(data_position(point));
                    let reached = |i: &usize| {
                        (i * i) as f64 * farthest_squared <= (last * last) as f64 * squared
                    };
                    if farthest_squared > 0.0 {
                        (1..=last).rev().find(reached).unwrap_or(0)
                    } else {
                        // Every point is at the origin.
                        0
                    }
                }
            };

            color_mapping.colors[color_index]
        } else {
            self.style.point_style.color
        }
    }

    /// Check for collision between two points
    fn check_collision(&self, p1: Point, p2: Point, size1: u32, size2: u32) -> bool {
        if !self.style.collision_detection.enabled {
            return false;
        }

        let dx = p1.x.abs_diff(p2.x);
        let dy = p1.y.abs_diff(p2.y);
        let min_distance = ((size1 as u64 + size2 as u64) / 2
            + self.style.collision_detection.min_distance as u64)
            .min(1 << 30);

        // Close points use the `Number` backend (its results are pinned by
        // `tests/scatter_collision_baseline.rs`); 20 keeps the squares inside
        // every backend (`integer-math` scales by 1000). Further apart,
        // compare squared distances in `u64`, which cannot overflow.
        if dx <= 20 && dy <= 20 {
            let dx_num = (dx as f32).to_number();
            let dy_num = (dy as f32).to_number();
            let distance_squared = dx_num * dx_num + dy_num * dy_num;
            let distance = f32::from_number(Math::sqrt(distance_squared)) as u32;
            (distance as u64) < min_distance
        } else {
            let (dx, dy) = (dx as u64, dy as u64);
            dx < min_distance
                && dy < min_distance
                && dx * dx + dy * dy < min_distance * min_distance
        }
    }

    /// Draw a single point with the specified style
    fn draw_point<D>(
        &self,
        center: Point,
        point_style: &PointStyle<C>,
        size: u32,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // Get the target's bounding box to ensure we don't draw outside
        let target_bounds = target.bounding_box();

        // Marker sizes are capped: a larger marker is never useful on an
        // embedded display and would overflow the coordinate arithmetic.
        let size = size.min(MAX_MARKER_SIZE);
        let radius = size / 2;

        // Check if the marker can reach the target. Half of a border is drawn
        // outside the marker's size (a star's is all inside, so a star just
        // outside the target may be drawn in vain).
        let border_width = point_style
            .border
            .map_or(0, |b| b.width.min(MAX_MARKER_SIZE)) as i64;
        let (cx, cy) = (center.x as i64, center.y as i64);
        let r = radius as i64 + border_width / 2;
        let (bx, by) = (
            target_bounds.top_left.x as i64,
            target_bounds.top_left.y as i64,
        );
        if cx < bx - r
            || cx >= bx + target_bounds.size.width as i64 + r
            || cy < by - r
            || cy >= by + target_bounds.size.height as i64 + r
        {
            // Point is outside the target bounds, skip drawing
            return Ok(());
        }
        // embedded-graphics doubles coordinates (`Circle::center_2x`) and adds
        // the marker extent without overflow checks: skip markers that are
        // not well inside the `i32` range.
        let extent = size as i64 + 2 * border_width + 4;
        const LIMIT: i64 = (i32::MAX / 4) as i64;
        if cx.abs() + extent > LIMIT || cy.abs() + extent > LIMIT {
            return Ok(());
        }

        #[cfg(feature = "anti-aliasing")]
        if let (Some(aa), PointShape::Circle) = (&self.style.anti_alias, point_style.shape) {
            return Self::draw_circle_anti_aliased(center, point_style, size, aa, target);
        }

        let fill_style = PrimitiveStyle::with_fill(point_style.color);

        match point_style.shape {
            PointShape::Circle => {
                Circle::new(
                    Point::new(center.x - radius as i32, center.y - radius as i32),
                    size,
                )
                .into_styled(fill_style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
            }
            PointShape::Square => {
                Rectangle::new(
                    Point::new(center.x - radius as i32, center.y - radius as i32),
                    Size::new(size, size),
                )
                .into_styled(fill_style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
            }
            PointShape::Diamond => {
                use crate::render::PrimitiveRenderer;
                use crate::style::FillStyle;

                let fill_style = FillStyle::solid(point_style.color);
                PrimitiveRenderer::draw_diamond(center, size, None, Some(&fill_style), target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
            PointShape::Triangle => {
                use crate::render::PrimitiveRenderer;
                use crate::style::FillStyle;

                let fill_style = FillStyle::solid(point_style.color);
                let half_size = size as i32 / 2;
                let p1 = Point::new(center.x, center.y - half_size);
                let p2 = Point::new(center.x - half_size, center.y + half_size);
                let p3 = Point::new(center.x + half_size, center.y + half_size);

                PrimitiveRenderer::draw_triangle(p1, p2, p3, None, Some(&fill_style), target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
            PointShape::Cross => {
                let stroke_style = PrimitiveStyle::with_stroke(point_style.color, 2);
                let half_size = radius as i32;

                // Vertical line
                Line::new(
                    Point::new(center.x, center.y - half_size),
                    Point::new(center.x, center.y + half_size),
                )
                .into_styled(stroke_style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;

                // Horizontal line
                Line::new(
                    Point::new(center.x - half_size, center.y),
                    Point::new(center.x + half_size, center.y),
                )
                .into_styled(stroke_style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
            }
            PointShape::X => {
                let stroke_style = PrimitiveStyle::with_stroke(point_style.color, 2);
                let half_size = radius as i32;

                // Diagonal line 1
                Line::new(
                    Point::new(center.x - half_size, center.y - half_size),
                    Point::new(center.x + half_size, center.y + half_size),
                )
                .into_styled(stroke_style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;

                // Diagonal line 2
                Line::new(
                    Point::new(center.x - half_size, center.y + half_size),
                    Point::new(center.x + half_size, center.y - half_size),
                )
                .into_styled(stroke_style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
            }
            PointShape::Star => {
                // Draws its own border, which follows the outline.
                return draw_star(center, point_style, size, target);
            }
        }

        // Draw border if specified
        if let Some(border) = &point_style.border {
            let border_style =
                PrimitiveStyle::with_stroke(border.color, border.width.min(MAX_MARKER_SIZE));
            match point_style.shape {
                PointShape::Circle => {
                    Circle::new(
                        Point::new(center.x - radius as i32, center.y - radius as i32),
                        size,
                    )
                    .into_styled(border_style)
                    .draw(target)
                    .map_err(|_| ChartError::RenderingError)?;
                }
                PointShape::Square => {
                    Rectangle::new(
                        Point::new(center.x - radius as i32, center.y - radius as i32),
                        Size::new(size, size),
                    )
                    .into_styled(border_style)
                    .draw(target)
                    .map_err(|_| ChartError::RenderingError)?;
                }
                _ => {
                    // For complex shapes, draw a simple circle border
                    Circle::new(
                        Point::new(center.x - radius as i32, center.y - radius as i32),
                        size,
                    )
                    .into_styled(border_style)
                    .draw(target)
                    .map_err(|_| ChartError::RenderingError)?;
                }
            }
        }

        Ok(())
    }

    /// Draw a circular marker and its border anti-aliased.
    ///
    /// The geometry matches the embedded-graphics `Circle` of diameter
    /// `size` (border drawn inside). The border is a disc of the border
    /// color, with the fill disc on top blended against the border color,
    /// so both edges blend against the right neighbour.
    #[cfg(feature = "anti-aliasing")]
    fn draw_circle_anti_aliased<D>(
        center: Point,
        point_style: &PointStyle<C>,
        size: u32,
        aa: &crate::render::aa::AntiAlias<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        use crate::render::aa::fill_aa_circle;

        if size == 0 {
            return Ok(());
        }
        // An even-sized embedded-graphics circle is centred between pixels.
        let shift = if size & 1 == 0 { -0.5 } else { 0.0 };
        let c = (center.x as f32 + shift, center.y as f32 + shift);
        let radius = size as f32 / 2.0;

        let mut fill_aa = *aa;
        let mut fill_radius = radius;
        if let Some(border) = &point_style.border {
            if border.width > 0 {
                fill_aa_circle(c, radius, border.color, aa, target)
                    .map_err(|_| ChartError::RenderingError)?;
                fill_aa = aa.with_background(border.color);
                fill_radius = radius - border.width as f32;
            }
        }
        if fill_radius > 0.0 {
            fill_aa_circle(c, fill_radius, point_style.color, &fill_aa, target)
                .map_err(|_| ChartError::RenderingError)?;
        }
        Ok(())
    }

    /// Draw one connection segment if its bounding box, widened by the stroke
    /// width, meets the target's bounding box
    fn draw_connection_segment<D>(
        p1: Point,
        p2: Point,
        line_style: PrimitiveStyle<C>,
        target_bounds: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // In `i64`, so that no coordinate or size can overflow. The whole
        // width is more than the stroke reaches to either side.
        let margin = line_style.stroke_width as i64;
        let meets = |a: i32, b: i32, start: i32, length: u32| {
            a.min(b) as i64 - margin < start as i64 + length as i64
                && a.max(b) as i64 + margin >= start as i64
        };
        let Rectangle { top_left, size } = target_bounds;
        if meets(p1.x, p2.x, top_left.x, size.width) && meets(p1.y, p2.y, top_left.y, size.height) {
            // embedded-graphics computes `(2 * width)^2 * length^2` in `i32`
            // for thick lines: skip segments too long for that, and thin the
            // stroke until the product fits.
            // Thick-line stepping also overflows next to `i32::MAX`.
            const LIMIT: u32 = (i32::MAX / 4) as u32;
            if [p1.x, p1.y, p2.x, p2.y]
                .iter()
                .any(|c| c.unsigned_abs() > LIMIT)
            {
                return Ok(());
            }
            let dx = p1.x as i64 - p2.x as i64;
            let dy = p1.y as i64 - p2.y as i64;
            let len2 = dx * dx + dy * dy;
            if len2 > 1 << 26 {
                return Ok(());
            }
            // Its stepping goes less than one width further than that product
            // before it stops, so what has to fit is the value for `width + 1`.
            let mut line_style = line_style;
            while line_style.stroke_width > 1
                && (2 * (line_style.stroke_width as i64 + 1)).pow(2) * len2 > i32::MAX as i64
            {
                line_style.stroke_width -= 1;
            }
            Line::new(p1, p2)
                .into_styled(line_style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
        }
        Ok(())
    }

    /// [`Self::draw_connection_segment`] with the gaps of a dash pattern left
    /// out. Returns the pattern's phase at the end of the segment.
    ///
    /// Kept out of line so that solid lines do not pay for its stack frame.
    #[inline(never)]
    fn draw_dashed_segment<D>(
        p1: Point,
        p2: Point,
        (dashes, phase): (Dashes, u32),
        line_style: PrimitiveStyle<C>,
        target_bounds: Rectangle,
        target: &mut D,
    ) -> ChartResult<u32>
    where
        D: DrawTarget<Color = C>,
    {
        let mut dashed = DashedSegment::new(target, p1, p2, dashes, phase);
        Self::draw_connection_segment(p1, p2, line_style, target_bounds, &mut dashed)?;
        Ok(dashed.end_phase())
    }

    /// Connection line style, if connections are enabled
    fn connection_line_style(&self) -> Option<PrimitiveStyle<C>> {
        if !self.style.show_connections {
            return None;
        }
        self.style
            .connection_style
            .as_ref()
            .map(|cs| PrimitiveStyle::with_stroke(cs.color, cs.width.min(MAX_MARKER_SIZE)))
    }

    /// Dash pattern of the connection lines; `None` for a solid line
    fn dashes(&self) -> Option<Dashes> {
        let style = self.style.connection_style.as_ref()?;
        let unit = style.width.clamp(2, MAX_MARKER_SIZE) * SUBPIXELS;
        let (on, off) = match style.pattern {
            LinePattern::Solid => return None,
            LinePattern::Dashed => (3 * unit, 2 * unit),
            LinePattern::Dotted => (unit, unit),
        };
        Some(Dashes {
            on,
            period: on + off,
        })
    }

    /// Whether the marker of a point is drawn
    fn has_marker<P>(&self, point: &P) -> bool
    where
        P: DataPoint,
        P::X: Into<f32> + Copy,
        P::Y: Into<f32> + Copy,
    {
        let at = data_position(point);
        is_finite(at) && self.in_axis_ranges(at)
    }

    /// Draw the connection lines through the data.
    ///
    /// `marker` gives the screen position of a point that has a marker, or
    /// `None` to run the line past it. It is called in data order.
    fn draw_connections<P, D>(
        &self,
        data: &[P],
        data_bounds: &DataBounds<P::X, P::Y>,
        draw_area: Rectangle,
        line_style: PrimitiveStyle<C>,
        mut marker: impl FnMut(usize, &P) -> Option<Point>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        P: DataPoint,
        P::X: Into<f32> + Copy + PartialOrd,
        P::Y: Into<f32> + Copy + PartialOrd,
        D: DrawTarget<Color = C>,
    {
        let target_bounds = target.bounding_box();
        let dashes = self.dashes();
        // Length of line drawn since its start or last break, modulo the
        // pattern's period.
        let mut phase = 0;
        // Data position of the last point the line went to, and its screen
        // position if it is inside the axis ranges.
        let mut previous: Option<((f32, f32), Option<Point>)> = None;
        for (index, point) in data.iter().enumerate() {
            let at = data_position(point);
            if !is_finite(at) {
                previous = None;
                phase = 0;
                continue;
            }
            let screen = if self.in_axis_ranges(at) {
                match marker(index, point) {
                    Some(screen) => Some(screen),
                    None => continue,
                }
            } else {
                None
            };
            if let Some((from, from_screen)) = previous {
                let ends = match (from_screen, screen) {
                    (Some(p0), Some(p1)) => Some((p0, p1)),
                    _ => self.clip_segment(from, at).map(|[c0, c1]| {
                        let edge = |c| self.transform_point(c, data_bounds, draw_area);
                        (
                            from_screen.unwrap_or_else(|| edge(c0)),
                            screen.unwrap_or_else(|| edge(c1)),
                        )
                    }),
                };
                if let Some((p0, p1)) = ends {
                    match dashes {
                        None => Self::draw_connection_segment(
                            p0,
                            p1,
                            line_style,
                            target_bounds,
                            target,
                        )?,
                        Some(dashes) => {
                            phase = Self::draw_dashed_segment(
                                p0,
                                p1,
                                (dashes, phase),
                                line_style,
                                target_bounds,
                                target,
                            )?
                        }
                    }
                }
            }
            previous = Some((at, screen));
        }
        Ok(())
    }

    /// Streaming draw path (no collision detection): every data point is
    /// transformed again per pass, so no intermediate buffer is needed.
    fn draw_streaming<P, D>(
        &self,
        data: &[P],
        data_bounds: &DataBounds<P::X, P::Y>,
        draw_area: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        P: DataPoint,
        P::X: Into<f32> + Copy + PartialOrd,
        P::Y: Into<f32> + Copy + PartialOrd,
        D: DrawTarget<Color = C>,
    {
        if let Some(line_style) = self.connection_line_style() {
            let marker = |_, point: &P| {
                Some(self.transform_point(data_position(point), data_bounds, draw_area))
            };
            self.draw_connections(data, data_bounds, draw_area, line_style, marker, target)?;
        }

        let farthest_squared = self.farthest_squared(data);
        for (index, point) in data.iter().copied().enumerate() {
            if !self.has_marker(&point) {
                continue;
            }
            let screen_point = self.transform_point(data_position(&point), data_bounds, draw_area);
            let point_size = self.calculate_point_size(&point, data_bounds);
            let mut point_style = self.style.point_style;
            point_style.color =
                self.calculate_point_color(&point, index, data_bounds, farthest_squared);
            self.draw_point(screen_point, &point_style, point_size, target)?;
        }
        Ok(())
    }

    /// Draw path with collision detection; needs the accepted points, so it
    /// keeps a buffer. Kept out of line so the buffer only costs stack here.
    #[inline(never)]
    fn draw_with_collisions<P, D>(
        &self,
        data: &[P],
        data_bounds: &DataBounds<P::X, P::Y>,
        draw_area: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        P: DataPoint,
        P::X: Into<f32> + Copy + PartialOrd,
        P::Y: Into<f32> + Copy + PartialOrd,
        D: DrawTarget<Color = C>,
    {
        // Compact record per accepted point: screen position, size and the
        // index of the source point. The style (colour) is recomputed from the
        // data at draw time, so no `PointStyle` is stored on the stack.
        let mut point_data = Vec::<(Point, u32, u32), 256>::new();

        for (index, point) in data.iter().copied().enumerate() {
            if !self.has_marker(&point) {
                continue;
            }
            let screen_point = self.transform_point(data_position(&point), data_bounds, draw_area);
            let point_size = self.calculate_point_size(&point, data_bounds);

            let mut should_draw = true;
            for (existing_point, existing_size, _) in &point_data {
                if self.check_collision(screen_point, *existing_point, point_size, *existing_size) {
                    match self.style.collision_detection.strategy {
                        CollisionStrategy::Hide => {
                            should_draw = false;
                            break;
                        }
                        CollisionStrategy::Offset => {
                            let offset = self.style.collision_detection.min_distance;
                            let screen_point = Point::new(
                                offset_inside(
                                    screen_point.x,
                                    offset,
                                    draw_area.top_left.x,
                                    draw_area.size.width,
                                ),
                                offset_inside(
                                    screen_point.y,
                                    offset,
                                    draw_area.top_left.y,
                                    draw_area.size.height,
                                ),
                            );
                            point_data
                                .push((screen_point, point_size, index as u32))
                                .map_err(|_| ChartError::MemoryFull)?;
                            should_draw = false;
                            break;
                        }
                        CollisionStrategy::Merge => {
                            should_draw = false;
                            break;
                        }
                        CollisionStrategy::None => {}
                    }
                }
            }

            if should_draw {
                point_data
                    .push((screen_point, point_size, index as u32))
                    .map_err(|_| ChartError::MemoryFull)?;
            }
        }

        if let Some(line_style) = self.connection_line_style() {
            // The line runs through the accepted points; it passes the ones
            // that collision detection hid.
            let mut accepted = point_data.iter().peekable();
            let marker = |index, _: &P| {
                accepted
                    .next_if(|(_, _, source)| *source as usize == index)
                    .map(|(screen_point, _, _)| *screen_point)
            };
            self.draw_connections(data, data_bounds, draw_area, line_style, marker, target)?;
        }

        let farthest_squared = self.farthest_squared(data);
        // Accepted indices are strictly increasing: walk the data once.
        let mut points = data.iter().copied().enumerate();
        for (screen_point, point_size, src_index) in &point_data {
            let src_index = *src_index as usize;
            let Some((index, point)) = points.by_ref().find(|(i, _)| *i == src_index) else {
                break;
            };
            let mut point_style = self.style.point_style;
            point_style.color =
                self.calculate_point_color(&point, index, data_bounds, farthest_squared);
            self.draw_point(*screen_point, &point_style, *point_size, target)?;
        }
        Ok(())
    }
}

impl<C: PixelColor> Default for ScatterChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor + 'static> Chart<C> for ScatterChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Data = crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>;
    type Config = ChartConfig<C>;

    fn draw<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
        Self::Data: DataSeries,
        <Self::Data as DataSeries>::Item: DataPoint,
        <<Self::Data as DataSeries>::Item as DataPoint>::X: Into<f32> + Copy + PartialOrd,
        <<Self::Data as DataSeries>::Item as DataPoint>::Y: Into<f32> + Copy + PartialOrd,
    {
        if data.is_empty() {
            return Err(ChartError::InsufficientData);
        }

        // Bounds of the finite points; `None` if there are none. An infinite
        // value would squeeze all others onto one place.
        let finite = data.as_slice().iter().copied();
        let finite = finite.filter(|p| is_finite(data_position(p)));
        let data_bounds = match calculate_bounds(finite) {
            Ok(bounds) => Some(bounds),
            // Keeps the error for data without any bounds (all NaN).
            Err(_) => data.bounds().map(|_| None)?,
        };

        // Draw background if specified
        if let Some(bg_color) = config.background_color {
            // Near the `i32` limits only the part on the target can be filled.
            if let Some(area) =
                crate::chart::axis_line::drawable_rect(viewport, target.bounding_box())
            {
                area.into_styled(PrimitiveStyle::with_fill(bg_color))
                    .draw(target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }

        // Grid, points and axes share the plot area of the passed config.
        let chart_area = config.margins.apply_to(viewport);
        if chart_area.size.width == 0 || chart_area.size.height == 0 {
            return Ok(());
        }

        // Markers, borders, connection lines, axes, labels and grid lines can
        // all reach past the viewport: cut them off there.
        let target = &mut super::clip::clipped_to(target, viewport);

        // Draw grid if present
        if let Some(ref grid) = self.grid {
            grid.draw(chart_area, target)?;
        }

        // Iterate over the borrowed points: `DataSeries::iter` would copy
        // the whole series onto the stack.
        let points = data.as_slice();
        if let Some(data_bounds) = data_bounds {
            if self.style.collision_detection.enabled {
                self.draw_with_collisions(points, &data_bounds, chart_area, target)?;
            } else {
                self.draw_streaming(points, &data_bounds, chart_area, target)?;
            }
        }

        // Draw axes if configured
        if let Some(ref x_axis) = self.x_axis {
            x_axis.draw(chart_area, target)?;
        }
        if let Some(ref y_axis) = self.y_axis {
            y_axis.draw(chart_area, target)?;
        }

        Ok(())
    }
}

impl<C: PixelColor> Default for ScatterChartStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self {
            point_style: PointStyle::default(),
            size_mapping: None,
            color_mapping: None,
            collision_detection: CollisionSettings::default(),
            show_connections: false,
            connection_style: None,
            #[cfg(feature = "anti-aliasing")]
            anti_alias: None,
        }
    }
}

impl<C: PixelColor> Default for PointStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self {
            shape: PointShape::Circle,
            size: 6,
            color: embedded_graphics::pixelcolor::Rgb565::BLUE.into(),
            border: None,
            opacity: 1.0,
        }
    }
}

impl Default for CollisionSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            min_distance: 5,
            strategy: CollisionStrategy::None,
        }
    }
}

impl Default for SizeMapping {
    fn default() -> Self {
        Self {
            min_size: 4,
            max_size: 20,
            scaling: SizeScaling::Linear,
        }
    }
}

impl<C: PixelColor> ScatterChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new scatter chart builder
    pub fn new() -> Self {
        Self {
            style: ScatterChartStyle::default(),
            config: ChartConfig::default(),
            grid: None,
            x_axis: None,
            y_axis: None,
        }
    }

    /// Draw circular markers and their borders anti-aliased, blended
    /// against `background`. Requires the `anti-aliasing` feature; see
    /// [`crate::render::aa::AntiAlias::over`].
    #[cfg(feature = "anti-aliasing")]
    pub fn anti_alias(mut self, background: C) -> Self
    where
        C: Into<embedded_graphics::pixelcolor::Rgb888>,
        embedded_graphics::pixelcolor::Rgb888: Into<C>,
    {
        self.style.anti_alias = Some(crate::render::aa::AntiAlias::over(background));
        self
    }

    /// Set the point shape
    pub fn point_shape(mut self, shape: PointShape) -> Self {
        self.style.point_style.shape = shape;
        self
    }

    /// Set the point size. Markers are drawn at most 512 pixels large.
    pub fn point_size(mut self, size: u32) -> Self {
        self.style.point_style.size = size;
        self
    }

    /// Set the point color
    pub fn point_color(mut self, color: C) -> Self {
        self.style.point_style.color = color;
        self
    }

    /// Set the point border; see [`PointStyle::border`] for how it looks on
    /// each shape
    pub fn point_border(mut self, border: BorderStyle<C>) -> Self {
        self.style.point_style.border = Some(border);
        self
    }

    /// Enable size mapping for bubble charts
    pub fn with_size_mapping(mut self, mapping: SizeMapping) -> Self {
        self.style.size_mapping = Some(mapping);
        self
    }

    /// Enable color mapping
    pub fn with_color_mapping(mut self, mapping: ColorMapping<C>) -> Self {
        self.style.color_mapping = Some(mapping);
        self
    }

    /// Enable collision detection
    pub fn with_collision_detection(mut self, settings: CollisionSettings) -> Self {
        self.style.collision_detection = settings;
        self
    }

    /// Enable connection lines between points: sets both
    /// [`ScatterChartStyle::show_connections`] and
    /// [`ScatterChartStyle::connection_style`]
    pub fn with_connections(mut self, style: ConnectionStyle<C>) -> Self {
        self.style.show_connections = true;
        self.style.connection_style = Some(style);
        self
    }

    /// Set the chart title
    ///
    /// At most 64 bytes are kept: a longer title is cut at the last character
    /// boundary that fits.
    ///
    /// The title is stored in the chart's config; this chart does not draw it.
    pub fn with_title(mut self, title: &str) -> Self {
        self.config.title = Some(shortened_title(title));
        self
    }

    /// Set the background color
    pub fn background_color(mut self, color: C) -> Self {
        self.config.background_color = Some(color);
        self
    }

    /// Set the chart margins
    pub fn margins(mut self, margins: Margins) -> Self {
        self.config.margins = margins;
        self
    }

    /// Add a grid system
    pub fn with_grid(mut self, grid: crate::grid::GridSystem<C>) -> Self {
        self.grid = Some(grid);
        self
    }

    /// Add an X-axis
    pub fn with_x_axis(mut self, axis: crate::axes::LinearAxis<f32, C>) -> Self {
        self.x_axis = Some(axis);
        self
    }

    /// Add a Y-axis
    pub fn with_y_axis(mut self, axis: crate::axes::LinearAxis<f32, C>) -> Self {
        self.y_axis = Some(axis);
        self
    }

    /// Build the scatter chart
    pub fn build(self) -> ChartResult<ScatterChart<C>> {
        Ok(ScatterChart {
            style: self.style,
            config: self.config,
            grid: self.grid,
            x_axis: self.x_axis,
            y_axis: self.y_axis,
        })
    }
}

impl<C: PixelColor + 'static> ChartBuilder<C> for ScatterChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Chart = ScatterChart<C>;
    type Error = ChartError;

    fn build(self) -> Result<Self::Chart, Self::Error> {
        self.build()
    }
}

impl<C: PixelColor> Default for ScatterChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor + 'static> AxisChart<C> for ScatterChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type XAxis = crate::axes::LinearAxis<f32, C>;
    type YAxis = crate::axes::LinearAxis<f32, C>;

    fn set_x_axis(&mut self, axis: Self::XAxis) {
        self.x_axis = Some(axis);
    }

    fn set_y_axis(&mut self, axis: Self::YAxis) {
        self.y_axis = Some(axis);
    }

    fn x_axis(&self) -> ChartResult<&Self::XAxis> {
        self.x_axis.as_ref().ok_or(ChartError::InvalidConfiguration)
    }

    fn y_axis(&self) -> ChartResult<&Self::YAxis> {
        self.y_axis.as_ref().ok_or(ChartError::InvalidConfiguration)
    }
}

/// The square of a position's distance from the origin. `f64` holds the square
/// of every finite `f32`.
fn distance_squared((x, y): (f32, f32)) -> f64 {
    let (x, y) = (x as f64, y as f64);
    x * x + y * y
}

/// Data coordinates of a point
fn data_position<P>(point: &P) -> (f32, f32)
where
    P: DataPoint,
    P::X: Into<f32> + Copy,
    P::Y: Into<f32> + Copy,
{
    (point.x().into(), point.y().into())
}

/// Where `value` lies from `min` (0) to `max` (1), or 0.5 for an empty range.
fn ratio_in_range(value: f32, min: f32, max: f32) -> f32 {
    if max > min {
        let range = max - min;
        if range.is_finite() {
            (value - min) / range
        } else {
            // The range is wider than `f32` holds; halves of it fit.
            (value / 2.0 - min / 2.0) / (max / 2.0 - min / 2.0)
        }
    } else {
        0.5
    }
}

/// Whether both data coordinates are finite
fn is_finite((x, y): (f32, f32)) -> bool {
    x.is_finite() && y.is_finite()
}

/// Fractions of a pixel in which lengths along a dashed line are measured
const SUBPIXELS: u32 = 16;

/// Dash and period length of a line pattern, in 1/[`SUBPIXELS`] px
#[derive(Clone, Copy)]
struct Dashes {
    on: u32,
    period: u32,
}

/// Draw target for one segment of a dashed or dotted line: passes on those
/// pixels of the solid segment that fall on a dash.
///
/// A pixel's place in the pattern is its distance along the segment from
/// `from`, plus the length drawn before the segment. The work is that of the
/// solid segment, however many dashes it has.
struct DashedSegment<'a, D> {
    target: &'a mut D,
    from: Point,
    delta: (i64, i64),
    /// Length of the segment in 1/[`SUBPIXELS`] px
    length: u64,
    dashes: Dashes,
    phase: u32,
}

impl<'a, D> DashedSegment<'a, D> {
    fn new(target: &'a mut D, from: Point, to: Point, dashes: Dashes, phase: u32) -> Self {
        let delta = (to.x as i64 - from.x as i64, to.y as i64 - from.y as i64);
        // Saturates only for segments far too long to be drawn.
        let square = |d: i64| d.unsigned_abs().saturating_mul(d.unsigned_abs());
        let length = square_root(
            square(delta.0)
                .saturating_add(square(delta.1))
                .saturating_mul((SUBPIXELS * SUBPIXELS) as u64),
        );
        Self {
            target,
            from,
            delta,
            length,
            dashes,
            phase,
        }
    }

    /// Phase at the end of the segment
    fn end_phase(&self) -> u32 {
        ((self.phase as u64 + self.length) % self.dashes.period as u64) as u32
    }
}

impl<D: DrawTarget> Dimensions for DashedSegment<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.target.bounding_box()
    }
}

impl<D: DrawTarget> DrawTarget for DashedSegment<'_, D> {
    type Color = D::Color;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let (from, (dx, dy), phase) = (self.from, self.delta, self.phase as i64);
        let length = self.length.max(1) as i64;
        let Dashes { on, period } = self.dashes;
        let on_dash = move |Pixel(p, _): &Pixel<D::Color>| {
            // Projection on the segment; only pixels of drawn segments get
            // here, and those are short enough for this not to overflow.
            let dot = (p.x as i64 - from.x as i64) * dx + (p.y as i64 - from.y as i64) * dy;
            let along = dot * (SUBPIXELS * SUBPIXELS) as i64 / length;
            (phase + along).rem_euclid(period as i64) < on as i64
        };
        self.target.draw_iter(pixels.into_iter().filter(on_dash))
    }
}

/// Integer square root, rounded down. `u64::isqrt` would give the same, but
/// links a 512-byte table.
fn square_root(mut value: u64) -> u64 {
    let mut root = 0;
    let mut bit = 1u64 << 62;
    while bit != 0 {
        if value >= root + bit {
            value -= root + bit;
            root = (root >> 1) + bit;
        } else {
            root >>= 1;
        }
        bit >>= 2;
    }
    root
}

/// One coordinate of a point moved by [`CollisionStrategy::Offset`].
///
/// `at` is moved by `offset` forwards, or backwards if forwards leaves the
/// `length` pixels from `start`, or else to the last of those pixels.
fn offset_inside(at: i32, offset: u32, start: i32, length: u32) -> i32 {
    let last = start.saturating_add_unsigned(length.saturating_sub(1));
    let forward = at.saturating_add_unsigned(offset);
    if forward <= last {
        return forward;
    }
    let backward = at.saturating_sub_unsigned(offset);
    if backward >= start {
        backward
    } else {
        last
    }
}

/// Draw a star marker and its border; see [`PointShape::Star`].
///
/// Kept out of line so that its locals do not add to the stack frame that
/// every other marker shape needs.
#[inline(never)]
fn draw_star<C, D>(
    center: Point,
    point_style: &PointStyle<C>,
    size: u32,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let top_left = center - Point::new_equal(size as i32 / 2);
    match &point_style.border {
        Some(border) if border.width > 0 => {
            // The whole star in the border colour, the inset one on top.
            fill_star(top_left, size, 0, border.color, target)?;
            if size >= border.width.saturating_mul(STAR_FILL_FACTOR) {
                fill_star(top_left, size, border.width, point_style.color, target)?;
            }
            Ok(())
        }
        _ => fill_star(top_left, size, 0, point_style.color, target),
    }
}

/// Fill a star, moved inwards by `inset` pixels on every edge, with one
/// `fill_solid` per run of equal rows (two where the legs are apart).
fn fill_star<C, D>(
    top_left: Point,
    size: u32,
    inset: u32,
    color: C,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let n = size as i32;
    let row_at = |y: i32| (y < n).then(|| star_row(n, inset as i32, y));
    let mut start = 0;
    let mut current = row_at(0);
    while let Some(row) = current {
        let mut end = start + 1;
        current = row_at(end);
        while current == Some(row) {
            end += 1;
            current = row_at(end);
        }
        if let Some((gap, reach)) = row {
            let y = top_left.y + start;
            let height = (end - start) as u32;
            // Distances are in half pixels: pixel `x` is `2 * x + 1 - n` from
            // the axis.
            let left = top_left.x + (n - 1 - reach) / 2;
            let mut fill = |x: i32, width: i32| {
                target
                    .fill_solid(
                        &Rectangle::new(Point::new(x, y), Size::new(width as u32, height)),
                        color,
                    )
                    .map_err(|_| ChartError::RenderingError)
            };
            if gap <= 1 {
                fill(left, reach + 1)?;
            } else {
                let leg = (reach - gap) / 2 + 1;
                fill(left, leg)?;
                fill(top_left.x + (n - 1 + gap) / 2, leg)?;
            }
        }
        start = end;
    }
    Ok(())
}

/// Pixels of row `y` that belong to a star of `size` pixels, as the smallest
/// and largest distance of a pixel centre from the vertical axis, in half
/// pixels. `None` for an empty row.
///
/// Integer arithmetic only, so every math backend draws the same star.
/// `size` is at most [`MAX_MARKER_SIZE`], and an `inset` above 0 at most
/// `size / STAR_FILL_FACTOR`.
fn star_row(size: i32, inset: i32, y: i32) -> Option<(i32, i32)> {
    // Distance of the pixel next to the axis: 0 for odd sizes, 1 for even
    // ones. All pixel distances of one star are odd, or all are even.
    let first = 1 - (size & 1);

    if size < MIN_STAR_SIZE as i32 {
        return Some(match y {
            0 => (first, first),
            1 => (first, size - 1),
            _ if y == size - 1 => (size - 1, size - 1),
            _ => (first, first),
        });
    }

    let scale = 16 * size - inset * STAR_INSET_SCALE;
    let center_y = STAR_CENTER_Y * size;
    let vertex = |i: usize| {
        let (vx, vy) = STAR_VERTICES[i];
        ((vx * scale) >> 4, center_y + ((vy * scale) >> 4))
    };
    // Pixels whose centre is up to a quarter pixel outside the outline belong
    // to the star, but not to the inset one, so that the border stays closed.
    let slack = if inset == 0 { STAR_UNIT / 2 } else { 0 };

    let row_y = (2 * y + 1) * STAR_UNIT;
    // Where the edge from vertex `i` to the lower vertex `j` crosses the row.
    let crossing = |i: usize, j: usize| {
        let ((x0, y0), (x1, y1)) = (vertex(i), vertex(j));
        x0 + floor_mul_div((row_y - y0) as u32, x1 - x0, (y1 - y0) as u32)
    };

    let mut gap = first;
    let mut reach = -1;
    if row_y >= vertex(0).1 {
        if let Some(i) = (0..4).find(|&i| row_y < vertex(i + 1).1) {
            reach = (crossing(i, i + 1) + slack).div_euclid(STAR_UNIT);
            reach -= (reach - first) & 1;
            if row_y > vertex(5).1 {
                let inner = crossing(5, 4) - slack;
                gap = (inner + STAR_UNIT - 1).div_euclid(STAR_UNIT);
                gap += (gap - first) & 1;
                gap = gap.max(first);
            }
        }
    }

    if inset == 0 {
        // The tips are thinner than a pixel: make the arms reach the sides of
        // the box, and the top tip its upper edge.
        if y == (vertex(2).1 + STAR_UNIT) / (2 * STAR_UNIT) {
            reach = size - 1;
        } else if row_y < vertex(1).1 {
            reach = reach.max(first);
        }
    } else if y == center_y / (2 * STAR_UNIT) {
        // The smallest inset star lies between the pixel centres.
        reach = reach.max(first);
    }
    (reach >= gap).then_some((gap, reach))
}

/// `(t as i64 * m as i64).div_euclid(d as i64)` in 32-bit arithmetic, so that
/// scatter programs do not link the 64-bit division routines.
///
/// Requires `t < d <= 2^31`, with any `m`: the running remainder stays below
/// `d`, so no doubled or added value reaches `2 * d`, and the quotient stays
/// below `|m|`. [`star_row`] only crosses an edge at a row between its ends,
/// which gives `0 <= t < d`, and marker sizes up to [`MAX_MARKER_SIZE`] keep
/// `d` below `2^24`.
fn floor_mul_div(t: u32, m: i32, d: u32) -> i32 {
    debug_assert!(t < d && d <= 1 << 31);
    let factor = m.unsigned_abs();
    if factor == 0 {
        return 0;
    }
    let (mut quotient, mut rest) = (0u32, 0u32);
    // Long division of `t * factor`, one bit of `factor` at a time. The leading
    // zero bits are skipped: they would leave `quotient` and `rest` at 0.
    for bit in (0..u32::BITS - factor.leading_zeros()).rev() {
        quotient <<= 1;
        rest <<= 1;
        if rest >= d {
            rest -= d;
            quotient += 1;
        }
        if factor & (1 << bit) != 0 {
            rest += t;
            if rest >= d {
                rest -= d;
                quotient += 1;
            }
        }
    }
    if m < 0 {
        // Round towards minus infinity, not towards zero.
        0i32.wrapping_sub_unsigned(quotient + u32::from(rest != 0))
    } else {
        quotient as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    fn test_scatter_chart_creation() {
        let chart = ScatterChart::<Rgb565>::new();
        assert_eq!(chart.style().point_style.shape, PointShape::Circle);
        assert_eq!(chart.style().point_style.size, 6);
    }

    #[test]
    fn test_scatter_chart_builder() {
        let chart = ScatterChart::<Rgb565>::builder()
            .point_shape(PointShape::Square)
            .point_size(8)
            .point_color(Rgb565::RED)
            .build()
            .unwrap();

        assert_eq!(chart.style().point_style.shape, PointShape::Square);
        assert_eq!(chart.style().point_style.size, 8);
        assert_eq!(chart.style().point_style.color, Rgb565::RED);
    }

    #[test]
    fn test_point_shapes() {
        let shapes = [
            PointShape::Circle,
            PointShape::Square,
            PointShape::Diamond,
            PointShape::Triangle,
            PointShape::Cross,
            PointShape::X,
            PointShape::Star,
        ];

        for shape in &shapes {
            let chart = ScatterChart::<Rgb565>::builder()
                .point_shape(*shape)
                .build()
                .unwrap();
            assert_eq!(chart.style().point_style.shape, *shape);
        }
    }

    #[test]
    fn test_size_mapping() {
        let mapping = SizeMapping {
            min_size: 4,
            max_size: 20,
            scaling: SizeScaling::Linear,
        };

        let chart = ScatterChart::<Rgb565>::builder()
            .with_size_mapping(mapping)
            .build()
            .unwrap();

        assert!(chart.style().size_mapping.is_some());
        let size_mapping = chart.style().size_mapping.unwrap();
        assert_eq!(size_mapping.min_size, 4);
        assert_eq!(size_mapping.max_size, 20);
        assert_eq!(size_mapping.scaling, SizeScaling::Linear);
    }

    #[test]
    fn test_collision_detection() {
        let settings = CollisionSettings {
            enabled: true,
            min_distance: 10,
            strategy: CollisionStrategy::Offset,
        };

        let chart = ScatterChart::<Rgb565>::builder()
            .with_collision_detection(settings)
            .build()
            .unwrap();

        assert!(chart.style().collision_detection.enabled);
        assert_eq!(chart.style().collision_detection.min_distance, 10);
        assert_eq!(
            chart.style().collision_detection.strategy,
            CollisionStrategy::Offset
        );
    }

    fn assert_matches_reference(t: u32, m: i32, d: u32) {
        let reference = (t as i64 * m as i64).div_euclid(d as i64);
        assert_eq!(
            floor_mul_div(t, m, d) as i64,
            reference,
            "t={t} m={m} d={d}"
        );
    }

    #[test]
    fn test_floor_mul_div_on_star_edges() {
        // A debug build takes every 7th size, and the largest one.
        let step = if cfg!(debug_assertions) { 7 } else { 1 };
        let max = MAX_MARKER_SIZE as i32;
        for size in (MIN_STAR_SIZE as i32..max).step_by(step).chain([max]) {
            for inset in 0..=size / STAR_FILL_FACTOR as i32 {
                // The vertices and rows as `star_row` computes them.
                let scale = 16 * size - inset * STAR_INSET_SCALE;
                let vertex = |i: usize| {
                    let (vx, vy) = STAR_VERTICES[i];
                    (
                        (vx * scale) >> 4,
                        STAR_CENTER_Y * size + ((vy * scale) >> 4),
                    )
                };
                for (i, j) in [(0, 1), (1, 2), (2, 3), (3, 4), (5, 4)] {
                    let ((x0, y0), (x1, y1)) = (vertex(i), vertex(j));
                    for y in 0..size {
                        let row_y = (2 * y + 1) * STAR_UNIT;
                        if (y0..y1).contains(&row_y) {
                            assert_matches_reference(
                                (row_y - y0) as u32,
                                x1 - x0,
                                (y1 - y0) as u32,
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn test_floor_mul_div_on_small_values() {
        for d in 1..=64u32 {
            for t in 0..d {
                for m in -256..=256 {
                    assert_matches_reference(t, m, d);
                }
            }
        }
    }

    #[test]
    fn test_floor_mul_div_on_every_factor_length() {
        // The number of rounds depends on the highest set bit of the factor.
        for bit in 0..u32::BITS {
            let power = 1u32 << bit;
            for factor in [power - 1, power, power.saturating_add(1), u32::MAX >> bit] {
                // The factors that an `i32` can have, with both signs.
                let m = factor.min(1 << 31);
                for m in [m as i32, (m as i32).wrapping_neg()] {
                    for d in [1, 3, 1 << 20, (1 << 24) - 1, 1 << 31] {
                        for t in [0, 1, d / 3, d / 2, d - 1] {
                            if t < d {
                                assert_matches_reference(t, m, d);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn test_floor_mul_div_on_random_values() {
        // xorshift32 with a fixed seed.
        let mut state = 0x9e37_79b9_u32;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        for _ in 0..200_000 {
            // Shifting by a random amount gives every length of `d` and `m`.
            let d = ((next() >> (next() % 32)) % (1 << 31)) + 1;
            let t = next() % d;
            let m = (next() as i32) >> (next() % 32);
            assert_matches_reference(t, m, d);
        }
    }

    #[test]
    fn test_floor_mul_div_at_range_edges() {
        let divisors = [1u32, 2, 3, 1024, 65_537, (1 << 31) - 1, 1 << 31];
        let factors = [
            i32::MIN,
            i32::MIN + 1,
            -65_537,
            -3,
            -2,
            -1,
            0,
            1,
            2,
            3,
            65_537,
            i32::MAX - 1,
            i32::MAX,
        ];
        for d in divisors {
            for t in [0, 1, d / 2, d.saturating_sub(2), d - 1] {
                if t < d {
                    for m in factors {
                        assert_matches_reference(t, m, d);
                    }
                }
            }
        }
    }
}
