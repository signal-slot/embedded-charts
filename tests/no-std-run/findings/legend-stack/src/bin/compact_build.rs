//! `CompactLegendBuilder::build()` alone, from one static into another: the builder
//! is filled before the measurement and the legend drawn after it.
//! The builder holds 3 entries.
#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use embedded_charts::legend::{CompactLegend, CompactLegendBuilder, LegendBuilder, LegendPosition};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use legend_stack::{draw_entries, Frame};

static mut BUILDER: MaybeUninit<CompactLegendBuilder<Rgb565>> = MaybeUninit::uninit();
static mut LEGEND: MaybeUninit<CompactLegend<Rgb565>> = MaybeUninit::uninit();

#[inline(never)]
fn prepare() {
    let builder = CompactLegendBuilder::new()
        .position(LegendPosition::Right)
        .add_simple_entry("one", Rgb565::RED)
        .and_then(|b| b.add_simple_entry("two", Rgb565::GREEN))
        .and_then(|b| b.add_simple_entry("three", Rgb565::BLUE));
    let Ok(builder) = builder else {
        panic!("no builder")
    };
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
    let legend = unsafe { (*legend).assume_init_ref() };
    draw_entries(legend, frame)
}

legend_stack::image!("compact_build", prepare, case, finish);
