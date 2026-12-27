//! A line from the caller, given to the public grid renderer.
#![cfg_attr(target_os = "none", no_std, no_main)]
f64_straight::image!(image::draw);

#[cfg(target_os = "none")]
mod image {
    use core::hint::black_box;
    use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
    use embedded_charts::style::{LinePattern, LineStyle};
    use embedded_graphics::{pixelcolor::BinaryColor, prelude::*};
    use f64_straight::image::Frame;

    pub fn draw(frame: &mut Frame) -> bool {
        let (start, end) = black_box((Point::new(3, 5), Point::new(60, 40)));
        let style = LineStyle::solid(BinaryColor::On).pattern(black_box(LinePattern::Dashed));
        DefaultGridRenderer
            .draw_grid_line(start, end, &style, frame)
            .is_ok()
    }
}
