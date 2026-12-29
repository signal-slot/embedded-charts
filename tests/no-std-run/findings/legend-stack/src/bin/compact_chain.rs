//! A `CompactLegend` of 3 entries from one builder chain, built and drawn.
#![no_std]
#![no_main]

use embedded_charts::error::ChartResult;
use embedded_charts::legend::{CompactLegendBuilder, LegendBuilder, LegendPosition};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_entries, Frame};

fn case(frame: &mut Frame) -> bool {
    draw(frame).is_ok_and(|ok| ok)
}

fn draw(frame: &mut Frame) -> ChartResult<bool> {
    let legend = CompactLegendBuilder::<Rgb565>::new()
        .position(LegendPosition::Right)
        .add_simple_entry("one", Rgb565::RED)?
        .add_simple_entry("two", Rgb565::GREEN)?
        .add_simple_entry("three", Rgb565::BLUE)?
        .build()?;
    Ok(draw_entries(&legend, frame))
}

legend_stack::image!("compact_chain", case);
