//! Stacked chart implementations with animation support.
//!
//! This module provides animated stacked bar and line (area) charts that support
//! smooth transitions between data states with proper cumulative value interpolation.

#[cfg(feature = "animations")]
use crate::animation::Interpolatable;
#[cfg(feature = "animations")]
use crate::chart::traits::AnimatedChart;
use crate::chart::traits::{shortened_title, Chart, ChartConfig, Margins};
use crate::data::{DataPoint, DataSeries};
use crate::error::{ChartError, ChartResult};
use embedded_graphics::{
    draw_target::DrawTarget,
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};

/// Drawing area inside `margins`, computed without overflow: margins that
/// exceed the viewport give an empty area, and the area never extends past
/// `i32::MAX`, so the draw paths can add sizes to coordinates safely.
fn draw_area_of(margins: Margins, viewport: Rectangle) -> Rectangle {
    let x = (viewport.top_left.x as i64 + margins.left as i64).min(i32::MAX as i64) as i32;
    let y = (viewport.top_left.y as i64 + margins.top as i64).min(i32::MAX as i64) as i32;
    let horizontal = margins.left.saturating_add(margins.right);
    let vertical = margins.top.saturating_add(margins.bottom);
    let width = viewport
        .size
        .width
        .saturating_sub(horizontal)
        .min((i32::MAX as i64 - x as i64) as u32);
    let height = viewport
        .size
        .height
        .saturating_sub(vertical)
        .min((i32::MAX as i64 - y as i64) as u32);
    // Beyond this bound embedded-graphics' own thick-line geometry overflows
    // `i32`; no display is that large, so such an area is treated as empty.
    // A length of 2^31 fits between -LIMIT and LIMIT but not into the `i32`
    // that the draw paths convert it to.
    const LIMIT: i64 = 1 << 30;
    if width.max(height) > i32::MAX as u32
        || (x as i64).abs() > LIMIT
        || (y as i64).abs() > LIMIT
        || x as i64 + width as i64 > LIMIT
        || y as i64 + height as i64 > LIMIT
    {
        return Rectangle::new(Point::new(x, y), Size::zero());
    }
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// Fill `viewport` with the config's background colour, if it has one. A
/// viewport reaching beyond +-2^20 is not a display and is not filled: a
/// target without a fast fill would walk every pixel of it.
fn fill_background<C, D>(
    config: &ChartConfig<C>,
    viewport: Rectangle,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    const LIMIT: i64 = 1 << 20;
    let x = viewport.top_left.x as i64;
    let y = viewport.top_left.y as i64;
    if let Some(color) = config.background_color {
        if x >= -LIMIT
            && y >= -LIMIT
            && x + viewport.size.width as i64 <= LIMIT
            && y + viewport.size.height as i64 <= LIMIT
        {
            viewport
                .into_styled(PrimitiveStyle::with_fill(color))
                .draw(target)
                .map_err(|_| ChartError::RenderingError)?;
        }
    }
    Ok(())
}

/// Multi-layer data structure for stacked charts
///
/// # Values in the drawn charts
///
/// Both stacked charts add the y values of each point up from the first layer.
/// The axis starts at 0, and the top of the plot is the largest running total of
/// any layer at any point.
///
/// - A negative value lowers the running total of the layers above it. A running
///   total below 0 is drawn at the baseline. Nothing is drawn below it, and no
///   negative segment is shown: the area or bar of the layers beneath keeps its
///   height.
/// - A NaN or infinite value counts as 0. The other values are drawn as usual.
/// - A sum of finite values beyond the range of `f32` stays at `f32::MAX` or
///   `f32::MIN`.
///
/// [`Self::calculate_cumulative`] is stricter and returns an error for
/// non-finite values and sums.
///
/// The value is large, because every layer holds its points inline: with layer
/// capacity `L` (always 8) and series capacity `N`, `f32` points take about
/// `L * (8 * N + 82) + 12` bytes on a 32-bit target, which is 17052 bytes for
/// 8 layers of 256 points (measured on `thumbv6m`; slightly more on 64-bit).
/// The size does not depend on how many layers or points are in use. On small
/// boards fill it in place, or in a `static`, instead of returning it by value
/// from a function, which can hold two copies at once.
#[derive(Debug, Clone)]
pub struct StackedData<T: Copy + Clone + DataPoint, const N: usize> {
    /// Multiple data series, one for each stack layer
    layers: heapless::Vec<crate::data::series::StaticDataSeries<T, N>, 8>,
    /// Layer labels for legend
    labels: heapless::Vec<heapless::String<32>, 8>,
    /// Colors for each layer
    colors: heapless::Vec<Rgb565, 8>,
}

impl<T: Copy + Clone + DataPoint, const N: usize> StackedData<T, N> {
    /// Create a new stacked data structure
    pub fn new() -> Self {
        Self {
            layers: heapless::Vec::new(),
            labels: heapless::Vec::new(),
            colors: heapless::Vec::new(),
        }
    }

    /// Add a new layer to the stack
    ///
    /// The `label` can be at most 32 bytes of UTF-8 and the stack holds at most
    /// 8 layers.
    ///
    /// # Errors
    ///
    /// Returns [`ChartError::MemoryFull`] when the label is longer than 32 bytes
    /// or the stack is full. A failed call leaves the stack unchanged.
    pub fn add_layer(
        &mut self,
        data: crate::data::series::StaticDataSeries<T, N>,
        label: &str,
        color: Rgb565,
    ) -> ChartResult<()> {
        // Everything that can fail on its own is done before the first push;
        // the three lists have equal lengths, so the later pushes then fit.
        let label = heapless::String::try_from(label).map_err(|_| ChartError::MemoryFull)?;
        self.layers.push(data).map_err(|_| ChartError::MemoryFull)?;
        self.labels
            .push(label)
            .map_err(|_| ChartError::MemoryFull)?;
        self.colors
            .push(color)
            .map_err(|_| ChartError::MemoryFull)?;
        Ok(())
    }

    /// Get the number of layers
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// Get a specific layer
    pub fn layer(&self, index: usize) -> Option<&crate::data::series::StaticDataSeries<T, N>> {
        self.layers.get(index)
    }

    /// Get layer label
    pub fn label(&self, index: usize) -> Option<&str> {
        self.labels.get(index).map(|s| s.as_str())
    }

    /// Get layer color
    pub fn color(&self, index: usize) -> Option<Rgb565> {
        self.colors.get(index).copied()
    }

    /// Calculate cumulative values for stacking
    ///
    /// Returns `DataError::InvalidDataPoint` when a value or a running sum is
    /// NaN or infinite (including a finite sum that overflows to infinity).
    ///
    /// An integer value type is not checked: every running total must fit the
    /// type, and twice each total must fit too, because the check for infinity
    /// doubles it. Otherwise the addition overflows, which panics in builds
    /// with overflow checks and wraps around in others.
    pub fn calculate_cumulative(&self) -> ChartResult<heapless::Vec<heapless::Vec<T::Y, N>, 8>>
    where
        T::Y: Copy + Clone + core::ops::Add<Output = T::Y> + Default,
    {
        let mut cumulative_layers = heapless::Vec::new();

        if self.layers.is_empty() {
            return Ok(cumulative_layers);
        }

        let data_length = self.layers[0].len();

        // Verify all layers have the same length
        for layer in &self.layers {
            if layer.len() != data_length {
                return Err(ChartError::DataError(crate::error::DataError::BufferFull));
            }
        }

        // Calculate cumulative values for each layer
        for layer_idx in 0..self.layers.len() {
            let mut cumulative_values = heapless::Vec::new();

            for point_idx in 0..data_length {
                let mut cumulative_y = T::Y::default();

                // Sum up all values from bottom to current layer
                for bottom_layer_idx in 0..=layer_idx {
                    if let Some(point) = self.layers[bottom_layer_idx].get(point_idx) {
                        cumulative_y = cumulative_y + point.y();
                        // NaN is unordered against itself; an infinity is the only
                        // non-zero value with `v + v == v`. Needs no extra bound.
                        let zero = T::Y::default();
                        if cumulative_y.partial_cmp(&cumulative_y).is_none()
                            || (cumulative_y != zero && cumulative_y + cumulative_y == cumulative_y)
                        {
                            return Err(ChartError::DataError(
                                crate::error::DataError::InvalidDataPoint,
                            ));
                        }
                    }
                }

                cumulative_values
                    .push(cumulative_y)
                    .map_err(|_| ChartError::MemoryFull)?;
            }

            cumulative_layers
                .push(cumulative_values)
                .map_err(|_| ChartError::MemoryFull)?;
        }

        Ok(cumulative_layers)
    }
}

/// Add one value to a drawn running total: a NaN or infinite value adds
/// nothing, and the total stays finite.
fn add_to_total(total: f32, value: f32) -> f32 {
    if value.is_finite() {
        (total + value).clamp(f32::MIN, f32::MAX)
    } else {
        total
    }
}

/// Draw-path helpers that compute cumulative values on the fly, so the draw
/// paths need no `N * layers` sized temporaries on the stack.
impl<const N: usize> StackedData<crate::data::point::Point2D, N> {
    /// Check that every layer has the same number of points, rejecting
    /// mismatches with the same error as [`Self::calculate_cumulative`].
    fn check_equal_layer_lengths(&self) -> ChartResult<()> {
        let data_length = self.layers.first().map(|layer| layer.len()).unwrap_or(0);
        if self.layers.iter().any(|layer| layer.len() != data_length) {
            return Err(ChartError::DataError(crate::error::DataError::BufferFull));
        }
        Ok(())
    }

    /// Cumulative value of `layer_idx` at `point_idx`: the sum of the y values
    /// of layers `0..=layer_idx`, added bottom-up in the same order (starting
    /// from `0.0`) as [`Self::calculate_cumulative`], so results are bit-identical
    /// for the data that accepts. Other data follows [`add_to_total`].
    fn cumulative_at(&self, layer_idx: usize, point_idx: usize) -> f32 {
        let mut cumulative_y = 0.0f32;
        for layer in self.layers.iter().take(layer_idx + 1) {
            if let Some(point) = layer.get(point_idx) {
                cumulative_y = add_to_total(cumulative_y, point.y());
            }
        }
        cumulative_y
    }

    /// Largest running total of any layer at any point, the scaling reference of
    /// both stacked draw paths; `1.0` when no total is above zero, so that it is
    /// never zero as a divisor.
    fn max_total(&self, point_count: usize) -> f32 {
        let mut max = 0.0f32;
        for point_idx in 0..point_count {
            let mut total = 0.0f32;
            for layer in &self.layers {
                if let Some(point) = layer.get(point_idx) {
                    total = add_to_total(total, point.y());
                    max = max.max(total);
                }
            }
        }
        if max > 0.0 {
            max
        } else {
            1.0
        }
    }
}

impl<T: Copy + Clone + DataPoint, const N: usize> Default for StackedData<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "animations")]
impl<T: Copy + Clone + DataPoint, const N: usize> Interpolatable for StackedData<T, N>
where
    T: Interpolatable,
{
    fn interpolate(self, other: Self, progress: f32) -> Option<Self> {
        let mut result = StackedData::new();
        if self.interpolate_into(&other, progress, &mut result) {
            Some(result)
        } else {
            None
        }
    }

    fn interpolate_into(&self, other: &Self, progress: f32, out: &mut Self) -> bool {
        // Interpolate each layer, reusing the layer buffers already in `out`
        // so no layer series is built on the stack and moved.
        let layer_count = self.layer_count().min(other.layer_count());
        out.layers.truncate(layer_count);
        out.labels.clear();
        out.colors.clear();

        for (layer_idx, (from_layer, to_layer)) in
            self.layers.iter().zip(other.layers.iter()).enumerate()
        {
            if layer_idx == out.layers.len()
                && out
                    .layers
                    .push(crate::data::series::StaticDataSeries::new())
                    .is_err()
            {
                return false;
            }
            let interpolated_layer = &mut out.layers[layer_idx];
            // Each layer is a fresh, unlabelled series, as `interpolate` builds.
            if interpolated_layer.label().is_some() {
                *interpolated_layer = crate::data::series::StaticDataSeries::new();
            } else {
                interpolated_layer.clear();
            }

            // Interpolate each point in the layer
            for (from_point, to_point) in from_layer.as_slice().iter().zip(to_layer.as_slice()) {
                if let Some(interpolated) = from_point.interpolate(*to_point, progress) {
                    let _ = interpolated_layer.push(interpolated);
                }
            }

            // Copy layer metadata
            let label = self.label(layer_idx).unwrap_or("Layer");
            let color = self.color(layer_idx).unwrap_or(Rgb565::BLUE);
            let Ok(label) = heapless::String::try_from(label) else {
                return false;
            };
            if out.labels.push(label).is_err() || out.colors.push(color).is_err() {
                return false;
            }
        }

        true
    }
}

/// Implement DataSeries for StackedData to make it compatible with Chart trait
impl<T: Copy + Clone + DataPoint, const N: usize> DataSeries for StackedData<T, N> {
    type Item = T;
    type Iter = core::iter::Flatten<
        core::option::IntoIter<crate::data::series::StaticDataSeriesIter<T, N>>,
    >;

    fn len(&self) -> usize {
        // Return the length of the first layer, or 0 if no layers
        self.layers.first().map(|layer| layer.len()).unwrap_or(0)
    }

    fn is_empty(&self) -> bool {
        self.layers.is_empty() || self.len() == 0
    }

    fn get(&self, index: usize) -> Option<Self::Item> {
        // For DataSeries compatibility, return the first layer's item
        // This is mainly used for bounds calculation
        self.layers.first()?.get(index)
    }

    fn iter(&self) -> Self::Iter {
        // Return iterator over the first layer for compatibility
        self.layers
            .first()
            .map(DataSeries::iter)
            .into_iter()
            .flatten()
    }
}

/// Animated stacked bar chart implementation
///
/// Bar heights follow the rules for negative and non-finite values described
/// under [`StackedData`].
///
/// Drawing fills the viewport with the `background_color` of the config passed
/// to `draw`, when it has one. With no layers or no points nothing is drawn.
#[derive(Debug)]
pub struct AnimatedStackedBarChart<C: PixelColor> {
    /// Chart configuration
    config: ChartConfig<C>,
    /// Bar width configuration
    bar_width: StackedBarWidth,
    /// Spacing between bars
    spacing: u32,
    /// Frame rate for animations
    frame_rate: u32,
}

/// Bar width configuration for stacked charts
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StackedBarWidth {
    /// Equal bars sharing the width that is left after the spacing between
    /// them: `(width - total spacing) / bars`, but at least 1 pixel, so every
    /// bar is drawn whenever they can all fit. When they cannot, the first bars
    /// are drawn from the left edge of the drawing area and those past its
    /// right edge are left out; with zero spacing and more bars than pixel
    /// columns, one bar fills each column.
    Auto,
    /// Fixed width in pixels, at most the width of the drawing area
    Fixed(u32),
    /// Width of each bar as a share (0.0 to 1.0) of the width of the whole
    /// drawing area. It is not divided by the number of bars and does not
    /// subtract the spacing; bars that do not fit are clipped or not drawn.
    Percentage(f32),
}

impl<C: PixelColor> AnimatedStackedBarChart<C>
where
    C: From<Rgb565>,
{
    /// Create a new animated stacked bar chart
    pub fn new() -> Self {
        Self {
            config: ChartConfig::default(),
            bar_width: StackedBarWidth::Auto,
            spacing: 5,
            frame_rate: 60,
        }
    }

    /// Create a builder for configuring the animated stacked bar chart
    pub fn builder() -> AnimatedStackedBarChartBuilder<C> {
        AnimatedStackedBarChartBuilder::new()
    }

    /// Set the chart configuration, used when [`Self::config`] is passed to
    /// `draw`.
    pub fn set_config(&mut self, config: ChartConfig<C>) {
        self.config = config;
    }

    /// Get the chart configuration: the builder's settings, or the last one
    /// given to [`Self::set_config`].
    ///
    /// `draw` uses only the config passed to it; pass this one to draw with the
    /// stored settings: `chart.draw(&data, chart.config(), viewport, target)`.
    pub fn config(&self) -> &ChartConfig<C> {
        &self.config
    }

    /// Set the bar width configuration
    pub fn set_bar_width(&mut self, width: StackedBarWidth) {
        self.bar_width = width;
    }

    /// Set the spacing between bars
    pub fn set_spacing(&mut self, spacing: u32) {
        self.spacing = spacing;
    }

    /// Set the frame rate for animations
    pub fn set_frame_rate(&mut self, fps: u32) {
        self.frame_rate = fps.clamp(1, 120);
    }

    /// Calculate the actual bar width based on configuration and available space
    fn calculate_bar_width(&self, available_width: u32, bar_count: usize) -> u32 {
        match self.bar_width {
            StackedBarWidth::Auto => {
                if bar_count == 0 {
                    return 0;
                }
                let bars = bar_count as u32;
                let total_spacing = self.spacing.saturating_mul(bars - 1);
                (available_width.saturating_sub(total_spacing) / bars).max(1)
            }
            StackedBarWidth::Fixed(width) => width.min(available_width),
            StackedBarWidth::Percentage(pct) => {
                ((available_width as f32) * pct.clamp(0.0, 1.0)) as u32
            }
        }
    }

    /// Interpolate between two stacked data sets based on animation progress
    #[allow(dead_code)]
    fn interpolate_stacked_data(
        &self,
        from_data: &StackedData<crate::data::point::Point2D, 256>,
        to_data: &StackedData<crate::data::point::Point2D, 256>,
        progress: f32,
    ) -> ChartResult<StackedData<crate::data::point::Point2D, 256>> {
        let mut result = StackedData::new();

        // Ensure both datasets have the same number of layers
        let layer_count = from_data.layer_count().min(to_data.layer_count());

        for layer_idx in 0..layer_count {
            if let (Some(from_layer), Some(to_layer)) =
                (from_data.layer(layer_idx), to_data.layer(layer_idx))
            {
                let mut interpolated_layer = crate::data::series::StaticDataSeries::new();

                // Interpolate each point in the layer
                let point_count = from_layer.len().min(to_layer.len());
                for point_idx in 0..point_count {
                    if let (Some(from_point), Some(to_point)) =
                        (from_layer.get(point_idx), to_layer.get(point_idx))
                    {
                        let interpolated_x =
                            from_point.x() + (to_point.x() - from_point.x()) * progress;
                        let interpolated_y =
                            from_point.y() + (to_point.y() - from_point.y()) * progress;

                        interpolated_layer
                            .push(crate::data::point::Point2D::new(
                                interpolated_x,
                                interpolated_y,
                            ))
                            .map_err(|_| ChartError::MemoryFull)?;
                    }
                }

                // Copy layer metadata
                let label = from_data.label(layer_idx).unwrap_or("Layer");
                let color = from_data.color(layer_idx).unwrap_or(Rgb565::BLUE);
                result.add_layer(interpolated_layer, label, color)?;
            }
        }

        Ok(result)
    }
}

impl<C: PixelColor> Default for AnimatedStackedBarChart<C>
where
    C: From<Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor> Chart<C> for AnimatedStackedBarChart<C>
where
    C: From<Rgb565>,
{
    type Data = StackedData<crate::data::point::Point2D, 256>;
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
    {
        self.draw_stacked_bars(data, config, viewport, target)
    }
}

impl<C: PixelColor> AnimatedStackedBarChart<C>
where
    C: From<Rgb565>,
{
    /// Draw the stacked bars
    fn draw_stacked_bars<D>(
        &self,
        data: &StackedData<crate::data::point::Point2D, 256>,
        config: &ChartConfig<C>,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if data.layer_count() == 0 {
            return Ok(());
        }

        // Calculate drawing area with margins
        let draw_area = draw_area_of(config.margins, viewport);

        // Get the first layer to determine the number of data points
        let first_layer = data.layer(0).unwrap();
        let data_point_count = first_layer.len();

        if data_point_count == 0 {
            return Ok(());
        }

        // Cumulative values are computed per point while drawing; only the
        // layer lengths are validated up front.
        data.check_equal_layer_lengths()?;

        // Find the maximum total value for scaling
        let max_total = data.max_total(data_point_count);

        fill_background(config, viewport, target)?;

        if draw_area.size.width == 0 || draw_area.size.height == 0 {
            return Ok(());
        }

        // Calculate bar dimensions
        let bar_width = self.calculate_bar_width(draw_area.size.width, data_point_count);
        let total_bar_space = bar_width.saturating_mul(data_point_count as u32);
        let total_spacing = self
            .spacing
            .saturating_mul(data_point_count.saturating_sub(1) as u32);
        let start_x = draw_area.top_left.x
            + (draw_area
                .size
                .width
                .saturating_sub(total_bar_space.saturating_add(total_spacing))
                / 2) as i32;
        let right_edge = draw_area.top_left.x + draw_area.size.width as i32;
        let max_scaled = draw_area.size.height as i32;

        // Draw stacked bars for each data point
        for point_idx in 0..data_point_count {
            let offset = (point_idx as u64 * (bar_width as u64 + self.spacing as u64))
                .min(i32::MAX as u64) as i64;
            let bar_x = (start_x as i64 + offset).min(i32::MAX as i64) as i32;
            // Bars that start past the draw area are not drawn, and the last
            // visible one is clipped to its right edge.
            if bar_x >= right_edge {
                break;
            }
            let this_width = bar_width.min((right_edge - bar_x) as u32);
            let base_y = draw_area.top_left.y + draw_area.size.height as i32;

            // Draw segments from bottom to top
            let mut current_bottom = base_y;

            // Running bottom-up sum, as `StackedData::cumulative_at` adds it.
            let mut cumulative_f32 = 0.0f32;

            for (layer_idx, layer) in data.layers.iter().enumerate() {
                if let Some(point) = layer.get(point_idx) {
                    cumulative_f32 = add_to_total(cumulative_f32, point.y());

                    // Segment height clamped into the draw area: negative
                    // stacks give the baseline.
                    let scaled = ((cumulative_f32 / max_total)
                        * (draw_area.size.height as f32 - 1.0))
                        as i32;
                    let segment_top_y = base_y - scaled.clamp(0, max_scaled);

                    // Only draw if there's a visible height
                    if current_bottom > segment_top_y {
                        let segment_rect = Rectangle::new(
                            Point::new(bar_x, segment_top_y),
                            Size::new(this_width, (current_bottom - segment_top_y) as u32),
                        );

                        let color = data.color(layer_idx).unwrap_or(Rgb565::BLUE);
                        segment_rect
                            .into_styled(PrimitiveStyle::with_fill(C::from(color)))
                            .draw(target)
                            .map_err(|_| ChartError::RenderingError)?;

                        current_bottom = segment_top_y;
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor> AnimatedChart<C> for AnimatedStackedBarChart<C>
where
    C: From<Rgb565>,
{
    type AnimatedData = StackedData<crate::data::point::Point2D, 256>;

    fn draw_animated<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: embedded_graphics::primitives::Rectangle,
        target: &mut D,
        _progress: crate::animation::Progress,
    ) -> ChartResult<()>
    where
        D: embedded_graphics::draw_target::DrawTarget<Color = C>,
    {
        // Use the provided data which should already be interpolated by the caller
        self.draw_stacked_bars(data, config, viewport, target)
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
        // Clone the data for animation
        Ok(data.clone())
    }
}

/// Builder for animated stacked bar charts
#[derive(Debug)]
pub struct AnimatedStackedBarChartBuilder<C: PixelColor> {
    bar_width: StackedBarWidth,
    spacing: u32,
    frame_rate: u32,
    config: ChartConfig<C>,
}

impl<C: PixelColor> AnimatedStackedBarChartBuilder<C>
where
    C: From<Rgb565>,
{
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            bar_width: StackedBarWidth::Auto,
            spacing: 5,
            frame_rate: 60,
            config: ChartConfig::default(),
        }
    }

    /// Set the bar width
    pub fn bar_width(mut self, width: StackedBarWidth) -> Self {
        self.bar_width = width;
        self
    }

    /// Set the spacing between bars
    pub fn spacing(mut self, spacing: u32) -> Self {
        self.spacing = spacing;
        self
    }

    /// Set the frame rate
    pub fn frame_rate(mut self, fps: u32) -> Self {
        self.frame_rate = fps;
        self
    }

    /// Set the chart title
    ///
    /// Stored in the chart's config: `draw` uses it only when
    /// `chart.config()` is the config passed to it. This chart does not draw
    /// the title.
    ///
    /// At most 64 bytes are kept: a longer title is cut at the last character
    /// boundary that fits.
    pub fn with_title(mut self, title: &str) -> Self {
        self.config.title = Some(shortened_title(title));
        self
    }

    /// Set the background color
    ///
    /// Stored in the chart's config: `draw` uses it only when
    /// `chart.config()` is the config passed to it.
    pub fn background_color(mut self, color: C) -> Self {
        self.config.background_color = Some(color);
        self
    }

    /// Set the margins
    ///
    /// Stored in the chart's config: `draw` uses it only when
    /// `chart.config()` is the config passed to it.
    pub fn margins(mut self, margins: Margins) -> Self {
        self.config.margins = margins;
        self
    }

    /// Build the animated stacked bar chart
    pub fn build(self) -> ChartResult<AnimatedStackedBarChart<C>> {
        let mut chart = AnimatedStackedBarChart::new();
        chart.set_bar_width(self.bar_width);
        chart.set_spacing(self.spacing);
        chart.set_frame_rate(self.frame_rate);
        chart.config = self.config;
        Ok(chart)
    }
}

impl<C: PixelColor> Default for AnimatedStackedBarChartBuilder<C>
where
    C: From<Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

/// Animated stacked line chart (area chart) implementation
///
/// Area heights follow the rules for negative and non-finite values described
/// under [`StackedData`].
///
/// With one point there is no area: every layer is drawn as a square dot in
/// its colour at its height, in the middle of the plot area, as wide as the
/// line (at least one and at most 255 pixels) and cut at the plot area.
///
/// Drawing fills the viewport with the `background_color` of the config passed
/// to `draw`, when it has one. With no layers or no points nothing is drawn.
#[derive(Debug)]
pub struct AnimatedStackedLineChart<C: PixelColor> {
    /// Chart configuration
    config: ChartConfig<C>,
    /// Requested line smoothing; stored but not used yet
    smooth_lines: bool,
    /// Line width for area boundaries
    line_width: u32,
    /// Frame rate for animations
    frame_rate: u32,
}

impl<C: PixelColor> AnimatedStackedLineChart<C>
where
    C: From<Rgb565>,
{
    /// Create a new animated stacked line chart
    pub fn new() -> Self {
        Self {
            config: ChartConfig::default(),
            smooth_lines: false,
            line_width: 2,
            frame_rate: 60,
        }
    }

    /// Create a builder for configuring the animated stacked line chart
    pub fn builder() -> AnimatedStackedLineChartBuilder<C> {
        AnimatedStackedLineChartBuilder::new()
    }

    /// Set the chart configuration, used when [`Self::config`] is passed to
    /// `draw`.
    pub fn set_config(&mut self, config: ChartConfig<C>) {
        self.config = config;
    }

    /// Get the chart configuration: the builder's settings, or the last one
    /// given to [`Self::set_config`].
    ///
    /// `draw` uses only the config passed to it; pass this one to draw with the
    /// stored settings: `chart.draw(&data, chart.config(), viewport, target)`.
    pub fn config(&self) -> &ChartConfig<C> {
        &self.config
    }

    /// Set whether to smooth the lines
    ///
    /// This has no effect today: the flag is stored, but the lines are always
    /// drawn as straight segments.
    pub fn set_smooth_lines(&mut self, smooth: bool) {
        self.smooth_lines = smooth;
    }

    /// Set the line width
    pub fn set_line_width(&mut self, width: u32) {
        self.line_width = width;
    }

    /// Set the frame rate for animations
    pub fn set_frame_rate(&mut self, fps: u32) {
        self.frame_rate = fps.clamp(1, 120);
    }

    /// Get the current frame rate
    pub fn frame_rate(&self) -> u32 {
        self.frame_rate
    }
}

impl<C: PixelColor> Default for AnimatedStackedLineChart<C>
where
    C: From<Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<C: PixelColor> Chart<C> for AnimatedStackedLineChart<C>
where
    C: From<Rgb565>,
{
    type Data = StackedData<crate::data::point::Point2D, 256>;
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
    {
        self.draw_stacked_areas(data, config, viewport, target)
    }
}

impl<C: PixelColor> AnimatedStackedLineChart<C>
where
    C: From<Rgb565>,
{
    /// Draw the stacked areas
    fn draw_stacked_areas<D>(
        &self,
        data: &StackedData<crate::data::point::Point2D, 256>,
        config: &ChartConfig<C>,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if data.layer_count() == 0 {
            return Ok(());
        }

        // Calculate drawing area with margins
        let draw_area = draw_area_of(config.margins, viewport);

        // Get the first layer to determine the number of data points
        let first_layer = data.layer(0).unwrap();
        let data_point_count = first_layer.len();

        if data_point_count == 0 {
            return Ok(());
        }

        // Under the chart; data that is rejected below draws nothing at all.
        if data.check_equal_layer_lengths().is_ok() {
            fill_background(config, viewport, target)?;
        }

        if draw_area.size.width == 0 || draw_area.size.height == 0 {
            return Ok(());
        }

        // Cumulative values and screen points are computed on the fly while
        // drawing; only the layer lengths are validated up front. No
        // per-point buffer lives on the stack.
        data.check_equal_layer_lengths()?;

        // Find the maximum total value for scaling
        let max_total = data.max_total(data_point_count);

        // A stroke wider than one pixel can reach past the plot area: cut it
        // off at the viewport.
        let target = &mut super::clip::clipped_to(target, viewport);

        let x_span = (data_point_count - 1).max(1) as f32;
        let width_f32 = draw_area.size.width as f32 - 1.0;
        let height_f32 = draw_area.size.height as f32 - 1.0;
        // The last row of the plot, where zero values are drawn.
        let bottom_y = draw_area.top_left.y + draw_area.size.height as i32 - 1;

        let screen_x = |point_idx: usize| -> i32 {
            // A single point sits in the middle, as in a line chart.
            let fraction = if data_point_count == 1 {
                0.5
            } else {
                point_idx as f32 / x_span
            };
            draw_area.top_left.x + (fraction * width_f32) as i32
        };
        // Screen point of a layer's cumulative top edge at `point_idx`.
        let layer_point = |layer_idx: usize, point_idx: usize| -> Point {
            let cumulative_f32 = data.cumulative_at(layer_idx, point_idx);
            // Clamped into the draw area: negative stacks give the baseline.
            let scaled = (((cumulative_f32 / max_total) * height_f32) as i32)
                .clamp(0, draw_area.size.height as i32 - 1);
            let y = draw_area.top_left.y + draw_area.size.height as i32 - 1 - scaled;
            Point::new(screen_x(point_idx), y)
        };

        // Draw stacked areas from top to bottom
        for layer_idx in (0..data.layer_count()).rev() {
            let color = C::from(data.color(layer_idx).unwrap_or(Rgb565::BLUE));

            // Bottom boundary: the layer below, or the chart baseline.
            let bottom_point = |point_idx: usize| -> Point {
                if layer_idx > 0 {
                    layer_point(layer_idx - 1, point_idx)
                } else {
                    Point::new(screen_x(point_idx), bottom_y)
                }
            };

            // Fill the area between this layer and its bottom boundary, one
            // quadrilateral per segment.
            let mut top_start = layer_point(layer_idx, 0);
            let mut bottom_start = bottom_point(0);
            for point_idx in 1..data_point_count {
                let top_end = layer_point(layer_idx, point_idx);
                let bottom_end = bottom_point(point_idx);
                self.draw_filled_quad(top_start, top_end, bottom_end, bottom_start, color, target)?;
                top_start = top_end;
                bottom_start = bottom_end;
            }

            // Draw the outline for this layer
            let mut start = layer_point(layer_idx, 0);
            for point_idx in 1..data_point_count {
                let end = layer_point(layer_idx, point_idx);
                if let Some(width) = outline_width(start, end, self.line_width) {
                    Line::new(start, end)
                        .into_styled(PrimitiveStyle::with_stroke(color, width))
                        .draw(target)
                        .map_err(|_| ChartError::RenderingError)?;
                }
                start = end;
            }

            // One point has no area and no outline: a dot shows it.
            if data_point_count == 1 {
                let side = self.line_width.clamp(1, 255);
                let half = Point::new_equal((side / 2) as i32);
                let dot = Rectangle::new(start - half, Size::new_equal(side));
                target
                    .fill_solid(&dot.intersection(&draw_area), color)
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }

        Ok(())
    }

    /// Fill the quadrilateral `p1`, `p2`, `p3`, `p4` with horizontal spans: the
    /// union of the triangles on both sides of the diagonal `p1`-`p3`.
    ///
    /// A row takes one span. Only where opposite edges cross can the triangles
    /// be apart in a row, which then takes one span for each of them.
    ///
    /// Not inlined, so that its locals are off the stack while the outline is
    /// drawn.
    #[inline(never)]
    fn draw_filled_quad<D>(
        &self,
        p1: Point,
        p2: Point,
        p3: Point,
        p4: Point,
        color: C,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let min_y = p1.y.min(p2.y).min(p3.y).min(p4.y);
        let max_y = p1.y.max(p2.y).max(p3.y).max(p4.y);

        for y in min_y..=max_y {
            let crossing = |start, end| self.line_intersection_x(start, end, y);
            let diagonal = crossing(p1, p3);
            let first = Self::row_span([crossing(p1, p2), crossing(p2, p3), diagonal]);
            let second = Self::row_span([diagonal, crossing(p3, p4), crossing(p4, p1)]);

            let spans = match (first, second) {
                // Overlapping or side by side: one span covers the same pixels.
                (Some(a), Some(b)) if a.0 <= b.1 + 1 && b.0 <= a.1 + 1 => {
                    [Some((a.0.min(b.0), a.1.max(b.1))), None]
                }
                spans => [spans.0, spans.1],
            };
            for (start_x, end_x) in spans.into_iter().flatten() {
                let rect = Rectangle::new(
                    Point::new(start_x, y),
                    Size::new((end_x - start_x) as u32 + 1, 1),
                );
                rect.into_styled(PrimitiveStyle::with_fill(color))
                    .draw(target)
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }

        Ok(())
    }

    /// First and last column of a triangle in one row, from where its three
    /// edges cross that row; `None` if no edge does.
    ///
    /// Both ends belong to the span, as both rows of an edge do: the layers
    /// below are drawn later and so own a shared boundary pixel.
    fn row_span(crossings: [Option<i32>; 3]) -> Option<(i32, i32)> {
        crossings
            .into_iter()
            .flatten()
            .fold(None, |span, x| match span {
                None => Some((x, x)),
                Some((start, end)) => Some((x.min(start), x.max(end))),
            })
    }

    /// Find x-coordinate where a line segment intersects a horizontal line at y
    fn line_intersection_x(&self, start: Point, end: Point, y: i32) -> Option<i32> {
        if start.y == end.y {
            // Horizontal line - no single intersection point
            return None;
        }

        if (start.y <= y && y <= end.y) || (end.y <= y && y <= start.y) {
            // Linear interpolation in integers, rounded half up: the
            // fixed-point backends cannot hold coordinates this large.
            let mut num = (y as i64 - start.y as i64) * (end.x as i64 - start.x as i64);
            let mut den = end.y as i64 - start.y as i64;
            if den < 0 {
                num = -num;
                den = -den;
            }
            let offset = (2 * num + den).div_euclid(2 * den);
            Some((start.x as i64 + offset) as i32)
        } else {
            None
        }
    }
}

#[cfg(feature = "animations")]
impl<C: PixelColor> AnimatedChart<C> for AnimatedStackedLineChart<C>
where
    C: From<Rgb565>,
{
    type AnimatedData = StackedData<crate::data::point::Point2D, 256>;

    fn draw_animated<D>(
        &self,
        data: &Self::Data,
        config: &Self::Config,
        viewport: embedded_graphics::primitives::Rectangle,
        target: &mut D,
        _progress: crate::animation::Progress,
    ) -> ChartResult<()>
    where
        D: embedded_graphics::draw_target::DrawTarget<Color = C>,
    {
        // Use the provided data which should already be interpolated by the caller
        self.draw_stacked_areas(data, config, viewport, target)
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
        // Clone the data for animation
        Ok(data.clone())
    }
}

/// Width to draw the outline from `a` to `b` with: `width`, halved until
/// embedded-graphics can compute the stroke in `i32`. `None` if there is
/// nothing to draw: the width is 0 or the line is too long for any width.
fn outline_width(a: Point, b: Point, width: u32) -> Option<u32> {
    // The largest value whose square fits `i32`.
    const ROOT: i64 = 46_340;

    // embedded-graphics measures a line without length as a horizontal one of a
    // single step.
    let (dx, dy) = if a == b {
        (1, 0)
    } else {
        (b.x as i64 - a.x as i64, b.y as i64 - a.y as i64)
    };
    let major = dx.abs().max(dy.abs());
    let minor = dx.abs().min(dy.abs());
    if major > ROOT {
        return None;
    }

    // embedded-graphics draws a stroke as parallel lines, alternating between
    // both sides, and adds `2 * major` or `2 * minor` to its thickness for
    // each until the square of that exceeds `(2 * width)^2 * length^2`. The
    // first square to exceed it must fit as well, so follow the same steps:
    // a simpler bound would thin some strokes that can be drawn.
    let fits = |width: i64| {
        let threshold = (2 * width).pow(2) * (dx * dx + dy * dy);
        if threshold > ROOT * ROOT {
            return false;
        }
        // Ties round differently on each side and in each direction.
        let flip = if dy.abs() > dx.abs() {
            (dx < 0) == (dy < 0)
        } else {
            dx.abs() > dy.abs() && (dx < 0) != (dy < 0)
        };
        let tie = |up: bool| if up { major - 1 } else { major };
        // Per side: the errors across and along the line, and their limits.
        let mut side = (0, 0, major, tie(flip));
        let mut other = (0, 0, major - 1, tie(!flip));
        let step = |(across, along, across_limit, along_limit): &mut (i64, i64, i64, i64)| loop {
            if *across <= *across_limit {
                *across += 2 * minor;
                return 2 * major;
            }
            *across -= 2 * major;
            *along += 2 * minor;
            if *along > *along_limit {
                *along -= 2 * major;
                return 2 * minor;
            }
        };
        // The centre line is part of the initial thickness.
        step(&mut side);
        let mut thickness = major + minor;
        while thickness * thickness <= threshold {
            core::mem::swap(&mut side, &mut other);
            thickness += step(&mut side);
        }
        thickness <= ROOT
    };
    let mut width = (width as i64).min(ROOT / 2);
    while width > 0 && !fits(width) {
        width /= 2;
    }
    (width > 0).then_some(width as u32)
}

/// Builder for animated stacked line charts
#[derive(Debug)]
pub struct AnimatedStackedLineChartBuilder<C: PixelColor> {
    smooth_lines: bool,
    line_width: u32,
    frame_rate: u32,
    config: ChartConfig<C>,
}

impl<C: PixelColor> AnimatedStackedLineChartBuilder<C>
where
    C: From<Rgb565>,
{
    /// Create a new builder
    pub fn new() -> Self {
        Self {
            smooth_lines: false,
            line_width: 2,
            frame_rate: 60,
            config: ChartConfig::default(),
        }
    }

    /// Set whether to smooth the lines
    ///
    /// This has no effect today: the flag is stored, but the lines are always
    /// drawn as straight segments.
    pub fn smooth_lines(mut self, smooth: bool) -> Self {
        self.smooth_lines = smooth;
        self
    }

    /// Set the line width
    pub fn line_width(mut self, width: u32) -> Self {
        self.line_width = width;
        self
    }

    /// Set the frame rate
    pub fn frame_rate(mut self, fps: u32) -> Self {
        self.frame_rate = fps;
        self
    }

    /// Set the chart title
    ///
    /// Stored in the chart's config: `draw` uses it only when
    /// `chart.config()` is the config passed to it. This chart does not draw
    /// the title.
    ///
    /// At most 64 bytes are kept: a longer title is cut at the last character
    /// boundary that fits.
    pub fn with_title(mut self, title: &str) -> Self {
        self.config.title = Some(shortened_title(title));
        self
    }

    /// Set the background color
    ///
    /// Stored in the chart's config: `draw` uses it only when
    /// `chart.config()` is the config passed to it.
    pub fn background_color(mut self, color: C) -> Self {
        self.config.background_color = Some(color);
        self
    }

    /// Set the margins
    ///
    /// Stored in the chart's config: `draw` uses it only when
    /// `chart.config()` is the config passed to it.
    pub fn margins(mut self, margins: Margins) -> Self {
        self.config.margins = margins;
        self
    }

    /// Build the animated stacked line chart
    pub fn build(self) -> ChartResult<AnimatedStackedLineChart<C>> {
        let mut chart = AnimatedStackedLineChart::new();
        chart.set_smooth_lines(self.smooth_lines);
        chart.set_line_width(self.line_width);
        chart.set_frame_rate(self.frame_rate);
        chart.config = self.config;
        Ok(chart)
    }
}

impl<C: PixelColor> Default for AnimatedStackedLineChartBuilder<C>
where
    C: From<Rgb565>,
{
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::point::Point2D;
    use crate::data::series::StaticDataSeries;

    #[test]
    fn test_stacked_data_creation() {
        let mut stacked_data = StackedData::<Point2D, 10>::new();
        assert_eq!(stacked_data.layer_count(), 0);

        let mut layer1 = StaticDataSeries::new();
        layer1.push(Point2D::new(0.0, 10.0)).unwrap();
        layer1.push(Point2D::new(1.0, 15.0)).unwrap();

        stacked_data
            .add_layer(layer1, "Layer 1", Rgb565::BLUE)
            .unwrap();
        assert_eq!(stacked_data.layer_count(), 1);
        assert_eq!(stacked_data.label(0), Some("Layer 1"));
        assert_eq!(stacked_data.color(0), Some(Rgb565::BLUE));
    }

    #[test]
    fn test_cumulative_calculation() {
        let mut stacked_data = StackedData::<Point2D, 10>::new();

        let mut layer1 = StaticDataSeries::new();
        layer1.push(Point2D::new(0.0, 10.0)).unwrap();
        layer1.push(Point2D::new(1.0, 15.0)).unwrap();

        let mut layer2 = StaticDataSeries::new();
        layer2.push(Point2D::new(0.0, 5.0)).unwrap();
        layer2.push(Point2D::new(1.0, 8.0)).unwrap();

        stacked_data
            .add_layer(layer1, "Layer 1", Rgb565::BLUE)
            .unwrap();
        stacked_data
            .add_layer(layer2, "Layer 2", Rgb565::RED)
            .unwrap();

        let cumulative = stacked_data.calculate_cumulative().unwrap();
        assert_eq!(cumulative.len(), 2);

        // First layer should be just the original values
        assert_eq!(cumulative[0][0], 10.0);
        assert_eq!(cumulative[0][1], 15.0);

        // Second layer should be cumulative
        assert_eq!(cumulative[1][0], 15.0); // 10 + 5
        assert_eq!(cumulative[1][1], 23.0); // 15 + 8
    }

    #[test]
    fn test_animated_stacked_bar_chart_creation() {
        let chart = AnimatedStackedBarChart::<Rgb565>::new();
        assert_eq!(chart.frame_rate, 60);
    }

    #[test]
    fn test_animated_stacked_line_chart_creation() {
        let chart = AnimatedStackedLineChart::<Rgb565>::new();
        assert_eq!(chart.frame_rate, 60);
    }

    #[test]
    fn test_bar_width_calculation() {
        let chart = AnimatedStackedBarChart::<Rgb565>::new();

        // Auto width subtracts the default spacing of 5
        let width = chart.calculate_bar_width(400, 4);
        assert_eq!(width, 96); // (400 - 3 * 5) / 4

        let mut chart_with_spacing = AnimatedStackedBarChart::<Rgb565>::new();
        chart_with_spacing.set_spacing(10);
        let width = chart_with_spacing.calculate_bar_width(400, 4);
        assert_eq!(width, 92); // (400 - 3 * 10) / 4

        chart_with_spacing.set_spacing(0);
        let width = chart_with_spacing.calculate_bar_width(400, 4);
        assert_eq!(width, 100); // 400 / 4
    }

    #[test]
    fn test_builder_pattern() {
        let chart = AnimatedStackedBarChart::<Rgb565>::builder()
            .bar_width(StackedBarWidth::Fixed(50))
            .spacing(10)
            .frame_rate(30)
            .with_title("Test Chart")
            .build()
            .unwrap();

        assert_eq!(chart.frame_rate, 30);
        assert_eq!(
            chart.config.title.as_ref().map(|s| s.as_str()),
            Some("Test Chart")
        );
    }

    #[test]
    fn test_line_chart_builder_pattern() {
        let chart = AnimatedStackedLineChart::<Rgb565>::builder()
            .smooth_lines(true)
            .line_width(3)
            .frame_rate(30)
            .with_title("Test Line Chart")
            .build()
            .unwrap();

        assert_eq!(chart.frame_rate(), 30);
        assert_eq!(
            chart.config.title.as_ref().map(|s| s.as_str()),
            Some("Test Line Chart")
        );
    }

    #[test]
    fn test_line_intersection() {
        let chart = AnimatedStackedLineChart::<Rgb565>::new();

        // Test horizontal line intersection
        let start = Point::new(0, 0);
        let end = Point::new(10, 10);
        let y = 5;

        let intersection = chart.line_intersection_x(start, end, y);
        assert_eq!(intersection, Some(5));

        // Test no intersection
        let y_outside = 15;
        let no_intersection = chart.line_intersection_x(start, end, y_outside);
        assert_eq!(no_intersection, None);
    }
}
