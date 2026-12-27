//! A line chart with axes and a dashed grid.
#![cfg_attr(target_os = "none", no_std, no_main)]
f64_straight::image!(image::draw);

#[cfg(target_os = "none")]
mod image {
    use core::hint::black_box;
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::grid::{GridSpacing, GridSystem};
    use embedded_charts::prelude::*;
    use embedded_graphics::pixelcolor::BinaryColor;
    use f64_straight::image::{viewport, Frame};

    pub fn draw(frame: &mut Frame) -> bool {
        let x = LinearAxis::new(0.0, 5.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
        let y = LinearAxis::new(0.0, 12.0, AxisOrientation::Vertical, AxisPosition::Left);
        let grid = GridSystem::builder()
            .horizontal_linear(GridSpacing::Pixels(12))
            .vertical_linear(GridSpacing::Pixels(16))
            .dashed()
            .build();
        let Ok(chart) = LineChart::builder()
            .line_color(BinaryColor::On)
            .with_grid(grid)
            .with_x_axis(x)
            .with_y_axis(y)
            .build()
        else {
            return false;
        };
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for (x, y) in black_box([(0., 3.), (1., 9.), (2., 4.), (3., 12.), (4., 7.), (5., 10.)]) {
            if data.push(Point2D::new(x, y)).is_err() {
                return false;
            }
        }
        chart.draw(&data, chart.config(), viewport(), frame).is_ok()
    }
}
