//! Grid type implementations.

use crate::error::ChartResult;
use crate::grid::style::GridStyle;
use crate::grid::traits::{DefaultGridRenderer, Grid, GridOrientation};
use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::axes::linear::end;
use crate::axes::traits::TickGenerator;
use crate::grid::traits::TickAlignedGrid;

/// Grid spacing configuration
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum GridSpacing {
    /// Fixed spacing in pixels
    Pixels(u32),
    /// Spacing in data units. Not implemented: [`LinearGrid`] has no data
    /// range, so whatever the value, it spaces the lines a tenth of the
    /// viewport's height (horizontal grid) or width (vertical grid) apart,
    /// rounded down to whole pixels.
    DataUnits(f32),
    /// Automatic spacing based on viewport size
    Auto,
}

/// Grid type enumeration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GridType {
    /// Linear grid with evenly spaced lines
    Linear,
    /// Grid aligned with axis ticks
    TickBased,
    /// Custom grid with user-defined positions
    Custom,
}

/// Linear grid with evenly spaced grid lines
#[derive(Debug, Clone)]
pub struct LinearGrid<C: PixelColor> {
    /// Grid orientation
    orientation: GridOrientation,
    /// Spacing between grid lines
    spacing: GridSpacing,
    /// Grid style
    style: GridStyle<C>,
    /// Whether the style was set on this grid, and is not the grid system's
    own_style: bool,
    /// Whether the grid is visible
    visible: bool,
    /// Grid renderer
    renderer: DefaultGridRenderer,
}

impl<C: PixelColor> LinearGrid<C> {
    /// Create a new linear grid
    pub fn new(orientation: GridOrientation, spacing: GridSpacing) -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            orientation,
            spacing,
            style: GridStyle::default(),
            own_style: false,
            visible: true,
            renderer: DefaultGridRenderer,
        }
    }

    /// Create a horizontal linear grid
    pub fn horizontal(spacing: GridSpacing) -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self::new(GridOrientation::Horizontal, spacing)
    }

    /// Create a vertical linear grid
    pub fn vertical(spacing: GridSpacing) -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self::new(GridOrientation::Vertical, spacing)
    }

    /// Set the grid style
    ///
    /// It wins over the style of a [`GridSystem`](crate::grid::GridSystem).
    pub fn with_style(mut self, style: GridStyle<C>) -> Self {
        self.style = style;
        self.own_style = true;
        self
    }

    /// The style, if it is that of the grid system and not the grid's own
    pub(crate) fn system_style(&mut self) -> Option<&mut GridStyle<C>> {
        (!self.own_style).then_some(&mut self.style)
    }

    /// Set grid visibility
    pub fn with_visibility(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Calculate spacing in pixels for the given viewport
    fn calculate_pixel_spacing(&self, viewport: Rectangle) -> u32 {
        match self.spacing {
            GridSpacing::Pixels(pixels) => pixels,
            GridSpacing::DataUnits(_) => {
                // For linear grids, we need to estimate pixel spacing
                // This is a simplified calculation
                match self.orientation {
                    GridOrientation::Horizontal => viewport.size.height / 10,
                    GridOrientation::Vertical => viewport.size.width / 10,
                }
            }
            GridSpacing::Auto => match self.orientation {
                GridOrientation::Horizontal => (viewport.size.height / 8).max(20),
                GridOrientation::Vertical => (viewport.size.width / 8).max(20),
            },
        }
    }
}

impl<C: PixelColor + 'static> Grid<C> for LinearGrid<C> {
    fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if !self.visible || !self.style.visibility.shows(self.orientation) {
            return Ok(());
        }

        // Iterate the positions instead of collecting them into a Vec
        let spacing = self.calculate_pixel_spacing(viewport);
        let positions = SpacedPositions::new(viewport, self.orientation, spacing).up_to_target(
            target.bounding_box(),
            self.style.major.line.line_style.width,
        );
        self.renderer.draw_lines(
            self.orientation,
            positions,
            &[],
            &self.style,
            viewport,
            target,
        )
    }

    fn orientation(&self) -> GridOrientation {
        self.orientation
    }

    fn is_visible(&self) -> bool {
        self.visible
    }

    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    fn style(&self) -> &GridStyle<C> {
        &self.style
    }

    fn set_style(&mut self, style: GridStyle<C>) {
        self.style = style;
        self.own_style = true;
    }

    fn calculate_positions(&self, viewport: Rectangle) -> heapless::Vec<i32, 64> {
        let spacing = self.calculate_pixel_spacing(viewport);
        SpacedPositions::new(viewport, self.orientation, spacing).collect()
    }

    fn spacing(&self) -> f32 {
        match self.spacing {
            GridSpacing::Pixels(pixels) => pixels as f32,
            GridSpacing::DataUnits(units) => units,
            GridSpacing::Auto => 1.0,
        }
    }

    fn set_spacing(&mut self, spacing: f32) {
        self.spacing = GridSpacing::DataUnits(spacing);
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

/// Grid that aligns with axis ticks
#[derive(Debug, Clone)]
pub struct TickBasedGrid<T, C>
where
    T: Copy + PartialOrd + core::fmt::Display,
    C: PixelColor,
{
    /// Grid orientation
    orientation: GridOrientation,
    /// Grid style
    style: GridStyle<C>,
    /// Whether the style was set on this grid, and is not the grid system's
    own_style: bool,
    /// Whether the grid is visible
    visible: bool,
    /// Whether to show only major tick grid lines
    major_ticks_only: bool,
    /// Grid renderer
    renderer: DefaultGridRenderer,
    /// Phantom data for axis value type
    _phantom: core::marker::PhantomData<T>,
}

impl<T, C> TickBasedGrid<T, C>
where
    T: Copy + PartialOrd + core::fmt::Display,
    C: PixelColor,
{
    /// Create a new tick-based grid
    pub fn new(orientation: GridOrientation) -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            orientation,
            style: GridStyle::default(),
            own_style: false,
            visible: true,
            major_ticks_only: false,
            renderer: DefaultGridRenderer,
            _phantom: core::marker::PhantomData,
        }
    }

    /// Create a horizontal tick-based grid
    pub fn horizontal() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self::new(GridOrientation::Horizontal)
    }

    /// Create a vertical tick-based grid
    pub fn vertical() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self::new(GridOrientation::Vertical)
    }

    /// Set the grid style
    ///
    /// It wins over the style of a [`GridSystem`](crate::grid::GridSystem).
    pub fn with_style(mut self, style: GridStyle<C>) -> Self {
        self.style = style;
        self.own_style = true;
        self
    }

    /// The style, if it is that of the grid system and not the grid's own
    pub(crate) fn system_style(&mut self) -> Option<&mut GridStyle<C>> {
        (!self.own_style).then_some(&mut self.style)
    }

    /// Set grid visibility. The public way is [`Grid::set_visible`].
    pub(crate) fn with_visibility(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Set whether to show only major tick grid lines
    pub fn with_major_ticks_only(mut self, major_only: bool) -> Self {
        self.major_ticks_only = major_only;
        self
    }

    /// Check if only major tick grid lines are shown
    pub fn is_major_ticks_only(&self) -> bool {
        self.major_ticks_only
    }

    /// Spacing in pixels used when drawing without an axis
    fn pixel_spacing(&self, viewport: Rectangle) -> u32 {
        match self.orientation {
            GridOrientation::Horizontal => viewport.size.height / 8,
            GridOrientation::Vertical => viewport.size.width / 8,
        }
    }

    /// Set whether to show grid lines for major ticks only
    pub fn set_major_ticks_only(&mut self, major_only: bool) {
        self.major_ticks_only = major_only;
    }
}

impl<T, C> Grid<C> for TickBasedGrid<T, C>
where
    T: Copy + PartialOrd + core::fmt::Display + 'static,
    C: PixelColor + 'static,
{
    fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if !self.visible || !self.style.visibility.shows(self.orientation) {
            return Ok(());
        }

        // For basic grid drawing without axis, fall back to linear spacing.
        // Iterate the positions instead of collecting them into a Vec.
        let spacing = self.pixel_spacing(viewport);
        let positions = SpacedPositions::new(viewport, self.orientation, spacing);
        self.renderer.draw_lines(
            self.orientation,
            positions,
            &[],
            &self.style,
            viewport,
            target,
        )
    }

    fn orientation(&self) -> GridOrientation {
        self.orientation
    }

    fn is_visible(&self) -> bool {
        self.visible
    }

    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    fn style(&self) -> &GridStyle<C> {
        &self.style
    }

    fn set_style(&mut self, style: GridStyle<C>) {
        self.style = style;
        self.own_style = true;
    }

    fn calculate_positions(&self, viewport: Rectangle) -> heapless::Vec<i32, 64> {
        SpacedPositions::new(viewport, self.orientation, self.pixel_spacing(viewport)).collect()
    }

    fn spacing(&self) -> f32 {
        1.0 // Default spacing for tick-based grids
    }

    fn set_spacing(&mut self, _spacing: f32) {
        // Spacing is determined by axis ticks, so this is a no-op
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

impl<T, C> TickAlignedGrid<T, C> for TickBasedGrid<T, C>
where
    T: crate::axes::traits::AxisValue + 'static,
    C: PixelColor + 'static,
{
    fn draw_with_axis<D, A>(&self, viewport: Rectangle, axis: &A, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
        A: crate::axes::traits::Axis<T, C>,
    {
        if !self.visible || !self.style.visibility.shows(self.orientation) {
            return Ok(());
        }

        // Iterate the axis ticks directly instead of collecting their
        // screen positions into a Vec
        let ticks = axis
            .tick_generator()
            .__tick_values(axis.min(), axis.max(), 32);

        for (value, is_major) in ticks {
            if self.major_ticks_only && !is_major {
                continue;
            }
            let pos = axis.transform_value(value, viewport);
            let (start, end) = grid_line_ends(self.orientation, pos, viewport);

            // Draw grid lines based on tick type
            if self.style.major.enabled && self.style.visibility.major {
                self.renderer.draw_straight_line(
                    start,
                    end,
                    &self.style.major.line.line_style,
                    target,
                )?;
            }
        }

        Ok(())
    }

    fn calculate_tick_positions<A>(&self, viewport: Rectangle, axis: &A) -> heapless::Vec<i32, 64>
    where
        A: crate::axes::traits::Axis<T, C>,
    {
        let mut positions = heapless::Vec::new();

        // Generate ticks for the axis range
        let ticks = axis
            .tick_generator()
            .generate_ticks(axis.min(), axis.max(), 32);

        for tick in ticks.iter() {
            if self.major_ticks_only && !tick.is_major {
                continue;
            }

            let screen_pos = axis.transform_value(tick.value, viewport);
            let _ = positions.push(screen_pos);
        }

        positions
    }

    fn set_major_ticks_only(&mut self, major_only: bool) {
        self.major_ticks_only = major_only;
    }

    fn is_major_ticks_only(&self) -> bool {
        self.major_ticks_only
    }
}

/// Ends of the grid line at `pos`, across the whole viewport.
fn grid_line_ends(orientation: GridOrientation, pos: i32, viewport: Rectangle) -> (Point, Point) {
    let Rectangle { top_left, size } = viewport;
    match orientation {
        GridOrientation::Horizontal => (
            Point::new(top_left.x, pos),
            Point::new(end(top_left.x, size.width), pos),
        ),
        GridOrientation::Vertical => (
            Point::new(pos, top_left.y),
            Point::new(pos, end(top_left.y, size.height)),
        ),
    }
}

impl DefaultGridRenderer {
    /// Draws the major line of `style` across the viewport at each of the
    /// `spaced` and then of the `listed` positions.
    ///
    /// One copy for all kinds of grids: a program links every kind, whichever
    /// it uses. `listed` points into the chart, so it must not be stored in a
    /// struct: the compiler would no longer see which options of the chart are
    /// off.
    #[inline(never)]
    fn draw_lines<C, D>(
        &self,
        orientation: GridOrientation,
        mut spaced: SpacedPositions,
        listed: &[i32],
        style: &GridStyle<C>,
        viewport: Rectangle,
        target: &mut D,
    ) -> ChartResult<()>
    where
        C: PixelColor,
        D: DrawTarget<Color = C>,
    {
        if !style.major.enabled || !style.visibility.major {
            return Ok(());
        }
        let mut index = 0;
        loop {
            let pos = if let Some(pos) = spaced.next() {
                pos
            } else if let Some(&pos) = listed.get(index) {
                index += 1;
                pos
            } else {
                return Ok(());
            };
            let (start, end) = grid_line_ends(orientation, pos, viewport);
            self.draw_straight_line(start, end, &style.major.line.line_style, target)?;
        }
    }
}

/// Evenly spaced grid line positions inside a viewport, produced lazily.
///
/// Yields the same positions, in the same order, as the `calculate_positions`
/// of [`LinearGrid`] and [`TickBasedGrid`] collect (at most 64), so the draw
/// paths do not need a `heapless::Vec<i32, 64>` on the stack.
struct SpacedPositions {
    orientation: GridOrientation,
    start: i32,
    // Distances from `start`: the positions themselves may overflow i32.
    next: u32,
    extent: u32,
    step: u32,
    remaining: u8,
}

impl SpacedPositions {
    /// Capacity of the position Vec returned by `calculate_positions`
    const MAX_POSITIONS: u8 = 64;

    fn new(viewport: Rectangle, orientation: GridOrientation, spacing: u32) -> Self {
        let (start, extent) = match orientation {
            GridOrientation::Horizontal => (viewport.top_left.y, viewport.size.height),
            GridOrientation::Vertical => (viewport.top_left.x, viewport.size.width),
        };
        Self {
            orientation,
            start,
            next: spacing,
            extent,
            step: spacing,
            remaining: Self::MAX_POSITIONS,
        }
    }

    /// Without the positions past the far edge of `area`, where a line of
    /// `width` pixels, whatever its pattern, draws nothing.
    fn up_to_target(mut self, area: Rectangle, width: u32) -> Self {
        // In a viewport that reaches over the end of `i32` the positions wrap
        // around and can come back to the target.
        if self.start.checked_add_unsigned(self.extent).is_none() {
            return self;
        }
        let edge = match self.orientation {
            GridOrientation::Horizontal => end(area.top_left.y, area.size.height),
            GridOrientation::Vertical => end(area.top_left.x, area.size.width),
        };
        // Not below the limit of `clip_straight`, which skips such lines
        let last = end(edge, width / 2);
        let visible = if last < self.start {
            0
        } else {
            last.abs_diff(self.start).saturating_add(1)
        };
        self.extent = self.extent.min(visible);
        self
    }
}

impl Iterator for SpacedPositions {
    type Item = i32;

    fn next(&mut self) -> Option<i32> {
        if self.remaining == 0 || self.next >= self.extent {
            return None;
        }
        let pos = self.start.wrapping_add_unsigned(self.next);
        self.remaining -= 1;
        // Saturated, it is not below `extent` and ends the iteration.
        self.next = self.next.saturating_add(self.step);
        Some(pos)
    }
}

/// The lines of a [`CustomGrid`], at most 64.
///
/// Not a `heapless::Vec`: that implements `Drop`, so every chart that can hold
/// a grid would have to be dropped as well. The call for it hides from the
/// compiler which options of the chart are off, and their code stays linked.
#[derive(Clone)]
struct LinePositions {
    values: [i32; 64],
    len: usize,
}

impl LinePositions {
    const fn new() -> Self {
        Self {
            values: [0; 64],
            len: 0,
        }
    }

    // Inline: a call into this crate would hide the options in the same way.
    #[inline]
    fn as_slice(&self) -> &[i32] {
        self.values.get(..self.len).unwrap_or_default()
    }
}

impl core::fmt::Debug for LinePositions {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.as_slice().fmt(f)
    }
}

/// Custom grid with user-defined positions
#[derive(Debug, Clone)]
pub struct CustomGrid<C: PixelColor> {
    /// Grid orientation
    orientation: GridOrientation,
    /// Custom grid line positions (in screen coordinates)
    positions: LinePositions,
    /// Grid style
    style: GridStyle<C>,
    /// Whether the style was set on this grid, and is not the grid system's
    own_style: bool,
    /// Whether the grid is visible
    visible: bool,
    /// Grid renderer
    renderer: DefaultGridRenderer,
}

impl<C: PixelColor> CustomGrid<C> {
    /// Create a new custom grid
    pub fn new(orientation: GridOrientation) -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self {
            orientation,
            positions: LinePositions::new(),
            style: GridStyle::default(),
            own_style: false,
            visible: true,
            renderer: DefaultGridRenderer,
        }
    }

    /// Create a horizontal custom grid
    pub fn horizontal() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self::new(GridOrientation::Horizontal)
    }

    /// Create a vertical custom grid
    pub fn vertical() -> Self
    where
        C: From<embedded_graphics::pixelcolor::Rgb565>,
    {
        Self::new(GridOrientation::Vertical)
    }

    /// Add a grid line at the specified position
    pub fn add_line(&mut self, position: i32) -> Result<(), crate::error::DataError> {
        let free = self.positions.values.get_mut(self.positions.len);
        *free.ok_or(crate::error::DataError::BufferFull)? = position;
        self.positions.len += 1;
        Ok(())
    }

    /// Add multiple grid lines
    pub fn add_lines(&mut self, positions: &[i32]) {
        for &pos in positions {
            let _ = self.add_line(pos);
        }
    }

    /// Clear all grid lines
    pub fn clear_lines(&mut self) {
        self.positions.len = 0;
    }

    /// Set the grid style
    ///
    /// It wins over the style of a [`GridSystem`](crate::grid::GridSystem).
    pub fn with_style(mut self, style: GridStyle<C>) -> Self {
        self.style = style;
        self.own_style = true;
        self
    }

    /// The style, if it is that of the grid system and not the grid's own
    pub(crate) fn system_style(&mut self) -> Option<&mut GridStyle<C>> {
        (!self.own_style).then_some(&mut self.style)
    }

    /// Add lines with builder pattern
    pub fn with_lines(mut self, positions: &[i32]) -> Self {
        self.add_lines(positions);
        self
    }
}

impl<C: PixelColor + 'static> Grid<C> for CustomGrid<C> {
    fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if !self.visible || !self.style.visibility.shows(self.orientation) {
            return Ok(());
        }

        // A spacing of `u32::MAX` gives no position.
        let none = SpacedPositions::new(viewport, self.orientation, u32::MAX);
        self.renderer.draw_lines(
            self.orientation,
            none,
            self.positions.as_slice(),
            &self.style,
            viewport,
            target,
        )
    }

    fn orientation(&self) -> GridOrientation {
        self.orientation
    }

    fn is_visible(&self) -> bool {
        self.visible
    }

    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    fn style(&self) -> &GridStyle<C> {
        &self.style
    }

    fn set_style(&mut self, style: GridStyle<C>) {
        self.style = style;
        self.own_style = true;
    }

    fn calculate_positions(&self, _viewport: Rectangle) -> heapless::Vec<i32, 64> {
        self.positions.as_slice().iter().copied().collect()
    }

    fn spacing(&self) -> f32 {
        // Calculate average spacing
        let positions = self.positions.as_slice();
        if positions.len() < 2 {
            return 1.0;
        }

        // u64: `b - a` and the sum of up to 63 differences overflow i32.
        let mut total_spacing = 0u64;
        for window in positions.windows(2) {
            if let [a, b] = window {
                total_spacing += a.abs_diff(*b) as u64;
            }
        }

        total_spacing as f32 / (positions.len() - 1) as f32
    }

    fn set_spacing(&mut self, _spacing: f32) {
        // Custom grids don't use automatic spacing
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    fn test_linear_grid_creation() {
        let grid: LinearGrid<Rgb565> = LinearGrid::horizontal(GridSpacing::Pixels(20));
        assert_eq!(grid.orientation(), GridOrientation::Horizontal);
        assert!(grid.is_visible());
    }

    #[test]
    fn test_tick_based_grid_creation() {
        let grid: TickBasedGrid<f32, Rgb565> = TickBasedGrid::vertical();
        assert_eq!(grid.orientation(), GridOrientation::Vertical);
        assert!(!grid.is_major_ticks_only());
    }

    #[test]
    fn test_custom_grid_creation() {
        let mut grid: CustomGrid<Rgb565> = CustomGrid::horizontal();
        assert_eq!(grid.orientation(), GridOrientation::Horizontal);

        grid.add_line(100).unwrap();
        grid.add_line(200).unwrap();

        let positions =
            grid.calculate_positions(Rectangle::new(Point::zero(), Size::new(400, 300)));
        assert_eq!(positions.len(), 2);
    }

    #[test]
    fn test_grid_spacing() {
        assert_eq!(GridSpacing::Pixels(20), GridSpacing::Pixels(20));
        assert_ne!(GridSpacing::Pixels(20), GridSpacing::Pixels(30));
        assert_ne!(GridSpacing::Pixels(20), GridSpacing::Auto);
    }

    #[test]
    fn test_grid_type() {
        assert_eq!(GridType::Linear, GridType::Linear);
        assert_ne!(GridType::Linear, GridType::TickBased);
    }
}
