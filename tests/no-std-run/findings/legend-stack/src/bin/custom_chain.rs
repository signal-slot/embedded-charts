//! A `CustomLegend` from one builder chain. The builder cannot add entries, so
//! 3 are added to the built legend, which is then drawn.
#![no_std]
#![no_main]

use embedded_charts::error::ChartResult;
use embedded_charts::legend::{
    types::CustomLegendEntry, CustomLegendBuilder, LegendBuilder, LegendEntryType, LegendPosition,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_entries, Frame};

fn case(frame: &mut Frame) -> bool {
    draw(frame).is_ok_and(|ok| ok)
}

fn draw(frame: &mut Frame) -> ChartResult<bool> {
    let mut legend = CustomLegendBuilder::<Rgb565>::new()
        .position(LegendPosition::Right)
        .symbol_size(9)
        .entry_spacing(3)
        .build()?;
    for (label, color) in [
        ("one", Rgb565::RED),
        ("two", Rgb565::GREEN),
        ("three", Rgb565::BLUE),
    ] {
        let bar = LegendEntryType::Bar {
            color,
            border_color: None,
            border_width: 0,
        };
        legend.add_entry(CustomLegendEntry::new(label, bar)?)?;
    }
    Ok(draw_entries(&legend, frame))
}

legend_stack::image!("custom_chain", case);
