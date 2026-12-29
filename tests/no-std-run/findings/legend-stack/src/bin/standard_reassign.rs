//! A `StandardLegend` of 3 entries added in a loop that reassigns the builder,
//! built and drawn.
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
    let mut builder = StandardLegendBuilder::<Rgb565>::new().position(LegendPosition::Right);
    for (label, color) in [
        ("one", Rgb565::RED),
        ("two", Rgb565::GREEN),
        ("three", Rgb565::BLUE),
    ] {
        builder = builder.add_bar_entry(label, color)?;
    }
    let legend = builder.build()?;
    Ok(draw_standard(&legend, frame))
}

legend_stack::image!("standard_reassign", case);
