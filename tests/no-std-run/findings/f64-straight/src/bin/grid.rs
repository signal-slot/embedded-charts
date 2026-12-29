//! A horizontal and a vertical grid; the pattern is not known at compile time.
#![cfg_attr(target_os = "none", no_std, no_main)]
f64_straight::image!(image::draw);

#[cfg(target_os = "none")]
mod image {
    use core::hint::black_box;
    use embedded_charts::grid::{Grid, GridSpacing, GridStyle, LinearGrid};
    use embedded_charts::style::{LinePattern, LineStyle};
    use embedded_graphics::pixelcolor::BinaryColor;
    use f64_straight::image::{viewport, Frame};

    pub fn draw(frame: &mut Frame) -> bool {
        let mut style = GridStyle::<BinaryColor>::default();
        style.major.line.line_style =
            LineStyle::solid(BinaryColor::On).pattern(black_box(LinePattern::Dashed));
        let across = LinearGrid::horizontal(GridSpacing::Pixels(12)).with_style(style.clone());
        let down = LinearGrid::vertical(GridSpacing::Pixels(16)).with_style(style);
        across.draw(viewport(), frame).is_ok() && down.draw(viewport(), frame).is_ok()
    }
}
