//! Grid system for embedded graphics charts.
//!
//! This module provides a comprehensive grid system that integrates with the chart
//! and axis systems to provide professional-looking grid lines for data visualization.

pub mod builder;
pub mod style;
pub mod traits;
pub mod types;

// Re-export main types
pub use builder::{CustomGridBuilder, GridBuilder, LinearGridBuilder, TickBasedGridBuilder};
pub use style::{GridLineStyle, GridStyle, GridVisibility, MajorGridStyle, MinorGridStyle};
pub use traits::{DefaultGridRenderer, Grid, GridConfiguration, GridOrientation, GridRenderer};
pub use types::{CustomGrid, GridSpacing, GridType, LinearGrid, TickBasedGrid};

pub use traits::TickAlignedGrid;

use crate::axes::traits::TickGenerator;
use crate::error::ChartResult;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// Main grid renderer that coordinates different grid types
#[derive(Debug)]
pub struct GridSystem<C: PixelColor> {
    /// Horizontal grid configuration
    horizontal: Option<GridContainer<C>>,
    /// Vertical grid configuration
    vertical: Option<GridContainer<C>>,
    /// Overall grid style
    style: GridStyle<C>,
    /// Whether the grid is enabled
    enabled: bool,
}

/// Container for different grid types
#[derive(Debug)]
// CustomGrid is stored inline: boxing would require a global allocator on no_std.
#[allow(clippy::large_enum_variant)]
#[non_exhaustive]
pub enum GridContainer<C: PixelColor> {
    /// Linear grid
    Linear(LinearGrid<C>),
    /// Tick-based grid for f32 values
    TickBasedF32(TickBasedGrid<f32, C>),
    /// Tick-based grid for i32 values
    TickBasedI32(TickBasedGrid<i32, C>),
    /// Custom grid
    Custom(CustomGrid<C>),
}

impl<C: PixelColor + 'static> GridContainer<C> {
    /// Draw the grid
    pub fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        match self {
            GridContainer::Linear(grid) => grid.draw(viewport, target),
            GridContainer::TickBasedF32(grid) => grid.draw(viewport, target),
            GridContainer::TickBasedI32(grid) => grid.draw(viewport, target),
            GridContainer::Custom(grid) => grid.draw(viewport, target),
        }
    }

    /// Get grid orientation
    pub fn orientation(&self) -> traits::GridOrientation {
        match self {
            GridContainer::Linear(grid) => grid.orientation(),
            GridContainer::TickBasedF32(grid) => grid.orientation(),
            GridContainer::TickBasedI32(grid) => grid.orientation(),
            GridContainer::Custom(grid) => grid.orientation(),
        }
    }

    /// Replace the style of the wrapped grid. It wins over the style of a
    /// [`GridSystem`].
    pub fn set_style(&mut self, style: GridStyle<C>) {
        match self {
            GridContainer::Linear(grid) => grid.set_style(style),
            GridContainer::TickBasedF32(grid) => grid.set_style(style),
            GridContainer::TickBasedI32(grid) => grid.set_style(style),
            GridContainer::Custom(grid) => grid.set_style(style),
        }
    }

    /// Check if grid is visible
    pub fn is_visible(&self) -> bool {
        match self {
            GridContainer::Linear(grid) => grid.is_visible(),
            GridContainer::TickBasedF32(grid) => grid.is_visible(),
            GridContainer::TickBasedI32(grid) => grid.is_visible(),
            GridContainer::Custom(grid) => grid.is_visible(),
        }
    }
}

impl<C: PixelColor> GridContainer<C> {
    /// Take the style of the grid system, unless the wrapped grid has its own
    fn inherit_style(&mut self, style: &GridStyle<C>) {
        let inherited = match self {
            GridContainer::Linear(grid) => grid.system_style(),
            GridContainer::TickBasedF32(grid) => grid.system_style(),
            GridContainer::TickBasedI32(grid) => grid.system_style(),
            GridContainer::Custom(grid) => grid.system_style(),
        };
        if let Some(inherited) = inherited {
            *inherited = style.clone();
        }
    }
}

impl<C: PixelColor> GridSystem<C> {
    /// Get the horizontal grid, if one is set
    pub fn horizontal_grid(&self) -> Option<&GridContainer<C>> {
        self.horizontal.as_ref()
    }

    /// Get the vertical grid, if one is set
    pub fn vertical_grid(&self) -> Option<&GridContainer<C>> {
        self.vertical.as_ref()
    }

    /// Get the overall grid style
    pub fn style(&self) -> &GridStyle<C> {
        &self.style
    }

    /// Replace the style of the grid system
    ///
    /// The grids are drawn in it, except a grid with a style of its own, which
    /// keeps that. [`draw_with_axes`](Self::draw_with_axes) always uses the
    /// style of the system.
    pub fn set_style(&mut self, style: GridStyle<C>) {
        self.style = style;
        if let Some(ref mut grid) = self.horizontal {
            grid.inherit_style(&self.style);
        }
        if let Some(ref mut grid) = self.vertical {
            grid.inherit_style(&self.style);
        }
    }
}

impl<C: PixelColor + 'static> GridSystem<C>
where
    C: From<embedded_graphics::pixelcolor::Rgb565>,
{
    /// Create a new empty grid system
    pub fn new() -> Self {
        Self {
            horizontal: None,
            vertical: None,
            style: GridStyle::default(),
            enabled: true,
        }
    }

    /// Create a builder for configuring the grid system
    pub fn builder() -> GridBuilder<C> {
        GridBuilder::new()
    }

    /// Set the horizontal grid
    ///
    /// It is drawn in the style of the system unless it has one of its own.
    pub fn set_horizontal_grid(&mut self, mut grid: GridContainer<C>) {
        grid.inherit_style(&self.style);
        self.horizontal = Some(grid);
    }

    /// Set the vertical grid
    ///
    /// It is drawn in the style of the system unless it has one of its own.
    pub fn set_vertical_grid(&mut self, mut grid: GridContainer<C>) {
        grid.inherit_style(&self.style);
        self.vertical = Some(grid);
    }

    /// Enable or disable the grid
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Check if the grid is enabled
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Draw the grid to the target
    pub fn draw<D>(&self, viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = C>,
    {
        if !self.enabled {
            return Ok(());
        }

        // Draw horizontal grid lines
        if let Some(ref horizontal_grid) = self.horizontal {
            horizontal_grid.draw(viewport, target)?;
        }

        // Draw vertical grid lines
        if let Some(ref vertical_grid) = self.vertical {
            vertical_grid.draw(viewport, target)?;
        }

        Ok(())
    }

    /// Draw grid lines that align with axis ticks
    ///
    /// Asks the tick generator of each axis given for at most 32 ticks (major
    /// and minor) and draws a solid or patterned line, in the major line style
    /// of the system, at each one inside the viewport.
    /// [`LinearTickGenerator`](crate::axes::LinearTickGenerator) gives the
    /// first 32 major ticks at most, and minor ticks, from the low end, only
    /// in the places left over. The visibility flags of the system style and
    /// whether its major lines are enabled are obeyed. The configured grids are
    /// not consulted; [`set_enabled(false)`](Self::set_enabled) turns this off.
    pub fn draw_with_axes<T, D, XA, YA>(
        &self,
        viewport: Rectangle,
        x_axis: Option<&XA>,
        y_axis: Option<&YA>,
        target: &mut D,
    ) -> ChartResult<()>
    where
        T: crate::axes::traits::AxisValue,
        D: DrawTarget<Color = C>,
        XA: crate::axes::traits::Axis<T, C>,
        YA: crate::axes::traits::Axis<T, C>,
    {
        if !self.enabled {
            return Ok(());
        }

        let visibility = self.style.visibility;
        let major = self.style.major.enabled && visibility.major;
        let x_axis = x_axis.filter(|_| major && visibility.vertical);
        let y_axis = y_axis.filter(|_| major && visibility.horizontal);

        // Draw grid lines aligned with axis ticks
        if let Some(x_axis) = x_axis {
            // Draw vertical grid lines at X-axis tick positions
            let ticks = TickGenerator::__tick_values(
                x_axis.tick_generator(),
                x_axis.min(),
                x_axis.max(),
                32, // all that the axis draws
            );

            for (value, _) in ticks {
                let x_pos = x_axis.transform_value(value, viewport);
                if x_pos >= viewport.top_left.x
                    && x_pos <= crate::axes::linear::end(viewport.top_left.x, viewport.size.width)
                {
                    let start = Point::new(x_pos, viewport.top_left.y);
                    let end = Point::new(
                        x_pos,
                        crate::axes::linear::end(viewport.top_left.y, viewport.size.height),
                    );

                    // Goes through the renderer so the pattern is honoured;
                    // its solid arm keeps the fill fast path.
                    traits::DefaultGridRenderer.draw_straight_line(
                        start,
                        end,
                        &self.style.major.line.line_style,
                        target,
                    )?;
                }
            }
        }

        if let Some(y_axis) = y_axis {
            // Draw horizontal grid lines at Y-axis tick positions
            let ticks = TickGenerator::__tick_values(
                y_axis.tick_generator(),
                y_axis.min(),
                y_axis.max(),
                32, // all that the axis draws
            );

            for (value, _) in ticks {
                let y_pos = y_axis.transform_value(value, viewport);
                if y_pos >= viewport.top_left.y
                    && y_pos <= crate::axes::linear::end(viewport.top_left.y, viewport.size.height)
                {
                    let start = Point::new(viewport.top_left.x, y_pos);
                    let end = Point::new(
                        crate::axes::linear::end(viewport.top_left.x, viewport.size.width),
                        y_pos,
                    );

                    // Goes through the renderer so the pattern is honoured;
                    // its solid arm keeps the fill fast path.
                    traits::DefaultGridRenderer.draw_straight_line(
                        start,
                        end,
                        &self.style.major.line.line_style,
                        target,
                    )?;
                }
            }
        }

        Ok(())
    }
}

impl<C: PixelColor + 'static> Default for GridSystem<C>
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
    use embedded_graphics::pixelcolor::Rgb565;

    #[test]
    fn test_grid_system_creation() {
        let grid: GridSystem<Rgb565> = GridSystem::new();
        assert!(grid.is_enabled());
        assert!(grid.horizontal.is_none());
        assert!(grid.vertical.is_none());
    }

    #[test]
    fn test_grid_system_enable_disable() {
        let mut grid: GridSystem<Rgb565> = GridSystem::new();
        assert!(grid.is_enabled());

        grid.set_enabled(false);
        assert!(!grid.is_enabled());

        grid.set_enabled(true);
        assert!(grid.is_enabled());
    }
}
