//! Drawing a finished `StandardLegend` of 3 entries that lies in a static.
#![no_std]
#![no_main]

use embedded_charts::legend::{LegendBuilder, StandardLegend, StandardLegendBuilder};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_standard, Frame};

static mut LEGEND: Option<StandardLegend<Rgb565>> = None;

#[inline(never)]
fn prepare() {
    let legend = StandardLegendBuilder::new()
        .add_line_entry("one", Rgb565::RED)
        .and_then(|b| b.add_bar_entry("two", Rgb565::GREEN))
        .and_then(|b| b.add_pie_entry("three", Rgb565::BLUE))
        .and_then(|b| b.build());
    // SAFETY: one thread and no interrupt; no reference to LEGEND exists.
    unsafe { LEGEND = legend.ok() };
}

fn case(frame: &mut Frame) -> bool {
    let legend = &raw const LEGEND;
    // SAFETY: one thread and no interrupt; `prepare` has returned.
    let legend = unsafe { &*legend };
    legend
        .as_ref()
        .is_some_and(|legend| draw_standard(legend, frame))
}

legend_stack::image!("standard_draw", prepare, case, |_| true);
