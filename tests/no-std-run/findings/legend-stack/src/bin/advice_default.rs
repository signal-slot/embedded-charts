//! The advice that needs no patch: a local `DefaultLegend` (at most 8 entries)
//! instead of a `StandardLegend`, filled with 3 entries and drawn.
#![no_std]
#![no_main]

use embedded_charts::error::ChartResult;
use embedded_charts::legend::{
    DefaultLegend, DefaultLegendRenderer, LegendEntryType, LegendPosition, LegendRenderer,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{viewport, Frame};

fn case(frame: &mut Frame) -> bool {
    let mut legend = DefaultLegend::new(LegendPosition::Right);
    fill(&mut legend).is_ok()
        && DefaultLegendRenderer::new()
            .render(&legend, viewport(), frame)
            .is_ok()
}

fn fill(legend: &mut DefaultLegend<Rgb565>) -> ChartResult<()> {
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
        legend.add_entry(label, bar)?;
    }
    Ok(())
}

legend_stack::image!("advice_default", case);
