//! Smooth curve chart implementation with interpolation support.
//!
//! This module provides a specialized chart type for displaying smooth curves using
//! various interpolation algorithms. It extends the basic line chart functionality
//! with advanced curve generation capabilities.

use crate::chart::line::{LineChart, LineChartBuilder, LineChartStyle, LineView, MarkerStyle};
use crate::chart::traits::{Chart, ChartBuilder, ChartConfig};
use crate::data::{DataPoint, DataSeries, Point2D};
use crate::error::{ChartError, ChartResult};
use crate::math::interpolation::{InterpolationConfig, InterpolationIter, InterpolationType};
use embedded_graphics::{draw_target::DrawTarget, prelude::*, primitives::Rectangle};

/// A smooth curve chart that uses interpolation to create fluid curves from discrete data points.
///
/// This chart type builds upon the LineChart foundation but adds sophisticated curve
/// interpolation capabilities including cubic splines, Catmull-Rom curves, and Bezier curves.
/// It automatically generates additional points between input data to create smooth, visually
/// appealing curves.
///
/// # Features
///
/// - Multiple interpolation algorithms (cubic spline, Catmull-Rom, Bezier, linear)
/// - Configurable curve smoothness and tension
/// - Memory-efficient implementation suitable for embedded systems
/// - Integration with existing chart styling and theming
/// - Support for markers, area fills, and grid systems
///
/// # Limits
///
/// The interpolated curve may have at most 256 points: `segments *
/// max(subdivisions, 1) + 1`, where an open curve through `n` points has
/// `n - 1` segments and a closed one has `n`. That is 32 data points at the
/// default 8 subdivisions, and 8 at 32. Above it, [`Chart::draw`] returns
/// [`ChartError::MemoryFull`] and draws nothing: use fewer subdivisions or
/// downsample the data.
///
/// # Missing Values
///
/// A point whose x or y is NaN or infinite is a gap, as in a [`LineChart`].
/// Each run of finite points between the gaps is interpolated on its own, as
/// if it were the whole series, so a gap changes nothing further away:
///
/// - the gap has no marker and does not count for the automatic range;
/// - there is no segment on either side of it, and the area fill stops before
///   it and starts again after it;
/// - a run of two points is a straight segment. A run of one point has no
///   curve, only its marker;
/// - a closed curve with a gap anywhere is not closed: every run is open.
///
/// The limit above counts all data points as if they were finite, so it does
/// not depend on where the gaps are. [`Chart::draw`] returns
/// [`DataError::InsufficientData`](crate::error::DataError::InsufficientData),
/// as [`ChartError::DataError`], and draws nothing if no point is finite.
///
/// # Margins
///
/// The curve, its markers, the axes and the grid are placed with the margins
/// of the config passed to [`Chart::draw`]. Pass [`CurveChart::config`] to use
/// those set with [`CurveChartBuilder::margins`].
///
/// # Examples
///
/// Basic smooth curve:
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_graphics::pixelcolor::Rgb565;
///
/// let chart = CurveChart::builder()
///     .line_color(Rgb565::BLUE)
///     .interpolation_type(InterpolationType::CubicSpline)
///     .subdivisions(12)
///     .build()?;
/// # Ok::<(), embedded_charts::error::ChartError>(())
/// ```
///
/// Artistic Bezier curves:
/// ```rust
/// use embedded_charts::prelude::*;
/// use embedded_graphics::pixelcolor::Rgb565;
///
/// let chart = CurveChart::builder()
///     .line_color(Rgb565::GREEN)
///     .interpolation_type(InterpolationType::Bezier)
///     .tension(0.8)
///     .subdivisions(16)
///     .with_markers(MarkerStyle::default())
///     .build()?;
/// # Ok::<(), embedded_charts::error::ChartError>(())
/// ```
#[derive(Debug)]
pub struct CurveChart<C: PixelColor> {
    /// Base line chart for rendering and styling
    base_chart: LineChart<C>,
    /// Interpolation configuration
    interpolation_config: InterpolationConfig,
}

impl<C: PixelColor + 'static> CurveChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new curve chart with default settings.
    ///
    /// Creates a curve chart with:
    /// - Cubic spline interpolation
    /// - 8 subdivisions per segment
    /// - Medium tension (0.5)
    /// - Default line chart styling
    pub fn new() -> Self {
        Self {
            base_chart: LineChart::new(),
            interpolation_config: InterpolationConfig::default(),
        }
    }

    /// Create a builder for configuring the curve chart.
    pub fn builder() -> CurveChartBuilder<C> {
        CurveChartBuilder::new()
    }

    /// Set the interpolation configuration.
    ///
    /// # Arguments
    /// * `config` - The interpolation configuration to use
    pub fn set_interpolation_config(&mut self, config: InterpolationConfig) {
        self.interpolation_config = config;
    }

    /// Get the current interpolation configuration.
    pub fn interpolation_config(&self) -> &InterpolationConfig {
        &self.interpolation_config
    }

    /// Set the line style configuration.
    pub fn set_style(&mut self, style: LineChartStyle<C>) {
        self.base_chart.set_style(style);
    }

    /// Get the current line style configuration.
    pub fn style(&self) -> &LineChartStyle<C> {
        self.base_chart.style()
    }

    /// Set the chart configuration.
    pub fn set_config(&mut self, config: ChartConfig<C>) {
        self.base_chart.set_config(config);
    }

    /// Get the current chart configuration.
    pub fn config(&self) -> &ChartConfig<C> {
        self.base_chart.config()
    }

    /// Set the grid system for the chart.
    pub fn set_grid(&mut self, grid: Option<crate::grid::GridSystem<C>>) {
        self.base_chart.set_grid(grid);
    }

    /// Get the current grid system configuration.
    pub fn grid(&self) -> Option<&crate::grid::GridSystem<C>> {
        self.base_chart.grid()
    }

    /// Get access to the underlying line chart for advanced configuration.
    pub fn base_chart(&self) -> &LineChart<C> {
        &self.base_chart
    }

    /// Get mutable access to the underlying line chart.
    pub fn base_chart_mut(&mut self) -> &mut LineChart<C> {
        &mut self.base_chart
    }

    /// Generate interpolated curve points from input data.
    ///
    /// Reference path through [`CurveInterpolator::interpolate`](crate::math::interpolation::CurveInterpolator::interpolate); the draw path
    /// uses [`interpolate_into`] instead, which produces the same points without
    /// the 4 KiB intermediate buffer.
    #[cfg(test)]
    fn interpolate_data(
        &self,
        data: &crate::data::series::StaticDataSeries<Point2D, 256>,
    ) -> ChartResult<heapless::Vec<Point2D, 512>> {
        crate::math::interpolation::CurveInterpolator::interpolate(
            data.as_slice(),
            &self.interpolation_config,
        )
    }

    /// Screen position of a data point, as the base chart maps it.
    #[cfg(test)]
    fn transform_curve_point(
        &self,
        point: &Point2D,
        data_bounds: &crate::data::DataBounds<f32, f32>,
        viewport: embedded_graphics::primitives::Rectangle,
    ) -> embedded_graphics::prelude::Point {
        self.base_chart
            .view()
            .transform_point(point, data_bounds, viewport)
    }
}

impl<C: PixelColor + 'static> Default for CurveChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor + 'static> Chart<C> for CurveChart<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    type Data = crate::data::series::StaticDataSeries<Point2D, 256>;
    type Config = ChartConfig<C>;

    // Inlined into the caller, where the compiler can see which options the
    // chart was built with. The drawing itself is behind `draw_sized`.
    #[inline(always)]
    fn draw<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: embedded_graphics::primitives::Rectangle,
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

        // Decided here, where the compiler can still see how the chart was
        // built: the copy that no chart of a program needs is not linked.
        let style = self.base_chart.style();
        if self.base_chart.has_axes_or_grid() || style.fill_area || style.markers.is_some() {
            draw_points::<false, C, _>(
                &self.base_chart,
                self.interpolation_config.interpolation_type,
                self.interpolation_config.subdivisions,
                self.interpolation_config.tension,
                self.interpolation_config.closed,
                data.as_slice(),
                config,
                viewport,
                target,
            )
        } else {
            draw_points::<true, C, _>(
                &self.base_chart,
                self.interpolation_config.interpolation_type,
                self.interpolation_config.subdivisions,
                self.interpolation_config.tension,
                self.interpolation_config.closed,
                data.as_slice(),
                config,
                viewport,
                target,
            )
        }
    }
}

/// Draw a chart of one or more `points`; `PLAIN` if it has no axes, grid, area
/// or markers.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn draw_points<const PLAIN: bool, C, D>(
    base: &LineChart<C>,
    interpolation_type: InterpolationType,
    subdivisions: u32,
    tension: f32,
    closed: bool,
    points: &[Point2D],
    config: &ChartConfig<C>,
    viewport: Rectangle,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    D: DrawTarget<Color = C>,
{
    if points.len() == 1 {
        // Nothing to interpolate, and no line: only the rest of the chart.
        return draw_curve::<PLAIN, C, D>(base, points, points, config, viewport, target);
    }

    // The series for the interpolated points lives in the frame of
    // `draw_sized`: size it to the curve. It is chosen before interpolating,
    // so that no curve is interpolated or drawn twice.
    let interpolation = InterpolationConfig {
        interpolation_type,
        subdivisions,
        tension,
        closed,
    };
    if interpolated_len(points, &interpolation) <= SHORT_CURVE {
        draw_sized::<SHORT_CURVE, PLAIN, C, D>(
            base,
            interpolation_type,
            subdivisions,
            tension,
            closed,
            points,
            config,
            viewport,
            target,
        )
    } else {
        // The limit: a longer curve fails here with `MemoryFull`.
        draw_sized::<CURVE_LIMIT, PLAIN, C, D>(
            base,
            interpolation_type,
            subdivisions,
            tension,
            closed,
            points,
            config,
            viewport,
            target,
        )
    }
}

/// Curves of up to this many interpolated points take half the stack for them.
const SHORT_CURVE: usize = 128;

/// The most points an interpolated curve may have.
const CURVE_LIMIT: usize = 256;

/// How many points [`InterpolationIter`] yields for two or more `points`:
/// `max(subdivisions, 1)` for every segment and the end point. Saturates.
fn interpolated_len(points: &[Point2D], config: &InterpolationConfig) -> usize {
    let n = points.len();
    let segments = match points {
        // A closed curve that already repeats its first point, as the
        // iterator treats it.
        [first, _, .., last] if config.closed && first == last => n - 1,
        _ if config.closed => n,
        _ => n.saturating_sub(1),
    };
    segments
        .saturating_mul(config.subdivisions.max(1) as usize)
        .saturating_add(1)
}

/// Passes everything on to the target it wraps, under a type of its own.
///
/// Gives a plain chart its own copy of the line chart's drawing code. That copy
/// then has a single caller, so the compiler inlines it there, sees that the
/// options are unset and leaves their code out.
struct Plain<'a, D>(&'a mut D);

impl<D: DrawTarget> Dimensions for Plain<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.0.bounding_box()
    }
}

impl<D: DrawTarget> DrawTarget for Plain<'_, D> {
    type Color = D::Color;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.0.draw_iter(pixels)
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        self.0.fill_contiguous(area, colors)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        self.0.fill_solid(area, color)
    }

    fn clear(&mut self, color: Self::Color) -> Result<(), Self::Error> {
        self.0.clear(color)
    }
}

/// Interpolate `points` into a series of `N` points and draw it.
///
/// Kept out of line so that each series is only in the frame of its own size,
/// and not in that of the single-point path.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn draw_sized<const N: usize, const PLAIN: bool, C, D>(
    base: &LineChart<C>,
    interpolation_type: InterpolationType,
    subdivisions: u32,
    tension: f32,
    closed: bool,
    points: &[Point2D],
    config: &ChartConfig<C>,
    viewport: Rectangle,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    D: DrawTarget<Color = C>,
{
    // Interpolate straight into the series the curve is drawn from: no
    // intermediate `Vec<Point2D, 512>` and no copy of the input series.
    let mut curve_data = crate::data::series::StaticDataSeries::<Point2D, N>::new();
    // By value, so that the compiler sees settings no chart changes.
    let interpolation = InterpolationConfig {
        interpolation_type,
        subdivisions,
        tension,
        closed,
    };
    interpolate_into(points, &interpolation, &mut curve_data)?;
    draw_curve::<PLAIN, C, D>(
        base,
        curve_data.as_slice(),
        points,
        config,
        viewport,
        target,
    )
}

/// Draw the interpolated `curve` the way a line chart does: with the axes, grid
/// and style of `base`, and its markers at `points`.
///
/// Out of line: one copy for every size of the series. The axes and grid stay
/// borrowed.
#[inline(never)]
fn draw_curve<const PLAIN: bool, C, D>(
    base: &LineChart<C>,
    curve: &[Point2D],
    points: &[Point2D],
    config: &ChartConfig<C>,
    viewport: Rectangle,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565> + 'static,
    D: DrawTarget<Color = C>,
{
    // The base style, except that the line is not smoothed again, its width is
    // limited as in the builder, and an area without a fill color is filled
    // with the line color.
    let mut style = LineChartStyle {
        line_width: base.style().line_width.clamp(1, 10),
        fill_color: Some(base.style().fill_color.unwrap_or(base.style().line_color)),
        smooth: false,
        ..*base.style()
    };

    if !PLAIN {
        return LineView {
            chart: base,
            style: &style,
            margins: &config.margins,
        }
        .draw(curve, points, config, viewport, target);
    }

    // Already so. Said again for the compiler, which cannot see it from here;
    // likewise a chart without axes and grid stands in for `base`.
    style.fill_area = false;
    style.markers = None;
    let bare = LineChart::new();
    LineView {
        chart: &bare,
        style: &style,
        margins: &config.margins,
    }
    .draw(curve, points, config, viewport, &mut Plain(target))
}

/// Write the points [`CurveInterpolator::interpolate`](crate::math::interpolation::CurveInterpolator::interpolate) would return for
/// `points` and `config` into `out`, one at a time, without its 4 KiB result
/// buffer.
///
/// Both collect the same iterator, so the points are bit-identical, as long as
/// all of `points` are finite; see [`for_each_interpolated`] for gaps. Fails
/// with `MemoryFull` as soon as `out` is full.
fn interpolate_into<const N: usize>(
    points: &[Point2D],
    config: &InterpolationConfig,
    out: &mut crate::data::series::StaticDataSeries<Point2D, N>,
) -> ChartResult<()> {
    for_each_interpolated(
        points,
        config.interpolation_type,
        config.subdivisions,
        config.tension,
        config.closed,
        &mut |point| out.push(point).map_err(|_| ChartError::MemoryFull),
    )
}

/// Hand the interpolated points to `push` until it fails.
///
/// Points that are not finite are gaps: each run of finite points between them
/// is interpolated on its own, as an open curve, and one NaN point per gap
/// point separates the runs, so that the drawing code does not join them. A
/// run of one point is that point. This never gives more points than a series
/// without gaps would, but that series has to fit into [`CURVE_LIMIT`].
///
/// Neither generic nor given a reference to the settings, so that there is one
/// copy for every size of the series, in which the compiler leaves out the
/// interpolation types that no chart of a program uses.
#[inline(never)]
fn for_each_interpolated(
    points: &[Point2D],
    interpolation_type: InterpolationType,
    subdivisions: u32,
    tension: f32,
    closed: bool,
    push: &mut dyn FnMut(Point2D) -> ChartResult<()>,
) -> ChartResult<()> {
    let mut config = InterpolationConfig {
        interpolation_type,
        subdivisions,
        tension,
        closed,
    };
    let is_gap = |p: &Point2D| !(p.x.is_finite() && p.y.is_finite());
    if points.iter().any(is_gap) {
        // The limit must not depend on where the gaps are.
        if interpolated_len(points, &config) > CURVE_LIMIT {
            return Err(ChartError::MemoryFull);
        }
        // No curve is closed across a gap.
        config.closed = false;
    }
    for (i, run) in points.split(is_gap).enumerate() {
        if i > 0 {
            push(Point2D::new(f32::NAN, f32::NAN))?;
        }
        match run {
            [] => {}
            [point] => push(*point)?,
            _ => {
                for point in InterpolationIter::for_any_type(run, &config)? {
                    push(point)?;
                }
            }
        }
    }
    Ok(())
}

/// Builder for curve charts with fluent configuration API.
#[derive(Debug)]
pub struct CurveChartBuilder<C: PixelColor> {
    /// Base line chart builder
    line_builder: LineChartBuilder<C>,
    /// Interpolation configuration
    interpolation_config: InterpolationConfig,
}

impl<C: PixelColor + 'static> CurveChartBuilder<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new curve chart builder.
    pub fn new() -> Self {
        Self {
            line_builder: LineChartBuilder::new(),
            interpolation_config: InterpolationConfig::default(),
        }
    }

    /// Set the interpolation algorithm to use.
    ///
    /// # Arguments
    /// * `interpolation_type` - The type of curve interpolation
    pub fn interpolation_type(mut self, interpolation_type: InterpolationType) -> Self {
        self.interpolation_config.interpolation_type = interpolation_type;
        self
    }

    /// Set the number of subdivisions between data points.
    ///
    /// Higher values create smoother curves but require more memory and processing.
    /// Recommended range: 4-20 subdivisions. The value is limited to 2-32; with
    /// `s` subdivisions an open curve can have at most `255 / s + 1` data points
    /// (see the limits of [`CurveChart`]).
    ///
    /// # Arguments
    /// * `subdivisions` - Number of interpolated points between each pair of data points
    pub fn subdivisions(mut self, subdivisions: u32) -> Self {
        self.interpolation_config.subdivisions = subdivisions.clamp(2, 32);
        self
    }

    /// Set the curve tension for spline interpolation.
    ///
    /// Used by `CatmullRom`, and by `Bezier` as the size of the bend (larger
    /// is rounder); `CubicSpline` and `Linear` ignore it. See
    /// [`InterpolationConfig::tension`].
    ///
    /// # Arguments
    /// * `tension` - Tension value (0.0 = loose curves, 1.0 = tight curves)
    pub fn tension(mut self, tension: f32) -> Self {
        self.interpolation_config.tension = tension.clamp(0.0, 1.0);
        self
    }

    /// Enable closed curve (connect last point to first).
    ///
    /// Adds a segment from the last point back to the first; see
    /// [`InterpolationConfig::closed`]. The segment counts towards the
    /// 256-point limit of the interpolated curve. An area fill still covers
    /// the area below the line, not the inside of the ring.
    ///
    /// # Arguments
    /// * `closed` - Whether to create a closed curve
    pub fn closed(mut self, closed: bool) -> Self {
        self.interpolation_config.closed = closed;
        self
    }

    /// Set the line color.
    pub fn line_color(mut self, color: C) -> Self {
        self.line_builder = self.line_builder.line_color(color);
        self
    }

    /// Set the line width.
    pub fn line_width(mut self, width: u32) -> Self {
        self.line_builder = self.line_builder.line_width(width);
        self
    }

    /// Enable area filling with the specified color.
    pub fn fill_area(mut self, color: C) -> Self {
        self.line_builder = self.line_builder.fill_area(color);
        self
    }

    /// Add markers to original data points.
    ///
    /// Note: Markers are only placed at the original data points, not the interpolated points.
    pub fn with_markers(mut self, marker_style: MarkerStyle<C>) -> Self {
        self.line_builder = self.line_builder.with_markers(marker_style);
        self
    }

    /// Set the chart title.
    ///
    /// At most 64 bytes are kept: a longer title is cut at the last character
    /// boundary that fits.
    ///
    /// The title is stored in the chart's config; this chart does not draw it.
    pub fn with_title(mut self, title: &str) -> Self {
        self.line_builder = self.line_builder.with_title(title);
        self
    }

    /// Set the background color.
    pub fn background_color(mut self, color: C) -> Self {
        self.line_builder = self.line_builder.background_color(color);
        self
    }

    /// Set the margins of the chart's stored config. `draw` uses those of the
    /// config passed to it: pass [`CurveChart::config`] to draw with these.
    pub fn margins(mut self, margins: crate::chart::traits::Margins) -> Self {
        self.line_builder = self.line_builder.margins(margins);
        self
    }

    /// Set the grid system, drawn behind the curve as in [`LineChart`].
    pub fn with_grid(mut self, grid: crate::grid::GridSystem<C>) -> Self {
        self.line_builder = self.line_builder.with_grid(grid);
        self
    }

    /// Set the X-axis. The curve is scaled to its range, as in [`LineChart`].
    pub fn with_x_axis(mut self, axis: crate::axes::LinearAxis<f32, C>) -> Self {
        self.line_builder = self.line_builder.with_x_axis(axis);
        self
    }

    /// Set the Y-axis. The curve is scaled to its range, as in [`LineChart`].
    pub fn with_y_axis(mut self, axis: crate::axes::LinearAxis<f32, C>) -> Self {
        self.line_builder = self.line_builder.with_y_axis(axis);
        self
    }

    /// Build the curve chart.
    pub fn build(self) -> ChartResult<CurveChart<C>> {
        let base_chart = self.line_builder.build()?;

        Ok(CurveChart {
            base_chart,
            interpolation_config: self.interpolation_config,
        })
    }
}

impl<C: PixelColor + 'static> Default for CurveChartBuilder<C>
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
    use crate::chart::traits::Margins;
    use crate::data::series::StaticDataSeries;
    use crate::data::DataBounds;
    use crate::math::interpolation::CurveInterpolator;
    use embedded_graphics::mock_display::MockDisplay;
    use embedded_graphics::pixelcolor::Rgb565;
    use embedded_graphics::primitives::Rectangle;

    #[test]
    fn test_curve_chart_creation() {
        let chart: CurveChart<Rgb565> = CurveChart::new();
        assert_eq!(
            chart.interpolation_config().interpolation_type,
            InterpolationType::CubicSpline
        );
        assert_eq!(chart.interpolation_config().subdivisions, 8);
    }

    #[test]
    fn test_curve_chart_builder() {
        let chart: CurveChart<Rgb565> = CurveChart::builder()
            .line_color(Rgb565::RED)
            .line_width(3)
            .interpolation_type(InterpolationType::Bezier)
            .subdivisions(12)
            .tension(0.8)
            .build()
            .unwrap();

        assert_eq!(chart.style().line_color, Rgb565::RED);
        assert_eq!(chart.style().line_width, 3);
        assert_eq!(
            chart.interpolation_config().interpolation_type,
            InterpolationType::Bezier
        );
        assert_eq!(chart.interpolation_config().subdivisions, 12);
    }

    #[test]
    fn test_interpolation_config_clamping() {
        let chart: CurveChart<Rgb565> = CurveChart::builder()
            .subdivisions(100) // Should be clamped to 32
            .tension(2.0) // Should be clamped to 1.0
            .build()
            .unwrap();

        assert_eq!(chart.interpolation_config().subdivisions, 32);
        assert_eq!(chart.interpolation_config().tension, 1.0);
    }

    #[test]
    fn test_interpolate_data() {
        let chart: CurveChart<Rgb565> = CurveChart::new();
        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();

        // Add some test points
        data.push(Point2D::new(0.0, 0.0)).unwrap();
        data.push(Point2D::new(1.0, 1.0)).unwrap();
        data.push(Point2D::new(2.0, 0.5)).unwrap();

        let result = chart.interpolate_data(&data);
        assert!(result.is_ok());

        let interpolated = result.unwrap();
        // With 3 points and 8 subdivisions, we should get more than 3 points
        assert!(interpolated.len() > 3);
    }

    #[test]
    fn test_interpolate_data_memory_limits() {
        let chart: CurveChart<Rgb565> = CurveChart::builder().subdivisions(32).build().unwrap();
        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();

        // Add maximum points that should still fit in memory
        for i in 0..15 {
            data.push(Point2D::new(i as f32, i as f32)).unwrap();
        }

        let result = chart.interpolate_data(&data);
        assert!(result.is_ok());
    }

    #[test]
    fn test_interpolate_into_matches_interpolator() {
        // The streaming draw path must produce exactly the points of
        // `CurveInterpolator::interpolate`, bit for bit, for every type.
        let shapes: [&[(f32, f32)]; 4] = [
            &[(0.0, 0.0), (1.0, 3.0)],
            &[(0.0, 0.0), (1.0, 1.0), (2.0, 0.5)],
            &[
                (0.0, 10.0),
                (1.5, -3.0),
                (2.0, 7.25),
                (4.0, 7.0),
                (7.0, -1.0),
            ],
            &[
                (0.0, 1.0),
                (0.3, 2.0),
                (0.4, 2.0),
                (1.9, -0.7),
                (2.0, 5.0),
                (3.3, 0.1),
            ],
        ];
        let types = [
            InterpolationType::Linear,
            InterpolationType::CubicSpline,
            InterpolationType::CatmullRom,
            InterpolationType::Bezier,
        ];
        for shape in shapes {
            let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
            for &(x, y) in shape {
                data.push(Point2D::new(x, y)).unwrap();
            }
            for interpolation_type in types {
                for subdivisions in [1, 2, 8, 13] {
                    for (tension, closed) in [
                        (0.0, false),
                        (0.5, false),
                        (0.8, false),
                        (0.5, true),
                        (0.8, true),
                        (1.0, true),
                    ] {
                        let config = InterpolationConfig {
                            interpolation_type,
                            subdivisions,
                            tension,
                            closed,
                        };
                        let expected =
                            CurveInterpolator::interpolate(data.as_slice(), &config).unwrap();
                        let mut streamed: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
                        interpolate_into(data.as_slice(), &config, &mut streamed).unwrap();
                        assert_eq!(streamed.len(), expected.len());
                        assert_eq!(interpolated_len(data.as_slice(), &config), expected.len());
                        for (a, b) in streamed.as_slice().iter().zip(expected.iter()) {
                            assert_eq!(a.x.to_bits(), b.x.to_bits());
                            assert_eq!(a.y.to_bits(), b.y.to_bits());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn test_interpolated_len_matches_iterator() {
        // The capacity of the series is chosen from this count: rings that
        // repeat their first point, pairs and any number of subdivisions.
        let shapes: [&[(f32, f32)]; 4] = [
            &[(0.0, 0.0), (1.0, 3.0)],
            &[(0.0, 0.0), (0.0, 0.0)],
            &[(0.0, 0.0), (1.0, 3.0), (0.0, 0.0)],
            &[(0.0, 0.0), (1.0, 3.0), (2.0, 1.0), (0.0, 0.0)],
        ];
        for shape in shapes {
            let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
            for &(x, y) in shape {
                data.push(Point2D::new(x, y)).unwrap();
            }
            for subdivisions in [0, 1, 2, 63, 64, 128, 300] {
                for closed in [false, true] {
                    let config = InterpolationConfig::default()
                        .with_subdivisions(subdivisions)
                        .with_closed(closed);
                    let yielded = InterpolationIter::for_any_type(data.as_slice(), &config)
                        .unwrap()
                        .count();
                    assert_eq!(interpolated_len(data.as_slice(), &config), yielded);
                }
            }
        }
    }

    #[test]
    fn test_interpolate_into_full_series_is_memory_full() {
        // 15 points with 32 subdivisions give 449 points: more than the
        // 256-point series the curve is drawn from, as before.
        let config = InterpolationConfig {
            subdivisions: 32,
            ..InterpolationConfig::default()
        };
        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        for i in 0..15 {
            data.push(Point2D::new(i as f32, i as f32)).unwrap();
        }
        let mut out: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        assert_eq!(
            interpolate_into(data.as_slice(), &config, &mut out),
            Err(ChartError::MemoryFull)
        );
        let chart: CurveChart<Rgb565> = CurveChart::builder().subdivisions(32).build().unwrap();
        let mut display = MockDisplay::<Rgb565>::new();
        display.set_allow_out_of_bounds_drawing(true);
        display.set_allow_overdraw(true);
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
        assert_eq!(
            chart.draw(&data, chart.config(), viewport, &mut display),
            Err(ChartError::MemoryFull)
        );
    }

    #[test]
    fn test_transform_curve_point() {
        let chart: CurveChart<Rgb565> = CurveChart::new();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let bounds = DataBounds::<f32, f32> {
            min_x: 0.0,
            max_x: 10.0,
            min_y: 0.0,
            max_y: 20.0,
        };

        // Test point at origin
        let point = Point2D::new(0.0, 0.0);
        let screen_point = chart.transform_curve_point(&point, &bounds, viewport);

        // Origin should be at bottom-left (with margins)
        assert_eq!(screen_point.x, 10); // Left margin
        assert_eq!(screen_point.y, 89); // Bottom of viewport minus bottom margin

        // Test point at max
        let point = Point2D::new(10.0, 20.0);
        let screen_point = chart.transform_curve_point(&point, &bounds, viewport);

        // Max should be at top-right (with margins)
        assert_eq!(screen_point.x, 189); // Right edge minus right margin
        assert_eq!(screen_point.y, 10); // Top margin
    }

    #[test]
    fn test_transform_curve_point_equal_bounds() {
        let chart: CurveChart<Rgb565> = CurveChart::new();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));

        // Test with equal min/max bounds (edge case)
        let bounds = DataBounds::<f32, f32> {
            min_x: 5.0,
            max_x: 5.0, // Same as min
            min_y: 10.0,
            max_y: 10.0, // Same as min
        };

        let point = Point2D::new(5.0, 10.0);
        let screen_point = chart.transform_curve_point(&point, &bounds, viewport);

        // Should center the point when bounds are equal
        assert_eq!(screen_point.x, 99); // Center X with margins
        assert_eq!(screen_point.y, 50); // Center Y with margins
    }

    #[test]
    fn test_draw_empty_data() {
        let chart: CurveChart<Rgb565> = CurveChart::new();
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
        let chart: CurveChart<Rgb565> = CurveChart::new();
        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(5.0, 10.0)).unwrap();

        // Single point should fall back to base chart
        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_all_builder_methods() {
        let grid = crate::grid::GridSystem::new();
        let x_axis = crate::axes::LinearAxis::new(
            0.0,
            100.0,
            crate::axes::AxisOrientation::Horizontal,
            crate::axes::AxisPosition::Bottom,
        );
        let y_axis = crate::axes::LinearAxis::new(
            0.0,
            50.0,
            crate::axes::AxisOrientation::Vertical,
            crate::axes::AxisPosition::Left,
        );

        let chart: CurveChart<Rgb565> = CurveChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(4)
            .interpolation_type(InterpolationType::CatmullRom)
            .subdivisions(16)
            .tension(0.6)
            .closed(true)
            .fill_area(Rgb565::CYAN)
            .with_markers(MarkerStyle {
                shape: crate::chart::line::MarkerShape::Square,
                size: 6,
                color: Rgb565::YELLOW,
                visible: true,
            })
            .with_title("Test Chart")
            .background_color(Rgb565::BLACK)
            .margins(Margins::new(5, 5, 5, 5))
            .with_grid(grid)
            .with_x_axis(x_axis)
            .with_y_axis(y_axis)
            .build()
            .unwrap();

        assert_eq!(chart.style().line_color, Rgb565::GREEN);
        assert_eq!(chart.style().line_width, 4);
        assert_eq!(
            chart.interpolation_config().interpolation_type,
            InterpolationType::CatmullRom
        );
        assert_eq!(chart.interpolation_config().subdivisions, 16);
        assert_eq!(chart.interpolation_config().tension, 0.6);
        assert!(chart.interpolation_config().closed);
        assert!(chart.style().fill_area);
        assert_eq!(chart.style().fill_color, Some(Rgb565::CYAN));
        assert!(chart.style().markers.is_some());
        assert_eq!(chart.config().margins.top, 5);
        assert!(chart.grid().is_some());
    }

    #[test]
    fn test_setters_and_getters() {
        let mut chart: CurveChart<Rgb565> = CurveChart::new();

        // Test interpolation config setter
        let config = InterpolationConfig {
            interpolation_type: InterpolationType::Linear,
            subdivisions: 20,
            tension: 0.3,
            closed: true,
        };
        chart.set_interpolation_config(config.clone());
        assert_eq!(
            chart.interpolation_config().interpolation_type,
            InterpolationType::Linear
        );
        assert_eq!(chart.interpolation_config().subdivisions, 20);

        // Test style setter
        let style = LineChartStyle {
            line_color: Rgb565::MAGENTA,
            line_width: 5,
            fill_area: true,
            fill_color: Some(Rgb565::RED),
            markers: None,
            smooth: true,
            smooth_subdivisions: 10,
            #[cfg(feature = "anti-aliasing")]
            anti_alias: None,
        };
        chart.set_style(style);
        assert_eq!(chart.style().line_color, Rgb565::MAGENTA);
        assert_eq!(chart.style().line_width, 5);

        // Test config setter
        let config = ChartConfig {
            title: None,
            background_color: Some(Rgb565::WHITE),
            margins: Margins::all(15),
            show_grid: true,
            grid_color: Some(Rgb565::CSS_GRAY),
        };
        chart.set_config(config);
        assert_eq!(chart.config().margins.top, 15);
        assert!(chart.config().show_grid);

        // Test grid setter
        let grid = crate::grid::GridSystem::new();
        chart.set_grid(Some(grid));
        assert!(chart.grid().is_some());

        // Test none grid
        chart.set_grid(None);
        assert!(chart.grid().is_none());
    }

    #[test]
    fn test_draw_with_markers() {
        let chart: CurveChart<Rgb565> = CurveChart::builder()
            .line_color(Rgb565::BLUE)
            .with_markers(MarkerStyle {
                shape: crate::chart::line::MarkerShape::Circle,
                size: 4,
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
        assert!(result.is_ok());
    }

    #[test]
    fn test_draw_with_invisible_markers() {
        let chart: CurveChart<Rgb565> = CurveChart::builder()
            .line_color(Rgb565::BLUE)
            .with_markers(MarkerStyle {
                shape: crate::chart::line::MarkerShape::Circle,
                size: 4,
                color: Rgb565::RED,
                visible: false, // Invisible markers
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

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }

    #[test]
    fn test_edge_case_subdivisions() {
        // Test minimum clamping
        let chart: CurveChart<Rgb565> = CurveChart::builder()
            .subdivisions(0) // Should clamp to 2
            .build()
            .unwrap();
        assert_eq!(chart.interpolation_config().subdivisions, 2);

        // Test within range
        let chart: CurveChart<Rgb565> = CurveChart::builder().subdivisions(15).build().unwrap();
        assert_eq!(chart.interpolation_config().subdivisions, 15);
    }

    #[test]
    fn test_edge_case_tension() {
        // Test negative tension
        let chart: CurveChart<Rgb565> = CurveChart::builder()
            .tension(-0.5) // Should clamp to 0.0
            .build()
            .unwrap();
        assert_eq!(chart.interpolation_config().tension, 0.0);

        // Test within range
        let chart: CurveChart<Rgb565> = CurveChart::builder().tension(0.7).build().unwrap();
        assert_eq!(chart.interpolation_config().tension, 0.7);
    }

    #[test]
    fn test_builder_default() {
        let builder: CurveChartBuilder<Rgb565> = CurveChartBuilder::default();
        let chart = builder.build().unwrap();

        assert_eq!(
            chart.interpolation_config().interpolation_type,
            InterpolationType::CubicSpline
        );
    }

    #[test]
    fn test_draw_with_fill_area_without_color() {
        let mut chart: CurveChart<Rgb565> = CurveChart::builder()
            .line_color(Rgb565::BLUE)
            .build()
            .unwrap();

        // Manually set fill_area true but no fill_color
        let mut style = chart.style().clone();
        style.fill_area = true;
        style.fill_color = None;
        chart.set_style(style);

        let config = ChartConfig::default();
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 100));
        let mut display: MockDisplay<Rgb565> = MockDisplay::new();
        display.set_allow_overdraw(true);
        display.set_allow_out_of_bounds_drawing(true);

        let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        data.push(Point2D::new(0.0, 0.0)).unwrap();
        data.push(Point2D::new(5.0, 10.0)).unwrap();

        let result = chart.draw(&data, &config, viewport, &mut display);
        assert!(result.is_ok());
    }
}
