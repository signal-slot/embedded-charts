//! A `StandardLegend` of 6 entries from one builder chain, built and drawn.
#![no_std]
#![no_main]

use embedded_charts::error::ChartResult;
use embedded_charts::legend::{LegendBuilder, LegendPosition, StandardLegendBuilder};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_standard, Frame};

fn case(frame: &mut Frame) -> bool {
    draw(frame).is_ok_and(|ok| ok)
}

fn draw(frame: &mut Frame) -> ChartResult<bool> {
    let legend = StandardLegendBuilder::<Rgb565>::new()
        .position(LegendPosition::Right)
        .add_line_entry("one", Rgb565::RED)?
        .add_bar_entry("two", Rgb565::GREEN)?
        .add_pie_entry("three", Rgb565::BLUE)?
        .add_line_entry("four", Rgb565::CYAN)?
        .add_bar_entry("five", Rgb565::MAGENTA)?
        .add_pie_entry("six", Rgb565::YELLOW)?
        .build()?;
    Ok(draw_standard(&legend, frame))
}

legend_stack::image!("standard_chain6", case);
