//! `CustomLegendBuilder::build()` alone, from one static into another: the builder
//! is filled before the measurement and the legend drawn after it.
//! The builder cannot add entries, so one is
//! added to the legend after the measurement.
#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use embedded_charts::legend::{
    types::CustomLegendEntry, CustomLegend, CustomLegendBuilder, LegendBuilder, LegendEntryType,
    LegendPosition,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_entries, Frame};

static mut BUILDER: MaybeUninit<CustomLegendBuilder<Rgb565>> = MaybeUninit::uninit();
static mut LEGEND: MaybeUninit<CustomLegend<Rgb565>> = MaybeUninit::uninit();

#[inline(never)]
fn prepare() {
    let builder = CustomLegendBuilder::new()
        .position(LegendPosition::Right)
        .symbol_size(9);
    // SAFETY: one thread and no interrupt; no reference to BUILDER exists.
    unsafe { BUILDER = MaybeUninit::new(builder) };
}

fn case(_: &mut Frame) -> bool {
    let (builder, legend) = (&raw const BUILDER, &raw mut LEGEND);
    // SAFETY: one thread and no interrupt; `prepare` filled BUILDER, which is
    // read only here, and no other reference to LEGEND exists.
    let (builder, legend) = unsafe { ((*builder).assume_init_read(), &mut *legend) };
    match builder.build() {
        Ok(built) => {
            legend.write(built);
            true
        }
        Err(_) => false,
    }
}

fn finish(frame: &mut Frame) -> bool {
    let legend = &raw mut LEGEND;
    // SAFETY: one thread and no interrupt; `case` filled LEGEND: its `Err`
    // does not occur, because the entries fit.
    let legend = unsafe { (*legend).assume_init_mut() };
    let bar = LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    };
    let Ok(entry) = CustomLegendEntry::new("one", bar) else {
        return false;
    };
    legend.add_entry(entry).is_ok() && draw_entries(legend, frame)
}

legend_stack::image!("custom_build", prepare, case, finish);
