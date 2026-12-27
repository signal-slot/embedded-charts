//! The advice that needs no patch: a local `StandardLegend`, filled through
//! `&mut` and drawn. 3 entries, no builder.
#![no_std]
#![no_main]

use embedded_charts::error::ChartResult;
use embedded_charts::legend::{
    types::StandardLegendEntry, Legend, LegendEntryType, LegendPosition, StandardLegend,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_standard, Frame};

fn case(frame: &mut Frame) -> bool {
    let mut legend = StandardLegend::new(LegendPosition::Right);
    fill(&mut legend).is_ok() && draw_standard(&legend, frame)
}

fn fill(legend: &mut StandardLegend<Rgb565>) -> ChartResult<()> {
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
        legend.add_entry(StandardLegendEntry::new(label, bar)?)?;
    }
    Ok(())
}

legend_stack::image!("advice_local", case);
