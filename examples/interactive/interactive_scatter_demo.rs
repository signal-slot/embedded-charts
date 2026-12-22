//! Interactive Scatter Chart Demo - select products with the mouse
//!
//! Plots 12 products as a scatter chart, one marker each, coloured by category:
//! - Moving the pointer over a marker enlarges it and names the product
//! - Clicking a marker selects it and shows its category and coordinates;
//!   clicking it again, or clicking elsewhere, clears the selection
//! - The pointer position in pixels is shown in the top left corner
//! - A legend names the category colours
//!
//! The chart is drawn by the library. Fixed, hidden axes give it the same data
//! range that the example uses to find the marker under the pointer.
//!
//! Run with: cargo run --example interactive_scatter_demo --features std,scatter

use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::legend::types::SymbolShape;
use embedded_charts::legend::{
    Legend, LegendBuilder, LegendOrientation, LegendPosition, LegendRenderer,
    StandardLegendBuilder, StandardLegendRenderer,
};
use embedded_charts::prelude::*;
use embedded_graphics::prelude::*;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    primitives::{Circle, PrimitiveStyle, Rectangle},
    text::{Alignment, Text},
};

#[cfg(feature = "std")]
use embedded_graphics_simulator::{
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window,
};

/// Product categories, in legend order
const CATEGORIES: [(&str, Rgb565); 5] = [
    ("High Performance", Rgb565::CSS_DARK_GREEN),
    ("Medium Performance", Rgb565::CSS_ORANGE),
    ("Budget", Rgb565::CSS_DARK_RED),
    ("Balanced", Rgb565::CSS_PURPLE),
    ("Premium", Rgb565::CSS_GOLD),
];

/// The colour of a category
fn category_color(category: &str) -> Rgb565 {
    CATEGORIES
        .iter()
        .find(|(name, _)| *name == category)
        .map_or(Rgb565::BLUE, |(_, color)| *color)
}

/// Interactive data point with metadata
#[derive(Debug, Clone)]
struct InteractivePoint {
    position: Point2D,
    label: &'static str,
    category: &'static str,
    selected: bool,
    hovered: bool,
}

impl InteractivePoint {
    fn new(x: f32, y: f32, label: &'static str, category: &'static str) -> Self {
        Self {
            position: Point2D::new(x, y),
            label,
            category,
            selected: false,
            hovered: false,
        }
    }

    /// Check if a screen coordinate hits this point
    fn hit_test(
        &self,
        screen_pos: Point,
        chart_viewport: Rectangle,
        data_bounds: &DataBounds<f32, f32>,
    ) -> bool {
        // Convert data coordinates to screen coordinates
        let screen_point = self.data_to_screen(chart_viewport, data_bounds);

        // Check if click is within point radius (8 pixels)
        let dx = screen_pos.x - screen_point.x;
        let dy = screen_pos.y - screen_point.y;
        let distance_sq = dx * dx + dy * dy;
        distance_sq <= 64 // 8 pixel radius squared
    }

    /// Convert data coordinates to screen coordinates
    fn data_to_screen(&self, viewport: Rectangle, bounds: &DataBounds<f32, f32>) -> Point {
        let x_ratio = (self.position.x - bounds.min_x) / (bounds.max_x - bounds.min_x);
        let y_ratio = (self.position.y - bounds.min_y) / (bounds.max_y - bounds.min_y);

        let screen_x = viewport.top_left.x + (x_ratio * viewport.size.width as f32) as i32;
        let screen_y = viewport.top_left.y + viewport.size.height as i32
            - (y_ratio * viewport.size.height as f32) as i32;

        Point::new(screen_x, screen_y)
    }
}

/// Interactive scatter chart manager
struct InteractiveScatterChart {
    points: heapless::Vec<InteractivePoint, 32>,
    chart: ScatterChart<Rgb565>,
    data_series: StaticDataSeries<Point2D, 256>,
    selected_point: Option<usize>,
    hovered_point: Option<usize>,
    mouse_position: Point,
    show_coordinates: bool,
    data_bounds: DataBounds<f32, f32>,
}

impl InteractiveScatterChart {
    fn new() -> ChartResult<Self> {
        // Create sample interactive data points
        let mut points = heapless::Vec::new();
        let sample_data = [
            (2.0, 8.5, "Product A", "High Performance"),
            (3.5, 7.2, "Product B", "High Performance"),
            (1.8, 8.8, "Product C", "High Performance"),
            (5.0, 5.5, "Product D", "Medium Performance"),
            (4.8, 6.0, "Product E", "Medium Performance"),
            (5.2, 5.0, "Product F", "Medium Performance"),
            (8.0, 2.5, "Product G", "Budget"),
            (7.5, 3.0, "Product H", "Budget"),
            (8.5, 2.0, "Product I", "Budget"),
            (6.0, 4.0, "Product J", "Balanced"),
            (4.0, 6.5, "Product K", "Premium"),
            (3.0, 7.8, "Product L", "Premium"),
        ];

        for (x, y, label, category) in sample_data.iter() {
            let _ = points.push(InteractivePoint::new(*x, *y, label, category));
        }

        // Create data series for the chart
        let mut data_series = StaticDataSeries::new();
        for point in &points {
            data_series.push(point.position)?;
        }

        // Calculate data bounds manually for simplicity
        let data_bounds = DataBounds::new(0.0, 10.0, 0.0, 10.0)?;

        // One colour per point, in series order (a palette holds up to 16)
        let mut colors = heapless::Vec::new();
        for point in &points {
            colors
                .push(category_color(point.category))
                .map_err(|_| ChartError::MemoryFull)?;
        }

        // Axes that draw nothing: they fix the chart to `data_bounds`
        let hidden_axis = |min, max, orientation, position| {
            LinearAxis::new(min, max, orientation, position)
                .show_line(false)
                .show_ticks(false)
                .show_labels(false)
        };

        // Create the scatter chart
        let chart = ScatterChart::builder()
            .point_shape(PointShape::Circle)
            .point_size(6)
            .with_color_mapping(ColorMapping {
                colors,
                strategy: ColorMappingStrategy::IndexBased,
            })
            .with_x_axis(hidden_axis(
                data_bounds.min_x,
                data_bounds.max_x,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ))
            .with_y_axis(hidden_axis(
                data_bounds.min_y,
                data_bounds.max_y,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ))
            .background_color(Rgb565::WHITE)
            .margins(Margins::all(20))
            .build()?;

        Ok(Self {
            points,
            chart,
            data_series,
            selected_point: None,
            hovered_point: None,
            mouse_position: Point::zero(),
            show_coordinates: true,
            data_bounds,
        })
    }

    /// Handle mouse click events
    fn handle_click(&mut self, click_pos: Point, viewport: Rectangle) {
        // Check if any point was clicked
        for (i, point) in self.points.iter_mut().enumerate() {
            if point.hit_test(click_pos, viewport, &self.data_bounds) {
                // Toggle selection
                point.selected = !point.selected;
                self.selected_point = if point.selected { Some(i) } else { None };

                // Clear other selections
                for (j, other_point) in self.points.iter_mut().enumerate() {
                    if i != j {
                        other_point.selected = false;
                    }
                }
                return;
            }
        }

        // No point clicked, clear selection
        self.selected_point = None;
        for point in self.points.iter_mut() {
            point.selected = false;
        }
    }

    /// Handle mouse movement for hover effects
    fn handle_mouse_move(&mut self, mouse_pos: Point, viewport: Rectangle) {
        self.mouse_position = mouse_pos;

        // Update hover states
        let mut found_hover = false;
        for (i, point) in self.points.iter_mut().enumerate() {
            let was_hovered = point.hovered;
            point.hovered = point.hit_test(mouse_pos, viewport, &self.data_bounds);

            if point.hovered && !found_hover {
                self.hovered_point = Some(i);
                found_hover = true;
            } else if was_hovered && !point.hovered {
                point.hovered = false;
            }
        }

        if !found_hover {
            self.hovered_point = None;
        }
    }

    /// The part of `viewport` that the data range covers
    fn plot_area(&self, viewport: Rectangle) -> Rectangle {
        self.chart.config().margins.apply_to(viewport)
    }

    /// Render the chart, the highlighted markers and the side panel
    fn render<D>(&self, display: &mut D, viewport: Rectangle) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        // The chart draws every product once
        self.chart
            .draw(&self.data_series, self.chart.config(), viewport, display)?;

        self.render_highlights(display, self.plot_area(viewport))?;
        self.render_info_panel(display, viewport)?;
        self.render_coordinates(display)?;

        Ok(())
    }

    /// Enlarge the selected and the hovered marker
    fn render_highlights<D>(&self, display: &mut D, plot_area: Rectangle) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        for point in &self.points {
            let screen_pos = point.data_to_screen(plot_area, &self.data_bounds);

            let (color, size) = if point.selected {
                (Rgb565::RED, 10u32)
            } else if point.hovered {
                (category_color(point.category), 10u32)
            } else {
                continue;
            };

            // Draw the point
            Circle::new(
                Point::new(
                    screen_pos.x - (size / 2) as i32,
                    screen_pos.y - (size / 2) as i32,
                ),
                size,
            )
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(display)
            .map_err(|_| ChartError::RenderingError)?;

            // Draw selection ring
            if point.selected {
                Circle::new(Point::new(screen_pos.x - 12, screen_pos.y - 12), 24)
                    .into_styled(PrimitiveStyle::with_stroke(Rgb565::RED, 2))
                    .draw(display)
                    .map_err(|_| ChartError::RenderingError)?;
            }
        }

        Ok(())
    }

    /// Render information panel
    fn render_info_panel<D>(&self, display: &mut D, viewport: Rectangle) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        let panel_x = viewport.top_left.x + viewport.size.width as i32 + 10;
        let panel_y = viewport.top_left.y;

        let text_style = MonoTextStyle::new(&FONT_6X10, Rgb565::BLACK);

        // Title
        Text::with_alignment(
            "Interactive Demo",
            Point::new(panel_x, panel_y + 15),
            text_style,
            Alignment::Left,
        )
        .draw(display)
        .map_err(|_| ChartError::RenderingError)?;

        // Instructions
        let instructions = ["Click points to select", "Hover for preview"];

        for (i, instruction) in instructions.iter().enumerate() {
            Text::with_alignment(
                instruction,
                Point::new(panel_x, panel_y + 35 + i as i32 * 12),
                text_style,
                Alignment::Left,
            )
            .draw(display)
            .map_err(|_| ChartError::RenderingError)?;
        }

        // Legend: one entry per category, in the colour of its markers
        let mut legend = StandardLegendBuilder::new()
            .position(LegendPosition::Right)
            .orientation(LegendOrientation::Vertical)
            .professional_style();
        for (name, color) in CATEGORIES {
            legend = legend.add_custom_entry(name, color, SymbolShape::Circle, 6)?;
        }
        let legend = legend.build()?;
        StandardLegendRenderer::new().render(
            &legend,
            Rectangle::new(Point::new(panel_x, panel_y + 65), legend.calculate_size()),
            display,
        )?;

        // Selected point info
        if let Some(selected_idx) = self.selected_point {
            if let Some(point) = self.points.get(selected_idx) {
                let info_y = panel_y + 250;

                Text::with_alignment(
                    "Selected:",
                    Point::new(panel_x, info_y),
                    MonoTextStyle::new(&FONT_6X10, Rgb565::RED),
                    Alignment::Left,
                )
                .draw(display)
                .map_err(|_| ChartError::RenderingError)?;

                Text::with_alignment(
                    point.label,
                    Point::new(panel_x, info_y + 15),
                    text_style,
                    Alignment::Left,
                )
                .draw(display)
                .map_err(|_| ChartError::RenderingError)?;

                Text::with_alignment(
                    point.category,
                    Point::new(panel_x, info_y + 30),
                    text_style,
                    Alignment::Left,
                )
                .draw(display)
                .map_err(|_| ChartError::RenderingError)?;

                // Coordinates
                let coord_text = heapless::String::<32>::new();
                let mut coord_text = coord_text;
                use core::fmt::Write;
                write!(
                    coord_text,
                    "({:.1}, {:.1})",
                    point.position.x, point.position.y
                )
                .map_err(|_| ChartError::RenderingError)?;

                Text::with_alignment(
                    coord_text.as_str(),
                    Point::new(panel_x, info_y + 45),
                    text_style,
                    Alignment::Left,
                )
                .draw(display)
                .map_err(|_| ChartError::RenderingError)?;
            }
        }

        // Hovered point info
        if let Some(hovered_idx) = self.hovered_point {
            if self.selected_point != self.hovered_point {
                if let Some(point) = self.points.get(hovered_idx) {
                    let hover_y = panel_y + 320;

                    Text::with_alignment(
                        "Hover:",
                        Point::new(panel_x, hover_y),
                        MonoTextStyle::new(&FONT_6X10, Rgb565::CSS_ORANGE),
                        Alignment::Left,
                    )
                    .draw(display)
                    .map_err(|_| ChartError::RenderingError)?;

                    Text::with_alignment(
                        point.label,
                        Point::new(panel_x, hover_y + 15),
                        text_style,
                        Alignment::Left,
                    )
                    .draw(display)
                    .map_err(|_| ChartError::RenderingError)?;
                }
            }
        }

        Ok(())
    }

    /// Render mouse coordinates
    fn render_coordinates<D>(&self, display: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        if !self.show_coordinates {
            return Ok(());
        }

        let coord_text = heapless::String::<32>::new();
        let mut coord_text = coord_text;
        use core::fmt::Write;
        write!(
            coord_text,
            "Mouse: ({}, {})",
            self.mouse_position.x, self.mouse_position.y
        )
        .map_err(|_| ChartError::RenderingError)?;

        Text::with_alignment(
            coord_text.as_str(),
            Point::new(10, 10),
            MonoTextStyle::new(&FONT_6X10, Rgb565::BLACK),
            Alignment::Left,
        )
        .draw(display)
        .map_err(|_| ChartError::RenderingError)?;

        Ok(())
    }
}

#[cfg(feature = "std")]
fn main() -> ChartResult<()> {
    println!("Interactive Scatter Chart Demo");
    println!("  Move the mouse over a marker to see the product");
    println!("  Click a marker to select it, click elsewhere to clear");
    println!("  Close the window to exit");

    let mut chart = InteractiveScatterChart::new()?;

    let mut display = SimulatorDisplay::<Rgb565>::new(Size::new(800, 600));
    let mut window = Window::new(
        "Interactive Scatter Chart Demo",
        &OutputSettingsBuilder::new().build(),
    );
    let chart_viewport = Rectangle::new(Point::new(20, 20), Size::new(560, 560));

    // The shared window runner does not pass mouse events on, so run a loop here
    loop {
        display
            .clear(Rgb565::WHITE)
            .map_err(|_| ChartError::RenderingError)?;
        chart.render(&mut display, chart_viewport)?;

        // `update` also limits the frame rate; `events` needs one call to it first
        window.update(&display);

        for event in window.events() {
            match event {
                SimulatorEvent::Quit => return Ok(()),
                SimulatorEvent::MouseMove { point } => {
                    chart.handle_mouse_move(point, chart.plot_area(chart_viewport));
                }
                SimulatorEvent::MouseButtonUp { point, .. } => {
                    chart.handle_click(point, chart.plot_area(chart_viewport));
                }
                _ => {}
            }
        }
    }
}

#[cfg(not(feature = "std"))]
fn main() {
    println!("Interactive examples require the 'std' feature to run with the simulator");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_interactive_point_creation() {
        let point = InteractivePoint::new(5.0, 10.0, "Test", "Category");
        assert_eq!(point.position.x, 5.0);
        assert_eq!(point.position.y, 10.0);
        assert_eq!(point.label, "Test");
        assert_eq!(point.category, "Category");
        assert!(!point.selected);
        assert!(!point.hovered);
    }

    #[test]
    fn test_interactive_chart_creation() {
        let chart = InteractiveScatterChart::new();
        assert!(chart.is_ok());

        let chart = chart.unwrap();
        assert!(!chart.points.is_empty());
        assert_eq!(chart.selected_point, None);
        assert_eq!(chart.hovered_point, None);
    }

    #[test]
    fn test_hit_detection() {
        let point = InteractivePoint::new(5.0, 5.0, "Test", "Category");
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
        let bounds = DataBounds {
            min_x: 0.0,
            max_x: 10.0,
            min_y: 0.0,
            max_y: 10.0,
        };

        // Point should be at screen coordinates (50, 50)
        let screen_point = point.data_to_screen(viewport, &bounds);
        assert_eq!(screen_point.x, 50);
        assert_eq!(screen_point.y, 50);

        // Hit test should work within radius
        assert!(point.hit_test(Point::new(50, 50), viewport, &bounds));
        assert!(point.hit_test(Point::new(55, 55), viewport, &bounds));
        assert!(!point.hit_test(Point::new(70, 70), viewport, &bounds));
    }
}
