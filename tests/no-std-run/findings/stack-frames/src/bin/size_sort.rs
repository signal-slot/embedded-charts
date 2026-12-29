//! A small image for its size: sorts one series, no text output.
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use core::hint::black_box;
use embedded_charts::data::IntPoint;
use embedded_charts::prelude::*;
use stack_frames::platform;

#[cfg_attr(all(target_arch = "arm", target_os = "none"), cortex_m_rt::entry)]
#[cfg_attr(all(target_arch = "riscv32", target_os = "none"), riscv_rt::entry)]
fn main() -> ! {
    let mut data = StaticDataSeries::<IntPoint, 64>::new();
    for i in 0..black_box(64) {
        let _ = data.push(IntPoint::new((i * 37) % 64, i));
    }
    data.sort_by_x();
    platform::exit(data.as_slice().is_sorted_by_key(|p| p.x))
}
