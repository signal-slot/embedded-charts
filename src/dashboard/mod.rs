//! Dashboard layout system for composing multiple charts
//!
//! This module provides a flexible layout system for arranging multiple charts
//! on a single display, perfect for creating comprehensive dashboards in embedded
//! systems.
//!
//! [`PanelTarget`] writes the pixel runs of chart lines as solid fills, with the
//! same image. It helps on a display without a frame buffer whose driver opens
//! an address window for every `draw_iter` pixel. A driver that joins the pixels
//! of one `draw_iter` call itself, as `mipidsi` does by default, gains little or
//! nothing. With a frame buffer the wrapper only costs CPU time. See "Drawing
//! cost on a display bus" in `docs/DISPLAYS.md`.
//!
//! ## Example
//!
//! Drawing a chart into the panel needs the `line` feature (on by default):
//!
//! ```rust
//! # fn main() -> Result<(), embedded_charts::error::ChartError> {
//! # #[cfg(feature = "line")]
//! # {
//! use embedded_charts::data_points;
//! use embedded_charts::dashboard::{GridPosition, PanelTarget, SimpleDashboard};
//! use embedded_charts::prelude::*;
//! use embedded_graphics::{mock_display::MockDisplay, primitives::Rectangle};
//! # use embedded_graphics::primitives::PointsIter;
//!
//! let mut display = MockDisplay::<Rgb565>::new();
//! # display.set_allow_overdraw(true);
//! # display.set_allow_out_of_bounds_drawing(true);
//!
//! // Create a 2x2 dashboard with 4 pixels between the panels
//! let dashboard = SimpleDashboard::new(2, 2, 4);
//! let screen = Rectangle::new(Point::zero(), Size::new(64, 64));
//!
//! // Get the viewport of the top-left panel and draw a chart into it
//! let panel = dashboard.get_viewport(GridPosition::new(0, 0), screen);
//! let chart = LineChart::new();
//! let data = data_points![(0.0, 1.0), (1.0, 3.0), (2.0, 2.0)];
//! let mut target = PanelTarget::new(&mut display);
//! chart.draw(&data, chart.config(), panel, &mut target)?;
//! target.finish().unwrap(); // writes the last run
//! # assert!(panel.points().any(|p| display.get_pixel(p).is_some()));
//! # }
//! # Ok(())
//! # }
//! ```

mod grid;
mod layout;
mod panel_target;
mod simple;

pub use grid::{GridLayout, GridPosition};
pub use layout::{DashboardLayout, LayoutPreset};
pub use panel_target::PanelTarget;
pub use simple::{SimpleDashboard, MAX_DASHBOARD_CHARTS};

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::prelude::*;
    use embedded_graphics::primitives::Rectangle;

    #[test]
    fn test_simple_dashboard_creation() {
        let dashboard = SimpleDashboard::new(2, 2, 10);
        let viewport = Rectangle::new(Point::new(0, 0), Size::new(200, 200));

        // Test getting individual viewport
        let pos = GridPosition::new(0, 0);
        let chart_viewport = dashboard.get_viewport(pos, viewport);

        assert_eq!(chart_viewport.top_left, Point::new(0, 0));
        assert_eq!(chart_viewport.size.width, 95); // (200 - 10) / 2
    }

    #[test]
    fn test_layout_presets() {
        let preset = LayoutPreset::Quadrants;
        let layout = preset.to_layout();

        match layout {
            DashboardLayout::Grid(grid) => {
                assert_eq!(grid.rows, 2);
                assert_eq!(grid.cols, 2);
            }
            _ => panic!("Expected grid layout"),
        }
    }
}
