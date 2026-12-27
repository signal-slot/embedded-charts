//! A `CompactLegend` of 6 entries from one chain that unwraps each step, built
//! and drawn.
#![no_std]
#![no_main]

use embedded_charts::legend::{CompactLegendBuilder, LegendBuilder, LegendPosition};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_entries, Frame};

fn case(frame: &mut Frame) -> bool {
    let legend = CompactLegendBuilder::<Rgb565>::new()
        .position(LegendPosition::Right)
        .add_simple_entry("one", Rgb565::RED)
        .unwrap()
        .add_simple_entry("two", Rgb565::GREEN)
        .unwrap()
        .add_simple_entry("three", Rgb565::BLUE)
        .unwrap()
        .add_simple_entry("four", Rgb565::CYAN)
        .unwrap()
        .add_simple_entry("five", Rgb565::MAGENTA)
        .unwrap()
        .add_simple_entry("six", Rgb565::YELLOW)
        .unwrap()
        .build()
        .unwrap();
    draw_entries(&legend, frame)
}

legend_stack::image!("compact_unwrap6", case);
