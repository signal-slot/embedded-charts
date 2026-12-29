//! Linear axis implementation.

use crate::axes::{
    style::AxisStyle,
    ticks::LinearTickGenerator,
    traits::{Axis, AxisRenderer, AxisValue},
    AxisConfig, AxisOrientation, AxisPosition,
};
use crate::error::ChartResult;
use crate::style::LineStyle;
use embedded_graphics::{
    draw_target::DrawTarget,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};

/// `origin + offset`, saturated to the `i32` range.
pub(crate) fn offset_coord(origin: i32, offset: i64) -> i32 {
    (origin as i64 + offset).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Last pixel of a span of `size` pixels starting at `origin`
/// (`origin + size - 1`), saturated to the `i32` range.
pub(crate) fn edge(origin: i32, size: u32) -> i32 {
    offset_coord(origin, size as i64 - 1)
}

/// One past the last pixel of a span (`origin + size`), saturated.
pub(crate) fn end(origin: i32, size: u32) -> i32 {
    offset_coord(origin, size as i64)
}

/// Clips a segment to `area` grown by `pad` pixels on every side (in `i64`,
/// or `f64` for a diagonal segment, so nothing overflows). Returns `None`
/// if the segment misses the grown area.
///
/// Drawing only the visible part keeps long lines cheap and keeps the
/// coordinates handed to embedded-graphics inside the target, away from the
/// `i32` limits where its primitives overflow.
pub(crate) fn clip_segment(
    start: Point,
    end: Point,
    area: Rectangle,
    pad: u32,
) -> Option<(Point, Point)> {
    // A thick line centred just off the area still reaches into it; wider
    // strokes than this are not meaningful and must not undo the clipping.
    let pad = pad.min(1024) as i64;
    let x0 = area.top_left.x as i64 - pad;
    let y0 = area.top_left.y as i64 - pad;
    let x1 = area.top_left.x as i64 + area.size.width as i64 - 1 + pad;
    let y1 = area.top_left.y as i64 + area.size.height as i64 - 1 + pad;
    if x1 < x0 || y1 < y0 {
        return None;
    }
    let clamp = |v: i64, lo: i64, hi: i64| v.clamp(lo, hi) as i32;
    if start.y == end.y {
        let y = start.y as i64;
        let (lo, hi) = (start.x.min(end.x) as i64, start.x.max(end.x) as i64);
        if y < y0 || y > y1 || hi < x0 || lo > x1 {
            return None;
        }
        // Keep the direction of the segment.
        let (sx, ex) = (clamp(start.x as i64, x0, x1), clamp(end.x as i64, x0, x1));
        Some((Point::new(sx, start.y), Point::new(ex, end.y)))
    } else if start.x == end.x {
        let x = start.x as i64;
        let (lo, hi) = (start.y.min(end.y) as i64, start.y.max(end.y) as i64);
        if x < x0 || x > x1 || hi < y0 || lo > y1 {
            return None;
        }
        let (sy, ey) = (clamp(start.y as i64, y0, y1), clamp(end.y as i64, y0, y1));
        Some((Point::new(start.x, sy), Point::new(end.x, ey)))
    } else {
        // Liang-Barsky in f64, which holds every i32 difference exactly.
        // Neither delta is zero here, so no division by zero.
        let (sx, sy) = (start.x as f64, start.y as f64);
        let (dx, dy) = (end.x as f64 - sx, end.y as f64 - sy);
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for (p, q) in [
            (-dx, sx - x0 as f64),
            (dx, x1 as f64 - sx),
            (-dy, sy - y0 as f64),
            (dy, y1 as f64 - sy),
        ] {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                t0 = t0.max(r);
            } else {
                if r < t0 {
                    return None;
                }
                t1 = t1.min(r);
            }
        }
        // An end inside the area is kept as it is, so a line that needs no
        // clipping is drawn exactly as before.
        let at = |t: f64| Point::new((sx + t * dx) as i32, (sy + t * dy) as i32);
        Some((
            if t0 > 0.0 { at(t0) } else { start },
            if t1 < 1.0 { at(t1) } else { end },
        ))
    }
}

/// Stroke width embedded-graphics can draw for the line `start..end`: its
/// thick-line code squares `2 * width * length`, and an error term up to
/// `2 * (width + 2) * length`, in `i32`. A wider stroke is halved until that
/// fits; ordinary widths are returned unchanged.
pub(crate) fn drawable_stroke_width(start: Point, end: Point, width: u32) -> u32 {
    // (2 * (w + 2) * len)^2 <= i32::MAX  <=>  (w + 2)^2 * len^2 <= i32::MAX / 4
    const LIMIT: u64 = (i32::MAX / 4) as u64;
    let dx = start.x.abs_diff(end.x) as u64;
    let dy = start.y.abs_diff(end.y) as u64;
    // Saturating: far-apart end points (not clipped) give a width of 1.
    let length_squared = dx
        .saturating_mul(dx)
        .saturating_add(dy.saturating_mul(dy))
        .max(1);
    let mut w = width.min(1 << 15) as u64;
    while w > 1 && ((w + 2) * (w + 2)).saturating_mul(length_squared) > LIMIT {
        w /= 2;
    }
    w as u32
}

/// `normalized * (span - 1)` as a pixel offset: NaN gives 0 and the result
/// is bounded to `±2^33`, so adding it to an `i32` origin in `i64` cannot
/// overflow (the sum is then saturated by [`offset_coord`]).
pub(crate) fn scaled_offset(normalized: f32, span: u32) -> i64 {
    const LIMIT: i64 = 1 << 33;
    // `as` maps NaN to 0 and saturates infinities.
    ((normalized * (span as f32 - 1.0)) as i64).clamp(-LIMIT, LIMIT)
}

/// Linear axis implementation with automatic tick generation
#[derive(Debug, Clone)]
pub struct LinearAxis<T, C: PixelColor> {
    /// Axis configuration
    config: AxisConfig<T>,
    /// Tick generator
    tick_generator: LinearTickGenerator,
    /// Axis styling
    style: AxisStyle<C>,
    /// Axis renderer
    renderer: DefaultAxisRenderer<C>,
}

/// Default axis renderer implementation
#[derive(Debug, Clone)]
pub struct DefaultAxisRenderer<C: PixelColor> {
    _phantom: core::marker::PhantomData<C>,
}

impl<C: PixelColor> DefaultAxisRenderer<C> {
    /// Create a new default axis renderer
    pub fn new() -> Self {
        Self {
            _phantom: core::marker::PhantomData,
        }
    }
}

impl<C: PixelColor> Default for DefaultAxisRenderer<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, C> LinearAxis<T, C>
where
    T: AxisValue,
    C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new linear axis
    pub fn new(min: T, max: T, orientation: AxisOrientation, position: AxisPosition) -> Self {
        Self {
            config: AxisConfig::new(min, max, orientation, position),
            tick_generator: LinearTickGenerator::new(5),
            style: AxisStyle::new(),
            renderer: DefaultAxisRenderer::new(),
        }
    }

    /// Set the tick generator
    pub fn with_tick_generator(mut self, generator: LinearTickGenerator) -> Self {
        self.tick_generator = generator;
        self
    }

    /// Set the axis style
    pub fn with_style(mut self, style: AxisStyle<C>) -> Self {
        self.style = style;
        self
    }

    /// Set the range of the axis
    pub fn with_range(mut self, min: T, max: T) -> Self {
        self.config.min = min;
        self.config.max = max;
        self
    }

    /// Enable or disable the axis line
    pub fn show_line(mut self, show: bool) -> Self {
        self.config.show_line = show;
        self
    }

    /// Enable or disable tick marks
    pub fn show_ticks(mut self, show: bool) -> Self {
        self.config.show_ticks = show;
        self
    }

    /// Enable or disable labels
    pub fn show_labels(mut self, show: bool) -> Self {
        self.config.show_labels = show;
        self
    }

    /// Enable or disable grid lines
    pub fn show_grid(mut self, show: bool) -> Self {
        self.config.show_grid = show;
        self
    }

    /// Calculate the axis line endpoints for the given viewport
    fn calculate_axis_line(&self, viewport: Rectangle) -> (Point, Point) {
        match (self.config.orientation, self.config.position) {
            (AxisOrientation::Horizontal, AxisPosition::Bottom) => {
                let y = edge(viewport.top_left.y, viewport.size.height);
                (
                    Point::new(viewport.top_left.x, y),
                    Point::new(edge(viewport.top_left.x, viewport.size.width), y),
                )
            }
            (AxisOrientation::Horizontal, AxisPosition::Top) => {
                let y = viewport.top_left.y;
                (
                    Point::new(viewport.top_left.x, y),
                    Point::new(edge(viewport.top_left.x, viewport.size.width), y),
                )
            }
            (AxisOrientation::Vertical, AxisPosition::Left) => {
                let x = viewport.top_left.x;
                (
                    Point::new(x, viewport.top_left.y),
                    Point::new(x, edge(viewport.top_left.y, viewport.size.height)),
                )
            }
            (AxisOrientation::Vertical, AxisPosition::Right) => {
                let x = edge(viewport.top_left.x, viewport.size.width);
                (
                    Point::new(x, viewport.top_left.y),
                    Point::new(x, edge(viewport.top_left.y, viewport.size.height)),
                )
            }
            // Invalid combinations - treat as defaults
            (AxisOrientation::Horizontal, AxisPosition::Left)
            | (AxisOrientation::Horizontal, AxisPosition::Right) => {
                // Default to bottom for horizontal axis
                let y = edge(viewport.top_left.y, viewport.size.height);
                (
                    Point::new(viewport.top_left.x, y),
                    Point::new(edge(viewport.top_left.x, viewport.size.width), y),
                )
            }
            (AxisOrientation::Vertical, AxisPosition::Bottom)
            | (AxisOrientation::Vertical, AxisPosition::Top) => {
                // Default to left for vertical axis
                let x = viewport.top_left.x;
                (
                    Point::new(x, viewport.top_left.y),
                    Point::new(x, edge(viewport.top_left.y, viewport.size.height)),
                )
            }
        }
    }

    /// Calculate the position for a tick mark
    fn calculate_tick_position(&self, value: T, viewport: Rectangle) -> Point {
        let screen_coord = self.transform_value(value, viewport);

        match (self.config.orientation, self.config.position) {
            (AxisOrientation::Horizontal, AxisPosition::Bottom) => Point::new(
                screen_coord,
                edge(viewport.top_left.y, viewport.size.height),
            ),
            (AxisOrientation::Horizontal, AxisPosition::Top) => {
                Point::new(screen_coord, viewport.top_left.y)
            }
            (AxisOrientation::Vertical, AxisPosition::Left) => {
                Point::new(viewport.top_left.x, screen_coord)
            }
            (AxisOrientation::Vertical, AxisPosition::Right) => {
                Point::new(edge(viewport.top_left.x, viewport.size.width), screen_coord)
            }
            // Invalid combinations - treat as defaults
            (AxisOrientation::Horizontal, AxisPosition::Left)
            | (AxisOrientation::Horizontal, AxisPosition::Right) => {
                // Default to bottom for horizontal axis
                Point::new(
                    screen_coord,
                    edge(viewport.top_left.y, viewport.size.height),
                )
            }
            (AxisOrientation::Vertical, AxisPosition::Bottom)
            | (AxisOrientation::Vertical, AxisPosition::Top) => {
                // Default to left for vertical axis
                Point::new(viewport.top_left.x, screen_coord)
            }
        }
    }

    /// Calculate the grid line endpoints for a tick
    fn calculate_grid_line(
        &self,
        value: T,
        viewport: Rectangle,
        chart_area: Rectangle,
    ) -> (Point, Point) {
        let tick_pos = self.calculate_tick_position(value, viewport);

        match self.config.orientation {
            AxisOrientation::Horizontal => {
                // Vertical grid line
                (
                    Point::new(tick_pos.x, chart_area.top_left.y),
                    Point::new(
                        tick_pos.x,
                        edge(chart_area.top_left.y, chart_area.size.height),
                    ),
                )
            }
            AxisOrientation::Vertical => {
                // Horizontal grid line
                (
                    Point::new(chart_area.top_left.x, tick_pos.y),
                    Point::new(
                        edge(chart_area.top_left.x, chart_area.size.width),
                        tick_pos.y,
                    ),
                )
            }
        }
    }

    /// Draw tick marks, then the labels of the major ticks.
    ///
    /// The ticks are generated twice (once per pass) rather than collected,
    /// so no `Vec<Tick<T>, 32>` is held on the stack while drawing.
    fn draw_ticks_and_labels<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // Use a larger limit to accommodate both major and minor ticks
        const MAX_TICKS: usize = 50;

        // Draw tick marks
        if self.config.show_ticks {
            for (value, is_major) in
                self.tick_generator
                    .ticks(self.config.min, self.config.max, MAX_TICKS)
            {
                let tick_pos = self.calculate_tick_position(value, viewport);
                let tick_style = if is_major {
                    &self.style.major_ticks
                } else {
                    &self.style.minor_ticks
                };

                if tick_style.visible {
                    self.renderer.draw_tick(
                        tick_pos,
                        tick_style.length,
                        self.config.orientation,
                        &tick_style.line,
                        target,
                    )?;
                }
            }
        }

        // Draw labels
        if self.config.show_labels && self.style.labels.visible {
            let mut ticks = self
                .tick_generator
                .ticks(self.config.min, self.config.max, MAX_TICKS);
            while let Some((value, is_major)) = ticks.next() {
                if is_major {
                    let label = ticks.label(value);
                    let tick_pos = self.calculate_tick_position(value, viewport);
                    let label_pos = self.calculate_label_position(tick_pos);
                    draw_label_text(label.as_str(), label_pos, self.style.labels.color, target)?;
                }
            }
        }

        Ok(())
    }

    /// Draw only grid lines (public method for LineChart)
    pub fn draw_grid_lines<D>(
        &self,
        viewport: Rectangle,
        chart_area: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if !self.config.show_grid || self.style.grid_lines.is_none() {
            return Ok(());
        }
        if viewport.is_zero_sized() || chart_area.is_zero_sized() {
            return Ok(());
        }

        let grid_style = self.style.grid_lines.as_ref().unwrap();

        // Iterate the ticks instead of collecting them: no tick buffer on the stack
        for (value, is_major) in self
            .tick_generator
            .ticks(self.config.min, self.config.max, 20)
        {
            if is_major {
                let (start, end) = self.calculate_grid_line(value, viewport, chart_area);
                self.renderer
                    .draw_grid_line(start, end, grid_style, target)?;
            }
        }

        Ok(())
    }

    /// Draw only axis line, ticks, and labels (without grid lines)
    pub fn draw_axis_only<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // An empty viewport has no plot area to put an axis around
        if viewport.is_zero_sized() {
            return Ok(());
        }

        // Draw the main axis line
        if self.config.show_line {
            let (start, end) = self.calculate_axis_line(viewport);
            self.renderer
                .draw_axis_line(start, end, &self.style.axis_line, target)?;
        }

        self.draw_ticks_and_labels(viewport, target)?;

        Ok(())
    }
}

impl<T, C> Axis<T, C> for LinearAxis<T, C>
where
    T: AxisValue,
    C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>,
{
    type TickGenerator = LinearTickGenerator;
    type Style = AxisStyle<C>;

    fn min(&self) -> T {
        self.config.min
    }

    fn max(&self) -> T {
        self.config.max
    }

    fn orientation(&self) -> AxisOrientation {
        self.config.orientation
    }

    fn position(&self) -> AxisPosition {
        self.config.position
    }

    fn transform_value(&self, value: T, viewport: Rectangle) -> i32 {
        let min_f32 = self.config.min.to_f32();
        let max_f32 = self.config.max.to_f32();
        let value_f32 = value.to_f32();

        if max_f32 <= min_f32 {
            return match self.config.orientation {
                AxisOrientation::Horizontal => {
                    offset_coord(viewport.top_left.x, (viewport.size.width / 2) as i64)
                }
                AxisOrientation::Vertical => {
                    offset_coord(viewport.top_left.y, (viewport.size.height / 2) as i64)
                }
            };
        }

        let normalized = (value_f32 - min_f32) / (max_f32 - min_f32);

        match self.config.orientation {
            AxisOrientation::Horizontal => offset_coord(
                viewport.top_left.x,
                scaled_offset(normalized, viewport.size.width),
            ),
            AxisOrientation::Vertical => {
                // Y-axis is flipped (higher values at the top)
                offset_coord(
                    edge(viewport.top_left.y, viewport.size.height),
                    -scaled_offset(normalized, viewport.size.height),
                )
            }
        }
    }

    fn inverse_transform(&self, coordinate: i32, viewport: Rectangle) -> T {
        let min_f32 = self.config.min.to_f32();
        let max_f32 = self.config.max.to_f32();

        // Differences in i64: `coordinate - top_left` overflows i32.
        let normalized = match self.config.orientation {
            AxisOrientation::Horizontal => {
                (coordinate as i64 - viewport.top_left.x as i64) as f32
                    / (viewport.size.width as f32 - 1.0)
            }
            AxisOrientation::Vertical => {
                // Y-axis is flipped
                1.0 - ((coordinate as i64 - viewport.top_left.y as i64) as f32
                    / (viewport.size.height as f32 - 1.0))
            }
        };

        let value_f32 = min_f32 + normalized * (max_f32 - min_f32);
        T::from_f32(value_f32)
    }

    fn tick_generator(&self) -> &Self::TickGenerator {
        &self.tick_generator
    }

    fn style(&self) -> &Self::Style {
        &self.style
    }

    fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        self.draw_axis_only(viewport, target)
    }

    fn required_space(&self) -> u32 {
        let mut space = 0;

        // Space for axis line
        if self.config.show_line {
            space = self.style.axis_line.width;
        }

        // Space for ticks
        if self.config.show_ticks {
            let major_tick_space = if self.style.major_ticks.visible {
                self.style.major_ticks.length
            } else {
                0
            };
            let minor_tick_space = if self.style.minor_ticks.visible {
                self.style.minor_ticks.length
            } else {
                0
            };
            space = space.saturating_add(major_tick_space.max(minor_tick_space));
        }

        // Space for labels
        if self.config.show_labels && self.style.labels.visible {
            space = space
                .saturating_add(self.style.label_offset)
                .saturating_add(self.style.labels.font_size);
        }

        space
    }
}

impl<T, C> LinearAxis<T, C>
where
    T: AxisValue,
    C: PixelColor,
{
    /// Calculate the position for a label
    fn calculate_label_position(&self, tick_pos: Point) -> Point {
        match (self.config.orientation, self.config.position) {
            (AxisOrientation::Horizontal, AxisPosition::Bottom) => Point::new(
                tick_pos.x,
                offset_coord(tick_pos.y, self.style.label_offset as i64),
            ),
            (AxisOrientation::Horizontal, AxisPosition::Top) => Point::new(
                tick_pos.x,
                offset_coord(tick_pos.y, -(self.style.label_offset as i64)),
            ),
            (AxisOrientation::Vertical, AxisPosition::Left) => Point::new(
                offset_coord(tick_pos.x, -(self.style.label_offset as i64)),
                tick_pos.y,
            ),
            (AxisOrientation::Vertical, AxisPosition::Right) => Point::new(
                offset_coord(tick_pos.x, self.style.label_offset as i64),
                tick_pos.y,
            ),
            // Invalid combinations - treat as defaults
            (AxisOrientation::Horizontal, AxisPosition::Left)
            | (AxisOrientation::Horizontal, AxisPosition::Right) => {
                // Default to bottom for horizontal axis
                Point::new(
                    tick_pos.x,
                    offset_coord(tick_pos.y, self.style.label_offset as i64),
                )
            }
            (AxisOrientation::Vertical, AxisPosition::Bottom)
            | (AxisOrientation::Vertical, AxisPosition::Top) => {
                // Default to left for vertical axis
                Point::new(
                    offset_coord(tick_pos.x, -(self.style.label_offset as i64)),
                    tick_pos.y,
                )
            }
        }
    }
}

/// Draws a styled line, as one `fill_solid` when it is axis-aligned.
fn draw_axis_aligned<C, D>(
    start: Point,
    end: Point,
    style: &LineStyle<C>,
    target: &mut D,
) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    if style.width == 0 {
        return Ok(());
    }
    let Some((start, end)) = clip_segment(start, end, target.bounding_box(), style.width / 2 + 1)
    else {
        return Ok(());
    };
    if let Some(rect) = crate::chart::axis_line::axis_line_rect(start, end, style.width) {
        let Some(rect) = crate::chart::axis_line::drawable_rect(rect, target.bounding_box()) else {
            return Ok(());
        };
        return target
            .fill_solid(&rect, style.color)
            .map_err(|_| crate::error::ChartError::RenderingError);
    }
    let width = drawable_stroke_width(start, end, style.width);
    Line::new(start, end)
        .into_styled(PrimitiveStyle::with_stroke(style.color, width))
        .draw(target)
        .map_err(|_| crate::error::ChartError::RenderingError)?;
    Ok(())
}

/// Draws an axis label, centred on `position`, with `color`.
fn draw_label_text<C, D>(text: &str, position: Point, color: C, target: &mut D) -> ChartResult<()>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    use embedded_graphics::{
        mono_font::{ascii::FONT_6X10, MonoTextStyle},
        text::{Alignment, Text},
    };

    // Skip a label that cannot reach the target: off-screen text is
    // invisible, and embedded-graphics overflows laying out text near
    // the i32 limits. The slack covers a 16-character label in FONT_6X10.
    const SLACK: i64 = 128;
    const LIMIT: i64 = 1 << 29;
    let area = target.bounding_box();
    let (x, y) = (position.x as i64, position.y as i64);
    if x.abs() > LIMIT
        || y.abs() > LIMIT
        || x < area.top_left.x as i64 - SLACK
        || y < area.top_left.y as i64 - SLACK
        || x > area.top_left.x as i64 + area.size.width as i64 + SLACK
        || y > area.top_left.y as i64 + area.size.height as i64 + SLACK
    {
        return Ok(());
    }

    let text_style = MonoTextStyle::new(&FONT_6X10, color);

    Text::with_alignment(text, position, text_style, Alignment::Center)
        .draw(target)
        .map_err(|_| crate::error::ChartError::RenderingError)?;

    Ok(())
}

impl<C: PixelColor + From<embedded_graphics::pixelcolor::Rgb565>> AxisRenderer<C>
    for DefaultAxisRenderer<C>
{
    fn draw_axis_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        draw_axis_aligned(start, end, style, target)
    }

    fn draw_tick<D>(
        &self,
        position: Point,
        length: u32,
        orientation: AxisOrientation,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        let (start, end) = match orientation {
            AxisOrientation::Horizontal => {
                // Vertical tick mark - draw downward for bottom axis, upward for top axis
                (
                    Point::new(position.x, position.y),
                    Point::new(position.x, offset_coord(position.y, length as i64)),
                )
            }
            AxisOrientation::Vertical => {
                // Horizontal tick mark - draw leftward for left axis
                (
                    Point::new(position.x, position.y),
                    Point::new(offset_coord(position.x, -(length as i64)), position.y),
                )
            }
        };

        draw_axis_aligned(start, end, style, target)
    }

    fn draw_grid_line<D>(
        &self,
        start: Point,
        end: Point,
        style: &LineStyle<C>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        draw_axis_aligned(start, end, style, target)
    }

    fn draw_label<D>(&self, text: &str, position: Point, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        // The trait method has no color parameter; `LinearAxis` draws its
        // labels with the color of its `LabelStyle` instead.
        let black = embedded_graphics::pixelcolor::Rgb565::BLACK.into();
        draw_label_text(text, position, black, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    fn test_linear_axis_creation() {
        let axis: LinearAxis<f32, Rgb565> =
            LinearAxis::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);

        assert_eq!(axis.min(), 0.0);
        assert_eq!(axis.max(), 10.0);
        assert_eq!(axis.orientation(), AxisOrientation::Horizontal);
        assert_eq!(axis.position(), AxisPosition::Bottom);
    }

    #[test]
    fn test_value_transformation() {
        let axis: LinearAxis<f32, Rgb565> =
            LinearAxis::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom);

        let viewport = Rectangle::new(Point::new(0, 0), Size::new(100, 50));

        // Test transformation
        assert_eq!(axis.transform_value(0.0, viewport), 0);
        assert_eq!(axis.transform_value(10.0, viewport), 99);
        assert_eq!(axis.transform_value(5.0, viewport), 49);

        // Test inverse transformation
        assert!((axis.inverse_transform(0, viewport) - 0.0).abs() < 0.1);
        assert!((axis.inverse_transform(99, viewport) - 10.0).abs() < 0.1);
    }

    #[test]
    fn test_axis_builder_pattern() {
        let axis: LinearAxis<f32, Rgb565> =
            LinearAxis::new(0.0, 10.0, AxisOrientation::Vertical, AxisPosition::Left)
                .show_grid(true)
                .show_labels(false)
                .with_tick_generator(LinearTickGenerator::new(8));

        assert!(axis.config.show_grid);
        assert!(!axis.config.show_labels);
        // Note: Tick generator test commented out due to type inference issues
        // assert_eq!(axis.tick_generator().preferred_tick_count(), 8);
    }
}
