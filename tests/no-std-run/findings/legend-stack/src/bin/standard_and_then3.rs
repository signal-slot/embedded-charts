//! As `standard_chain3`, but the steps are joined with `and_then`.
#![no_std]
#![no_main]

use embedded_charts::legend::{LegendBuilder, LegendPosition, StandardLegendBuilder};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_standard, Frame};

fn case(frame: &mut Frame) -> bool {
    let legend = StandardLegendBuilder::<Rgb565>::new()
        .position(LegendPosition::Right)
        .add_line_entry("one", Rgb565::RED)
        .and_then(|b| b.add_bar_entry("two", Rgb565::GREEN))
        .and_then(|b| b.add_pie_entry("three", Rgb565::BLUE))
        .and_then(|b| b.build());
    match legend {
        Ok(legend) => draw_standard(&legend, frame),
        Err(_) => false,
    }
}

legend_stack::image!("standard_and_then3", case);
