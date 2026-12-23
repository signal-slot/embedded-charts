//! Layout management for chart components.

use crate::chart::traits::Margins;
use crate::error::{LayoutError, LayoutResult};
use crate::math::floor_f32;
use embedded_graphics::{prelude::*, primitives::Rectangle};

/// `base + delta` saturated to the `i32` coordinate range.
fn offset(base: i32, delta: i64) -> i32 {
    (i64::from(base) + delta).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// `value` rounded up, saturated to the `i64` range. `value` must not be NaN.
/// (`f64::ceil` is not in `core` on the MSRV.)
fn ceil_to_i64(value: f64) -> i64 {
    let truncated = value as i64;
    if (truncated as f64) < value {
        truncated.saturating_add(1)
    } else {
        truncated
    }
}

/// One axis of [`Viewport::visible_data_bounds`]: the start and length of the
/// visible part of the data, and whether nothing of it is visible.
fn visible_axis(
    data_start: i32,
    data_size: u32,
    area_size: u32,
    zoom: f32,
    pan: i32,
) -> (i32, u32, bool) {
    if area_size == 0 {
        return (data_start, 0, true);
    }
    if data_size == 0 {
        return (data_start, 0, false);
    }

    // Screen pixels covered by the whole zoomed data range.
    let pixels = f64::from(zoom) * f64::from(area_size);
    // The data offset that lands `screen` pixels after the start of the area.
    let data_offset = |screen: i64| {
        let value = screen as f64 * f64::from(data_size) / pixels;
        ceil_to_i64(value).clamp(0, i64::from(data_size))
    };
    let pan = i64::from(pan);
    let start = data_offset(-pan);
    let end = data_offset(i64::from(area_size) - pan);

    // Data coordinates past `i32::MAX` do not exist.
    let empty = start >= end || i64::from(data_start) + start > i64::from(i32::MAX);
    (offset(data_start, start), (end - start) as u32, empty)
}

/// Layout manager for chart components
///
/// Area corners saturate at `i32::MAX`, so areas of a layout that reaches past
/// it can overlap.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ChartLayout {
    /// Total available area
    pub total_area: Rectangle,
    /// Chart drawing area (after margins)
    pub chart_area: Rectangle,
    /// Title area
    pub title_area: Option<Rectangle>,
    /// Legend area
    pub legend_area: Option<Rectangle>,
    /// X-axis area
    pub x_axis_area: Option<Rectangle>,
    /// Y-axis area
    pub y_axis_area: Option<Rectangle>,
}

impl ChartLayout {
    /// Create a new chart layout
    pub fn new(total_area: Rectangle) -> Self {
        Self {
            total_area,
            chart_area: total_area,
            title_area: None,
            legend_area: None,
            x_axis_area: None,
            y_axis_area: None,
        }
    }

    /// Apply margins to the current chart area
    ///
    /// Called first, the margins are taken from the total area. Space already
    /// reserved for a title, legend or axis stays reserved, and repeated calls
    /// add up. Margins larger than the area leave it empty, and its corner may
    /// then lie outside the area.
    pub fn with_margins(mut self, margins: Margins) -> Self {
        self.chart_area = margins.apply_to(self.chart_area);
        self
    }

    /// Reserve space for a title at the top
    ///
    /// Returns [`LayoutError::InsufficientSpace`] unless `height` is smaller
    /// than the chart area's height.
    pub fn with_title(mut self, height: u32) -> LayoutResult<Self> {
        if height >= self.chart_area.size.height {
            return Err(LayoutError::InsufficientSpace);
        }

        self.title_area = Some(Rectangle::new(
            self.chart_area.top_left,
            Size::new(self.chart_area.size.width, height),
        ));

        // Adjust chart area
        self.chart_area = Rectangle::new(
            Point::new(
                self.chart_area.top_left.x,
                offset(self.chart_area.top_left.y, i64::from(height)),
            ),
            Size::new(
                self.chart_area.size.width,
                self.chart_area.size.height - height,
            ),
        );

        Ok(self)
    }

    /// Reserve space for a legend
    ///
    /// Returns [`LayoutError::InsufficientSpace`] if the legend does not fit in
    /// the chart area: along the side it takes space from it must be smaller
    /// than the chart area, and across it no larger.
    pub fn with_legend(mut self, position: LegendPosition, size: Size) -> LayoutResult<Self> {
        match position {
            LegendPosition::Right => {
                if size.width >= self.chart_area.size.width
                    || size.height > self.chart_area.size.height
                {
                    return Err(LayoutError::InsufficientSpace);
                }

                self.legend_area = Some(Rectangle::new(
                    Point::new(
                        offset(
                            self.chart_area.top_left.x,
                            i64::from(self.chart_area.size.width) - i64::from(size.width),
                        ),
                        self.chart_area.top_left.y,
                    ),
                    size,
                ));

                // Adjust chart area
                self.chart_area = Rectangle::new(
                    self.chart_area.top_left,
                    Size::new(
                        self.chart_area.size.width - size.width,
                        self.chart_area.size.height,
                    ),
                );
            }
            LegendPosition::Bottom => {
                if size.height >= self.chart_area.size.height
                    || size.width > self.chart_area.size.width
                {
                    return Err(LayoutError::InsufficientSpace);
                }

                self.legend_area = Some(Rectangle::new(
                    Point::new(
                        self.chart_area.top_left.x,
                        offset(
                            self.chart_area.top_left.y,
                            i64::from(self.chart_area.size.height) - i64::from(size.height),
                        ),
                    ),
                    size,
                ));

                // Adjust chart area
                self.chart_area = Rectangle::new(
                    self.chart_area.top_left,
                    Size::new(
                        self.chart_area.size.width,
                        self.chart_area.size.height - size.height,
                    ),
                );
            }
            LegendPosition::Top => {
                if size.height >= self.chart_area.size.height
                    || size.width > self.chart_area.size.width
                {
                    return Err(LayoutError::InsufficientSpace);
                }

                self.legend_area = Some(Rectangle::new(self.chart_area.top_left, size));

                // Adjust chart area
                self.chart_area = Rectangle::new(
                    Point::new(
                        self.chart_area.top_left.x,
                        offset(self.chart_area.top_left.y, i64::from(size.height)),
                    ),
                    Size::new(
                        self.chart_area.size.width,
                        self.chart_area.size.height - size.height,
                    ),
                );
            }
            LegendPosition::Left => {
                if size.width >= self.chart_area.size.width
                    || size.height > self.chart_area.size.height
                {
                    return Err(LayoutError::InsufficientSpace);
                }

                self.legend_area = Some(Rectangle::new(self.chart_area.top_left, size));

                // Adjust chart area
                self.chart_area = Rectangle::new(
                    Point::new(
                        offset(self.chart_area.top_left.x, i64::from(size.width)),
                        self.chart_area.top_left.y,
                    ),
                    Size::new(
                        self.chart_area.size.width - size.width,
                        self.chart_area.size.height,
                    ),
                );
            }
        }

        Ok(self)
    }

    /// Reserve space for X-axis
    ///
    /// Returns [`LayoutError::InsufficientSpace`] unless `height` is smaller
    /// than the chart area's height.
    pub fn with_x_axis(mut self, height: u32) -> LayoutResult<Self> {
        if height >= self.chart_area.size.height {
            return Err(LayoutError::InsufficientSpace);
        }

        self.x_axis_area = Some(Rectangle::new(
            Point::new(
                self.chart_area.top_left.x,
                offset(
                    self.chart_area.top_left.y,
                    i64::from(self.chart_area.size.height) - i64::from(height),
                ),
            ),
            Size::new(self.chart_area.size.width, height),
        ));

        // Adjust chart area
        self.chart_area = Rectangle::new(
            self.chart_area.top_left,
            Size::new(
                self.chart_area.size.width,
                self.chart_area.size.height - height,
            ),
        );

        Ok(self)
    }

    /// Reserve space for Y-axis
    ///
    /// An X-axis area reserved earlier is narrowed to start right of the Y-axis,
    /// so that the order of [`with_x_axis`](Self::with_x_axis) and this method
    /// does not matter when they follow each other. This holds for a single
    /// X-axis: of several reserved earlier, only the last is narrowed and
    /// reached past.
    ///
    /// Returns [`LayoutError::InsufficientSpace`] unless `width` is smaller than
    /// the chart area's width.
    pub fn with_y_axis(mut self, width: u32) -> LayoutResult<Self> {
        if width >= self.chart_area.size.width {
            return Err(LayoutError::InsufficientSpace);
        }

        let mut height = self.chart_area.size.height;
        let left = offset(self.chart_area.top_left.x, i64::from(width));

        if let Some(x_axis) = &mut self.x_axis_area {
            // Reach down past an X-axis that lies directly below the chart area,
            // but not past anything reserved in between.
            let chart_bottom = i64::from(self.chart_area.top_left.y) + i64::from(height);
            if i64::from(x_axis.top_left.y) == chart_bottom {
                height = height.saturating_add(x_axis.size.height);
            }

            let right = i64::from(x_axis.top_left.x) + i64::from(x_axis.size.width);
            x_axis.top_left.x = left;
            x_axis.size.width = (right - i64::from(left)).clamp(0, i64::from(u32::MAX)) as u32;
        }

        self.y_axis_area = Some(Rectangle::new(
            self.chart_area.top_left,
            Size::new(width, height),
        ));

        // Adjust chart area
        self.chart_area = Rectangle::new(
            Point::new(left, self.chart_area.top_left.y),
            Size::new(
                self.chart_area.size.width - width,
                self.chart_area.size.height,
            ),
        );

        Ok(self)
    }

    /// Get the final chart drawing area
    pub fn chart_area(&self) -> Rectangle {
        self.chart_area
    }

    /// Validate that the layout has sufficient space
    ///
    /// Returns [`LayoutError::InsufficientSpace`] if the chart area is less
    /// than 10 pixels wide or high.
    pub fn validate(&self) -> LayoutResult<()> {
        if self.chart_area.size.width < 10 || self.chart_area.size.height < 10 {
            return Err(LayoutError::InsufficientSpace);
        }
        Ok(())
    }
}

/// Legend position options
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum LegendPosition {
    /// Legend on the top
    Top,
    /// Legend on the right
    Right,
    /// Legend on the bottom
    Bottom,
    /// Legend on the left
    Left,
}

/// Viewport management for chart rendering
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Viewport {
    /// The visible area
    pub area: Rectangle,
    /// Zoom level (1.0 = normal, >1.0 = zoomed in)
    pub zoom: f32,
    /// Pan offset
    pub offset: Point,
}

impl Viewport {
    /// Create a new viewport
    pub fn new(area: Rectangle) -> Self {
        Self {
            area,
            zoom: 1.0,
            offset: Point::zero(),
        }
    }

    /// Set the zoom level
    pub fn with_zoom(mut self, zoom: f32) -> Self {
        self.zoom = zoom.clamp(0.1, 10.0); // Clamp zoom to reasonable range
        self
    }

    /// Set the pan offset
    pub fn with_offset(mut self, offset: Point) -> Self {
        self.offset = offset;
        self
    }

    /// Transform a point from data coordinates to screen coordinates
    ///
    /// The position within [`area`](Self::area) is rounded down to a whole
    /// pixel, so data left of or above `data_bounds` does not land on the
    /// outermost pixel (without an offset). An axis of `data_bounds` with size 0
    /// is put in the middle of the zoomed range.
    pub fn transform_point(&self, data_point: Point, data_bounds: Rectangle) -> Point {
        // Normalize to 0-1 range
        let norm_x = if data_bounds.size.width > 0 {
            (i64::from(data_point.x) - i64::from(data_bounds.top_left.x)) as f32
                / data_bounds.size.width as f32
        } else {
            0.5
        };

        let norm_y = if data_bounds.size.height > 0 {
            (i64::from(data_point.y) - i64::from(data_bounds.top_left.y)) as f32
                / data_bounds.size.height as f32
        } else {
            0.5
        };

        // Apply zoom and offset
        let zoomed_x = norm_x * self.zoom;
        let zoomed_y = norm_y * self.zoom;

        // Transform to screen coordinates (float-to-int casts saturate)
        let screen_x = offset(
            self.area.top_left.x,
            i64::from(floor_f32(zoomed_x * self.area.size.width as f32) as i32)
                + i64::from(self.offset.x),
        );
        let screen_y = offset(
            self.area.top_left.y,
            i64::from(floor_f32(zoomed_y * self.area.size.height as f32) as i32)
                + i64::from(self.offset.y),
        );

        Point::new(screen_x, screen_y)
    }

    /// Check if a point is visible in the viewport
    pub fn is_point_visible(&self, point: Point) -> bool {
        let right = i64::from(self.area.top_left.x) + i64::from(self.area.size.width);
        let bottom = i64::from(self.area.top_left.y) + i64::from(self.area.size.height);
        point.x >= self.area.top_left.x
            && i64::from(point.x) < right
            && point.y >= self.area.top_left.y
            && i64::from(point.y) < bottom
    }

    /// Get the visible data bounds for the current viewport
    ///
    /// The inverse of [`transform_point`](Self::transform_point): the part of
    /// `full_data_bounds` whose integer data coordinates land on pixels of
    /// [`area`](Self::area). Each axis is the half-open range `top_left` to
    /// `top_left + size`, clipped to `full_data_bounds`. A zoom of 1 with no
    /// offset and a non-empty area gives `full_data_bounds` itself. The result
    /// does not depend on the selected math backend.
    ///
    /// # Special cases
    ///
    /// - **Unusable zoom** (NaN, infinite, zero or negative, possible by writing
    ///   the [`zoom`](Self::zoom) field): `full_data_bounds`, whatever the area
    ///   and offset, so that a bad zoom never culls data.
    /// - **Nothing visible** (zero-size area, view panned fully off the data, or
    ///   a zoom so high that no integer data coordinate is in view): a rectangle
    ///   of [`Size::zero()`] with its `top_left` inside or on the edge of
    ///   `full_data_bounds`. This applies even if only one axis shows nothing.
    /// - **Zero-size data** on an axis: `transform_point` puts such an axis in
    ///   the middle of the zoomed range, and it is returned unchanged (same
    ///   `top_left`, size 0) without testing it against the view. The other axis
    ///   is computed as usual.
    ///
    /// # Rounding
    ///
    /// `transform_point` computes in `f32`, this method in `f64`, so the two can
    /// disagree at the edges by up to 1 pixel: a coordinate inside the result
    /// may map 1 pixel outside the area, and one outside the result may map to
    /// the outermost pixel of the area. (At a high zoom 1 pixel is less than one
    /// data unit; at a low zoom it is several.) The tolerance grows beyond
    /// `f32`'s 24-bit integer precision, that is for data ranges over
    /// 16,777,216, or when the offset and zoomed positions reach millions of
    /// pixels.
    pub fn visible_data_bounds(&self, full_data_bounds: Rectangle) -> Rectangle {
        if !(self.zoom > 0.0 && self.zoom.is_finite()) {
            return full_data_bounds;
        }

        let (x, width, no_x) = visible_axis(
            full_data_bounds.top_left.x,
            full_data_bounds.size.width,
            self.area.size.width,
            self.zoom,
            self.offset.x,
        );
        let (y, height, no_y) = visible_axis(
            full_data_bounds.top_left.y,
            full_data_bounds.size.height,
            self.area.size.height,
            self.zoom,
            self.offset.y,
        );

        let size = if no_x || no_y {
            Size::zero()
        } else {
            Size::new(width, height)
        };
        Rectangle::new(Point::new(x, y), size)
    }
}

/// Component positioning utilities
///
/// Positions saturate at `i32::MAX`, so components placed beyond it can
/// overlap.
pub struct ComponentPositioning;

impl ComponentPositioning {
    /// Center a component within a container
    pub fn center_in_container(component_size: Size, container: Rectangle) -> Point {
        let x = offset(
            container.top_left.x,
            (i64::from(container.size.width) - i64::from(component_size.width)) / 2,
        );
        let y = offset(
            container.top_left.y,
            (i64::from(container.size.height) - i64::from(component_size.height)) / 2,
        );
        Point::new(x, y)
    }

    /// Align a component to the top-left of a container
    pub fn align_top_left(container: Rectangle, margin: u32) -> Point {
        Point::new(
            offset(container.top_left.x, i64::from(margin)),
            offset(container.top_left.y, i64::from(margin)),
        )
    }

    /// Align a component to the top-right of a container
    pub fn align_top_right(component_size: Size, container: Rectangle, margin: u32) -> Point {
        Point::new(
            offset(
                container.top_left.x,
                i64::from(container.size.width)
                    - i64::from(component_size.width)
                    - i64::from(margin),
            ),
            offset(container.top_left.y, i64::from(margin)),
        )
    }

    /// Align a component to the bottom-left of a container
    pub fn align_bottom_left(component_size: Size, container: Rectangle, margin: u32) -> Point {
        Point::new(
            offset(container.top_left.x, i64::from(margin)),
            offset(
                container.top_left.y,
                i64::from(container.size.height)
                    - i64::from(component_size.height)
                    - i64::from(margin),
            ),
        )
    }

    /// Align a component to the bottom-right of a container
    pub fn align_bottom_right(component_size: Size, container: Rectangle, margin: u32) -> Point {
        Point::new(
            offset(
                container.top_left.x,
                i64::from(container.size.width)
                    - i64::from(component_size.width)
                    - i64::from(margin),
            ),
            offset(
                container.top_left.y,
                i64::from(container.size.height)
                    - i64::from(component_size.height)
                    - i64::from(margin),
            ),
        )
    }

    /// Distribute components evenly in a horizontal layout
    ///
    /// Returns [`LayoutError::InsufficientSpace`] if the components with their
    /// spacing exceed the container's width, if one of them exceeds its height,
    /// or if there are more than 16.
    pub fn distribute_horizontal(
        component_sizes: &[Size],
        container: Rectangle,
        spacing: u32,
    ) -> LayoutResult<heapless::Vec<Point, 16>> {
        let mut positions = heapless::Vec::new();

        if component_sizes.is_empty() {
            return Ok(positions);
        }

        let total_width: u64 = component_sizes.iter().map(|s| u64::from(s.width)).sum();
        let total_spacing = u64::from(spacing) * (component_sizes.len() as u64 - 1);

        if total_width + total_spacing > u64::from(container.size.width)
            || component_sizes
                .iter()
                .any(|s| s.height > container.size.height)
        {
            return Err(LayoutError::InsufficientSpace);
        }

        let start_x = offset(
            container.top_left.x,
            ((u64::from(container.size.width) - total_width - total_spacing) / 2) as i64,
        );
        let mut current_x = start_x;

        for size in component_sizes {
            let y = offset(
                container.top_left.y,
                (i64::from(container.size.height) - i64::from(size.height)) / 2,
            );
            positions
                .push(Point::new(current_x, y))
                .map_err(|_| LayoutError::InsufficientSpace)?;
            current_x = offset(current_x, i64::from(size.width) + i64::from(spacing));
        }

        Ok(positions)
    }

    /// Distribute components evenly in a vertical layout
    ///
    /// Returns [`LayoutError::InsufficientSpace`] if the components with their
    /// spacing exceed the container's height, if one of them exceeds its width,
    /// or if there are more than 16.
    pub fn distribute_vertical(
        component_sizes: &[Size],
        container: Rectangle,
        spacing: u32,
    ) -> LayoutResult<heapless::Vec<Point, 16>> {
        let mut positions = heapless::Vec::new();

        if component_sizes.is_empty() {
            return Ok(positions);
        }

        let total_height: u64 = component_sizes.iter().map(|s| u64::from(s.height)).sum();
        let total_spacing = u64::from(spacing) * (component_sizes.len() as u64 - 1);

        if total_height + total_spacing > u64::from(container.size.height)
            || component_sizes
                .iter()
                .any(|s| s.width > container.size.width)
        {
            return Err(LayoutError::InsufficientSpace);
        }

        let start_y = offset(
            container.top_left.y,
            ((u64::from(container.size.height) - total_height - total_spacing) / 2) as i64,
        );
        let mut current_y = start_y;

        for size in component_sizes {
            let x = offset(
                container.top_left.x,
                (i64::from(container.size.width) - i64::from(size.width)) / 2,
            );
            positions
                .push(Point::new(x, current_y))
                .map_err(|_| LayoutError::InsufficientSpace)?;
            current_y = offset(current_y, i64::from(size.height) + i64::from(spacing));
        }

        Ok(positions)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chart_layout_creation() {
        let area = Rectangle::new(Point::zero(), Size::new(400, 300));
        let layout = ChartLayout::new(area);

        assert_eq!(layout.total_area, area);
        assert_eq!(layout.chart_area, area);
        assert!(layout.title_area.is_none());
    }

    #[test]
    fn test_layout_with_margins() {
        let area = Rectangle::new(Point::zero(), Size::new(400, 300));
        let margins = Margins::all(20);
        let layout = ChartLayout::new(area).with_margins(margins);

        assert_eq!(layout.chart_area.top_left, Point::new(20, 20));
        assert_eq!(layout.chart_area.size, Size::new(360, 260));
    }

    #[test]
    fn test_layout_with_title() {
        let area = Rectangle::new(Point::zero(), Size::new(400, 300));
        let layout = ChartLayout::new(area).with_title(30).unwrap();

        assert!(layout.title_area.is_some());
        let title_area = layout.title_area.unwrap();
        assert_eq!(title_area.size.height, 30);
        assert_eq!(layout.chart_area.size.height, 270);
    }

    #[test]
    fn test_viewport_creation() {
        let area = Rectangle::new(Point::zero(), Size::new(200, 150));
        let viewport = Viewport::new(area);

        assert_eq!(viewport.area, area);
        assert_eq!(viewport.zoom, 1.0);
        assert_eq!(viewport.offset, Point::zero());
    }

    #[test]
    fn test_viewport_with_zoom() {
        let area = Rectangle::new(Point::zero(), Size::new(200, 150));
        let viewport = Viewport::new(area).with_zoom(2.0);

        assert_eq!(viewport.zoom, 2.0);
    }

    #[test]
    fn test_component_positioning_center() {
        let container = Rectangle::new(Point::new(10, 10), Size::new(100, 80));
        let component_size = Size::new(20, 10);

        let position = ComponentPositioning::center_in_container(component_size, container);
        assert_eq!(position, Point::new(50, 45));
    }

    #[test]
    fn test_component_positioning_corners() {
        let container = Rectangle::new(Point::new(0, 0), Size::new(100, 80));
        let component_size = Size::new(20, 10);
        let margin = 5;

        let top_left = ComponentPositioning::align_top_left(container, margin);
        assert_eq!(top_left, Point::new(5, 5));

        let top_right = ComponentPositioning::align_top_right(component_size, container, margin);
        assert_eq!(top_right, Point::new(75, 5));

        let bottom_left =
            ComponentPositioning::align_bottom_left(component_size, container, margin);
        assert_eq!(bottom_left, Point::new(5, 65));

        let bottom_right =
            ComponentPositioning::align_bottom_right(component_size, container, margin);
        assert_eq!(bottom_right, Point::new(75, 65));
    }
}
