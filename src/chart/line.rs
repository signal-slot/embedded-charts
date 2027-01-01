//! Line chart implementation with no_std compatibility.
//!
//! This module provides a comprehensive line chart implementation optimized for embedded systems.
//! It supports multiple styling options, markers, area fills, and smooth curves while maintaining
//! memory efficiency and performance suitable for resource-constrained environments.
//!
//! # Features
//!
//! - **One series per draw**: `draw` takes a single `StaticDataSeries<Point2D, 256>`;
//!   see [Several Series](#several-series)
//! - **Marker customization**: Various shapes (circle, square, diamond, triangle) with configurable size and color
//! - **Area filling**: Fill the area under the line with customizable colors
//! - **Smooth curves**: Optional Catmull-Rom spline smoothing
//! - **Grid integration**: A grid system given to [`LineChartBuilder::with_grid`]
//! - **Axis integration**: Linear axes with labels and ticks, given to
//!   [`LineChartBuilder::with_x_axis`] and [`LineChartBuilder::with_y_axis`]
//! - **Animation support**: Real-time data streaming and smooth transitions (feature-gated)
//! - **Memory efficient**: Static allocation with compile-time bounds
//!
//! # Missing Values
//!
//! A point whose x or y is NaN or infinite is a gap, whatever the style:
//!
//! - it has no marker, and it does not count for the automatic range;
//! - the segments on both sides of it are not drawn, and the area fill stops
//!   before it and starts again after it;
//! - every other segment, fill and marker is drawn. A smoothed line starts a
//!   new curve after the gap, and a run of two points is joined by a straight
//!   segment. A point between two gaps has no segment, only its marker.
//!
//! `draw` returns `ChartError::DataError(DataError::InsufficientData)` and
//! draws nothing if no point of the series is finite.
//!
//! # Data Outside a Fixed Range
//!
//! An axis fixes the range of its coordinate. What lies outside it is cut off
//! at the plot area, for plain, smoothed and anti-aliased lines, and also in a
//! [`CurveChart`](crate::chart::CurveChart):
//!
//! - a segment that leaves the range ends at the edge of the plot area with its
//!   slope unchanged; one between two points outside is drawn where it crosses
//!   the plot area;
//! - a point outside the range has no marker. One exactly on a limit has;
//! - the area fill stays in the plot area. A column is filled to the top where
//!   the line is above the range, and only in its lowest row where it is below.
//!
//! The cut is made at the centre of the line: a stroke wider than one pixel,
//! or a marker, at the edge reaches over it by half its size, as it does for
//! data on the limit. A coordinate without an axis is scaled to all finite
//! data and is not cut.
//!
//! # Basic Usage
//!
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! // Create sample data
//! let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
//! data.push(Point2D::new(0.0, 10.0))?;
//! data.push(Point2D::new(1.0, 20.0))?;
//! data.push(Point2D::new(2.0, 15.0))?;
//!
//! // Create a basic line chart
//! let chart = LineChart::builder()
//!     .line_color(Rgb565::BLUE)
//!     .line_width(2)
//!     .build()?;
//!
//! // Configure the chart
//! let config: ChartConfig<Rgb565> = ChartConfig::default();
//! let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
//!
//! // Render to display (display would be provided by your embedded target)  
//! // chart.draw(&data, &config, viewport, &mut display)?;
//! # Ok::<(), embedded_charts::error::ChartError>(())
//! ```
//!
//! # Advanced Styling
//!
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_graphics::pixelcolor::Rgb565;
//!
//! let chart = LineChart::builder()
//!     .line_color(Rgb565::BLUE)
//!     .line_width(3)
//!     .fill_area(Rgb565::CSS_LIGHT_BLUE)
//!     .with_markers(MarkerStyle {
//!         shape: MarkerShape::Circle,
//!         size: 8,
//!         color: Rgb565::RED,
//!         visible: true,
//!     })
//!     .smooth(true)
//!     .build()?;
//! # Ok::<(), embedded_charts::error::ChartError>(())
//! ```
//!
//! # With Axes and Grid
//!
//! Give the grid and the axes to the builder. [`ChartConfig`] has no axes, and
//! its `show_grid` field has no effect.
//!
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::axes::presets;
//! use embedded_charts::grid::{GridBuilder, GridSpacing};
//! use embedded_graphics::{mock_display::MockDisplay, pixelcolor::Rgb565};
//!
//! let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
//! data.push(Point2D::new(0.0, 2.0))?;
//! data.push(Point2D::new(10.0, 8.0))?;
//!
//! let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
//! let render = |chart: LineChart<Rgb565>, show_grid: bool| {
//!     let config = ChartConfig { show_grid, ..Default::default() };
//!     let mut display = MockDisplay::<Rgb565>::new();
//!     display.set_allow_overdraw(true);
//!     display.set_allow_out_of_bounds_drawing(true);
//!     chart.draw(&data, &config, viewport, &mut display).map(|()| display)
//! };
//!
//! let plain = render(LineChart::builder().build()?, false)?;
//! // `show_grid` changes no pixel.
//! assert!(render(LineChart::builder().build()?, true)? == plain);
//!
//! let grid = GridBuilder::new()
//!     .horizontal_linear(GridSpacing::DataUnits(2.0))
//!     .build();
//! let with_grid = LineChart::builder().with_grid(grid).build()?;
//! assert!(render(with_grid, false)? != plain);
//!
//! let x_axis = presets::x_axis_bottom(0.0, 10.0).build()?;
//! let with_x_axis = LineChart::builder().with_x_axis(x_axis).build()?;
//! assert!(render(with_x_axis, false)? != plain);
//!
//! let y_axis = presets::y_axis_left(0.0, 10.0).build()?;
//! let with_y_axis = LineChart::builder().with_y_axis(y_axis).build()?;
//! assert!(render(with_y_axis, false)? != plain);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Several Series
//!
//! To overlay series, draw each one into the same viewport. Give every draw the
//! same x and y axes, or each series is scaled to its own data. Set a background
//! color only for the first draw: a later one would paint over what is there.
//!
//! ```rust
//! use embedded_charts::prelude::*;
//! use embedded_charts::axes::presets;
//! use embedded_graphics::{mock_display::MockDisplay, pixelcolor::Rgb565};
//!
//! let mut first: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
//! first.push(Point2D::new(0.0, 2.0))?;
//! first.push(Point2D::new(10.0, 2.0))?;
//! let mut second: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
//! second.push(Point2D::new(0.0, 8.0))?;
//! second.push(Point2D::new(10.0, 8.0))?;
//!
//! let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
//! let config: ChartConfig<Rgb565> = ChartConfig::default();
//! let mut display = MockDisplay::<Rgb565>::new();
//! display.set_allow_overdraw(true);
//! display.set_allow_out_of_bounds_drawing(true);
//!
//! for (data, color) in [(&first, Rgb565::BLUE), (&second, Rgb565::RED)] {
//!     LineChart::builder()
//!         .line_color(color)
//!         .with_x_axis(presets::x_axis_bottom(0.0, 10.0).build()?)
//!         .with_y_axis(presets::y_axis_left(0.0, 10.0).build()?)
//!         .build()?
//!         .draw(data, &config, viewport, &mut display)?;
//! }
//! # use embedded_graphics::prelude::PointsIter;
//! # for color in [Rgb565::BLUE, Rgb565::RED] {
//! #     assert!(viewport.points().any(|p| display.get_pixel(p) == Some(color)));
//! # }
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! For lines stacked on each other (each layer added to those below it) use
//! `AnimatedStackedLineChart` (feature `stacked-charts`).

use crate::axes::traits::Axis;
use crate::chart::traits::AxisChart;
use crate::chart::traits::{shortened_title, Chart, ChartBuilder, ChartConfig, Margins};
use crate::data::{DataBounds, DataPoint, DataSeries};
use crate::error::{ChartError, ChartResult};
use embedded_graphics::{
    draw_target::DrawTarget,
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle, Rectangle},
};

/// Line chart implementation for displaying continuous data series.
///
/// A line chart connects data points with straight lines (or smooth curves when enabled),
/// making it ideal for showing trends over time or continuous relationships between variables.
/// This implementation is optimized for embedded systems with static memory allocation
/// and efficient rendering.
///
/// # Features
///
/// - Configurable line styling (color, width, smoothing)
/// - Optional markers at data points with various shapes
/// - Area filling under the line
/// - Integration with grid systems and axes
/// - Support for animations and real-time data streaming
///
/// # Missing Values
///
/// A point with a NaN or infinite coordinate is a gap: it has no marker, no
/// segment and no area fill, it does not count for the automatic range, and
/// everything else is drawn. Push such a point to interrupt the line on
/// purpose. If no point is finite, `draw` returns
/// [`DataError::InsufficientData`](crate::error::DataError::InsufficientData)
/// as a [`ChartError::DataError`] and draws nothing.
///
/// # A Single Point
///
/// A series of one point has no segment. Without visible markers it is drawn
/// as a square dot in the line colour, as wide as the line (at least one and
/// at most 255 pixels), cut at the plot area. It is hidden outside a fixed
/// range, like a line through it.
///
/// # Data Outside a Fixed Range
///
/// The line and its area fill are cut off at the limits of the axes
/// ([`LineChartBuilder::with_x_axis`], [`LineChartBuilder::with_y_axis`]): a
/// segment that leaves the range ends at the edge of the plot area with its
/// slope unchanged. A point outside the range has no marker. A coordinate
/// without an axis is scaled to the data.
///
/// # Memory Usage
///
/// The line chart uses static allocation with a maximum of 256 data points per series.
/// Additional memory is used for:
/// - Screen coordinate transformation (256 points)
/// - Area fill polygon vertices (258 points maximum)
/// - Grid and axis rendering buffers
///
/// # Examples
///
/// Basic line chart:
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_graphics::pixelcolor::Rgb565;
///
/// let chart: LineChart<Rgb565> = LineChart::new();
/// let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
/// data.push(Point2D::new(0.0, 10.0))?;
/// data.push(Point2D::new(1.0, 20.0))?;
/// # Ok::<(), embedded_charts::error::DataError>(())
/// ```
///
/// Styled line chart with markers:
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_graphics::pixelcolor::Rgb565;
///
/// let chart = LineChart::builder()
///     .line_color(Rgb565::BLUE)
///     .line_width(2)
///     .with_markers(MarkerStyle {
///         shape: MarkerShape::Circle,
///         size: 6,
///         color: Rgb565::RED,
///         visible: true,
///     })
///     .build()?;
/// # Ok::<(), embedded_charts::error::ChartError>(())
/// ```
#[derive(Debug)]
pub struct LineChart<C: PixelColor> {
    style: LineChartStyle<C>,
    config: ChartConfig<C>,
    grid: Option<crate::grid::GridSystem<C>>,
    x_axis: Option<crate::axes::LinearAxis<f32, C>>,
    y_axis: Option<crate::axes::LinearAxis<f32, C>>,
}

/// Style configuration for line charts.
///
/// This structure contains all visual styling options for line charts,
/// including line appearance, markers, and area fills.
///
/// # Examples
///
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_graphics::pixelcolor::Rgb565;
///
/// let style = LineChartStyle {
///     line_color: Rgb565::BLUE,
///     line_width: 2,
///     fill_area: true,
///     fill_color: Some(Rgb565::CSS_LIGHT_BLUE),
///     markers: Some(MarkerStyle::default()),
///     ..Default::default()
/// };
/// ```
#[derive(Debug, Clone)]
pub struct LineChartStyle<C: PixelColor> {
    /// Color of the line connecting data points.
    pub line_color: C,
    /// Width of the line in pixels (recommended range: 1-10).
    ///
    /// Larger widths may impact performance on resource-constrained devices.
    pub line_width: u32,
    /// Whether to fill the area under the line.
    ///
    /// When enabled, creates a filled polygon from the line to the chart baseline.
    pub fill_area: bool,
    /// Fill color for the area under the line.
    ///
    /// Only used when `fill_area` is `true`. If `None`, no fill is drawn.
    pub fill_color: Option<C>,
    /// Marker style for data points.
    ///
    /// When `Some`, markers are drawn at each data point. When `None`, no markers are shown.
    pub markers: Option<MarkerStyle<C>>,
    /// Whether to smooth the line using interpolation.
    ///
    /// When enabled, creates smooth curves between data points instead of straight lines.
    /// Uses Catmull-Rom spline interpolation for balanced smoothness and performance.
    /// This feature may impact performance and is recommended for larger displays.
    ///
    /// The line and the area fill follow the curve, with or without
    /// `anti_alias`. Two points or fewer are joined by straight segments.
    /// A point that is not finite ends the curve; a new one starts after it.
    /// The curve has `(points - 1) * max(smooth_subdivisions, 1) + 1` points;
    /// with more than 256 of them `draw` returns
    /// [`ChartError::MemoryFull`]. Points that are not finite count too.
    /// That is 32 points at the default 8 subdivisions.
    ///
    /// With `anti_alias`, `draw` also holds the curve's screen points on the
    /// stack (about 2.3 KiB with the row buffer), and every pixel gets the
    /// highest coverage of any curve segment, however close the points lie.
    /// The curve can swing past the data points; the anti-aliased line is
    /// cut at the edge of the viewport.
    pub smooth: bool,
    /// Number of subdivisions for smooth curves (only used when smooth = true)
    pub smooth_subdivisions: u32,
    /// Anti-aliased line rendering (requires the `anti-aliasing` feature).
    ///
    /// When set, the polyline (the smoothed curve when `smooth` is on) is
    /// drawn with per-pixel coverage blended against the configured
    /// background color instead of with hard Bresenham strokes. Where the
    /// line lies on the area fill of this chart it is blended against
    /// `fill_color` instead. See [`crate::render::aa::AntiAlias`].
    #[cfg(feature = "anti-aliasing")]
    pub anti_alias: Option<crate::render::aa::AntiAlias<C>>,
}

/// Marker style configuration for data points.
///
/// Markers are visual indicators drawn at each data point to make individual
/// values easier to identify. This is particularly useful for sparse data
/// or when precise values need to be highlighted.
///
/// # Examples
///
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_graphics::pixelcolor::Rgb565;
///
/// let marker_style = MarkerStyle {
///     shape: MarkerShape::Circle,
///     size: 8,
///     color: Rgb565::RED,
///     visible: true,
/// };
/// ```
#[derive(Debug, Clone, Copy)]
pub struct MarkerStyle<C: PixelColor> {
    /// Shape of the marker.
    pub shape: MarkerShape,
    /// Size of the marker in pixels.
    ///
    /// This represents the diameter for circles or the side length for squares.
    /// Recommended range: 4-16 pixels for optimal visibility.
    pub size: u32,
    /// Color of the marker.
    pub color: C,
    /// Whether markers should be visible.
    ///
    /// When `false`, markers are not drawn even if a `MarkerStyle` is provided.
    pub visible: bool,
}

/// Available shapes for data point markers.
///
/// Each shape provides different visual characteristics:
/// - `Circle`: Smooth, traditional marker shape
/// - `Square`: Sharp, geometric appearance
/// - `Diamond`: Distinctive diamond shape
/// - `Triangle`: Directional appearance, good for indicating trends
///
/// # Performance Notes
///
/// - `Circle` and `Square` use embedded-graphics primitives (fastest)
/// - `Diamond` and `Triangle` use custom rendering (slightly slower)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerShape {
    /// Circular marker - smooth and traditional appearance.
    Circle,
    /// Square marker - sharp, geometric appearance.
    Square,
    /// Diamond marker - distinctive diamond shape.
    Diamond,
    /// Triangle marker - directional appearance.
    Triangle,
}

/// What a line chart draws, borrowed: the drawing code of [`LineChart`].
///
/// [`CurveChart`](crate::chart::CurveChart) draws through it too, with its
/// own style but the axes and grid of its base chart, so neither is copied.
///
/// Drawing code must not keep a pointer into the chart: neither in a closure or
/// an iterator, nor by passing the address of a view or of anything else that
/// holds one to a function that is not inlined. Such a pointer makes the whole
/// chart escape, and after any opaque work, such as reading a sensor, the
/// compiler can no longer see that a chart has no axes, grid or smoothing and
/// links their code into every firmware. Copy the values out first, as
/// [`Mapping`] does, and let closures borrow the copy: owning it costs stack. A
/// plain `&LineChartStyle` argument is fine as long as the helper only reads it.
pub(super) struct LineView<'a, C: PixelColor> {
    /// The chart whose axes and grid are drawn.
    pub(super) chart: &'a LineChart<C>,
    pub(super) style: &'a LineChartStyle<C>,
    /// Margins the data is mapped with.
    pub(super) margins: &'a Margins,
}

/// Widest stroke drawn; wider values are clamped.
const MAX_STROKE_WIDTH: u32 = 255;

/// Stroke width to draw the segment `a`-`b` with, or `None` if it is too long.
///
/// embedded-graphics computes `(2 * width)^2 * length^2` in `i32` when it
/// strokes a line. The width is reduced (down to 1) until that fits, and the
/// segment is skipped when even width 1 does not (longer than any display).
fn stroke_width_for(a: Point, b: Point, width: u32) -> Option<u32> {
    // Headroom: the iterator also squares a value one step past the threshold.
    const MAX: i64 = 1 << 28;
    let dx = (a.x as i64 - b.x as i64).abs();
    let dy = (a.y as i64 - b.y as i64).abs();
    if dx > 30_000 || dy > 30_000 {
        return None;
    }
    let len2 = (dx * dx + dy * dy).max(1);
    let mut w = width.min(MAX_STROKE_WIDTH) as i64;
    while w > 1 && 4 * w * w * len2 > MAX {
        w -= 1;
    }
    if 4 * w.max(1) * w.max(1) * len2 > MAX {
        return None;
    }
    Some(w as u32)
}

/// Whether both coordinates are finite; a point where one is not is a gap.
fn is_finite(point: &crate::data::point::Point2D) -> bool {
    point.x.is_finite() && point.y.is_finite()
}

/// The runs of finite points of `points`, in order, without the gaps between
/// them. Some runs may be empty.
fn finite_runs(
    points: &[crate::data::point::Point2D],
) -> impl Iterator<Item = &[crate::data::point::Point2D]> {
    points.split(|p| !is_finite(p))
}

/// A position as fractions of the x and the y range: 0 is the lower limit, 1
/// the upper one.
type Fractions = (f32, f32);

/// Where data goes on the screen. Worked out once per draw; neither generic
/// nor part of the chart, so that its code exists once.
struct Mapping {
    /// Lower and upper limit of the x and the y range: of the axis, or of the
    /// data without one.
    ranges: [(f32, f32); 2],
    /// Which of the two an axis fixes. The line is cut at its limits. The
    /// range of the data is only left by a smoothed curve, by a little.
    cut: [bool; 2],
    plot: Rectangle,
}

impl Mapping {
    /// Position of `point` as fractions of the ranges; `0.5` in an empty one.
    ///
    /// All of it in `f32`: the fixed-point and integer `Number` types
    /// saturate large values and drop small steps.
    #[inline(never)]
    fn fractions(&self, point: &crate::data::point::Point2D) -> Fractions {
        let fraction = |value: f32, (min, max): (f32, f32)| {
            if max > min {
                (value - min) / (max - min)
            } else {
                0.5
            }
        };
        (
            fraction(point.x, self.ranges[0]),
            fraction(point.y, self.ranges[1]),
        )
    }

    /// The pixel at `(norm_x, norm_y)`.
    #[inline(never)]
    fn place(&self, (norm_x, norm_y): Fractions) -> Point {
        let draw_area = self.plot;

        // Transform to screen coordinates (Y is flipped)
        // Saturating: the viewport may sit at the `i32` limits.
        let screen_x = draw_area
            .top_left
            .x
            .saturating_add((norm_x * (draw_area.size.width as f32 - 1.0)) as i32);
        let screen_y = draw_area
            .top_left
            .y
            .saturating_add(i32::try_from(draw_area.size.height).unwrap_or(i32::MAX))
            .saturating_sub(1)
            .saturating_sub((norm_y * (draw_area.size.height as f32 - 1.0)) as i32);

        // Keep far-away or non-finite data within a bounded distance of the
        // plot area so that line arithmetic cannot overflow `i32`.
        const SLACK: i32 = 1 << 16;
        let span = |len: u32| i32::try_from(len).unwrap_or(i32::MAX).min(1 << 20);
        let x_lo = draw_area.top_left.x.saturating_sub(SLACK);
        let x_hi = draw_area
            .top_left
            .x
            .saturating_add(span(draw_area.size.width))
            .saturating_add(SLACK);
        let y_lo = draw_area.top_left.y.saturating_sub(SLACK);
        let y_hi = draw_area
            .top_left
            .y
            .saturating_add(span(draw_area.size.height))
            .saturating_add(SLACK);

        Point::new(screen_x.clamp(x_lo, x_hi), screen_y.clamp(y_lo, y_hi))
    }

    /// [`Self::place`] without the final rounding, for sub-pixel-accurate
    /// anti-aliased rendering.
    #[cfg(feature = "anti-aliasing")]
    fn place_f32(&self, (norm_x, norm_y): Fractions) -> (f32, f32) {
        let draw_area = self.plot;
        let screen_x = draw_area.top_left.x as f32 + norm_x * (draw_area.size.width as f32 - 1.0);
        // Saturating: the viewport may sit at the `i32` limits.
        let bottom = draw_area
            .top_left
            .y
            .saturating_add(i32::try_from(draw_area.size.height).unwrap_or(i32::MAX))
            .saturating_sub(1);
        let screen_y = bottom as f32 - norm_y * (draw_area.size.height as f32 - 1.0);
        (screen_x, screen_y)
    }

    /// The line through `points`, cut at the fixed ranges.
    #[cfg(feature = "anti-aliasing")]
    fn cut_line<'s>(
        &'s self,
        points: impl Iterator<Item = crate::data::point::Point2D> + 's,
    ) -> CutLine<impl Iterator<Item = Option<Fractions>> + 's> {
        let points = points.map(|p| is_finite(&p).then(|| self.fractions(&p)));
        CutLine::new(points, self.cut, false)
    }

    /// The upper edge of the area fill under the line through the finite
    /// `points`.
    fn fill_edge<'s>(
        &'s self,
        points: impl Iterator<Item = crate::data::point::Point2D> + 's,
    ) -> impl Iterator<Item = Point> + 's {
        let points = points.map(|p| Some(self.fractions(&p)));
        CutLine::new(points, self.cut, true)
            .flatten()
            .map(|at| self.place(at))
    }
}

/// Whether `at` is within the range of every coordinate that `cut` names.
/// A value that rounds onto a limit is, and so is NaN (an infinite range).
fn in_range(at: Fractions, cut: [bool; 2]) -> bool {
    let outside = |v: f32| v < 0.0 || v > 1.0;
    !(cut[0] && outside(at.0) || cut[1] && outside(at.1))
}

/// The part of the segment `a`-`b` within the range of every coordinate that
/// `cut` names, in the same direction; an end in range is returned as it is.
/// `None` if there is none, or only a single point.
#[inline(never)]
fn cut_segment(a: Fractions, b: Fractions, cut: [bool; 2]) -> Option<[Fractions; 2]> {
    // Keeps the differences below finite.
    const FAR: f32 = f32::MAX / 4.0;
    let bound = |v: Fractions| [v.0.clamp(-FAR, FAR), v.1.clamp(-FAR, FAR)];
    let magnitude = |v: Fractions| v.0.abs().max(v.1.abs());
    // Measure from the end nearer to the range: from a far-away one, rounding
    // would swallow the difference.
    let swapped = magnitude(b) < magnitude(a);
    let (from, to) = if swapped { (b, a) } else { (a, b) };
    let (start, end) = (bound(from), bound(to));

    // Where the segment enters and leaves the range: how far along it, and
    // through which limit of which coordinate. No limit: at its end.
    let (mut enter, mut leave) = ((0.0, None), (1.0, None));
    for i in 0..2 {
        if !cut[i] {
            continue;
        }
        let delta = end[i] - start[i];
        if delta == 0.0 {
            if start[i] < 0.0 || start[i] > 1.0 {
                return None;
            }
            continue;
        }
        let (first, last) = if delta > 0.0 { (0.0, 1.0) } else { (1.0, 0.0) };
        let t = (first - start[i]) / delta;
        if t > enter.0 {
            enter = (t, Some((i, first)));
        }
        let t = (last - start[i]) / delta;
        if t < leave.0 {
            leave = (t, Some((i, last)));
        }
    }
    if enter.0 > leave.0 {
        return None;
    }

    let at = |(t, limit): (f32, Option<(usize, f32)>), end_point: Fractions| {
        let Some((crossed, value)) = limit else {
            return end_point;
        };
        let coordinate = |i: usize| {
            let v = start[i] + t * (end[i] - start[i]);
            if i == crossed {
                value
            } else if cut[i] {
                // Rounding must not leave the range.
                v.clamp(0.0, 1.0)
            } else {
                v
            }
        };
        (coordinate(0), coordinate(1))
    };
    let (first, last) = (at(enter, from), at(leave, to));
    if first == last {
        return None;
    }
    Some(if swapped {
        [last, first]
    } else {
        [first, last]
    })
}

/// The line through `points`, cut at the limits of the range. `None` is a gap,
/// in the points and in the result.
///
/// Points in range pass unchanged. Where a segment leaves the range, the line
/// ends at the limit, with its slope unchanged, and a gap follows; where one
/// enters, the line starts at the limit.
struct CutLine<I> {
    points: I,
    /// Whether x and y have a fixed range; the other coordinate is not cut.
    cut: [bool; 2],
    /// For an area fill: where the line is above or below the range, follow
    /// that limit instead of leaving a gap.
    along_limits: bool,
    last: Option<Fractions>,
    /// Steps that are due before the next point, in order.
    steps: [Option<Option<Fractions>>; 4],
}

impl<I: Iterator<Item = Option<Fractions>>> CutLine<I> {
    fn new(points: I, cut: [bool; 2], along_limits: bool) -> Self {
        Self {
            points,
            cut,
            along_limits,
            last: None,
            steps: [None; 4],
        }
    }
}

/// Fills `steps`, all taken, with those of a [`CutLine`] along the segment
/// `a`-`b`, which is not wholly in range. `a` may be repeated.
#[inline(never)]
fn cut_steps(
    a: Fractions,
    b: Fractions,
    cut: [bool; 2],
    along_limits: bool,
    steps: &mut [Option<Option<Fractions>>; 4],
) {
    // For a segment that only touches the range with an end: the line goes on
    // from `b` if that is the one.
    let from_b = in_range(b, cut).then_some(Some(b));
    if !along_limits {
        let gap = (!in_range(b, cut)).then_some(None);
        *steps = match cut_segment(a, b, cut) {
            Some([start, end]) => {
                let start = (!in_range(a, cut)).then_some(Some(start));
                [start, Some(Some(end)), gap, None]
            }
            None => [from_b, gap, None, None],
        };
        return;
    }
    let Some([a, b]) = cut_segment(a, b, [cut[0], false]) else {
        steps[0] = from_b;
        return;
    };
    let limit = |at: Fractions| {
        let y = if cut[1] { at.1.clamp(0.0, 1.0) } else { at.1 };
        Some(Some((at.0, y)))
    };
    *steps = match cut_segment(a, b, [false, cut[1]]) {
        Some([start, end]) => [limit(a), Some(Some(start)), Some(Some(end)), limit(b)],
        None => [limit(a), limit(b), None, None],
    };
}

impl<I: Iterator<Item = Option<Fractions>>> Iterator for CutLine<I> {
    type Item = Option<Fractions>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(step) = self.steps.iter_mut().find_map(Option::take) {
                return Some(step);
            }
            let point = self.points.next()?;
            let previous = core::mem::replace(&mut self.last, point);
            let Some(b) = point else {
                return Some(None);
            };
            match previous {
                Some(a) if !(in_range(a, self.cut) && in_range(b, self.cut)) => {
                    cut_steps(a, b, self.cut, self.along_limits, &mut self.steps);
                }
                None if !in_range(b, self.cut) => {}
                _ => return Some(point),
            }
        }
    }
}

/// The columns and rows an area fill may cover: the plot area.
#[derive(Clone, Copy)]
struct FillArea {
    left: i32,
    right: i32,
    top: i32,
    /// Last row of every filled column.
    baseline: i32,
}

impl FillArea {
    /// `None` for a plot area without pixels.
    fn new(plot: Rectangle) -> Option<Self> {
        if plot.size.width == 0 || plot.size.height == 0 {
            return None;
        }
        // The area is within the viewport, which `draw` bounds, so these
        // fit `i32`; saturate anyway.
        let end =
            |start: i32, len: u32| start.saturating_add(i32::try_from(len - 1).unwrap_or(i32::MAX));
        Some(Self {
            left: plot.top_left.x,
            right: end(plot.top_left.x, plot.size.width),
            top: plot.top_left.y,
            baseline: end(plot.top_left.y, plot.size.height),
        })
    }

    /// First filled row of column `x` below the segment `p1`-`p2` that spans
    /// it (only the baseline without one), or `None` if the column is not
    /// filled.
    ///
    /// The one place that decides where the fill ends, for the fill and for
    /// the anti-aliased line over it.
    fn column_top(&self, x: i32, segment: Option<(Point, Point)>) -> Option<i32> {
        if x < self.left || x > self.right {
            return None;
        }

        let mut curve_y = self.baseline;
        if let Some((p1, p2)) = segment {
            if p1.x == p2.x {
                curve_y = p1.y.min(p2.y);
            } else {
                // Linear interpolation between adjacent points, rounded
                // towards negative infinity in integers, so that the
                // edge is the same wherever the chart sits (also above
                // y = 0).
                let dx = i64::from(p2.x) - i64::from(p1.x);
                let num = (i64::from(x) - i64::from(p1.x)) * i64::from(p2.y - p1.y);
                curve_y = p1.y + (num * dx.signum()).div_euclid(dx.abs()) as i32;
            }
        }

        // Clip curve_y to chart area
        let top = curve_y.clamp(self.top, self.baseline);
        stroke_width_for(Point::new(x, top), Point::new(x, self.baseline), 1).map(|_| top)
    }
}

/// The first segment of the line through `points` that spans column `x`:
/// the one the area fill of that column follows.
fn segment_over(mut points: impl Iterator<Item = Point>, x: i32) -> Option<(Point, Point)> {
    let mut p1 = points.next()?;
    for p2 in points {
        if (p1.x <= x && x <= p2.x) || (p2.x <= x && x <= p1.x) {
            return Some((p1, p2));
        }
        p1 = p2;
    }
    None
}

/// What the line renderer is drawing, to colour its pixels again.
#[cfg(feature = "anti-aliasing")]
enum Drawn<'a> {
    /// `draw_aa_polyline_iter`: the segment between the first two points.
    /// The third is the one it looks ahead to.
    Segment(&'a core::cell::Cell<[Option<(f32, f32)>; 3]>),
    /// `draw_aa_polyline_max`: the coverages of the row.
    Row(&'a crate::render::aa::RowCoverage),
}

/// Colours of an anti-aliased line that lies partly on the area fill.
///
/// A draw target cannot be read back, so what lies under a pixel comes from
/// `fill_top`, the edge calculation of the fill itself.
#[cfg(feature = "anti-aliasing")]
struct FillBlender<'a, C: PixelColor, F> {
    drawn: Drawn<'a>,
    /// First filled row of a column, if it is filled.
    fill_top: F,
    /// Last row of every filled column.
    baseline: i32,
    /// Column and `fill_top` of the columns asked for last, by the low bits
    /// of the column: neighbouring rows of a segment share their columns.
    tops: [(i32, Option<i32>); 16],
    width: f32,
    line_color: C,
    /// Blends over the fill colour.
    aa: crate::render::aa::AntiAlias<C>,
}

#[cfg(feature = "anti-aliasing")]
impl<C: PixelColor, F: Fn(i32) -> Option<i32>> FillBlender<'_, C, F> {
    /// The colour for the line pixel `p`, to which the renderer gave `color`
    /// over the `anti_alias` colour.
    fn blend(&mut self, p: Point, color: C) -> C {
        let slot = &mut self.tops[(p.x & 15) as usize];
        if slot.0 != p.x {
            *slot = (p.x, (self.fill_top)(p.x));
        }
        let on_fill = matches!(slot.1, Some(top) if top <= p.y && p.y <= self.baseline);
        if !on_fill {
            return color;
        }
        // `color` alone does not tell how much the line covers.
        match self.drawn {
            // Ask the renderer for this pixel of this segment again, over the
            // fill.
            Drawn::Segment(window) => {
                let [Some(a), Some(b), _] = window.get() else {
                    return color;
                };
                let mut pixel = OnePixel { at: p, color };
                let Ok(()) = crate::render::aa::draw_aa_polyline_iter(
                    [a, b],
                    self.width,
                    self.line_color,
                    &self.aa,
                    &mut pixel,
                );
                pixel.color
            }
            Drawn::Row(row) => match row.get(p.x) {
                coverage if coverage < 1.0 => {
                    self.aa.mix(self.aa.background, self.line_color, coverage)
                }
                _ => self.line_color,
            },
        }
    }
}

/// A target of a single pixel that keeps the colour drawn there last.
#[cfg(feature = "anti-aliasing")]
struct OnePixel<C> {
    at: Point,
    color: C,
}

#[cfg(feature = "anti-aliasing")]
impl<C> Dimensions for OnePixel<C> {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(self.at, Size::new(1, 1))
    }
}

#[cfg(feature = "anti-aliasing")]
impl<C: PixelColor> DrawTarget for OnePixel<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, color) in pixels {
            if p == self.at {
                self.color = color;
            }
        }
        Ok(())
    }
}

/// The target an anti-aliased line is drawn into when the chart has an area
/// fill: line pixels on the fill are blended with the fill colour instead of
/// the `anti_alias` colour. The calls and their pixels stay the same.
#[cfg(feature = "anti-aliasing")]
struct OverFill<'a, C: PixelColor, D, F> {
    target: &'a mut D,
    blender: FillBlender<'a, C, F>,
}

#[cfg(feature = "anti-aliasing")]
impl<C: PixelColor, D: Dimensions, F> Dimensions for OverFill<'_, C, D, F> {
    fn bounding_box(&self) -> Rectangle {
        self.target.bounding_box()
    }
}

#[cfg(feature = "anti-aliasing")]
impl<C, D, F> DrawTarget for OverFill<'_, C, D, F>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
    F: Fn(i32) -> Option<i32>,
{
    type Color = C;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        let blender = &mut self.blender;
        self.target.draw_iter(
            pixels
                .into_iter()
                .map(|Pixel(p, color)| Pixel(p, blender.blend(p, color))),
        )
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        let blender = &mut self.blender;
        self.target.fill_contiguous(
            area,
            area.points()
                .zip(colors)
                .map(|(p, color)| blender.blend(p, color)),
        )
    }

    /// Only fully covered pixels arrive here: they have the line colour
    /// whatever lies below.
    fn fill_solid(&mut self, area: &Rectangle, color: C) -> Result<(), Self::Error> {
        self.target.fill_solid(area, color)
    }
}

impl<C: PixelColor> LineChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new line chart with default styling.
    ///
    /// This creates a line chart with:
    /// - Blue line color
    /// - 1-pixel line width
    /// - No area fill
    /// - No markers
    /// - No smoothing
    /// - Default margins (10 pixels on all sides)
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::prelude::*;
    /// use embedded_graphics::pixelcolor::Rgb565;
    ///
    /// let chart: LineChart<Rgb565> = LineChart::new();
    /// ```
    pub fn new() -> Self {
        Self {
            style: LineChartStyle::default(),
            config: ChartConfig::default(),
            grid: None,
            x_axis: None,
            y_axis: None,
        }
    }

    /// Create a builder for configuring the line chart.
    ///
    /// The builder pattern provides a fluent interface for configuring
    /// all aspects of the line chart before creation.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::prelude::*;
    /// use embedded_graphics::pixelcolor::Rgb565;
    ///
    /// let chart = LineChart::builder()
    ///     .line_color(Rgb565::BLUE)
    ///     .line_width(2)
    ///     .with_markers(MarkerStyle::default())
    ///     .build()?;
    /// # Ok::<(), embedded_charts::error::ChartError>(())
    /// ```
    pub fn builder() -> LineChartBuilder<C> {
        LineChartBuilder::new()
    }

    /// Set the line style configuration.
    ///
    /// This replaces the entire style configuration with the provided one.
    /// Use the builder pattern for more granular control.
    ///
    /// # Arguments
    ///
    /// * `style` - The new line chart style configuration
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::prelude::*;
    /// use embedded_graphics::pixelcolor::Rgb565;
    ///
    /// let mut chart = LineChart::new();
    /// let style = LineChartStyle {
    ///     line_color: Rgb565::RED,
    ///     line_width: 3,
    ///     fill_area: true,
    ///     fill_color: Some(Rgb565::CSS_LIGHT_CORAL),
    ///     markers: None,
    ///     ..Default::default()
    /// };
    /// chart.set_style(style);
    /// ```
    pub fn set_style(&mut self, style: LineChartStyle<C>) {
        self.style = style;
    }

    /// Get the current line style configuration.
    ///
    /// Returns a reference to the current style configuration,
    /// allowing inspection of current settings.
    ///
    /// # Returns
    ///
    /// A reference to the current `LineChartStyle`
    pub fn style(&self) -> &LineChartStyle<C> {
        &self.style
    }

    /// Set the chart configuration.
    ///
    /// This includes general chart settings like title, background color,
    /// margins, and grid visibility.
    ///
    /// # Arguments
    ///
    /// * `config` - The new chart configuration
    pub fn set_config(&mut self, config: ChartConfig<C>) {
        self.config = config;
    }

    /// Get the current chart configuration.
    ///
    /// # Returns
    ///
    /// A reference to the current `ChartConfig`
    pub fn config(&self) -> &ChartConfig<C> {
        &self.config
    }

    /// Set the grid system for the chart.
    ///
    /// The grid system draws background grid lines to help with data reading.
    /// Pass `None` to disable the grid.
    ///
    /// # Arguments
    ///
    /// * `grid` - Optional grid system configuration
    ///
    /// # Examples
    ///
    /// ```rust
    /// use embedded_charts::grid::{GridOrientation, GridSpacing, LinearGrid};
    /// use embedded_charts::prelude::*;
    /// use embedded_graphics::pixelcolor::Rgb565;
    ///
    /// let mut chart: LineChart<Rgb565> = LineChart::new();
    /// // Grid configuration is simplified in this example
    /// let grid: LinearGrid<Rgb565> = LinearGrid::new(GridOrientation::Horizontal, GridSpacing::DataUnits(10.0));
    /// // chart.set_grid(Some(grid)); // Grid system API still evolving
    /// # Ok::<(), embedded_charts::error::ChartError>(())
    /// ```
    pub fn set_grid(&mut self, grid: Option<crate::grid::GridSystem<C>>) {
        self.grid = grid;
    }

    /// Get the current grid system configuration.
    ///
    /// # Returns
    ///
    /// An optional reference to the current grid system
    pub fn grid(&self) -> Option<&crate::grid::GridSystem<C>> {
        self.grid.as_ref()
    }

    /// Whether the chart has an axis or a grid, visible or not.
    pub(super) fn has_axes_or_grid(&self) -> bool {
        self.x_axis.is_some() || self.y_axis.is_some() || self.grid.is_some()
    }

    /// Borrow everything the drawing code needs.
    pub(super) fn view(&self) -> LineView<'_, C> {
        LineView {
            chart: self,
            style: &self.style,
            margins: &self.config.margins,
        }
    }
}

impl<C: PixelColor> LineView<'_, C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// The mapping into the plot area: from the axis ranges if available,
    /// otherwise from the data bounds.
    ///
    /// Without the address of a view, for the drawing code (see [`LineView`]).
    fn mapping<X, Y>(
        chart: &LineChart<C>,
        margins: &Margins,
        data_bounds: &DataBounds<X, Y>,
        viewport: Rectangle,
    ) -> Mapping
    where
        X: Into<f32> + Copy + PartialOrd,
        Y: Into<f32> + Copy + PartialOrd,
    {
        let (x_axis, y_axis) = (&chart.x_axis, &chart.y_axis);
        Mapping {
            ranges: [
                match x_axis {
                    Some(axis) => (axis.min(), axis.max()),
                    None => (data_bounds.min_x.into(), data_bounds.max_x.into()),
                },
                match y_axis {
                    Some(axis) => (axis.min(), axis.max()),
                    None => (data_bounds.min_y.into(), data_bounds.max_y.into()),
                },
            ],
            cut: [x_axis.is_some(), y_axis.is_some()],
            plot: margins.apply_to(viewport),
        }
    }

    /// Transform data coordinates to screen coordinates
    #[cfg(test)]
    pub(super) fn transform_point(
        &self,
        point: &crate::data::point::Point2D,
        data_bounds: &DataBounds<f32, f32>,
        viewport: Rectangle,
    ) -> Point {
        let mapping = Self::mapping(self.chart, self.margins, data_bounds, viewport);
        mapping.place(mapping.fractions(point))
    }

    /// Draw markers at the finite data points in range
    fn draw_markers<D>(
        style: &LineChartStyle<C>,
        data: &[crate::data::point::Point2D],
        mapping: &Mapping,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if let Some(marker_style) = &style.markers {
            if marker_style.visible {
                for point in data.iter().filter(|p| is_finite(p)) {
                    let at = mapping.fractions(point);
                    if in_range(at, mapping.cut) {
                        Self::draw_marker(mapping.place(at), marker_style, target)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Draw a square `width` pixels wide, at least one, around `centre`, as
    /// far as it lies in `plot`.
    ///
    /// Takes values only: a reference into the chart or to its mapping given
    /// to a function that is not inlined links unused code (see [`LineView`]).
    #[inline(never)]
    fn draw_dot<D>(
        width: u32,
        color: C,
        centre: Point,
        plot: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let side = width.clamp(1, MAX_STROKE_WIDTH);
        let half = Point::new_equal((side / 2) as i32);
        let dot = Rectangle::new(centre - half, Size::new_equal(side));
        target
            .fill_solid(&dot.intersection(&plot), color)
            .map_err(|_| ChartError::RenderingError)
    }

    /// Draw the line through `points`, cut at the fixed ranges, segment by
    /// segment as the points arrive. A point that is not finite is a gap.
    fn draw_polyline<D, I>(
        style: &LineChartStyle<C>,
        points: I,
        mapping: &Mapping,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
        I: IntoIterator<Item = crate::data::point::Point2D>,
    {
        let cut = mapping.cut;
        let mut previous = None;
        for point in points {
            let at = is_finite(&point).then(|| mapping.fractions(&point));
            if let (Some(a), Some(b)) = (previous, at) {
                let ends = if in_range(a, cut) && in_range(b, cut) {
                    Some([a, b])
                } else {
                    cut_segment(a, b, cut)
                };
                if let Some([a, b]) = ends {
                    let (p1, p2) = (mapping.place(a), mapping.place(b));
                    if let Some(w) = stroke_width_for(p1, p2, style.line_width) {
                        let line_style = PrimitiveStyle::with_stroke(style.line_color, w);
                        Line::new(p1, p2)
                            .into_styled(line_style)
                            .draw(target)
                            .map_err(|_| ChartError::RenderingError)?;
                    }
                }
            }
            previous = at;
        }
        Ok(())
    }

    /// The Catmull-Rom curve through the points of `run` that smoothing
    /// draws; a straight segment for two points.
    ///
    /// Errors: fewer than two points.
    #[inline(always)]
    fn smoothed_curve<'p>(
        smooth_subdivisions: u32,
        run: &'p [crate::data::point::Point2D],
    ) -> ChartResult<crate::math::interpolation::InterpolationIter<'p>> {
        use crate::math::interpolation::{
            InterpolationConfig, InterpolationIter, InterpolationType,
        };

        let interpolation_config = InterpolationConfig {
            interpolation_type: InterpolationType::CatmullRom,
            subdivisions: if run.len() > 2 {
                smooth_subdivisions
            } else {
                1
            },
            tension: 0.5,
            closed: false,
        };
        InterpolationIter::new(run, &interpolation_config)
    }

    /// Smoothed rendering: area fill, and the line unless it is drawn
    /// anti-aliased (see `draw_smoothed_aa`), through a Catmull-Rom
    /// interpolation of each run of finite points of `data`.
    ///
    /// The interpolated points are streamed with [`InterpolationIter`]
    /// (bit-identical to [`CurveInterpolator::interpolate`]) instead of being
    /// collected into an array; each pass over the curve restarts a clone of
    /// the iterator.
    ///
    /// Kept out of line so that its temporaries are not added to the frame
    /// of the unsmoothed draw path.
    ///
    /// [`InterpolationIter`]: crate::math::interpolation::InterpolationIter
    /// [`CurveInterpolator::interpolate`]: crate::math::interpolation::CurveInterpolator::interpolate
    #[inline(never)]
    fn draw_smoothed<D>(
        style: &LineChartStyle<C>,
        data: &[crate::data::point::Point2D],
        mapping: &Mapping,
        draw_line: bool,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // All fills go below all lines, as runs may overlap in x.
        if style.fill_area {
            if let Some(fill_color) = style.fill_color {
                for run in finite_runs(data).filter(|run| run.len() > 1) {
                    let curve = Self::smoothed_curve(style.smooth_subdivisions, run)?;
                    Self::draw_area_fill(
                        || mapping.fill_edge(curve.clone()),
                        fill_color,
                        mapping,
                        target,
                    )?;
                }
            }
        }
        if draw_line {
            for run in finite_runs(data).filter(|run| run.len() > 1) {
                let curve = Self::smoothed_curve(style.smooth_subdivisions, run)?;
                Self::draw_polyline(style, curve, mapping, target)?;
            }
        }
        Ok(())
    }

    /// The anti-aliased line along the curve of [`Self::draw_smoothed`].
    ///
    /// The curve points lie too close together for the neighbour-only pixel
    /// ownership of `draw_aa_polyline_iter`, so they are collected (at most
    /// 256, 2 KiB) and every pixel is compared against all segments.
    ///
    /// Kept out of line, like `draw_smoothed`, so that the points and the
    /// curve iterator only cost stack when smoothing is on.
    #[cfg(feature = "anti-aliasing")]
    #[inline(never)]
    fn draw_smoothed_aa<D>(
        style: &LineChartStyle<C>,
        data: &[crate::data::point::Point2D],
        mapping: &Mapping,
        aa: &crate::render::aa::AntiAlias<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // `draw` refuses more points, for all runs together, than this holds.
        let mut screen = heapless::Vec::<(f32, f32), 256>::new();
        if let Some(fill_color) = Self::fill_color(style) {
            // Not `style`: a closure must not hold a pointer into the chart.
            let subdivisions = style.smooth_subdivisions;
            let curve = |run| {
                let curve = Self::smoothed_curve(subdivisions, run);
                curve.ok().into_iter().flatten()
            };
            return Self::draw_aa_over_fill(
                style,
                data,
                curve,
                Some(&mut screen),
                mapping,
                fill_color,
                aa,
                target,
            );
        }
        let row = crate::render::aa::RowCoverage::new();
        for run in finite_runs(data).filter(|run| run.len() > 1) {
            let curve = Self::smoothed_curve(style.smooth_subdivisions, run)?;
            let mut line = mapping.cut_line(curve);
            Self::draw_aa_pieces(style, &mut line, &mut screen, mapping, aa, &row, target)?;
        }
        Ok(())
    }

    /// Draw the pieces of `line`, a smoothed curve, between its gaps
    /// anti-aliased, each collected in `screen` first (see
    /// [`Self::draw_smoothed_aa`]). While `target` is drawn to, `row` holds the
    /// coverages of its pixels.
    ///
    /// A piece has no more points than the curve: where it is cut, the point
    /// at the limit takes the place of one outside the range.
    #[cfg(feature = "anti-aliasing")]
    fn draw_aa_pieces<D>(
        style: &LineChartStyle<C>,
        line: &mut impl Iterator<Item = Option<Fractions>>,
        screen: &mut heapless::Vec<(f32, f32), 256>,
        mapping: &Mapping,
        aa: &crate::render::aa::AntiAlias<C>,
        row: &crate::render::aa::RowCoverage,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let mut more = true;
        while more {
            screen.clear();
            let piece = core::iter::from_fn(|| {
                let step = line.next();
                more = step.is_some();
                step?
            });
            for at in piece {
                screen
                    .push(mapping.place_f32(at))
                    .map_err(|_| ChartError::MemoryFull)?;
            }
            crate::render::aa::draw_aa_polyline_max(
                screen,
                style.line_width as f32,
                style.line_color,
                aa,
                row,
                target,
            )
            .map_err(|_| ChartError::RenderingError)?;
        }
        Ok(())
    }

    /// Draw the pieces of `line` between its gaps anti-aliased.
    #[cfg(feature = "anti-aliasing")]
    fn draw_aa_line<D>(
        style: &LineChartStyle<C>,
        line: &mut impl Iterator<Item = Option<Fractions>>,
        mapping: &Mapping,
        aa: &crate::render::aa::AntiAlias<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // Each call takes one piece, with the gap behind it.
        let mut more = true;
        while more {
            crate::render::aa::draw_aa_polyline_iter(
                core::iter::from_fn(|| {
                    let step = line.next();
                    more = step.is_some();
                    step?.map(|at| mapping.place_f32(at))
                }),
                style.line_width as f32,
                style.line_color,
                aa,
                target,
            )
            .map_err(|_| ChartError::RenderingError)?;
        }
        Ok(())
    }

    /// The colour of the area fill, if the chart draws one.
    #[cfg(feature = "anti-aliasing")]
    fn fill_color(style: &LineChartStyle<C>) -> Option<C> {
        style.fill_color.filter(|_| style.fill_area)
    }

    /// The anti-aliased line of a chart with an area fill, which is drawn
    /// already: `curve` gives the points of the line through a run of finite
    /// points of `data`. A smoothed curve needs `screen` for its points on the
    /// screen (see [`Self::draw_smoothed_aa`]).
    ///
    /// Kept out of line, so that it costs charts without a fill no stack.
    #[cfg(feature = "anti-aliasing")]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn draw_aa_over_fill<'p, D, F, I>(
        style: &LineChartStyle<C>,
        data: &'p [crate::data::point::Point2D],
        curve: F,
        mut screen: Option<&mut heapless::Vec<(f32, f32), 256>>,
        mapping: &Mapping,
        fill_color: C,
        aa: &crate::render::aa::AntiAlias<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
        F: Fn(&'p [crate::data::point::Point2D]) -> I,
        I: Iterator<Item = crate::data::point::Point2D>,
    {
        let Some(area) = FillArea::new(mapping.plot) else {
            return Ok(());
        };
        // Runs may overlap in x; all of them are filled down to the baseline.
        let fill_top = |x: i32| {
            finite_runs(data)
                .filter_map(|run| {
                    let points = mapping.fill_edge(curve(run));
                    area.column_top(x, Some(segment_over(points, x)?))
                })
                .min()
        };
        let window = core::cell::Cell::new([None; 3]);
        let row = crate::render::aa::RowCoverage::new();
        let mut over_fill = OverFill {
            target,
            blender: FillBlender {
                drawn: if screen.is_some() {
                    Drawn::Row(&row)
                } else {
                    Drawn::Segment(&window)
                },
                fill_top,
                baseline: area.baseline,
                tops: [(i32::MIN, None); 16],
                width: style.line_width as f32,
                line_color: style.line_color,
                aa: aa.with_background(fill_color),
            },
        };
        for run in finite_runs(data) {
            let mut line = mapping.cut_line(curve(run));
            if let Some(screen) = screen.as_deref_mut() {
                Self::draw_aa_pieces(style, &mut line, screen, mapping, aa, &row, &mut over_fill)?;
                continue;
            }
            let mut line = core::iter::from_fn(|| {
                // Also at the end, where the renderer draws the last segment.
                let step = line.next();
                let [_, b, c] = window.get();
                window.set([b, c, step.flatten().map(|at| mapping.place_f32(at))]);
                step
            });
            Self::draw_aa_line(style, &mut line, mapping, aa, &mut over_fill)?;
        }
        Ok(())
    }

    /// Draw a single marker
    fn draw_marker<D>(
        center: Point,
        marker_style: &MarkerStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // Bounded so marker arithmetic cannot overflow `i32`.
        let size = marker_style.size.min(1 << 12);
        let style = PrimitiveStyle::with_fill(marker_style.color);
        let radius = size / 2;

        match marker_style.shape {
            MarkerShape::Circle => {
                Circle::new(
                    Point::new(center.x - radius as i32, center.y - radius as i32),
                    size,
                )
                .into_styled(style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
            }
            MarkerShape::Square => {
                Rectangle::new(
                    Point::new(center.x - radius as i32, center.y - radius as i32),
                    Size::new(size, size),
                )
                .into_styled(style)
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
            }
            MarkerShape::Diamond => {
                use crate::render::PrimitiveRenderer;
                use crate::style::FillStyle;

                let fill_style = FillStyle::solid(marker_style.color);
                PrimitiveRenderer::draw_diamond(center, size, None, Some(&fill_style), target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
            MarkerShape::Triangle => {
                use crate::render::PrimitiveRenderer;
                use crate::style::FillStyle;

                let fill_style = FillStyle::solid(marker_style.color);
                let half_size = size as i32 / 2;
                let p1 = Point::new(center.x, center.y - half_size);
                let p2 = Point::new(center.x - half_size, center.y + half_size);
                let p3 = Point::new(center.x + half_size, center.y + half_size);

                PrimitiveRenderer::draw_triangle(p1, p2, p3, None, Some(&fill_style), target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }

        Ok(())
    }

    /// The area fill under the straight segments of each run of finite points
    /// of `data`.
    ///
    /// Kept out of line, so that it costs charts without a fill no stack.
    #[inline(never)]
    fn draw_straight_fills<D>(
        data: &[crate::data::point::Point2D],
        mapping: &Mapping,
        fill_color: C,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        for run in finite_runs(data) {
            Self::draw_area_fill(
                || mapping.fill_edge(run.iter().copied()),
                fill_color,
                mapping,
                target,
            )?;
        }
        Ok(())
    }

    /// Draw area fill under the line.
    ///
    /// `screen_points` yields the line's points in screen coordinates; it
    /// is called once per pass, so no point buffer is needed. Each column
    /// is filled from the first segment (in line order) that spans it.
    ///
    /// Kept out of line, so that it costs charts without a fill no stack.
    #[inline(never)]
    fn draw_area_fill<D, F, I>(
        screen_points: F,
        fill_color: C,
        mapping: &Mapping,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
        F: Fn() -> I,
        I: Iterator<Item = Point>,
    {
        // One pass for the extent, and whether x never decreases along
        // the line (the common case, filled in a single further pass).
        let mut count = 0usize;
        let mut min_x = i32::MAX;
        let mut max_x = i32::MIN;
        let mut last_x = i32::MIN;
        let mut x_sorted = true;
        for p in screen_points() {
            count += 1;
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            x_sorted &= p.x >= last_x;
            last_x = p.x;
        }
        if count < 2 {
            return Ok(());
        }

        // Get the chart area (with margins applied)
        let Some(area) = FillArea::new(mapping.plot) else {
            return Ok(());
        };
        let line_style = PrimitiveStyle::with_stroke(fill_color, 1);

        // Fill column `x` from the curve, as found on segment `p1`-`p2`
        // (or the baseline when no segment spans it), to the baseline.
        let mut fill_column = |x: i32, segment: Option<(Point, Point)>| -> ChartResult<()> {
            if let Some(top) = area.column_top(x, segment) {
                Line::new(Point::new(x, top), Point::new(x, area.baseline))
                    .into_styled(line_style)
                    .draw(target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
            Ok(())
        };

        if x_sorted {
            // Segments arrive left to right: each column belongs to the
            // first segment reaching it, so walk them once.
            let mut points = screen_points();
            let (Some(mut p1), mut next_x) = (points.next(), min_x.max(area.left)) else {
                return Ok(());
            };
            for p2 in points {
                // Columns outside the chart area are never drawn: stop at
                // its right edge (also keeps `next_x + 1` from overflowing).
                while next_x <= p2.x && next_x <= area.right {
                    fill_column(next_x, Some((p1, p2)))?;
                    next_x += 1;
                }
                p1 = p2;
            }
        } else {
            // Arbitrary order: search the segments for every column.
            for x in min_x.max(area.left)..=max_x.min(area.right) {
                fill_column(x, segment_over(screen_points(), x))?;
            }
        }

        Ok(())
    }

    /// Draw the whole chart: background, grid, area fill and line through
    /// `points`, markers at `marker_points`, then the axes on top.
    ///
    /// The markers are mapped with the bounds of `points`, like the line.
    /// Points that are not finite are gaps in all of them. Nothing is drawn
    /// outside `viewport`.
    pub(super) fn draw<D>(
        &self,
        points: &[crate::data::point::Point2D],
        marker_points: &[crate::data::point::Point2D],
        config: &ChartConfig<C>,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        C: 'static,
        D: DrawTarget<Color = C>,
    {
        // Calculate data bounds (through the slice: `data.bounds()` iterates
        // over a copy of the whole series). Gaps do not count; without a
        // finite point this is an error.
        let data_bounds =
            crate::data::bounds::calculate_bounds(points.iter().copied().filter(is_finite))?;

        // A viewport reaching beyond +-2^20 is not a display: line and
        // arithmetic in embedded-graphics overflow `i32` there. Draw nothing.
        const LIMIT: i64 = 1 << 20;
        let far_x = viewport.top_left.x as i64 + viewport.size.width as i64;
        let far_y = viewport.top_left.y as i64 + viewport.size.height as i64;
        if (viewport.top_left.x as i64) < -LIMIT
            || (viewport.top_left.y as i64) < -LIMIT
            || far_x > LIMIT
            || far_y > LIMIT
        {
            return Ok(());
        }

        // Axis lines, ticks, labels, markers, wide strokes and smoothing
        // overshoot can all reach past the viewport: cut everything there.
        // Only now, as clipping overflows `i32` beyond the limit above.
        let target = &mut target.clipped(&viewport);

        // Draw background if specified
        if let Some(bg_color) = config.background_color {
            Rectangle::new(viewport.top_left, viewport.size)
                .into_styled(PrimitiveStyle::with_fill(bg_color))
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
        }

        // Margins that leave no plot area: nothing more to draw.
        let mapping = Self::mapping(self.chart, self.margins, &data_bounds, viewport);
        if mapping.plot.is_zero_sized() {
            return Ok(());
        }

        // First, draw grid lines from axes (background layer)
        {
            let chart_area = config.margins.apply_to(viewport);

            // Draw grid lines from X-axis
            if let Some(ref x_axis) = self.chart.x_axis {
                x_axis.draw_grid_lines(chart_area, chart_area, target)?;
            }

            // Draw grid lines from Y-axis
            if let Some(ref y_axis) = self.chart.y_axis {
                y_axis.draw_grid_lines(chart_area, chart_area, target)?;
            }
        }

        // Draw grid if present (legacy grid system)
        if let Some(ref grid) = self.chart.grid {
            let chart_area = config.margins.apply_to(viewport);
            grid.draw(chart_area, target)?;
        }

        // Lines, area fill and markers are drawn while iterating over the
        // data: no screen-point buffer and no copy of the series, so the
        // draw path's stack use does not grow with the series capacity.
        #[cfg(feature = "anti-aliasing")]
        let anti_alias = self.style.anti_alias.as_ref();
        #[cfg(not(feature = "anti-aliasing"))]
        let anti_alias: Option<&()> = None;

        let smoothed = self.style.smooth && points.len() > 2;
        if smoothed {
            // The smoothed curve is limited to the capacity of the chart's
            // data series, as it always was: (n - 1) segments of
            // max(subdivisions, 1) points each, plus the last point. Gaps
            // count too, so the limit does not depend on where they are.
            let segments = (points.len() - 1) as u64;
            if segments * u64::from(self.style.smooth_subdivisions.max(1)) + 1 > 256 {
                return Err(ChartError::MemoryFull);
            }
            // The smoothing buffers live in their own frame, so they only
            // cost stack when smoothing is on.
            Self::draw_smoothed(self.style, points, &mapping, anti_alias.is_none(), target)?;
            #[cfg(feature = "anti-aliasing")]
            if let Some(aa) = anti_alias {
                Self::draw_smoothed_aa(self.style, points, &mapping, aa, target)?;
            }
        } else {
            if self.style.fill_area {
                if let Some(fill_color) = self.style.fill_color {
                    Self::draw_straight_fills(points, &mapping, fill_color, target)?;
                }
            }
            if anti_alias.is_none() {
                Self::draw_polyline(self.style, points.iter().copied(), &mapping, target)?;
            }
        }

        // Anti-aliased lines through the raw data points; a smoothed one is
        // drawn above.
        #[cfg(feature = "anti-aliasing")]
        if let Some(aa) = anti_alias.filter(|_| !smoothed) {
            if let Some(fill_color) = Self::fill_color(self.style) {
                Self::draw_aa_over_fill(
                    self.style,
                    points,
                    |run| run.iter().copied(),
                    None,
                    &mapping,
                    fill_color,
                    aa,
                    target,
                )?;
            } else {
                let mut line = mapping.cut_line(points.iter().copied());
                Self::draw_aa_line(self.style, &mut line, &mapping, aa, target)?;
            }
        }

        // One point has no segment: without a marker on it, a dot shows it.
        let marked = self.style.markers.as_ref().is_some_and(|m| m.visible);
        if points.len() == 1 && !marked {
            let at = mapping.fractions(&points[0]);
            if in_range(at, mapping.cut) {
                let (width, color) = (self.style.line_width, self.style.line_color);
                Self::draw_dot(width, color, mapping.place(at), mapping.plot, target)?;
            }
        }

        // Draw markers
        Self::draw_markers(self.style, marker_points, &mapping, target)?;

        // Finally, draw axis lines, ticks, and labels (foreground layer)
        {
            let chart_area = config.margins.apply_to(viewport);

            // Draw X-axis (without grid lines)
            if let Some(ref x_axis) = self.chart.x_axis {
                x_axis.draw_axis_only(chart_area, target)?;
            }

            // Draw Y-axis (without grid lines)
            if let Some(ref y_axis) = self.chart.y_axis {
                y_axis.draw_axis_only(chart_area, target)?;
            }
        }

        Ok(())
    }
}

impl<C: PixelColor> Default for LineChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor + 'static> Chart<C> for LineChart<C>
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

        let points = data.as_slice();
        // The data goes where the grid and axes go: by the config passed
        // here, not the one the chart stores.
        LineView {
            margins: &config.margins,
            ..self.view()
        }
        .draw(points, points, config, viewport, target)
    }
}

impl<C: PixelColor> Default for LineChartStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self {
            line_color: embedded_graphics::pixelcolor::Rgb565::BLUE.into(),
            line_width: 1,
            fill_area: false,
            fill_color: None,
            markers: None,
            smooth: false,
            smooth_subdivisions: 8,
            #[cfg(feature = "anti-aliasing")]
            anti_alias: None,
        }
    }
}

impl<C: PixelColor> Default for MarkerStyle<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self {
            shape: MarkerShape::Circle,
            size: 4,
            color: embedded_graphics::pixelcolor::Rgb565::RED.into(),
            visible: true,
        }
    }
}

/// Builder for line charts
#[derive(Debug)]
pub struct LineChartBuilder<C: PixelColor> {
    style: LineChartStyle<C>,
    config: ChartConfig<C>,
    grid: Option<crate::grid::GridSystem<C>>,
    x_axis: Option<crate::axes::LinearAxis<f32, C>>,
    y_axis: Option<crate::axes::LinearAxis<f32, C>>,
}

impl<C: PixelColor> LineChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new line chart builder
    pub fn new() -> Self {
        Self {
            style: LineChartStyle::default(),
            config: ChartConfig::default(),
            grid: None,
            x_axis: None,
            y_axis: None,
        }
    }

    /// Set the line color
    pub fn line_color(mut self, color: C) -> Self {
        self.style.line_color = color;
        self
    }

    /// Draw the line anti-aliased, blended against `background` (the
    /// color the chart line is drawn over; where it lies on the area fill,
    /// the fill color is used instead). With [`Self::smooth`] the
    /// anti-aliased line follows the smoothed curve. Requires the
    /// `anti-aliasing` feature; see [`crate::render::aa::AntiAlias::over`].
    #[cfg(feature = "anti-aliasing")]
    pub fn anti_alias(mut self, background: C) -> Self
    where
        C: Into<embedded_graphics::pixelcolor::Rgb888>,
        embedded_graphics::pixelcolor::Rgb888: Into<C>,
    {
        self.style.anti_alias = Some(crate::render::aa::AntiAlias::over(background));
        self
    }

    /// Set the line width
    pub fn line_width(mut self, width: u32) -> Self {
        self.style.line_width = width.clamp(1, 10);
        self
    }

    /// Enable area filling with the specified color
    pub fn fill_area(mut self, color: C) -> Self {
        self.style.fill_area = true;
        self.style.fill_color = Some(color);
        self
    }

    /// Add markers to data points
    pub fn with_markers(mut self, marker_style: MarkerStyle<C>) -> Self {
        self.style.markers = Some(marker_style);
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

    /// Set the margins of the chart's stored config.
    ///
    /// `draw` places data, grid and axes with the margins of the config
    /// passed to it: pass [`LineChart::config`] to draw with these.
    pub fn margins(mut self, margins: Margins) -> Self {
        self.config.margins = margins;
        self
    }

    /// Enable smooth line rendering: a Catmull-Rom curve through the data
    /// points, which the line and the area fill follow, also with
    /// `anti_alias`. See [`LineChartStyle::smooth`] for the limits.
    pub fn smooth(mut self, smooth: bool) -> Self {
        self.style.smooth = smooth;
        self
    }

    /// Set the number of subdivisions for smooth curves
    pub fn smooth_subdivisions(mut self, subdivisions: u32) -> Self {
        self.style.smooth_subdivisions = subdivisions.clamp(2, 16);
        self
    }

    /// Set the grid system
    pub fn with_grid(mut self, grid: crate::grid::GridSystem<C>) -> Self {
        self.grid = Some(grid);
        self
    }

    /// Set the X-axis configuration
    pub fn with_x_axis(mut self, axis: crate::axes::LinearAxis<f32, C>) -> Self {
        self.x_axis = Some(axis);
        self
    }

    /// Set the Y-axis configuration
    pub fn with_y_axis(mut self, axis: crate::axes::LinearAxis<f32, C>) -> Self {
        self.y_axis = Some(axis);
        self
    }
}

impl<C: PixelColor + 'static> ChartBuilder<C> for LineChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Chart = LineChart<C>;
    type Error = ChartError;

    fn build(self) -> Result<Self::Chart, Self::Error> {
        Ok(LineChart {
            style: self.style,
            config: self.config,
            grid: self.grid,
            x_axis: self.x_axis,
            y_axis: self.y_axis,
        })
    }
}

impl<C: PixelColor> Default for LineChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor + 'static> AxisChart<C> for LineChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type XAxis = crate::axes::LinearAxis<f32, C>;
    type YAxis = crate::axes::LinearAxis<f32, C>;

    fn set_x_axis(&mut self, axis: crate::axes::LinearAxis<f32, C>) {
        self.x_axis = Some(axis);
    }

    fn set_y_axis(&mut self, axis: crate::axes::LinearAxis<f32, C>) {
        self.y_axis = Some(axis);
    }

    fn x_axis(&self) -> ChartResult<&crate::axes::LinearAxis<f32, C>> {
        self.x_axis.as_ref().ok_or(ChartError::InvalidConfiguration)
    }

    fn y_axis(&self) -> ChartResult<&crate::axes::LinearAxis<f32, C>> {
        self.y_axis.as_ref().ok_or(ChartError::InvalidConfiguration)
    }
}

/// Animated line chart that extends LineChart with animation capabilities
#[cfg(feature = "animations")]
#[derive(Debug)]
pub struct AnimatedLineChart<C: PixelColor> {
    /// Base line chart
    base_chart: LineChart<C>,
    /// Current animated data (interpolated values)
    current_data: Option<crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>>,
}

#[cfg(feature = "animations")]
impl<C: PixelColor + 'static> AnimatedLineChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new animated line chart
    pub fn new() -> Self {
        Self {
            base_chart: LineChart::new(),
            current_data: None,
        }
    }

    /// Create a builder for configuring the animated line chart
    pub fn builder() -> AnimatedLineChartBuilder<C> {
        AnimatedLineChartBuilder::new()
    }

    /// Set the line style
    pub fn set_style(&mut self, style: LineChartStyle<C>) {
        self.base_chart.set_style(style);
    }

    /// Get the current line style
    pub fn style(&self) -> &LineChartStyle<C> {
        self.base_chart.style()
    }

    /// Set the chart configuration
    pub fn set_config(&mut self, config: ChartConfig<C>) {
        self.base_chart.set_config(config);
    }

    /// Get the chart configuration
    pub fn config(&self) -> &ChartConfig<C> {
        self.base_chart.config()
    }

    /// Set the grid system
    pub fn set_grid(&mut self, grid: Option<crate::grid::GridSystem<C>>) {
        self.base_chart.set_grid(grid);
    }

    /// Get the grid system
    pub fn grid(&self) -> Option<&crate::grid::GridSystem<C>> {
        self.base_chart.grid()
    }

    /// Set the current animated data for rendering
    pub fn set_animated_data(
        &mut self,
        data: Option<crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>>,
    ) {
        self.current_data = data;
    }

    /// Get the current animated data
    pub fn animated_data(
        &self,
    ) -> Option<&crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>> {
        self.current_data.as_ref()
    }

    /// Get access to the base chart for configuration
    pub fn base_chart(&self) -> &LineChart<C> {
        &self.base_chart
    }

    /// Get mutable access to the base chart for configuration
    pub fn base_chart_mut(&mut self) -> &mut LineChart<C> {
        &mut self.base_chart
    }

    /// Interpolate between two data series using a ChartAnimator
    pub fn interpolate_with_animator(
        animator: &crate::animation::ChartAnimator<
            crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>,
        >,
        progress: crate::animation::Progress,
    ) -> Option<crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>> {
        // Interpolate in place from the borrowed states: no copies of the two
        // series are made on the stack.
        let mut result = crate::data::series::StaticDataSeries::new();
        if animator.value_into(progress, &mut result) {
            Some(result)
        } else {
            None
        }
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor + 'static> Default for AnimatedLineChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor + 'static> Chart<C> for AnimatedLineChart<C>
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
        Self::Data: crate::data::DataSeries,
        <Self::Data as crate::data::DataSeries>::Item: crate::data::DataPoint,
        <<Self::Data as crate::data::DataSeries>::Item as crate::data::DataPoint>::X:
            Into<f32> + Copy + PartialOrd,
        <<Self::Data as crate::data::DataSeries>::Item as crate::data::DataPoint>::Y:
            Into<f32> + Copy + PartialOrd,
    {
        // Use animated data if available, otherwise use provided data
        if let Some(ref animated_data) = self.current_data {
            self.base_chart
                .draw(animated_data, config, viewport, target)
        } else {
            self.base_chart.draw(data, config, viewport, target)
        }
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor + 'static> crate::chart::traits::AnimatedChart<C> for AnimatedLineChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type AnimatedData = crate::data::series::StaticDataSeries<crate::data::point::Point2D, 256>;

    fn draw_animated<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: Rectangle,
        target: &mut D,
        _progress: crate::animation::Progress,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // Use the provided data which should already be interpolated by the caller
        self.base_chart.draw(data, config, viewport, target)
    }

    fn create_transition_animator(
        &self,
        from_data: Self::AnimatedData,
        to_data: Self::AnimatedData,
        easing: crate::animation::EasingFunction,
    ) -> crate::animation::ChartAnimator<Self::AnimatedData> {
        crate::animation::ChartAnimator::new(from_data, to_data, easing)
    }

    fn extract_animated_data(&self, data: &Self::Data) -> ChartResult<Self::AnimatedData> {
        // Clone the data series for animation
        Ok(data.clone())
    }
}

/// Builder for animated line charts
#[cfg(feature = "animations")]
#[derive(Debug)]
pub struct AnimatedLineChartBuilder<C: PixelColor> {
    base_builder: LineChartBuilder<C>,
    frame_rate: u32,
}

#[cfg(feature = "animations")]
impl<C: PixelColor + 'static> AnimatedLineChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new animated line chart builder
    pub fn new() -> Self {
        Self {
            base_builder: LineChartBuilder::new(),
            frame_rate: 60,
        }
    }

    /// Set the target frame rate
    pub fn frame_rate(mut self, fps: u32) -> Self {
        self.frame_rate = fps.clamp(1, 120);
        self
    }

    /// Set the line color
    pub fn line_color(mut self, color: C) -> Self {
        self.base_builder = self.base_builder.line_color(color);
        self
    }

    /// Draw the line anti-aliased, blended against `background` (the
    /// color the chart line is drawn over; where it lies on the area fill,
    /// the fill color is used instead). With [`Self::smooth`] the
    /// anti-aliased line follows the smoothed curve. Requires the
    /// `anti-aliasing` feature; see [`crate::render::aa::AntiAlias::over`].
    #[cfg(feature = "anti-aliasing")]
    pub fn anti_alias(mut self, background: C) -> Self
    where
        C: Into<embedded_graphics::pixelcolor::Rgb888>,
        embedded_graphics::pixelcolor::Rgb888: Into<C>,
    {
        self.base_builder = self.base_builder.anti_alias(background);
        self
    }

    /// Set the line width
    pub fn line_width(mut self, width: u32) -> Self {
        self.base_builder = self.base_builder.line_width(width);
        self
    }

    /// Enable area fill with color
    pub fn fill_area(mut self, color: C) -> Self {
        self.base_builder = self.base_builder.fill_area(color);
        self
    }

    /// Add markers to data points
    pub fn with_markers(mut self, marker_style: MarkerStyle<C>) -> Self {
        self.base_builder = self.base_builder.with_markers(marker_style);
        self
    }

    /// Set the chart title
    ///
    /// At most 64 bytes are kept: a longer title is cut at the last character
    /// boundary that fits.
    ///
    /// The title is stored in the chart's config; this chart does not draw it.
    pub fn with_title(mut self, title: &str) -> Self {
        self.base_builder = self.base_builder.with_title(title);
        self
    }

    /// Set the background color
    pub fn background_color(mut self, color: C) -> Self {
        self.base_builder = self.base_builder.background_color(color);
        self
    }

    /// Set chart margins
    pub fn margins(mut self, margins: Margins) -> Self {
        self.base_builder = self.base_builder.margins(margins);
        self
    }

    /// Enable smooth lines; see [`LineChartBuilder::smooth`].
    pub fn smooth(mut self, smooth: bool) -> Self {
        self.base_builder = self.base_builder.smooth(smooth);
        self
    }

    /// Set the number of subdivisions for smooth curves
    pub fn smooth_subdivisions(mut self, subdivisions: u32) -> Self {
        self.base_builder = self.base_builder.smooth_subdivisions(subdivisions);
        self
    }

    /// Add grid system
    pub fn with_grid(mut self, grid: crate::grid::GridSystem<C>) -> Self {
        self.base_builder = self.base_builder.with_grid(grid);
        self
    }

    /// Add X-axis
    pub fn with_x_axis(mut self, axis: crate::axes::LinearAxis<f32, C>) -> Self {
        self.base_builder = self.base_builder.with_x_axis(axis);
        self
    }

    /// Add Y-axis
    pub fn with_y_axis(mut self, axis: crate::axes::LinearAxis<f32, C>) -> Self {
        self.base_builder = self.base_builder.with_y_axis(axis);
        self
    }

    /// Build the animated line chart
    pub fn build(self) -> ChartResult<AnimatedLineChart<C>> {
        let base_chart = self.base_builder.build()?;

        Ok(AnimatedLineChart {
            base_chart,
            current_data: None,
        })
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor + 'static> Default for AnimatedLineChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use crate::data::series::StaticDataSeries;
    use crate::data::{DataBounds, Point2D};
    use crate::grid::GridSystem;
    use embedded_graphics::mock_display::MockDisplay;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::primitives::Rectangle;

    #[test]
    fn test_line_chart_creation() {
        let chart: LineChart<Rgb565> = LineChart::new();
        assert_eq!(chart.style().line_width, 1);
        assert_eq!(chart.style().line_color, Rgb565::BLUE);
        assert!(!chart.style().fill_area);
        assert!(chart.style().fill_color.is_none());
        assert!(chart.style().markers.is_none());
        assert!(!chart.style().smooth);
        assert_eq!(chart.style().smooth_subdivisions, 8);
    }

    #[test]
    fn test_line_chart_builder() {
        let chart = LineChart::builder()
            .line_color(Rgb565::RED)
            .line_width(3)
            .build()
            .unwrap();

        assert_eq!(chart.style().line_color, Rgb565::RED);
        assert_eq!(chart.style().line_width, 3);
    }

    #[test]
    fn test_marker_style() {
        let marker = MarkerStyle {
            shape: MarkerShape::Diamond,
            size: 8,
            color: Rgb565::GREEN,
            visible: true,
        };

        assert_eq!(marker.shape, MarkerShape::Diamond);
        assert_eq!(marker.size, 8);
        assert_eq!(marker.color, Rgb565::GREEN);
        assert!(marker.visible);
    }

    #[test]
    fn test_line_chart_default() {
        let chart: LineChart<Rgb565> = LineChart::default();
        assert_eq!(chart.style().line_color, Rgb565::BLUE);
        assert_eq!(chart.style().line_width, 1);
    }

    #[test]
    fn test_line_chart_style_default() {
        let style: LineChartStyle<Rgb565> = LineChartStyle::default();
        assert_eq!(style.line_color, Rgb565::BLUE);
        assert_eq!(style.line_width, 1);
        assert!(!style.fill_area);
        assert!(style.fill_color.is_none());
        assert!(style.markers.is_none());
        assert!(!style.smooth);
        assert_eq!(style.smooth_subdivisions, 8);
    }

    #[test]
    fn test_marker_style_default() {
        let marker: MarkerStyle<Rgb565> = MarkerStyle::default();
        assert_eq!(marker.shape, MarkerShape::Circle);
        assert_eq!(marker.size, 4);
        assert_eq!(marker.color, Rgb565::RED);
        assert!(marker.visible);
    }

    #[test]
    fn test_line_chart_builder_default() {
        let builder: LineChartBuilder<Rgb565> = LineChartBuilder::default();
        let chart = builder.build().unwrap();
        assert_eq!(chart.style().line_color, Rgb565::BLUE);
    }

    #[test]
    fn test_setters() {
        let mut chart: LineChart<Rgb565> = LineChart::new();

        // Test style setter
        let style = LineChartStyle {
            line_color: Rgb565::MAGENTA,
            line_width: 5,
            fill_area: true,
            fill_color: Some(Rgb565::CYAN),
            markers: Some(MarkerStyle::default()),
            smooth: true,
            smooth_subdivisions: 12,
            #[cfg(feature = "anti-aliasing")]
            anti_alias: None,
        };
        chart.set_style(style.clone());
        assert_eq!(chart.style().line_color, Rgb565::MAGENTA);
        assert_eq!(chart.style().line_width, 5);
        assert!(chart.style().fill_area);

        // Test config setter
        let config = ChartConfig {
            title: None,
            background_color: Some(Rgb565::BLACK),
            margins: Margins::all(20),
            show_grid: true,
            grid_color: Some(Rgb565::CSS_GRAY),
        };
        chart.set_config(config);
        assert_eq!(chart.config().margins.top, 20);

        // Test grid setter
        let grid = GridSystem::new();
        chart.set_grid(Some(grid));
        assert!(chart.grid().is_some());

        chart.set_grid(None);
        assert!(chart.grid().is_none());
    }

    #[test]
    fn test_builder_all_options() {
        let grid = GridSystem::new();
        let x_axis = LinearAxis::new(
            0.0,
            100.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        );
        let y_axis = LinearAxis::new(0.0, 50.0, AxisOrientation::Vertical, AxisPosition::Left);

        let chart = LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(4)
            .fill_area(Rgb565::CSS_LIGHT_GREEN)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Square,
                size: 6,
                color: Rgb565::RED,
                visible: true,
            })
            .smooth(true)
            .smooth_subdivisions(16)
            .with_title("Test Chart")
            .background_color(Rgb565::BLACK)
            .margins(Margins::new(5, 10, 15, 20))
            .with_grid(grid)
            .with_x_axis(x_axis)
            .with_y_axis(y_axis)
            .build()
            .unwrap();

        assert_eq!(chart.style().line_color, Rgb565::GREEN);
        assert_eq!(chart.style().line_width, 4);
        assert!(chart.style().fill_area);
        assert_eq!(chart.style().fill_color, Some(Rgb565::CSS_LIGHT_GREEN));
        assert!(chart.style().markers.is_some());
        assert!(chart.style().smooth);
        assert_eq!(chart.style().smooth_subdivisions, 16);
        assert_eq!(chart.config().margins.top, 5);
        assert_eq!(chart.config().margins.right, 10);
        assert_eq!(chart.config().margins.bottom, 15);
        assert_eq!(chart.config().margins.left, 20);
        assert!(chart.grid().is_some());
    }

    #[test]
    fn test_builder_edge_cases() {
        // Test line width clamping
        let chart: LineChart<Rgb565> = LineChart::builder()
            .line_width(50) // Should be clamped to 10
            .build()
            .unwrap();
        assert_eq!(chart.style().line_width, 10); // Clamped to 10, not 20

        // Test smooth subdivisions clamping
        let chart: LineChart<Rgb565> = LineChart::builder()
            .smooth(true)
            .smooth_subdivisions(100) // Should be clamped to 16
            .build()
            .unwrap();
        assert_eq!(chart.style().smooth_subdivisions, 16);

        // Test minimum subdivisions
        let chart: LineChart<Rgb565> = LineChart::builder()
            .smooth(true)
            .smooth_subdivisions(0) // Should be clamped to 2
            .build()
            .unwrap();
        assert_eq!(chart.style().smooth_subdivisions, 2);
    }

    #[test]
    fn test_transform_point_no_axes() {
        let chart: LineChart<Rgb565> = LineChart::new();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let bounds = DataBounds::<f32, f32> {
            min_x: 0.0,
            max_x: 10.0,
            min_y: 0.0,
            max_y: 20.0,
        };

        // Test origin point
        let point = Point2D::new(0.0, 0.0);
        let screen_point = chart.view().transform_point(&point, &bounds, viewport);
        assert_eq!(screen_point.x, 10); // Left margin
        assert_eq!(screen_point.y, 89); // Bottom minus margin

        // Test max point
        let point = Point2D::new(10.0, 20.0);
        let screen_point = chart.view().transform_point(&point, &bounds, viewport);
        assert_eq!(screen_point.x, 189); // Right minus margin
        assert_eq!(screen_point.y, 10); // Top margin
    }

    #[test]
    fn test_transform_point_equal_bounds() {
        let chart: LineChart<Rgb565> = LineChart::new();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));

        // Test with equal min/max bounds
        let bounds = DataBounds::<f32, f32> {
            min_x: 5.0,
            max_x: 5.0,
            min_y: 10.0,
            max_y: 10.0,
        };

        let point = Point2D::new(5.0, 10.0);
        let screen_point = chart.view().transform_point(&point, &bounds, viewport);

        // Should center the point
        assert_eq!(screen_point.x, 99); // Center X
        assert_eq!(screen_point.y, 50); // Center Y
    }

    /// `draw` rejects such viewports first, so only the function itself can
    /// show that its offsets do not overflow.
    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn test_transform_point_f32_near_i32_limits() {
        let chart: LineChart<Rgb565> = LineChart::new();
        let bounds = DataBounds::<f32, f32> {
            min_x: 0.0,
            max_x: 10.0,
            min_y: 0.0,
            max_y: 20.0,
        };
        let point = Point2D::new(0.0, 0.0);
        for corner in [i32::MIN, i32::MAX - 5] {
            let viewport = Rectangle::new(Point::new(corner, corner), Size::new(200, 100));
            let exact = chart.view().transform_point(&point, &bounds, viewport);
            let (x, y) = {
                let mapping = LineView::mapping(&chart, &chart.config.margins, &bounds, viewport);
                mapping.place_f32(mapping.fractions(&point))
            };
            assert_eq!((x, y), (exact.x as f32, exact.y as f32), "{corner}");
        }
    }

    #[test]
    fn test_draw_empty_data() {
        let chart: LineChart<Rgb565> = LineChart::new();
        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(matches!(result, Err(ChartError::InsufficientData)));
    }

    #[test]
    fn test_draw_single_point() {
        let chart: LineChart<Rgb565> = LineChart::new();
        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(5.0, 10.0)).unwrap();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_draw_with_background() {
        let chart = LineChart::builder()
            .background_color(Rgb565::BLACK)
            .build()
            .unwrap();

        let config = ChartConfig {
            background_color: Some(Rgb565::WHITE),
            ..Default::default()
        };

        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, 0.0)).unwrap();
        data.push(Point2D::new(10.0, 10.0)).unwrap();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_draw_all_marker_shapes() {
        let shapes = [
            MarkerShape::Circle,
            MarkerShape::Square,
            MarkerShape::Diamond,
            MarkerShape::Triangle,
        ];

        for shape in shapes {
            let chart = LineChart::builder()
                .with_markers(MarkerStyle {
                    shape,
                    size: 6,
                    color: Rgb565::RED,
                    visible: true,
                })
                .build()
                .unwrap();

            let config = ChartConfig::default();
            let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
            let mut display: MockDisplay<Rgb565> = MockDisplay::new();
            display.set_allow_overdraw(true);
            display.set_allow_out_of_bounds_drawing(true);

            let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
            data.push(Point2D::new(0.0, 0.0)).unwrap();
            data.push(Point2D::new(5.0, 10.0)).unwrap();
            data.push(Point2D::new(10.0, 5.0)).unwrap();

            let result = chart.draw(&data, &config, viewport, &mut display);
            assert!(result.is_ok(), "Failed to draw marker shape: {shape:?}");
        }
    }

    #[test]
    fn test_draw_invisible_markers() {
        let chart = LineChart::builder()
            .with_markers(MarkerStyle {
                shape: MarkerShape::Circle,
                size: 6,
                color: Rgb565::RED,
                visible: false, // Invisible
            })
            .build()
            .unwrap();

        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, 0.0)).unwrap();
        data.push(Point2D::new(10.0, 10.0)).unwrap();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_draw_with_area_fill() {
        let chart = LineChart::builder()
            .line_color(Rgb565::BLUE)
            .fill_area(Rgb565::CSS_LIGHT_BLUE)
            .build()
            .unwrap();

        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, 5.0)).unwrap();
        data.push(Point2D::new(5.0, 15.0)).unwrap();
        data.push(Point2D::new(10.0, 10.0)).unwrap();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_draw_smooth_curve() {
        let chart = LineChart::builder()
            .line_color(Rgb565::GREEN)
            .smooth(true)
            .smooth_subdivisions(8)
            .build()
            .unwrap();

        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, 0.0)).unwrap();
        data.push(Point2D::new(5.0, 20.0)).unwrap();
        data.push(Point2D::new(10.0, 10.0)).unwrap();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_draw_smooth_curve_insufficient_points() {
        let chart = LineChart::builder().smooth(true).build().unwrap();

        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, 0.0)).unwrap();
        data.push(Point2D::new(10.0, 10.0)).unwrap();

        // Should fall back to regular line with only 2 points
        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_draw_with_axes() {
        let mut chart: LineChart<Rgb565> = LineChart::new();
        let x_axis = LinearAxis::new(
            0.0,
            100.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        );
        let y_axis = LinearAxis::new(0.0, 50.0, AxisOrientation::Vertical, AxisPosition::Left);

        chart.set_x_axis(x_axis);
        chart.set_y_axis(y_axis);

        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, 0.0)).unwrap();
        data.push(Point2D::new(50.0, 25.0)).unwrap();
        data.push(Point2D::new(100.0, 50.0)).unwrap();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_axis_getters() {
        let mut chart: LineChart<Rgb565> = LineChart::new();

        // Test missing axes
        assert!(matches!(
            chart.x_axis(),
            Err(ChartError::InvalidConfiguration)
        ));
        assert!(matches!(
            chart.y_axis(),
            Err(ChartError::InvalidConfiguration)
        ));

        // Test with axes
        let x_axis = LinearAxis::new(
            0.0,
            100.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        );
        let y_axis = LinearAxis::new(0.0, 50.0, AxisOrientation::Vertical, AxisPosition::Left);

        chart.set_x_axis(x_axis);
        chart.set_y_axis(y_axis);

        assert!(chart.x_axis().is_ok());
        assert!(chart.y_axis().is_ok());
    }

    #[test]
    fn test_marker_shape_equality() {
        assert_eq!(MarkerShape::Circle, MarkerShape::Circle);
        assert_ne!(MarkerShape::Circle, MarkerShape::Square);
        assert_ne!(MarkerShape::Square, MarkerShape::Diamond);
        assert_ne!(MarkerShape::Diamond, MarkerShape::Triangle);
    }

    #[test]
    fn test_large_data_set() {
        let chart = LineChart::new();
        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(320, 240));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();

        // Fill with maximum points
        for i in 0..100 {
            data.push(Point2D::new(i as f32, (i * 2) as f32)).unwrap();
        }

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_viewport_edge_cases() {
        let chart = LineChart::new();
        let config = ChartConfig::default();

        // Very small viewport
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(10, 10));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, 0.0)).unwrap();
        data.push(Point2D::new(10.0, 10.0)).unwrap();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_negative_data_values() {
        let chart = LineChart::new();
        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(-10.0, -20.0)).unwrap();
        data.push(Point2D::new(0.0, 0.0)).unwrap();
        data.push(Point2D::new(10.0, -10.0)).unwrap();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_transform_point_with_axes() {
        let mut chart: LineChart<Rgb565> = LineChart::new();
        let x_axis = LinearAxis::new(
            -50.0,
            50.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        );
        let y_axis = LinearAxis::new(-100.0, 100.0, AxisOrientation::Vertical, AxisPosition::Left);

        chart.set_x_axis(x_axis);
        chart.set_y_axis(y_axis);

        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let bounds = DataBounds::<f32, f32> {
            min_x: -10.0,
            max_x: 10.0,
            min_y: -20.0,
            max_y: 20.0,
        };

        // Test origin point (0,0) which should be in the center
        let point = Point2D::new(0.0, 0.0);
        let screen_point = chart.view().transform_point(&point, &bounds, viewport);

        // Since axes range from -50 to 50 and -100 to 100, origin should be centered
        assert_eq!(screen_point.x, 99); // Center X with margins
        assert_eq!(screen_point.y, 50); // Center Y with margins
    }
}
