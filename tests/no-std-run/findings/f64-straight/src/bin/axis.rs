//! A horizontal and a vertical axis with ticks, labels and grid lines.
#![cfg_attr(target_os = "none", no_std, no_main)]
f64_straight::image!(image::draw);

#[cfg(target_os = "none")]
mod image {
    use core::hint::black_box;
    use embedded_charts::axes::{Axis, AxisOrientation, AxisPosition, LinearAxis};
    use embedded_graphics::pixelcolor::BinaryColor;
    use f64_straight::image::{viewport, Frame};

    pub fn draw(frame: &mut Frame) -> bool {
        let (min, max) = black_box((0.0f32, 10.0));
        let x = LinearAxis::<f32, BinaryColor>::new(
            min,
            max,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        )
        .show_grid(true);
        let y = LinearAxis::<f32, BinaryColor>::new(
            min,
            max,
            AxisOrientation::Vertical,
            AxisPosition::Left,
        )
        .show_grid(true);
        x.draw(viewport(), frame).is_ok() && y.draw(viewport(), frame).is_ok()
    }
}
