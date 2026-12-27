//! As `standard_chain6`, but each step is unwrapped.
#![no_std]
#![no_main]

use embedded_charts::legend::{LegendBuilder, LegendPosition, StandardLegendBuilder};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_standard, Frame};

fn case(frame: &mut Frame) -> bool {
    let legend = StandardLegendBuilder::<Rgb565>::new()
        .position(LegendPosition::Right)
        .add_line_entry("one", Rgb565::RED)
        .unwrap()
        .add_bar_entry("two", Rgb565::GREEN)
        .unwrap()
        .add_pie_entry("three", Rgb565::BLUE)
        .unwrap()
        .add_line_entry("four", Rgb565::CYAN)
        .unwrap()
        .add_bar_entry("five", Rgb565::MAGENTA)
        .unwrap()
        .add_pie_entry("six", Rgb565::YELLOW)
        .unwrap()
        .build()
        .unwrap();
    draw_standard(&legend, frame)
}

legend_stack::image!("standard_unwrap6", case);
